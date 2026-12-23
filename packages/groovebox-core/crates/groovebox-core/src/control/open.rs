//! The opening (S10): once the library is loaded it reads the settings, the last project, its view
//! and its pattern files, one request at a time, repairing or reporting what it finds (S11 to
//! S15).

use super::Control;
use super::problems::{Problems, SettingsProblem};
use super::view::View;
use crate::extras::{CONDITIONS, SHAPES};
use crate::fingerprint::Fingerprint;
use crate::format::{Bad, HEADER, read_chunks, read_header, take_chunk};
use crate::library::name;
use crate::message::{
    MAX_MESSAGES_PER_EVENT, MESSAGE_QUEUE, Message, MessageKind, NoteEngine, Target, VERSION_QUEUE,
    Version,
};
use crate::param::{ENTRIES, Entry, KEY, MASTER_LEVEL, SCALE, Scope, TEMPO};
use crate::project::file::{read_project, read_settings};
use crate::project::pool::{Engine, SOUND_DEFAULTS, SOUND_VALUES, Sample};
use crate::project::track::Track;
use crate::project::{FOUR_FOUR, Project};
use crate::queue::Producer;
use crate::storage::{Path, Reply, Request, Status};
use crate::store::curve::CURVE;
use crate::store::file::PatternReader;
use crate::store::note::Note;
use crate::store::{Store, Tree};
use core::fmt::{self, Write};
use core::ops::ControlFlow;

/// The fingerprint of each whole file as last read or written good (`Control::files`): a chunk's
/// own CRC-32 right after its content cancels that content out of a CRC-32 over the whole file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SavedFiles {
    pub project: Option<u64>,
    pub view: Option<u64>,
    pub settings: Option<u64>,
}

/// What the opening waits for (S10).
pub(super) enum Opening {
    /// `settings`, or its `.prev` with `prev`; `damaged` once `settings` was there but bad.
    Settings {
        prev: bool,
        damaged: bool,
    },
    /// The page of `projects/` from entry `from`, and the highest project number before it (S11).
    Projects {
        from: u32,
        highest: u32,
    },
    /// The first `HEADER` bytes of the project file of the project at list position `position`,
    /// which mark it OLD (S2).
    Headers {
        position: u16,
    },
    /// The project file, or its `.prev` with `prev`, from byte `at`: the chunks left, none before
    /// its header is read, and the fingerprint of the bytes before `at`.
    Project {
        prev: bool,
        at: u64,
        chunks: Option<u32>,
        fingerprint: u64,
    },
    View,
    Sweep(Sweep),
    /// The file of the pattern at list position `position` from byte `at`, and the notes it dropped
    /// so far as their sound is not in the pool and as they lie past the pattern's end (S13).
    Pattern {
        position: u16,
        at: u64,
        reader: PatternReader,
        missing_sound: u32,
        past_end: u32,
    },
    /// The rename of the damaged file of the pattern at `position`.
    Damaged {
        position: u16,
    },
    /// The messages of the opened project, stamped `sample`, from `part` on (S18).
    Sending {
        sample: u64,
        part: Part,
    },
}

/// What the sending sends next (S18): the audio part forgets its sounds, each sound goes in turn,
/// then each track's values and each of its slots, the project's values and last the current
/// pattern's meter and trees.
#[derive(Clone, Copy)]
pub(super) enum Part {
    Clear,
    Sound(usize),
    Track(u8),
    Slot { track: u8, slot: u8 },
    Mix,
    Pattern,
}

/// The room the sending asks for before each part: a sound's `NewSound`, its values and its
/// engine, and the room an event needs beyond them, so that the step still reaches the inputs,
/// which it drops until the project is sent.
pub(super) const ROOM: usize = SOUND_VALUES + 2 + MAX_MESSAGES_PER_EVENT;

/// What the sweep waits for (S7): the page of the open project's folder from entry `from`, or the
/// `Delete` of the file at entry `from`, `pattern-<number>`, which no listed record with notes
/// names. `.damaged` files stay.
#[derive(Clone, Copy)]
pub(super) enum Sweep {
    Listing { from: u32 },
    Deleting { from: u32, number: u16 },
}

/// The path and size of each of the first `count` records of a `List` page, as far as the page
/// holds them.
pub(super) fn listed(mut page: &[u8], count: u64) -> impl Iterator<Item = (&[u8], u32)> {
    (0..count).map_while(move |_| {
        let (&length, rest) = page.split_first()?;
        let (path, rest) = rest.split_at_checked(usize::from(length))?;
        let (size, rest) = rest.split_first_chunk()?;
        page = rest;
        Some((path, u32::from_le_bytes(*size)))
    })
}

/// Reads the header, while `chunks` is none, then the whole chunks at the start of `page`, the
/// project file's next bytes, into `project`: gives the bytes taken and the chunks left.
fn take_project(
    project: &mut Project,
    page: &[u8],
    chunks: Option<u32>,
) -> Result<(usize, u32), Bad> {
    let (mut taken, mut chunks) = match chunks {
        Some(chunks) => (0, chunks),
        None => (HEADER, read_header(page)?),
    };
    while chunks > 0
        && let Some(chunk) = take_chunk(&page[taken..])
    {
        let (tag, content, size) = chunk?;
        read_project(project, tag, content)?;
        taken += size;
        chunks -= 1;
    }
    Ok((taken, chunks))
}

impl Control {
    /// Starts the opening once the start-up loaded the library.
    pub(super) fn start_opening(&mut self, io: &[u8]) {
        self.audio_sounds = !self.project.pool.sounds().is_empty();
        let _ = self.wait_for(
            Some(Opening::Settings {
                prev: false,
                damaged: false,
            }),
            io,
        );
    }

    /// Takes the reply to the opening's request, which came at `sample`, with `io` as the request
    /// left it, and moves on: it continues while it has another request to wait for or a project
    /// to send, and breaks once the project is open. A `Read` asks for the whole buffer from the
    /// first byte not yet taken, and a file ends at the first `Read` that gives less. The settings
    /// tell the audio part each device value it does not hold yet. A fresh factory project is open
    /// at once: the audio part holds it from power-on. A failed request lets go of what was read
    /// and opens a fresh factory project that is never saved (owner's choice, 2026-12-05).
    pub(super) fn opening_reply(
        &mut self,
        reply: Reply,
        sample: u64,
        io: &[u8],
        store: &mut Store<'_>,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) -> ControlFlow<()> {
        let page = &io[..reply.value.min(io.len() as u64) as usize];
        let ended = page.len() < io.len();
        let next = match self.opening.take().expect("the opening runs") {
            // A failed request says nothing of its file, so what opens instead must not replace it.
            _ if !matches!(reply.status, Status::Done | Status::More | Status::Missing) => {
                for tree in self
                    .project
                    .patterns
                    .iter()
                    .flat_map(|pattern| pattern.tracks)
                {
                    store.release(tree, None);
                }
                self.view = View::new();
                self.problems = Problems {
                    storage_failed: true,
                    library: self.problems.library,
                    ..Problems::new()
                };
                // Unlisted folders could hold any number, so the fresh project takes none.
                self.settings.next_project = 0;
                self.open_fresh();
                self.playing = self.project.pattern;
                self.resend.then_some(Opening::Sending {
                    sample,
                    part: Part::Clear,
                })
            }
            Opening::Settings { prev, damaged } => {
                let read = match reply.status {
                    Status::Done => read_settings(page).map_err(Some),
                    Status::Missing => Err(None),
                    _ => Err(Some(Bad::Damaged)),
                };
                match read {
                    Ok(settings) => {
                        // The audio part holds what the control part held before the file.
                        let heard = core::mem::replace(&mut self.settings, settings);
                        self.send_unlike(
                            of(Scope::Device),
                            Target::Device,
                            |entry| heard.get(entry.id),
                            false,
                            sample,
                            messages,
                        );
                        if prev {
                            self.problems.settings = Some(SettingsProblem::Restored);
                        } else {
                            self.files.settings = Some(Fingerprint::of(page));
                        }
                        Some(Opening::Projects {
                            from: 0,
                            highest: 0,
                        })
                    }
                    // OLD settings take their defaults: a `.prev` is never read over a newer file.
                    Err(bad) if !prev && bad != Some(Bad::Old) => Some(Opening::Settings {
                        prev: true,
                        damaged: bad.is_some(),
                    }),
                    Err(bad) => {
                        if damaged || bad == Some(Bad::Damaged) {
                            self.problems.settings = Some(SettingsProblem::Unreadable);
                        }
                        Some(Opening::Projects {
                            from: 0,
                            highest: 0,
                        })
                    }
                }
            }
            Opening::Projects { from, mut highest } => {
                if matches!(reply.status, Status::Done | Status::More) {
                    for (path, _) in listed(io, reply.value) {
                        if let Some(number) = core::str::from_utf8(path)
                            .ok()
                            .and_then(|path| path.split('/').next()?.parse::<u32>().ok())
                            .filter(|&number| number > 0)
                        {
                            highest = highest.max(number);
                            // shortcut: past 999 project folders those after the 999th in path
                            // order go unlisted; list them in pages if a device ever holds more
                            self.projects.add(number);
                        }
                    }
                }
                if reply.status == Status::More && reply.value > 0 {
                    Some(Opening::Projects {
                        from: from + reply.value as u32,
                        highest,
                    })
                } else {
                    if self.settings.next_project <= highest {
                        self.settings.next_project = highest.saturating_add(1);
                        // Saved at once, else the highest folder, deleted before the next save,
                        // would have its number reused after a restart.
                        self.files.settings = None;
                    }
                    self.next_header(0)
                }
            }
            Opening::Headers { position } => {
                if reply.status == Status::Done && matches!(read_header(page), Err(Bad::Old)) {
                    self.projects
                        .mark_old(self.projects.get(usize::from(position)).0);
                }
                self.next_header(position + 1)
            }
            Opening::Project {
                prev,
                at,
                chunks,
                fingerprint,
            } => {
                let mut fingerprint = Fingerprint(fingerprint);
                let read = if reply.status == Status::Done {
                    take_project(&mut self.project, page, chunks)
                } else {
                    Err(Bad::Damaged)
                };
                match read {
                    Ok((taken, chunks)) if !ended && taken > 0 => {
                        fingerprint.bytes(&page[..taken]);
                        Some(Opening::Project {
                            prev,
                            at: at + taken as u64,
                            chunks: Some(chunks),
                            fingerprint: fingerprint.0,
                        })
                    }
                    Ok((taken, 0)) if taken == page.len() => {
                        fingerprint.bytes(page);
                        self.files.project = (!prev).then(|| fingerprint.value());
                        self.problems.restored = prev;
                        self.link_samples();
                        Some(Opening::View)
                    }
                    // OLD is never opened from its `.prev`, which a newer file replaced.
                    Ok(_) | Err(Bad::Damaged) if !prev => {
                        self.project.reset();
                        Some(Opening::Project {
                            prev: true,
                            at: 0,
                            chunks: None,
                            fingerprint: Fingerprint::new().0,
                        })
                    }
                    _ => {
                        self.problems.cant_open = Some(self.project_number);
                        match self
                            .switch
                            .map(|switch| switch.from)
                            .filter(|&from| from != self.project_number)
                        {
                            // You stay in the project you had (answer 3).
                            Some(from) => Some(self.open_project(from)),
                            None => {
                                self.open_fresh();
                                self.resend.then_some(Opening::Sending {
                                    sample,
                                    part: Part::Clear,
                                })
                            }
                        }
                    }
                }
            }
            Opening::View => {
                if reply.status == Status::Done {
                    self.view.read_from(page, &mut self.project, &self.library);
                    self.files.view = read_chunks(page, |_, _| Ok(()))
                        .is_ok()
                        .then(|| Fingerprint::of(page));
                }
                // Stopped, the current pattern is the one that plays (`follow_pattern`).
                self.playing = self.project.pattern;
                Some(Opening::Sweep(Sweep::Listing { from: 0 }))
            }
            Opening::Sweep(sweep) => match self.sweep(sweep, reply, io) {
                Some(sweep) => Some(Opening::Sweep(sweep)),
                None => Some(self.read_pattern(0, sample)),
            },
            Opening::Pattern {
                position,
                at,
                mut reader,
                mut missing_sound,
                mut past_end,
            } => {
                let slot = usize::from(self.project.list.slot(position));
                let record = self.project.patterns[slot];
                let bar_ticks = self.project.signature.bar_ticks();
                let pool = &self.project.pool;
                let tracks = &mut self.project.patterns[slot].tracks;
                let mut unfit = false;
                let taken = (reply.status == Status::Done).then(|| {
                    reader.take(page, |track, note, points| {
                        // A note the note memory cannot hold makes the file damaged.
                        unfit |= note.place >= 1 << 15
                            || note.extras.condition >= CONDITIONS
                            || usize::from(note.extras.shape) >= SHAPES.len()
                            || note.pitch > 127
                            || !(1..=127).contains(&note.velocity);
                        if unfit {
                            return;
                        }
                        if pool.get(note.sound).is_none() {
                            missing_sound += 1;
                        } else if note.bar >= record.bars || u32::from(note.place) >= bar_ticks {
                            past_end += 1;
                        } else {
                            // shortcut: notes read in key order fill leaves to three quarters, fuller
                            // than edits leave them, so a project panics in take only after the
                            // budget shrinks; stop at the reserve and count the rest as dropped then
                            let curve = (!points.is_empty()).then(|| {
                                let block = store.take();
                                let bytes = store.block_mut(block);
                                bytes[0] = CURVE;
                                bytes[1..3].copy_from_slice(&(points.len() as u16).to_le_bytes());
                                bytes[4..][..3 * points.len()]
                                    .copy_from_slice(points.as_flattened());
                                block
                            });
                            let tree = &mut tracks[usize::from(track)];
                            let (made, _) = store.insert(*tree, Note { curve, ..note });
                            store.hold(made);
                            store.release(*tree, None);
                            *tree = made;
                        }
                    })
                });
                match taken {
                    None if reply.status == Status::Missing => {
                        self.problems.missing.add(position);
                        self.project.patterns[slot].notes = 0;
                        Some(self.read_pattern(position + 1, sample))
                    }
                    Some(Ok(taken)) if !unfit && !ended && taken > 0 => Some(Opening::Pattern {
                        position,
                        at: at + taken as u64,
                        reader,
                        missing_sound,
                        past_end,
                    }),
                    Some(Ok(taken)) if !unfit && reader.done() && taken == page.len() => {
                        self.project.patterns[slot].notes = 0;
                        self.count_notes(slot as u16, 1, store);
                        self.project.patterns[slot].changed = record.changed;
                        self.problems.missing_sound_notes += missing_sound;
                        self.problems.past_end_notes += past_end;
                        // A file that held dropped notes no longer holds the pattern's notes.
                        self.written[slot] = missing_sound + past_end == 0;
                        Some(self.read_pattern(position + 1, sample))
                    }
                    _ => {
                        let pattern = &mut self.project.patterns[slot];
                        for tree in pattern.tracks {
                            store.release(tree, None);
                        }
                        pattern.tracks = [Tree(None); 4];
                        pattern.notes = 0;
                        self.problems.damaged.add(position);
                        Some(Opening::Damaged { position })
                    }
                }
            }
            Opening::Damaged { position } => Some(self.read_pattern(position + 1, sample)),
            Opening::Sending { .. } => unreachable!("the sending waits for no reply"),
        };
        self.wait_for(next, io)
    }

    /// Waits for the request of `next`, or breaks without one.
    pub(super) fn wait_for(&mut self, next: Option<Opening>, io: &[u8]) -> ControlFlow<()> {
        let Some(opening) = next else {
            return ControlFlow::Break(());
        };
        let length = io.len() as u32;
        let pattern = |position, suffix| {
            let number =
                self.project.patterns[usize::from(self.project.list.slot(position))].number;
            self.in_project(format_args!("pattern-{number}{suffix}"))
        };
        self.request = Some(match opening {
            Opening::Settings { prev, .. } => Request::Read {
                file: Path::of(if prev { "settings.prev" } else { "settings" }),
                at: 0,
                length,
            },
            Opening::Projects { from, .. } => Request::List {
                folder: Path::of("projects"),
                from,
            },
            Opening::Headers { position } => {
                let mut file = Path::new();
                write!(
                    file,
                    "projects/{}/project",
                    self.projects.get(usize::from(position)).0
                )
                .expect("writing to a label never fails");
                Request::Read {
                    file,
                    at: 0,
                    length: HEADER as u32,
                }
            }
            Opening::Project { prev, at, .. } => Request::Read {
                file: self.in_project(format_args!("project{}", if prev { ".prev" } else { "" })),
                at,
                length,
            },
            Opening::View => Request::Read {
                file: self.in_project(format_args!("view")),
                at: 0,
                length,
            },
            Opening::Sweep(sweep) => self.sweep_request(sweep),
            Opening::Pattern { position, at, .. } => Request::Read {
                file: pattern(position, ""),
                at,
                length,
            },
            Opening::Damaged { position } => Request::Rename {
                from: pattern(position, ""),
                to: pattern(position, ".damaged"),
            },
            // The sending asks the storage for nothing.
            Opening::Sending { .. } => {
                self.opening = Some(opening);
                return ControlFlow::Continue(());
            }
        });
        self.opening = Some(opening);
        ControlFlow::Continue(())
    }

    /// Waits for the header of the project at list position `position`, or once the headers are
    /// read opens the last project.
    fn next_header(&mut self, position: u16) -> Option<Opening> {
        if usize::from(position) < self.projects.len() {
            Some(Opening::Headers { position })
        } else {
            self.open_last()
        }
    }

    /// Reads the project the settings name last, or opens a fresh factory project when they name
    /// none (answer 2).
    fn open_last(&mut self) -> Option<Opening> {
        if self.settings.last_project == 0 {
            self.open_fresh();
            return None;
        }
        Some(self.open_project(self.settings.last_project))
    }

    /// Reads project `number` into an empty project from its project file on (S9).
    pub(super) fn open_project(&mut self, number: u32) -> Opening {
        self.project_number = number;
        self.project.reset();
        Opening::Project {
            prev: false,
            at: 0,
            chunks: None,
            fingerprint: Fingerprint::new().0,
        }
    }

    /// Makes an empty project under `number`, the settings' next one, which they skip from now
    /// on (S3, S10). With nothing to read the opening goes straight to the sending, which sends
    /// every value after a switch.
    pub(super) fn open_new(&mut self, number: u32, sample: u64) -> Opening {
        self.project_number = number;
        self.project.reset();
        self.settings.next_project = number.saturating_add(1);
        self.projects.add(number);
        Opening::Sending {
            sample,
            part: Part::Clear,
        }
    }

    /// Opens a fresh factory project under the next number, which the settings now name: past every
    /// project's folder, or 0, which is never saved, when a request of the opening failed (answer
    /// 2, S12, S17). Neither its project file nor the settings are saved yet.
    fn open_fresh(&mut self) {
        self.project.reset_to_factory();
        self.project_number = self.settings.next_project;
        self.settings.last_project = self.project_number;
        self.settings.next_project = self.project_number.saturating_add(1);
        self.files.settings = None;
        if self.project_number != 0 {
            self.projects.add(self.project_number);
        }
    }

    /// Fits each sample sound to the library's file at its path ignoring case, as a relink fits
    /// it; a sound whose file is gone or was not loaded stays missing, and each such path counts
    /// once (S14).
    fn link_samples(&mut self) {
        for index in 0..self.project.pool.sounds().len() {
            let sound = &self.project.pool.sounds()[index];
            let (number, Engine::Sample(Sample::Missing(path))) = (sound.number, sound.engine)
            else {
                continue;
            };
            match self
                .library
                .find(path.as_str())
                .filter(|&file| self.library.file(file).loaded)
            {
                Some(file) => self
                    .project
                    .pool
                    .get_mut(number)
                    .expect("a sound of the pool is in the pool")
                    .link(file, self.library.file(file)),
                None => {
                    self.problems.samples_missing +=
                        u32::from(!self.project.pool.sounds()[..index].iter().any(|earlier| {
                            matches!(&earlier.engine, Engine::Sample(Sample::Missing(gone))
                                if name::same(gone.as_str(), path.as_str()))
                        }));
                }
            }
        }
    }

    /// Waits for the file of the first pattern from list position `from` on whose record has notes;
    /// after the last it starts the sending, stamped `sample`.
    fn read_pattern(&mut self, from: u16, sample: u64) -> Opening {
        let Some(position) = (from..self.project.list.len()).find(|&position| {
            self.project.patterns[usize::from(self.project.list.slot(position))].notes > 0
        }) else {
            return Opening::Sending {
                sample,
                part: if self.audio_sounds {
                    Part::Clear
                } else {
                    Part::Sound(0)
                },
            };
        };
        Opening::Pattern {
            position,
            at: 0,
            reader: PatternReader::new(),
            missing_sound: 0,
            past_end: 0,
        }
    }

    /// Sends `part` of the opened project, stamped `sample`, and gives the part after it, none
    /// once the project is sent. The audio part holds a new project's values (S18), so each
    /// sound, track value and slot value goes only where it differs from them. After a switch it
    /// holds the project left's instead (`resend`, S11): every track value, slot effect, the master
    /// level, the tempo, the key, the scale and the meter go, and `resend` clears once the project
    /// is sent.
    pub(super) fn send_part(
        &mut self,
        part: Part,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> Option<Part> {
        match part {
            Part::Clear => {
                self.send(sample, MessageKind::ClearSounds, messages);
                // As the audio part does, so no step plays or records a sound of the project left.
                self.player.end_repeats(true);
                self.notes.drop_ended(&self.player);
                Some(Part::Sound(0))
            }
            Part::Sound(index) => {
                let Some(sound) = self
                    .project
                    .pool
                    .sounds()
                    .get(index)
                    .map(|sound| sound.number)
                else {
                    return Some(Part::Track(0));
                };
                self.send(sample, MessageKind::NewSound { sound }, messages);
                self.send_values(sound, &SOUND_DEFAULTS, NoteEngine::Synth, sample, messages);
                Some(Part::Sound(index + 1))
            }
            Part::Track(track) => {
                self.send_unlike(
                    of(Scope::Track),
                    Target::Track(track),
                    |entry| entry.default,
                    self.resend,
                    sample,
                    messages,
                );
                // As `set_on` does for a mute, a grid, a swing and the repeats' settings.
                let opened = &self.project.tracks[usize::from(track)];
                self.player.mute(track, opened.muted());
                self.player.set_swing(track, opened.swing());
                self.player.set_repeat(track, opened.repeat_settings());
                Some(Part::Slot { track, slot: 0 })
            }
            Part::Slot { track, slot } => {
                let effect =
                    self.project.tracks[usize::from(track)].slots[usize::from(slot)].effect;
                if self.resend || effect != Track::new().slots[usize::from(slot)].effect {
                    self.send(
                        sample,
                        MessageKind::SlotEffect {
                            track,
                            slot,
                            effect,
                        },
                        messages,
                    );
                }
                // A `SlotEffect` starts the slot at its defaults.
                self.send_unlike(
                    of(Scope::Slot),
                    Target::Slot { track, slot },
                    |entry| entry.default,
                    false,
                    sample,
                    messages,
                );
                Some(match (track, slot) {
                    (_, ..5) => Part::Slot {
                        track,
                        slot: slot + 1,
                    },
                    (..3, _) => Part::Track(track + 1),
                    _ => Part::Mix,
                })
            }
            Part::Mix => {
                self.send_unlike(
                    [&MASTER_LEVEL, &TEMPO, &KEY, &SCALE],
                    Target::Project,
                    |entry| entry.default,
                    self.resend,
                    sample,
                    messages,
                );
                self.player.set_tempo(self.project.tempo);
                self.player.set_key(self.project.key);
                self.player.set_scale(self.project.scale);
                Some(Part::Pattern)
            }
            Part::Pattern => {
                let pattern = self.project.patterns[usize::from(self.playing)];
                if self.resend || (pattern.bars, self.project.signature) != (1, FOUR_FOUR) {
                    self.send_meter(sample, messages, store);
                }
                for (track, tree) in (0..).zip(pattern.tracks) {
                    if tree != Tree(None) {
                        self.publish(track, tree, false, sample, versions, store);
                    }
                }
                self.resend = false;
                None
            }
        }
    }

    /// Sends a `SetParam` of `target` for each of `entries` whose value is not `unlike`'s, or for
    /// each of them with `every`.
    fn send_unlike(
        &mut self,
        entries: impl IntoIterator<Item = &'static Entry>,
        target: Target,
        unlike: impl Fn(&Entry) -> i32,
        every: bool,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        for entry in entries {
            let value = self.value_of(target, entry.id);
            if every || value != unlike(entry) {
                self.send(
                    sample,
                    MessageKind::SetParam {
                        target,
                        id: entry.id,
                        value,
                    },
                    messages,
                );
            }
        }
    }

    /// The path of `name` in the open project's folder.
    pub(super) fn in_project(&self, name: fmt::Arguments<'_>) -> Path {
        let mut path = Path::new();
        write!(path, "projects/{}/{name}", self.project_number)
            .expect("writing to a label never fails");
        path
    }

    /// The request the sweep waits for.
    pub(super) fn sweep_request(&self, sweep: Sweep) -> Request {
        match sweep {
            Sweep::Listing { from } => {
                let mut folder = Path::new();
                write!(folder, "projects/{}", self.project_number)
                    .expect("writing to a label never fails");
                Request::List { folder, from }
            }
            Sweep::Deleting { number, .. } => Request::Delete {
                path: self.in_project(format_args!("pattern-{number}")),
            },
        }
    }

    /// Takes the reply to the sweep's request, with `io` as the request left it, and gives what it
    /// waits for next; none once the folder is listed to its end. A failed `List` ends it, and
    /// after a failed `Delete` it goes on past that file.
    pub(super) fn sweep(&self, sweep: Sweep, reply: Reply, io: &[u8]) -> Option<Sweep> {
        let from = match sweep {
            // The entry after a deleted file takes its place.
            Sweep::Deleting { from, .. } => {
                return Some(Sweep::Listing {
                    from: from + u32::from(!matches!(reply.status, Status::Done | Status::Missing)),
                });
            }
            Sweep::Listing { from } => from,
        };
        if !matches!(reply.status, Status::Done | Status::More) {
            return None;
        }
        for (entry, (path, _)) in (from..).zip(listed(io, reply.value)) {
            if let Some(number) = core::str::from_utf8(path)
                .ok()
                .and_then(|path| path.strip_prefix("pattern-")?.parse::<u16>().ok())
                && !self.project.list.slots().any(|slot| {
                    let pattern = &self.project.patterns[usize::from(slot)];
                    pattern.number == number && pattern.notes > 0
                })
            {
                return Some(Sweep::Deleting {
                    from: entry,
                    number,
                });
            }
        }
        (reply.status == Status::More && reply.value > 0).then(|| Sweep::Listing {
            from: from + reply.value as u32,
        })
    }
}

/// The entries of `scope`, in list order.
fn of(scope: Scope) -> impl Iterator<Item = &'static Entry> {
    ENTRIES.iter().filter(move |entry| entry.scope == scope)
}
