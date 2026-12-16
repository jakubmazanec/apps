# Groovebox Swing and Tap Tempo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 2 of 6 for Milestone 6 ("Groove"), the first milestone of version 2. The owner split Groove
into six plans on 2026-12-13: the grid; swing and tap tempo; scales and chords; note repeat and the
arpeggiator; step extras; randomization. This plan is written against `9bd1532d`.

**Goal:** Each track has its own SWING, from 50% (straight) to 75%, which plays every second grid
step of its track's grid late as the pattern plays; and holding TEMPO while tapping OK in time sets
the tempo.

**Architecture:**

- **SWING is a track entry of the master list,** next to GRID, so it is saved in each track's `TRAK`
  pairs and shown and turned like any value, on the TIMING page's encoder 3 and in the strip while
  TEMPO is held.
- **The swing is one small type, `Swing`,** a track's grid and percent, with two pure functions on a
  bar: `swung` (where a stored place is heard) and `straight` (the first stored place heard at a
  place or later). Nothing else does swing arithmetic.
- **The sequencer swings as it plays.** Each of its tracks holds a `Swing`; a note's start and end
  are its straight ticks as heard, and every place where the music's tick becomes a note's key
  (seeking, recording, erasing) goes through `straight`. Notes stay stored straight.
- **Tap tempo** is a count of the last taps' samples in the control part, which sets TEMPO as a turn
  does.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the shell's gallery. No new dependency.

**Spec:**

- [Groove](../specs/2026-12-13-groovebox-groove-design.md): "The grid", "Swing", "Tap tempo", "What
  else changes", "Changes to other specs", "Testing".
- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md): "The grid", "Tempo", "The TEMPO
  button", "Live recording", "Erasing and clearing", "The PATTERN screen", "Bindings".
- [Look](../specs/2026-11-07-groovebox-look-design.md): the PATTERN screen's Timing page and the
  timing strip.
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): what a project and a track
  keep.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                     | Answer                                                                                                                                                                                                                                                                 |
| --- | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | The end of a late note    | The end follows the swing too (2026-12-16): notes that touched still touch, so a mono sound gets no legato or glide that was not entered. At 1/16 and 75% a note at step 1 one sixteenth long plays longer and one at step 2 shorter, still ending where step 3 starts |
| 2   | A pair the bar cuts short | It still swings, scaled (2026-12-16): its second step moves the same share of its shorter room. At 1/2 in 3/4 and 75%, beat 3 moves half of the way to the bar's end, as a whole pair's second step moves half of the way to the pair's end. No note leaves its bar    |

Teenage Engineering's guides (EP-133, OP-XY, OP-Z, read 2026-12-16) say nothing on either point; the
EP-133 swings only at 1/8 and 1/16.

### Settled by the specs, earlier rulings or the code

| #   | Point                    | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | SWING's entry            | Groove: each track's, 50% to 75%, 1% a click, SHIFT too. `ParamId(203)`, `Scope::Track`, after GRID, `Curve::Count`, `Unit::Percent`, default 50, shown "50%"; its bar fills by its place in the range, so it is empty at 50%. It travels in the track's `TRAK` pairs, as GRID does (grid plan, S2): no new file version, and a project saved before this plan opens with every track at 50%                                                                                                                                                                                                                                                                  |
| S2  | Where it is set          | Workflow B and Look: encoder 3 of the PATTERN screen's Timing page, whose items become Tempo, Grid, Swing and Quantize, so the timing strip's third cell shows it while TEMPO is held. It shows the current track's value, as GRID does                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S3  | The swing                | Groove: pairs of grid steps counted from each bar's start. A pair runs from an even grid position to the next pair's start or the bar's end, whichever comes first. Its second step, when the bar holds it, moves from `m` to `m + r × (2S − 100) / 100`, where `r` is the room from `m` to the pair's end and `S` the percent (answer 2); places between move in proportion on each side; values round down. A pair whose second step the bar does not hold (7/8 at 1/8's last step, 1/1 in 4/4) stays straight. 50% and the triplet grids, whose ticks are not a multiple of 3, play straight. Swing never moves a place out of its bar and never goes down |
| S4  | A note's end             | Answer 1: the heard tick of its straight end (start plus length), swung in the bar that end falls in by the meter that holds it, at least a tick after its heard start                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S5  | Finding the next note    | Every place the sequencer starts a track from a tick (PLAY, a jump, a meter, a switch, a tree sent mid-pass) seeks the first note whose heard tick is that tick or later: the key of `straight` of the tick's place. So an edit while a swung note waits neither drops nor doubles it                                                                                                                                                                                                                                                                                                                                                                         |
| S6  | Turning it while playing | Workflow B's "changes take effect at once": a change of SWING or GRID gives the note its track waits to start its new tick, never before the first tick not yet due, so one whose new tick has passed starts at once; the cursor stays, so no note starts twice; a note sounding keeps its end. Both sequencers hold each track's swing: the control part's lights the pads of the notes that sound. A project opening sends it to both, as MUTE                                                                                                                                                                                                              |
| S7  | Recording                | Groove: with QUANTIZE off a hit is stored at `straight` of the place it was heard at; with it on, at the grid position whose heard tick is nearest the hit's, the later at exactly half, the next bar's start included. A note's length is the straight ticks from the hit to the release (answer 1). The take's due sample is that of its stored start as heard, or of the hit if later, so the sequencer never plays it again in its pass                                                                                                                                                                                                                   |
| S8  | Erasing                  | Workflow B: an erase removes the notes that went silent. Its first and last keys are `straight` of the places of the ticks it starts and ends at, on the current track                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S9  | What swing leaves        | The beats, the metronome, the count-in, the light under the music, STEP and ROLL (stored notes) and live hits. Note repeat, the arpeggiator and ratchets take it in their own plans                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| S10 | Tap tempo's buttons      | Groove: OK while TEMPO is held on every screen and OK with the cursor on the Timing page's Tempo. The press of OK counts. A picker, a question or the NOTE panel takes OK as before, and TEMPO's press is dropped while one is open (Workflow B). OK on an item and its encoder's push are one action (`use_item`), so pushing encoder 1 under TEMPO or on the Timing page taps too                                                                                                                                                                                                                                                                           |
| S11 | Tap tempo's count        | Groove: the samples of the last 4 taps, one count for both ways; letting go of TEMPO keeps it. A tap more than 96,000 samples (2 s) after the one before starts it again. From the second tap the tempo is set to `round_half_up(28,800,000 × (taps − 1) / span)` tenths of a BPM, times 10 in hundredths, within 3,000 and 30,000, where `span` is the samples from the first counted tap to the last, at least 1. It goes through `set` as a turn of TEMPO does, so playing it retimes both parts and minds a waiting switch, and the cursor goes to Tempo where the screen shows the Timing page                                                           |
| S12 | The metronome            | Workflow A and the code: pressing OK marks the held TEMPO as used (`Buttons::press`), so its release is long and the metronome stays as it was                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| S13 | Working memory           | Each track gains one value, each sequencer track a `Swing`, the control part a count of 4 taps. No raise is expected; if the compile-time check asks, raise by what it asks rounded up to 4 KB and name it in the report                                                                                                                                                                                                                                                                                                                                                                                                                                      |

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
- At 50%, every task leaves playback, recording, erasing and the screens exactly as they are, but
  for the Timing page and the timing strip, which gain Swing: existing tests keep their assertions,
  changing only how they spell `snap`'s grid (`Swing { grid, percent: 50 }`), the strip's third cell
  and the Timing page's index of Quantize (2 becomes 3).
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only in Task 7, with `-- --test-threads=1`. A run stopped for low memory is simply run again.

## Review Focus

- **SWING or GRID turned while playing,** down from 75% while a swung note waits, and just after a
  tempo change: no note starts twice, none is lost and `Run::sample` never gets a tick before its
  run's. Task 4.
- **Edits while a swung note waits** (a tree sent mid-pass, an erase let go): the note is neither
  dropped nor doubled, and an erase removes exactly what went silent. Tasks 4 and 5.
- **Bars that do not split into whole pairs** (1/4 in 7/8, 1/2 in 3/4, 1/1 in 4/4) and notes ending
  in a later bar or over the loop point: no note leaves its bar, starts after the note that follows
  it or ends before it starts. Tasks 3 and 4.
- **Recording at 75% near a pair's end and the bar's end,** quantize on and off: the bar's end snaps
  to the next bar's start, a hit plays back where it was played and nothing plays twice. Task 5.
- **Tap tempo at the edges:** a pause over 2 s, a fifth tap, taps faster than 300 BPM, taps while
  playing and OK under TEMPO on STEP entering no note and opening no panel. Task 6.

## Not in this plan

- Note repeat and the arpeggiator taking the track's swing (plan 4); a ratchet swung by its first
  hit (plan 5); the worst case scene (plans 4 and 5).
- Look's pictures: none is redrawn; the gallery shows the core's frames beside the old pictures.

## Shared interfaces

```rust
// src/swing.rs (new)
/// A track's swing: SWING `percent` on its grid of `grid` ticks (S3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swing {
    pub grid: u32,
    pub percent: u8,
}
impl Swing {
    /// A new track's: 1/16 at 50%.
    pub const NEW: Self;
    /// Where a note at `place` of a bar of `bar` ticks is heard, `place` at most `bar` (S3).
    pub fn swung(self, place: u32, bar: u32) -> u32;
    /// The first place of the bar heard at `at` or later, `at` at most `bar`.
    pub fn straight(self, at: u32, bar: u32) -> u32;
}

// src/param/mod.rs
/// A track's swing (S1): ParamId(203), Scope::Track, a count from 50 to 75, default 50.
pub const SWING: Entry;

// src/project/track.rs
impl Track {
    /// GRID and SWING.
    pub fn swing(&self) -> Swing;
}

// src/sequencer.rs
impl Sequencer {
    pub fn swing(&self, track: u8) -> Swing;
    /// Track `track` swings by `swing` from now on (S6).
    pub fn set_swing(&mut self, track: u8, swing: Swing);
    /// `tick` as heard with `swing`: its bar's start plus `swing.swung` of its place.
    pub fn swung_tick(&self, tick: u64, swing: Swing) -> u64;
    /// The first straight tick heard at `tick` or later: its bar's start plus `swing.straight`.
    pub fn straight_tick(&self, tick: u64, swing: Swing) -> u64;
    /// The grid position nearest `tick` as heard, returned as heard (S7). Was `grid: u32`.
    pub fn snap(&self, tick: u64, swing: Swing) -> u64;
}

// Control (src/control/*.rs)
fn swing(&self) -> Swing;                         // the current track's
taps: [u64; 4], tapped: u8                        // the last taps' samples, the latest last
fn tap_tempo(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>);
```

## File structure

- `src/swing.rs` (new): `Swing`. `src/lib.rs`: `pub mod swing;`.
- `src/param/mod.rs`: `SWING`, `ENTRIES`, the percent of a count in `format`.
- `src/project/track.rs`: `Track::swing`. `src/project/file.rs`: its tests.
- `src/sequencer.rs`: each track's `Swing`, swung starts and ends, seeking, `snap`, `swung_tick`,
  `straight_tick`. `src/audio/mod.rs`: GRID and SWING reach the sequencer.
- `src/control/pages.rs`: Timing's Swing. `src/control/mod.rs`: `set_on`, `swing`, OK under TEMPO,
  `use_item` on Tempo. `src/control/open.rs`: `Part::Track`. `src/control/transport.rs`:
  `tap_tempo`. `src/control/record.rs`, `src/control/erase.rs`: keys through `straight`.
- Tests: `src/swing.rs`, `src/sequencer.rs`, `src/audio/mod.rs`, `src/param/mod.rs`,
  `src/control/tests/timing.rs`, `record.rs`, `erase.rs`, `opening.rs`, `src/project/file.rs`.
- `scenes/swing.scene` (new) and re-blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`; `.changeset/groovebox-swing-and-tap-tempo.md`.
- Specs: Groove, Workflow B, Look, Project model.

---

### Task 1: The specs record swing and tap tempo

**Files:**

- Modify: `docs/superpowers/specs/2026-12-13-groovebox-groove-design.md`,
  `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`.

- [ ] **Step 1: Groove**

  "Swing" gains two bullets after "Notes off the grid":

  - "**A note's end follows the swing too (owner's choice, 2026-12-16):** notes that touched still
    touch, so a mono sound gets no legato or glide that was not entered. A late note plays a little
    shorter and the one before it a little longer."
  - "**A pair the bar's end cuts short still swings (owner's choice, 2026-12-16):** its second step
    moves the same share of its shorter room, so at 75% beat 3 of 1/2 in 3/4 moves half of the way
    to the bar's end. A step the bar holds without its pair stays. No note leaves its bar."

  "Recording with swing on" gains: "A note's length is measured with swing taken out." A new bullet:
  "**Turning SWING or GRID while playing** takes hold at once: a note not yet started plays at its
  new time, or at once if that has passed."

- [ ] **Step 2: Workflow B**

  - "Later" loses Swing. "The grid": "later, the rate of note repeat and the arpeggiator, and what
    swing works on" becomes "what its track's swing works on and later the rate of note repeat and
    the arpeggiator".
  - "Tempo" gains tap tempo with S11's rules; "The TEMPO button": "in version 1 SWING is empty"
    becomes "SWING shows the current track's swing (Groove)", a bullet "**Held, with OK tapped in
    time,** sets the tempo (Groove's tap tempo); the taps leave the metronome as it was", and
    "Rejected" loses "Tap tempo".
  - "Bindings": TEMPO's row gains "held, OK taps the tempo"; OK's row gains "on the Timing page's
    Tempo, tap the tempo".
  - "Assumptions about other specs": "swing, later, is applied at playback" becomes "swing is
    applied at playback, each track's on its grid"; "SWING and QUANTIZE with the project and GRID
    with each track" becomes "QUANTIZE with the project and GRID and SWING with each track".

- [ ] **Step 3: Look and the Project model**

  - Look: the Timing page holds "Tempo on encoder 1, Grid on 2, Swing on 3 and Quantize on 4", and
    the timing strip's cells are Tempo, Grid, Swing and Quantize; the sentences about the empty
    third cell go.
  - Project model: "the tempo, time signature, SWING and QUANTIZE" loses SWING; "SWING joins the
    list with its feature" becomes "and each track's SWING beside its GRID (Groove)".

- [ ] **Step 4: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the four specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox swing and tap tempo decisions in the specs"`

---

### Task 2: SWING on each track

**Files:**

- Modify: `src/param/mod.rs`, `src/control/pages.rs`, `src/project/track.rs` (the `values` comment),
  `src/project/file.rs` (its tests), `src/control/tests/timing.rs`.

**Interfaces:**

- Produces: `SWING`.

- [ ] **Step 1: Write the failing tests**

  In `param/mod.rs`: `swing_is_a_track_count_from_50_to_75_shown_in_percent`:
  `(SWING.id, SWING.scope, SWING.default) == (ParamId(203), Scope::Track, 50)`,
  `text(&SWING, 66) == "66%"`, `moved(&SWING, 50, 1, false) == 51`,
  `moved(&SWING, 50, 1, true) == 51`, `moved(&SWING, 74, 3, false) == 75`,
  `moved(&SWING, 51, -5, false) == 50`.

  In `control/tests/timing.rs`, a `SWING_50` cell (encoder 3, "Swing", "50%", `Bar::Fill(0, 25)`)
  becomes `timing_cells`' third cell, and every Timing page cursor on Quantize moves from 2 to 3.
  New:

  - `the_timing_page_holds_swing_on_encoder_3`: MENU + 9 shows Tempo, Grid, Swing "50%" and
    Quantize, the strip as `timing_cells`; down twice puts the cursor on Swing.
  - `swing_belongs_to_the_current_track_and_is_sent_as_a_track_value`: T2, TEMPO held, encoder 3
    +16: `tracks[1].value(SWING.id) == 66`, the sent
    `SetParam { target: Track(1), id: SWING.id, value: 66 }`, the strip's third cell "66%" with
    `Bar::Fill(16, 25)`; T1 then shows "50%".

  In `project/file.rs`: `a_project_with_every_saved_field_changed_comes_back_whole` also sets
  `tracks[1]` SWING to 70; the test of a `TRAK` with only TRACK_LEVEL and MUTE also asserts
  `tracks[2].value(SWING.id) == 50`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- swing timing`. Expected: FAIL (no `SWING`).

- [ ] **Step 3: Implement**

  `SWING` as S1, listed in `ENTRIES` after GRID. `format` shows a count in percent as `"{value}%"`.
  `TIMING` gains `item(SWING, Some(2))` between Grid and Quantize, its doc comment updated. The
  track's `values` comment names SWING.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Give each groovebox track a swing"`

---

### Task 3: The swing's timing

**Files:**

- Create: `src/swing.rs`. Modify: `src/lib.rs`.

**Interfaces:**

- Produces: `Swing`, `Swing::NEW`, `Swing::swung`, `Swing::straight`.

- [ ] **Step 1: Write the failing tests**

  In `swing.rs`, with `const BAR: u32 = 7_680` and `fn at(grid: u32, percent: u8) -> Swing`:

  - `fifty_percent_and_triplets_play_straight`: `at(480, 50).swung(240, BAR) == 240`,
    `at(320, 75).swung(320, BAR) == 320`, `at(80, 75).swung(80, BAR) == 80`.
  - `every_second_grid_step_comes_late`: `at(480, 75)`: 0 → 0, 480 → 720, 960 → 960;
    `at(480, 66).swung(480, BAR) == 633`; `at(480, 51).swung(480, BAR) == 489`.
  - `places_between_move_in_proportion`: `at(480, 75)`: 240 → 360, 720 → 840, 7_440 → 7_560.
  - `a_pair_the_bar_cuts_short_swings_its_shorter_room` (answer 2): `at(3_840, 75)` in a bar of
    5,760 (3/4): 3,840 → 4,800, 1,920 → 2,400, 4,800 → 5,280, 5,760 → 5,760; `at(1_920, 75)` in
    6,720 (7/8): 5,760 → 6,240.
  - `a_step_without_its_pair_stays`: `at(960, 75)` in 6,720: 6,000 → 6,000 and 1,440 → 1,680;
    `at(7_680, 75).swung(3_840, BAR) == 3_840`.
  - `straight_is_the_first_place_heard_at_or_after`: `at(480, 75)`: 720 → 480, 721 → 482, 360 → 240,
    302 → 202, 0 → 0, 7,680 → 7,680; `at(3_840, 75).straight(4_800, 5_760) == 3_840`.
  - `swing_never_goes_down_or_leaves_its_bar`: for every grid of `GRIDS`, percents 51, 66 and 75 and
    bars 2,880, 5,760, 6,720 and 7,680: every place `p` below the bar has `swung(p) <= swung(p + 1)`
    and `swung(p) < bar`, `swung(bar) == bar`; every `a` up to the bar has `swung(straight(a)) >= a`
    and `straight(a) == 0 || swung(straight(a) - 1) < a`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- swing::tests`. Expected: FAIL (no module).

- [ ] **Step 3: Implement `Swing` in `src/swing.rs`**

  `NEW` is `{ grid: GRID.default as u32, percent: SWING.default as u8 }`. `swung` follows S3, with
  `s` the pair's start, `m = s + grid`, `e` the pair's end and `r = e − m`, each side one integer
  division rounded down: up to `m`, `s + (p − s) × (100 × grid + r × (2S − 100)) / (100 × grid)`;
  after it, `m + (r × (2S − 100) + (p − m) × (200 − 2S)) / 100`. Both give the same at `m`, and the
  second gives `e` at `e`. `straight` is a binary search of the bar's places for the first whose
  `swung` is `at` or more, since `swung` never goes down.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox swing's timing"`

---

### Task 4: Both sequencers swing

**Files:**

- Modify: `src/sequencer.rs`, `src/audio/mod.rs`, `src/project/track.rs`, `src/control/mod.rs`
  (`set_on`), `src/control/open.rs` (`Part::Track`), `src/control/tests/opening.rs`,
  `src/control/tests/timing.rs`.

**Interfaces:**

- Consumes: `Swing` (Task 3), `SWING` (Task 2).
- Produces: `Track::swing`, `Sequencer::swing`, `Sequencer::set_swing`, `Sequencer::swung_tick`.

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`, with `const SWUNG: Swing = Swing { grid: 480, percent: 75 }` set on track 0
  right after the rig is made (12.5 samples a tick):

  - `a_swung_note_starts_late_and_ends_where_the_next_starts`: `step(0)`, `step(1)`, `step(2)`:
    `heard(8_999) == [Start(0, 0)]`, `heard(9_000) == [End(9_000), Start(0, 480)]`,
    `heard(12_000) == [End(12_000), Start(0, 960)]`.
  - `a_swung_note_over_the_loop_point_ends_at_its_swung_end`: one note at place 7,200, 960 long: it
    starts at sample 93,000 (tick 7,440) and ends at 105,000 (tick 7,680 + 720).
  - `a_swung_note_ends_at_least_a_tick_after_its_start`: a note at place 720, 1 long: it starts at
    10,500 (tick 840) and ends at 10,512.
  - `a_tree_sent_while_a_swung_note_waits_still_starts_it`: `step(0)`, `step(1)`; `heard(7_000)`;
    track 0 switched to `step(0)`, `step(1)`, `step(3)`: `heard(9_000)` holds `Start(0, 480)` once.
  - `a_swing_turned_down_starts_the_waiting_note_at_once`: `step(0)`, `step(1)`; `heard(7_000)`;
    `retime(retimed(7_000, 15_000))`; `set_swing(0, Swing { percent: 50, ..SWUNG })`: `heard(7_100)`
    holds `Start(0, 480)` and nothing panics.
  - `a_swing_turned_up_starts_no_note_twice`: `step(0)`, `step(1)` at `Swing::NEW`; `heard(6_500)`;
    `set_swing(0, SWUNG)`: `heard(12_000)` holds no `Start(0, 480)`.

  In `audio/mod.rs`: `a_track_plays_late_by_its_swing`: SWING 75 sent to track 0, then PLAY and a
  version of `step(1)`: silent through sample 9,024 and sounding in the chunk after. With GRID 320
  sent too, it sounds from 6,016.

  In `control/tests/timing.rs`: `swing_belongs_to_the_current_track_…` also asserts
  `rig.control.player.swing(1) == Swing { grid: 480, percent: 66 }`. In `opening.rs`:
  `the_control_parts_own_sequencer_swings_as_the_opened_project`, as the mute test, with T1 at 1/8
  and 70%: `rig.control.player.swing(0) == Swing { grid: 960, percent: 70 }`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- swung swing`. Expected: FAIL (no `set_swing`).

- [ ] **Step 3: Implement**

  The sequencer's `Track` holds a `Swing`, `Swing::NEW` in `new`. `find_next` gives the note's heard
  tick: its bar's start plus `swing.swung(note.place, bar_ticks)`; `seek` takes
  `Key::at(bar, swing.straight(place, bar_ticks))` (S5). A start's `Sounding::end` is the run of its
  start's sample of `swung_tick(straight start + length)`, at least its tick + 1 (S4). `set_swing`
  stores the swing and, while the track waits on a note, gives it its new tick, never below `due`
  (S6). `swung_tick` finds the tick's bar as `snap` does, by the meter that holds it, through a
  private helper both use; a tick whose bar would start before tick 0 stays as it is.

  The audio part's `SetParam` of a track's GRID or SWING calls `set_swing` with that field changed.
  `Track::swing` reads GRID and SWING. `set_on` tells `self.player` a track's GRID or SWING, as it
  does MUTE, and so does `Part::Track`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Swing each groovebox track as the pattern plays"`

---

### Task 5: Recording and erasing with swing

**Files:**

- Modify: `src/sequencer.rs`, `src/control/mod.rs` (`swing`), `src/control/record.rs`,
  `src/control/erase.rs`, `src/control/tests/record.rs`, `src/control/tests/erase.rs`.

**Interfaces:**

- Consumes: `Sequencer::swung_tick` (Task 4).
- Produces: `Sequencer::straight_tick`, `Sequencer::snap(tick, swing)`, `Control::swing`.

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`: the `snap` tests pass `Swing { grid, percent: 50 }`. New:
  `snap_goes_to_the_nearest_grid_position_as_heard`: with `SWUNG` on 1 bar of 4/4, 300 → 0, 830 →
  720, 360 → 720, 7,600 → 7,680. `straight_tick_undoes_swung_tick`: on `FOUR_BARS`,
  `swung_tick(8_160, SWUNG) == 8_400` and `straight_tick(8_401, SWUNG) == 8_162`.

  In `control/tests/record.rs`, T4 at SWING 75 (`tracks[3].set`):

  - `quantize_snaps_to_the_grid_as_heard_with_swing`: a hit at sample 3,750 (tick 300) let go at
    3,850: `played(0, 6, synth)`; in a fresh rig a hit at 10,375 (tick 830) let go at 10,475:
    `played(480, 16, synth)`.
  - `quantize_off_stores_a_hit_where_swing_puts_it`: QUANTIZE off, a hit at 9,000 (tick 720) let go
    at 12,000 (tick 960): `played(480, 480, synth)`.
  - `a_note_snapped_forward_to_a_swung_place_is_not_played_again`: a hit at 7,500 (tick 600) let go
    at 7,600: `played(480, 6, synth)` and `moments == [(3, 9_001)]`.

  In `control/tests/erase.rs`: `an_erase_while_a_swung_note_waits_removes_it`: T1 at GRID 960 and
  SWING 75 in both the track and `rig.control.player`, `beats` playing; CANCEL and Syn 2's pad at
  sample 13,000 (tick 1,040, past beat 2's straight 960 but before it is heard at 1,440), let go at
  20,000: `on(&rig, 0)` lacks Syn 2's note at 960 and keeps the one at 2,880.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- swing snap`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `snap(tick, swing)`: as today, the candidates heard: the last grid position heard at `tick` or
  before and the next, at most the next bar's start; the nearer, the later at exactly half; it
  returns the heard tick (S7). `straight_tick` finds its bar through Task 4's helper.
  `Control::swing` is `self.track().swing()`.

  `take`: `start` is `snap(tick, self.swing())` with QUANTIZE on, else `tick`; its stored
  `(bar, place)` is `place(straight_tick(start, swing))`; `due` is the sample of
  `swung_tick(stored).max(tick)`. `keep`'s length is `straight_tick(end) − straight_tick(take.tick)`
  with the note's track's swing. `erase.rs`' `due` and `silenced` make their keys from
  `place(straight_tick(tick, self.swing()))` (S8).

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Record and erase groovebox notes with swing taken out"`

---

### Task 6: Tap tempo

**Files:**

- Modify: `src/control/mod.rs` (the OK arm, `use_item`, the `taps` fields),
  `src/control/transport.rs`, `src/control/tests/timing.rs`.

**Interfaces:**

- Produces: `Control::tap_tempo`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/timing.rs`, with TEMPO pressed at 100 and held unless said:

  - `tapping_ok_under_tempo_sets_the_tempo_from_the_second_tap`: OK at 1,000: tempo 12,000, nothing
    sent; OK at 20,200 (0.4 s on): tempo 15,000, `sent == [message(0, 20_200, set_tempo(15_000))]`,
    the strip shows "150.0".
  - `the_tempo_follows_the_last_4_taps`: OK at 1,000, 24,040, 47,080 and 70,120: 12,500; OK at
    90,120: 13,080.
  - `a_pause_over_2_seconds_starts_the_count_again`: OK at 1,000 and 20,200: 15,000; at 116,201:
    still 15,000; at 140,201: 12,000. Fresh, OK at 1,000 and 97,000: 3,000.
  - `tapped_tempos_stay_within_30_and_300_bpm`: OK at 1,000 and 5,800: 30,000.
  - `tapping_under_tempo_enters_no_note_and_leaves_the_metronome`: on STEP with the selected pad's
    synth, OK at 1,000 and 13,000, TEMPO let go at 14,000, a short press: tempo 24,000, no version
    sent, no NOTE panel, METRONOME 0.
  - `ok_on_the_timing_pages_tempo_taps_it`: MENU + 9, OK at 1,000 and 20,200 without TEMPO: 15,000.
    `a_tap_under_tempo_puts_the_timing_pages_cursor_on_tempo`: MENU + 9, down three times, TEMPO
    held, OK twice: the cursor on item 0.
  - `a_tapped_tempo_while_playing_goes_on_from_the_next_tick`: as
    `a_tempo_change_while_playing_goes_on_from_the_next_tick`, the change by two taps.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- timing::`. Expected: FAIL.

- [ ] **Step 3: Implement `tap_tempo` in `src/control/transport.rs`**

  S11, with `TAP_PAUSE: u64 = 96_000`. OK's arm
  `Button::Ok if self.buttons.first_held(&[Button::Tempo]).is_some()` comes after the picker,
  question, panel and MENU or PAGE arms and before the screens' OK arms. `use_item` on Tempo taps.
  After the tempo is set, the cursor goes where a turn of encoder 1 under TEMPO puts it.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Tap the groovebox tempo with OK"`

---

### Task 7: The scene, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/swing.scene`,
  `.changeset/groovebox-swing-and-tap-tempo.md`.
- Modify: blessed `.fingerprints` and frames; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scene**

  `swing.scene`, on the factory project: a hit of T1's pad 3 selects Hat; taps of steps 1 to 8 enter
  eight sixteenths. TEMPO held, encoder 3 +16 (66%). Frame: STEP with Swing 66% in the timing strip.
  TEMPO let go; PLAY for two bars, STOP. TEMPO held, OK four times 19,200 samples apart (150.0).
  Frame: the strip at 150.0. TEMPO let go; PLAY for a bar, STOP. The audio fingerprint holds the
  shuffle at both tempos.

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: the
  `storage` lines of the scenes that save (each `TRAK` one pair longer), the frames that show the
  Timing page or the timing strip (Swing in the third cell), the new scene's fingerprints. Stop and
  report any other frame or audio change. Restore byte-only PNG re-encodes as in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts` gains the scene's frames, "STEP with Swing in the timing strip" and "The timing strip
  after tapping 150 BPM". `gallery.test.ts` lists `swing/`. Run, from `apps/groovebox`:
  `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Each groovebox track now has its own SWING, from 50% to 75%, which plays every second step of its
grid late, and holding TEMPO while tapping OK in time sets the tempo.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox swing scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: SWING turned on hats while playing at 1/16 and 1/8,
  a mono bass of touching sixteenths at 75%, recording with swing on and quantize on and off, and
  tapping the tempo while stopped and playing. What the owner changes is built, re-blessed as in
  Step 2 and committed; nothing changed: no commit.
