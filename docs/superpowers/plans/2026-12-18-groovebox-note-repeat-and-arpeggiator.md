# Groovebox Note Repeat and Arpeggiator Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 4 of 6 for Milestone 6 ("Groove"), the first milestone of version 2. The owner split Groove
into six plans on 2026-12-13: the grid; swing and tap tempo; scales and chords; note repeat and the
arpeggiator; step extras; randomization. This plan is written against `b1f7dfa0`. It also carries
what plan 3 left for it: the owner's look at scales and chords in the app and the drift re-bless.

**Goal:** A REPEAT button, the 23rd function button, makes held pads repeat at their track's grid
with its swing, each repeat as loud as the pad is pressed at that moment, and in KEYS mode plays the
held keys as an arpeggio by the track's MODE and RANGE. SHIFT + REPEAT + pad, or the Keep line,
keeps a repeat running after you let go. A Repeat page on PATTERN (PAGE + 4, before Keys) and a
strip while REPEAT is held set REPEAT, GRID, MODE, RANGE and LENGTH.

**Architecture:**

- **Repeats run in the sequencer,** as the pattern's notes and the metronome do, so each step lands
  on its grid position to the sample. A repeat timed by the control part would reach the audio part
  as late as a live hit and flam against the pattern. The control part's player and the audio part's
  sequencer take every change through one call, `Sequencer::repeat(sample, id, change)`: the control
  part calls it and sends the same change as `MessageKind::Repeat`, and the audio part calls it when
  the message applies. `advance` gives each step's notes as `Event::Repeated`. The audio part starts
  a voice for each, and the control part records them while REC is on. A hit that repeats sends no
  `NoteOn`: its first step is the repeat's.
- **A repeat is named by `RepeatId`:** a pad's on a track (`Pad { track, pad }`), or a track's
  arpeggio of held keys or of kept keys (`Arp { track, kept }`), 56 in all. The control part knows
  which sources hold which repeat (each source's note in `Notes` says what it plays); the sequencer
  knows what each repeat plays, its velocity and whether it is kept.
- **`src/repeat.rs` (new)** holds the ids, the changes, a track's settings and the arpeggiator's
  order, a pure function of the keys, the settings and the step's number.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the shell and the gallery. No new dependency.

**Spec:**

- [Groove](../specs/2026-12-13-groovebox-groove-design.md): "Note repeat and the arpeggiator",
  "Swing", "What else changes", "Changes to other specs", "Testing".
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "Controls", "Velocity and
  pressure", "Actions and bindings".
- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md): "Recording", "The PATTERN
  screen", "Bindings".
- [Look](../specs/2026-11-07-groovebox-look-design.md): the panel, the strip, the PATTERN screen,
  the lights, the computer keyboard.
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): what a track keeps.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                                    | Answer                                                                                                                                                                                                                                                                                                                                 |
| --- | ---------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | SHIFT + REPEAT + keys on a kept arpeggio | Any key stops it (2026-12-18): while a track's arpeggio is kept running, SHIFT + REPEAT + any key stops it and starts nothing. The next SHIFT + REPEAT + keys starts a new one                                                                                                                                                         |
| 2   | MIDI keys                                | Repeat like pads (2026-12-18): in PADS mode a MIDI note repeats the pad it plays, in KEYS mode its note joins the track's arpeggio, and SHIFT + REPEAT + a MIDI key keeps it running                                                                                                                                                   |
| 3   | The menu way to keep a repeat running    | A Keep line on the Repeat page (2026-12-18): OK on it waits and it shows "Play to keep". Each pad or key played meanwhile acts as under SHIFT + REPEAT; OK again, CANCEL, T1 to T4, PADS/KEYS or another page or screen end the wait, as OK on the Keys page's Shape. A context menu for such actions is a design of its own for later |

Teenage Engineering's guides (EP-133, OP-XY, OP-Z, read 2026-12-18) describe only the EP-133's
per-pad hold: SHIFT in note repeat and a pad keeps it repeating, and the same combination on the
same pad stops it. How a kept arpeggio is changed, MIDI input, the first note's timing and a pad
held before repeat are not stated.

### Settled by the specs, earlier rulings or the code

| #   | Point                       | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --- | --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | The entries                 | Groove: the track's. `REPEAT` is `ParamId(206)`, "Repeat", a switch, default 0. `ARP_MODE` is `ParamId(207)`, "Mode", a list of As played, Up, Down, Up and down, Random and Chord keyed 0 to 5, default 0. `RANGE` is `ParamId(208)`, "Range", a count from 1 to 4 shown as its number (`Unit::None`), default 1. `REPEAT_LENGTH` is `ParamId(209)`, "Length", 10% to 100%, 1% a click, default 50. All four travel in `TRAK`'s pairs                                                                                                                                                                                                                                                                                  |
| S2  | The button and its light    | `Button::Repeat`, code 22, scene name "repeat". `Lights::REPEAT`, bit 37, lit while the current track's REPEAT is on. In the browser: key A (Look lists A as free); on the panel after TEMPO in its row at x 68 mm, y 63 mm, 12 × 12 mm, label REPEAT; in the browser view the free cell before VOL. The owner checks the key and the place at his look                                                                                                                                                                                                                                                                                                                                                                 |
| S3  | When a hit repeats          | A hit that plays repeats while REPEAT is held and not taken, or while its track's REPEAT is on: not when it points under CANCEL or COPY, edits a held step or joins a shape, as those play nothing or a key alone. Pickers, questions and the NOTE panel do not stop it, as pads play there. A source held before repeat came on keeps its plain note, as the EP-133 always takes REPEAT first. With a picker or a question open REPEAT's press is taken, as TEMPO's is; under MENU or PAGE it acts as TEMPO does                                                                                                                                                                                                       |
| S4  | REPEAT's tap and repeat off | Workflow A's tap rule: a tap flips the current track's REPEAT, sent as a value; a hit or a turn while it is held spoils the tap. When repeat goes off for a track (REPEAT let go while the track's REPEAT is off, or REPEAT set to Off while REPEAT is not held), every source holding a repeat that is not kept on that track lets go of it, as at its release, and stays held sounding nothing (`Plays::Nothing`)                                                                                                                                                                                                                                                                                                     |
| S5  | Pads                        | Groove: a pad's repeat (`Pad { track, pad }`) plays the pad's sound at its unchanged pitch, as its hit would. A MIDI note in PADS mode plays the pad it folds onto (answer 2). A hit on a pad whose repeat runs on its track starts nothing of its own: it holds that repeat, which takes this hit's velocity and then its pressure, and a kept repeat stays kept at the release. A repeat that is not kept ends when its last source lets go                                                                                                                                                                                                                                                                           |
| S6  | Keys                        | Groove: in KEYS mode a key that repeats joins the track's held arpeggio (`Arp { track, kept: false }`), starting it when none runs. The key is a pad's chord (`Keyboard::chord`) or a MIDI key's own note (answer 2). Its release takes the key out; a held arpeggio ends with its last key. Keys played with repeat on beside a kept arpeggio join the held one, which runs beside the kept one                                                                                                                                                                                                                                                                                                                        |
| S7  | When steps fall, playing    | Groove: the first step sounds at the hit's sample and counts for the grid position nearest where it was heard (`snap` of the tick of the sample less the output delay, with the track's swing). Each next step falls on the next grid position of the track's grid as its swing hears it, counted from each bar's start, so a bar's last step without its pair stays. A change of GRID, SWING, the tempo, a pattern switch or a meter takes hold from the next step: the first grid position heard after the last step's. After PLAY or a jump, the first whose sample comes after the last step's. The count-in's grid is straight                                                                                     |
| S8  | When steps fall, stopped    | Groove: step k after the first falls k grid steps after it at the tempo, odd steps late by the swing as the second of a pair. A tempo change counts on from the last step, and so does STOP, which makes the last step the new first. The sequencer keeps the latest tempo it was given (`play`, `retime`, `set_tempo`) for this                                                                                                                                                                                                                                                                                                                                                                                        |
| S9  | Length and loudness         | Groove: a step sounds `grid × LENGTH / 100` straight ticks from its grid position, heard with swing, so a first step played early or late ends where its position's would, at least a tick after it starts; let go of, the step sounding plays to its end. Its velocity, with VELOCITY on: the latest pressure of its sources since their hit, at least 1, and before any pressure the hit's velocity. With VELOCITY off every step plays at 127; the mouse and computer keys hit at 127 and send no pressure. A MIDI note's pressure changes the repeat it holds, channel pressure every repeat a MIDI note holds. A kept repeat keeps the velocity it had when its last source let go                                 |
| S10 | Where steps sound           | Workflow B: repeats sound on a muted track and under an erase, as live hits do. They light pads as the sequencer's notes do (`sounding`). At one sample, pattern starts come before repeat steps, and repeats go in `RepeatId` order                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S11 | The arpeggio's order        | Groove and its calls: the notes of one octave are each key's chord from its lowest pitch, keys in the order pressed, a pitch listed already left out. RANGE r: those, then the same 12 higher, for r octaves, pitches above 127 left out. As played plays that list; Up its distinct pitches from the lowest and Down from the highest; Up and down plays Up, then Down without its first and last, so top and bottom sound once a turn; Random plays one of Up's pitches a step (S12); Chord plays one octave's notes together, the octaves a step each in turn. Step k plays item k modulo the list's length, k counted from the arpeggio's first step, so a key pressed or let go changes the steps from the next on |
| S12 | Random                      | Foundation's seeds: step k picks Up's item `seed(first.wrapping_add(k)) % n`, `first` being the low 32 bits of the arpeggio's first step's sample, so a replay picks the same and two arpeggios started apart differ                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S13 | Recording                   | Groove: while REC is on, each step goes in as an ordinary note at each of its pitches: at its grid position with the swing taken out, S9's length in straight ticks, its velocity and no pressure curve, in the pattern that position lands in (`pattern_at`), replacing a note of the same sound, pitch and start, counted, and "Full" as for a take. A step heard before the pattern's start is dropped; a first step armed in the count-in that counts for the pattern's first tick goes in at the first beat, as a take does. Kept repeats record too. Stopped, nothing records                                                                                                                                     |
| S14 | Keeping a repeat running    | Groove and answers 1 to 3: REPEAT pressed while SHIFT is held is taken and keeps (`keeping`) while both stay held; so does the Keep wait. Keeping, in PADS mode a pad whose repeat is kept stops it and sounds nothing; another starts its repeat kept, or makes its running one kept. In KEYS mode, while the track keeps no arpeggio, a key starts one, kept, and each key pressed before all of those are up joins it; while it keeps one, a key stops it and starts nothing, and so does each key pressed before all of those are up (`Plays::Stopped`). A kept key's release takes nothing out. MIDI keys alike                                                                                                    |
| S15 | What ends repeats           | Groove: STOP ends every kept repeat, playing or stopped (`Stop` and `Silence`); held ones go on (S8). `ClearSounds` (an opening) ends every repeat and `DeleteSound` the sound's, in both parts. A change for a repeat that does not run does nothing                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S16 | Lights                      | Groove: a kept pad of the current track blinks with the beat in place of its own light, in PADS mode; in KEYS mode the pads of its kept arpeggio's keys do (`Keyboard::pad` of each key's lowest pitch). Stopped, the beat counts from the kept repeat's first step at the tempo, as CANCEL's blink counts from its press                                                                                                                                                                                                                                                                                                                                                                                               |
| S17 | The Repeat page             | Groove: PATTERN's fourth page, PAGE + 4, header "Pattern Repeat": Repeat (no encoder; OK flips it as a tap does), Grid on encoder 1, Mode on 2, Range on 3, Length on 4, then Keep (no encoder, answer 3). Keys becomes PAGE + 5, as plan 3's S13 foresaw. Keep shows "None" while the current track keeps nothing running, otherwise how many it keeps ("1 running", "3 running", a kept arpeggio counting 1), and "Play to keep" while its wait runs                                                                                                                                                                                                                                                                  |
| S18 | The repeat strip            | Groove: while REPEAT is held and not taken, on every screen, encoders 1 to 4 hold Grid, Mode, Range and Length of the current track. It counts among TEMPO, PADS/KEYS and the held steps by which was pressed first. A turn uses REPEAT, so letting go does not tap. The cursor moves only where the screen shows the Repeat page                                                                                                                                                                                                                                                                                                                                                                                       |
| S19 | Messages                    | `MAX_MESSAGES_PER_EVENT` becomes 52: channel pressure or REPEAT's release can change every repeat a source holds, 12 pads on each of the 4 tracks and each track's held arpeggio. A hit or a release sends at most one `Repeat`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S20 | Saved projects              | No new format: four pairs more in each `TRAK`. A project saved before this plan opens with REPEAT Off, Mode As played, Range 1 and Length 50%                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| S21 | Working memory              | Each sequencer gains 56 repeats, the 8 arpeggios holding up to `ARP_KEYS` keys each, and the control part a ring of `SOUNDING` steps. If the compile-time check asks for more, raise by what it asks rounded up to 4 KB and name it in the report                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S22 | The worst case              | Groove's "Testing": the busiest batch of `worst-case.scene` also starts repeat steps. If its operation count passes `worst_batch_operations`, stop and report the count: raising it is the owner's call                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

## Global Constraints

- Never add anything about Claude, Claude Code or Anthropic to commits or repo files. Commit with
  exactly the message the task gives.
- Never remove existing comments. Comment only the why the code cannot show, in one line; a known
  limit gets `shortcut: <the limit>, <when to upgrade>`.
- Inline new variables and functions used only once. YAGNI, DRY, a small diff.
- Prose in specs, comments and messages: no em-dashes, no Oxford commas, plain words.
- No dependency changes: never run `npm install`, never regenerate `Cargo.lock` or
  `package-lock.json`.
- Do not push. Windows machine: `&>/dev/null`, not `>/dev/null 2>&1`.
- The core (`packages/groovebox-core/crates/groovebox-core`, `src/` below) is `no_std`, never
  allocates, has no statics and no platform code; `cfg(test)` and the `harness` feature may use
  `std`. It must stay within `working_memory` (`device.rs` checks it at compile time).
- With REPEAT off on every track and REPEAT not held, a new project's state, every task leaves
  playing, recording, editing and the screens exactly as they are, but for the Repeat page and its
  tile under PAGE on PATTERN, Keys moving to PAGE + 5, the repeat strip while REPEAT is held and the
  REPEAT key on the panel. Existing tests keep their assertions, changing only the Keys page's step
  (PAGE + 5) and, where a test fills the message queue, the room `MAX_MESSAGES_PER_EVENT` asks for.
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only in Task 9, with `-- --test-threads=1`. A run stopped for low memory is simply run again.

## Review Focus

- **A step at the loop point or a pattern switch:** a repeat held over the pattern's end or a switch
  at a bar line plays the new bar's first grid position once, neither twice nor skipped. Task 4.
- **A release at the sample of a step:** the release comes first, so that step does not sound, and
  the step sounding before it plays to its end. Task 6.
- **REPEAT let go, or a track's REPEAT set Off, while kept repeats run there:** only the held ones
  end; the kept ones go on and keep their velocity. Task 8.
- **A sound deleted or a project opened while its repeats run:** both sequencers end them, no step
  records a sound gone from the pool, and the sources' later releases send nothing that panics.
  Tasks 4 and 8.
- **The fastest grid at the top tempo:** 1/64T (80 ticks) at 300 BPM with LENGTH 100% and twelve
  repeats: each step comes strictly after the last, ends come before starts at one sample, and a
  full sounding table ends the note ending soonest instead of panicking. Task 4.

## Not in this plan

- Ratchets, conditions and nudge, and the worst case's notes of 8 hits (plan 5); randomization (plan
  6).
- The context menu the owner wondered about (answer 3), a design of its own.
- Look's pictures: none is redrawn; the gallery shows the core's frames beside the old pictures.

## Shared interfaces

```rust
// src/repeat.rs (new)
/// Every repeat: each pad's on each track, and each track's held and kept arpeggio.
pub const REPEATS: usize = 4 * (PADS as usize + 2);
/// The most keys an arpeggio holds: every pad and every MIDI note.
pub const ARP_KEYS: usize = PADS as usize + 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RepeatId {
    Pad { track: u8, pad: u8 },
    Arp { track: u8, kept: bool },
}
impl RepeatId { pub fn track(self) -> u8; }

/// A change to a repeat, which both sequencers take (S5 to S9, S14, S15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatChange {
    /// Starts it, its first step at once, counting for the grid position nearest the sample
    /// `heard`; on a running repeat it only makes it kept when `kept`.
    Start { sound: SoundNumber, key: Chord, velocity: u8, kept: bool, heard: u64 },
    /// An arpeggio's key pressed or let go: it plays from the next step; a held arpeggio ends with
    /// its last key.
    Key { key: Chord, down: bool },
    Velocity(u8),
    /// No more steps; the sounding one plays to its end.
    End,
}

/// A track's ARP_MODE, RANGE and REPEAT_LENGTH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatSettings { pub mode: u8, pub range: u8, pub length: u8 }

/// The pitches that step `step` of an arpeggio of `keys` plays, a bit for each MIDI note (S11);
/// `random` picks Random's (S12).
pub fn arp_step(keys: &[Chord], settings: RepeatSettings, step: u32, random: u32) -> u128;

// src/sequencer.rs
Event::Repeated { id: NoteId, track: u8, note: Note, tick: u64 }   // `note` at its grid position; `tick` its straight run tick
pub struct Repeating { pub kept: bool, pub velocity: u8, pub since: u64 }   // `since`: its first step's sample
impl Sequencer {
    pub fn repeat(&mut self, sample: u64, id: RepeatId, change: RepeatChange);
    pub fn repeating(&self, id: RepeatId) -> Option<Repeating>;
    /// An arpeggio's keys in the order pressed, or a pad repeat's one.
    pub fn repeat_keys(&self, id: RepeatId) -> &[Chord];
    pub fn set_repeat(&mut self, track: u8, settings: RepeatSettings);
    pub fn set_tempo(&mut self, tempo: u32);
    /// Ends every repeat with `all`, else every kept one (S15).
    pub fn end_repeats(&mut self, all: bool);
    pub fn forget_sound(&mut self, sound: SoundNumber);
    /// The sample of the next repeat step, playing or stopped.
    pub fn next_repeat(&self) -> Option<u64>;
}

// src/message.rs
MessageKind::Repeat { repeat: RepeatId, change: RepeatChange }

// src/param/mod.rs
pub const REPEAT: Entry; pub const ARP_MODE: Entry; pub const RANGE: Entry; pub const REPEAT_LENGTH: Entry;

// src/project/track.rs
impl Track { pub fn repeat_settings(&self) -> RepeatSettings; }

// src/input.rs, src/lights.rs
Button::Repeat   // code 22
Lights::REPEAT   // 37

// src/control/notes.rs
pub enum Plays { Notes, Repeat(RepeatId), Stopped, Nothing }
pub struct Note { /* … */ pub plays: Plays }   // only `Plays::Notes` takes IDs
pub fn start(&mut self, source, track, pad, chord, take, plays: Plays) -> Option<NoteId>;

// src/control/pages.rs
ItemKind::Keep; pub(super) const REPEAT_PAGE: PageDef;

// src/control/mod.rs
fn repeating(&self, track: u8) -> bool;      // S3
fn keeping(&self) -> bool;                   // S14
fn change_repeat(&mut self, sample: u64, id: RepeatId, change: RepeatChange, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>);
keep_press: bool                             // REPEAT pressed under SHIFT, until its release
keep_wait: bool                              // answer 3
repeated: Ring<(u8, Note, u64, u64), SOUNDING>   // track, note, tick, sample of each step heard
```

## File structure

- `src/repeat.rs` (new): ids, changes, settings, `arp_step`. `src/lib.rs`: `pub mod repeat;`.
- `src/param/mod.rs`: the four entries. `src/project/track.rs`: `repeat_settings`, the `values`
  comment. `src/project/file.rs`: tests only.
- `src/input.rs`, `src/lights.rs`: the button and its light.
- `src/sequencer.rs`: repeats, their timing, `Event::Repeated`. `src/message.rs`: `Repeat`,
  `MAX_MESSAGES_PER_EVENT`. `src/audio/mod.rs`: applying and playing them.
- `src/control/notes.rs`: `Plays`. `src/control/mod.rs`: hits, releases, pressure, REPEAT's press
  and release, the lights, `encoder_items`, `use_item`, the events, `keeping`.
  `src/control/record.rs`: recording steps. `src/control/transport.rs`: STOP. `src/control/open.rs`:
  the player's settings. `src/control/pages.rs`, `src/control/draw.rs`: the page, Keep, the strip.
- Tests: `src/repeat.rs`, `src/param/mod.rs`, `src/project/file.rs`, `src/sequencer.rs`,
  `src/audio/mod.rs`, `src/lights.rs`, `src/control/tests/repeat.rs` (new, with `mod repeat;`),
  `src/control/tests/keys.rs`, the tests that draw PATTERN under PAGE.
- `crates/groovebox-drift/src/scene.rs`: the name. `apps/groovebox/source/shell/protocol.ts`,
  `keyboard.ts`, `panelLayout.ts`, `present.ts`, `lights.ts`, `shell.ts` and their tests.
- `scenes/repeat.scene` and `scenes/arp.scene` (new), `scenes/keys.scene`, `scenes/worst-case.scene`
  and re-blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`; `.changeset/groovebox-note-repeat-and-arpeggiator.md`.
- Specs: Groove, Workflow A, Workflow B, Look, Project model.

---

### Task 1: The specs record note repeat and the arpeggiator

**Files:**

- Modify: `docs/superpowers/specs/2026-12-13-groovebox-groove-design.md`,
  `docs/superpowers/specs/2026-11-03-groovebox-workflow-a-design.md`,
  `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`.

- [ ] **Step 1: Groove**

  "The REPEAT button" gains, after "My proposals, approved":

  - "**A kept arpeggio (owner's choice, 2026-12-18):** while a track's arpeggio is kept running,
    SHIFT + REPEAT + any key stops it and starts nothing; the next SHIFT + REPEAT + keys starts a
    new one."
  - "**The menu way (owner's choice, 2026-12-18):** a Keep line on the REPEAT page. OK on it waits,
    showing "Play to keep", and each pad or key played meanwhile acts as with SHIFT + REPEAT; OK
    again, CANCEL, T1 to T4, PADS/KEYS or another page or screen end the wait."
  - "My calls: a hit repeats while REPEAT is held or its track's REPEAT is on, unless it points
    under CANCEL or COPY, edits a held step or joins a chord shape; a pad held before repeat came on
    keeps its plain note. When repeat goes off, the held pads stop repeating and sound nothing more
    until let go. A hit on a pad already repeating holds that repeat. A kept pad pressed under
    SHIFT + REPEAT stops and sounds nothing. Deleting a sound or opening a project ends its
    repeats."

  "When repeats fall and how loud they are" gains: "My calls: while stopped, each repeat falls a
  grid step after the one before at the tempo, every second one late by the swing; STOP counts on
  from the last. Let go of, the repeat sounding plays to its LENGTH. A repeat takes the latest
  pressure, at least 1, and before any the hit's velocity; a kept one keeps the velocity it had at
  its release. Repeats sound on a muted track as live hits do. A recorded repeat has no pressure
  curve."

  "The arpeggiator" gains:

  - "**A MIDI keyboard (owner's choice, 2026-12-18)** repeats and arpeggiates as the pads do: in
    PADS mode a key repeats the pad it plays, in KEYS mode its note joins the arpeggio."
  - "My calls: each key's chord counts from its lowest note, keys in the order pressed, a note two
    keys share once; RANGE adds the same an octave up for each octave. Chord with RANGE plays the
    held keys, then the same an octave up, a step each. A key pressed or let go changes what plays
    from the next step on, counted from the arpeggio's first step. Keys played with REPEAT beside a
    kept arpeggio run their own."

- [ ] **Step 2: Workflow A**

  - "Controls": "That makes 22 function buttons" becomes "That makes 22 function buttons, and
    Groove's REPEAT a 23rd".
  - "Actions and bindings": rows "REPEAT | Repeat the pads while held; a tap switches the current
    track's REPEAT; held, shows GRID, MODE, RANGE and LENGTH on encoders 1 to 4 (Groove)" and
    "SHIFT + REPEAT + pads | Keep them repeating, or stop them (Groove)". The list of buttons that
    act as a tap gains REPEAT. "Other controls under MENU or PAGE" and the picker paragraph treat
    REPEAT as TEMPO.
  - "Velocity and pressure" gains: "With REPEAT, pressure sets each repeat's velocity (Groove)."

- [ ] **Step 3: Workflow B**

  - "The PATTERN screen" and its pages table: a Repeat page, PAGE + 4 (REPEAT, GRID, MODE, RANGE,
    LENGTH and Keep, Groove's "The REPEAT button"); Keys becomes PAGE + 5 and loses "until REPEAT's
    page comes before it".
  - "Recording" gains: "Note repeat and the arpeggiator record each repeat as an ordinary note at
    its grid position, LENGTH long (Groove)."

- [ ] **Step 4: Look and the Project model**

  - Look: the panel's row "REC, PLAY, STOP, TEMPO" gains REPEAT after TEMPO, and the browser view's
    free cell before VOL holds it; the computer keyboard gains "REPEAT on A" and loses A from the
    free keys; the lights table gains "REPEAT | while the current track's REPEAT is on" and the pads
    row "a kept pad, or a key of a kept arpeggio, blinks with the beat"; the strip gains "the repeat
    strip (Grid, Mode, Range, Length) while REPEAT is held"; PATTERN has five pages, Repeat at
    PAGE + 4 (header "Pattern Repeat", Repeat, Grid on encoder 1, Mode on 2, Range on 3, Length on
    4, then Keep: "None", "3 running" or "Play to keep") and Keys at PAGE + 5.
  - Project model: a track keeps "REPEAT, MODE, RANGE and LENGTH" beside GRID and SWING.

- [ ] **Step 5: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the five specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox note repeat decisions in the specs"`

---

### Task 2: REPEAT, MODE, RANGE and LENGTH

**Files:**

- Create: `src/repeat.rs` (`RepeatSettings` only). Modify: `src/lib.rs`, `src/param/mod.rs`,
  `src/project/track.rs`, `src/project/file.rs` (tests).

**Interfaces:**

- Produces: `REPEAT`, `ARP_MODE`, `RANGE`, `REPEAT_LENGTH`, `RepeatSettings`,
  `Track::repeat_settings`.

- [ ] **Step 1: Write the failing tests**

  In `param/mod.rs`: `repeat_mode_range_and_length_are_the_tracks`: each entry's
  `(id, scope, default)` as S1; `text(&REPEAT, 1) == "On"`, `text(&ARP_MODE, 3) == "Up and down"`,
  `text(&ARP_MODE, 5) == "Chord"`, `text(&RANGE, 4) == "4"`, `text(&REPEAT_LENGTH, 50) == "50%"`.
  The track defaults test becomes
  `defaults::<10>(ENTRIES, Scope::Track) == [65_535, 0, 480, 50, 0, 145, 0, 0, 1, 50]`.

  In `project/track.rs`: `a_tracks_repeat_settings_are_its_mode_range_and_length`:
  `Track::new().repeat_settings() == RepeatSettings { mode: 0, range: 1, length: 50 }`, and after
  setting ARP_MODE 4, RANGE 3 and REPEAT_LENGTH 25, `{ mode: 4, range: 3, length: 25 }`.

  In `project/file.rs`: the every-field test also sets `tracks[1]` REPEAT 1, ARP_MODE 4, RANGE 3 and
  REPEAT_LENGTH 25; the `TRAK` with only TRACK_LEVEL and MUTE also reads the four defaults; the
  listing test's `TRAK 97` becomes `TRAK 129`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- param:: file:: track::`. Expected: FAIL (no `REPEAT`).

- [ ] **Step 3: Implement**

  The entries as S1, in `ENTRIES` after OWN_SHAPE; RANGE takes `unit: Unit::None`. `repeat.rs` holds
  `RepeatSettings`; `repeat_settings` reads the three values as `swing` reads its two.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Give groovebox tracks REPEAT, MODE, RANGE and LENGTH"`

---

### Task 3: The REPEAT button, its page and its strip

**Files:**

- Modify: `src/input.rs`, `src/lights.rs`, `src/control/pages.rs` (`REPEAT_PAGE`),
  `src/control/mod.rs` (`press`, `release`, `encoder_items`, `reach`, `lights`),
  `src/control/draw.rs` (the strip on SAMPLES and POOL), `src/control/tests/repeat.rs` (new),
  `src/control/tests.rs` (`mod repeat;`), `src/control/tests/keys.rs` (PAGE + 5), the tests that
  draw PATTERN under PAGE, `crates/groovebox-drift/src/scene.rs`,
  `apps/groovebox/source/shell/protocol.ts`, `keyboard.ts`, `panelLayout.ts`, `present.ts`,
  `lights.ts`, `shell.ts`, `apps/groovebox/tests/protocol.test.ts`, `keyboard.test.ts`,
  `panelLayout.test.ts`, `lights.test.ts`.

**Interfaces:**

- Consumes: the entries (Task 2).
- Produces: `Button::Repeat`, `Lights::REPEAT`, `REPEAT_PAGE` with Repeat, Grid, Mode, Range and
  Length (Task 8 adds Keep).

- [ ] **Step 1: Write the failing tests**

  In `control/tests/repeat.rs`:

  - `a_tap_of_repeat_switches_the_tracks_repeat_and_lights_it`: a tap of REPEAT: `tracks[0]` REPEAT
    1, sent `SetParam { target: Track(0), id: REPEAT.id, value: 1 }`, `rig.lit()` holds
    `Lights::REPEAT`; T2: not lit; a tap: T2's on; T1: lit.
  - `a_hit_or_a_turn_under_repeat_is_no_tap_and_shift_repeat_does_nothing`: REPEAT held, a pad hit,
    let go: REPEAT stays 0; the same with an encoder turn; SHIFT held, a tap of REPEAT: 0.
  - `holding_repeat_shows_the_repeat_strip_on_every_screen`: on STEP, REPEAT held: the strip Grid
    "1/16", Mode "As played", Range "1", Length "50%"; encoder 1 +1: GRID 640; encoder 2 +1: mode 1;
    encoder 3 +1: range 2; encoder 4 −10: length 40, each sent as `Track(0)`; let go: REPEAT 0. The
    same strip on POOL.
  - `the_first_of_tempo_pads_keys_repeat_and_the_steps_pressed_counts`: TEMPO then REPEAT: the
    timing strip; REPEAT then PADS/KEYS: the repeat strip.
  - `the_repeat_page_holds_repeat_grid_mode_range_and_length`: MENU + 9, PAGE + 4: header "Pattern
    Repeat", items Repeat "Off", Grid "1/16", Mode "As played", Range "1" and Length "50%"; OK on
    Repeat: "On" and lit; PAGE + 5: "Pattern Keys"; a turn under REPEAT on the Repeat page moves the
    cursor to the encoder's item, on the Timing page it stays.
  - `repeat_does_nothing_with_a_picker_or_a_question_open`: the sound picker open, a tap of REPEAT:
    REPEAT 0, the picker open.

  In `lights.rs`: the bit order test lists `Lights::REPEAT` last, `(0..38)`.

  In the drift crate's `scene.rs`: `button_name(Button::Repeat) == "repeat"`.

  In the shell tests: `['repeat', 22]` in `protocol.test.ts`; `['KeyA', 'repeat']` in
  `keyboard.test.ts`; `panelLayout.test.ts` counts `23 + 16 + 4 + 1 + 12` controls and places
  `['repeat', [68, 63, 12, 12]]`; `lights.test.ts`: bit 37 is `repeat`.

  The keys tests that use PAGE + 4 for the Keys page use PAGE + 5; the tests that draw PATTERN's
  tiles under PAGE expect a Repeat tile before Keys.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::repeat lights::`, then from
  `apps/groovebox`:
  `npx vitest run tests/protocol.test.ts tests/keyboard.test.ts tests/panelLayout.test.ts tests/lights.test.ts`.
  Expected: FAIL.

- [ ] **Step 3: Implement**

  S2, S4, S17 and S18. `Button::Repeat` is code 22 in `code` and `from_code`; `Buttons`' slots
  follow. REPEAT is dropped as TEMPO is with a picker, question or panel open, and taken when
  pressed under SHIFT. Its tap in `release` sets REPEAT as `set` does. `encoder_items` counts
  `[Tempo, PadsKeys, Repeat, steps…]` and gives `REPEAT_PAGE`'s items with an encoder for REPEAT.
  `REPEAT_PAGE` is listed after PATTERNS and before KEYS. `Lights::REPEAT` is lit as S2. The strip
  shows on SAMPLES and POOL while REPEAT is held as while TEMPO is. In the shell, `'repeat'` follows
  `'plus'` in `FUNCTION_BUTTONS` (its comment says codes 0 to 22), `KeyA` maps to it, the panel row
  gains it after TEMPO, `present.ts`'s free cell in the first row holds it, and `decodeLights` and
  `shell.ts` light it from bit 37.

- [ ] **Step 4: Run the full core lib suite, clippy and the shell's checks**

  From `apps/groovebox`: `npx vitest run`, `npx eslint source tests`, `npm run typecheck`. Expected:
  PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox REPEAT button, Repeat page and repeat strip"`

---

### Task 4: Repeats in the sequencer

**Files:**

- Modify: `src/repeat.rs` (ids, changes), `src/sequencer.rs`, `src/message.rs`, `src/audio/mod.rs`.

**Interfaces:**

- Consumes: `RepeatSettings` (Task 2).
- Produces: `RepeatId`, `RepeatChange`, `REPEATS`, `ARP_KEYS`, `Event::Repeated`, `Repeating`,
  `Sequencer::{repeat, repeating, repeat_keys, set_repeat, set_tempo, end_repeats, forget_sound, next_repeat}`,
  `MessageKind::Repeat`. An arpeggio here plays its first key's lowest pitch at every step; Task 5
  gives it its order.

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`, at 120 BPM (12.5 samples a tick) on a 1-bar pattern of 4/4 playing from sample
  0, with `fn start(sample: u64) -> RepeatChange` starting sound 1's `Chord::note(60)` at velocity
  100 heard at `sample`, and the `Event::Repeated` notes as `(sample, place, length, velocity)`:

  - `a_repeat_plays_at_once_then_on_the_grid_after_its_nearest_position`: start at 6,500 (tick 520):
    `(6_500, 480, 240, 100)`, `(12_000, 960, 240, 100)`, `(18_000, 1_440, 240, 100)`.
  - `a_press_just_before_a_grid_position_counts_for_it`: start at 5,900 (tick 472): steps at 5,900
    and 12,000, none at 6,000.
  - `repeats_take_the_tracks_swing`: SWING 75: start at 0: steps at 0, 9,000 (tick 720, place 480)
    and 12,000.
  - `a_step_ends_after_its_length_and_the_last_plays_out_after_the_end`: End at 13,000: the step at
    12,000 ends at 15,000, and none starts at 18,000.
  - `a_repeat_over_the_loop_point_plays_bar_1_once`: start at 84,000: steps at 90,000 (place 7,200)
    and 96,000 (bar 0, place 0), once each.
  - `a_grid_change_takes_hold_from_the_next_step`: start at 0; at 1,000 GRID 960 (`set_swing`): the
    next step at 12,000, then 24,000.
  - `stopped_repeats_count_from_the_first_step_at_the_tempo`: stopped, `set_tempo(12_000)`, start at
    1,000: steps at 1,000, 7,000 and 13,000; with SWING 75: 1,000, 10,000 and 13,000.
  - `play_moves_a_held_repeat_onto_the_patterns_grid_and_stop_counts_it_on`: stopped, start at 1,000
    (steps at 1,000 and 7,000); PLAY at 10,000: steps at 10,000 (the run's tick 0) and 16,000, none
    between; STOP at 20,000: the next at 22,000.
  - `velocity_changes_from_the_next_step`: start at 6,500, Velocity(40) at 7,000: the step at 12,000
    has 40.
  - `stop_and_end_repeats_end_the_kept_and_keep_the_held`: a kept repeat and a held one; `stop`:
    `repeating` of the kept one is none, the held one steps on; `end_repeats(true)` ends it too.
  - `forget_sound_ends_its_repeats`: two repeats of sounds 1 and 2; `forget_sound(SoundNumber(1))`:
    only sound 2's steps on.
  - `a_muted_track_still_repeats`: `mute(0, true)`: the steps still come.
  - `next_repeat_gives_the_next_steps_sample`: after a start at 6,500 and an advance to 6,500:
    `Some(12_000)`; with none running, `None`.
  - `the_fastest_grid_at_the_top_tempo_steps_on_without_a_double`: 300 BPM, GRID 80, LENGTH 100, 12
    pad repeats on track 0: every step strictly after its repeat's last, at one sample each end
    before each start, no panic with the table full.

  In `audio/mod.rs`: `a_repeat_message_plays_its_steps_as_voices`: a synth, `Play` at 0, `Repeat`
  Start at 6,500 and End at 20,000: voices start at 6,500, 12,000 and 18,000 at pitch 60 and end
  after 240 ticks; a `Silence` while stopped ends a kept repeat and a `ClearSounds` every repeat;
  `SetParam` of TEMPO while stopped times its steps.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- sequencer:: audio::`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S7 to S10 and S15. The sequencer keeps each repeat by `RepeatId` (pads in one array, the eight
  arpeggios with their `ARP_KEYS` keys in another), each track's `RepeatSettings` and the latest
  tempo. A repeat keeps its last step's sample and, while stopped, the run that times it. `advance`
  gives repeat steps and their ends while stopped too; each step's notes take numbers and table
  slots as pattern notes do, and its `Note` holds its grid position (`place` of its straight tick)
  for the control part. A new `next_grid(tick, swing)` gives the first grid position heard at `tick`
  or later, counted from its bar's start as `snap` counts. `stop` ends every kept repeat, `play` and
  `retime` take the new run as S7 says. `MAX_MESSAGES_PER_EVENT` is 52, its comment as S19. The
  audio part applies `Repeat` with the message's `at`, starts a voice for each `Event::Repeated` as
  for `Start` whatever the mute, gives `set_repeat` the three entries' track values and `set_tempo`
  TEMPO's, `Play`'s and `Tempo`'s tempo, and calls `end_repeats(false)` on `Silence`,
  `end_repeats(true)` on `ClearSounds` and `forget_sound` on `DeleteSound`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Play groovebox repeats on the grid in the sequencer"`

---

### Task 5: The arpeggiator's order

**Files:**

- Modify: `src/repeat.rs` (`arp_step`), `src/sequencer.rs`.

**Interfaces:**

- Consumes: `RepeatChange::Key`, the arpeggios (Task 4).
- Produces: `arp_step`.

- [ ] **Step 1: Write the failing tests**

  In `repeat.rs`, with `fn notes(bits: u128) -> Vec<u8>`, keys as `Chord::note` unless said, and
  `fn steps(keys, mode, range, count) -> Vec<Vec<u8>>` stepping from 0 with `random` 7:

  - `as_played_plays_the_keys_in_the_order_pressed`: keys 67, 60, 64, As played: 67, 60, 64, 67.
  - `up_and_down_go_by_pitch`: Up: 60, 64, 67, 60; Down: 67, 64, 60, 67.
  - `up_and_down_plays_top_and_bottom_once_a_turn`: Up and down: 60, 64, 67, 64, 60, 64; one key:
    60, 60.
  - `range_adds_the_keys_an_octave_up_for_each_octave`: Up, range 2: 60, 64, 67, 72, 76, 79; As
    played of 67 and 60, range 2: 67, 60, 79, 72; one key 60, range 3: 60, 72, 84.
  - `a_chord_key_arpeggiates_its_chord`: `Chord { pitch: 57, shape: 137 }`, Up: 57, 60, 64.
  - `a_pitch_two_keys_share_plays_once`: `Chord { pitch: 60, shape: 145 }` then 64, As played: 60,
    64, 67.
  - `chord_plays_the_keys_together_an_octave_a_step`: Chord, range 2: [60, 64, 67], [72, 76, 79],
    [60, 64, 67].
  - `random_plays_ups_note_of_its_number`: Random: `arp_step(keys, …, 0, 7)` is Up's item 7 % 3, 64.
  - `notes_above_127_are_left_out`: key 120, Up, range 2: 120, 120.

  In `sequencer.rs`: `an_arpeggio_plays_its_keys_by_mode_and_takes_keys_from_the_next_step`: an
  `Arp { track: 0, kept: false }` started with 60 at 0, Up; Key 64 down at 1,000: steps at 0, 6,000
  and 12,000 play 60, 64 and 60; Key 60 up at 13,000: 18,000 plays 64; Key 64 up: no more steps.
  `a_random_arpeggio_plays_the_same_on_every_run`: two sequencers given the same calls give the same
  steps.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- repeat:: arpeggio`. Expected: FAIL.

- [ ] **Step 3: Implement `arp_step` and use it in `advance`**

  S11 and S12. `arp_step` walks the keys without allocating: Up's item k is the k-th set bit of the
  octaves' pitch bits; As played's walks keys and octaves in order, skipping a pitch its octave
  listed already. The sequencer counts each arpeggio's steps from its first and passes
  `seed(first.wrapping_add(step))` (`dsp::osc::seed`). A step of an arpeggio with no key left plays
  nothing.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Order the groovebox arpeggio by MODE and RANGE"`

---

### Task 6: Pads and keys repeat

**Files:**

- Modify: `src/control/notes.rs` (`Plays`), `src/control/mod.rs` (`hit`, `end`, `input`'s pressure,
  `release` of REPEAT, `set_on`, `step`'s events, `change_repeat`, `repeating`),
  `src/control/record.rs` (`pressure`), `src/control/open.rs` (the player's settings and tempo),
  `src/control/tests/repeat.rs`.

**Interfaces:**

- Consumes: the sequencer's repeats (Tasks 4 and 5), `Button::Repeat` (Task 3).
- Produces: `Plays`, `Notes::start(…, plays)`, `Control::change_repeat`, `Control::repeating`,
  `Control::repeated` (filled here, recorded in Task 7).

- [ ] **Step 1: Write the failing tests**

  In `control/tests/repeat.rs`, with
  `fn repeats(sent: &[Message]) -> Vec<(u64, RepeatId, RepeatChange)>` keeping the `Repeat`
  messages, a synth on pad 1 and PLAY at 0:

  - `a_pad_held_under_repeat_repeats_until_its_release`: REPEAT held, pad 0 at 6,500 velocity 100,
    let go at 20,000:
    `(6_500, Pad { track: 0, pad: 0 }, Start { sound, key: Chord::note(60), velocity: 100, kept: false, heard: 6_500 })`
    and `(20_000, …, End)`; no `NoteOn`; the player's repeat runs at 19,000 and not after.
  - `the_repeat_switch_makes_hits_repeat_and_off_they_play_plain`: REPEAT on: a hit starts a repeat;
    REPEAT off: a hit sends a `NoteOn`.
  - `letting_go_of_repeat_ends_the_held_repeats`: pad 0 held, REPEAT let go at 15,000: End at
    15,000; the pad's release at 30,000 sends nothing.
  - `a_pad_held_before_repeat_keeps_its_plain_note`: pad 0, then REPEAT: no Start; the release sends
    its `NoteOff`.
  - `a_release_at_a_steps_sample_comes_first`: pad 0 at 6,500, let go at 12,000: End at 12,000 and
    no step at 12,000 in the player.
  - `pressure_sets_the_velocity_of_the_next_steps`: pad pressure 40 at 8,000: `Velocity(40)`;
    pressure 0: `Velocity(1)`; VELOCITY off: Start at 127 and no `Velocity`.
  - `a_midi_note_repeats_the_pad_it_plays`: a synth on pad 2, MIDI note 62:
    `Pad { track: 0, pad: 2 }` starts; NotePressure 50 of 62: `Velocity(50)`; channel pressure 30:
    `Velocity(30)`.
  - `a_hit_on_a_repeating_pad_holds_its_repeat`: pad 0 and MIDI note 60 (pad 0): one Start, a
    `Velocity` of the note's; the pad's release ends nothing, the note's ends it.
  - `in_keys_mode_held_keys_join_one_arpeggio`: KEYS mode, REPEAT held, pads 0 and 4: Start
    `Arp { track: 0, kept: false }` with `Chord::note(60)`, then
    `Key { key: Chord::note(64), down: true }`; MIDI 67: Key 67 down; three releases: three `Key`
    ups, and the player's arpeggio ends with the last.
  - `a_chord_key_joins_as_its_chord`: CHORD Triads, pad 0: Start with
    `Chord { pitch: 60, shape: 145 }`.
  - `no_repeat_under_cancel_a_held_step_or_the_shape_wait`: REPEAT held: CANCEL + pad, a held step +
    pad and the Shape wait send no Start.
  - `a_length_turn_reaches_the_player`: REPEAT held, encoder 4 +50 (Length 100%), pad 0 at 0: the
    player's sounding step ends at 6,000 (480 ticks); in a project opened with Length 100%, the
    same.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::repeat`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S3 to S6, S9 and S19. `hit`, past CANCEL, COPY, the held steps and the shape, starts or holds a
  repeat when `repeating(track)` (S3), its source's note taking `Plays::Repeat(id)` and no IDs;
  `end` lets go of it: End for a pad repeat no other source holds unless kept, `Key` up for a key.
  REPEAT's release and REPEAT set Off end the held repeats of tracks where repeat is off (S4).
  `pressure` sends `Velocity` where a repeat's velocity changes. `change_repeat` calls
  `player.repeat` and sends `MessageKind::Repeat`. `set_on` gives the player GRID's, SWING's and the
  three entries' changes and the tempo while stopped; the opening gives it every track's settings
  and the tempo. `step` takes `player.next_repeat()` as an event, and every `player.advance` pushes
  `Event::Repeated` into `repeated` (dropped while REC is off, until Task 7).

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Repeat groovebox pads and arpeggiate keys under REPEAT"`

---

### Task 7: Repeats record

**Files:**

- Modify: `src/control/record.rs` (`recorded`'s insertion shared, `put_repeats`),
  `src/control/mod.rs` (`step`), `src/control/tests/repeat.rs`.

**Interfaces:**

- Consumes: `Control::repeated` (Task 6), `pattern_at`, `room`, `edit`, `counted`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/repeat.rs`, REC on and playing from 0 at 120 BPM:

  - `each_step_records_a_note_at_its_grid_position_length_long`: REPEAT held, pad 0 from 6,500 to
    19,000: notes at bar 0, places 480, 960 and 1,440, length 240, velocity 100, no curve; the
    sound's count 3.
  - `a_step_records_the_velocity_it_played_at`: pressure 40 at 8,000: the notes at 960 and 1,440
    have 40.
  - `steps_record_with_the_swing_taken_out`: SWING 75: the step heard at tick 720 is stored at 480.
  - `an_arpeggio_records_what_it_plays`: KEYS mode, Chord mode, pads 0 and 4 held a beat: notes at
    60 and 64 on each step.
  - `a_step_replaces_a_note_at_its_start`: a note of the sound at 60 at place 960 already there: one
    note there afterwards, count unchanged by it.
  - `a_step_before_the_patterns_start_is_dropped_and_one_on_its_first_tick_goes_in_at_the_beat`:
    armed with the count-in: steps in the count-in record nothing, a press just before the first
    beat records a note at place 0 once the beat comes.
  - `steps_stop_recording_once_full`: as
    `a_note_short_of_room_even_with_its_curve_given_back_is_dropped`: "Full" shows and no later step
    goes in.
  - `stopped_repeats_record_nothing`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::repeat`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S13. `recorded`'s insertion of one note (room, Full, replace, count, `moment`) moves into a
  function that `recorded` and `put_repeats` share. `step` runs `put_repeats` before any later event
  once the queues have room, taking each track's steps of one pattern as one edit, as `go_in` does;
  a step heard in the count-in waits for `count_in_over` when it counts for the pattern's first tick
  and goes otherwise. A full ring drops what does not fit, with a `shortcut:` comment (more than
  `SOUNDING` notes at one sample).

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Record groovebox repeats as notes on the grid"`

---

### Task 8: Keeping repeats running

**Files:**

- Modify: `src/control/mod.rs` (`keeping`, `keep_press`, `keep_wait`, `hit`, `end`, REPEAT's press,
  `use_item` on Keep, the wait's ends, `lights`), `src/control/pages.rs` (Keep on `REPEAT_PAGE`),
  `src/control/transport.rs` (STOP), `src/control/draw.rs` (Keep), `src/control/tests/repeat.rs`.

**Interfaces:**

- Consumes: `RepeatChange::Start { kept }`, `Sequencer::{repeating, repeat_keys, end_repeats}`,
  `REPEAT_PAGE` (Task 3), `Plays` (Task 6).
- Produces: `ItemKind::Keep`, `Control::keeping`, `keep_press`, `keep_wait`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/repeat.rs`, playing from 0:

  - `shift_repeat_and_a_pad_keep_it_running_after_its_release`: SHIFT, then REPEAT, pad 0 hit and
    let go: Start with `kept: true` and no End; the player's repeat runs at 40,000; SHIFT + REPEAT
    - pad 0 again: End and no Start, and that hit sounds nothing.
  - `repeat_first_then_shift_does_not_keep`: REPEAT, then SHIFT, pad 0: `kept: false`; its release
    ends it.
  - `stop_ends_every_kept_repeat`: two kept pads, STOP: neither runs; stopped, a kept pad and STOP:
    it ends (`Silence`).
  - `letting_go_of_repeat_leaves_kept_repeats_running`: a kept pad and a held one, REPEAT let go:
    only the held one ends, the kept one keeps its velocity; the same with T1's REPEAT on and set
    Off on the Repeat page.
  - `a_kept_pad_blinks_with_the_beat`: the pad lit at 24,000 and dark at 36,000; stopped, from its
    first step at the tempo.
  - `keys_under_shift_repeat_become_a_kept_arpeggio_and_any_key_stops_it`: KEYS mode, SHIFT +
    REPEAT, pads 0 and 4 hit, let go: Start `Arp { track: 0, kept: true }`, Key 64 down, no `Key`
    up; SHIFT + REPEAT + pads 2 and 7 hit together: End only; let go and SHIFT + REPEAT + pad 7: a
    new Start.
  - `keys_played_with_repeat_beside_a_kept_arpeggio_run_their_own`: a kept arpeggio, REPEAT held,
    pad 2: Start `Arp { track: 0, kept: false }`.
  - `a_midi_key_under_shift_repeat_keeps_running`: MIDI 60 under SHIFT + REPEAT in PADS mode:
    `Pad { track: 0, pad: 0 }` kept.
  - `the_keep_line_waits_and_keeps_what_is_played`: the Repeat page ends with Keep "None" (no
    encoder); cursor on Keep, OK: "Play to keep"; pad 0 hit and let go: kept; OK: the wait ends and
    Keep reads "1 running"; a kept arpeggio too: "2 running".
  - `the_keep_wait_ends_without_keeping`: each of OK on Keep again, CANCEL, T2, PADS/KEYS and PAGE +
    1 ends it, and the next hit keeps nothing.
  - `a_hit_with_repeat_on_a_kept_pad_holds_it_and_it_stays_kept`: a kept pad, REPEAT held, pad 0 at
    velocity 60: `Velocity(60)`, no Start; its release ends nothing.
  - `deleting_a_kept_sound_ends_its_repeat`: on POOL, Delete of the kept pad's sound: the player's
    repeat is none, and nothing later records it.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::repeat`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S14 to S17. Keep follows Length on `REPEAT_PAGE` and `item_view` shows it as S17. REPEAT's press
  with SHIFT held sets `keep_press` until its release; `keeping` is `keep_press` with SHIFT held, or
  `keep_wait`. `hit` while keeping acts as S14, a stopping key's note taking `Plays::Stopped` and a
  stopping pad's `Plays::Nothing`. `use_item` on Keep flips `keep_wait`; OK again, CANCEL, T1 to T4,
  PADS/KEYS and a page or screen shown end it, where they end the Shape wait. STOP calls the
  player's `end_repeats(false)` beside `Stop` or `Silence`. `lights` blinks the kept pads and keys
  as S16 with `beat_blink` and a run from `since`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Keep groovebox repeats running with SHIFT + REPEAT or Keep"`

---

### Task 9: The scenes, the gallery, the re-bless and a look

**Files:**

- Create: `packages/groovebox-core/scenes/repeat.scene`, `packages/groovebox-core/scenes/arp.scene`,
  `.changeset/groovebox-note-repeat-and-arpeggiator.md`.
- Modify: `packages/groovebox-core/scenes/keys.scene` (PAGE + 5),
  `packages/groovebox-core/scenes/worst-case.scene`, blessed `.fingerprints` and frames;
  `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scenes**

  - `repeat.scene`, on the factory project at 120 BPM: PLAY, REC. Hold REPEAT. Frame: STEP with the
    repeat strip. Pad 3 (Hat) held for a bar with its pressure rising from 20 to 120 and falling
    again (`pad-pressure` every 6,000 samples); let go of REPEAT. SHIFT + REPEAT + pad 3: the hats
    keep running while pad 1 (Kick) and pad 2 (Snare) play a beat each. Frame: STEP with the
    recorded hats and the kept pad lit. STOP. The audio fingerprint holds the swelling roll.
  - `arp.scene`: T3, pad 2 (Pluck), a tap of PADS/KEYS. MENU + 9, PAGE + 4. Frame: the Repeat page.
    With REPEAT held and Range 2, three keys held a bar in each Mode: As played, Up, Down, Up and
    down, Random and Chord. Down to Keep, OK, pads 1, 5 and 8 (a kept arpeggio), OK. Frame: the
    Repeat page with Keep "1 running". STOP. The audio fingerprint holds each mode.
  - `keys.scene`: the Keys page's PAGE + step 4 becomes step 5 at the same samples.
  - `worst-case.scene`: in the busiest batch also twelve kept pads of T2 at GRID 1/64 and a kept
    arpeggio of twelve keys in Chord mode on T3 at 1/64 (S22).

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: the
  `storage` lines of the scenes that save (each `TRAK` four pairs longer); the frames of PATTERN
  under PAGE (a Repeat tile before Keys); plan 3's look changes, deferred to this bless: the keys
  scene's frames, as its shape is stored with OK, and frames where a value too wide for its row now
  scrolls under the cursor; the new scenes' fingerprints. Delete `scenes/keys/frame-155264.png` by
  hand, as a bless never removes old frames. Stop and report any other frame or audio change, and
  the worst case's operation count if it passes the budget (S22). Restore byte-only PNG re-encodes
  as in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts`: "The Keys page with an own shape" points at `keys/frame-168064.png`; new entries
  "STEP with the repeat strip", "STEP with kept hats", "PATTERN's Repeat page" and "The Repeat page
  keeping an arpeggio". `gallery.test.ts` lists `repeat/` and `arp/`. Run, from `apps/groovebox`:
  `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

A REPEAT button repeats the groovebox pads at their track's grid and swing, each repeat as loud as
the pad is pressed, and in KEYS mode arpeggiates the held keys by MODE and RANGE. SHIFT + REPEAT +
pad, or Keep on the new Repeat page, keeps a repeat running until STOP.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox note repeat and arpeggio scenes"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app, with what plan 3 left for this look:

  - scales and chords: KEYS mode in a few scales and keys, Triads, Sevenths and an own shape stored
    with OK, chords entered on steps, recorded and cleared, and a MIDI keyboard alongside;
  - note repeat: REPEAT held and switched on, the strip and the Repeat page, rolls at several grids
    with swing and pressure, recording, kept pads with SHIFT + REPEAT and with Keep, STOP;
  - the arpeggiator in each Mode and Range, from the pads and a MIDI keyboard, kept and stopped with
    any key;
  - REPEAT's computer key A and its place after TEMPO (S2).

  What the owner changes is built, re-blessed as in Step 2 and committed; nothing changed: no
  commit.
