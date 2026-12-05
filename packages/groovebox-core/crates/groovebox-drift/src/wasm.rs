use crate::runner::Runner;
use groovebox_core::audio::MAX_BATCH;
use groovebox_core::budget::IO_BUFFER;
use groovebox_core::fingerprint::Fingerprint;
use groovebox_core::input::Stamped;
use groovebox_core::memory_storage::MemoryStorage;
use groovebox_core::sample_ram::SampleRam;
use groovebox_core::screen::{HEIGHT, WIDTH};
use groovebox_core::storage::{self, Memory, Reply, Request};
use std::path::Path;
use wasmtime::{
    Config, Engine, Instance, Module, SharedMemory, Store, Val, WasmParams, WasmResults,
};

/// A `.wasm` file of the browser crate, instantiated as the page does it: a control instance,
/// then an audio instance with its own stack, on one shared memory. Every call happens on this
/// thread, one at a time. It counts the operations of each render in `wasmtime` fuel: most
/// instructions take one unit.
pub struct WasmRunner {
    store: Store<()>,
    /// The module, which a restart instantiates again.
    module: Module,
    memory: SharedMemory,
    control: Instance,
    audio: Instance,
    /// How many reports the last `control_step` stashed that `take_applied` has not read.
    stashed: u32,
    /// The most fuel one `audio_render` call has used.
    busiest: u64,
    /// The sample RAM that the storage loads into and appends from, copied to and from the
    /// module's.
    ram: Box<SampleRam>,
}

impl WasmRunner {
    pub fn new(path: &Path) -> Self {
        let mut config = Config::new();
        config
            .wasm_threads(true)
            .shared_memory(true)
            .consume_fuel(true);
        let engine = Engine::new(&config).expect("the engine takes shared memories");
        let module = Module::from_file(&engine, path)
            .unwrap_or_else(|error| panic!("{}: {error:?}", path.display()));
        let mut store = Store::new(&engine, ());
        store.set_fuel(u64::MAX).expect("the engine consumes fuel");
        let (memory, control, audio) = start(&mut store, &module);
        Self {
            store,
            module,
            memory,
            control,
            audio,
            stashed: 0,
            busiest: 0,
            ram: SampleRam::boxed(),
        }
    }

    /// The module's own fingerprint of everything it rendered.
    pub fn audio_fingerprint(&mut self) -> u64 {
        self.call(self.control, "audio_fingerprint", ())
    }

    /// The most operations one render has taken so far: the fuel of its `audio_render` call.
    pub fn busiest_render(&self) -> u64 {
        self.busiest
    }

    /// The fuel left in the store.
    fn fuel(&self) -> u64 {
        self.store.get_fuel().expect("the engine consumes fuel")
    }

    fn call<Params: WasmParams, Results: WasmResults>(
        &mut self,
        instance: Instance,
        name: &str,
        params: Params,
    ) -> Results {
        instance
            .get_typed_func::<Params, Results>(&mut self.store, name)
            .and_then(|function| function.call(&mut self.store, params))
            .unwrap_or_else(|error| panic!("{name}: {error:?}"))
    }

    /// Copies `bytes.len()` bytes from the memory at `address`.
    fn read(&self, address: u32, bytes: &mut [u8]) {
        let cells = &self.memory.data()[address as usize..][..bytes.len()];
        for (byte, cell) in bytes.iter_mut().zip(cells) {
            // SAFETY: only the instances write the memory, during a call, and `write`, all on this
            // thread, and neither runs now.
            *byte = unsafe { *cell.get() };
        }
    }

    /// Copies `bytes` into the memory at `address`.
    fn write(&self, address: u32, bytes: &[u8]) {
        let cells = &self.memory.data()[address as usize..][..bytes.len()];
        for (cell, byte) in cells.iter().zip(bytes) {
            // SAFETY: only the instances touch the memory otherwise, during a call, which runs on
            // this thread and has returned.
            unsafe { *cell.get() = *byte };
        }
    }
}

/// Instantiates `module` as the page does it: a control instance, then an audio instance with its
/// own stack, on a new shared memory.
fn start(store: &mut Store<()>, module: &Module) -> (SharedMemory, Instance, Instance) {
    let memory = SharedMemory::new(
        store.engine(),
        module
            .imports()
            .find_map(|import| import.ty().memory().cloned())
            .expect("the module imports its memory"),
    )
    .expect("the memory is shared");
    let mut instantiate = || {
        Instance::new(&mut *store, module, &[memory.clone().into()])
            .expect("the module instantiates")
    };
    let (control, audio) = (instantiate(), instantiate());
    let top = control
        .get_typed_func::<(), i32>(&mut *store, "audio_stack_top")
        .and_then(|function| function.call(&mut *store, ()))
        .unwrap_or_else(|error| panic!("audio_stack_top: {error:?}"));
    audio
        .get_global(&mut *store, "__stack_pointer")
        .expect("the module exports its stack pointer")
        .set(&mut *store, Val::I32(top))
        .expect("the stack pointer is a mutable i32");
    (memory, control, audio)
}

/// A fresh runner of the stable build, for the tests.
#[cfg(test)]
pub(crate) fn fresh() -> WasmRunner {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("the crate lies two folders below the package");
    WasmRunner::new(&package.join("build/groovebox-core.wasm"))
}

impl Runner for WasmRunner {
    fn queue_input(&mut self, input: Stamped) -> bool {
        let (kind, a, b) = input.input.to_wire();
        match self.call::<_, u32>(
            self.control,
            "control_queue_input",
            (input.sample, kind, a, b),
        ) {
            1 => true,
            0 => false,
            dropped => panic!("the build dropped {input:?}: it returned {dropped}"),
        }
    }

    fn replay_applied(&mut self, number: u32, sample: u64) -> bool {
        self.call::<_, u32>(self.control, "control_replay_applied", (number, sample)) == 1
    }

    fn step(&mut self, until: u64) {
        // The step stashes the reports it took, for the page's session log.
        self.stashed = self.call(self.control, "control_step", until);
    }

    fn take_applied(&mut self) -> Vec<(u32, u64)> {
        (0..std::mem::take(&mut self.stashed))
            .map(|index| {
                (
                    self.call(self.control, "control_applied_number", index),
                    self.call(self.control, "control_applied_sample", index),
                )
            })
            .collect()
    }

    fn take_request(&mut self) -> Option<(u32, Request)> {
        if self.call::<_, u32>(self.control, "control_take_request", ()) == 0 {
            return None;
        }
        // The browser crate's `RequestRecord`, without the padding at its end.
        let mut record = [0; 559];
        let address = self.call(self.control, "request_pointer", ());
        self.read(address, &mut record);
        let word = |at: usize| u32::from_le_bytes(record[at..at + 4].try_into().expect("4 bytes"));
        let at = u64::from_le_bytes(record[32..40].try_into().expect("8 bytes"));
        let mut path = storage::Path::new();
        path.push_str(
            std::str::from_utf8(&record[44..][..word(40) as usize]).expect("a path is UTF-8"),
        );
        let request = match word(4) {
            0 => Request::List {
                folder: path,
                from: word(20),
            },
            1 => Request::Read {
                file: path,
                at,
                length: word(16),
            },
            2 => Request::Load {
                file: path,
                at,
                length: word(16),
                into: word(24),
            },
            3 => Request::Begin { file: path },
            4 => Request::Append {
                from: [Memory::Io, Memory::SampleRam][word(8) as usize],
                offset: word(12),
                length: word(16),
            },
            5 => Request::Commit,
            6 => Request::Delete { path },
            7 => Request::Free,
            8 => {
                let mut to = storage::Path::new();
                to.push_str(
                    std::str::from_utf8(&record[304..][..word(300) as usize])
                        .expect("a path is UTF-8"),
                );
                Request::Rename { from: path, to }
            }
            kind => panic!("the build took a request of kind {kind}"),
        };
        Some((word(0), request))
    }

    fn queue_reply(&mut self, sample: u64, reply: Reply) -> bool {
        self.call::<_, u32>(
            self.control,
            "control_queue_reply",
            (sample, reply.number, reply.status as u32, reply.value),
        ) == 1
    }

    fn carry_out(&mut self, storage: &mut MemoryStorage, request: &Request) -> Reply {
        let io_address = self.call(self.control, "io_pointer", ());
        let ram_address: u32 = self.call(self.control, "sample_ram_pointer", ());
        let mut io = vec![0; IO_BUFFER];
        self.read(io_address, &mut io);
        if let Request::Append {
            from: Memory::SampleRam,
            offset,
            length,
        } = *request
        {
            // SAFETY: the runner's own sample RAM, which nothing else touches.
            self.read(ram_address + offset, unsafe {
                self.ram.bytes(offset, length)
            });
        }
        // SAFETY: as above.
        let reply = unsafe { storage.carry_out(request, &mut io, &self.ram) };
        self.write(io_address, &io);
        if let Request::Load { into, .. } = *request {
            // SAFETY: as above.
            self.write(ram_address + into, unsafe {
                self.ram.bytes(into, reply.value as u32)
            });
        }
        reply
    }

    fn lights(&mut self) -> u64 {
        let pointer: u32 = self.call(self.control, "lights_pointer", ());
        let (mut low, mut high) = ([0; 4], [0; 4]);
        self.read(pointer, &mut low);
        self.read(pointer + 4, &mut high);
        u64::from(u32::from_le_bytes(low)) | u64::from(u32::from_le_bytes(high)) << 32
    }

    fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        let before = self.fuel();
        let address: u32 = self.call(self.audio, "audio_render", left.len() as u32);
        self.busiest = self.busiest.max(before - self.fuel());
        for (channel, address) in [(left, address), (right, address + (MAX_BATCH * 4) as u32)] {
            let mut bytes = vec![0; channel.len() * 4];
            self.read(address, &mut bytes);
            for (sample, chunk) in channel.iter_mut().zip(bytes.as_chunks::<4>().0) {
                *sample = f32::from_le_bytes(*chunk);
            }
        }
    }

    fn front_screen(&mut self) -> Vec<u8> {
        let front_pointer: u32 = self.call(self.control, "front_pointer", ());
        let mut front = [0; 4];
        self.read(front_pointer, &mut front);
        let screen: u32 = self.call(self.control, "screen_pointer", u32::from_le_bytes(front));
        let mut pixels = vec![0; WIDTH * HEIGHT];
        self.read(screen, &mut pixels);
        pixels
    }

    /// New instances on a new memory, the same store's fuel and the module's fingerprint going on
    /// from the old one's.
    fn restart(&mut self) {
        let (old, fingerprint) = (self.memory.clone(), self.audio_fingerprint());
        (self.memory, self.control, self.audio) = start(&mut self.store, &self.module);
        let word = |memory: &SharedMemory, at: usize| -> [u8; 8] {
            std::array::from_fn(|byte| {
                // SAFETY: only the instances write the memories, during a call, and none runs now.
                unsafe { *memory.data()[at + byte].get() }
            })
        };
        // The module exports no address of its fingerprint: it is the word where the new memory
        // holds a new fingerprint and the old one holds the old fingerprint.
        let at = (0..self.memory.data().len())
            .step_by(8)
            .find(|&at| {
                word(&self.memory, at) == Fingerprint::new().0.to_le_bytes()
                    && word(&old, at) == fingerprint.to_le_bytes()
            })
            .expect("the old memory holds its fingerprint where the new one does");
        self.write(at as u32, &fingerprint.to_le_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(runner: &mut WasmRunner, kind: u32, a: u32, b: u32) -> u32 {
        runner.call(runner.control, "control_queue_input", (0_u64, kind, a, b))
    }

    /// Queues pad releases until the queue is full and returns how many it took.
    fn fill(runner: &mut WasmRunner) -> usize {
        (0..).take_while(|_| queue(runner, 1, 0, 0) == 1).count()
    }

    #[test]
    fn the_export_takes_the_edges_of_every_range() {
        let mut runner = fresh();

        for (kind, a, b) in [
            (0, 0, 1),
            (0, 11, 127),
            (1, 11, 0),
            (2, 0, 0),
            (2, 11, 127),
            (3, 0, 0),
            (3, 21, 0),
            (3, 51, 0),
            (4, 32, 0),
            (4, 47, 0),
            (5, 0, 1),
            (5, 4, 127),
            (5, 4, -127_i32 as u32),
            (6, 0, 1),
            (6, 127, 127),
            (7, 127, 0),
            (8, 0, 0),
            (8, 127, 127),
            (9, 0, 0),
            (9, 127, 0),
        ] {
            assert_eq!(queue(&mut runner, kind, a, b), 1, "{kind} {a} {b}");
        }
    }

    #[test]
    fn the_export_returns_2_and_queues_nothing_for_what_it_does_not_know() {
        let mut runner = fresh();

        for (kind, a, b) in [
            (10, 0, 0),
            (u32::MAX, 0, 0),
            (0, 12, 100),
            (0, 256, 100),
            (0, 0, 0),
            (0, 0, 128),
            (1, 12, 0),
            (1, 256, 0),
            (2, 12, 0),
            (2, 0, 128),
            (3, 22, 0),
            (3, 31, 0),
            (3, 52, 0),
            (3, 256, 0),
            (4, 52, 0),
            (5, 5, 1),
            (5, 0, 0),
            (5, 0, 128),
            (5, 0, -128_i32 as u32),
            (5, 0, 1 << 31),
            (6, 128, 1),
            (6, 0, 0),
            (6, 0, 128),
            (6, 0, 256),
            (7, 128, 0),
            (8, 128, 0),
            (8, 0, 128),
            (9, 128, 0),
        ] {
            assert_eq!(queue(&mut runner, kind, a, b), 2, "{kind} {a} {b}");
        }

        assert_eq!(fill(&mut runner), fill(&mut fresh()));
    }

    #[test]
    fn the_reply_export_returns_2_and_queues_nothing_for_an_unknown_status() {
        let reply = |runner: &mut WasmRunner, status: u32| -> u32 {
            runner.call(
                runner.control,
                "control_queue_reply",
                (0_u64, 0_u32, status, 0_u64),
            )
        };
        let mut runner = fresh();

        for status in 0..=4 {
            assert_eq!(reply(&mut runner, status), 1, "{status}");
        }
        for status in [5, u32::MAX] {
            assert_eq!(reply(&mut runner, status), 2, "{status}");
        }

        let fill = |runner: &mut WasmRunner| (0..).take_while(|_| reply(runner, 0) == 1).count();
        assert_eq!(fill(&mut runner) + 5, fill(&mut fresh()));
    }
}
