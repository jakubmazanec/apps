# Groovebox Saving and Opening Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 3 of 4 for Milestone 5 ("Keep it"). Plans 1 (switching patterns) and 2 (the pattern list) are
built and pushed; plan 4 is the PROJECT screen. This plan is written against `6911a192`.

**Goal:** The open project saves itself and comes back after a restart where you left it. Start-up
opens the last project, or the factory project as a new one; damaged and missing files are repaired
or reported, two or more problems in one box.

**Architecture:**

- **One binary file format** (`src/format.rs`): a header and chunks, each with its own CRC-32. The
  project, view and settings files are small chunks (`src/project/file.rs`, `View`'s own methods); a
  pattern file streams its notes in pages through the 64 KB I/O buffer (`src/store/file.rs`).
- **Two new storage jobs** beside the start-up, the import and the sample delete, each a state
  machine fed one reply at a time: the opening (`src/control/open.rs`) runs once the library is
  loaded; the save (`src/control/save.rs`) runs when the autosave's delays are due. A save writes a
  file only when its bytes differ from what was last read or written.
- **The audio part learns the opened project by messages,** dripped as room allows, after a new
  `ClearSounds` message empties its pool. A freshly opened factory project sends nothing: the audio
  part holds it from power-on.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest (browser mode with Playwright) for the shell. No new dependency.

**Spec:**

- [Project model](../specs/2026-11-06-groovebox-project-model-design.md), the main spec: "What a
  project remembers", "A missing sample", "The files and their format" (layout, saving, opening,
  chunks), "Projects and the library in use" (starting up, opening a project), "Testing".
- [Overview](../specs/2026-10-26-groovebox-core-browser-design.md): "Open points for planning",
  "Saving and storage" and "Inside the core", settled below.
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "Projects" (autosave, start-up,
  automatic names), "An empty pad", "The PAD page".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header" (messages), "A question".
- [Foundation](../specs/2026-11-02-groovebox-foundation-design.md): "Storage" (the requests, "rename
  X" among them).
- Research (session scratchpad `saving-precedents.md`): the EP-133 saves changes into the same
  project slot, factory content comes back only through its sample tool; it shows one error code and
  nothing for missing sounds; a floppy icon shows while it saves. The OP-XY keeps factory projects
  read-only. The Deluge stops at the first damaged file and opens a blank song.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have. A part of the final design that needs a later
feature comes with that feature (see "Not in this plan").

### The owner's answers

| #   | Point                       | Answer (2026-12-03 and 2026-12-04)                                                                                                                                                                                                |
| --- | --------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | A lost or damaged view file | The project opens as a new project does (STEP, pattern 1, bar 1, T1, pad 1 on every track) and says nothing: no music was lost                                                                                                    |
| 2   | The first start             | As on the EP-133: the factory project becomes PROJECT 1 at once and saves like any project. Whenever start-up finds no project it can open, a fresh factory project opens under the next number; a broken project stays untouched |
| 3   | The selected pad            | Each track remembers its selected pad, an empty one too; a sound picked on POOL that sits on none of the track's pads is remembered as that sound                                                                                 |
| 4   | Several problems on opening | One problem shows in the header as now; two or more show together in the question box, one line each, closed with OK or CANCEL. No new component                                                                                  |
| 5   | Working memory              | Grows by 65,536 bytes to 2,228,224 (12,168 bytes were left)                                                                                                                                                                       |

### Settled by the specs, the overview's proposals or the code

| #   | Point               | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | Layout              | Project model's layout: `settings`, `settings.prev`, `projects/<n>/project`, `project.prev`, `view`, `pattern-<k>` (by internal number, only for a pattern with notes), `pattern-<k>.damaged`, `tmp/`. The one-line `groovebox` marker is not written: nothing reads it until part 2's companion, which brings it                                                                                                                                                                                                                                                                                                                                                                                             |
| S2  | Header and chunks   | "Shared formats" below. Another version is OLD; a wrong magic, a short file or a wrong CRC is damaged. An unknown tag is skipped. A damaged chunk fails the project, settings and pattern files as a whole; in the view file it takes its defaults (answer 1). This replaces "skipped with one warning"                                                                                                                                                                                                                                                                                                                                                                                                       |
| S3  | What the files hold | "Shared formats". Values as (ID, value) pairs, a list choice by its permanent key; signature as two numbers (overview proposal); SWING and GRID are not written, as neither exists yet (overview proposal; they come with their features). A sound's fingerprint is not written in part 1: only part 2's search for moved files reads it, and part 2 changes the format anyway. A note's curve points follow the note in its track's chunk, as the reader needs them before it inserts the note (replaces the overview's "position in its chunk" proposal)                                                                                                                                                    |
| S4  | `.prev`             | Foundation's "rename X" becomes `Request::Rename { from, to }`, which replaces `to` and is `Missing` when `from` is gone. The project and settings files are written `Begin`, `Append`s, then `Rename` of the old file to `.prev`, then `Commit`; a failed `Commit` renames `.prev` back. Only an old file known good (read or written good) is renamed; after a restore, or with no old file, the new file just replaces, keeping the good `.prev` (overview proposal: renamed just before the replace)                                                                                                                                                                                                      |
| S5  | A change            | Any input the control part takes once the project is open: a press, a release, a turn, a pad, a MIDI note or pressure, a drop. The project and its patterns save 2 s (96,000 samples) after the last, and at least 10 s (480,000) after the first unsaved one; the view and the settings 10 s after the first (Project model). Delays count samples of the audio clock (overview proposal). A save writes a file only when its bytes differ from the last read or written ones (by the whole file's CRC), so a press that changes nothing writes nothing                                                                                                                                                      |
| S6  | Which pattern files | `Control::written[slot]`: storage holds the slot's current notes under its number. `replace` clears it, as do a slot's reuse (`fresh_slot`) and the opening for a slot it could not read. A save sets it when it takes the slot's trees; at each save a slot not listed or without notes gets it cleared, as its file goes in the sweep, so an undo that lists a deleted pattern again writes it again                                                                                                                                                                                                                                                                                                        |
| S7  | Save order          | Project model: changed pattern files first, each holding its four trees from its `Begin`'s reply to its `Commit`'s reply; then the project file, its records taken as it is encoded; then the sweep: `List` of `projects/<n>/` and `Delete` of each `pattern-<k>` that no record with notes names (`.damaged` files stay). The sweep follows every project file written. Then the view and the settings, when due                                                                                                                                                                                                                                                                                             |
| S8  | Taking turns        | One request at a time. A save starts only when no request is out, no sample delete runs and the import is not between a file's `Begin` and its `Commit`'s reply (`Import::writing`); once started, its requests go first until it ends                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S9  | A failed save       | `Full`: "Storage full. Not saved" in red (Look); `Failed`: "Not saved" in red. The save ends; what it did not finish stays unsaved (its marks and `written` stay clear) and the next change tries again. The old file is untouched: a failed `Commit` replaces nothing and the renamed one comes back from `.prev`                                                                                                                                                                                                                                                                                                                                                                                            |
| S10 | Start-up            | Empty `tmp/`, load the library (as now), then the opening: the settings (or `.prev`); the next project number from them, or from a `List` of `projects/` (the highest folder plus 1) when neither is good; the last project's project file (or `.prev`); its view; a `List` of its folder (the sweep, which also tells which pattern files exist); the pattern files in list order; then the audio part (S18). "Loading library" shows until the opening ends; inputs are dropped until then as now (volume, a drop and the output delay excepted)                                                                                                                                                            |
| S11 | Settings            | A bad `settings` with a good `.prev`: "Settings restored from last save" in red. Neither good, but one present: defaults and "Settings can't be read" in red. Neither present, or OLD: defaults and nothing said. The settings hold the device values, the last project and the next project number                                                                                                                                                                                                                                                                                                                                                                                                           |
| S12 | The project         | No project named: a fresh factory project as PROJECT `next`, silently (answer 2). A bad project file with a good `.prev`: "Restored from last save" in red. Both bad, both gone, or OLD: "Project 3 can't be opened" in red and a fresh factory project under the next number (answer 2); the old folder stays for plan 4's list. A fresh factory project and a restored one are saved at once                                                                                                                                                                                                                                                                                                                |
| S13 | Patterns            | Project model's rules: a record with notes and no file: "Pattern 5 missing"; a bad file: renamed to `pattern-<k>.damaged`, the pattern empty, "Pattern 3 damaged"; notes of a sound not in the pool: dropped, "4 notes of a missing sound dropped". Notes in a bar past the pattern's length or a place past the bar's end under the signature: dropped, "4 notes past a pattern's end dropped". All red. A pattern is named by its position from 1. Counts come from the notes kept, `changed` from the record                                                                                                                                                                                               |
| S14 | Samples             | A sample sound is found by its path ignoring case (`Library::find`) and fitted to the file as a relink fits it (`Sound::link`); otherwise it is MISSING. "2 samples missing" counts distinct missing paths, in the accent (Look); "1 sample missing"                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S15 | The view file       | Answers 1 and 3: the current pattern by number, the current track, each track's selected pad or POOL-picked sound, pad mode and octave, the screen, each screen's page, the step cursor, STEP's view, ROLL's pitch and top row, the sample picker's folder by path. Each falls back to `View::new`'s or `Track::new`'s value when out of range or gone. Not saved: following (a project opens stopped and PLAY follows again: overview proposal), the page cursors (Workflow A), SAMPLES' folder, POOL's and the Patterns page's cursors, FX's slot, the last key                                                                                                                                             |
| S16 | Problems            | Answer 4. One problem: `say` it. Two or more: `Question::Problems`, its lines in this order: can't be opened, restored, the settings' line, patterns damaged, patterns missing, notes of a missing sound, notes past an end, the library's start-up line (`StartUp::result`), samples missing; then "OK closes" dim. Patterns share a line: "Patterns 3 and 5 damaged", "Patterns 3, 5 and 9 damaged"; a line wider than 464 px is cut with "…" (`text::fit`). OK or CANCEL closes it; the rest behaves as under any question                                                                                                                                                                                 |
| S17 | First start         | Answer 2: no project named gives `Project::factory()` as PROJECT `next` (1 on an empty storage), saved at once with settings naming it. Its view waits for the lazy save                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| S18 | The audio part      | At power-on the audio part holds `Sounds::factory()` and a new project's tracks, mix, tempo and meter. Opening a saved project sends: `ClearSounds` when the pool it replaces had sounds (always on the device, never in a rig, which starts from `Project::new()`); each sound (`NewSound`, `send_values` from `SOUND_DEFAULTS`, its engine); each track value and slot unlike `Track::new()`'s (`SlotEffect` before its values); master and tempo unlike `Project::new()`'s; the meter when bars or signature are unlike a new project's; the current pattern's non-empty trees as versions. A fresh factory project sends nothing. Messages go as room allows (`MAX_MESSAGES_PER_EVENT`), as `unsent` does |
| S19 | The rig             | `Rig::with_files` also puts `settings` (last project 1, next 2) and `projects/1/project` of `Project::new()`, so every rig opens an empty saved project, sends nothing and saves nothing; it seeds only paths its `files` do not name. `Rig::open` serves the opening too. Tests that list the storage's files leave out the seeded ones                                                                                                                                                                                                                                                                                                                                                                      |
| S20 | No save indicator   | Look has none; the EP-133's floppy icon was not asked for (widening the design)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |

## Global Constraints

- Never add anything about Claude, Claude Code or Anthropic to commits or repo files. Commit with
  exactly the message the task gives.
- Never remove existing comments. Comment only the why the code cannot show, in one line; a known
  limit gets `shortcut: <the limit>, <when to upgrade>` with the text the plan gives.
- Inline new variables and functions used only once. YAGNI, DRY, a small diff.
- Prose in specs, comments and messages: no em-dashes, no Oxford commas, plain words.
- No dependency changes: never run `npm install`, never regenerate `Cargo.lock` or
  `package-lock.json`.
- Do not push. Windows machine: `&>/dev/null`, not `>/dev/null 2>&1`.
- The core (`packages/groovebox-core/crates/groovebox-core`) is `no_std`, never allocates, has no
  statics and no platform code; `cfg(test)` and the `harness` feature may use `std`. It must stay
  within `working_memory` (`device.rs` checks it at compile time; 12,168 bytes were left before this
  plan, and Task 8 raises it).
- The platform owns the I/O buffer while a request is out: a job writes into it only in the reply
  handler of the request before an `Append`, or in a step while `out` is `None`.
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only with `-- --test-threads=1`. A run stopped for low memory is simply run again.
- At 120 BPM in 4/4 a sixteenth is 6,000 samples and a bar 96,000; 2 s is 96,000 samples, 10 s
  480,000.
- Existing tests that break only because the opening or an autosave now sends requests are fixed by
  serving them (`settle`, `open`) or by adding the new requests to their expected lists, never by
  changing what they test; each is named in the task's report.

## Review Focus

- **The tab closed in the middle of a save:** the next start opens the last good state, with at most
  "Restored from last save"; never an empty project while its files exist, never a damaged file over
  its good `.prev`. Task 8 cuts a save after each of its requests and opens the storage left.
- **Editing while a save writes, recording included:** an edit made after a pattern's trees were
  taken lands in the next save, none is lost and no tree is let go while the save reads it. Task 8.
- **Undo bringing back a deleted pattern after the save swept its file:** its file is written again.
  Task 8.
- **A big pattern:** notes and curves whose records cross the 64 KB pages come back exactly, in key
  order, with the same counts. Task 5.
- **A replaced or moved sample:** a sound finds its file by path ignoring case and keeps its points
  within it; a gone file makes it MISSING and is counted once per path. Task 6.

## Not in this plan

- The PROJECT screen, NEW, OPEN, COPY and DELETE of projects, the OLD mark, saving the view when
  switching projects, how many projects (fixed table sizes) and folder copies: plan 4.
- A sound's fingerprint in its chunk, the `groovebox` marker and everything under "Later, with the
  companion": part 2.

## Shared formats

### The files (`src/format.rs`)

Every number is little-endian.

```text
header   16 bytes: "GBOX", version u32 (1), sequence u32 (0, reserved for part 2), chunks u32
chunk    tag [u8; 4], length u32 (of the content), content, zero padding to 4, CRC-32 u32 of the
         tag, the length and the content (not the padding)
pair     8 bytes: ID u32, value i32
```

CRC-32 is the IEEE one (polynomial 0xEDB88320 reflected, start and final XOR 0xFFFFFFFF):
`crc(b"123456789") == 0xCBF4_3926`.

| File        | Chunks, in order                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ----------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `project`   | `PROJ`: number u32, the pool's next sound u32, next pattern number u16, beats u8, unit u8, then the pairs of TEMPO, MASTER_LEVEL and QUANTIZE. One `SOUN` per sound in number order: number u32, engine u8 (0 synth, 1 sample), name length u8 and bytes, path length u8 and bytes (0 for a synth), the 42 pairs. `TRAK` per track 0 to 3: track u8, the 12 pads' sound numbers u32 (0 empty), its 2 pairs. `SLOT` per track and slot: track u8, slot u8, effect key u16, its 9 pairs. `PATS`: per listed pattern in list order, number u16, bars u16, changed u8, notes u32 |
| `pattern-k` | `NOTE` per track 0 to 3: track u8, three zero bytes, then each note in key order: bar u16, place u16, length u32, sound u32, pitch u8, velocity u8, points u16 (0: no curve), then its points, 3 bytes each (ticks u16, value u8)                                                                                                                                                                                                                                                                                                                                            |
| `view`      | `VIEW`: pattern number u16, track u8, screen u8 (place in `Screen::ALL`), 9 pages u8, step bar u16, step u8, STEP's first cell u32 and first lane u16, ROLL's pitch u8 and top u8, per track: pad u8 (255 none), sound u32 (0 none; read only when pad is 255), mode u8 (0 PADS, 1 KEYS), octave u8; the sample picker's folder: length u8 and its path (0 at the top)                                                                                                                                                                                                       |
| `settings`  | `SETS`: the 5 device pairs, last project u32 (0 none), next project u32                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

### The interfaces

```rust
// src/storage.rs
pub enum Request {
    // ... as now, and:
    /// Moves `from` to `to`, replacing `to`. `Missing` when `from` is gone (S4).
    Rename { from: Path, to: Path },
}

// src/format.rs
pub const VERSION: u32 = 1;
pub const HEADER: usize = 16;
pub type Tag = [u8; 4];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bad { Old, Damaged }
#[derive(Clone, Copy)]
pub struct Crc(u32);
impl Crc {
    pub const fn new() -> Self;
    pub fn add(&mut self, bytes: &[u8]);
    pub fn value(self) -> u32;
}
pub fn write_header(out: &mut [u8], chunks: u32);
/// The chunk count.
pub fn read_header(bytes: &[u8]) -> Result<u32, Bad>;
/// A whole chunk of `length` content bytes written by `content` at the start of `out`: the bytes
/// it takes, or none when it does not fit.
pub fn put_chunk(out: &mut [u8], tag: Tag, length: usize, content: impl FnOnce(&mut [u8])) -> Option<usize>;
/// The chunk at the start of `bytes`: its tag, content and the bytes it takes; none while
/// `bytes` holds less than all of it.
pub fn take_chunk(bytes: &[u8]) -> Option<Result<(Tag, &[u8], usize), Bad>>;
#[cfg(test)]
pub fn dump(file: &[u8]) -> std::string::String; // "GBOX 1, 3 chunks\nPROJ 36\nSOUN 391\n..."

// src/project/file.rs
/// Writes the project file into `out` from chunk `from` (0 starts with the header): as many whole
/// chunks as fit. Gives the next chunk to write, none once the file is whole, and the bytes.
pub fn write_project(project: &Project, number: u32, library: &Library, from: u32, out: &mut [u8]) -> (Option<u32>, usize);
/// Reads one chunk into `project`, which began as `Project::new()`. A sample sound comes back
/// MISSING by its path; the opening links it (S14).
pub fn read_project(project: &mut Project, tag: Tag, content: &[u8]) -> Result<(), Bad>;
pub fn write_settings(settings: &DeviceSettings, out: &mut [u8]) -> usize;
pub fn read_settings(file: &[u8]) -> Result<DeviceSettings, Bad>;

// src/control/view.rs
impl View {
    pub fn write_to(&self, project: &Project, library: &Library, out: &mut [u8]) -> usize;
    /// Reads what it can into `self` and `project`, each value falling back (S15).
    pub fn read_from(&mut self, file: &[u8], project: &mut Project, library: &Library);
}

// src/store/file.rs
/// Writes a pattern's four trees, which the caller holds until the file is whole.
pub struct PatternWriter { /* track, cursor, the four content lengths, the chunk's Crc */ }
impl PatternWriter {
    pub fn new(tracks: [Tree; 4], reader: &NoteReader<'_>) -> Self;
    /// Fills `out` from its start; gives the bytes, 0 once the file is whole.
    pub fn fill(&mut self, reader: &NoteReader<'_>, out: &mut [u8]) -> usize;
}
pub struct PatternReader { /* chunk, bytes left in it, the chunk's Crc */ }
impl PatternReader {
    pub const fn new() -> Self;
    /// Takes the header, then the whole records at the start of `bytes`, the file's next bytes,
    /// calling `note` with each note's track, the note (no curve) and its points. Gives the bytes
    /// taken.
    pub fn take(&mut self, bytes: &[u8], note: impl FnMut(u8, Note, &[[u8; 3]])) -> Result<usize, Bad>;
    pub fn done(&self) -> bool;
}

// src/message.rs
/// The audio part forgets every sound; their voices fade out within the chunk, as a deleted
/// sound's do (S18).
MessageKind::ClearSounds,

// src/control/view.rs
Question::Problems, // the lines are `Control::problems` (S16)

// src/control/problems.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Problems {
    pub cant_open: Option<u32>,
    pub restored: bool,
    pub settings: Option<SettingsProblem>, // Restored, Unreadable
    pub damaged: Positions,                // a bit per list position
    pub missing: Positions,
    pub missing_sound_notes: u32,
    pub past_end_notes: u32,
    pub library: Option<HeaderMessage>,
    pub samples_missing: u32,
}
impl Problems {
    /// Its lines in S16's order, each with its colour.
    pub fn lines(&self) -> impl Iterator<Item = (Label<128>, Color)> + '_;
}

// In `Control`:
/// The open project's number, its folder `projects/<n>`.
project_number: u32,
opening: Option<Opening>,
save: Option<Save>,
problems: Problems,
/// S6.
written: [bool; budget::PATTERNS],
/// The first and the last change since the project was last saved (S5).
unsaved: Option<(u64, u64)>,
/// The first change since the view and the settings were last saved.
unsaved_view: Option<u64>,
/// The CRC of the whole `project`, `view` and `settings` files as last read or written good; none
/// when storage holds no good copy. A good copy is the one renamed to `.prev` (S4); a project or
/// settings file with none is saved at once (S12, S17), a view file at its lazy save.
files: SavedFiles, // { project: Option<u32>, view: Option<u32>, settings: Option<u32> }
```

## File structure

- `packages/groovebox-core/budget.toml`: `working_memory`.
- `src/storage.rs`, `src/memory_storage.rs`, `crates/groovebox-browser/src/lib.rs`,
  `crates/groovebox-drift/src/wasm.rs`, `apps/groovebox/source/shell/storage.ts`: `Rename`.
- `src/format.rs` (new): header, chunks, CRC, `dump`.
- `src/project/file.rs` (new): the project and settings files. `src/project/pool.rs`:
  `Pool::restore`, `Sound::link`. `src/project/mod.rs`: `PatternList::first`.
  `src/project/settings.rs`: the last and next project. `src/library/mod.rs`: `find`, `find_folder`.
- `src/control/view.rs`: the view file, `Question::Problems`.
- `src/store/file.rs` (new): pattern files.
- `src/control/open.rs` (new): the opening. `src/control/save.rs` (new): autosave.
  `src/control/problems.rs` (new): `Problems`. `src/control/mod.rs`, `src/control/draw.rs`: the
  jobs, the reply chain, `put_request`, the timers, the box.
- `src/message.rs`, `src/audio/sounds.rs`, `src/audio/mod.rs`: `ClearSounds`.
- Tests: the new modules' own, `src/control/tests/opening.rs` and `src/control/tests/saving.rs`
  (new), `src/control/tests/library.rs` (the rig).
- `crates/groovebox-drift/src/{runner,native,wasm,play,scene}.rs`: the `restart` line.
- Scenes `reopen.scene` and `open-problems.scene` (new), every scene re-blessed,
  `browser-library.scene` re-recorded; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`, `.changeset/groovebox-saving-and-opening.md`.

---

### Task 1: The specs record the decisions

**Files:**

- Modify: `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`,
  `docs/superpowers/specs/2026-10-26-groovebox-core-browser-design.md`,
  `docs/superpowers/specs/2026-11-03-groovebox-workflow-a-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-02-groovebox-foundation-design.md`.

- [ ] **Step 1: Project model**

  - "What a project remembers": "each track's selected sound" becomes "each track's selected pad, an
    empty one too, or the sound picked on POOL when it sits on none of the track's pads **(owner's
    choice, 2026-12-04)**"; drop "and whether the view follows the music" (S15). Add: "A lost or
    damaged view file opens the project as a new project opens, and nothing is said: no music was
    lost **(owner's choice)**."
  - "Layout of the internal storage": drop the `groovebox` line (S1) and add
    `projects/<n>/pattern-<k>.damaged`. The project file's list loses GRID and SWING, which come
    with their features.
  - "Saving": the `.prev` sentence of S4; the "A change" rule of S5; the failure messages of S9.
  - "Opening": S11 to S14's messages and rules; "Several problems at once: one shows in the header;
    two or more show in one box, a line each, closed with OK or CANCEL **(owner's choice)**."
  - "Chunks": the CRC covers the tag, the length and the content; S2's rule for a damaged chunk
    replaces "skipped with one warning"; S3's note curve and fingerprint sentences; the sound's
    fingerprint moves to "Later, with the companion".
  - "Starting up": the factory project rule of S12 and S17 **(owner's choice)**.

- [ ] **Step 2: The overview**

  Under "Open points for planning", each saving point and "Timers" gets "Settled in Milestone 5's
  third plan (2026-12-04):" and its answer from S1 to S5, S15 or answer 3. "Folder requests" and
  "Fixed table sizes" stay for plan 4. "A versioned format that can be migrated" in "Subparts"
  becomes "a versioned file format".

- [ ] **Step 3: Workflow A, Look and Foundation**

  - Workflow A, "Projects": "Starting up opens the last project, or the factory project the first
    time" gains "as PROJECT 1, saved like any project; whenever no project can be opened, a fresh
    factory project opens under the next number **(owner's choice)**".
  - Look, "The header": the message list gains "Restored from last save; Settings restored from last
    save; Settings can't be read; Project 3 can't be opened; Pattern 3 damaged; Pattern 5 missing; 4
    notes of a missing sound dropped; 4 notes past a pattern's end dropped; Not saved" in red. "A
    question": the problems box of S16 **(owner's choice)**.
  - Foundation, "Storage": "rename X" reads "rename X to Y, replacing Y".

- [ ] **Step 4: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the five specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox saving decisions in the specs"`

---

### Task 2: Rename on every platform

**Files:**

- Modify: `packages/groovebox-core/crates/groovebox-core/src/storage.rs`, `src/memory_storage.rs`,
  `crates/groovebox-browser/src/lib.rs`, `crates/groovebox-drift/src/wasm.rs`,
  `apps/groovebox/source/shell/storage.ts`.
- Test: `src/memory_storage.rs` (its module), `apps/groovebox/tests/storage.test.ts`,
  `apps/groovebox/tests/storage.browser.test.ts`.

**Interfaces:**

- Produces: `Request::Rename { from: Path, to: Path }` (Shared formats); request kind 8 in the
  browser's request record, which gains a second path after the first.

- [ ] **Step 1: Write the failing tests**

  In `memory_storage.rs`: `rename_moves_a_file_over_another` (put `a/x` and `a/y`, rename `a/x` to
  `a/y`: `Done`, `files()` holds only `a/y` with `a/x`'s bytes);
  `rename_of_a_missing_file_is_missing` (`Missing`, nothing changes);
  `rename_makes_the_folders_of_its_target`. In `storage.browser.test.ts`, the same three against
  OPFS through `carryOut`. In `storage.test.ts`, `readRequest` decodes kind 8 with both paths.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- memory_storage`, and from `apps/groovebox`:
  `npx vitest run tests/storage.test.ts tests/storage.browser.test.ts`. Expected: FAIL (no
  `Rename`).

- [ ] **Step 3: Implement `Rename` on each platform**

  `MemoryStorage::carry_out` moves the `files` entry and makes `to`'s folders; a folder `from`
  leaves empty goes as `Delete` takes it. The browser record's second path follows the first; update
  the record's size assertion and offsets (`lib.rs:34-72`) and the drift decoder (`wasm.rs:172-207`,
  kind 8). The shell removes `to` if present (a missing one is fine), then
  `FileSystemFileHandle.move(folder, name)`; errors map as the other requests'.

- [ ] **Step 4: Run them to see them pass**

  Same commands, plus `npm run typecheck` and `npx eslint source/shell/storage.ts` in
  `apps/groovebox`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Rename files on every groovebox storage"`

---

### Task 3: The file format

**Files:**

- Create: `packages/groovebox-core/crates/groovebox-core/src/format.rs` (declared in `lib.rs`).
- Test: its module.

**Interfaces:**

- Produces: everything under `src/format.rs` in Shared formats.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn crc_matches_the_check_value() {
    let mut crc = Crc::new();
    crc.add(b"1234");
    crc.add(b"56789");
    assert_eq!(crc.value(), 0xCBF4_3926);
}
```

And: `a_chunk_is_padded_to_four_and_ends_with_its_crc` (`put_chunk` of 5 bytes takes 8 + 8 + 4
bytes, the padding zero); `take_chunk_gives_back_what_put_chunk_wrote`;
`take_chunk_waits_for_the_whole_chunk` (every shorter prefix gives `None`);
`a_flipped_byte_damages_the_chunk` (any byte of the head or content); `another_version_is_old`;
`a_wrong_magic_or_short_header_is_damaged`; `put_chunk_refuses_what_does_not_fit`;
`dump_lists_the_header_and_each_chunk`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- format`. Expected: FAIL (no module).

- [ ] **Step 3: Implement `src/format.rs`**

  The CRC table is a `const` built by a `const fn` (no statics). `dump` prints "GBOX 1, n chunks"
  and a line per chunk: its tag, content length and "damaged" when its CRC is wrong.

- [ ] **Step 4: Run them to see them pass**

  Same command. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox file format"`

---

### Task 4: The project, settings and view files

**Files:**

- Create: `src/project/file.rs`.
- Modify: `src/project/pool.rs`, `src/project/mod.rs`, `src/project/settings.rs`,
  `src/library/mod.rs`, `src/control/view.rs`, `src/control/mod.rs` (`relink` uses `Sound::link`).
- Test: the modules' own.

**Interfaces:**

- Consumes: `format` (Task 3).
- Produces: `write_project`, `read_project`, `write_settings`, `read_settings`, `View::write_to`,
  `View::read_from` (Shared formats), and:

```rust
impl Pool {
    /// Appends a saved sound; numbers come in ascending order. Its counts start at 0.
    pub fn restore(&mut self, number: SoundNumber, name: Label<64>, engine: Engine, values: [i32; SOUND_VALUES]);
    pub fn set_next(&mut self, next: u32);
}
impl Sound {
    /// Plays `file` from now on, its points kept within it: `relink`'s body (control/mod.rs:2759-2774).
    pub fn link(&mut self, file: FileId, audio: &File);
}
impl PatternList {
    /// Slots 0 to `len - 1` in order.
    pub const fn first(len: u16) -> Self;
}
pub struct DeviceSettings { /* as now, and */ pub last_project: u32, pub next_project: u32 } // 0, 1
impl Library {
    /// The file at `path` under `samples/`, ignoring case (`name::same`).
    pub fn find(&self, path: &str) -> Option<FileId>;
    pub fn find_folder(&self, path: &str) -> Option<FolderId>;
}
```

- [ ] **Step 1: Write the failing tests**

  - `project::file`: `the_factory_project_comes_back_whole` (write it in pages of 512 bytes, read
    every chunk into `Project::new()`: pool, pads, tracks, slots, tempo, signature, master,
    quantize, `next_number`, records equal); `a_project_of_1024_sounds_spans_pages` (`from` resumes
    where the last page ended, no chunk split); `a_sample_sound_saves_its_path`;
    `an_unknown_id_is_skipped_and_a_missing_one_defaults`; `an_unknown_tag_is_skipped`;
    `settings_come_back_with_the_last_and_next_project`; `dump_of_a_new_project_lists_its_chunks`
    (`PROJ`, no `SOUN`, 4 `TRAK`, 24 `SLOT`, `PATS`).
  - `view`: `the_view_comes_back` (screen, pages, steps, step view, roll, each track's pad, mode and
    octave, the current pattern by number, the picker's folder);
    `a_pool_picked_sound_on_no_pad_comes_back_as_that_sound` (answer 3);
    `an_empty_selected_pad_comes_back_selected` (answer 3); `values_out_of_range_or_gone_fall_back`
    (a pattern number not listed, a sound not in the pool, a folder gone, screen 200, octave 9:
    `View::new` and `Track::new` values); `a_damaged_view_leaves_the_defaults` (answer 1).
  - `library`: `find_ignores_case_and_walks_folders`; `find_folder_of_a_gone_path_is_none`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- file view::tests library::tests`. Expected: FAIL.

- [ ] **Step 3: Implement the files**

  The number written in `PROJ` is not read back: the folder names the project. The `View` doc's "and
  are not saved" becomes "and the view file keeps those S15 lists". `relink` calls `Sound::link`.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Write and read groovebox project, view and settings files"`

---

### Task 5: Pattern files

**Files:**

- Create: `src/store/file.rs` (declared in `store/mod.rs`).
- Test: its module.

**Interfaces:**

- Consumes: `format` (Task 3); `NoteReader::seek`, `peek`, `advance`; `curve::points`.
- Produces: `PatternWriter`, `PatternReader` (Shared formats).

- [ ] **Step 1: Write the failing tests**

  - `a_pattern_comes_back_note_for_note`: four trees built with `insert` (chords on one key, notes
    on every track, a note with a curve of 169 points), written through `fill` into pages of 512
    bytes, read back through `take` fed the same pages cut at other places (100, 333, 512); the
    notes and points come back in key order per track.
  - `a_dense_pattern_crosses_many_pages`: 20,000 notes, every tenth with a 50-point curve, pages of
    65,536 bytes; the same notes back, the reader taking only whole records.
  - `a_damaged_note_chunk_fails_at_its_end`: one flipped byte inside track 2's chunk gives
    `Err(Bad::Damaged)` once that chunk's CRC is read, the notes of tracks 0 and 1 already given.
  - `an_empty_track_writes_an_empty_chunk`; `the_file_depends_on_the_notes_alone` (two trees with
    the same notes built in other orders give the same bytes).

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- store::file`. Expected: FAIL.

- [ ] **Step 3: Implement `PatternWriter` and `PatternReader`**

  `PatternWriter::new` walks each tree once to sum its chunk's content length (16 bytes a note plus
  3 per point). `fill` writes whole records only, so a page may end short; the chunk's CRC runs
  across pages. `PatternReader::take` takes only whole records (a note with all its points).

- [ ] **Step 4: Run them to see them pass**

  Same command. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Write and read groovebox pattern files"`

---

### Task 6: Opening the last project at start-up

**Files:**

- Create: `src/control/open.rs`, `src/control/problems.rs`, `src/control/tests/opening.rs`.
- Modify: `src/control/mod.rs` (the job, the reply chain, input dropping, `Problems`),
  `src/control/draw.rs` ("Loading library" while opening), `src/control/tests/library.rs` and
  `src/control/tests.rs` (S19).

**Interfaces:**

- Consumes: Tasks 3 to 5.
- Produces: `Control::opening`, `project_number`, `problems`, `written`, `files`; `Problems` and its
  `lines` (Shared formats); `Control::sweep` (the `List` and `Delete`s of S7, used again by Task 8).
  `files.project` and `files.settings` stay `None` after a fresh factory project, a restore or
  settings that could not be read, which Task 8 saves at once.

- [ ] **Step 1: Write the failing tests**

  In `tests/opening.rs`, each starting from `Rig::with_files` with the files built by the Task 4 and
  5 writers:

  - `an_empty_storage_opens_the_factory_project_as_project_1` (answer 2, S17): `project_number` 1,
    13 sounds, nothing said.
  - `the_last_project_opens_where_it_was_left`: settings naming project 3, its project, view and two
    pattern files; after `open()`, ROLL on bar 2, T2 with pad 5 selected in KEYS at C3, pattern 2
    current, the notes and counts of both patterns, a sample sound linked to its file.
  - `the_requests_of_an_opening`: exactly Read `settings`, Read `projects/3/project`, Read
    `projects/3/view`, List `projects/3`, Read `projects/3/pattern-1`, Read `projects/3/pattern-2`,
    after the start-up's own.
  - `a_damaged_project_file_opens_its_prev` ("Restored from last save");
    `a_damaged_project_and_prev_open_a_fresh_factory_project` ("Project 3 can't be opened",
    `project_number` = the settings' next, the old folder untouched);
    `an_old_project_cannot_be_opened`.
  - `damaged_settings_open_their_prev`, `settings_that_cannot_be_read_take_defaults` (S11, the next
    number from a `List` of `projects/` with folders 2 and 7: 8).
  - `a_missing_pattern_file_is_reported` ("Pattern 2 missing", the pattern empty);
    `a_damaged_pattern_file_is_renamed_and_reported` (a `Rename` to `pattern-1.damaged`, "Pattern 1
    damaged", the pattern empty, no tree held); `notes_of_a_missing_sound_are_dropped_and_counted`;
    `notes_past_a_patterns_end_are_dropped_and_counted`; `a_pattern_file_no_record_names_is_deleted`
    (and a `.damaged` one stays).
  - `a_gone_sample_makes_its_sound_missing`; `two_sounds_of_one_gone_file_count_one_sample` ("1
    sample missing"); `a_sample_found_by_another_case_plays` (S14).
  - `inputs_wait_for_the_opening` (a press during the opening does nothing; "Loading library" shows
    until it ends).

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- opening`. Expected: FAIL.

- [ ] **Step 3: Seed the rig (S19)**

  `Rig::with_files` puts the two seeded files; `Rig::open` serves until neither `startup` nor
  `opening` runs. Run the full core lib suite and fix the tests that assert the start-up's requests
  or the storage's files (Global Constraints).

- [ ] **Step 4: Implement the opening in `src/control/open.rs`**

  `StartUp`'s `Break` starts `Opening` instead of ending the start-up's work; its library line goes
  into `problems.library`. The stages follow S10; `Read` asks for `IO_BUFFER` bytes from the first
  byte not yet taken. The project is read into `Project::new()` in place (on a failure the control's
  project becomes `Project::new()` again before the `.prev`, or `Project::factory()` for a fresh
  one). Notes go in with `Store::insert`, held, the old root released, then `counted`; a curve's
  block comes from `Store::take` written as `curve.rs` writes one (`CURVE`, the count, the points)
  and goes into the note as recording's does (`record.rs:285`).
  `shortcut: a project whose notes outgrow the note memory, possible only after the budget shrinks, panics in take; stop at the reserve and count the rest as dropped if a budget ever shrinks`.
  At the end: one line of `problems` is said; two or more are only said as the first line until Task
  9 adds the box. `written` is set for each slot whose file was read good.

- [ ] **Step 5: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 6: Commit**

  `git commit -m "Open the last groovebox project at start-up"`

---

### Task 7: The opened project reaches the audio part

**Files:**

- Modify: `src/message.rs`, `src/audio/sounds.rs`, `src/audio/mod.rs`, `src/control/open.rs`,
  `src/control/mod.rs`.
- Test: `src/audio/mod.rs` (its module), `src/control/tests/opening.rs`.

**Interfaces:**

- Consumes: Task 6's opening.
- Produces: `MessageKind::ClearSounds`; `Sounds::clear(&mut self)`; the opening's last stage,
  sending (S18).

- [ ] **Step 1: Write the failing tests**

  - Audio: `clear_sounds_forgets_every_sound_and_fades_its_voices` (a factory sound plays, then
    `ClearSounds`, `NewSound` 1 with other values: the old voice fades within the chunk and sound 1
    plays the new values).
  - Opening: `an_opened_project_is_sent_to_the_audio_part` (a rig built as `with_files` builds one
    but whose control part starts as `Control::new()`, from the factory project as the device does,
    opens a saved project of 3 sounds, one a sample sound, a delay slot with time changed, T2's
    level lowered, tempo 98.0, pattern 1 of 2 bars with notes: the messages are `ClearSounds`, each
    sound's `NewSound`, values and engine, T2's level, `SlotEffect` and its value, master and tempo
    only when changed, the meter, then 4 versions); `an_empty_saved_project_sends_nothing` (the rig,
    S18, S19); `a_fresh_factory_project_sends_nothing`; `the_sending_waits_for_room` (a project of
    200 sounds goes in several steps; inputs wait until it is done).

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- clear_sounds opened_project sends_nothing room`.
  Expected: FAIL.

- [ ] **Step 3: Implement `ClearSounds` and the sending stage**

  The audio arm fades every voice as `delete` does for one sound and calls `Sounds::clear`. The
  stage keeps its place (the next sound, track and slot) between steps, as `unsent` does, and
  publishes the trees and sends the meter as `switch_pattern` does while stopped
  (`switch.rs:42-52`).

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Send an opened groovebox project to the audio part"`

---

### Task 8: Autosave

**Files:**

- Create: `src/control/save.rs`, `src/control/tests/saving.rs`.
- Modify: `packages/groovebox-core/budget.toml`, `src/control/mod.rs` (marks, the reply chain,
  `put_request`), `src/library/import.rs` (`writing`), `src/control/steps.rs` (`replace` clears
  `written`), `src/control/patterns.rs` (`fresh_slot` clears `written`).
- Test: `src/control/tests/saving.rs`.

**Interfaces:**

- Consumes: Tasks 2 to 6 (`Rename`, the writers, `Control::sweep`, `written`, `files`).
- Produces: `Control::save`, `unsaved`, `unsaved_view`; `Import::writing(&self) -> bool`.

- [ ] **Step 1: Raise working memory**

  `budget.toml`: `working_memory = 2_228_224` with the comment "Raised by 65,536 on 2026-12-04 for
  saving (owner's choice)."

- [ ] **Step 2: Write the failing tests**

  In `tests/saving.rs`, each after `Rig::new` unless said:

  - `a_change_saves_two_seconds_after_the_last_one`: NEW SYNTH on T1's pad 1 and a step tapped by
    1,000, another step at 50,000; nothing goes out before 146,000; then
    `Begin projects/1/pattern-1`, its `Append`, `Commit`, `Begin projects/1/project`, `Append`,
    `Rename projects/1/project` to `project.prev`, `Commit`, `List projects/1`. The files read back
    give the same notes (S5, S7).
  - `changes_that_go_on_save_every_ten_seconds` (a tap every second from 0: the first save starts at
    480,000).
  - `a_press_that_changes_nothing_writes_nothing` (MENU + 2 and back: no request at 146,000; the
    view saves at 480,000, the project never).
  - `the_view_and_settings_save_ten_seconds_after_the_first_change` (a volume turn: `settings`
    written with its `.prev`; a move to ROLL: `view` written without one).
  - `only_changed_patterns_are_written`; `a_cleared_pattern_loses_its_file_in_the_sweep`.
  - `an_undone_delete_writes_its_pattern_again` (Review Focus).
  - `edits_during_a_save_go_in_the_next` (notes added between the pattern's `Begin` and its `Commit`
    are in the next save's file, the first file holds the earlier notes; no block of the held trees
    is reused before the `Commit`'s reply) (Review Focus).
  - `a_full_storage_keeps_the_old_files_and_says_so` ("Storage full. Not saved", the old `project`
    back from `.prev`, the next change saves again) and `a_failed_save_says_not_saved` (S9).
  - `a_save_waits_for_the_imports_file` (S8: a drop's `Begin` is out; no save request until its
    `Commit`'s reply).
  - `a_cut_save_always_opens` (Review Focus): for each request index i of a save of two patterns and
    the project, a rig whose storage is the first rig's after i requests opens it: the project
    before or after the save, with at most "Restored from last save", never "can't be opened".
  - `the_first_start_saves_project_1_at_once` (empty storage: `projects/1/project` and `settings`
    with last project 1, next 2, with no `Rename`);
    `a_restored_project_saves_at_once_and_keeps_its_prev`.

- [ ] **Step 3: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- saving`. Expected: FAIL.

- [ ] **Step 4: Implement the save in `src/control/save.rs`**

  Every input taken once the opening ended marks `unsaved` and `unsaved_view` (S5). A project or
  settings file whose `files` entry is none is due at once (S12, S17). At a step's end, while S8
  allows, a due save starts: it compares each file's whole CRC (the project file encoded page by
  page through the I/O buffer while `out` is `None`) with `files`, clears `written` for slots not
  listed or empty, and writes in S7's order; each pattern holds its four trees from its `Begin`'s
  reply and releases them after its `Commit`'s reply (`release` with `unreported`). It clears the
  marks it covered once it ends well. `put_request` serves a running save first.

- [ ] **Step 5: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS; the core builds within the working
  memory.

- [ ] **Step 6: Commit**

  `git commit -m "Autosave the groovebox project, its view and the settings"`

---

### Task 9: The problems box

**Files:**

- Modify: `src/control/view.rs` (`Question::Problems`), `src/control/mod.rs` (its OK arm),
  `src/control/draw.rs`, `src/control/problems.rs`, `src/control/open.rs`.
- Test: `src/control/problems.rs` (its module), `src/control/tests/opening.rs`.

**Interfaces:**

- Consumes: `Problems` (Task 6).
- Produces: `Question::Problems`.

- [ ] **Step 1: Write the failing tests**

  - `problems.rs`: `lines_follow_their_order` (every field set: S16's order and colours, "OK closes"
    not among them); `patterns_share_a_line` ("Pattern 3 damaged", "Patterns 3 and 5 damaged",
    "Patterns 3, 5 and 9 damaged"); `counts_say_one_or_many` ("1 note of a missing sound dropped",
    "4 notes …", "1 sample missing").
  - Opening: `one_problem_shows_in_the_header` (as now); `two_problems_open_the_box` (a missing
    pattern and a gone sample: `Question::Problems`, the header without a message);
    `ok_or_cancel_closes_the_box`; `a_long_list_of_patterns_is_cut` (patterns 1 to 99 damaged: the
    line ends in "…" inside the box).

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- problems`. Expected: FAIL.

- [ ] **Step 3: Implement the box**

  `draw.rs`'s question arm (`draw.rs:845`) draws `Problems::lines` and "OK closes" through
  `draw_question` (`ui/question.rs:9`), each line fitted to 464 px with `text::fit`. OK's arm closes
  it; CANCEL already does.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Show problems found when a groovebox project opens"`

---

### Task 10: Restart in the drift scenes, the scenes, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/reopen.scene`, `scenes/open-problems.scene`,
  `.changeset/groovebox-saving-and-opening.md`.
- Modify: `crates/groovebox-drift/src/{runner,native,wasm,play,scene}.rs`; every scene's
  `.fingerprints`; `scenes/browser-library.scene` (re-recorded), `scenes/inputs.scene` and
  `scenes/late.scene` (steps); `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`.

**Interfaces:**

- Produces: a scene line `restart <sample>`: the device starts again with the storage as it is.
  `Runner::restart(&mut self)` makes a new device (native: a fresh `Device`; wasm: a new instance)
  and keeps the runner's own counts (audio fingerprint, busiest render). The player renders up to
  the sample, restarts, and passes later samples to the runner less that sample; frames and audio
  keep the scene's samples.

- [ ] **Step 1: The restart line, test first**

  In `play.rs`'s tests: `a_restart_opens_what_was_saved` (a scene taps a step, waits 3 s, restarts:
  the second start-up reads `settings` and `projects/1/project` and the step's light is on) and
  `a_restart_gives_the_same_frames_in_both_builds`. Run:
  `cargo test -p groovebox-drift -- --test-threads=1 restart`. Expected: FAIL, then PASS once built.
  `START_UP` in `play.rs` gains the opening's requests on an empty storage (Read `settings`, Read
  `settings.prev`, List `projects`).

- [ ] **Step 2: Write the scenes**

  - `reopen.scene` (the spec's "a project closed and reopened with its view intact" and "autosave
    during recording"): on the factory project, REC and PLAY, Kick hit on T1 over two bars, STOP;
    ROLL, bar 2, T2 selected, pad 5 selected; 11 s later `restart`. Frames: before the restart, and
    after it (the same screen, bar and sound: answer 3). Then PLAY: the audio of the recorded beat
    is fingerprinted.
  - `open-problems.scene`: the files of `library-too-big.scene` (rain.wav loads, wind.wav does not);
    on T4 pad 1 NEW SAMPLE and wind.wav (the sound turns MISSING); 3 s later `restart`. Frames: the
    box with "Library too big. 1 file not loaded" and "1 sample missing"; after OK.

- [ ] **Step 3: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: every scene's
  `storage` fingerprint changes (the first start's PROJECT 1 and settings, later autosaves); no
  frame or `expect-audio` of an earlier scene changes, except frames taken while the start-up's new
  requests run: move such a frame later by the requests' steps so its picture stays the same, and
  update its gallery reference. `inputs.scene` and `late.scene` gain steps for the new requests.
  Stop and report any other frame or audio change. The 104 byte-only PNG re-encodes are restored as
  in the earlier plans.

- [ ] **Step 4: Re-record `browser-library`**

  Its recorded replies follow the old request numbers. Record it again as the library plan's Task 16
  did (`npm run develop` in `apps/groovebox` on a fresh browser profile; drop a folder of two small
  WAV files, MENU + 10, enter the folder, move onto each file, delete one after its question, turn
  the volume, "Save session", move the download to `scenes/browser-library.scene`), drive the
  browser with Playwright if no one is at the keyboard, then bless it alone. Stop the server and
  check its port is free (`netstat`), force-killing the node process if needed. If no browser can be
  driven, stop and ask the owner to record it. `browser-session.scene` (no recorded replies) only
  gains steps if it no longer replays.

- [ ] **Step 5: The gallery**

  `states.ts` gains "A project reopened where it was left" (the frame after the restart) and "Two
  problems on opening" and its frame after OK. `gallery.test.ts` lists `reopen` and `open-problems`.
  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 6: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

The groovebox now keeps your work: the open project saves itself shortly after every change, and a
restart opens it again on the same screen, bar and sound. The first start makes the factory project
PROJECT 1. Damaged or missing files are restored from the last save or reported, two or more
problems together in one box.
```

- [ ] **Step 7: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox saving scenes"`

- [ ] **Step 8: The owner looks**

  Ask the owner to open the gallery and the app: edit, wait, reload the page and find everything
  where it was; the first start on a fresh browser profile; the problems box. What the owner changes
  is built, re-blessed as in Step 3 and committed; nothing changed: no commit.
