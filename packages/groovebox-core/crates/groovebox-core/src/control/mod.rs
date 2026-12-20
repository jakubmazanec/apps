pub(crate) mod bars;
pub mod buttons;
mod clipboard;
mod draw;
mod erase;
mod held;
mod lanes;
pub mod notes;
mod open;
pub mod pages;
mod patterns;
mod pool;
mod problems;
mod projects;
mod record;
pub(crate) mod roll;
pub mod samples;
mod save;
pub(crate) mod step_view;
mod steps;
mod switch;
mod transport;
mod undo;
pub mod view;

use crate::budget;
use crate::input::{Button, Input, PADS, STEPS, Stamped, VOLUME};
use crate::keys::{Chord, Keyboard};
use crate::label::Label;
use crate::library::import::Import;
use crate::library::startup::StartUp;
use crate::library::{FileId, Library, name};
use crate::lights::Lights;
use crate::message::{
    MAX_MESSAGES_PER_EVENT, MAX_VERSIONS_PER_EVENT, MESSAGE_QUEUE, Message, MessageKind,
    NoteEngine, NoteId, SampleFile, Target, VERSION_QUEUE, Version,
};
use crate::palette::{RECORD, sound_color};
use crate::param::{
    self, ARP_MODE, CHORD, Curve, END, ENTRIES, GRID, KEY, LOOP_END, LOOP_START, METRONOME, MUTE,
    OUTPUT_VOLUME, OWN_SHAPE, ParamId, QUANTIZE, RANGE, REPEAT, REPEAT_LENGTH, SCALE, START, SWING,
    Scope, TEMPO, TRACK_LEVEL, VELOCITY,
};
use crate::project::pool::{Engine, PoolFull, SOUND_VALUES, Sample, Sound, SoundNumber};
use crate::project::settings::DeviceSettings;
use crate::project::track::{Effect, MAX_OCTAVE, PadMode, Slot, Track};
use crate::project::{Project, Signature};
use crate::queue::Producer;
use crate::repeat::{RepeatChange, RepeatId};
use crate::ring::Ring;
use crate::sample_ram::{SampleRam, Tables};
use crate::screen::Color;
use crate::sequencer::{ERASES, Run, SOUNDING, Sequencer};
use crate::storage::{Reply, Request};
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use crate::swing::Swing;
use crate::ui::layout::{LIST_VISIBLE, PICTURE};
use crate::ui::step::{Mark, NOTE_WIDTH, NOTE_X, RollPixel, pixel};
use crate::ui::text::SCROLL_PIXEL;
use crate::ui::tiles::{Tile, TileState};
use bars::{Change, Cut, LENGTHS, Trim};
use buttons::{Buttons, REPEATING, Release};
use clipboard::{Clipboard, Clipped, Copying, Paste, SoundSet, Sounds};
use core::cell::Cell;
use core::ops::ControlFlow;
use erase::Erasing;
use held::{Grab, Held, Holder};
use lanes::Lane;
use notes::{Notes, Plays, Source};
use open::{Opening, ROOM, SavedFiles};
use pages::{
    ItemDef, ItemKind, KEYS, MENU, NOTE, NOTE_EXTRAS, PageDef, Pages, Picture, REPEAT_PAGE, TIMING,
    pages,
};
use problems::Problems;
use projects::{ProjectCopy, ProjectList};
use record::Rec;
use roll::{HIGHEST, ROLL_COLUMNS, ROLL_PIXELS};
use samples::Deleting;
use save::Save;
use step_view::{
    CELL, GRID_CELLS, LANES_SHOWN, PAGE_TICKS, cell_of, cells, column_ticks, grid_left, grid_step,
    layout, note_end,
};
use steps::grid_keys;
use undo::Kept;
use view::{
    Cursor, PatternAction, Pick, Picker, Question, Screen, StepCursor, View, menu_tiles, moved,
    page_tiles,
};

pub const INPUT_QUEUE: usize = 64;
pub const REPLAY_QUEUE: usize = 64;
pub const REPLY_QUEUE: usize = 8;
/// The most messages whose reports the control part waits for at a time.
const AWAITED: usize = 4;

/// The sound picker's first row of a sound of the pool, after Empty, New sample and New synth.
const FIRST_SOUND_ROW: usize = 3;

/// The samples of a slow blink, on for the first half and off for the second, counted from sample
/// 0 of the audio clock (S6).
const BLINK_SLOW: u64 = 48_000;

/// The last of a track's six effect slots, counted from 0.
const LAST_SLOT: u8 = 5;

/// What a row of a picker chooses.
enum Entry<'a> {
    /// Empties the pad.
    Empty,
    /// Opens the sample picker, whose file goes on the pad as a new sound.
    NewSample,
    /// Puts a new synth on the pad.
    NewSynth,
    /// Puts this sound of the pool on the pad.
    Sound(&'a Sound),
    /// Opens the sample picker, and the selected sound switches to the sample engine with the file
    /// chosen there.
    SampleEngine,
    /// Switches the selected sound to the synth.
    SynthEngine,
    /// Asks whether to delete this file of the library.
    Delete(FileId),
    /// Asks whether to delete this sound of the pool.
    DeleteSound(SoundNumber),
    /// Switches to the pattern in this slot as SHIFT + its step does (S9).
    SwitchPattern(u16),
    /// Copies the pattern in this slot.
    CopyPattern(u16),
    /// Pastes on the pattern in this slot.
    PastePattern(u16),
    /// Clears the pattern in this slot.
    ClearPattern(u16),
    /// Deletes the pattern in this slot.
    DeletePattern(u16),
    /// Opens the project with this number.
    OpenProject(u32),
    /// Copies the project with this number.
    CopyProject(u32),
    /// Deletes the project with this number.
    DeleteProject(u32),
    /// Changes the current pattern's length or the signature, asking first when notes no longer
    /// fit (S12).
    Change(Change),
    /// Clears the slot that FX Chain is on and starts this effect there at its defaults, unless
    /// the slot holds it already (S15).
    Effect(Effect),
}

/// The switch to another project while it runs (S7 to S10): what it opens, the project it left and
/// whether the close let go of that one yet (S8).
#[derive(Clone, Copy)]
struct Switch {
    to: To,
    from: u32,
    closed: bool,
}

/// What a switch opens: a listed project, or an empty one under the next number (S10).
#[derive(Clone, Copy)]
enum To {
    Project(u32),
    New(u32),
}

/// An event of `step`, in this order on equal samples.
#[derive(Clone, Copy)]
enum Event {
    Reply(Reply),
    /// The report of an awaited message, with that message's number.
    Heard(u32),
    Input(Stamped),
    Repeat(Button),
    /// A step of the player's repeats, which only the advance to its sample gives, so it redraws
    /// nothing.
    RepeatStep,
}

/// A message on the right of the header: its text and colour, and where a file's name lies in the
/// text, which `draw` shortens with "…" so that the rest of the text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeaderMessage {
    pub text: Label<128>,
    pub color: Color,
    /// The name's first byte and the byte after it, both 0 when the text names no file.
    pub name: (usize, usize),
}

/// What the text that scrolls depends on: when any of it changes, the cursor has landed on
/// something new.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Focus {
    overlay: Option<Button>,
    screen: Screen,
    /// The page that `screen.paged()` shows and the item its cursor is on.
    page: usize,
    item: usize,
    /// The highlighted row of the picker while one is open.
    picker: Option<usize>,
    /// The question while one is open.
    question: Option<Question>,
    /// The page and the item of the NOTE panel's cursor while the panel is open.
    note_panel: Option<(bool, usize)>,
    /// The row under the cursor of SAMPLES or of the sample picker while it shows.
    samples: Option<samples::Row>,
    /// The row of POOL's cursor while POOL shows (S18).
    pool: Option<usize>,
    track: u8,
    pad: Option<u8>,
    sound: Option<SoundNumber>,
}

/// What the main area of STEP or ROLL shows of the current track's notes: one at a time, as only
/// one of the two screens shows (S9).
#[expect(
    clippy::large_enum_variant,
    reason = "the two share the working memory, and the control part never allocates"
)]
enum ShownNotes {
    /// What each cell of STEP's shown lanes holds, by lane and then by column from the view's first
    /// cell (S6), and each lane's notes from before that cell that reach into it.
    Step(
        [[Option<Mark>; GRID_CELLS]; LANES_SHOWN],
        [Option<Mark>; LANES_SHOWN],
    ),
    /// Each pixel of ROLL's shown rows, by row from the top and then from the grid's left line to
    /// its closing line (S9).
    Roll([[RollPixel; ROLL_PIXELS]; LANES_SHOWN]),
}

/// The control part: it turns stamped inputs into numbered messages for the audio part. It keeps
/// the project, the device settings, the library, the held buttons, the notes that are on, whether
/// a preview plays, where the pattern plays, what the screen shows and the header's message, works
/// out the lights and draws the picture.
///
/// The control part does not check the inputs: the browser export and the scene parser keep them
/// in range (`Input`). They are queued in sample order, so for live play and for a complete replay
/// log, the messages leave in nondecreasing `at` order.
pub struct Control {
    inputs: Ring<Stamped, INPUT_QUEUE>,
    /// The (number, sample) records of a replay: the sample at which the audio part applied the
    /// message with that number in the recorded session.
    replay: Ring<(u32, u64), REPLAY_QUEUE>,
    next_number: u32,
    /// The storage request to send once the one out has its reply.
    request: Option<Request>,
    /// The number of the next storage request.
    next_request: u32,
    /// The number of the storage request that is out, until `step` handles its reply.
    out: Option<u32>,
    /// The (sample, reply) replies of the storage, in sample order.
    replies: Ring<(u64, Reply), REPLY_QUEUE>,
    /// The number and kind of each message sent whose report the control part waits for, until
    /// `step` handles its report.
    awaited: [Option<(u32, MessageKind)>; AWAITED],
    /// The (number, sample) reports of awaited messages, each an event at its sample.
    heard: Ring<(u32, u64), AWAITED>,
    started: bool,
    /// The start-up's job until it ends and the opening starts.
    startup: Option<StartUp>,
    /// The opening's job until the project is open (S10).
    opening: Option<Opening>,
    /// The save's job while it runs (S7).
    save: Option<Save>,
    /// Whether the audio part held sounds when the opening began: the factory project's, which
    /// the opening's `ClearSounds` forgets (S18).
    audio_sounds: bool,
    /// The open project's number, its folder `projects/<n>`.
    project_number: u32,
    /// The projects the PROJECT screen lists, read at start-up (S2).
    projects: ProjectList,
    /// What the opening found wrong (S16).
    problems: Problems,
    /// Whether storage holds each slot's current notes under its number (S6).
    written: [bool; budget::PATTERNS],
    /// The fingerprint of the whole `project`, `view` and `settings` files as last read or written
    /// good; none when storage holds no good copy. A good copy is the one renamed to `.prev` (S4);
    /// a project or settings file with none is saved at once (S12, S17), a view file at its lazy
    /// save.
    files: SavedFiles,
    /// The first and the last change since the project was last saved (S5).
    unsaved: Option<(u64, u64)>,
    /// The first change since the view and the settings were last saved.
    unsaved_view: Option<u64>,
    /// The sample before which the header shows the floppy whatever the save does: half a second
    /// after the latest save's first request (`floppy`).
    floppy_until: u64,
    /// The import's job, which takes the dropped files once the project is open.
    import: Import,
    /// The delete's job while it runs: the file it deletes and what it waits for. Deletes run one
    /// at a time and never while the import replaces a file, which waits for a delete that runs,
    /// so the control part waits for at most one `ForgetSample`.
    delete: Option<(FileId, Deleting)>,
    /// The project delete's job while it runs: the project's number and what it waits for, its
    /// turn to send the `Delete` or its reply. No PROJECT action starts meanwhile (`busy`).
    deleting_project: Option<(u32, Deleting)>,
    /// The switch while it runs (S7 to S10).
    switch: Option<Switch>,
    /// The copy of a project while it waits for its turn or runs (S12 to S14).
    copy: Option<ProjectCopy>,
    /// The next save writes the project, the view and the settings at once (S3, S7, S9, S12).
    save_now: bool,
    /// The audio part holds another project's values, so the sending sends every value (S11).
    resend: bool,
    /// The sample of the event at which the import listed a file, and the file, while missing
    /// sounds of its path wait to take it (`relink`).
    relinking: Option<(u64, FileId)>,
    /// The deleted sounds whose `DeleteSound` is still to be sent, oldest first, and the sample of
    /// the event that deleted them: `step` sends them before any later event (S17).
    unsent: Ring<SoundNumber, { budget::POOL_SOUNDS }>,
    unsent_at: u64,
    /// The removal of the notes a LENGTH or SIGNATURE change no longer fits, or of those a clear
    /// or an erase takes, while it runs: `step` runs it before any later event (S15).
    trim: Option<Trim>,
    /// The erases that run (S8).
    erases: [Option<Erasing>; ERASES],
    /// Each ended erase's removal, the sample it is stamped with and the pattern it erased, oldest
    /// first: `step` starts each once no removal runs, before any later event (S11).
    removals: Ring<(Cut, u64, u16), ERASES>,
    library: Library,
    project: Project,
    settings: DeviceSettings,
    buttons: Buttons,
    /// The samples of the latest taps of OK on the tempo, the latest last, of which the first
    /// `tapped` count (S11).
    taps: [u64; 4],
    tapped: u8,
    notes: Notes,
    /// Whether a preview was started since the last stop, which a stop fades out.
    previewing: bool,
    rec: Rec,
    /// Whether the recording pass stores no more notes, as the note memory had no room (S14).
    full: bool,
    /// The notes SHIFT + CANCEL puts back: the version from before the last action, or after an
    /// undo the one it took back (S2).
    kept: Option<Kept>,
    /// Whether the current action began and lasts, so that every change joins it (S1).
    open: bool,
    /// The number of the latest version sent, until its report (S12).
    unreported: Option<u32>,
    /// The samples the platform's output takes to sound what the audio part renders, as the latest
    /// `Input::OutputDelay` said; 0 until one comes (S8).
    output_delay: u16,
    /// The control part's own sequencer, which plays and stops with the audio part's runs, plays
    /// the trees of the versions sent and whose events go nowhere: the lights and the header read
    /// the pattern's playing from it (S20).
    player: Sequencer,
    /// The track, the note, the straight tick and the sample of each repeat step the player gave
    /// while REC was on, oldest first, until they are recorded; a full ring drops the step (S13).
    repeated: Ring<(u8, Note, u64, u64), SOUNDING>,
    /// The pattern the sequencers play, or start at PLAY: the current one, except while a held step
    /// or the NOTE panel keeps the current one after a switch (S8).
    playing: u16,
    /// The pattern waiting to take over while playing.
    queued: Option<u16>,
    /// The pattern the last switch ended and the tick it ended at: a take starting before it goes
    /// there (S11).
    ended: Option<(u16, u64)>,
    /// Whether the waiting pattern only waits because the playing one left the list (S18).
    stand_in: bool,
    /// The moment of the latest version, before which no later version's comes (S18).
    moment: u64,
    /// A bit for each step of the page the step buttons show whose sixteenth a note of the
    /// selected sound starts in, from step 1's bit 0, as the latest step left them (S6).
    step_notes: u16,
    /// What STEP's cells or ROLL's pixels hold, as the latest step that asked for a redraw left
    /// them (S6, S9).
    shown_notes: ShownNotes,
    /// The bar and sixteenth each step button showed when it last went down, on which its tap acts
    /// (S16).
    pressed: [StepCursor; 16],
    /// Where the notes of each step button lie while it is held: the place it showed at its press,
    /// which POSITION moves by as many grid steps as the notes, with notes there or not (S14).
    held: [StepCursor; 16],
    /// The grid steps POSITION and the ticks NUDGE moved each held step's notes since its press
    /// (Groove S13).
    positioned: [i32; STEPS as usize],
    nudged: [i32; STEPS as usize],
    /// The held steps' notes, or the NOTE panel's, as the latest step that asked for a redraw left
    /// them, none while there are none (S13, `summary`).
    held_values: Option<Held>,
    /// The edit of the NOTE strip or panel since its first turn, until a round finds that it no
    /// longer goes on (`end_grab`) or memory runs short and it gives way with undo (`room`).
    grab: Option<Grab>,
    /// Whether the NOTE strip and panel show their second page, the page used last (Groove S9).
    extras_page: bool,
    /// The current pattern and the cell the cursor showed when CANCEL last went down, on which its
    /// tap acts (S11).
    cancel_at: (u16, StepCursor),
    /// The current pattern and the cursor as shown when COPY last went down, in whose bar its tap
    /// copies (S1).
    copy_at: (u16, StepCursor),
    /// What COPY decides while it is held, from the first arrow, pad or T used under it until its
    /// release (S4).
    copying: Option<Copying>,
    /// What the clipboard holds: the tree the latest copy took and what of it was copied (S13), or
    /// the pattern it copied.
    clip: Option<Clipboard>,
    /// The paste that `step` runs before any later event once no version waits for its report
    /// (`next_paste`, S19).
    paste: Option<Paste>,
    /// A bit for each key whose chord has a pitch the selected sound has a note at on the current
    /// track, as the latest step left them while CANCEL decides what a pad does in KEYS mode (S4,
    /// S9); none otherwise.
    key_notes: u16,
    /// A shape being stored from the keys while OK on the Keys page's Shape waits, with the keys
    /// joined so far: it is stored once no pad is held (S15).
    shaping: Option<Option<Chord>>,
    /// Whether REPEAT's latest press came while SHIFT was held, so that while both stay held the
    /// hits keep their repeats running (`keeping`, S14).
    keep_press: bool,
    /// Whether OK on the Repeat page's Keep waits, keeping the repeats of the hits meanwhile as
    /// SHIFT + REPEAT does (answer 3).
    keep_wait: bool,
    /// A bit for each pad that is down, from pad 1's bit 0: its hit sets it and its release clears
    /// it, with a note on or not.
    pads_down: u16,
    /// The bytes that the blocks of the note memory in use cost (`Store::used`), as the latest step
    /// left them: the Dev page shows them.
    note_memory: u64,
    /// The fingerprint and the peaks (`Library::peaks`) of the latest file whose waveform showed
    /// while the audio part could read it. `step` reads them again for a file of another
    /// fingerprint, so a file listed in the place of another never shows that one's picture.
    waveform: Option<([u8; 16], [u16; PICTURE.2 as usize])>,
    view: View,
    /// The message on the right of the header. A later button press clears it (`press`); while
    /// there is none, the import's progress shows there.
    message: Option<HeaderMessage>,
    /// The `until` of the latest step, from its start on.
    now: u64,
    /// The sample of the event after which the cursor last landed on something new: the text
    /// under it scrolls from there.
    landed: u64,
    /// What the cursor was on after the latest event; none before the first.
    focus: Option<Focus>,
    /// Whether a text scrolled in the latest picture (`draw`).
    scrolling: Cell<bool>,
}

impl Control {
    pub const fn new() -> Self {
        Self {
            inputs: Ring::new(),
            replay: Ring::new(),
            next_number: 0,
            request: None,
            next_request: 0,
            out: None,
            replies: Ring::new(),
            awaited: [None; AWAITED],
            heard: Ring::new(),
            started: false,
            startup: Some(StartUp::new()),
            opening: None,
            save: None,
            audio_sounds: false,
            project_number: 0,
            projects: ProjectList::new(),
            problems: Problems::new(),
            written: [false; budget::PATTERNS],
            files: SavedFiles {
                project: None,
                view: None,
                settings: None,
            },
            unsaved: None,
            unsaved_view: None,
            floppy_until: 0,
            import: Import::new(),
            delete: None,
            deleting_project: None,
            switch: None,
            copy: None,
            save_now: false,
            resend: false,
            relinking: None,
            unsent: Ring::new(),
            unsent_at: 0,
            trim: None,
            erases: [None; ERASES],
            removals: Ring::new(),
            library: Library::new(),
            project: Project::factory(),
            settings: DeviceSettings::new(),
            buttons: Buttons::new(),
            taps: [0; 4],
            tapped: 0,
            notes: Notes::new(),
            previewing: false,
            rec: Rec::Off,
            full: false,
            kept: None,
            open: false,
            unreported: None,
            output_delay: 0,
            player: Sequencer::new(),
            repeated: Ring::new(),
            playing: 0,
            queued: None,
            ended: None,
            stand_in: false,
            moment: 0,
            step_notes: 0,
            shown_notes: ShownNotes::Step([[None; GRID_CELLS]; LANES_SHOWN], [None; LANES_SHOWN]),
            pressed: [StepCursor { bar: 0, place: 0 }; 16],
            held: [StepCursor { bar: 0, place: 0 }; 16],
            positioned: [0; STEPS as usize],
            nudged: [0; STEPS as usize],
            held_values: None,
            grab: None,
            extras_page: false,
            cancel_at: (0, StepCursor { bar: 0, place: 0 }),
            copy_at: (0, StepCursor { bar: 0, place: 0 }),
            copying: None,
            clip: None,
            paste: None,
            key_notes: 0,
            shaping: None,
            keep_press: false,
            keep_wait: false,
            pads_down: 0,
            note_memory: 0,
            waveform: None,
            view: View::new(),
            message: None,
            now: 0,
            landed: 0,
            focus: None,
            scrolling: Cell::new(false),
        }
    }

    /// Gives the input back when the queue is full.
    pub fn queue_input(&mut self, input: Stamped) -> Result<(), Stamped> {
        self.inputs.push(input)
    }

    /// Queues the sample at which a recorded session applied the message with this number. The
    /// message then carries that sample as its `at` instead of the sample of its input. Gives the
    /// record back when the queue is full.
    pub fn replay_applied(&mut self, number: u32, sample: u64) -> Result<(), (u32, u64)> {
        self.replay.push((number, sample))
    }

    /// Gives the storage request to send, with its number, once. Requests are numbered from 0, and
    /// the next comes only after `step` has handled the reply to the one before.
    pub fn take_request(&mut self) -> Option<(u32, Request)> {
        if self.out.is_some() {
            return None;
        }
        let request = self.request.take()?;
        let number = self.next_request;
        self.next_request += 1;
        self.out = Some(number);
        Some((number, request))
    }

    /// Queues the storage's reply, stamped with the sample at which it came. Gives it back when
    /// the queue is full.
    pub fn queue_reply(&mut self, sample: u64, reply: Reply) -> Result<(), Reply> {
        self.replies
            .push((sample, reply))
            .map_err(|(_, reply)| reply)
    }

    /// Hears that the audio part applied the message or version with this number at `sample`. The
    /// blocks of the note memory that the version let go of are free once its group is the oldest
    /// that waits (`Store::applied`), and once every version sent is reported a kept tree let go of
    /// is free at once (`unreported`, S12). The report of a message the control part waits for
    /// becomes an event at that sample; others are dropped.
    pub fn applied(&mut self, number: u32, sample: u64, store: &mut Store<'_>) {
        store.applied(number);
        self.unreported.take_if(|&mut latest| latest == number);
        if self
            .awaited
            .iter()
            .flatten()
            .any(|&(awaited, _)| awaited == number)
        {
            self.heard
                .push((number, sample))
                .expect("every heard report holds its message's slot in `awaited`");
        }
    }

    /// Handles the events before `until` in sample order, the storage's replies, the reports of
    /// awaited messages, the queued inputs, the repeats of held buttons and the player's repeat
    /// steps, and returns whether the screen must be redrawn. That is the case on the first step,
    /// whenever it handled an event but a repeat step, whenever the header's patterns or bar
    /// numbers changed since the step before (the current and the waiting pattern, the bar playing
    /// and the bar the step buttons show, `shown_bar`) or REC did (the record dot), whenever the
    /// music's line on STEP or ROLL moved a pixel (`music_x`), whenever, while an erase runs on
    /// STEP or ROLL, the music moved by a pixel's ticks, its line in view or not, as each note it
    /// passes leaves the screen (`erased`) and whenever, while a text scrolls, a pixel's time has
    /// passed since the step before.
    ///
    /// On equal samples a reply goes first, then a report, then an input and then a button's
    /// repeat, so a release at the sample of its button's repeat ends the hold before it, while a
    /// repeat step at an input's sample sounds before the input, as the player advances to each
    /// event's sample before the event. A reply ends the wait for its
    /// request; one to another request does nothing. An event is handled only while the message
    /// queue has room for `MAX_MESSAGES_PER_EVENT` messages and the version queue for
    /// `MAX_VERSIONS_PER_EVENT` versions (S18), and not while fewer than `RESERVE` blocks of the
    /// note memory in `store` are ready and some wait for a version's report (S19). Otherwise the
    /// step stops before it and leaves it and every later event for a later step, which goes on
    /// exactly where this one stopped. Before anything else of each round, an action that nothing
    /// keeps going ends (`going`, S1). Before any later event the missing sounds of a file the
    /// import listed take it, one sound at a time with the same room (`relink`). Before both, the
    /// `DeleteSound`s of deleted sounds go out, oldest first, as far as the queue has room for them
    /// (`delete_sound`, S17), the player forgetting each sound's repeats as the audio part does
    /// (`forget_sound`, S15); while any is left the step handles no event and stops there. After
    /// them and before any later event, the removal of the notes a LENGTH or SIGNATURE change no
    /// longer fits, or of those a clear or an erase takes, makes its moves while the version queue
    /// has room for `MAX_VERSIONS_PER_EVENT` versions (`next_removal`, S15); with fewer than
    /// `RESERVE` blocks free it publishes what it has, and before a removal the step stops while
    /// fewer than `RESERVE` are ready and blocks wait for reports. While it runs the step handles
    /// no event, and while none runs the next ended erase's removal starts (`removals`, S11). After
    /// the removals and before any later event a waiting paste runs (`next_paste`, S19), once no
    /// block waits for a version's report and the queues have room for `MAX_MESSAGES_PER_EVENT`
    /// messages and `MAX_VERSIONS_PER_EVENT` versions; until then, and once after a kept version
    /// gave way for it, the step stops there. The
    /// control part's own sequencer (`player`) advances to each event's sample before the event,
    /// and to `until` once no event is left before it; a step that stops early leaves it at the
    /// last event it handled. Its events go nowhere but its repeat steps while REC is on or armed
    /// and the player plays (`advance_player`), and it keeps the notes that sound. After each
    /// advance a waiting pattern that took over becomes the playing one (`switched`, S1), then an
    /// armed REC whose count-in is over turns on (`count_in_over`, S5) and the takes let go of in
    /// the count-in go in. Each goes in as an event of its own: the event after it waits for room
    /// again. Then the repeat steps heard go in as notes before any later event (`put_repeats`,
    /// S13), also as an event of its own, and the running erases reach the straight tick due there
    /// (`reach_erases`).
    ///
    /// The first step starts the start-up's job, and a reply goes to it with `io`, the I/O buffer,
    /// as its request left it. When the job ends the opening's job starts, and the replies go to it
    /// the same way (`opening_reply`); when its last reply came, it sends the opened project to the
    /// audio part, a part in each round while the message queue has `ROOM` (`send_part`, S18), and
    /// once that is sent the project is open, with the first line of what it found wrong as the
    /// header's message (`Problems::lines`). Until then every input is dropped but a turn of the
    /// volume encoder, an output delay (which the control part keeps) and a drop, whose files wait
    /// for the project.
    /// Then the import's job takes them, and the replies go to it with `io` and `ram`, the sample
    /// RAM; when it ends, its result is the header's message.
    /// A delete's job sends its `Delete` between two of the import's requests (`put_request`), and
    /// that request's reply goes to it (`deleted`). At the step's end a save that is due starts
    /// (`start_save`), and the replies go to it while it runs (`save_reply`), as they go to a copy
    /// while it runs (`copy_reply`).
    ///
    /// After each event every page's cursor is kept on an item that the page shows: a cursor whose
    /// item vanished moves to the nearest item above, where it stays when the item comes back.
    /// After a reply or a report SAMPLES' cursor is kept on its row (`keep_samples_cursor`), as
    /// only the jobs they drive change the library; from the reply that opens the project on, so
    /// that start-up, which lists the library page by page in another order, leaves it on the
    /// first row. While POOL shows, its cursor follows the current track's selection
    /// (`follow_selection`). Unless a step is held or the NOTE panel is open the current pattern
    /// follows the playing one while that is listed, else the waiting one (`follow_pattern`, S8,
    /// S20). Each slot that is not listed and that nothing names lets go of its trees after every
    /// event (`let_go`, S2). STEP's view is kept on the cursor's cell and lane (`keep_step_view`)
    /// and ROLL's on the cursor's row (`keep_roll_view`), also at the end of the step, where
    /// following has moved the cursor's bar with no event. When the cursor has then landed on
    /// something new (`Focus`), the text under it scrolls from that event's sample.
    ///
    /// Last, while the screen's page shows the waveform and the audio part may read the selected
    /// sound's file (`sample_file`), it reads that file's peaks through `tables` from `ram` unless
    /// it holds them already (`waveform`), it works out which steps of the page and bar the step
    /// buttons show (`shown_bar`) start a note of the selected sound (`step_notes`) and it notes
    /// how much of the note memory is in use (`note_memory`). When it returns true it also notes
    /// the held steps' or the NOTE panel's notes as the strip shows them (`held_values`), while
    /// STEP shows what the cells of the shown lanes hold and while ROLL shows the colour of each
    /// pixel of its shown rows (`shown_notes`): every note of the current track, those of the
    /// other sounds first and the selected sound's on top, each from the pixel of its start to the
    /// pixel of its end (S7). The step buttons, STEP and ROLL leave out the notes an erase silenced
    /// until its removal lands (`erased`, answer 4).
    #[expect(
        clippy::too_many_arguments,
        reason = "the control part writes two queues and reads and writes three memories"
    )]
    pub fn step(
        &mut self,
        until: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        io: &mut [u8],
        tables: &Tables,
        ram: &SampleRam,
        store: &mut Store<'_>,
    ) -> bool {
        let first = !core::mem::replace(&mut self.started, true);
        if first && let Some(startup) = &self.startup {
            self.request = Some(startup.request(&self.library));
        }
        let mut redraw = first;
        let header = |control: &Self, sample| {
            (
                (control.project.pattern, control.queued),
                control.shown_bar(sample),
                control.player.at(sample).map(|(bar, _)| bar),
                control.music_x(sample),
                control.rec,
                control.floppy(sample),
                (matches!(control.view.screen, Screen::Step | Screen::Roll)
                    && control.erases.iter().any(Option::is_some))
                .then(|| control.player.at(sample))
                .flatten()
                .map(|(_, place)| place * CELL as u32 / control.column()),
            )
        };
        let shown = header(self, self.now);
        let before = core::mem::replace(&mut self.now, until);
        loop {
            // Before this round's changes, so that a tap and the takes of the first beat after it
            // are two actions.
            self.open &= self.going();
            self.end_grab(store);
            while messages.free() > 0
                && let Some(sound) = self.unsent.pop()
            {
                self.player.forget_sound(sound);
                self.notes.drop_ended(&self.player);
                self.send(self.unsent_at, MessageKind::DeleteSound { sound }, messages);
            }
            if self.trim.is_none()
                && let Some((cut, sample, pattern)) = self.removals.pop()
            {
                self.trim = Some(Trim::new(cut, sample, pattern));
            }
            if self.trim.is_some() {
                if versions.free() < MAX_VERSIONS_PER_EVENT
                    || self.next_removal(versions, store).is_break()
                {
                    break;
                }
                redraw = true;
                continue;
            }
            if self.paste.is_some() {
                if store.waiting()
                    || messages.free() < MAX_MESSAGES_PER_EVENT
                    || versions.free() < MAX_VERSIONS_PER_EVENT
                    || self.next_paste(messages, versions, store).is_break()
                {
                    break;
                }
                redraw = true;
                continue;
            }
            if self.unsent.peek().is_some()
                || messages.free() < MAX_MESSAGES_PER_EVENT
                || versions.free() < MAX_VERSIONS_PER_EVENT
                || store.ready() < RESERVE && store.waiting()
            {
                break;
            }
            // While the room for a part is short, the events below go on, and are dropped.
            if let Some(&Opening::Sending { sample, part }) = self.opening.as_ref()
                && messages.free() >= ROOM
            {
                self.opening = self
                    .send_part(part, sample, messages, versions, store)
                    .map(|part| Opening::Sending { sample, part });
                if self.opening.is_none() {
                    self.opened(sample, messages);
                    redraw = true;
                }
                continue;
            }
            // The audio part holds the sounds of the project that opens only once it is sent.
            if self.relinking.is_some() && self.opening.is_none() {
                self.relink(messages);
                redraw = true;
                continue;
            }
            // Once its save ended good; no paste, trim, removal or unsent message runs here (S8).
            if let Some(switch) = self.switch
                && !self.save_now
                && self.save.is_none()
                && self.opening.is_none()
            {
                if !switch.closed {
                    self.close(until, versions, store);
                    self.switch = Some(Switch {
                        closed: true,
                        ..switch
                    });
                    redraw = true;
                    continue;
                }
                // A request out or waiting is another job's, whose reply would reach the opening,
                // and the blocks of the project left are free before the next one is read (S8).
                if self.out.is_none() && self.request.is_none() && !store.waiting() {
                    let opening = match switch.to {
                        To::Project(number) => self.open_project(number),
                        To::New(number) => self.open_new(number, until),
                    };
                    let _ = self.wait_for(Some(opening), io);
                }
            }
            let events = [
                self.replies
                    .peek()
                    .map(|(sample, reply)| (sample, Event::Reply(reply))),
                self.heard
                    .peek()
                    .map(|(number, sample)| (sample, Event::Heard(number))),
                self.inputs
                    .peek()
                    .map(|stamped| (stamped.sample, Event::Input(stamped))),
                self.buttons
                    .next_repeat()
                    .map(|(sample, button)| (sample, Event::Repeat(button))),
                self.player
                    .next_repeat()
                    .map(|sample| (sample, Event::RepeatStep)),
            ];
            // Of equal samples `min_by_key` keeps the first.
            let Some((sample, event)) = events
                .into_iter()
                .flatten()
                .filter(|&(sample, _)| sample < until)
                .min_by_key(|&(sample, _)| sample)
            else {
                self.advance_player(until, store);
                if self.switched(until, messages, versions, store) {
                    continue;
                }
                // No event waits for room here: only the takes that went in hold the steps back.
                if !self.count_in_over(until, versions, store) {
                    self.put_repeats(until, versions, store);
                }
                self.reach_erases(until);
                break;
            };
            self.advance_player(sample, store);
            if self.switched(sample, messages, versions, store)
                || self.count_in_over(sample, versions, store)
                || self.put_repeats(sample, versions, store)
            {
                continue;
            }
            self.reach_erases(sample);
            match event {
                Event::Reply(reply) => {
                    self.replies.pop();
                    if self.out.take_if(|&mut out| out == reply.number).is_some() {
                        if let Some(startup) = &mut self.startup {
                            match startup.reply(reply, io, &mut self.library, tables) {
                                ControlFlow::Continue(()) => {
                                    self.request = Some(startup.request(&self.library));
                                }
                                ControlFlow::Break(()) => {
                                    self.problems.library =
                                        startup.result().map(|text| HeaderMessage {
                                            text,
                                            color: RECORD,
                                            name: (0, 0),
                                        });
                                    self.startup = None;
                                    self.start_opening(io);
                                }
                            }
                        } else if self.opening.is_some() {
                            if self
                                .opening_reply(reply, sample, io, store, messages)
                                .is_break()
                            {
                                self.opened(sample, messages);
                            }
                        } else if self.save.is_some() {
                            self.save_reply(reply, io, store);
                        } else if self.copying() {
                            self.copy_reply(reply, io);
                        } else if let Some((file, Deleting::Reply)) = self.delete {
                            self.deleted(file, tables);
                        } else if let Some((number, Deleting::Reply)) = self.deleting_project {
                            self.project_deleted(number);
                        } else if self.import.running() {
                            if let ControlFlow::Break(result) =
                                self.import.reply(reply, io, ram, &mut self.library, tables)
                            {
                                self.message = Some(result);
                            }
                            self.follow_import(sample, messages);
                        }
                    }
                }
                Event::Heard(number) => {
                    self.heard.pop();
                    let slot = self
                        .awaited
                        .iter_mut()
                        .find(|slot| slot.is_some_and(|(awaited, _)| awaited == number))
                        .expect("every heard report holds its message's slot in `awaited`");
                    match slot.take() {
                        Some((_, MessageKind::UseTable { .. })) => {
                            // SAFETY: only a `Listed::Packed` sends a `UseTable`, so this is the
                            // report of the latest.
                            #[allow(unsafe_code)]
                            let waited = unsafe { self.import.applied(&mut self.library, tables) };
                            if waited {
                                self.follow_import(sample, messages);
                            }
                        }
                        // The audio part let go of the file the delete deletes.
                        Some((_, MessageKind::ForgetSample { file })) if self.delete.is_some() => {
                            self.delete = Some((file, Deleting::Turn));
                            self.put_request();
                        }
                        Some((_, MessageKind::ForgetSample { .. })) => {
                            // SAFETY: no delete runs while the import replaces a file, so this is
                            // the report of the `ForgetSample` of the file it replaces.
                            #[allow(unsafe_code)]
                            unsafe {
                                self.import.list_written(&mut self.library, tables);
                            }
                            self.follow_import(sample, messages);
                        }
                        _ => unreachable!(
                            "the control part waits only for `UseTable`s and `ForgetSample`s"
                        ),
                    }
                }
                Event::Input(stamped) => {
                    self.inputs.pop();
                    let open =
                        self.startup.is_none() && self.opening.is_none() && self.switch.is_none();
                    if open && !matches!(stamped.input, Input::OutputDelay { .. }) {
                        self.unsaved_at(sample);
                        self.unsaved_view.get_or_insert(sample);
                    }
                    if open
                        || matches!(
                            stamped.input,
                            Input::EncoderTurn {
                                encoder: VOLUME,
                                ..
                            } | Input::Dropped { .. }
                                | Input::OutputDelay { .. }
                        )
                    {
                        self.input(stamped, messages, versions, store);
                    } else {
                        // A hold that began before a switch ends without acting, so that no
                        // button stays held and no note sounds after it.
                        match stamped.input {
                            Input::ButtonRelease { button } => {
                                self.buttons.release(button, sample);
                            }
                            Input::PadRelease { pad } => {
                                self.end(Source::Pad(pad), sample, messages, versions, store);
                            }
                            Input::NoteOff { note } => {
                                self.end(Source::Midi(note), sample, messages, versions, store);
                            }
                            _ => {}
                        }
                    }
                }
                Event::Repeat(button) => {
                    // Each repeat makes the same move as the press.
                    // A switch drops it, as it drops the inputs (S7).
                    if self.switch.is_none() {
                        self.nudge(button, sample, messages, versions, store);
                    }
                    self.buttons.repeated(button);
                }
                Event::RepeatStep => continue,
            }
            if self.startup.is_none() && matches!(event, Event::Reply(_) | Event::Heard(_)) {
                self.keep_samples_cursor();
            }
            for screen in Screen::ALL {
                for (page, def) in self.pages(screen).iter().enumerate() {
                    self.view.keep_cursor(screen, page, def.items.len());
                }
            }
            self.follow_selection();
            self.follow_pattern(store);
            self.let_go(store);
            self.keep_step_view(sample);
            self.keep_roll_view(store);
            let paged = self.view.screen.paged();
            let track = self.track();
            let focus = Some(Focus {
                overlay: self.overlay(),
                screen: self.view.screen,
                page: self.shown_page(paged),
                item: self.cursor(paged).item,
                picker: self.view.picker.map(|(_, highlight)| highlight.item),
                question: self.view.question,
                note_panel: self
                    .view
                    .note_panel
                    .map(|panel| (self.extras_page, panel.item)),
                samples: match self.view.picker {
                    Some((Picker::Sample(_), _)) => self.view.sample_picker.on,
                    _ => self
                        .view
                        .samples
                        .on
                        .filter(|_| self.view.screen == Screen::Samples),
                },
                pool: (self.view.screen == Screen::Pool).then_some(self.view.pool.cursor.item),
                track: self.project.track,
                pad: track.selected_pad,
                sound: track.selected_sound,
            });
            if focus != self.focus {
                self.focus = focus;
                self.landed = sample;
            }
            redraw = true;
        }
        self.start_save(until, io);
        self.keep_step_view(until);
        self.keep_roll_view(store);
        if self.page(self.view.screen).and_then(|page| page.picture) == Some(Picture::Waveform)
            && let Some(audio) = self.sample_file()
        {
            let fingerprint = self.library.file(audio.file).fingerprint;
            if self
                .waveform
                .as_ref()
                .is_none_or(|(held, _)| *held != fingerprint)
            {
                self.waveform = Some((fingerprint, self.library.peaks(audio.file, tables, ram)));
            }
        }
        let (bar, first) = (self.shown_bar(until), self.view.steps.place / 480 / 16 * 16);
        self.step_notes = self.track().selected_sound.map_or(0, |sound| {
            store
                .reader()
                .notes(
                    self.project.patterns[usize::from(self.project.pattern)].tracks
                        [usize::from(self.project.track)],
                    Key::at(bar, first * 480),
                )
                .take_while(|note| {
                    note.key()
                        < Key::at(
                            bar,
                            (first + 16).min(self.project.signature.sixteenths() as u16) * 480,
                        )
                })
                .filter(|note| note.sound == sound && !self.erased(note, until))
                .fold(0, |steps, note| steps | 1 << (note.place / 480 - first))
        });
        // shortcut: reads the whole track every round while CANCEL is held in KEYS mode; keep a
        // per-pitch count if a long pattern makes it slow on the device.
        let (track, keyboard) = (self.track(), self.keyboard());
        self.key_notes = match (self.holder(), track.mode, track.selected_sound) {
            (Some(Holder::Cancel), PadMode::Keys, Some(sound)) => {
                let pitches = store
                    .reader()
                    .notes(self.track_tree(), Key::at(0, 0))
                    .filter(|note| note.sound == sound)
                    .fold(0u128, |pitches, note| pitches | 1 << note.pitch);
                (0..12)
                    .filter(|&pad| {
                        keyboard.chord(pad).is_some_and(|chord| {
                            chord.pitches().any(|pitch| pitches >> pitch & 1 == 1)
                        })
                    })
                    .fold(0, |keys, pad| keys | 1 << pad)
            }
            _ => 0,
        };
        self.note_memory = store.used();
        // shortcut: a scrolling text also redraws each pixel time during its pause, an identical
        // picture; compare offsets if the hardware's redraw cost matters.
        let pixels = |sample: u64| sample.saturating_sub(self.landed) / SCROLL_PIXEL;
        redraw |= self.scrolling.get() && pixels(until) != pixels(before);
        redraw |= header(self, until) != shown;
        if redraw {
            self.held_values = self.summary(store);
        }
        if redraw && self.view.screen == Screen::Step {
            let signature = self.project.signature;
            let bars = self.project.patterns[usize::from(self.project.pattern)].bars;
            let view = self.view.step_view;
            let column = self.column();
            let first_cell = view.first_tick / column;
            let columns = self.step_columns().1;
            // The sound each shown lane shows: none on a copy lane or an empty pad's.
            let mut sounds = [None; LANES_SHOWN];
            for (sound, lane) in sounds.iter_mut().zip(self.lanes().skip(view.first_lane)) {
                *sound = match lane {
                    Lane::Pad(pad) if self.copy_of(pad).is_some() => None,
                    lane => self.lane_sound(lane),
                };
            }
            let mut marks = [[None::<Mark>; GRID_CELLS]; LANES_SHOWN];
            let mut from_left = [None::<Mark>; LANES_SHOWN];
            // shortcut: reads every note before the view to find the ones that reach into it, as
            // ROLL does; keep each track's longest note if the device's redraw time matters.
            for note in store.reader().notes(self.track_tree(), Key::at(0, 0)) {
                // A note marks the column it starts in, at every grid (S7).
                let cell = cell_of(
                    StepCursor {
                        bar: note.bar,
                        place: note.place,
                    },
                    signature,
                    column,
                );
                if cell >= first_cell + columns {
                    break;
                }
                let Some(row) = sounds.iter().position(|&sound| sound == Some(note.sound)) else {
                    continue;
                };
                if self.erased(&note, until) {
                    continue;
                }
                // A note from before the view counts from the view's first tick.
                let (mark, from, start) = match cell.checked_sub(first_cell) {
                    Some(shown) => (
                        &mut marks[row][shown as usize],
                        cell,
                        note.place % column as u16,
                    ),
                    None => (&mut from_left[row], first_cell, 0),
                };
                let end =
                    u16::try_from(note_end(note, bars, signature).saturating_sub(from * column))
                        .unwrap_or(u16::MAX);
                // One that ends too close to the grid's left line for its tail to draw a pixel
                // shows nothing.
                if cell < first_cell && pixel(u32::from(end), column) < NOTE_X {
                    continue;
                }
                *mark = Some(match *mark {
                    None => Mark {
                        velocity: note.velocity,
                        count: 1,
                        start,
                        end,
                        hits: note.extras.hits,
                        short: note.extras.condition != 0,
                    },
                    Some(before) => Mark {
                        velocity: before.velocity.max(note.velocity),
                        count: before.count.saturating_add(1),
                        start: before.start.min(start),
                        end: before.end.max(end),
                        hits: before.hits,
                        short: before.short && note.extras.condition != 0,
                    },
                });
            }
            self.shown_notes = ShownNotes::Step(marks, from_left);
        }
        if redraw && self.view.screen == Screen::Roll {
            let signature = self.project.signature;
            let bars = self.project.patterns[usize::from(self.project.pattern)].bars;
            let column = self.column();
            let first_cell = self.view.step_view.first_tick / column;
            let left = grid_left(ROLL_COLUMNS);
            // The x of a tick of the grid, in layout ticks (S7). It starts at the left line of the
            // tick's cell and adds its ticks into the cell, `column` ticks to `CELL` px.
            let x = |tick: u32| {
                left + CELL * ((tick / column) as i32 - first_cell as i32)
                    + pixel(tick % column, column)
            };
            let closing =
                left + CELL * ROLL_COLUMNS.min(cells(bars, signature, column) - first_cell) as i32;
            let mut pixels = [[RollPixel::NONE; ROLL_PIXELS]; LANES_SHOWN];
            // The other sounds' notes first, then the selected sound's on top (S7).
            for on_top in [false, true] {
                // shortcut: reads every note before the view to find the ones that reach into it;
                // keep each track's longest note if the device's redraw time matters.
                for note in store.reader().notes(self.track_tree(), Key::at(0, 0)) {
                    let cell = cell_of(
                        StepCursor {
                            bar: note.bar,
                            place: note.place,
                        },
                        signature,
                        column,
                    );
                    if cell >= first_cell + ROLL_COLUMNS {
                        break;
                    }
                    let Some(row) = self
                        .view
                        .roll
                        .top
                        .checked_sub(note.pitch)
                        .map(usize::from)
                        .filter(|&row| row < LANES_SHOWN)
                    else {
                        continue;
                    };
                    if (Some(note.sound) == self.track().selected_sound) != on_top
                        || self.erased(&note, until)
                    {
                        continue;
                    }
                    let end = x(note_end(note, bars, signature));
                    // A note from before the view runs in from the grid's left line once it reaches
                    // into the view, and a block that would cross the closing line ends on it.
                    let first = if cell >= first_cell {
                        (x(cell * column + u32::from(note.place) % column) + NOTE_X)
                            .min(closing - NOTE_WIDTH + 1)
                    } else if end > left {
                        left
                    } else {
                        continue;
                    };
                    let last = (end.min(closing) - NOTE_X).max(first + NOTE_WIDTH - 1);
                    // Where hit `hit` begins, placed as the note's first pixel is (S15).
                    let hits = u32::from(note.extras.hits);
                    let begin = |hit: u32| {
                        let tick = u32::from(note.bar) * signature.bar_ticks()
                            + u32::from(note.place)
                            + hit * note.length / hits;
                        let at = StepCursor {
                            bar: (tick / signature.bar_ticks()) as u16,
                            place: (tick % signature.bar_ticks()) as u16,
                        };
                        x(layout(at, signature)) + NOTE_X
                    };
                    // The bar breaks before each later hit, leaving the pixel before it out, when
                    // every hit keeps at least 1 px of the whole note, not only of the view's part.
                    let parts = if (1..hits).all(|hit| begin(hit) - 2 >= begin(hit - 1))
                        && begin(hits - 1) <= (end - NOTE_X).max(begin(0) + NOTE_WIDTH - 1)
                    {
                        hits
                    } else {
                        1
                    };
                    for part in 0..parts {
                        let from = if part == 0 {
                            first
                        } else {
                            begin(part).max(first)
                        };
                        let to = if part + 1 < parts {
                            (begin(part + 1) - 2).min(last)
                        } else {
                            last
                        };
                        if from <= to {
                            pixels[row][(from - left) as usize..=(to - left) as usize].fill(
                                RollPixel::new(
                                    sound_color(note.sound, note.velocity, on_top),
                                    note.extras.condition != 0,
                                ),
                            );
                        }
                    }
                }
            }
            self.shown_notes = ShownNotes::Roll(pixels);
        }
        redraw
    }

    /// The lights as the state of the control part has them.
    ///
    /// A pad is lit from its own hit to its release, whatever changes meanwhile: the mode, the
    /// octave or the track. Otherwise the pads show the current track. In PADS mode the selected
    /// pad is lit. So is every pad a MIDI note on was hit as. So is every pad whose sound has a
    /// note of the current track sounding in the pattern (S13). In KEYS mode pad 1, the root, is
    /// lit and so is the pad that plays each pitch with a MIDI note on or that the pattern sounds
    /// on the current track in the selected sound, if one does (S13). The pads of the current
    /// track's kept repeats blink with the beat in place of their own light: in PADS mode the kept
    /// pads, in KEYS mode the pads of the kept arpeggio's keys, each counting from its repeat's
    /// first step while stopped (`Repeating::since`, S16). While CANCEL or COPY
    /// decides what a pad does (`holder`), the pads it would point at blink with the beat in place
    /// of their own light: in PADS mode those whose sound has notes on the current track, in KEYS
    /// mode under CANCEL the keys of the selected sound's notes (`key_notes`) and under COPY every
    /// key while it has notes there (S4, S5). Under COPY a pad whose sound the pads have collected
    /// is lit without blinking, and so is every key once the selected sound is in; after a T or an
    /// arrow no pad blinks (`copying`, S5). T1 to T4 light the current track, a muted one's
    /// blinking instead (`BLINK_SLOW`, S6), PADS/KEYS lights in KEYS mode and ROLL while ROLL
    /// shows. While MENU or PAGE is held, the steps of the screens or pages that exist light: the
    /// steps whose tiles are not empty. While SHIFT is held without them, steps 1 to 16 light those
    /// of the first 16 listed patterns with a note on any track and the playing one, while the
    /// waiting one blinks with the beat instead (S12). Otherwise the steps of the page the step
    /// buttons show light where a note of the selected sound starts (`step_notes`), and while
    /// playing the step the music is in, on that page of the bar the buttons show (`shown_bar`), is
    /// flipped (S6).
    /// REC lights while on and, while armed, for the first half of each beat: during the count-in
    /// the clicks' beats and while stopped those of the run from the press that armed it (S7).
    /// PLAY lights while playing (S10), TEMPO while the metronome is on (S9) and REPEAT while the
    /// current track's REPEAT is on.
    pub fn lights(&self) -> Lights {
        let track = self.track();
        let midi = self
            .notes
            .midi()
            .filter(|note| note.track == self.project.track);
        let sounding = self
            .player
            .sounding()
            .filter(|note| note.track == self.project.track);
        let mut lights = Lights(0);
        for (t, track) in (0..).zip(&self.project.tracks) {
            let on = if track.muted() {
                self.now % BLINK_SLOW < BLINK_SLOW / 2
            } else {
                t == self.project.track
            };
            if on {
                lights.light(Lights::TRACK + u32::from(t));
            }
        }
        for pad in self.notes.held_pads() {
            lights.light(Lights::PAD + u32::from(pad));
        }
        match track.mode {
            PadMode::Pads => {
                for pad in track
                    .selected_pad
                    .into_iter()
                    .chain(midi.filter_map(|note| note.pad))
                    .chain(sounding.flat_map(|note| {
                        (0..PADS).filter(|&pad| track.pads[usize::from(pad)] == Some(note.sound))
                    }))
                {
                    lights.light(Lights::PAD + u32::from(pad));
                }
            }
            PadMode::Keys => {
                lights.light(Lights::PADS_KEYS);
                lights.light(Lights::PAD);
                let keyboard = self.keyboard();
                for pad in midi
                    .map(|note| note.chord.pitch)
                    .chain(
                        sounding
                            .filter(|note| Some(note.sound) == track.selected_sound)
                            .map(|note| note.pitch),
                    )
                    .filter_map(|pitch| keyboard.pad(pitch))
                {
                    lights.light(Lights::PAD + u32::from(pad));
                }
            }
        }
        let blink_kept = |lights: &mut Lights, id: RepeatId, pads: u64| {
            if let Some(running) = self.player.repeating(id).filter(|running| running.kept) {
                lights.0 &= !(pads << Lights::PAD);
                if self.beat_blink(Run {
                    anchor: running.since,
                    tick: 0,
                    tempo: self.project.tempo,
                }) {
                    lights.0 |= pads << Lights::PAD;
                }
            }
        };
        let current = self.project.track;
        match track.mode {
            PadMode::Pads => {
                for pad in 0..PADS {
                    blink_kept(
                        &mut lights,
                        RepeatId::Pad {
                            track: current,
                            pad,
                        },
                        1 << pad,
                    );
                }
            }
            PadMode::Keys => {
                let arp = RepeatId::Arp {
                    track: current,
                    kept: true,
                };
                let keyboard = self.keyboard();
                blink_kept(
                    &mut lights,
                    arp,
                    self.player
                        .repeat_keys(arp)
                        .iter()
                        .filter_map(|key| keyboard.pad(key.pitch))
                        .fold(0, |pads, pad| pads | 1 << pad),
                );
            }
        }
        if let Some(holder @ (Holder::Cancel | Holder::Copy)) = self.holder()
            && matches!(self.copying, None | Some(Copying::Pads(_)))
        {
            let pads_of = |of: &dyn Fn(Option<SoundNumber>) -> bool| match track.mode {
                PadMode::Pads => (0..PADS)
                    .filter(|&pad| of(track.pads[usize::from(pad)]))
                    .fold(0, |pads, pad| pads | 1 << pad),
                PadMode::Keys if of(track.selected_sound) => (1 << PADS) - 1,
                PadMode::Keys => 0,
            };
            let pointed = match (track.mode, holder) {
                (PadMode::Keys, Holder::Cancel) => self.key_notes,
                _ => pads_of(&|sound: Option<SoundNumber>| {
                    sound
                        .and_then(|sound| self.project.pool.get(sound))
                        .is_some_and(|sound| sound.on_tracks[usize::from(self.project.track)] > 0)
                }),
            };
            let pressed = self
                .buttons
                .pressed_at(if holder == Holder::Cancel {
                    Button::Cancel
                } else {
                    Button::Copy
                })
                .expect("the holder is held");
            lights.0 &= !(u64::from(pointed) << Lights::PAD);
            // shortcut: a tempo change while CANCEL or COPY is held shifts the blink's phase, as
            // its run is rebuilt from the press at the current tempo on every call; keep a retimed
            // run as REC armed does if it shows.
            if self.beat_blink(Run {
                anchor: pressed,
                tick: 0,
                tempo: self.project.tempo,
            }) {
                lights.0 |= u64::from(pointed) << Lights::PAD;
            }
            lights.0 |= u64::from(pads_of(&|sound: Option<SoundNumber>| {
                matches!(&self.copying, Some(Copying::Pads(set))
                    if sound.is_some_and(|sound| set.contains(&self.project.pool, sound)))
            })) << Lights::PAD;
        }
        if self.view.screen == Screen::Roll {
            lights.light(Lights::ROLL);
        }
        if let Some(tiles) = self.tiles() {
            for (step, tile) in tiles.iter().enumerate() {
                if tile.state != TileState::Empty {
                    lights.light(Lights::STEP + step as u32);
                }
            }
        } else if self.buttons.is_held(Button::Shift) {
            for (step, _) in (0..)
                .zip(self.project.list.slots().take(16))
                .filter(|&(_, slot)| {
                    if Some(slot) == self.queued {
                        self.player.run().is_some_and(|run| self.beat_blink(run))
                    } else {
                        slot == self.playing
                            || self.project.patterns[usize::from(slot)]
                                .tracks
                                .iter()
                                .any(|tree| tree.0.is_some())
                    }
                })
            {
                lights.light(Lights::STEP + step);
            }
        } else {
            lights.0 |= u64::from(
                self.step_notes
                    ^ self
                        .player
                        .at(self.now)
                        .filter(|&(bar, place)| {
                            bar == self.shown_bar(self.now)
                                && place / PAGE_TICKS
                                    == u32::from(self.view.steps.place) / PAGE_TICKS
                        })
                        .map_or(0, |(_, place)| 1 << (place / 480 % 16)),
            ) << Lights::STEP;
        }
        if match self.rec {
            Rec::Off => false,
            Rec::Armed(run) => self.beat_blink(run),
            Rec::On => true,
        } {
            lights.light(Lights::REC);
        }
        if self.player.run().is_some() {
            lights.light(Lights::PLAY);
        }
        if self.settings.get(METRONOME.id) == 1 {
            lights.light(Lights::TEMPO);
        }
        if track.value(REPEAT.id) == 1 {
            lights.light(Lights::REPEAT);
        }
        lights
    }

    /// Whether a light that blinks with the beat is on: with the music's beat while playing,
    /// otherwise on for the first half of each beat of `run`, whose start is the light's press.
    fn beat_blink(&self, run: Run) -> bool {
        if self.player.run().is_some() {
            return self.player.beat_on(self.now);
        }
        let signature = self.project.signature;
        let beat = u64::from(signature.bar_ticks() / u32::from(signature.beats));
        (run.first_tick_after(self.now) - 1) % beat < beat / 2
    }

    /// Handles one input. Every input reaches its action here.
    fn input(
        &mut self,
        Stamped { sample, input }: Stamped,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        match input {
            Input::PadHit { pad, velocity } => {
                self.buttons.used();
                self.pads_down |= 1 << pad;
                self.hit(
                    Source::Pad(pad),
                    pad,
                    self.keyboard().chord(pad),
                    velocity,
                    sample,
                    messages,
                    versions,
                    store,
                );
            }
            // A MIDI note is no control of the device, so it uses no held button, except one that
            // adds or removes notes under held steps (`hit`) and CANCEL or COPY, which it uses
            // when it points under them (`buttons.used()`), so their release is no tap, and REPEAT
            // when it repeats under it (`hit`). In KEYS
            // mode it plays its own pitch from C0 to B8, whatever the key and scale (S10), and
            // others are ignored.
            Input::NoteOn { note, velocity }
                if self.track().mode == PadMode::Pads || (12..=119).contains(&note) =>
            {
                self.hit(
                    Source::Midi(note),
                    note % PADS,
                    Some(Chord::note(note)),
                    velocity,
                    sample,
                    messages,
                    versions,
                    store,
                );
            }
            Input::PadRelease { pad } => {
                self.end(Source::Pad(pad), sample, messages, versions, store)
            }
            Input::NoteOff { note } => {
                self.end(Source::Midi(note), sample, messages, versions, store)
            }
            Input::ButtonPress { button } => self.press(button, sample, messages, versions, store),
            Input::ButtonRelease { button } => {
                self.release(button, sample, messages, versions, store)
            }
            Input::EncoderTurn { encoder, clicks } => {
                self.buttons.used();
                // Under MENU or PAGE and while a picker or a question is open a turn of encoders 1
                // to 4 is dropped. The volume acts as usual there, and SHIFT does not make its
                // click fine.
                if encoder == VOLUME {
                    self.turn(OUTPUT_VOLUME.id, i32::from(clicks), false, sample, messages);
                } else if self.overlay().is_none()
                    && self.view.picker.is_none()
                    && self.view.question.is_none()
                    && let Some(item) = self.reach(encoder)
                {
                    if self.note_items().contains(&item) {
                        self.turn_held(item.kind, i32::from(clicks), sample, versions, store);
                    } else {
                        self.change(item, i32::from(clicks), sample, messages);
                    }
                }
            }
            // The drop's files join the import, whose new progress replaces the message.
            Input::Dropped { files } => {
                self.import.add(files);
                self.message = None;
                self.start_import(sample, messages);
            }
            // The output delay is no control of the device: it clears no message and uses no held
            // button.
            Input::OutputDelay { samples } => self.output_delay = samples,
            Input::PadPressure { pad, pressure } => {
                self.pressure(Some(Source::Pad(pad)), pressure, sample, messages, store);
            }
            Input::NotePressure { note, pressure } => {
                self.pressure(Some(Source::Midi(note)), pressure, sample, messages, store);
            }
            Input::ChannelPressure { pressure } => {
                self.pressure(None, pressure, sample, messages, store)
            }
            Input::NoteOn { .. } => {}
        }
    }

    /// A hit from `source`. In PADS mode it hits `pad`: it plays the pad's sound at its own pitch,
    /// C4 for a synth, where it sounds unchanged, and its Root note for a sample sound, where it
    /// sounds as recorded (S2), and selects the pad and its sound unless a picker, a question or
    /// the NOTE panel is open, as a new selection would change what it is for, or a step is held;
    /// a selected pad lands POOL's cursor (`land_on_selection`). While CANCEL or COPY decides what
    /// a pad does (`holder`) it only points: it plays, selects, records and lands nothing and sets
    /// no last key, and it uses the held buttons, so their release is no tap. Under CANCEL while
    /// stopped it asks to clear the notes of the sound it points at on the current track, a key's
    /// only at its chord's pitches (`ask_clear`, S6, S9), and while playing it erases them as the
    /// music passes (`erase`, S8). Under COPY, unless a T or an arrow decided first, it adds the
    /// sound it points at to the sounds COPY's release copies when the sound has notes on the
    /// current track (`copying`, S3, S4). In KEYS mode a pad past B8 has no `key` and does nothing
    /// at all: it points, plays, edits and sets no last key (S4). Otherwise it is the key of the
    /// chord `key`: that becomes the last key played, and it plays the selected sound at each of
    /// its pitches, a `NoteOn` for each by the IDs `Notes::start` gives (S6). With no sound it
    /// plays nothing, and neither does a source that has a note on already. Its note plays the
    /// sound's `note_engine`. With a step held and no picker, question or NOTE panel open, what
    /// sounds also goes in or out of each held step's notes (`toggle_held`, S15), and that uses the
    /// held buttons, a MIDI note too; otherwise its note records what it plays while REC is on
    /// (`take`, S9). With no picker, question or NOTE panel open and no step held, while a shape is
    /// being stored (`shaping`) a pad is a key as in KEYS mode, in PADS mode too, where it selects
    /// nothing and the track stays in PADS mode: it plays its key's note alone, which joins the keys
    /// unless the shape would grow too wide or too full (`Chord::with`, S15), and past B8 it does
    /// nothing. A MIDI note never joins (S10). Otherwise, while hits on the current track repeat
    /// (`repeating`, S3), it plays no note and takes nothing to record: its source holds a repeat
    /// (`Plays::Repeat`), in PADS mode the pad's, which it starts or holds at the hit's velocity
    /// (S5), in KEYS mode the track's held arpeggio, which it starts or joins with its key (S6),
    /// and a MIDI note uses a held REPEAT. While keeping (`keeping`, S14) hits repeat too, and the
    /// repeat a hit starts or holds is kept, in KEYS mode the track's kept arpeggio; but a pad
    /// whose repeat is kept stops it and sounds nothing, and a key stops the kept arpeggio while
    /// none of its keys is held, as does each key pressed until the stopping ones are up, starting
    /// nothing (`Plays::Stopped`), an empty pad or a key with no sound selected too.
    #[expect(
        clippy::too_many_arguments,
        reason = "a hit writes the message queue, the version queue and the note memory"
    )]
    fn hit(
        &mut self,
        source: Source,
        pad: u8,
        mut key: Option<Chord>,
        velocity: u8,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if self.track().mode == PadMode::Keys && key.is_none() {
            return;
        }
        let holder = self.holder();
        if matches!(holder, Some(Holder::Cancel | Holder::Copy)) {
            self.buttons.used();
            let track = self.track();
            let pointed = match track.mode {
                PadMode::Pads => track.pads[usize::from(pad)].map(|sound| (sound, None)),
                PadMode::Keys => track.selected_sound.map(|sound| (sound, key)),
            };
            if holder == Some(Holder::Copy) {
                if let Copying::Pads(set) =
                    self.copying.get_or_insert(Copying::Pads(SoundSet::new()))
                    && let Some((sound, _)) = pointed
                    && self
                        .project
                        .pool
                        .get(sound)
                        .is_some_and(|sound| sound.on_tracks[usize::from(self.project.track)] > 0)
                {
                    set.insert(&self.project.pool, sound);
                }
            } else if let Some((sound, pitch)) = pointed {
                if self.player.run().is_none() {
                    self.ask_clear(self.project.track, Some((sound, pitch)), store);
                } else {
                    self.erase(source, sound, pitch, sample, messages);
                }
            }
            return;
        }
        let open = self.view.picker.is_some()
            || self.view.question.is_some()
            || self.view.note_panel.is_some();
        let held = holder == Some(Holder::Steps);
        let selecting = !open && !held;
        let mut mode = self.track().mode;
        let keeping = self.keeping();
        // Editing the held steps or joining a shape plays a plain note (S3).
        let mut repeats = !held && (keeping || self.repeating(self.project.track));
        if selecting
            && matches!(source, Source::Pad(_))
            && let Some(joined) = &mut self.shaping
        {
            let Some(Chord { pitch, .. }) = key else {
                return;
            };
            *joined = Some(joined.map_or(Chord::note(pitch), |chord| {
                chord.with(pitch).unwrap_or(chord)
            }));
            key = Some(Chord::note(pitch));
            mode = PadMode::Keys;
            repeats = false;
        }
        let track = self.track_mut();
        let (pad, key, sound) = match mode {
            PadMode::Pads => {
                if selecting {
                    track.select(pad);
                }
                (Some(pad), None, track.pads[usize::from(pad)])
            }
            PadMode::Keys => {
                track.last_key = key;
                (None, key, track.selected_sound)
            }
        };
        if pad.is_some() && selecting {
            self.land_on_selection();
        }
        let track = self.project.track;
        let id = match pad {
            Some(pad) => RepeatId::Pad { track, pad },
            None => RepeatId::Arp {
                track,
                kept: keeping,
            },
        };
        let running = self.player.repeating(id);
        // Keeping, a pad stops its kept repeat, and a key stops the kept arpeggio once none of its
        // keys is held, as does each key until the stopping ones are up, with no sound too (S14).
        if repeats
            && keeping
            && match pad {
                Some(_) => running.is_some_and(|running| running.kept),
                None => {
                    self.notes.holds(track, Plays::Stopped)
                        || running.is_some() && !self.notes.holds(track, Plays::Repeat(id))
                }
            }
        {
            // It plays nothing, so in PADS mode nothing reads its chord.
            if self
                .notes
                .start(
                    source,
                    track,
                    pad,
                    key.unwrap_or(Chord::note(0)),
                    None,
                    if pad.is_some() {
                        Plays::Nothing
                    } else {
                        Plays::Stopped
                    },
                )
                .is_some()
            {
                if self.buttons.is_held(Button::Repeat) {
                    self.buttons.used();
                }
                if running.is_some() {
                    self.change_repeat(sample, id, RepeatChange::End, messages);
                    self.notes.drop_ended(&self.player);
                }
            }
            return;
        }
        let Some(sound) = sound else {
            return;
        };
        let played = self
            .project
            .pool
            .get(sound)
            .expect("a sound on a pad or selected is in the pool");
        let engine = self.note_engine(played);
        let chord = key.unwrap_or(Chord::note(played.unchanged_pitch()));
        // With VELOCITY off every note plays at full velocity.
        let velocity = if self.settings.get(VELOCITY.id) == 0 {
            127
        } else {
            velocity
        };
        if repeats {
            if self
                .notes
                .start(source, track, pad, chord, None, Plays::Repeat(id))
                .is_none()
            {
                return;
            }
            // A MIDI note repeating under REPEAT uses it, as a pad hit does, so its release is no
            // tap.
            if self.buttons.is_held(Button::Repeat) {
                self.buttons.used();
            }
            let start = RepeatChange::Start {
                sound,
                key: chord,
                velocity,
                kept: keeping,
                heard: sample.saturating_sub(u64::from(self.output_delay)),
            };
            match running {
                None => self.change_repeat(sample, id, start, messages),
                // A key joins the running arpeggio, and a hit holds the running repeat at its
                // velocity, keeping it too while keeping (S5, S6, S9, S14).
                Some(running) => {
                    if let RepeatId::Arp { .. } = id {
                        self.change_repeat(
                            sample,
                            id,
                            RepeatChange::Key {
                                key: chord,
                                down: true,
                            },
                            messages,
                        );
                    }
                    if keeping && !running.kept {
                        self.change_repeat(sample, id, start, messages);
                    }
                    if running.velocity != velocity {
                        self.change_repeat(sample, id, RepeatChange::Velocity(velocity), messages);
                    }
                }
            }
            return;
        }
        let take = if held {
            None
        } else {
            self.take(sound, velocity, sample)
        };
        let Some(NoteId(first)) = self
            .notes
            .start(source, track, pad, chord, take, Plays::Notes)
        else {
            return;
        };
        for (note, pitch) in (first..).zip(chord.pitches()) {
            self.send(
                sample,
                MessageKind::NoteOn {
                    note: NoteId(note),
                    track,
                    sound,
                    pitch,
                    velocity,
                    engine,
                },
                messages,
            );
        }
        if held {
            // A MIDI key edits the held steps' notes as a pad hit does, so their release is no tap.
            self.buttons.used();
            self.toggle_held(sound, chord, sample, versions, store);
        }
    }

    /// What a note of `sound` plays: the synth, or a sample sound's file while the audio part may
    /// read it (`playable`), and no file otherwise.
    fn note_engine(&self, sound: &Sound) -> NoteEngine {
        match &sound.engine {
            Engine::Synth => NoteEngine::Synth,
            Engine::Sample(Sample::File(file)) => NoteEngine::Sample(self.playable(*file)),
            Engine::Sample(Sample::Missing(_)) => NoteEngine::Sample(None),
        }
    }

    /// `file` as the audio part may read it: none while it is not loaded or is being deleted or
    /// replaced, as the audio part may have let go of it.
    fn playable(&self, file: FileId) -> Option<SampleFile> {
        let audio = self.library.file(file);
        (audio.loaded
            && self.delete.is_none_or(|(deleted, _)| deleted != file)
            && self.import.replacing() != Some(file))
        .then_some(SampleFile {
            file,
            frames: audio.frames,
            stereo: audio.channels == 2,
        })
    }

    /// A pad release or a MIDI note-off: it ends the note that the hit from `source` started, a
    /// `NoteOff` for each of its pitches' IDs whatever changed since, and puts in what it recorded
    /// (`keep`), or lets go of the repeat it holds, or ends its erase
    /// (`end_erases`, S9). Once no pad is held, the shape OK on Shape
    /// waited for is stored (`store_shape`, S15), and the chord played becomes the last key, so a
    /// step tap enters it.
    fn end(
        &mut self,
        source: Source,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if let Source::Pad(pad) = source {
            self.pads_down &= !(1 << pad);
        }
        if let Some(note) = self.notes.end(source) {
            match note.plays {
                Plays::Notes => {
                    for id in note.id.0..note.id.0 + note.chord.shape.count_ones() {
                        self.send(sample, MessageKind::NoteOff { note: NoteId(id) }, messages);
                    }
                }
                // A repeat that is kept or no longer runs takes nothing (S5).
                Plays::Repeat(id)
                    if self.player.repeating(id).is_none_or(|running| running.kept) => {}
                // A pad's repeat ends once no source holds it, and an arpeggio takes the key out
                // (S5, S6).
                Plays::Repeat(id @ RepeatId::Pad { track, .. })
                    if self.notes.holds(track, Plays::Repeat(id)) => {}
                Plays::Repeat(id @ RepeatId::Pad { .. }) => {
                    self.change_repeat(sample, id, RepeatChange::End, messages);
                }
                Plays::Repeat(id @ RepeatId::Arp { .. }) => self.change_repeat(
                    sample,
                    id,
                    RepeatChange::Key {
                        key: note.chord,
                        down: false,
                    },
                    messages,
                ),
                Plays::Stopped | Plays::Nothing => {}
            }
            self.keep(source, note, sample, versions, store);
        }
        if let Some(Some(chord)) = self.shaping
            && self.pads_down == 0
        {
            self.store_shape(chord, sample, messages);
            self.track_mut().last_key = Some(chord);
            self.shaping = None;
        }
        self.end_erases(Some(source), sample, false, messages);
    }

    /// Whether a hit on `track` repeats: while REPEAT is held and not taken, or while the track's
    /// REPEAT is on (S3).
    fn repeating(&self, track: u8) -> bool {
        self.buttons.first_held(&[Button::Repeat]).is_some()
            || self.project.tracks[usize::from(track)].value(REPEAT.id) == 1
    }

    /// Whether hits keep their repeats running: while REPEAT pressed under SHIFT and SHIFT stay
    /// held, or while OK on Keep waits (S14, answer 3).
    fn keeping(&self) -> bool {
        self.keep_wait
            || self.keep_press
                && self.buttons.is_held(Button::Shift)
                && self.buttons.is_held(Button::Repeat)
    }

    /// The player takes `change` of repeat `id` at `sample`, and the audio part's sequencer too.
    fn change_repeat(
        &mut self,
        sample: u64,
        id: RepeatId,
        change: RepeatChange,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        self.player.repeat(sample, id, change);
        self.send(
            sample,
            MessageKind::Repeat {
                repeat: id,
                change,
                sample,
            },
            messages,
        );
    }

    /// On each track where hits no longer repeat (`repeating`), every source holding a repeat that
    /// is not kept lets go of it and stays held, sounding nothing (S4). A repeat ends once its last
    /// source let go, an arpeggio too rather than losing its keys one by one, so a track's sources
    /// send one message for each of its repeats (S19).
    fn repeat_off(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>) {
        let on = [0, 1, 2, 3].map(|track| self.repeating(track));
        for source in (0..PADS)
            .map(Source::Pad)
            .chain((0..=127).map(Source::Midi))
        {
            if let Some(note) = self.notes.note(source)
                && let Plays::Repeat(id) = note.plays
                && !on[usize::from(id.track())]
                && self
                    .player
                    .repeating(id)
                    .is_none_or(|running| !running.kept)
            {
                note.plays = Plays::Nothing;
                if self.player.repeating(id).is_some()
                    && !self.notes.holds(id.track(), Plays::Repeat(id))
                {
                    self.change_repeat(sample, id, RepeatChange::End, messages);
                }
            }
        }
    }

    /// Advances the player to `until`. While REC is on or armed and the player plays, each repeat
    /// step it gives waits in `repeated` to be recorded, heard at `until`, as each step's sample is
    /// an event of `step`; a full ring drops it (S13).
    fn advance_player(&mut self, until: u64, store: &Store<'_>) {
        let recording = self.rec != Rec::Off && self.player.run().is_some();
        let repeated = &mut self.repeated;
        self.player.advance(until, &store.reader(), |event| {
            if let crate::sequencer::Event::Repeated {
                track, note, tick, ..
            } = event
                && recording
            {
                // shortcut: more than `SOUNDING` notes heard at one sample drop here, as the
                // sounding table holds no more at once; size the ring for them if one is missed
                let _ = repeated.push((track, note, tick, until));
            }
        });
    }

    /// Sets the current track's own shape to `chord`'s and CHORD to Own shape, each as a value
    /// (S15).
    fn store_shape(
        &mut self,
        chord: Chord,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        // A shape spans at most 30 semitones (`Chord::with`), so it fits.
        self.set(OWN_SHAPE.id, chord.shape as i32, sample, messages);
        // Own shape.
        self.set(CHORD.id, 3, sample, messages);
    }

    /// Ends the wait of OK on Shape without storing (S15), and the wait of OK on Keep (answer 3).
    fn end_wait(&mut self) {
        self.shaping = None;
        self.keep_wait = false;
    }

    /// A button goes down. A button that is held already does nothing, as one physical control
    /// cannot go down twice. Every other press clears the header's message before it acts, so a
    /// message that its own action shows stays.
    ///
    /// A combination acts when its second control goes down, and takes that press, so that it
    /// neither repeats nor acts when it is let go:
    ///
    /// - Of MENU and PAGE the first one pressed counts, and the other is taken. The one that counts
    ///   takes the arrows, - and + that are held, so they stop repeating and act again only when
    ///   pressed again. While it is held, a step shows its screen or page, and a dark step does
    ///   nothing; leaving SAMPLES for another screen stops the preview (`stop_preview`), and POOL
    ///   opens on the selection (`land_on_selection`). The arrows, OK, CANCEL, - and +, the encoder
    ///   pushes, ROLL, PADS/KEYS and COPY are dropped, and so taken too.
    /// - T1 to T4 select the track and land POOL's cursor (`land_on_selection`). With SHIFT held
    ///   they flip that track's mute instead, on every screen and while a picker, a question, MENU
    ///   or PAGE is open or a step is held, and the current track stays (`set_on`, S4). While
    ///   CANCEL decides what a pad does (`holder`) they ask to clear that track's notes, playing or
    ///   not, and the current track stays (`ask_clear`, S6). While COPY decides they copy that
    ///   track, unless a pad or an arrow decided first, and the current track stays (`copy`,
    ///   `copying`, S4).
    /// - SHIFT + OK, SHIFT + STOP, SHIFT + REC and SHIFT + an encoder push do nothing. SHIFT +
    ///   REPEAT keeps the repeats of the hits running while both stay held (`keeping`, S14), and
    ///   does nothing else; with a picker, a question or the NOTE panel open it keeps nothing
    ///   (S3). SHIFT + a step switches to its pattern at the step's press, at once
    ///   while stopped and at the end of the playing pattern while playing (`switch_pattern`, S1,
    ///   S2), and does nothing with a step held, while CANCEL or COPY decides what a pad does
    ///   (`holder`), once the waiting switch is set (`switch_set`) or past the list's end, though a
    ///   step under MENU or PAGE still shows its screen or page.
    /// - A step pressed while CANCEL or COPY decides what a pad does (`holder`) does nothing at its
    ///   press or its release either, though under MENU or PAGE it still shows its screen or page.
    ///   CANCEL or COPY pressed while another of them or a held step decides what a pad does never
    ///   decides one itself (`mark_under_hold`), but its tap acts as usual.
    /// - SHIFT + CANCEL undoes or redoes the last action on the notes (`undo`) on every screen, and
    ///   does nothing with the NOTE panel open or a step held (S3). With a picker or a question
    ///   open it is CANCEL there, and under MENU or PAGE it is taken.
    /// - SHIFT + COPY pastes the clipboard at the cursor (`shift_copy`) on every screen,
    ///   and does nothing with a step held (S16). With a picker, a question or the NOTE panel open,
    ///   or under MENU or PAGE, it is taken as COPY is.
    /// - PADS/KEYS held + up or down moves the octave in KEYS mode, stopping at C0 and C8, and in
    ///   PADS mode does nothing. PADS/KEYS held + left or right does nothing. Each arrow under
    ///   PADS/KEYS is taken, so it does not repeat, and like any press it still counts as another
    ///   control used.
    /// - A press of PADS/KEYS that is not taken ends the wait of OK on Shape (`shaping`). A press
    ///   of T1 to T4 or CANCEL and a screen or page shown end that wait too (`end_wait`, S15).
    ///
    /// While a picker is open the controls act on it. The arrows, - and + move its highlight
    /// (`nudge`), OK chooses the highlighted row and closes it, Delete opening its question and New
    /// sample the sample picker, and a tap of CANCEL closes it (`release`). In the Engine picker
    /// the sound's own engine changes nothing (S9); Synth gives the sound the synth's defaults and
    /// keeps its chain, and Sample opens the sample picker, so the sound switches only once a file
    /// is chosen there. In the sample picker OK and CANCEL act as on SAMPLES (`ok_in_samples`,
    /// `cancel_in_samples`). PLAY, STOP, REC and SHIFT + T1 to T4 act as usual. T1 to T4, MENU,
    /// PAGE, ROLL, PADS/KEYS, TEMPO, REPEAT, COPY, the steps and the encoder pushes are dropped:
    /// they are taken, so they act neither now nor when they are let go, and the picker stays open.
    /// Every other combination does nothing there either: an arrow, - or + pressed while SHIFT or
    /// PADS/KEYS is held, even a PADS/KEYS dropped by the picker, is taken at its press, so it
    /// neither moves the highlight nor repeats, also once SHIFT or PADS/KEYS is let go. Opening and
    /// closing the picker take the arrows, - and + that are held, as a counted MENU or PAGE does
    /// (`end_held_repeats`). In the Length and Signature pickers the current value changes nothing,
    /// and another applies at once (`reshape`) unless it no longer fits some notes (`doomed`),
    /// which opens the Delete notes question (S12), "Can't undo." first when its undo would hold
    /// more than `UNDO_BLOCKS` or more than the free blocks less `RESERVE` (`undo_cost`, S9). In a
    /// pattern's picker Switch acts as SHIFT + the pattern's step (`switch_pattern`), and does
    /// nothing with a step held or once the waiting switch is set (`may_switch`, S9, S10); Copy
    /// copies the pattern (`copy_pattern`, S11), also with a step held; Paste pastes onto it
    /// (`paste_pattern`, S12), Clear asks to clear it and Delete to delete it (`ask_pattern`, S13,
    /// S14), none of which acts with a step held (S10); Clear asks nothing of a pattern with no
    /// notes and Delete nothing while one pattern alone is listed. In the Type picker the slot's
    /// own effect changes nothing, and another clears the slot and starts it at its defaults (S15).
    /// While a question is open only OK and a tap of CANCEL answer it. OK on SAMPLES' DELETE
    /// deletes the file (`delete_file`) unless the import replaces a file; on POOL's DELETE it
    /// deletes the sound (`delete_sound`) and moves the cursor to the row above (S16); on Remove
    /// unused it lets go of the kept version (`forget`, S11) and deletes every sound unused at that
    /// moment, each emptying a clipboard that holds its notes (`empty_clip_of`, S15); on Delete
    /// notes it applies the change (`reshape`), on Clear it clears (`clear`, or `clear_pattern` for
    /// a pattern's) and on a track's or a pattern's Paste the paste waits for `step`
    /// (`next_paste`), and on a pattern's Delete it deletes the pattern (`delete_pattern`) and
    /// moves the Patterns page's cursor to the row above (S7), unless the waiting switch is set
    /// (S9) or one pattern alone is listed, each keeping its undo unless it asked "Can't undo.". On
    /// the problems of an opening it only closes the box.
    /// The arrows, - and + are taken too, and the other controls act as with a picker open. While
    /// the NOTE panel is open the controls act as with a picker open, but the arrows, - and + move
    /// its cursor and change its item (`nudge`). They do so with SHIFT held too, though not under
    /// PADS/KEYS, which takes them. OK is taken. SHIFT + CANCEL does nothing. SHIFT + PLAY acts. A
    /// tap of CANCEL closes the panel (`release`, S12). Opening, closing and flipping it take the
    /// held arrows, - and + (`end_held_repeats`). While the NOTE strip shows for held steps or the
    /// NOTE panel is open, PAGE flips their page (`extras_page`) and is taken, so no tiles show and
    /// steps pressed meanwhile join the held ones (Groove S9, S10).
    ///
    /// Otherwise the arrows, - and + nudge (`nudge`), OK taps the tempo (`tap_tempo`, S10) while
    /// TEMPO is held, whatever the screen, and else uses the item under the cursor, or acts on
    /// SAMPLES' row (`ok_in_samples`), POOL's (`ok_in_pool`) or the Patterns page's
    /// (`ok_in_patterns`), or on STEP and ROLL enters a note in the cursor's cell where none starts
    /// and opens the NOTE panel where some do (`ok_on_cell`, S10, S11), and an encoder push the
    /// item its encoder holds. The ROLL button shows ROLL (`show`), as MENU + 2 does. PLAY and
    /// SHIFT + PLAY start or jump (`play`), STOP stops (`stop`) and REC arms, disarms or drops in
    /// and out (`press_rec`), also while MENU or PAGE is held. A step and TEMPO act when they are
    /// let go (`release`), a step on the bar and sixteenth it showed at its press (`pressed`, S16),
    /// and so does CANCEL on STEP and ROLL, on the cell the cursor showed at its press
    /// (`cancel_at`, S11), unless SHIFT is held at its press, which takes it. A tap of COPY copies
    /// the selected sound's notes in the bar the cursor showed at its press (`copy_at`, S1).
    fn press(
        &mut self,
        button: Button,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if self.buttons.is_held(button) {
            return;
        }
        self.message = None;
        let decided = self.holder().is_some();
        self.buttons.press(button, sample);
        if decided && matches!(button, Button::Cancel | Button::Copy) {
            self.buttons.mark_under_hold(button);
        }
        if matches!(
            button,
            Button::T1 | Button::T2 | Button::T3 | Button::T4 | Button::Cancel
        ) {
            self.end_wait();
        }
        let overlay = self.overlay();
        let picker = self.view.picker.is_some();
        let question = self.view.question.is_some();
        let panel = self.view.note_panel.is_some();
        // With a picker, a question or the NOTE panel open REPEAT's press is taken and keeps
        // nothing, under SHIFT too (S3).
        if button == Button::Repeat {
            self.keep_press = self.buttons.is_held(Button::Shift) && !picker && !question && !panel;
        }
        let pads_keys = self.buttons.first_held(&[Button::PadsKeys]).is_some();
        match button {
            Button::T1 | Button::T2 | Button::T3 | Button::T4
                if self.buttons.is_held(Button::Shift) =>
            {
                // T1 to T4 have the codes 0 to 3.
                let track = Target::Track(button.code());
                self.set_on(
                    track,
                    MUTE.id,
                    i32::from(self.value_of(track, MUTE.id) == 0),
                    sample,
                    messages,
                );
                self.buttons.take(button);
            }
            Button::T1 | Button::T2 | Button::T3 | Button::T4
                if self.holder() == Some(Holder::Cancel) =>
            {
                self.buttons.take(button);
                self.ask_clear(button.code(), None, store);
            }
            Button::T1 | Button::T2 | Button::T3 | Button::T4
                if self.holder() == Some(Holder::Copy) =>
            {
                self.buttons.take(button);
                if matches!(self.copying.get_or_insert(Copying::Track), Copying::Track) {
                    self.copy(
                        self.project.pattern,
                        button.code(),
                        Clipped::Pattern(
                            self.project.patterns[usize::from(self.project.pattern)].bars,
                        ),
                        Sounds::All,
                        store,
                    );
                }
            }
            Button::Ok | Button::Stop | Button::Rec | Button::Repeat | Button::Push(_)
                if self.buttons.is_held(Button::Shift) =>
            {
                self.buttons.take(button);
            }
            // With the panel open or a step held, the action it would undo is still going (S3).
            Button::Cancel
                if !picker
                    && !question
                    && overlay.is_none()
                    && self.buttons.is_held(Button::Shift) =>
            {
                self.buttons.take(button);
                if !panel && self.held_steps().next().is_none() {
                    self.undo(sample, messages, versions, store);
                }
            }
            Button::Up
            | Button::Down
            | Button::Left
            | Button::Right
            | Button::Minus
            | Button::Plus
                if question
                    || picker && self.buttons.is_held(Button::Shift)
                    || (picker || panel) && self.buttons.is_held(Button::PadsKeys) =>
            {
                self.buttons.take(button);
            }
            Button::Up
            | Button::Down
            | Button::Left
            | Button::Right
            | Button::Minus
            | Button::Plus
                if picker || panel =>
            {
                self.nudge(button, sample, messages, versions, store);
            }
            // No delete starts while the import replaces a file (`Import::replacing`).
            Button::Ok if let Some(Question::DeleteFile(file)) = self.view.question => {
                if self.import.replacing().is_none() {
                    self.view.question = None;
                    self.delete_file(file, sample, messages);
                }
            }
            Button::Ok if let Some(Question::DeleteSound(sound)) = self.view.question => {
                self.view.question = None;
                self.delete_sound(sound, sample, versions, store);
                // The cursor is still on the deleted sound's row, and goes to the row above (S16).
                self.move_in_pool(Button::Up);
            }
            Button::Ok if let Some(Question::DeleteProject(number)) = self.view.question => {
                self.view.question = None;
                self.deleting_project = Some((number, Deleting::Turn));
                self.put_request();
            }
            Button::Ok if self.view.question == Some(Question::Problems) => {
                self.view.question = None;
            }
            Button::Ok if self.view.question == Some(Question::RemoveUnused) => {
                self.view.question = None;
                self.forget(store);
                for sound in self.project.unused() {
                    self.unsent
                        .push(sound)
                        .expect("`unsent` holds a full pool and is empty when an event deletes");
                }
                self.unsent_at = sample;
                // A delete leaves every other sound as used as it was. From the highest number
                // down, each delete moves only the used sounds above it in the pool.
                loop {
                    let Some(sound) = self.project.unused().next_back() else {
                        break;
                    };
                    self.empty_clip_of(sound, store);
                    self.project.delete_sound(sound);
                }
            }
            Button::Ok
                if let Some(Question::DeleteNotes {
                    change, undoable, ..
                }) = self.view.question =>
            {
                self.view.question = None;
                self.reshape(change, undoable, sample, messages, store);
            }
            Button::Ok
                if let Some(Question::Clear {
                    track,
                    notes,
                    undoable,
                    ..
                }) = self.view.question =>
            {
                self.view.question = None;
                self.clear(track, notes, undoable, sample, versions, store);
            }
            Button::Ok if let Some(Question::Paste { at, .. }) = self.view.question => {
                self.view.question = None;
                self.paste = Some(Paste {
                    sample,
                    at,
                    keep: false,
                    lost: false,
                    into: None,
                });
            }
            Button::Ok
                if let Some(Question::Pattern {
                    action: PatternAction::Paste,
                    slot,
                    undoable,
                    ..
                }) = self.view.question =>
            {
                self.view.question = None;
                self.paste = Some(Paste {
                    sample,
                    at: StepCursor { bar: 0, place: 0 },
                    keep: undoable,
                    lost: false,
                    into: Some(slot),
                });
            }
            Button::Ok
                if let Some(Question::Pattern {
                    action: PatternAction::Clear,
                    slot,
                    undoable,
                    ..
                }) = self.view.question =>
            {
                self.view.question = None;
                self.clear_pattern(slot, undoable, sample, versions, store);
            }
            Button::Ok
                if let Some(Question::Pattern {
                    action: PatternAction::Delete,
                    slot,
                    undoable,
                    ..
                }) = self.view.question =>
            {
                if !self.switch_set(sample) && self.project.list.len() > 1 {
                    self.view.question = None;
                    self.delete_pattern(slot, undoable, sample, messages, versions, store);
                    // The cursor goes from the deleted pattern's row to the row above (S7).
                    self.move_in_patterns(Button::Up);
                }
            }
            Button::Ok if matches!(self.view.picker, Some((Picker::Sample(_), _))) => {
                self.ok_in_samples(sample, messages);
            }
            Button::Ok if let Some((open, highlight)) = self.view.picker => {
                self.view.picker = None;
                self.end_held_repeats();
                let sound = match self.entry(open, highlight.item) {
                    Entry::Delete(file) => {
                        self.view.question = Some(Question::DeleteFile(file));
                        return;
                    }
                    Entry::DeleteSound(sound) => {
                        self.view.question = Some(Question::DeleteSound(sound));
                        return;
                    }
                    Entry::SwitchPattern(slot) => {
                        if self.may_switch(sample) {
                            self.stand_in = false;
                            self.switch_pattern(slot, sample, messages, versions, store);
                        }
                        return;
                    }
                    Entry::CopyPattern(slot) => {
                        self.copy_pattern(slot, store);
                        return;
                    }
                    Entry::PastePattern(slot) => {
                        if self.held_steps().next().is_none() {
                            self.paste_pattern(slot, sample, store);
                        }
                        return;
                    }
                    Entry::ClearPattern(slot) => {
                        if self.held_steps().next().is_none()
                            && self.project.patterns[usize::from(slot)].notes != 0
                        {
                            self.ask_pattern(PatternAction::Clear, slot, store);
                        }
                        return;
                    }
                    Entry::DeletePattern(slot) => {
                        if self.held_steps().next().is_none() && self.project.list.len() > 1 {
                            self.ask_pattern(PatternAction::Delete, slot, store);
                        }
                        return;
                    }
                    Entry::OpenProject(number) => {
                        if !self.busy()
                            && number != self.project_number
                            && self.projects.usable(number)
                        {
                            self.begin_switch(
                                To::Project(number),
                                sample,
                                messages,
                                versions,
                                store,
                            );
                        }
                        return;
                    }
                    Entry::CopyProject(number) => {
                        if !self.busy() && self.projects.usable(number) {
                            self.copy_project(number);
                        }
                        return;
                    }
                    Entry::DeleteProject(number) => {
                        if !self.busy() && number != self.project_number {
                            self.view.question = Some(Question::DeleteProject(number));
                        }
                        return;
                    }
                    Entry::Change(change) => {
                        let bars = self.project.patterns[usize::from(self.project.pattern)].bars;
                        if ![
                            Change::Length(bars),
                            Change::Signature(self.project.signature),
                        ]
                        .contains(&change)
                        {
                            match self.doomed(change, store) {
                                0 => self.reshape(change, true, sample, messages, store),
                                count => {
                                    let cost = self.undo_cost(change, store);
                                    self.view.question = Some(Question::DeleteNotes {
                                        count,
                                        change,
                                        undoable: cost <= budget::UNDO_BLOCKS
                                            && store.free() >= cost + RESERVE,
                                    });
                                }
                            }
                        }
                        return;
                    }
                    Entry::Effect(effect) => {
                        let (track, slot) = (self.project.track, self.view.fx_slot);
                        let in_slot = &mut self.track_mut().slots[usize::from(slot)];
                        if in_slot.effect != effect {
                            *in_slot = Slot::new(effect);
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
                        return;
                    }
                    // A full pool refuses at once, so the sample picker never opens (answer 4).
                    Entry::NewSample => {
                        match self.project.pool.vacancy() {
                            Ok(_) => self.open_sample_picker(Pick::NewSound, None),
                            Err(PoolFull) => self.pool_full(),
                        }
                        return;
                    }
                    Entry::SampleEngine => {
                        let sound = self
                            .selected()
                            .expect("the Engine picker belongs to the selected sound");
                        if sound.engine == Engine::Synth {
                            self.open_sample_picker(Pick::Switch, None);
                        }
                        return;
                    }
                    Entry::SynthEngine => {
                        let number = self
                            .track()
                            .selected_sound
                            .expect("the Engine picker belongs to the selected sound");
                        let sound = self
                            .project
                            .pool
                            .get_mut(number)
                            .expect("a selected sound is in the pool");
                        if sound.engine != Engine::Synth {
                            let before = *sound;
                            sound.start_synth();
                            self.send_values(
                                number,
                                &before.values,
                                self.note_engine(&before),
                                sample,
                                messages,
                            );
                        }
                        return;
                    }
                    Entry::Empty => None,
                    Entry::NewSynth => match self.project.pool.new_synth() {
                        Ok(sound) => {
                            self.send(sample, MessageKind::NewSound { sound }, messages);
                            Some(sound)
                        }
                        Err(PoolFull) => {
                            self.pool_full();
                            return;
                        }
                    },
                    Entry::Sound(sound) => Some(sound.number),
                };
                let pad = self
                    .track()
                    .selected_pad
                    .expect("the sound picker belongs to the selected pad");
                self.project.put(pad, sound);
            }
            Button::Ok if panel => self.buttons.take(button),
            // While the NOTE strip shows for held steps or the panel is open, PAGE flips their
            // page and shows no tiles (Groove S9, S10).
            Button::Page
                if overlay == Some(button) && self.encoder_items() == self.note_items() =>
            {
                self.buttons.take(button);
                self.extras_page = !self.extras_page;
                // On the strip - and + nudge on either page, so their repeats may go on.
                if panel {
                    self.end_held_repeats();
                }
            }
            Button::T1
            | Button::T2
            | Button::T3
            | Button::T4
            | Button::PadsKeys
            | Button::Roll
            | Button::Menu
            | Button::Page
            | Button::Copy
            | Button::Tempo
            | Button::Repeat
            | Button::Step(_)
            | Button::Push(_)
                if picker || question || panel =>
            {
                self.buttons.take(button);
            }
            Button::Play if (picker || question) && self.buttons.is_held(Button::Shift) => {
                self.buttons.take(button);
            }
            Button::Play => self.play(sample, messages, versions, store),
            Button::Stop => self.stop(sample, messages, versions, store),
            Button::Rec => self.press_rec(sample, versions, store),
            Button::Menu | Button::Page if overlay != Some(button) => self.buttons.take(button),
            Button::Menu | Button::Page => self.end_held_repeats(),
            Button::Step(step) if overlay == Some(Button::Menu) => {
                self.buttons.take(button);
                if let Some(screen) = MENU[usize::from(step)] {
                    self.show(screen, sample, messages);
                }
            }
            Button::Step(step) if overlay == Some(Button::Page) => {
                self.buttons.take(button);
                let screen = self.view.screen.paged();
                if usize::from(step) < self.pages(screen).len() {
                    self.view.show_page(screen, usize::from(step));
                    self.end_wait();
                }
            }
            Button::Step(step) if self.buttons.is_held(Button::Shift) => {
                self.buttons.take(button);
                // Under 16 listed once no number is left for a refill (S3), the last steps do
                // nothing.
                if self.holder().is_none()
                    && !self.switch_set(sample)
                    && u16::from(step) < self.project.list.len()
                {
                    self.stand_in = false;
                    self.switch_pattern(
                        self.project.list.slot(u16::from(step)),
                        sample,
                        messages,
                        versions,
                        store,
                    );
                }
            }
            Button::Step(_) if matches!(self.holder(), Some(Holder::Cancel | Holder::Copy)) => {
                self.buttons.take(button);
            }
            Button::Up
            | Button::Down
            | Button::Left
            | Button::Right
            | Button::Ok
            | Button::Cancel
            | Button::Minus
            | Button::Plus
            | Button::Push(_)
            | Button::Roll
            | Button::PadsKeys
            | Button::Copy
                if overlay.is_some() =>
            {
                self.buttons.take(button);
            }
            // With a step held it does nothing, as SHIFT + CANCEL (S16).
            Button::Copy if self.buttons.is_held(Button::Shift) => {
                self.buttons.take(button);
                if self.held_steps().next().is_none() {
                    self.shift_copy(sample, store);
                }
            }
            Button::T1 | Button::T2 | Button::T3 | Button::T4 => {
                self.project.track = match button {
                    Button::T1 => 0,
                    Button::T2 => 1,
                    Button::T3 => 2,
                    _ => 3,
                };
                self.land_on_selection();
            }
            Button::Roll => self.show(Screen::Roll, sample, messages),
            Button::Up | Button::Down | Button::Left | Button::Right if pads_keys => {
                self.buttons.take(button);
                let track = self.track_mut();
                match (track.mode, button) {
                    (PadMode::Keys, Button::Up) => {
                        track.octave = (track.octave + 1).min(MAX_OCTAVE)
                    }
                    (PadMode::Keys, Button::Down) => track.octave = track.octave.saturating_sub(1),
                    _ => {}
                }
            }
            Button::Up
            | Button::Down
            | Button::Left
            | Button::Right
            | Button::Minus
            | Button::Plus => self.nudge(button, sample, messages, versions, store),
            Button::Ok if self.buttons.first_held(&[Button::Tempo]).is_some() => {
                self.tap_tempo(sample, messages);
            }
            Button::Ok if self.view.screen == Screen::Samples => {
                self.ok_in_samples(sample, messages);
            }
            Button::Ok if self.view.screen == Screen::Pool => self.ok_in_pool(),
            Button::Ok if self.view.screen == Screen::Project => {
                self.ok_in_projects(sample, messages, versions, store);
            }
            Button::Ok if self.on_patterns() => {
                self.ok_in_patterns(sample, messages, versions, store);
            }
            Button::Ok if matches!(self.view.screen, Screen::Step | Screen::Roll) => {
                self.ok_on_cell(sample, versions, store);
            }
            Button::Ok => {
                let screen = self.view.screen;
                if let Some(&item) = self.items(screen).get(self.cursor(screen).item) {
                    self.use_item(item, sample, messages);
                }
            }
            Button::Push(encoder) => {
                if let Some(item) = self.reach(encoder) {
                    self.use_item(item, sample, messages);
                }
            }
            Button::Step(step) => {
                let place = StepCursor {
                    place: (self.view.steps.place / 480 / 16 * 16 + u16::from(step)) * 480,
                    ..self.cursor_at(sample)
                };
                self.pressed[usize::from(step)] = place;
                self.held[usize::from(step)] = place;
                self.positioned[usize::from(step)] = 0;
                self.nudged[usize::from(step)] = 0;
            }
            Button::Cancel => self.cancel_at = (self.project.pattern, self.cursor_at(sample)),
            Button::Copy => self.copy_at = (self.project.pattern, self.cursor_at(sample)),
            Button::PadsKeys => self.end_wait(),
            _ => {}
        }
    }

    /// Shows `screen`: leaving SAMPLES stops its preview, opening POOL lands its cursor on the
    /// selection (`land_on_selection`) and opening PROJECT lands its cursor on the open project's
    /// row, or on New while it is not listed (S4). It ends the wait of OK on Shape (`end_wait`).
    fn show(
        &mut self,
        screen: Screen,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        if self.view.screen == Screen::Samples && screen != Screen::Samples {
            self.stop_preview(sample, messages);
        }
        self.view.screen = screen;
        self.end_wait();
        if screen == Screen::Pool {
            self.land_on_selection();
        }
        if screen == Screen::Project {
            self.land_on_project(self.project_number);
        }
    }

    /// An arrow, - or + at its press and at each of its repeats, which reads SHIFT anew. In the
    /// picker up, down, - and + move the highlight one row and left and right a picker page of 16
    /// rows, stopping at the ends, and on SAMPLES, in the sample picker and on POOL they move its
    /// cursor the same way by as many rows as fit (`move_in_samples`, `move_in_pool`); with SHIFT
    /// held none of them does anything there. On a page up and down move the cursor one item,
    /// stopping at the ends, and - and + move the value under it by a click, a fine one while SHIFT
    /// is held. SHIFT + an arrow does nothing outside STEP and ROLL, and left and right do nothing
    /// on a page of one column, but on FX Chain's tiles move the cursor's slot, stopping at slots 1
    /// and 6 (S15). None of them gets here while MENU or PAGE is held (`press`). STEP and ROLL have
    /// no page, and - and + do nothing there. Their left and right move the cursor from the cell it
    /// shows to the next or the previous, over bar lines, and with SHIFT a page of 16 sixteenths to
    /// the same place on that page or the bar's last cell where it is shorter; a move that would
    /// leave the pattern does nothing (S5). They start from the cursor as shown (`cursor_at`), keep
    /// the start of the cell they land on, and one into another bar stops following, the cursor
    /// keeping that bar. STEP's up and down select the sound of the lane a lane above or below,
    /// SHIFT 12 lanes, stopping at the first and last, as a hit of a pad selects it or as POOL
    /// selects a sound (S9). ROLL's move its pitch a semitone up or down, SHIFT 12, stopping at G9
    /// and C-1. In the NOTE panel up and down move its cursor one item, stopping at the first and
    /// the last item of its page (Groove S10), and - and + change the item under it by a click
    /// (`turn_held`), a fine one while SHIFT is held; SHIFT + up or down, left and right do
    /// nothing there, as on a page of one column (S12). Outside the picker and the NOTE panel,
    /// while COPY decides what a pad does (`holder`), the arrows move no cursor and grow a region
    /// to copy (`grow_region`).
    /// On the Patterns page they move its cursor as on POOL (`move_in_patterns`, S7), and on
    /// PROJECT too (`move_in_projects`, S4). While the NOTE strip shows for held steps, - and +
    /// nudge their notes instead, on every screen (`turn_held`, Groove S12).
    fn nudge(
        &mut self,
        button: Button,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let shift = self.buttons.is_held(Button::Shift);
        let items = self.note_items();
        if let Some(panel) = &mut self.view.note_panel {
            match button {
                Button::Up | Button::Down if shift => {}
                Button::Up => panel.item = panel.item.saturating_sub(1),
                Button::Down => panel.item = (panel.item + 1).min(items.len() - 1),
                Button::Minus | Button::Plus => {
                    // The panel's item, read before `turn_held` borrows the whole control part.
                    let kind = items[panel.item].kind;
                    self.turn_held(
                        kind,
                        if button == Button::Plus { 1 } else { -1 },
                        sample,
                        versions,
                        store,
                    );
                }
                _ => {}
            }
            return;
        }
        if matches!(button, Button::Minus | Button::Plus)
            && self.encoder_items() == self.note_items()
        {
            self.turn_held(
                ItemKind::NoteNudge,
                if button == Button::Plus { 1 } else { -1 },
                sample,
                versions,
                store,
            );
            return;
        }
        if let Some((picker, highlight)) = self.view.picker {
            match picker {
                _ if shift => {}
                Picker::Sample(_) => self.move_in_samples(button, sample, messages),
                _ => self.view.highlight(
                    picker,
                    moved(
                        button,
                        highlight.item,
                        self.picker_rows(picker) - 1,
                        LIST_VISIBLE,
                    ),
                ),
            }
            return;
        }
        if matches!(
            button,
            Button::Up | Button::Down | Button::Left | Button::Right
        ) && self.holder() == Some(Holder::Copy)
        {
            self.grow_region(button);
            return;
        }
        let screen = self.view.screen;
        if matches!(screen, Screen::Samples | Screen::Pool | Screen::Project) {
            match screen {
                _ if shift => {}
                Screen::Samples => self.move_in_samples(button, sample, messages),
                Screen::Pool => self.move_in_pool(button),
                _ => self.move_in_projects(button),
            }
            return;
        }
        if self.on_patterns() {
            if !shift {
                self.move_in_patterns(button);
            }
            return;
        }
        if matches!(screen, Screen::Step | Screen::Roll) {
            match button {
                Button::Left | Button::Right => {
                    let signature = self.project.signature;
                    let (grid, bar_ticks) = (self.grid(), signature.bar_ticks());
                    let bars =
                        u32::from(self.project.patterns[usize::from(self.project.pattern)].bars);
                    let cursor = self.cursor_at(sample);
                    let (bar, place) = (u32::from(cursor.bar), u32::from(cursor.place));
                    // The start of a bar's last cell, short where the grid does not divide the
                    // bar (S4).
                    let last = (bar_ticks - 1) / grid * grid;
                    let bar_pages = layout(StepCursor { bar: 1, place: 0 }, signature);
                    // Every grid divides a page, so a page from a cell's start is a cell's start.
                    // A page may be shorter than 16 sixteenths: its dark cells land on its last.
                    let landed = |tick: u32| (tick / bar_pages, (tick % bar_pages).min(last));
                    let tick = layout(cursor, signature);
                    let target = match (button == Button::Left, shift) {
                        (true, false) if place > 0 => Some((bar, place - grid)),
                        (true, false) => bar.checked_sub(1).map(|bar| (bar, last)),
                        (false, false) if place + grid < bar_ticks => Some((bar, place + grid)),
                        (false, false) => (bar + 1 < bars).then_some((bar + 1, 0)),
                        (true, true) => tick.checked_sub(PAGE_TICKS).map(landed),
                        (false, true) => Some(tick + PAGE_TICKS)
                            .filter(|&tick| tick < bars * bar_pages)
                            .map(landed),
                    }
                    .map_or(cursor, |(bar, place)| StepCursor {
                        bar: bar as u16,
                        place: place as u16,
                    });
                    self.view.following &= target.bar == cursor.bar;
                    self.view.steps = target;
                }
                Button::Up | Button::Down if screen == Screen::Roll => {
                    let by = if shift { 12 } else { 1 };
                    let pitch = &mut self.view.roll.pitch;
                    *pitch = if button == Button::Up {
                        pitch.saturating_add(by).min(HIGHEST)
                    } else {
                        pitch.saturating_sub(by)
                    };
                }
                Button::Up | Button::Down => {
                    let by = if shift { 12 } else { 1 };
                    let from = self.cursor_lane();
                    let lane = self
                        .lanes()
                        .nth(if button == Button::Up {
                            from.saturating_sub(by)
                        } else {
                            (from + by).min(self.lanes().count() - 1)
                        })
                        .expect("the lane is one of the lanes");
                    match lane {
                        Lane::Pad(pad) => self.track_mut().select(pad),
                        Lane::Extra(sound) => self.track_mut().select_sound(sound),
                    }
                }
                _ => {}
            }
            return;
        }
        let items = self.items(screen);
        let cursor = self.cursor(screen).item;
        match button {
            Button::Up if !shift => self.move_cursor(screen, cursor.saturating_sub(1)),
            Button::Down if !shift => {
                self.move_cursor(screen, (cursor + 1).min(items.len().saturating_sub(1)))
            }
            Button::Left | Button::Right
                if !shift && items.get(cursor).map(|item| item.kind) == Some(ItemKind::Chain) =>
            {
                self.view.fx_slot = if button == Button::Left {
                    self.view.fx_slot.saturating_sub(1)
                } else {
                    (self.view.fx_slot + 1).min(LAST_SLOT)
                };
            }
            Button::Minus | Button::Plus => {
                if let Some(&item) = items.get(cursor) {
                    self.change(
                        item,
                        if button == Button::Plus { 1 } else { -1 },
                        sample,
                        messages,
                    );
                }
            }
            _ => {}
        }
    }

    /// OK on `item`: a switch flips. The pad's sound opens the sound picker on the pad's entry,
    /// and Copy puts a copy of the pad's sound on the pad, unless the pool is full. Engine opens
    /// the Engine picker on the sound's engine, and the Sample item the sample picker on the
    /// sound's file, or as New sample does for a missing one (S13). Length and Signature open
    /// their pickers on the current value (S10, S11), and FX Chain's tiles and Type the Type picker
    /// on the slot's effect (S15). The meters only show, and the NOTE strip's items, a track's
    /// level, Move and Octave do nothing (S12, S7, S15). Tempo taps the tempo (`tap_tempo`, S10).
    /// Shape starts the wait for a chord to store as the shape, or ends it (`shaping`, S15), and
    /// Keep the wait for hits to keep running (`keep_wait`, answer 3).
    fn use_item(
        &mut self,
        item: ItemDef,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        match item.kind {
            ItemKind::Param(id) if id == TEMPO.id => self.tap_tempo(sample, messages),
            ItemKind::Param(id) => {
                if param::entry(id).curve == Curve::Switch {
                    self.set(id, i32::from(self.value(id) == 0), sample, messages);
                }
            }
            ItemKind::PadSound => {
                let row = match self.track().selected_sound {
                    // Empty.
                    None => 0,
                    Some(sound) => {
                        let index = self
                            .project
                            .pool
                            .sounds()
                            .binary_search_by_key(&sound, |in_pool| in_pool.number)
                            .expect("a selected sound is in the pool");
                        FIRST_SOUND_ROW + index
                    }
                };
                self.view.highlight(Picker::Sound, row);
                self.end_held_repeats();
            }
            ItemKind::PadCopy => {
                let track = self.track();
                let pad = track
                    .selected_pad
                    .expect("the Pad page belongs to the selected pad");
                let sound = track
                    .selected_sound
                    .expect("Copy is on the Pad page only while the pad has a sound");
                match self.project.pool.copy(sound) {
                    Ok(copy) => {
                        self.send(
                            sample,
                            MessageKind::CopySound {
                                sound: copy,
                                of: sound,
                            },
                            messages,
                        );
                        self.project.put(pad, Some(copy));
                    }
                    Err(PoolFull) => self.pool_full(),
                }
            }
            ItemKind::PadEngine => {
                let row = match self
                    .selected()
                    .expect("Engine belongs to the selected sound")
                    .engine
                {
                    Engine::Sample(_) => 0,
                    Engine::Synth => 1,
                };
                self.view.highlight(Picker::Engine, row);
                self.end_held_repeats();
            }
            ItemKind::SampleFile => {
                let on = match self
                    .selected()
                    .expect("the Sample page belongs to the selected sound")
                    .engine
                {
                    Engine::Sample(Sample::File(file)) => Some(file),
                    Engine::Sample(Sample::Missing(_)) | Engine::Synth => None,
                };
                self.open_sample_picker(Pick::Change, on);
            }
            ItemKind::Length => {
                let bars = self.project.patterns[usize::from(self.project.pattern)].bars;
                self.view.highlight(
                    Picker::Length,
                    LENGTHS
                        .iter()
                        .position(|&length| length == bars)
                        .expect("a pattern's length is one of `LENGTHS`"),
                );
                self.end_held_repeats();
            }
            ItemKind::Signature => {
                let Signature { beats, unit } = self.project.signature;
                self.view.highlight(
                    Picker::Signature,
                    usize::from(beats - 1) + if unit == 8 { 16 } else { 0 },
                );
                self.end_held_repeats();
            }
            // The picker's rows are the effects in key order.
            ItemKind::Chain | ItemKind::SlotType => {
                self.view.highlight(
                    Picker::Effect,
                    usize::from(
                        self.track().slots[usize::from(self.view.fx_slot)]
                            .effect
                            .key(),
                    ),
                );
                self.end_held_repeats();
            }
            ItemKind::LibraryMeter
            | ItemKind::NoteMeter
            | ItemKind::NotePitch
            | ItemKind::NoteVelocity
            | ItemKind::NoteLength
            | ItemKind::NotePosition
            | ItemKind::NoteCondition
            | ItemKind::NoteRatchet
            | ItemKind::NoteShape
            | ItemKind::NoteNudge
            | ItemKind::TrackLevel(_)
            | ItemKind::SlotMove
            | ItemKind::Octave => {}
            ItemKind::Shape => {
                self.shaping = self.shaping.is_none().then_some(None);
            }
            ItemKind::Keep => self.keep_wait = !self.keep_wait,
        }
    }

    /// Moves the value of `item` by `clicks` clicks, fine ones while SHIFT is held. A point of the
    /// sound's file, Start, End, Loop start or Loop end, moves within the file (`moved_frame`) and
    /// stops a frame short of its partner (answer 3): Start below End and Loop start below Loop
    /// end. It stays while the audio part may not read the file (`sample_file`, S15) and when no
    /// frame is left to move to. The Pad page's items and the Sample item have no value to move,
    /// so a stray turn never changes what a pad plays, and the meters have none either.
    /// Nor do Length and Signature, so a stray turn cannot delete notes (S10), nor FX Chain's tiles
    /// and Type, nor the Keys page's Shape or the Repeat page's Keep. Octave moves the current
    /// track's octave a click an octave, stopping at 0 and `MAX_OCTAVE`, in either pad mode (S3).
    /// Move moves the slot's effect a place a click, stopping at slots 1 and 6, in one `MoveSlot`,
    /// and the cursor's slot goes with it (S3, S15). The NOTE strip's items are the held notes'
    /// values, which `turn_held` moves.
    fn change(
        &mut self,
        item: ItemDef,
        clicks: i32,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let fine = self.buttons.is_held(Button::Shift);
        match item.kind {
            ItemKind::Param(id) if param::entry(id).curve == Curve::Frame => {
                let Some(audio) = self.sample_file() else {
                    return;
                };
                let moved = param::moved_frame(self.value(id), clicks, fine, audio.frames);
                let held = if id == START.id {
                    moved.min(self.value(END.id) - 1)
                } else if id == END.id {
                    moved.max(self.value(START.id) + 1)
                } else if id == LOOP_START.id {
                    moved.min(self.value(LOOP_END.id) - 1)
                } else {
                    moved.max(self.value(LOOP_START.id) + 1)
                };
                // A file lies within the sample RAM, so its frames fit in an `i32`.
                if (0..audio.frames as i32).contains(&held) {
                    self.set(id, held, sample, messages);
                }
            }
            ItemKind::Param(id) => self.turn(id, clicks, fine, sample, messages),
            ItemKind::TrackLevel(track) => {
                let target = Target::Track(track);
                let value = param::moved(
                    &TRACK_LEVEL,
                    self.value_of(target, TRACK_LEVEL.id),
                    clicks,
                    fine,
                );
                self.set_on(target, TRACK_LEVEL.id, value, sample, messages);
            }
            ItemKind::SlotMove => {
                let from = self.view.fx_slot;
                // At most 5 and at least 0, so it fits.
                let to = (i32::from(from) + clicks).clamp(0, i32::from(LAST_SLOT)) as u8;
                if to != from {
                    self.track_mut().move_slot(from, to);
                    self.send(
                        sample,
                        MessageKind::MoveSlot {
                            track: self.project.track,
                            from,
                            to,
                        },
                        messages,
                    );
                    self.view.fx_slot = to;
                }
            }
            ItemKind::Octave => {
                let track = self.track_mut();
                // Within 0 to `MAX_OCTAVE`, so it fits.
                track.octave =
                    (i32::from(track.octave) + clicks).clamp(0, i32::from(MAX_OCTAVE)) as u8;
            }
            ItemKind::PadSound
            | ItemKind::PadCopy
            | ItemKind::PadEngine
            | ItemKind::SampleFile
            | ItemKind::LibraryMeter
            | ItemKind::NoteMeter
            | ItemKind::Length
            | ItemKind::Signature
            | ItemKind::NotePitch
            | ItemKind::NoteVelocity
            | ItemKind::NoteLength
            | ItemKind::NotePosition
            | ItemKind::NoteCondition
            | ItemKind::NoteRatchet
            | ItemKind::NoteShape
            | ItemKind::NoteNudge
            | ItemKind::Chain
            | ItemKind::SlotType
            | ItemKind::Shape
            | ItemKind::Keep => {}
        }
    }

    /// Moves the value of the entry `id` by `clicks` clicks, fine ones when `fine`.
    fn turn(
        &mut self,
        id: ParamId,
        clicks: i32,
        fine: bool,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let value = param::moved(param::entry(id), self.value(id), clicks, fine);
        self.set(id, value, sample, messages);
    }

    /// What holds the value of the entry `id`: the device, the project, the current track, the
    /// selected sound of the current track or the current track's slot that FX shows.
    fn target(&self, id: ParamId) -> Target {
        match param::entry(id).scope {
            Scope::Device => Target::Device,
            Scope::Project => Target::Project,
            Scope::Track => Target::Track(self.project.track),
            Scope::Sound => Target::Sound(
                self.track()
                    .selected_sound
                    .expect("a sound's value is on a page only while a sound is selected"),
            ),
            // FX's first page is the Chain and the next six are slots 1 to 6.
            Scope::Slot => Target::Slot {
                track: self.project.track,
                slot: (self.shown_page(Screen::Fx) - 1) as u8,
            },
        }
    }

    /// `value_of` where the entry `id` lives (`target`).
    fn value(&self, id: ParamId) -> i32 {
        self.value_of(self.target(id), id)
    }

    /// The value of the entry `id` of `target`, read where its scope keeps it. Besides the master
    /// level the tempo, Quantize, Key and Scale are the project values that a page shows, and they
    /// are picked out by their ids.
    fn value_of(&self, target: Target, id: ParamId) -> i32 {
        if id == TEMPO.id {
            // At most 30,000, so it fits.
            return self.project.tempo as i32;
        }
        match target {
            Target::Device => self.settings.get(id),
            Target::Sound(sound) => self
                .project
                .pool
                .get(sound)
                .expect("a selected sound is in the pool")
                .value(id),
            Target::Project if id == QUANTIZE.id => i32::from(self.project.quantize),
            Target::Project if id == KEY.id => i32::from(self.project.key),
            Target::Project if id == SCALE.id => i32::from(self.project.scale),
            Target::Project => self.project.master,
            Target::Track(track) => self.project.tracks[usize::from(track)].value(id),
            Target::Slot { track, slot } => {
                self.project.tracks[usize::from(track)].slots[usize::from(slot)].value(id)
            }
        }
    }

    /// `set_on` where the entry `id` lives (`target`).
    fn set(
        &mut self,
        id: ParamId,
        value: i32,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        self.set_on(self.target(id), id, value, sample, messages);
    }

    /// Stores `value` for the entry `id` of `target` and tells the audio part, unless the entry
    /// holds it already. MUTE also mutes the control part's own sequencer, GRID and SWING set its
    /// track's swing there, and MODE, RANGE and LENGTH its track's repeat settings. REPEAT ends
    /// the held repeats where hits no longer repeat (`repeat_off`, S4). The tempo sends a
    /// `SetParam` only while stopped, for the delays and the player's repeats (S8), and the next
    /// PLAY carries it; while playing the music goes on at it from the first tick
    /// after `sample`, in both parts (S2, S14), or from a waiting switch's tick when the switch is
    /// set or going on at once would bring it so near that it is set (`switch_set`). While stopped
    /// an armed REC's blink goes on at it from the first tick after `sample` too (S7).
    fn set_on(
        &mut self,
        target: Target,
        id: ParamId,
        value: i32,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        if value == self.value_of(target, id) {
            return;
        }
        if id == TEMPO.id {
            // At least 3,000, so it fits.
            self.project.tempo = value as u32;
            if self.player.run().is_some() {
                let mut run = self.player.retimed(sample, self.project.tempo);
                // The versions sent so far must still land before the switch.
                if let Some(tick) = self.player.switch_tick()
                    && (self.switch_set(sample) || run.sample(tick) < self.set_before(sample))
                {
                    run = Run {
                        anchor: self.player.sample_at(tick),
                        tick,
                        ..run
                    };
                }
                self.send(sample, MessageKind::Tempo { run }, messages);
                self.player.retime(run);
            } else {
                if let Rec::Armed(run) = &mut self.rec {
                    let tick = run.first_tick_after(sample);
                    *run = Run {
                        anchor: run.sample(tick),
                        tick,
                        tempo: self.project.tempo,
                    };
                }
                self.player.set_tempo(self.project.tempo);
                self.send(
                    sample,
                    MessageKind::SetParam { target, id, value },
                    messages,
                );
            }
            return;
        }
        match target {
            Target::Device => self.settings.set(id, value),
            Target::Sound(sound) => self
                .project
                .pool
                .get_mut(sound)
                .expect("a selected sound is in the pool")
                .set(id, value),
            Target::Project if id == QUANTIZE.id => self.project.quantize = value != 0,
            // A list's value is one of its keys, 0 to 11 and 0 to 12, so they fit.
            Target::Project if id == KEY.id => self.project.key = value as u8,
            Target::Project if id == SCALE.id => self.project.scale = value as u8,
            Target::Project => self.project.master = value,
            Target::Track(track) => {
                self.project.tracks[usize::from(track)].set(id, value);
                if id == MUTE.id {
                    self.player.mute(track, value != 0);
                } else if id == GRID.id || id == SWING.id {
                    self.player
                        .set_swing(track, self.project.tracks[usize::from(track)].swing());
                } else if id == REPEAT.id {
                    self.repeat_off(sample, messages);
                } else if [ARP_MODE.id, RANGE.id, REPEAT_LENGTH.id].contains(&id) {
                    self.player.set_repeat(
                        track,
                        self.project.tracks[usize::from(track)].repeat_settings(),
                    );
                }
            }
            Target::Slot { track, slot } => {
                self.project.tracks[usize::from(track)].slots[usize::from(slot)].set(id, value);
            }
        }
        self.send(
            sample,
            MessageKind::SetParam { target, id, value },
            messages,
        );
    }

    /// The item that encoder `encoder` holds on the page the encoders use, with the NOTE panel's
    /// cursor put on it while the panel is open (S12), and otherwise that page's cursor where the
    /// screen shows that page: under TEMPO only on the Timing page, under PADS/KEYS only on the
    /// Keys page and under REPEAT only on the Repeat page, as elsewhere the item is not there to
    /// move to (S5, S12, S18). None when the encoder holds nothing there.
    fn reach(&mut self, encoder: u8) -> Option<ItemDef> {
        let items = self.encoder_items();
        let item = items
            .iter()
            .position(|item| item.encoder == Some(encoder))?;
        let screen = self.view.screen.paged();
        if let Some(panel) = &mut self.view.note_panel {
            panel.item = item;
        } else if items == self.items(screen) {
            self.move_cursor(screen, item);
        }
        Some(items[item])
    }

    /// The items of the page the encoders use, of which each encoder holds the one that names it:
    /// the NOTE panel's while it is open, and otherwise on every screen Timing's while TEMPO is
    /// held, the Keys page's while PADS/KEYS is held, the Repeat page's while REPEAT is held and
    /// the NOTE strip's while steps are held (`held_steps`), the first of them pressed counting,
    /// unless a picker or a question is open (S5, S12, S18), the NOTE panel's and strip's on the
    /// page they show (`note_items`). A screen that uses SOUND's page, as STEP does, has none
    /// while the selected pad is empty.
    fn encoder_items(&self) -> &'static [ItemDef] {
        let screen = self.view.screen;
        // The slots past the held steps repeat TEMPO.
        let mut counted = [Button::Tempo; 3 + STEPS as usize];
        counted[1] = Button::PadsKeys;
        counted[2] = Button::Repeat;
        for (slot, (step, _)) in counted[3..].iter_mut().zip(self.held_steps()) {
            *slot = Button::Step(step);
        }
        let open = self.view.picker.is_some() || self.view.question.is_some();
        match self.buttons.first_held(&counted) {
            _ if self.view.note_panel.is_some() => self.note_items(),
            Some(Button::Tempo) if !open => TIMING.items,
            Some(Button::PadsKeys) if !open => KEYS.items,
            Some(Button::Repeat) if !open => REPEAT_PAGE.items,
            Some(Button::Step(_)) if !open => self.note_items(),
            _ if screen.paged() != screen && self.track().selected_sound.is_none() => &[],
            _ => self.items(screen.paged()),
        }
    }

    /// The NOTE strip's and panel's items on the page they show (`extras_page`).
    fn note_items(&self) -> &'static [ItemDef; 4] {
        if self.extras_page {
            &NOTE_EXTRAS
        } else {
            &NOTE
        }
    }

    /// Row `row` of `picker`: in the sound picker Empty, New sample, New synth, then the sounds of
    /// the pool in number order; in the Engine picker Sample, then Synth; in a Delete picker,
    /// Delete; in the Length picker the lengths of `LENGTHS`; in the Signature picker 1/4 to 16/4,
    /// then 1/8 to 16/8 (S11); in the Type picker Empty, Delay and Reverb (S15); in a project's
    /// picker Open, Copy and Delete (S5). The sample picker's rows are the library's
    /// (`samples::rows`).
    fn entry(&self, picker: Picker, row: usize) -> Entry<'_> {
        match (picker, row) {
            (Picker::Sound, 0) => Entry::Empty,
            (Picker::Sound, 1) => Entry::NewSample,
            (Picker::Sound, 2) => Entry::NewSynth,
            (Picker::Sound, _) => Entry::Sound(&self.project.pool.sounds()[row - FIRST_SOUND_ROW]),
            (Picker::Engine, 0) => Entry::SampleEngine,
            (Picker::Engine, _) => Entry::SynthEngine,
            (Picker::Delete(file), _) => Entry::Delete(file),
            (Picker::DeleteSound(sound), _) => Entry::DeleteSound(sound),
            (Picker::Pattern(slot), 0) => Entry::SwitchPattern(slot),
            (Picker::Pattern(slot), 1) => Entry::CopyPattern(slot),
            (Picker::Pattern(slot), 2) => Entry::PastePattern(slot),
            (Picker::Pattern(slot), 3) => Entry::ClearPattern(slot),
            (Picker::Pattern(slot), _) => Entry::DeletePattern(slot),
            (Picker::Project(number), 0) => Entry::OpenProject(number),
            (Picker::Project(number), 1) => Entry::CopyProject(number),
            (Picker::Project(number), _) => Entry::DeleteProject(number),
            (Picker::Length, _) => Entry::Change(Change::Length(LENGTHS[row])),
            // The picker's 32 rows.
            (Picker::Signature, _) => Entry::Change(Change::Signature(Signature {
                beats: row as u8 % 16 + 1,
                unit: if row < 16 { 4 } else { 8 },
            })),
            (Picker::Effect, _) => Entry::Effect(Effect::ALL[row]),
            (Picker::Sample(_), _) => unreachable!("the sample picker's rows are the library's"),
        }
    }

    /// How many rows `picker` has.
    fn picker_rows(&self, picker: Picker) -> usize {
        match picker {
            Picker::Sound => FIRST_SOUND_ROW + self.project.pool.sounds().len(),
            Picker::Engine => 2,
            Picker::Sample(_) => unreachable!("the sample picker's rows are the library's"),
            Picker::Delete(_) | Picker::DeleteSound(_) => 1,
            Picker::Pattern(_) => 5,
            Picker::Project(_) => 3,
            Picker::Length => LENGTHS.len(),
            Picker::Signature => 32,
            Picker::Effect => Effect::ALL.len(),
        }
    }

    /// Sends a `SetParam` for each value of `sound` that differs from `before`, in list order, and
    /// then a `SoundEngine` when its `note_engine` differs from `before_engine` (S23).
    fn send_values(
        &mut self,
        sound: SoundNumber,
        before: &[i32; SOUND_VALUES],
        before_engine: NoteEngine,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let changed = self
            .project
            .pool
            .get(sound)
            .expect("the sound is in the pool");
        let (values, engine) = (changed.values, self.note_engine(changed));
        for ((entry, value), old) in ENTRIES
            .iter()
            .filter(|entry| entry.scope == Scope::Sound)
            .zip(values)
            .zip(before)
        {
            if value != *old {
                self.send(
                    sample,
                    MessageKind::SetParam {
                        target: Target::Sound(sound),
                        id: entry.id,
                        value,
                    },
                    messages,
                );
            }
        }
        if engine != before_engine {
            self.send(sample, MessageKind::SoundEngine { sound, engine }, messages);
        }
    }

    /// Shows "Pool full" in red: New synth, New sample or Copy made nothing, as the pool holds as
    /// many sounds as it can.
    fn pool_full(&mut self) {
        self.say("Pool full", RECORD);
    }

    /// Shows `text` in `color` as the header's message, which names no file.
    fn say(&mut self, text: &str, color: Color) {
        let mut label = Label::new();
        label.push_str(text);
        self.message = Some(HeaderMessage {
            text: label,
            color,
            name: (0, 0),
        });
    }

    /// The project is open: the header's message is the only line of what the opening found wrong
    /// (`Problems::lines`), with two or more the question box shows them all, and the import takes
    /// the files dropped meanwhile. A project or settings file without a good copy in storage is
    /// saved at once (S12, S17). PROJECT's cursor lands on the open project, as the view file does
    /// not keep it. A switch ends there: PROJECT shows with its cursor on the row of the project it
    /// opened, or could not open (S4, answer 3), the settings name the open project and the next
    /// save writes everything at once (S9); the import or a delete it held back goes on. A new
    /// project stays on STEP (S10).
    fn opened(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>) {
        let switch = self.switch.take();
        if let Some(Switch {
            to: To::Project(number),
            ..
        }) = switch
        {
            self.view.screen = Screen::Project;
            self.land_on_project(number);
        } else {
            self.land_on_project(self.project_number);
        }
        if switch.is_some() {
            self.settings.last_project = self.project_number;
            self.save_now = true;
            self.put_request();
        }
        if self.files.project.is_none() || self.files.settings.is_none() {
            self.unsaved = Some((sample, sample));
        }
        self.message = self
            .problems
            .lines()
            .next()
            .map(|(text, color)| HeaderMessage {
                text,
                color,
                name: (0, 0),
            });
        if self.problems.lines().nth(1).is_some() {
            self.message = None;
            self.view.question = Some(Question::Problems);
        }
        self.start_import(sample, messages);
    }

    /// Lets go of the project left (S8): the audio part hears an empty version for each track of
    /// the playing pattern with notes, every tree is let go of once that is reported
    /// (`unreported`), and so are the undo and the redo (`forget`) and the clipboard, which hold
    /// its notes and name its sounds; COPY's region and a shape being stored go too, as a release
    /// during the switch acts on nothing, and so does the wait of OK on Keep (`end_wait`). Storage
    /// holds no file of the next project yet (`written`, `files`), and what the opening finds wrong
    /// and the view start anew.
    /// The settings keep their fingerprint, as they are the device's.
    pub(super) fn close(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        for (track, tree) in (0..).zip(self.project.patterns[usize::from(self.playing)].tracks) {
            if tree != Tree(None) {
                self.publish(track, Tree(None), false, sample, versions, store);
            }
        }
        for pattern in &mut self.project.patterns {
            for tree in core::mem::replace(&mut pattern.tracks, [Tree(None); 4]) {
                store.release(tree, self.unreported);
            }
        }
        self.forget(store);
        for &tree in self.clip.take().iter().flat_map(|clip| clip.trees()) {
            store.release(tree, self.unreported);
        }
        self.copying = None;
        self.end_wait();
        // The action ends, so the next project's first change keeps its undo.
        self.open = false;
        self.playing = 0;
        self.written = [false; budget::PATTERNS];
        (self.files.project, self.files.view) = (None, None);
        self.problems = Problems::new();
        self.view = View::new();
        self.audio_sounds = true;
        self.resend = true;
    }

    /// Starts the import on the files waiting once the project is open, unless it runs already.
    /// Its progress replaces the message.
    fn start_import(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>) {
        if self.startup.is_none() && self.opening.is_none() && self.import.start() {
            self.message = None;
            self.follow_import(sample, messages);
        }
    }

    /// Sends the `UseTable` or `ForgetSample` that the import asks for. Once the library lists a
    /// file, the missing sounds of its path take it (`relink`). The sounds of a file it replaced,
    /// which is unlisted already, turn missing by the new file's path, their own but for case, so
    /// that they take the new file too (S16). Moves the cursors of SAMPLES and of the sample picker
    /// from a file it replaced onto the new file. Closes the old file's Delete picker or question,
    /// as CANCEL does, so that no OK deletes the audio just dropped. Puts out its next request.
    fn follow_import(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>) {
        if let Some(kind) = self.import.message() {
            self.send(sample, kind, messages);
        }
        let listed = self.import.listed();
        if let Some((new, _)) = listed {
            self.relinking = Some((sample, new));
        }
        if let Some((new, Some(old))) = listed {
            self.project.pool.lose(old, self.library.path(new));
            for list in [&mut self.view.samples, &mut self.view.sample_picker] {
                if list.on == Some(samples::Row::File(old)) {
                    list.on = Some(samples::Row::File(new));
                }
            }
            if self
                .view
                .picker
                .is_some_and(|(picker, _)| picker == Picker::Delete(old))
            {
                self.view.picker = None;
                self.end_held_repeats();
            }
            if self.view.question == Some(Question::DeleteFile(old)) {
                self.view.question = None;
            }
        }
        self.put_request();
    }

    /// The first missing sound whose path is that of the file the import listed, but for case,
    /// takes the file (S16), sends each value it changed and what its notes play (`send_values`)
    /// and marks the project unsaved; when none is left the relink ends. A
    /// sound whose End is 0, as its file had one frame at most or the library knew no frame count
    /// of it, takes the file's points as a sound changing its file does (`take_file`, S8). Any other keeps its points
    /// within the file: End and Loop end at most its last frame, then Start before End and Loop
    /// start before Loop end (answer 3). One sound at a time, as each sound's values may fill the
    /// room of an event.
    fn relink(&mut self, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>) {
        let (sample, file) = self.relinking.expect("a relink runs");
        let path = self.library.path(file);
        let Some(number) = self
            .project
            .pool
            .sounds()
            .iter()
            .find(|sound| {
                matches!(&sound.engine, Engine::Sample(Sample::Missing(missing))
                    if name::same(missing.as_str(), path.as_str()))
            })
            .map(|sound| sound.number)
        else {
            self.relinking = None;
            return;
        };
        let audio = *self.library.file(file);
        let sound = self
            .project
            .pool
            .get_mut(number)
            .expect("a sound of the pool is in the pool");
        let before = *sound;
        sound.link(file, &audio);
        self.send_values(
            number,
            &before.values,
            self.note_engine(&before),
            sample,
            messages,
        );
        self.unsaved_at(sample);
    }

    /// Whether a switch holds every other job back from the storage: from the start of its save
    /// until it ends. Before that the import or a delete may have to end for the save to start.
    fn switching(&self) -> bool {
        self.switch.is_some() && !self.save_now
    }

    /// Puts out the next storage request unless one is out, a save or a copy runs, whose requests
    /// go first (S8, S14), or a switch holds it back (`switching`): a waiting copy's first request
    /// once it may start (`start_copy`), else a delete's `Delete` once its turn has come,
    /// which is at the first gap between the import's requests, and otherwise the import's
    /// request, unless a delete's waits to be taken. A converted file first settles where it goes,
    /// unless it replaces a file while a delete runs (`Import::settle`).
    fn put_request(&mut self) {
        if self.out.is_some()
            || self.save.is_some()
            || self.copying()
            || self.switching()
            || self.start_copy()
        {
            return;
        }
        match (self.delete, self.deleting_project) {
            (Some((_, Deleting::Reply)), _) | (_, Some((_, Deleting::Reply))) => {}
            (Some((file, Deleting::Turn)), _) => {
                self.request = Some(Request::Delete {
                    path: self.library.path(file),
                });
                self.delete = Some((file, Deleting::Reply));
            }
            (_, Some((number, Deleting::Turn))) => {
                self.request = Some(Request::Delete {
                    path: projects::folder(number),
                });
                self.deleting_project = Some((number, Deleting::Reply));
            }
            _ => {
                self.import.settle(&self.library, self.delete.is_some());
                self.request = self.import.request(&self.library);
            }
        }
    }

    /// MENU or PAGE while it is held and counts: the first of them pressed.
    fn overlay(&self) -> Option<Button> {
        self.buttons.first_held(&[Button::Menu, Button::Page])
    }

    /// The tiles of MENU or PAGE while it is held.
    fn tiles(&self) -> Option<[Tile<'static>; 16]> {
        Some(match self.overlay()? {
            Button::Menu => menu_tiles(self.view.screen),
            _ => {
                let screen = self.view.screen.paged();
                page_tiles(&self.pages(screen), self.shown_page(screen))
            }
        })
    }

    /// The pages of `screen` for the current track's selection and slots (`pages`).
    fn pages(&self, screen: Screen) -> Pages {
        let track = self.track();
        pages(
            screen,
            self.selected(),
            track.selected_pad.is_some(),
            &track.slots,
        )
    }

    /// A copy of the page `screen` shows; none on a screen without pages.
    fn page(&self, screen: Screen) -> Option<PageDef> {
        self.pages(screen).get(self.shown_page(screen)).copied()
    }

    /// The page `screen` shows: the page it remembers while the screen has that page, else the
    /// first. SOUND has only its Pad page while the selected pad is empty, and shows the page it
    /// remembers again once a pad with a sound is selected.
    fn shown_page(&self, screen: Screen) -> usize {
        let remembered = self.view.page(screen);
        if remembered < self.pages(screen).len() {
            remembered
        } else {
            0
        }
    }

    /// The cursor of the page `screen` shows.
    fn cursor(&self, screen: Screen) -> Cursor {
        self.view.cursor(screen, self.shown_page(screen))
    }

    /// Puts the cursor of the page `screen` shows on item `item`.
    fn move_cursor(&mut self, screen: Screen, item: usize) {
        self.view.move_cursor(screen, self.shown_page(screen), item);
    }

    /// The items of the page `screen` shows; none on a screen without pages.
    fn items(&self, screen: Screen) -> &'static [ItemDef] {
        self.page(screen).map_or(&[], |page| page.items)
    }

    /// The bar the step buttons show at `sample`, as their lights, their taps and the header's
    /// first bar number use it (S16): while following and playing the bar playing then, or the
    /// pattern's last bar while a bar past a new shorter length plays out; otherwise, and while
    /// the NOTE panel is open (S11), the cursor's.
    fn shown_bar(&self, sample: u64) -> u16 {
        self.player
            .at(sample)
            .filter(|_| self.view.following && self.view.note_panel.is_none())
            .map_or(self.view.steps.bar, |(bar, _)| {
                bar.min(self.project.patterns[usize::from(self.project.pattern)].bars - 1)
            })
    }

    /// The step cursor as shown at `sample`: the bar the step buttons show (`shown_bar`) and the
    /// start of the current track's grid step that the cursor's place lies in (S5).
    fn cursor_at(&self, sample: u64) -> StepCursor {
        let at = StepCursor {
            bar: self.shown_bar(sample),
            ..self.view.steps
        };
        StepCursor {
            place: grid_step(at, self.grid(), self.project.signature).0,
            ..at
        }
    }

    /// The first and the last column of the cursor's cell at `sample` (S6).
    fn cursor_cells(&self, sample: u64) -> (u32, u32) {
        let (signature, column) = (self.project.signature, self.column());
        let at = self.cursor_at(sample);
        (
            cell_of(at, signature, column),
            cell_of(
                StepCursor {
                    place: grid_step(at, self.grid(), signature).1 - 1,
                    ..at
                },
                signature,
                column,
            ),
        )
    }

    /// A button goes up. A tap of PADS/KEYS switches the current track's pad mode, a tap of a step
    /// enters or removes notes (`tap_step`), a tap of TEMPO turns the metronome on or off and a tap
    /// of REPEAT switches the current track's REPEAT, also while MENU or PAGE is held, and REPEAT
    /// going up then ends the held repeats where hits no longer repeat (`repeat_off`, S4). A tap of
    /// CANCEL closes the NOTE panel, the cursor staying on its cell (S12), closes the picker
    /// without choosing, answers the question no or, on SAMPLES and in the sample picker, goes up
    /// (`cancel_in_samples`) and on STEP and ROLL removes the notes of the cell the cursor showed
    /// at its press (`remove_notes`). CANCEL going up ends every erase (`end_erases`, S9). COPY
    /// going up copies the pads' sounds collected under it across the pattern, one sound as one
    /// sound's notes (`copying`, S3), and the region the arrows grew (`copy_region`, S11); after a
    /// T it does nothing more, and a tap copies the selected sound's notes in that bar of the
    /// current track (`copy`, S1).
    fn release(
        &mut self,
        button: Button,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if button == Button::Cancel {
            self.end_erases(None, sample, false, messages);
        }
        match (button, self.buttons.release(button, sample)) {
            (Button::PadsKeys, Release::Tap) => {
                let track = self.track_mut();
                track.mode = match track.mode {
                    PadMode::Pads => PadMode::Keys,
                    PadMode::Keys => PadMode::Pads,
                };
            }
            (Button::Step(step), Release::Tap) => self.tap_step(step, sample, versions, store),
            (Button::Tempo, Release::Tap) => self.set(
                METRONOME.id,
                i32::from(self.value(METRONOME.id) == 0),
                sample,
                messages,
            ),
            (Button::Repeat, Release::Tap) => self.set(
                REPEAT.id,
                i32::from(self.value(REPEAT.id) == 0),
                sample,
                messages,
            ),
            (Button::Cancel, Release::Tap) if self.view.note_panel.is_some() => {
                self.view.note_panel = None;
                self.end_held_repeats();
            }
            (Button::Cancel, Release::Tap)
                if matches!(self.view.picker, Some((Picker::Sample(_), _))) =>
            {
                self.cancel_in_samples(sample, messages);
            }
            (Button::Cancel, Release::Tap) if self.view.picker.is_some() => {
                self.view.picker = None;
                self.end_held_repeats();
            }
            (Button::Cancel, Release::Tap) if self.view.question.is_some() => {
                self.view.question = None;
            }
            (Button::Cancel, Release::Tap) if self.view.screen == Screen::Samples => {
                self.cancel_in_samples(sample, messages);
            }
            (Button::Cancel, Release::Tap)
                if matches!(self.view.screen, Screen::Step | Screen::Roll) =>
            {
                let (pattern, place) = self.cancel_at;
                self.remove_notes(
                    pattern,
                    grid_keys(place, self.grid(), self.project.signature),
                    self.cell_pitch(),
                    sample,
                    versions,
                    store,
                );
            }
            (Button::Copy, release) => match (self.copying.take(), release) {
                (Some(Copying::Pads(set)), _) if set.len() == 0 => self.nothing_to_copy(),
                (Some(Copying::Pads(set)), _) => self.copy(
                    self.project.pattern,
                    self.project.track,
                    Clipped::Pattern(self.project.patterns[usize::from(self.project.pattern)].bars),
                    set.sounds(&self.project.pool),
                    store,
                ),
                (Some(Copying::Region(region)), _) => {
                    self.end_held_repeats();
                    self.copy_region(region, store);
                }
                (None, Release::Tap) => match self.track().selected_sound {
                    Some(sound) => self.copy(
                        self.copy_at.0,
                        self.project.track,
                        Clipped::Bar(self.copy_at.1.bar),
                        Sounds::One(sound, None),
                        store,
                    ),
                    None => self.nothing_to_copy(),
                },
                _ => {}
            },
            _ => {}
        }
        if button == Button::Repeat {
            self.repeat_off(sample, messages);
        }
    }

    /// Takes every held arrow, - and +, so they stop repeating and act again only after a new
    /// press. Their repeats would otherwise carry on into what changed under them: the tiles of a
    /// counted MENU or PAGE, the sound picker as it opens or closes, the NOTE panel as it opens,
    /// closes or flips and the cursor as COPY lets go of the region its arrows grew.
    fn end_held_repeats(&mut self) {
        for held in REPEATING {
            self.buttons.take(held);
        }
    }

    /// Sends the next message, stamped with `sample` or with the sample of its replay record
    /// (`stamped`). The control part waits for the report of a `UseTable` and of a `ForgetSample`.
    fn send(
        &mut self,
        sample: u64,
        kind: MessageKind,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let number = self.next_number;
        messages
            .push(Message {
                number,
                at: self.stamped(number, sample),
                kind,
            })
            .expect("the step leaves room for every message of an event");
        if matches!(
            kind,
            MessageKind::UseTable { .. } | MessageKind::ForgetSample { .. }
        ) {
            *self
                .awaited
                .iter_mut()
                .find(|slot| slot.is_none())
                .expect("the control part waits for at most `AWAITED` messages at a time") =
                Some((number, kind));
        }
        self.next_number += 1;
    }

    /// The sample of the replay record of the message or version `number`, or `sample` when it has
    /// none. Records of lower numbers have nothing left to stamp and are dropped.
    fn stamped(&mut self, number: u32, sample: u64) -> u64 {
        while self.replay.peek().is_some_and(|(head, _)| head < number) {
            self.replay.pop();
        }
        let record = self.replay.peek().filter(|&(head, _)| head == number);
        if record.is_some() {
            self.replay.pop();
        }
        record.map_or(sample, |(_, sample)| sample)
    }

    /// The current track.
    fn track(&self) -> &Track {
        &self.project.tracks[usize::from(self.project.track)]
    }

    /// What the pads of the current track play in KEYS mode.
    fn keyboard(&self) -> Keyboard {
        self.project.keyboard(self.project.track)
    }

    fn track_mut(&mut self) -> &mut Track {
        &mut self.project.tracks[usize::from(self.project.track)]
    }

    /// The current track's grid: the ticks of one grid step.
    fn grid(&self) -> u32 {
        // At least 80, so it fits.
        self.track().value(GRID.id) as u32
    }

    /// The current track's swing.
    fn swing(&self) -> Swing {
        self.track().swing()
    }

    /// The ticks a column of STEP and ROLL stands for at the current track's grid (S3).
    fn column(&self) -> u32 {
        column_ticks(self.grid())
    }

    /// The selected sound of the current track.
    fn selected(&self) -> Option<&Sound> {
        self.track().selected_sound.map(|sound| {
            self.project
                .pool
                .get(sound)
                .expect("a selected sound is in the pool")
        })
    }

    /// The selected sound's file while the audio part may read it (`playable`); none for a synth,
    /// a missing file or a file it may not read, whose waveform shows no peaks and whose points
    /// stay where they are (S15).
    fn sample_file(&self) -> Option<SampleFile> {
        match self.selected()?.engine {
            Engine::Sample(Sample::File(file)) => self.playable(file),
            Engine::Sample(Sample::Missing(_)) | Engine::Synth => None,
        }
    }
}

impl Default for Control {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(all(test, not(feature = "loom")))]
mod tests;
