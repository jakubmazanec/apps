# Groovebox Randomization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`)
> syntax for tracking.

Plan 6 of 6 for Milestone 6 ("Groove"), written against `7474446e`.

**Goal:** Each sound gets a Random page with Velocity, Timing, Pitch and Length: how far its pattern
notes may stray from their stored values, differently every time through and the same on every
replay.

**Architecture:** The amounts are four ordinary sound values, so pages, saving, copying and messages
carry them as they are. Both parts' sequencers change a note as it starts, from seeds, reading the
amounts through a function the caller passes to `advance`. A note that TIMING moves waits in a small
table: an early one is found by a second walk over the track that looks half a grid step ahead, a
late one goes in when the music passes its place. The first walk stays as it is.

**Tech Stack:** Rust 1.99.1 (`no_std` core), TypeScript and Vitest for the gallery. No new
dependency.

**Spec:** [Groove](../specs/2026-12-13-groovebox-groove-design.md): "Randomization", "Step extras",
"Testing", "Changes to other specs".

## Your answers

| Point          | Answer (2026-12-23)                                                                                                                                                                                        |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Chords         | Each note of a chord gets its own change of velocity, timing and length. PITCH moves the whole chord by the same number of scale notes. A chord is the notes of one sound on one track that start together |
| Working memory | Raised by 65,536 to 2,293,760. The device then takes about 2,265,900 (a scratch copy with everything built in), which leaves about 27,900                                                                  |

Teenage Engineering's guides (read 2026-12-23) do not say how the OP-XY's and OP-Z's random treats a
chord, and the EP-133 has no random.

## My calls, for you to check

- **The first note after PLAY, a jump, a pattern switch or a change of length or signature is never
  early.** It sounds on time or late. When the pattern loops, its first note can be early.
- **Every change within an amount is equally likely.** Timing 20% is as often 20% late as 3% late.
- **Pitch counts scale notes from the note itself.** A note outside the scale goes to a scale note
  when it moves and stays where it is when it does not. At the lowest and highest MIDI notes it
  stops at the last scale note.
- **Pads light for what you hear:** at the moment the note sounds and, in KEYS mode, on the pitch it
  plays. A pitch no pad plays lights none.
- **CANCEL + pad silences a sound's notes when they would sound and removes them by their place.**
  So an early note whose place comes just after you let go can be silent once and stay in the
  pattern.
- **An amount turned while playing** counts for notes that have not been moved yet. A note already
  waiting to sound late still does after a pattern switch. STOP and a jump drop it.
- **At most 128 notes are off their place at one moment.** Any more play on their place.

## Settled rules

Code comments may name these as "Random S1" and so on.

- **S1, the values.** In `ENTRIES` after `PITCH_DECAY`, all counted, from 0, default 0:

  | Entry             | ID   | Name     | Highest | Unit    |
  | ----------------- | ---- | -------- | ------- | ------- |
  | `RANDOM_VELOCITY` | 1040 | Velocity | 127     | none    |
  | `RANDOM_TIMING`   | 1041 | Timing   | 50      | percent |
  | `RANDOM_PITCH`    | 1042 | Pitch    | 12      | none    |
  | `RANDOM_LENGTH`   | 1043 | Length   | 100     | percent |

  The format stays version 2: values are saved as pairs and a missing one opens at its default.

- **S2, the draws.** `draw(times, track, note, pitch)` is the seed CONDITION's chance uses today,
  `seed(seed(times ^ ((bar << 15) + place)) ^ sound × 128 ^ pitch ^ track << 29)`, so chances come
  out as before. A note's own draw takes its pitch, its chord's takes 0. The changes use
  `seed(own + 1)` for velocity, `seed(own + 2)` for timing, `seed(chord + 3)` for pitch and
  `seed(own + 4)` for length, with wrapping additions.
- **S3, the changes.** Velocity: added, kept within 1 to 127. Pitch: that many scale notes. Length:
  that many percent of the length, at least 1 tick. Timing: up to `grid × percent / 100` ticks
  either way, added after swing. The end moves with the start:
  `swung(place + changed length) + the ticks moved`, a tick after the start at the least. Hits,
  their SHAPE and CONDITION work on the changed note, so all hits share one change.
- **S4, what stays stored.** Erases match the stored pitch, for later hits too. STEP, ROLL, the step
  lights and recording never see a change.

## Global Constraints

- Never add anything about Claude, Claude Code or Anthropic to commits or repo files. Commit with
  exactly the message the task gives. Do not push, merge or open a PR.
- Never remove comments; reword those that describe what changed. Comment only the why, in one line;
  a known limit gets `shortcut: <the limit>, <when to upgrade>`.
- Inline variables and functions used only once. YAGNI, DRY, a small diff.
- Prose: no em-dashes, no Oxford commas, plain words. Shell: `&>/dev/null`.
- No dependency changes: no `npm install`, no regenerated lockfile.
- The core is `no_std`, never allocates and stays within `working_memory` (`device.rs` checks it at
  compile time; if that fails after Task 2's raise, stop and report the size).
- With every amount at 0, playing, recording, editing and all sound stay exactly as they are:
  existing sequencer and audio tests keep their assertions.
- Do not bless any scene and do not run the full drift test before Task 6.
- `src/` means `packages/groovebox-core/crates/groovebox-core/src/`. Run cargo from
  `packages/groovebox-core`: focused tests while iterating
  (`cargo test -p groovebox-core --lib -- <filter>`), then the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit of code. A run
  stopped for low memory is simply run again.

## Review Focus

- **Editing, or turning SWING, GRID or Timing, while notes wait to sound early or late:** every note
  sounds exactly once a pass. Task 4.
- **A pattern shorter than Timing's reach** (one bar of 3/8 at GRID 1/1): each note once a pass, no
  panic. Task 4.
- **Deleting a sound while one of its notes waits to sound late:** it plays nothing, no panic.
  Task 4.
- **Opening a project in another key:** Pitch stays in the opened project's scale. Task 3.
- **Notes at the edges** (velocity 1, 1 tick long, the lowest and highest pitch): changed values
  stay valid. Task 3.

## Not in this plan

- Random amounts in a cell's context menu, which the context menu design left out.
- Redrawing Look's pictures.

---

### Task 1: The specs

**Files:** in `docs/superpowers/specs/`: `2026-12-13-groovebox-groove-design.md`,
`2026-11-03-groovebox-workflow-a-design.md`, `2026-11-03-groovebox-sound-design.md`,
`2026-11-05-groovebox-workflow-b-design.md`, `2026-11-06-groovebox-project-model-design.md`,
`2026-11-07-groovebox-look-design.md`.

- [ ] **Step 1: Groove, "Randomization":** after the approved proposals, the chord answer as
      **(owner's choice, 2026-12-23)** and the seven calls above as "My calls". Under "What else
      changes", working memory: "Raised by 65,536 to 2,293,760 for randomization (owner's choice,
      2026-12-23)".
- [ ] **Step 2: The pages.** Workflow A's table of SOUND's pages gains `8 | random`. Sound's
      "Starting pages" gains "random: velocity, timing, pitch, length; all four on the encoders
      (Groove)" after pitch. Look's "the seven pages Workflow A lists" becomes eight, with Random
      after Pitch.
- [ ] **Step 3: The rest.** Project model: a sound's parameters include its four random amounts
      (Groove). Workflow B's "Later" list loses "Scales and chords", "Note repeat and an
      arpeggiator" and "Randomization", which Groove built.
- [ ] **Step 4: Commit** this plan and the specs:
      `git commit -m "Record the groovebox randomization decisions in the specs"`

---

### Task 2: The amounts and the Random page

**Files:** modify `packages/groovebox-core/budget.toml`, `src/param/chain.rs`, `src/param/mod.rs`,
`src/control/pages.rs`; tests in those files and in `src/control/tests/sound.rs`, `pool.rs` and
`opening.rs`.

**Interfaces, produced:** `param::{RANDOM_VELOCITY, RANDOM_TIMING, RANDOM_PITCH, RANDOM_LENGTH}`
(S1). SOUND's page 8, "Random", holds them on encoders 1 to 4 in that order, for synth and sample
sounds.

- [ ] **Step 1: Write the failing tests**
  - `control/tests/sound.rs`: `sound_has_seven_pages_while_the_pad_has_a_synth` becomes
    `sound_has_eight_pages_while_the_pad_has_a_synth`, with "Random" after "Pitch" and tiles 1 to 7
    existing. The test that lists each page's items gains Random with "Velocity", "Timing", "Pitch"
    and "Length".
  - `control/tests/sound.rs`: `the_random_page_sets_the_selected_sounds_amounts`: on a synth's
    Random page the values read "0", "0%", "0" and "0%". Encoders 1 to 4 turned by 127, 60, 20 and
    120 clicks give 127, "50%", 12 and "100%", each sent as a `SetParam` for the sound.
  - `control/pages.rs`: `fx_has_its_chain_and_six_slot_pages`: `pages(Screen::Fx, …)` has 7 pages.
  - `param/mod.rs`: the test that counts the entries expects 46 sound entries and its name says so.
- [ ] **Step 2: Run them to see them fail:**
      `cargo test -p groovebox-core --lib -- param:: control::pages control::tests::sound`
- [ ] **Step 3: Implement**
  - `working_memory = 2_293_760`, with the comment line "Raised by 65,536 on 2026-12-23 for
    randomization (owner's choice)." under the earlier raise's.
  - The entries with `..COUNT_SOUND`; a page `RANDOM` in `pages.rs`, last in `sound_pages`.
  - `MOST_PAGES` becomes 8 and its comment names SOUND. FX's pages took their count from it and
    index the slots by page, so FX counts 7 and page 7 must not read a seventh slot.
  - `opening.rs`, `the_sending_waits_for_room`: 152 sounds in place of 156. A sound's messages need
    room for 4 more, so two steps now send fewer sounds.
  - `pool.rs`: the comment "all seven of SOUND's pages" and the lights it checks.
- [ ] **Step 4: Run the full core lib suite and clippy.** Expected: PASS, no warnings.
- [ ] **Step 5: Commit:** `git commit -m "Add the groovebox Random page of a sound"`

---

### Task 3: Velocity, pitch and length stray

**Files:** create `src/random.rs` (`pub mod random;` in `src/lib.rs`); modify `src/keys.rs`,
`src/sequencer.rs`, `src/audio/mod.rs`, `src/audio/sounds.rs`, `src/control/mod.rs`,
`src/control/open.rs`; tests in those files, `src/control/tests/random.rs` (new, with `mod random;`
in `src/control/tests.rs`), `opening.rs` and `copy.rs`.

**Interfaces, produced:**

```rust
// src/keys.rs
/// `pitch` moved by `notes` notes of the scale up or down, counted from it, stopping at the last
/// scale note within 0 to 127.
pub fn in_scale(pitch: u8, notes: i32, key: u8, scale: u8) -> u8;

// src/random.rs
/// How far a sound's pattern notes may stray (S1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amounts { pub velocity: u8, pub timing: u8, pub pitch: u8, pub length: u8 }
impl Amounts {
    pub const NONE: Self;                                   // all 0
    pub fn of(values: &[i32; SOUND_VALUES]) -> Self;
}
/// A whole number from −`amount` to `amount`, each as likely: `draw % (2 × amount + 1) − amount`.
fn stray(draw: u32, amount: u32) -> i32;
/// `note` with its velocity, pitch and length changed (S2, S3), from its own draw and its chord's.
pub fn strayed(note: Note, amounts: Amounts, own: u32, chord: u32, key: u8, scale: u8) -> Note;

// src/sequencer.rs
pub fn advance(&mut self, until: u64, notes: &NoteReader<'_>,
    amounts: impl Fn(SoundNumber) -> Amounts, out: impl FnMut(Event));
pub fn set_key(&mut self, key: u8);
pub fn set_scale(&mut self, scale: u8);
/// A pattern note as it comes due: its place's straight tick, the tick it starts at as heard and
/// its time through.
struct Placed { track: u8, straight: u64, tick: u64, times: u32, note: Note }
fn sound(&mut self, run: Run, placed: Placed, amounts: &impl Fn(SoundNumber) -> Amounts,
    out: &mut impl FnMut(Event));

// src/audio/sounds.rs
pub fn amounts(&self, sound: SoundNumber) -> Amounts;       // NONE for a sound it does not hold
```

- [ ] **Step 1: Write the failing tests**
  - `keys.rs`, `a_pitch_moves_by_notes_of_the_scale`: in A minor (9, 2): 57 by +1 is 59, by +2 is
    60, by −1 is 55; 61 (outside) by +1 is 62, by −1 is 60, by 0 is 61. In C Chromatic (0, 0): 60 by
    +5 is 65, 127 by +3 is 127, 0 by −2 is 0. In C Major (0, 1): 125 by +3 is 127.
  - `random.rs`, `a_stray_covers_its_amount_and_no_more`: `stray` of 0, 40 and 41 at 20 is −20, 20
    and −20; every draw at amount 0 gives 0.
  - `random.rs`, `changed_values_stay_valid`: over 1,000 draws at every amount's highest, a note of
    velocity 1 and one of 127, 1 tick long, at pitches 0 and 127: velocity 1 to 127, pitch at most
    127, length at least 1. At `Amounts::NONE` the note comes back as it was.
  - `sequencer.rs`. The rig gains `amounts: Amounts`, `NONE` in `Rig::with`, for every sound.
    - `velocity_strays_both_ways_and_the_same_every_replay`: `step(0)` at velocity 64, Velocity 20,
      200 passes: all within 44 to 84, some below 64, some above. A second rig gives the same list.
    - `a_chord_keeps_its_shape_and_its_notes_differ_in_velocity`: 60, 64 and 67 on `step(4)`,
      Velocity 20, Pitch 12, 20 passes: the pitches are always 4 and 7 above the lowest, which
      changes; velocities differ within some pass. In C Major every pass has one number `n` with
      each pitch at `in_scale(pitch, n, 0, 1)`.
    - `a_ratchets_hits_share_one_change`: `ratchet(1_920, 480, 4, 0)`, Velocity 20, Pitch 12, Length
      50, 20 passes: each pass has 4 ends of one pitch, the gaps between them equal within a sample,
      and the gap differs between passes.
    - `an_erase_names_a_note_by_its_stored_pitch`: `step(4)`, Pitch 12: an erase of pitch 64
      silences none of 20 passes, one of pitch 60 all of 20. The same erase begun between the hits
      of a ratcheted note stops its later hits.
  - `audio/mod.rs`, `the_audio_part_plays_a_sounds_random_amounts_in_the_projects_scale`: four
    passes of one note rendered with Velocity 127, with Pitch 12 and with Length 100 each differ
    from the plain render and repeat bit for bit. With Pitch 12, KEY 9 and SCALE 2 sent change the
    render.
  - `control/tests/random.rs`, `the_player_strays_pitches_in_the_projects_scale`: Syn 1's note in
    step 1, Pitch 12, KEY 9, SCALE 2, 20 passes: every pitch `player.sounding()` shows at a pass's
    start is a note of A minor, and more than one shows up.
  - `control/tests/opening.rs`, `an_opened_project_is_sent_to_the_audio_part`: the source project
    gets key 9 and scale 2; KEY and SCALE are expected after TEMPO.
- [ ] **Step 2: Run them to see them fail:**
      `cargo test -p groovebox-core --lib -- keys:: random:: sequencer:: audio:: control::tests::random control::tests::opening`
- [ ] **Step 3: Implement**
  - Move what `advance` does with a due pattern note, from its `silent` and `plays` checks to its
    hits, into `sound`, which checks the stored note and then plays the changed one. The `shortcut:`
    comment there moves along. `Event::Start` carries the changed note.
  - `Hits` gains `stored: u8`, the stored pitch, which `silent` takes for later hits (S4).
  - Audio part: `SetParam` of KEY and SCALE reach the sequencer, and `advance` gets
    `Sounds::amounts`. Control part: `set_on` gives KEY and SCALE to the player, `advance_player`
    reads the amounts from the pool, `NONE` for a sound it lacks.
  - Opening a project (`Part::Mix`): KEY and SCALE join MASTER_LEVEL and TEMPO in what is sent, and
    the player gets both.
- [ ] **Step 4: Run the full core lib suite and clippy.** Expected: PASS, no warnings.
- [ ] **Step 5: Commit:**
      `git commit -m "Stray groovebox notes in velocity, pitch and length as they play"`

---

### Task 4: Timing strays

**Files:** modify `src/random.rs`, `src/sequencer.rs`; tests there, in `src/audio/mod.rs` and in
`src/control/tests/random.rs`.

**Interfaces:**

- Consumes: `Amounts`, `stray`, `Placed`, `sound`, the rig's `amounts` (Task 3).
- Produces:

```rust
// src/random.rs
/// The ticks TIMING moves a note, negative for early, on a grid of `grid` ticks (S2, S3).
pub fn shift(own: u32, timing: u8, grid: u32) -> i32;

// src/sequencer.rs
struct Walk { cursor: Cursor, pass: u64, next: Option<(u64, Note)> }   // Track's three fields
struct Track { /* tree, swing, after */ walk: Walk, ahead: Walk }
struct Placed { /* Task 3's */ by: i64 }        // the ticks it was moved, 0 on its place
enum Stray { Early, Sounded, Late }
strayed: [Option<(Placed, Stray)>; SOUNDING]    // Sequencer's table of notes off their place
```

- [ ] **Step 1: Write the failing tests** in `sequencer.rs`, on the 1-bar rig (96,000 samples a
      pass, 12.5 a tick), with a rig helper `fn sounded(&mut self, until: u64) -> Vec<(u64, Note)>`
      that advances 32 samples at a time and lists each `Start` with its sample. "Edited" means
      `sequencer.seek(0, sequencer.due, &notes)`, which is what a new version of the track does.
  - `timing_moves_a_note_up_to_its_share_of_a_grid_step`: `step(4)`, Timing 50, 20 passes: one start
    a pass, within −3,000 and +3,031 samples of its place, some more than 1,000 early, some more
    than 1,000 late; each ends 6,000 samples after its start, within 32.
  - `only_a_loop_lets_the_first_note_be_early`: `step(0)`, Timing 50, 20 passes: the first start is
    not before the run's start, some later pass's is before the pass's.
  - `an_edit_neither_repeats_nor_drops_a_note`: all 16 steps, Timing 50, SWING 50 and 75, 10 passes:
    edited every 160 samples, the starts equal those of a rig never edited.
  - `turns_and_edits_play_each_note_once`: steps 0, 4 and 8 at pitches 60, 61 and 62, up to sample
    1,900,000: every 1,600 samples Timing goes through 50, 10, 0, 35 and 50, the swing changes every
    third turn through 1/16 at 75%, 1/16 at 50%, 1/4 at 66% and 1/64T at 50%, then an edit: each
    pitch starts exactly 20 times.
  - `a_switch_is_never_early_and_cuts_no_late_note`: steps 0 and 15 at GRID 1/4, Timing 50. For `n`
    from 1 to 20, a switch to a pattern of `step(0)` at pitch 72 queued 40,000 samples before pass
    `n` ends: each old step starts exactly `n` times and 72 not before the switch.
  - `a_meter_that_comes_late_plays_no_note_twice`: the same steps, the same meter given again 1,000
    samples before pass `n`'s end, for `n` from 1 to 20: `step(0)` starts once a pass.
  - `a_pattern_shorter_than_the_reach_plays_each_note_once`: 1 bar of 3/8, GRID 1/1, `step(0)` and
    `step(5)`, Timing 50, 40 passes of 36,000 samples: up to two passes before the end, each step's
    count is the passes' within 2, and no panic.
  - `a_note_muted_on_its_place_stays_silent`: `step(4)`, Timing 50, 20 passes, muted in each from
    20,000 to 24,100: no start.
  - `stop_and_a_jump_drop_the_notes_that_wait`: `step(4)`, Timing 50: in a pass where 24,000 comes
    with no start, `stop` there gives none by 24,000 + 3,031; a jump to tick 0 there gives none
    before that run's own.
  - `a_full_table_plays_the_rest_on_their_place`: 256 notes on `step(4)` (two sounds, every pitch),
    Timing 50, 5 passes: 256 starts each.
  - Task 3's `a_ratchets_hits_share_one_change` also runs with Timing 50.

  In `audio/mod.rs`, `a_deleted_sounds_waiting_note_plays_nothing`: the sound deleted at each chunk
  start from its note's place to 3,000 samples later, over several passes: no panic, silence after
  the voices' fade.

  In `control/tests/random.rs`, `a_pad_lights_when_its_strayed_note_sounds`: Syn 1's note in step 5,
  Timing 50, the empty pad 2 selected, 20 passes: pad 1 is lit 200 samples before the place in some
  pass and dark 100 samples after it in some other.

- [ ] **Step 2: Run them to see them fail:**
      `cargo test -p groovebox-core --lib -- sequencer:: audio:: control::tests::random`
- [ ] **Step 3: Implement.** This way was tried in a scratch copy on 2026-12-23: the sequencer tests
      above and all the existing ones passed.
  - `find_next` works on a `Walk`, so both walks use it. `seek` and `set_swing` restart the track's
    `ahead`: its `Early` entries go and `ahead` becomes a copy of `walk`. `Sounded` and `Late`
    entries stay. `play` and `stop` empty the table.
  - **Looking ahead,** at the top of each round of `advance`: every track's `ahead` passes the notes
    whose straight tick is less than the first tick not due by `until` plus half the track's grid
    step and less than the tick of a waiting switch or meter. A note with a negative `shift` and no
    `Sounded` entry of its track, straight tick, sound and stored pitch goes in as `Early`, at its
    tick as heard plus the shift, but not before the meter in force's tick, with `by` the ticks it
    really moved.
  - **Starting:** `Early` and `Late` entries compete with the hits and the tracks' next notes by
    sample and track, after hits and before the next note. Ends, beats, meters and switches compare
    with them as they do with a next note. An `Early` one at or past a waiting switch's or meter's
    tick does not compete. A started `Early` entry becomes `Sounded`, silent or not; a `Late` one
    goes.
  - **Passing its place:** where `walk` reaches a note, a matching `Sounded` entry means it only
    passes, and that entry and the track's `Sounded` ones of earlier ticks go. Otherwise, unless
    silent there, a positive `shift` puts it in as `Late` and anything else sounds at once.
  - A full table leaves a note on its place: a `shortcut:` comment, more than `SOUNDING` notes off
    their place at once. `sound` adds `by` to the note's end (S3).
- [ ] **Step 4: Run the full core lib suite and clippy.** Expected: PASS, no warnings.
- [ ] **Step 5: Commit:** `git commit -m "Stray groovebox notes in time, early and late"`

---

### Task 5: The scene, the budget and the changeset

**Files:** create `packages/groovebox-core/scenes/random.scene`,
`.changeset/groovebox-randomization.md`; modify `packages/groovebox-core/scenes/worst-case.scene`
(its header comment).

- [ ] **Step 1: Write `random.scene`,** on the factory project at 120 BPM, with comments as
      `keys.scene` has them:
  - Pad 3 (Hat) hit at 1,600; taps of steps 1 to 16 from 4,800, one every 1,600 samples, released
    after 800. MENU + step 3, then PAGE + step 8. Encoder 1 by 30, 2 by 20 and 4 by 50. Frame
    42,240: SOUND's Random page.
  - T3, pad 3 (Strings), KEYS mode, then PADS/KEYS held with encoder 1 by 9, 2 by 2 and 3 by 1: A
    minor, Triads. Pad 1 played, then taps of steps 1 and 9 enter its chord. Encoder 1 by 20 and 3
    by 4 on the Random page.
  - PLAY at 70,400, STOP at 452,800, before the fifth pass, `end 480000`. The audio fingerprint
    holds four passes.
- [ ] **Step 2: Check the budget.** `node build.js`, then
      `cargo test -p groovebox-drift --test operations`. Expected: PASS at 46,141,999. The scratch
      copy counted 42,290,068, against 41,725,044 at `7474446e`. `worst-case.scene` keeps its
      inputs: with Velocity, Pitch and Length at their highest on every sound it counted 42,279,466,
      and with Timing too 21,410,293, as moved hits leave the busiest batch. Its header comment
      gains the count measured here and that reason. If the test does not pass, stop and report the
      count: raising the budget is your call.
- [ ] **Step 3: Check that nothing else changed.** Write a throwaway
      `crates/groovebox-drift/tests/scratch.rs` that plays every scene with `NativeRunner` and
      writes its `fingerprints` text (copied from `drift.rs`) to `target/scratch/<scene>`. Run it
      here and in a `git worktree` of `7474446e` in the scratch directory, both at once, and compare
      the folders. Expected differences, and no others: every scene's `storage` line, as a sound
      saves four more values; frames that show SOUND's pages under PAGE, which gain the Random tile;
      the new `random`. Stop and report any other. Delete `scratch.rs` and the worktree.
- [ ] **Step 4: Write the changeset,** `minor` for `groovebox` and `groovebox-core`:

  > Each groovebox sound has a Random page: Velocity, Timing, Pitch and Length set how far its
  > pattern notes stray each time through. Pitch stays in the project's scale and moves a chord as
  > one. Notes played live sound as played, and a pattern plays the same whenever it starts over.

- [ ] **Step 5: Commit:** `git commit -m "Add the groovebox randomization scene"`

---

### Task 6: Your look, then the one bless

The bless waited for this plan. It covers the context menu's frames, the worst case and this plan,
and runs once, after your look.

**Files:** `packages/groovebox-core/scenes/` (fingerprints and frames),
`apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: You look,** in the app, when you say to start the dev server:
  - The Random page (SOUND, PAGE + 8) on a synth and on a sample sound; hats with Velocity and
    Timing beside a steady kick; Timing at 50% with SWING and at a coarse GRID; editing steps while
    that plays; Pitch on a chord in a scale and in Chromatic; Length on long notes.
  - The context menu, whose look is still open: OK and SHIFT + OK on a cell on STEP and ROLL and on
    each kind of row, a menu opening on its last line, a held step with − and +.

  Build what you change, then go on.

- [ ] **Step 2: Bless.** `node build.js && node build.js --fallback`, then, in the background as it
      takes about an hour, `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`.
      Expected: PASS. Restore every PNG whose `frame` line did not change. The lines that changed
      are those of Task 5 Step 3 and the ones the context menu plan's Task 4 lists, plus what Step 1
      changed; stop and report any other.
- [ ] **Step 3: The gallery.** `states.ts` gains "SOUND's Random page", `random/frame-42240.png`;
      `gallery.test.ts` lists `random/`. From `apps/groovebox`:
      `npx vitest run tests/gallery.test.ts`,
      `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected:
      PASS. Look at the Random frame and the context menu's frames.
- [ ] **Step 4: Commit:**
      `git commit -m "Bless the groovebox context menu and randomization scenes"`
