# Groovebox Grid Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 1 of 6 for Milestone 6 ("Groove"), the first milestone of version 2. The owner split Groove
into six plans on 2026-12-13: the grid; swing and tap tempo; scales and chords; note repeat and the
arpeggiator; step extras; randomization. This plan is written against `085c101c`.

**Goal:** Each track has its own GRID, from 1/1 to 1/64 with triplets. It decides how long a
step-entered note is, what recording with quantize on snaps to, the cells the cursor moves through,
and the scale STEP and ROLL draw at.

**Architecture:**

- **GRID is a track entry of the master list,** a list keyed by a grid step's ticks, so it is saved
  in each track's `TRAK` pairs and shown and turned like any value. Nothing in the audio part uses
  it yet.
- **The cursor and the view are kept in ticks.** `StepCursor` holds a place in ticks from its bar's
  start and `StepView` its left edge in layout ticks (every bar taking its pages of 7,680 ticks).
  The cursor shows, and acts on, the grid step its place lies in; the view shows the columns its
  left edge falls in. A scale change then moves neither.
- **STEP and ROLL draw in columns of 8 px,** each standing for `column_ticks(grid)` ticks: a grid
  step at 1/16, 1/16T and finer, else a sixteenth or a sixteenth triplet. The existing step view
  functions take the column's ticks where they assumed 480.
- **Step buttons stay sixteenths.** Every button works at every grid and puts its note on its own
  sixteenth, one grid step long.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the shell's gallery. No new dependency.

**Spec:**

- [Groove](../specs/2026-12-13-groovebox-groove-design.md): "The grid", "STEP and ROLL at every
  grid", "What else changes", "Changes to other specs", "Testing".
- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md): "The grid", "The step buttons",
  "What a step-entered note gets", "The NOTE strip", "The cursor on cells", "The NOTE panel", "STEP
  and ROLL", "Live recording" (quantize).
- [Look](../specs/2026-11-07-groovebox-look-design.md): "STEP", "ROLL".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): what a project and a track
  keep.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                         | Answer                                                                                                                                                                                                                                                     |
| --- | ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Step buttons at a coarse grid | Every step button works at every grid (2026-12-13). Workflow B's dark buttons ("at 1/4 only buttons 1, 5, 9 and 13 work") are dropped, so the light under the music runs over all 16 as today                                                              |
| 2   | Where a tap puts its note     | On its own sixteenth, one grid step long, at every grid, triplets included (2026-12-13 and 2026-12-14): at 1/8T step 2 puts a note at 480 ticks, 640 long. Triplet positions are reached with the cursor on STEP or ROLL, or by recording with quantize on |

### Settled by the specs, earlier rulings or the code

| #   | Point               | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| --- | ------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | GRID's values       | Groove: 1/1, 1/2, 1/4, 1/8, 1/16, 1/32, 1/64 and 1/2T, 1/4T, 1/8T, 1/16T, 1/32T, 1/64T, keyed by their ticks and ordered by length as DELAY_TIME's choices are (owner's answer of 2026-11-23): 1/64T 80, 1/64 120, 1/32T 160, 1/32 240, 1/16T 320, 1/16 480, 1/8T 640, 1/8 960, 1/4T 1,280, 1/4 1,920, 1/2T 2,560, 1/2 3,840, 1/1 7,680. A turn right lengthens it. A new track is at 1/16. A list draws an unfilled bar, so the TIMING page and the TEMPO strip look as before at 1/16                                                                                                                                                                                                                                 |
| S2  | Where GRID lives    | Groove: each track's. A track entry of the master list, `ParamId(202)`, after MUTE. It travels in the track's `TRAK` pairs, so the project file needs no new version: a project saved before this plan opens with every track at 1/16 (`take_pairs`: "an entry without a pair keeps its value"). The control part sends its `SetParam` as for every track value; the audio part ignores it until swing (plan 2)                                                                                                                                                                                                                                                                                                         |
| S3  | The scale           | Groove's table. A column of `CELL` (8 px) stands for `column_ticks(grid)` ticks: the grid step at 1/16, 1/16T and finer (80, 120, 160, 240, 320, 480); 480 for the coarser straight grids; 320 for the coarser triplets. So 8 px a sixteenth at 1/16 and coarser, 12 at 1/16T and the coarser triplets, 16 at 1/32, 24 at 1/32T, 32 at 1/64 and 48 at 1/64T. Every bar and page boundary and every grid position falls on a column's edge, since bars are whole multiples of 960 ticks and a page 7,680                                                                                                                                                                                                                 |
| S4  | A cell              | Workflow B: one grid step. Grid positions are counted from each bar's start, so where the grid does not divide the bar (1/4 and 1/2 in 7/8, 1/1 in 3/4, 1/8T in 7/8 and the like) the bar's last cell ends with the bar, shorter than the others. In code a "cell" stays the 8 px column (`CELL`, `cell_of`, `GRID_CELLS`); the specs' cell is the grid step, called a grid step in code                                                                                                                                                                                                                                                                                                                                |
| S5  | The cursor          | It keeps a place in ticks and shows, and acts on, the grid step of the current track's grid that this place lies in (`cursor_at`). Selecting a track with another grid or turning GRID changes only which cell shows, so coming back finds the old place. Left and right move from the shown cell to the next or the previous one, over bar lines, and stop at the pattern's first and last cell. SHIFT + left or right jumps 7,680 ticks, the step buttons' page, to the same place on that page, or to the bar's last cell where that page is shorter. A step's tap puts the place on its sixteenth                                                                                                                   |
| S6  | Keeping it in sight | Workflow B's rule, for the cursor's whole cell: the view moves by whole beats until the cell's last column is before the last shown and its first after the first shown. The view's left edge is kept in layout ticks, so a scale change keeps the moment at the left edge, rounded down to a column, and the rule then brings the cursor's cell into sight                                                                                                                                                                                                                                                                                                                                                             |
| S7  | STEP's notes        | Look's rules, at the grid's scale: one block per column from the earliest start to the latest end, with the count digit, so a coarse grid hides no note (owner's change, 2026-12-15, from one block per cell); a column that starts left of the view shows as tails from the grid's left line, as notes from before the view do. ROLL draws each note at its real start and end at the same scale                                                                                                                                                                                                                                                                                                                       |
| S8  | Step taps           | Answers 1 and 2. A tap on a lit step removes the selected sound's notes that start in its sixteenth, at any grid, as today. The step lights and the light under the music are unchanged                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| S9  | OK and CANCEL       | Workflow B: on the notes that start in the cell (its grid step). A note OK enters starts at the cell's start and is one grid step long. A pad hit under a held step adds a note at the held step's place, one grid step long                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S10 | Held steps          | Workflow B: "the edit follows the note". A held step stands for 480 ticks from its place, its sixteenth at its press. POSITION moves its notes and its place through the pattern's grid positions in order, each keeping its ticks past its grid position as far as its new cell allows, so at a grid finer than 1/16 the step keeps editing the same notes as they leave its sixteenth. POSITION reads the grid steps between the place and the sixteenth pressed. It stops where a held step's first or last tick, notes there or not, reaches the pattern's first or last grid step. Two held steps whose ticks overlap edit a shared note once: every edit reads the old tree, and a note inserted twice lands once |
| S11 | LENGTH's clicks     | Workflow B: a grid step a click and a sixteenth of it with SHIFT, rounded half up to whole ticks: 8 at 1/64, where a sixteenth of 120 is 7.5. The range stays 30 ticks to a bar                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S12 | Quantize            | Workflow B: the nearest grid position of the current track's grid, counted from each bar's start, the next bar's start included, the later one at exactly half. The count-in's bar counts the same way                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| S13 | The view file       | The cursor's place is a `u16` (was a sixteenth's `u8`) and the view's left edge is in layout ticks, so the `VIEW` chunk is one byte longer. View files written before this plan, which only the owner's browser holds, read shifted values, each checked as any value is: at worst a project opens on another screen or cursor (Milestone 5 plan 4, S15)                                                                                                                                                                                                                                                                                                                                                                |
| S14 | Working memory      | `StepCursor` stays 4 bytes and `StepView` its size; each track gains one value. No raise is expected; if the compile-time check asks, raise by what it asks, rounded up to 4 KB, and name it in the report                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

## Global Constraints

- Never add anything about Claude, Claude Code or Anthropic to commits or repo files. Commit with
  exactly the message the task gives.
- Never remove existing comments. Comment only the why the code cannot show, in one line; a known
  limit gets `shortcut: <the limit>, <when to upgrade>`.
- Inline new variables and functions used only once. YAGNI, DRY, a small diff: keep the existing
  names (`cell_of`, `first_cell` locals, `GRID_CELLS`) and change their units, rather than renaming.
- Prose in specs, comments and messages: no em-dashes, no Oxford commas, plain words.
- No dependency changes: never run `npm install`, never regenerate `Cargo.lock` or
  `package-lock.json`.
- Do not push. Windows machine: `&>/dev/null`, not `>/dev/null 2>&1`.
- The core (`packages/groovebox-core/crates/groovebox-core`, `src/` below) is `no_std`, never
  allocates, has no statics and no platform code; `cfg(test)` and the `harness` feature may use
  `std`. It must stay within `working_memory` (`device.rs` checks it at compile time).
- At 1/16, every task leaves STEP, ROLL, the step buttons and recording exactly as they are: the
  existing tests keep their assertions, changing only how they spell a place
  (`StepCursor { bar, step: 9 }` becomes `StepCursor { bar, place: 9 * 480 }`).
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only in Task 8, with `-- --test-threads=1`. A run stopped for low memory is simply run again.

## Review Focus

- **Bars the grid does not divide** (1/4 in 7/8, 1/1 in 3/4 and 5/4, 1/8T in 7/8): the short last
  cell draws, takes the cursor, records and moves notes without a panic and without a note landing
  in the next bar's first cell by mistake. Tasks 4, 5, 6 and 7.
- **The scale changing under something:** selecting a track with another grid or turning GRID while
  playing and following, on STEP and on ROLL: the view rescales, nothing indexes past `GRID_CELLS`
  or `ROLL_PIXELS` and the outline stays on the cursor's cell. Task 4.
- **The finest scale on the longest pattern:** 1/64T on a 16/4 pattern of the most bars: layout
  ticks, `first_tick` and the column counts stay within `u32`, and the view still scrolls to the
  last cell. Task 4.
- **POSITION at fine grids** near the pattern's end and across bar lines: notes never leave the
  pattern, never land on each other and the held step keeps editing them. Task 6.
- **Old saved projects and view files:** a project saved before this plan opens with every track at
  1/16, and an old view file never puts the cursor past the pattern. Tasks 2 and 3.

## Not in this plan

- Swing and tap tempo (plan 2); REPEAT's strip and page with GRID (plan 4); ratchets and NUDGE (plan
  5).
- The audio part using GRID: nothing plays differently at another grid until swing.
- Look's pictures: none is redrawn; the gallery shows the core's frames beside the old pictures.

## Shared interfaces

```rust
// src/param/mod.rs
/// GRID's choices, keyed by a grid step's ticks and ordered by them (S1).
pub const GRIDS: [Choice; 13];
/// A track's grid (S2): ParamId(202), Scope::Track, a list from 80 to 7,680, default 480.
pub const GRID: Entry;

// src/control/view.rs
pub struct StepCursor {
    pub bar: u16,
    /// Ticks from the bar's start.
    pub place: u16,
}

// src/control/step_view.rs
pub struct StepView {
    /// The view's left edge in layout ticks: every bar takes its pages of `PAGE_TICKS` (S6).
    pub first_tick: u32,
    pub first_lane: usize,
}
/// A page's ticks: the 16 sixteenths the step buttons show.
pub const PAGE_TICKS: u32 = 7_680;
/// The ticks a column of `CELL` pixels stands for at grid `grid` (S3).
pub const fn column_ticks(grid: u32) -> u32;
/// `at` in layout ticks: its bar's pages come before it.
pub fn layout(at: StepCursor, signature: Signature) -> u32;
/// The column `at` lies in: `layout(at) / column`.
pub fn cell_of(at: StepCursor, signature: Signature, column: u32) -> u32;
pub fn beat_cells(beat: u32, signature: Signature, column: u32) -> (u32, u32);
/// The place of a column's first tick, none for a dark one.
pub fn place_of(cell: u32, signature: Signature, column: u32) -> Option<StepCursor>;
pub fn cells(bars: u16, signature: Signature, column: u32) -> u32;
/// Where `note` ends, in layout ticks (the meaning it has today).
pub fn note_end(note: Note, bars: u16, signature: Signature) -> u32;
/// The grid step `at` lies in: its first place and the place after its last, at most the bar's end.
pub fn grid_step(at: StepCursor, grid: u32, signature: Signature) -> (u16, u16);
/// The pattern-wide index of the grid step `at` lies in, bar after bar.
pub fn grid_index(at: StepCursor, grid: u32, signature: Signature) -> u32;
/// `at` moved `by` grid steps through the grid positions in order (S10).
pub fn moved(at: StepCursor, by: i32, grid: u32, signature: Signature) -> StepCursor;

// Control (src/control/*.rs)
fn grid(&self) -> u32;                               // the current track's GRID
fn column(&self) -> u32;                             // column_ticks(self.grid())
fn cursor_cells(&self, sample: u64) -> (u32, u32);   // the first and last column of the cursor's cell

// src/control/steps.rs
/// The keys of the notes that start in the 480 ticks from `at`, on into the next bar.
pub(super) fn sixteenth(at: StepCursor, signature: Signature) -> Range<Key>;
/// The keys of the notes that start in the grid step of `at`.
pub(super) fn grid_keys(at: StepCursor, grid: u32, signature: Signature) -> Range<Key>;
fn remove_notes(&mut self, pattern: u16, keys: Range<Key>, pitch: Option<u8>, ...) -> bool;
fn cleared(&mut self, pattern: u16, tree: Tree, keys: Range<Key>, sound, pitch, store) -> (Tree, u32);
fn added(&mut self, tree: Tree, at: StepCursor, sound, pitch, store) -> Tree; // at `at`, a grid step long

// src/sequencer.rs
pub fn snap(&self, tick: u64, grid: u32) -> u64;

// src/ui/step.rs
/// The pixel nearest to `ticks` at `column` ticks to `CELL` pixels, half up.
pub fn pixel(ticks: u32, column: u32) -> i32;
pub struct StepPicture<'a> { /* as now, and */ pub column: u32 }
```

## File structure

- `src/param/mod.rs`: `GRIDS`, `GRID`, `ENTRIES`.
- `src/control/view.rs`: `StepCursor`, the view file. `src/control/step_view.rs`: the scale, the
  grid step functions, `keep_step_view`, `music_x`. `src/control/roll.rs`: unchanged but for the
  `kept` callers it shares.
- `src/control/mod.rs`: the marks and ROLL's pixels, the arrows, the step press, `cursor_at`,
  `grid`, `column`, the lights' page. `src/control/steps.rs`: taps, OK, CANCEL, entering and
  removing at the grid. `src/control/held.rs`: held steps, POSITION and LENGTH at the grid.
  `src/control/pages.rs`: Timing's Grid, `ItemKind::Grid` gone. `src/control/draw.rs`: the picture's
  scale and outline. `src/control/clipboard.rs`, `bars.rs`, `patterns.rs`: the cursor's ticks.
  `src/control/record.rs`: quantize at the grid.
- `src/ui/step.rs`: `pixel`, `StepPicture::column`, lines and tint in columns.
- `src/sequencer.rs`: `snap`.
- Tests: `src/control/tests/step_view.rs`, `roll.rs`, `timing.rs`, `panel.rs`, `record.rs`,
  `src/control/view.rs`, `src/project/file.rs`, `src/ui/step.rs`, `src/sequencer.rs`.
- `scenes/grid.scene` (new) and re-blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`; `.changeset/groovebox-grid.md`.
- Specs: Groove, Workflow B, Look, Project model.

---

### Task 1: The specs record the grid

**Files:**

- Modify: `docs/superpowers/specs/2026-12-13-groovebox-groove-design.md`,
  `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`.

- [ ] **Step 1: Groove**

  - "The grid": "which step buttons are dark" leaves the list of what GRID decides. A new bullet:
    "**Every step button works at every grid (owner's choice, 2026-12-13):** a tap puts its note on
    its own sixteenth, one grid step long, triplet grids included (owner's choice, 2026-12-14).
    Triplet positions and positions between sixteenths are reached with the cursor on STEP or ROLL,
    or by recording with quantize on." Rejected gains "buttons whose sixteenth holds no grid
    position going dark (Workflow B's first rule)".
  - "Plans": "Split on 2026-12-13 into six plans: the grid; swing and tap tempo; scales and chords;
    note repeat and the arpeggiator; step extras; randomization."
  - "What else changes", "Saved projects": the grid needs no new format, as GRID travels in each
    track's pairs (S2); the note's new fields bring the change.

- [ ] **Step 2: Workflow B**

  - "The grid": "One setting, GRID" becomes each track's GRID (Groove), with S1's values and the
    turn's direction; "Version 1 fixes it at 1/16 …" becomes "GRID is a track entry of the master
    list; a new project starts every track at 1/16". The dark-buttons bullet becomes answers 1
    and 2. A bar the grid does not divide ends its last cell with the bar (S4).
  - "What a step-entered note gets": "the first grid position in the button's sixteenth" becomes
    "the start of the button's sixteenth, one grid step long; with OK, the cell's start (see 'The
    cursor on cells')".
  - "The view": "at a fixed scale" becomes "at a fixed scale for each grid (Groove)"; S6's left
    edge.
  - "The cursor": S5 (its place in ticks, the cell it shows, SHIFT's page of 16 sixteenths).
  - "The NOTE strip": LENGTH's SHIFT click is a sixteenth of a grid step rounded half up to whole
    ticks (S11); POSITION's held step stands for 480 ticks from its place and follows its notes
    (S10).
  - "The cursor on cells": "starting in its sixteenth" and "the cell's sixteenth" become "starting
    in the cell" (S9).
  - "The TEMPO button": "In version 1 GRID shows 1/16 and does nothing" becomes "GRID shows the
    current track's grid"; the "Later" list loses the changeable grid.
  - "Live recording", quantize: S12.

- [ ] **Step 3: Look and the Project model**

  - Look's summary table and "STEP", "Scale": Groove's table replaces "8 px per sixteenth"; "Notes":
    "60 ticks a pixel, so 480 ticks, a step, are 8 px" becomes "at the grid's scale, 8 px a column";
    "The cursor": the outline goes around the cursor's whole cell. "ROLL", "Notes": "60 ticks a
    pixel" becomes "at the grid's scale".
  - Project model, "What a project remembers" and the master list: GRID moves from the project's
    values to each track's (S2), saved in the track's pairs.

- [ ] **Step 4: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the four specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox grid decisions in the specs"`

---

### Task 2: The cursor and the view in ticks

A change of representation only: at 1/16 everything behaves as before.

**Files:**

- Modify: `src/control/view.rs`, `src/control/step_view.rs`, `src/control/mod.rs`,
  `src/control/steps.rs`, `src/control/held.rs`, `src/control/clipboard.rs`, `src/control/bars.rs`,
  `src/control/patterns.rs`, `src/control/draw.rs`, `src/control/roll.rs` and every test that builds
  a `StepCursor` or a `StepView`.

**Interfaces:**

- Produces: `StepCursor { bar, place }`, `StepView { first_tick, first_lane }`, `PAGE_TICKS`.

- [ ] **Step 1: Write the failing test**

  In `view.rs`: `the_view_file_keeps_the_cursors_ticks`: `the_view_comes_back`'s setup with
  `view.steps = StepCursor { bar: 3, place: 4_440 }` (9 sixteenths and 120 ticks) and
  `view.step_view = StepView { first_tick: 15_360, first_lane: 3 }`; the round trip gives both back.
  `values_out_of_range_or_gone_fall_back` moves its patches after the cursor one byte on: the bar
  and place at 14 (`[99, 0, 0xff, 0xff]`), the first tick at 18, ROLL's rows at 24, T1's pad at 26,
  T2's pad, sound, mode and octave at 33, 34, 38 and 39.

- [ ] **Step 2: Run it to see it fail**

  Run: `cargo test -p groovebox-core --lib -- view::tests`. Expected: FAIL (no field `place`).

- [ ] **Step 3: Implement**

  `StepCursor::step` becomes `place: u16`, ticks from the bar's start, and every place the code
  builds is the sixteenth times 480; reads of `.step` divide by 480 where they mean a sixteenth.
  `StepView::first_cell` becomes `first_tick`, its value the old cell times 480; the code that uses
  it divides by 480 for now (Task 4 brings the column's ticks). `PAGE_TICKS = PAGE * 480`. The view
  file writes the place as a `u16` and the first tick as the `u32` the first cell was, and checks
  `place < bar_ticks` and `first_tick < cells × 480`. `beat_of` in `clipboard.rs` divides the place
  by `beat_ticks`. `bars.rs` keeps the place at most the bar's last sixteenth, `bar_ticks - 480`.
  Tests change only their spelling (Global Constraints).

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Keep the groovebox step cursor and view in ticks"`

---

### Task 3: GRID on each track

**Files:**

- Modify: `src/param/mod.rs`, `src/control/pages.rs`, `src/control/mod.rs` (`use_item`, `change`),
  `src/control/draw.rs`, `src/project/file.rs` (its tests), `src/control/tests/timing.rs`.

**Interfaces:**

- Produces: `GRIDS`, `GRID`; `Control::grid() -> u32`.

- [ ] **Step 1: Write the failing tests**

  In `tests/timing.rs`, replacing `grid_changes_with_nothing`:

  - `grid_belongs_to_the_current_track`: PATTERN's Timing page (`rig.menu(0, 8)`), encoder 2 turned
    −1: T1's GRID is 320 and the page shows "1/16T"; T2's is 480. T2 selected, the page shows
    "1/16"; a turn +2 makes T2's 960 ("1/8") and leaves T1's at 320.
  - `grid_runs_from_1_64t_to_1_1`: −5 clicks from 1/16 give 80 ("1/64T"), −1 more leaves 80; +20
    give 7,680 ("1/1").
  - `holding_tempo_shows_the_current_tracks_grid`: T1 at 240; TEMPO held, the strip's second cell is
    "Grid", "1/32", `Bar::Track`.
  - `grid_is_sent_as_a_track_value`: the turn of the first test sends one
    `SetParam { target: Target::Track(0), id: GRID.id, value: 320 }`.

  In `project/file.rs`: `a_project_with_every_saved_field_changed_comes_back_whole` sets
  `project.tracks[1].set(GRID.id, 640)`; `dump_of_a_new_project_lists_its_chunks` expects `TRAK 73`
  (8 bytes more for the pair); `a_track_saved_before_grids_opens_at_1_16`: a `TRAK` with only
  TRACK_LEVEL's and MUTE's pairs, as this plan's predecessors wrote it, gives its track GRID 480 and
  opens.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- timing file`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `GRIDS` and `GRID` in `param/mod.rs` beside QUANTIZE, `..LIST_SOUND` with `scope: Scope::Track`,
  `high: 7_680`, `default: 480`; `ENTRIES` lists GRID after MUTE. Timing's second item is
  `item(GRID, Some(1))`; `ItemKind::Grid` and its arms in `use_item`, `change` and `draw.rs` go.
  `Control::grid` reads the current track's value.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS. `holding_tempo_shows_quantize_in_the_fourth_cell` and the other Timing tests keep
  passing unchanged: Grid still reads "1/16" over an unfilled bar.

- [ ] **Step 5: Commit**

  `git commit -m "Give each groovebox track its own grid"`

---

### Task 4: STEP and ROLL zoom with the grid

**Files:**

- Modify: `src/control/step_view.rs`, `src/control/mod.rs` (marks, ROLL's pixels, `cursor_at`, the
  header's erase pixel), `src/control/roll.rs`, `src/control/draw.rs`, `src/ui/step.rs`,
  `src/control/tests/step_view.rs`, `src/control/tests/roll.rs`.

**Interfaces:**

- Consumes: `StepCursor`, `StepView`, `PAGE_TICKS` (Task 2); `Control::grid` (Task 3).
- Produces: `column_ticks`, `layout`, `cell_of`, `beat_cells`, `place_of`, `cells` with their
  `column` argument; `grid_step`; `Control::column`, `Control::cursor_cells`;
  `pixel(ticks, column)`; `StepPicture::column`; `cursor_at` giving the cursor's cell's start.

- [ ] **Step 1: Write the failing tests**

  In `step_view.rs`:

  - `columns_follow_the_grid`: `column_ticks` of the 13 grids in S1's order gives 80, 120, 160, 240,
    320, 480, 320, 480, 320, 480, 320, 480, 480.
  - `cells_count_columns_at_every_scale`: 4/4 at 120: `cell_of(StepCursor { bar: 1, place: 360 })`
    is 67 and `cells(4, …)` 256. 5/4 at 240: `cell_of({ bar: 1, place: 480 })` is 66, `place_of(39)`
    is `{ 0, 9_360 }`, `place_of(40)` none (dark), `place_of(64)` `{ 1, 0 }`, `beat_cells(5, …)`
    (64, 71). `cells(2, 5/4, 320)` is 96. The existing cases pass with 480.
  - `a_grid_step_ends_at_the_next_position_or_the_bar`: in 7/8 at 1,920, `grid_step({ 0, 5_000 })`
    is (3_840, 5_760) and `grid_step({ 0, 6_000 })` (5_760, 6_720); in 4/4 at 640,
    `grid_step({ 0, 700 })` is (640, 1_280).

  In `ui/step.rs`:

  - `pixels_round_half_up_at_every_scale`: `pixel(30, 480)` 1, `pixel(29, 480)` 0, `pixel(60, 120)`
    4, `pixel(5, 80)` 1, `pixel(4, 80)` 0.
  - `lines_follow_the_scale`: 4/4 at 120, 49 columns from cell 0 over a one-bar pattern (64 cells):
    the bar line in `LINE` at x 86 and beat lines in `FAINT` at columns 16, 32 and 48 (x 214, 342,
    470); none between.
  - `a_note_at_1_32_takes_16_px_a_sixteenth`: at 240, 49 columns from cell 0 over a one-bar pattern
    (32 cells), a mark in column 2 with start 0 and end 960: its block at x 104 to 108 and its tail
    on the middle rows to x 132.

  In `tests/step_view.rs`, Syn 1 on pad 1 and notes put with `put`:

  - `marks_fall_in_the_grids_cells`: notes at bar 0, places 0, 120 and 600, 120 ticks long. At 1/64
    lane 0's marks are in columns 0, 1 and 5, each count 1, start 0, end 120. At 1/16 the same notes
    give column 0, count 2, start 0, and column 1, start 120.
  - `a_coarse_cell_marks_its_notes_once`: at 1/4, notes at 0 and 960: one mark in column 0, count 2,
    start 0, end 960 plus the second note's length.
  - `the_cursor_outlines_its_cell`: `cursor_cells` with the cursor's place at 480: (0, 3) at 1/4; at
    700 and 1/8T, (2, 3); in 7/8 at 1/4 with the place at 6,000, (12, 13). `cursor_at` gives the
    cell's start: 0, 640 and 5,760.

  In `tests/roll.rs`:

  - `roll_keeps_its_left_edge_when_the_scale_changes`: ROLL on T1 at 1/16 over 4 bars, the view's
    first tick 7,680 and the cursor at `StepCursor { bar: 1, place: 7_200 }` (column 31; the view
    does not move). T2 selected, its GRID at 1/64: the view's left edge starts from 7,680
    (column 64) and moves a beat (16 columns) on to 9,600, as the cursor's column 124 lay past the
    last shown (55 from 64). T1 again: the first tick stays 9,600 (column 20, the cursor's 31 in
    sight).
  - `roll_draws_notes_at_the_grids_scale`: at 1/8T a selected note at bar 0, place 640, 640 long, on
    a shown row: pixels 18 to 30 of the row (x 56 to 68) are its colour, 17 and 31 the background.
  - `the_music_line_moves_at_the_grids_scale`: playing, ROLL from cell 0, the music at bar 0, place
    600: x 78 at 1/64, 48 at 1/16.
  - `a_scale_change_while_following_stays_in_range`: playing and following on STEP over the longest
    length `LENGTHS` offers in 16/4, the cursor's lane on Syn 1's notes in every bar; T1's GRID
    turned from 1/16 to 1/64T with TEMPO held, then back to 1/1, one click a step: every step draws
    the screen without a panic, and while the cursor's cell shows its outline's columns lie inside
    the shown ones.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- step_view roll ui::step`. Expected: FAIL.

- [ ] **Step 3: Implement the functions**

  `column_ticks(grid)`: the grid at 480 and below, else 480 when 480 divides it, else 320.
  `layout(at)` is `bar × pages × PAGE_TICKS + place`; `cell_of`, `cells`, `beat_cells` and
  `place_of` divide or multiply layout ticks by `column` where they used 480 or `PAGE`; `note_end`
  is the layout of its last tick plus 1. `grid_step(at)`: `place − place % grid`, and that plus the
  grid stopped at `bar_ticks`. `pixel(ticks, column)` is `(ticks × CELL + column / 2) / column`.

- [ ] **Step 4: Implement the scale in the control part and the drawing**

  `Control::column` is `column_ticks(self.grid())`; every first cell is `first_tick / column`.
  `cursor_at` gives `grid_step`'s start of the cursor's place. `cursor_cells` gives the columns of
  that start and of the step's end less one. `keep_step_view` keeps the cursor's last column, then
  its first (S6), by `beat_ticks / column`, and writes the result times `column` to `first_tick`; a
  region keeps its end beat as now. STEP's marks key each note to its grid step: the step's column,
  the note's start counted from the step's start, its end from the step's column's first tick.
  ROLL's `x` and `music_x` take layout ticks at `column` ticks a column. `StepPicture` gains
  `column`; `draw_step` tints and lines by layout ticks (`place_of(…).place` against 0 and
  `beat_ticks`, the page by `PAGE_TICKS / column`), and draws blocks and tails with
  `pixel(…, column)`. `draw.rs` outlines `cursor_cells`, gives the page as
  `layout(cursor) / PAGE_TICKS` and the region's columns by `beat_cells(…, column)`. The header's
  erase pixel uses `column`.

- [ ] **Step 5: Run the full core lib suite and clippy**

  Expected: PASS: at 1/16 every column is 480 ticks, so every existing STEP and ROLL test passes
  unchanged.

- [ ] **Step 6: Commit**

  `git commit -m "Zoom the groovebox STEP and ROLL views with the track's grid"`

---

### Task 5: Cells and steps at the grid

**Files:**

- Modify: `src/control/steps.rs`, `src/control/mod.rs` (the arrows, the step press, CANCEL's tap),
  `src/control/held.rs` (`toggle_held`'s calls), `src/control/tests/step_view.rs`.

**Interfaces:**

- Consumes: `grid_step`, `cursor_at`, `Control::grid` (Tasks 3, 4).
- Produces: `sixteenth(at, signature)`, `grid_keys`, `remove_notes` and `cleared` over key ranges,
  `added` at its place one grid step long.

- [ ] **Step 1: Write the failing tests**

  In `tests/step_view.rs`, Syn 1 on pad 1:

  - `a_tap_puts_a_note_on_its_sixteenth_one_grid_step_long`: at 1/8T a tap of step 2 enters bar 0,
    place 480, length 640; at 1/4 step 3 enters place 960, length 1,920; at 1/64 step 1 enters 0,
    length 120. The cursor's place is the sixteenth's start each time.
  - `a_tap_on_a_lit_step_removes_its_sixteenth_at_any_grid`: at 1/64, notes at 480, 600 and 960: a
    tap of step 2 removes the first two and keeps the third.
  - `left_and_right_move_a_cell_across_bar_lines`: two bars of 7/8 at 1/4: three rights from bar 0,
    place 0 reach 5,760, the fourth bar 1, place 0, and a left goes back to bar 0, 5,760; on bar 1,
    5,760 a right does nothing. In 4/4 at 1/8T a right from 0 reaches 640.
  - `shift_and_an_arrow_jump_a_page_of_sixteenths`: two bars of 5/4 at 1/32, the cursor at bar 0,
    2,400: SHIFT + right reaches bar 0, 9,360 (the short page's last cell); again, bar 1, 1,680;
    SHIFT + left back to bar 0, 9,360.
  - `ok_on_an_empty_cell_enters_a_note_of_the_cell`: at 1/32 with the cursor at bar 0, 240, OK
    enters place 240, length 240.
  - `ok_and_cancel_act_on_the_notes_that_start_in_the_cell`: at 1/4, a note at 960 and the cursor at
    0: OK opens the NOTE panel with `from` at bar 0, place 0; CANCEL closes it; a second CANCEL tap
    removes the note. At 1/64 with a note at 0 and the cursor at 120, OK enters a note at 120.
  - `the_cursor_shows_the_cell_its_place_lies_in`: at 1/16 a tap of step 2 puts the place at 480;
    T2, at 1/4: `cursor_at` is bar 0, 0; T1: 480 again. T1's GRID turned to 1/4: 0; back to
    1/16: 480.
  - `a_hit_under_a_held_step_adds_a_note_one_grid_step_long`: at 1/32 step 3 held and pad 1 hit:
    place 960, length 240.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- step_view`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `sixteenth(at, signature)` runs 480 ticks from `at`, on into the next bar through `key_at`
  (`clipboard.rs`, made `pub(super)`). `grid_keys` is `grid_step`'s range in `at`'s bar.
  `remove_notes` and `cleared` take a key range: a step's tap gives `sixteenth` of its press,
  CANCEL's tap and OK `grid_keys` of the cursor, the held steps `sixteenth` of their places. `added`
  puts the note at `at`'s place, `self.grid()` long; `tap_step` passes the pressed sixteenth, OK the
  cursor's cell start, `toggle_held` the held place. Left and right: from `cursor_at`, the next
  start is the start plus the grid while that is inside the bar, else the next bar's 0; the previous
  is the start less the grid, or the previous bar's last cell, `(bar_ticks − 1) / grid × grid`; past
  the pattern's first or last cell the cursor stays. SHIFT + left or right adds or takes
  `PAGE_TICKS` from the cursor's layout ticks, outside the pattern does nothing, and puts a place
  past the bar's end on the bar's last cell (S5). The arrows store the start of the cell they land
  on.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Enter and edit groovebox notes at the track's grid"`

---

### Task 6: The NOTE strip and panel at the grid

**Files:**

- Modify: `src/control/held.rs`, `src/control/step_view.rs` (`grid_index`, `moved`),
  `src/control/tests/panel.rs`, `src/control/tests/step_view.rs`.

**Interfaces:**

- Consumes: `sixteenth`, `grid_keys`, `cleared` (Task 5); `grid_step` (Task 4).
- Produces: `grid_index`, `moved` (plan 5's NUDGE reuses the held step's place).

- [ ] **Step 1: Write the failing tests**

  In `step_view.rs`: `moving_goes_through_the_grid_positions`: in 7/8 at 640 (11 positions a bar,
  the last 320 ticks), `grid_index({ 0, 6_400 })` is 10, `moved({ 0, 6_400 }, 1)` is `{ 1, 0 }`,
  `moved({ 0, 6_240 }, 1)` keeps 480 ticks past its position only as far as the bar allows:
  `{ 0, 6_719 }`; at 120, `moved({ 0, 7_560 }, −63)` is `{ 0, 0 }`.

  In `tests/panel.rs`, Syn 1 on pad 1:

  - `position_moves_held_notes_a_grid_step_a_click`: at 1/64, notes at 480 and 600; step 2 held;
    encoder 4 +1: notes at 600 and 720, POSITION "+1"; +3 more: 960 and 1,080, "+4"; encoder 2 −10
    then lowers both velocities.
  - `position_follows_its_notes_across_a_bar_line`: two bars of 7/8 at 1/8T, a note at bar 0, 6,400;
    step 14 held; +1: bar 1, 0; +1: bar 1, 640, still edited.
  - `position_stops_where_a_held_step_reaches_the_patterns_end`: one bar at 1/64, a note at 7,560;
    step 16 held; +1 changes nothing and sends no version; −1 moves it to 7,440.
  - `length_moves_a_grid_step_a_click_and_a_sixteenth_of_it_with_shift`: at 1/64 a note 120 long: +1
    gives 240, SHIFT +1 248; at 1/8T +1 gives 888, SHIFT +1 928.
  - `the_panel_moves_its_cell_a_grid_step`: at 1/32, a note at 240 and the cursor on it; OK, down
    three times, +: the note at 480, the cursor at 480, POSITION "+1".
  - `held_steps_that_share_notes_edit_them_once`: at 1/64, notes at 480 and 1,000 at velocity 127;
    step 2 held, +3 (its place and its note at 840, its 480 ticks reaching the note at 1,000); step
    3 held too, whose sixteenth holds the note at 1,000 as well; encoder 2 −10: both notes at
    velocity 117, none at 107.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- panel step_view`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `grid_index(at)`: `bar × bar_ticks.div_ceil(grid) + place / grid`. `moved(at, by)`: the index plus
  `by`, back into a bar and a start, plus `at.place % grid`, at most `bar_ticks − 1`. In `held.rs`
  the old `grid` helper goes; the edited notes are `grid_keys` of the cursor while the NOTE panel is
  open and `sixteenth` of each held place otherwise. POSITION's reading is
  `grid_index(now) − grid_index(from)`; its turn stops where the lowest first index reaches 0 or the
  highest last index (the place's for the panel, the place 479 ticks on for a held step) reaches the
  pattern's last; notes, held places and the panel's cursor all move by `moved`. LENGTH moves
  `self.grid()` a click, `(self.grid() + 8) / 16` with SHIFT.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Move groovebox notes by the track's grid steps"`

---

### Task 7: Recording snaps to the track's grid

**Files:**

- Modify: `src/sequencer.rs`, `src/control/record.rs`, `src/control/tests/record.rs`.

**Interfaces:**

- Consumes: `Control::grid` (Task 3).
- Produces: `Sequencer::snap(tick, grid)`.

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`, `snap_goes_to_the_nearest_sixteenth_and_the_later_one_at_half` becomes
  `snap_goes_to_the_nearest_grid_position_of_its_bar`, its cases at 480, and gains: in 4/4,
  `snap(959, 1_920)` 0, `snap(960, 1_920)` 1,920, `snap(319, 640)` 0, `snap(320, 640)` 640,
  `snap(7_400, 640)` 7,680; in the test's 7/8 meter from tick 7,680, `snap(7_680 + 6_239, 1_920)` is
  7,680 + 5,760 and `snap(7_680 + 6_240, 1_920)` 7,680 + 6,720 (the next bar's start, at exactly
  half).

  In `tests/record.rs`, with its helpers for a hit at a tick:
  `quantize_snaps_to_the_current_tracks_grid`: recording on T1 at 1/8T, a hit at tick 700 records
  place 640; on T2 at 1/16 a hit at tick 700 records 480.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- snap record`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `snap(tick, grid)`: the bar holding `tick` starts at the meter's tick plus whole bars, before it
  for a count-in tick (the count-in's bar starts at or after tick 0, so this never goes below 0); in
  that bar the nearest of the grid position at or before the tick and the next one, stopped at the
  bar's end, the later one at exactly half. `take` passes `self.grid()`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Quantize groovebox recordings to the track's grid"`

---

### Task 8: The scene, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/grid.scene`, `.changeset/groovebox-grid.md`.
- Modify: blessed `.fingerprints` and frames; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scene**

  `grid.scene`, on the factory project, T1's pad 1 selected on STEP: taps of steps 1, 2 and 5. TEMPO
  held, encoder 2 −2 (1/32). Frame: STEP at 1/32 with the timing strip. Right, OK (a 1/32 note at
  2,160). Frame: STEP at 1/32. ROLL. Frame: ROLL at 1/32. TEMPO held, encoder 2 −2 (1/64). Frame:
  ROLL at 1/64. MENU + step 1. Frame: STEP at 1/64. TEMPO held, encoder 2 +3 (1/16T). Frame: STEP at
  1/16T. +2 (1/8T); ROLL. Frame: ROLL at 1/8T. MENU + step 1; TEMPO held, encoder 2 −4 (1/32T).
  Frame: STEP at 1/32T. −1 (1/64T). Frame: STEP at 1/64T. +9 (1/4); a tap of step 3. Frame: STEP at
  1/4, the cursor's 32 px cell. PLAY for a bar. Frame: STEP at 1/4 following, the music line.

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: the
  `storage` lines of the scenes that save (the view file one byte longer, each `TRAK` 8 bytes
  longer), moving no frame; the new scene's fingerprints. Stop and report any other frame or audio
  change. Restore byte-only PNG re-encodes as in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts` gains the scene's frames: "STEP at 1/32 with TEMPO held" (approved
  `timing-strip.png`), "STEP at 1/32", "ROLL at 1/32" (approved `roll.png`), "ROLL at 1/64", "STEP
  at 1/64", "STEP at 1/16T", "ROLL at 1/8T", "STEP at 1/32T", "STEP at 1/64T", "STEP at 1/4", "STEP
  at 1/4 following" (approved `step-playing.png`). `gallery.test.ts` lists `grid/`. Run, from
  `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Each groovebox track now has its own grid, from 1/1 to 1/64 with triplets: it sets how long a
step-entered note is, what recording snaps to and the cells the cursor moves through, and STEP and
ROLL zoom with it.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox grid scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: GRID turned on two tracks while playing, taps and
  OK at 1/4, 1/8T and 1/64, POSITION at 1/64, recording at 1/8T. What the owner changes is built,
  re-blessed as in Step 2 and committed; nothing changed: no commit.
