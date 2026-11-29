# Groovebox Copying Notes and Regions Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

A follow-up to Milestone 4's plan 4 (erasing, clearing and copying), written against `27c022f9`: the
redesign of copying in the specs. Plan 4 and its follow-ups are built, not pushed.

**Goal:** COPY copies notes, never sounds. A tap copies the selected sound's notes in the cursor's
bar, COPY held with the arrows copies a region of beats on STEP or ROLL, COPY held with pads copies
those sounds' notes when it is let go, and COPY + T1 to T4 still copies a track. SHIFT + COPY pastes
at the cursor: one sound's notes onto the selected sound with their pitches as they were, several
sounds' notes and a track's keeping their sounds, replacing what lies under them.

**Architecture:**

- **The clipboard keeps its tree and gains what was copied of it in two parts:** the time
  (`Clipped`: a tapped bar, a region, or a whole pattern's bars) and the sounds (`Sounds`: one,
  several or all). A paste works from those two alone: where it lands, which notes it replaces,
  where each copied note goes.
- **What COPY decides while held is one field** (`copying`): pads collected, a track copied, or a
  region growing. The first of them decides and the others are ignored until COPY goes up, when pads
  and a region are copied.
- **Several sounds are a set by place in the pool** (`SoundSet`, 1,024 bits): sound numbers are
  never reused, and a region's lanes can reach every sound. A deleted sound's place is taken out, so
  the others keep theirs.
- **The cursor's outline becomes an outline of cells** (`Outline`), which the cursor and a region
  share on STEP and ROLL.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md), the main spec: "Copying", "When
  a button acts", "Bindings", "What the header gains", "Testing".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "Big edits" (the paste),
  "Undo, the clipboard and running out of memory".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header" (copy notices), "STEP" (a
  region being copied), "Shared parts" (the paste question), "Lights" (pads under COPY).
- The commit `27c022f9` shows every changed sentence.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary. Whole patterns (the clipboard's pattern kind) still come with Milestone 5's pattern list.

### The owner's answer

| #   | Point                         | Answer (2026-11-29)                                                                                                                                                                                                      |
| --- | ----------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1   | A region's lanes with no note | Every lane counts: "3 sounds, 4 beats copied" over Kick, Snare and Hat though Snare has no note there, and a paste replaces Snare's notes where it lands too. Two sound lanes are two sounds, never the selected sound's |

### Settled by the specs or the code

| #   | Point                  | Settled                                                                                                                                                                                                                                                                                                                                                                                                              |
| --- | ---------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | A tap                  | At COPY's release, as a tap: the selected sound's notes on the current track that start in the bar of `copy_at`, the cursor as shown at COPY's press, every pitch, on every screen. No sound selected, or none of its notes there: "Nothing to copy"                                                                                                                                                                 |
| S2  | Notices                | In `ACCENT`, the sound's name as the message's `name`: "Kick, bar 2 copied" (bar from 1), "Kick, 6 beats copied", "3 sounds, 6 beats copied", "Kick, 1 beat copied" (one beat, as "1 note"), "Kick copied", "3 sounds copied", "T2 copied"                                                                                                                                                                           |
| S3  | Pads                   | While COPY decides with pads (`Copying::Pads`), each hit adds the pointed sound when it has notes on the current track (`on_tracks`); a copy pad, a second hit or a second key adds nothing new. At COPY's release the set is copied over the pattern's bars; an empty set says "Nothing to copy". In KEYS mode a key points at the selected sound                                                                   |
| S4  | The first decides      | Of the arrows (on STEP and ROLL only), the pads and T1 to T4, the first used under COPY decides. A pad or MIDI note under another only points and adds nothing; a T under another is taken and the current track stays; an arrow under another does nothing. A later T under a T copies its track in place of the first, as each copy replaces the last. An arrow on another screen does nothing and decides nothing |
| S5  | Pads' lights           | Under COPY with pads deciding, a pad whose pointed sound is in the set is lit without blinking (a copy pad of it too; in KEYS mode every key once the selected sound is in); the other pads blink as built. With the arrows or a T deciding, no pad blinks: the pads show their usual lights                                                                                                                         |
| S6  | A region starts        | At the first arrow under COPY on STEP or ROLL, at the beat of `copy_at` (as the tap's bar) and the cursor's lane: `cursor_lane` on STEP, the cursor's pitch on ROLL. That first arrow then moves its end. A beat is 7,680 / unit ticks; beats are counted over the pattern from 0                                                                                                                                    |
| S7  | A region grows         | Right and left move its end a beat, up and down a lane (STEP: up is the lane above; ROLL: up is a semitone higher). It spans from its start to its end, either way round. The end stops at the pattern's first and last beat, the first and last lane, C−1 and G9. SHIFT changes nothing under COPY, and the arrows repeat as always                                                                                 |
| S8  | A region and screens   | It grows only on the screen it started on and shows only there; COPY's release copies it as it was, whatever shows                                                                                                                                                                                                                                                                                                   |
| S9  | The view               | While a region shows, its end takes the cursor's place in `keep_step_view` and `keep_roll_view`: the end beat's last sixteenth when the end lies at or right of the start, its first otherwise, and its end lane or pitch. The cursor, following and the music stay as they are; after COPY's release the view keeps the cursor again                                                                                |
| S10 | The outline            | Look's "the same outline drawn around all its cells, 1 px outside them": one outline from the region's first cell to its last, a short bar's dark cells between bars inside it. Only the shown part is outlined, and a side whose cells go on past the view's edge is left out, so the outline never claims an end it does not have                                                                                  |
| S11 | A region's sounds      | Answer 1. STEP: the sound of every lane it covers but copy lanes and empty pads; one such sound is one sound's notes, more are several sounds. ROLL: the selected sound's notes of its pitches, one sound; none selected: "Nothing to copy". A region holding no note of them: "Nothing to copy"                                                                                                                     |
| S12 | A region's time        | Copied at COPY's release, cut to the pattern: the clip keeps its first beat's bar and place, its length in ticks and the bar's ticks at the copy (`Clipped::Region`), so a signature changed before the paste cannot move it                                                                                                                                                                                         |
| S13 | Where a paste lands    | At SHIFT + COPY's press, on the current track (`at`): a tapped bar in `cursor_at`'s bar; a region at the start of the beat `cursor_at` is in; a whole pattern's from bar 1. A question's OK pastes where its press said                                                                                                                                                                                              |
| S14 | Where each note goes   | A tapped bar's and a pattern's notes keep their places and change bars by whole bars; a region's keep their distance in ticks from its start, counted in the copy's bars. A note that would land outside the landing time is dropped: past the cursor's bar, past a bar's end, past the copied bars or past the pattern's end. Pitch, velocity, length and curve stay; one sound's notes take the selected sound     |
| S15 | What a paste replaces  | The notes of the pasted sounds that start in the landing time: one sound's paste, the selected sound's (a ROLL region's, of its pitches only); several sounds', those sounds'; a track's, every note. A track from a pattern at least as long shares the clip's tree, as built                                                                                                                                       |
| S16 | The paste question     | Only when the `cut_cost` of the notes it replaces is over `UNDO_BLOCKS`: "Can't undo. Paste on T1?" (text), "24 notes" ("1 note") and "OK pastes, Cancel keeps" (dim); OK pastes without undo. Otherwise it never asks and keeps its undo. The memory rules of plan 4's S19 stay                                                                                                                                     |
| S17 | Emptying the clipboard | DELETE and REMOVE UNUSED empty it when its sounds include the deleted one (one or several) or a track's copy holds a note of it in the copied bars. Otherwise a set of several sounds, in the clip or collected under COPY, takes the deleted sound's place out (`SoundSet::forget`)                                                                                                                                 |
| S18 | Memory                 | The clip and `copying` each gain a `SoundSet` of 128 bytes, about 300 bytes in all, from the about 6.6 KB left after plan 4                                                                                                                                                                                                                                                                                          |
| S19 | Scenes                 | `copy-paste.scene` is rewritten (a tap now copies one sound, so its frames and audio change). No other scene's frames or audio change                                                                                                                                                                                                                                                                                |

## Global Constraints

- **The rule above.**
- Chromium only. Bit-identical: the same inputs and storage replies give the same audio, frames,
  lights, messages and written files in every build.
- The core is `no_std`, never allocates, has no statics and no platform code. Code under the
  `harness` feature and `cfg(test)` may use `std`.
- Time: 1,920 ticks a beat in x/4 (960 in x/8), 480 a sixteenth, 7,680 a whole note. At 120 BPM in
  4/4 a beat is 24,000 samples and a bar 96,000.
- Working memory stays within `budget.toml`'s 2 MB, checked when the core builds. If the device
  outgrows it, or the worst case outgrows `worst_batch_operations`, report the size and stop: the
  budgets are the owner's.
- Note memory rules as before: a paste builds on the side once no version waits for its report and
  goes in whole or not at all; a block is taken only while `RESERVE` are free.
- Look's rules as before: mixed case; colours are the palette's named entries.
- Tests run from `packages/groovebox-core`; drift only single-threaded.

## Review Focus

The five cases the specs imply but the rules above do not test, most likely first. Each has its test
in the task named.

1. **A region grown into the pattern's edges:** the end stops at the first and last beat, lane and
   pitch, and the region never leaves the pattern (Task 4, `a_region_stays_inside_the_pattern`).
2. **COPY held while playing and following:** the region starts at the beat shown at COPY's press,
   the view keeps the region's end while the music plays on, and follows again after the release
   (Task 4, `while_following_a_region_starts_at_copys_press_and_the_view_keeps_its_end`).
3. **A region pasted near the pattern's end:** what runs past the end is dropped and only the notes
   up to the end are replaced (Task 5, `a_region_pasted_near_the_end_drops_what_runs_past_it`).
4. **A sound deleted between copying several sounds and pasting:** a sound outside the clip leaves
   the others in it; one inside empties it (Task 3,
   `deleting_a_sound_and_a_clip_of_several_sounds`).
5. **A region copied, then the signature changed, then pasted:** its notes keep their distance in
   ticks (Task 5, `a_region_keeps_its_notes_distances_across_a_signature_change`).

## Shared formats

### The clipboard (`src/control/clipboard.rs`)

```rust
pub(super) struct Clip { pub(super) tree: Tree, pub(super) what: Clipped, pub(super) sounds: Sounds }

/// The copied time of the clip's tree.
pub(super) enum Clipped {
    /// A tapped bar, from 0. It lands in the cursor's bar.
    Bar(u16),
    /// A region (Task 5): `ticks` ticks from `place` of bar `bar`, in bars of `bar_ticks` ticks.
    /// It lands on the cursor's beat.
    Region { bar: u16, place: u16, ticks: u32, bar_ticks: u32 },
    /// A whole pattern's notes, of pads or a track, from a pattern of this many bars. They land
    /// from bar 1.
    Pattern(u16),
}

/// The copied sounds.
pub(super) enum Sounds {
    /// One sound's notes, of the pitches `low..=high` for a ROLL region (Task 5; `None` before).
    /// They become the selected sound's.
    One(SoundNumber, Option<(u8, u8)>),
    /// Several sounds' notes, keeping their own (Task 3).
    Several(SoundSet),
    /// Every sound's: a track.
    All,
}
```

- `Control::copy(&mut self, track: u8, what: Clipped, sounds: Sounds, store: &mut Store<'_>)`: holds
  the tree when it has a note of `sounds` in `what`, replacing the old clip as built, and says S2's
  notice; otherwise "Nothing to copy".
- `Clip::keys(&self) -> Range<Key>` (the copied keys of its tree) and
  `Clip::holds(&self, note: &Note, pool: &Pool) -> bool` (a note of its sounds).
- `Control::landing(&self, what: Clipped, at: StepCursor) -> Range<Key>`: the keys a paste landing
  at `at` covers on the current track (S13, S14).
- `Control::replaced(&self, sounds: Sounds) -> impl Fn(&Note) -> bool + '_`: the notes of the
  current track a paste of `sounds` replaces (S15).
- `Paste { sample: u64, at: StepCursor, keep: bool, lost: bool }` and
  `Question::Paste { count: u32, at: StepCursor }` (`view.rs`): `bar` and `undoable` go.
- `Control::shift_copy` and `Control::next_paste` keep their signatures.

### Several sounds (`src/control/clipboard.rs`, Task 3)

- `pub(super) struct SoundSet([u64; budget::POOL_SOUNDS.div_ceil(64)])`, a bit for each place in the
  pool: `new()`, `insert(&mut self, pool: &Pool, sound: SoundNumber)`,
  `contains(&self, pool: &Pool, sound: SoundNumber) -> bool`, `len(&self) -> u32`,
  `only(&self, pool: &Pool) -> Option<SoundNumber>` (its sound while it holds exactly one) and
  `forget(&mut self, pool: &Pool, sound: SoundNumber)` (called before the delete: takes out the
  sound's bit and moves the bits above it down one).
- `Pool::position(&self, number: SoundNumber) -> Option<usize>`: the existing private `find`, made
  `pub`.

### What COPY decides (`src/control/clipboard.rs`)

```rust
pub(super) enum Copying {
    /// The pads' sounds collected so far (S3). Task 3.
    Pads(SoundSet),
    /// A T copied its track at its press. Task 3.
    Track,
    /// The arrows grow a region (S6, S7). Task 4.
    Region(Region),
}

pub(super) struct Region {
    /// STEP or ROLL, where it grows (S8).
    pub(super) screen: Screen,
    /// The beat it started on and its end's, from 0 over the pattern.
    pub(super) beats: (u32, u32),
    /// The lane (STEP, as `lanes` counts) or pitch (ROLL) it started on and its end's.
    pub(super) lanes: (u32, u32),
}
```

- `Control` gains `copying: Option<Copying>`, set back to `None` at COPY's release; `copy_at`
  becomes a `StepCursor`.
- `Control::grow_region(&mut self, button: Button, sample: u64)` (Task 4).
- `Control::copy_region(&mut self, region: Region, store: &mut Store<'_>)` (Task 5).

### The outline (`src/ui/step.rs`, Task 4)

- `pub struct Outline { pub lanes: (i32, i32), pub columns: (i32, i32) }`: the first and last lane
  and column of the cells to outline, counted from the shown ones, which may lie outside the view.
  `StepPicture::cursor` becomes `Option<Outline>`.

## File structure

**`packages/groovebox-core/crates/groovebox-core/src/`:**

- `control/clipboard.rs`: every task from 2 to 5.
- `control/mod.rs` (`hit`, `press`, `release`, `lights`, `nudge`, the fields, the question's OK):
  Tasks 2 to 5.
- `control/view.rs` (`Question::Paste`), `control/draw.rs` (the question, the outline): Tasks 2, 4.
- `project/pool.rs` (`position`), `control/pool.rs` (`empty_clip_of` callers as built): Task 3.
- `control/step_view.rs` (`keep_step_view`), `control/roll.rs` (`keep_roll_view`), `ui/step.rs`
  (`Outline`, `draw_step`): Task 4.
- Tests: `control/tests/copy.rs` (Tasks 2, 3, rewritten where the design changed),
  `control/tests/region.rs` (create, Tasks 4, 5, listed in `control/tests.rs`), `ui/step.rs`' and
  `clipboard.rs`' own tests.

**`packages/groovebox-core/scenes/`:** rewrite `copy-paste.scene` (Task 6).

**`apps/groovebox/`:** `source/gallery/states.ts` (Task 6).

**Repo root:** `.changeset/groovebox-erase-clear-copy.md` (Task 6, unreleased, so reworded); the
specs (Task 1).

---

### Task 1: The specs record the answer and the settled points

Docs only, stated as the current design.

**Files:** in `docs/superpowers/specs/`: `2026-11-05-groovebox-workflow-b-design.md`,
`2026-11-07-groovebox-look-design.md`.

- **Workflow B, "Copying":** answer 1 and S11 (every lane of the region counts but copy lanes and
  empty pads, two sound lanes being two sounds); S6's start at the beat the cursor showed when COPY
  went down; S7's SHIFT; S8; S14's dropping of notes that land outside the landing time. **"When a
  button acts":** S4's later T and an arrow on another screen deciding nothing.
- **Look:** "The header": "Kick, 1 beat copied". "STEP": S10 (dark cells inside, open sides).
  "Lights": S5's copy pads and keys, and no blink once a track button decides.

- [ ] **Step 1: Edit the two specs**
- [ ] **Step 2: Check them**

  Run: `npx prettier --check docs/superpowers/specs/*.md` from the repo root. Expected: no file
  needs formatting.

- [ ] **Step 3: Commit**

  `git commit -m "Record the groovebox region copy decisions in the specs"`

---

### Task 2: One sound's notes and a track, and pasting them

**Files:**

- Modify: `src/control/clipboard.rs`, `src/control/view.rs`, `src/control/draw.rs`,
  `src/control/mod.rs`, `src/control/tests/copy.rs`.

**Interfaces:**

- **Consumes:** `shown_bar`, `cursor_at`, `selected`, `counted`, `edit`, `forget`, `room`,
  `gives_way`, `cut_cost`, `Store::remove`, `Store::insert`.
- **Produces:** `Clip`, `Clipped::{Bar, Pattern}`, `Sounds::{One, All}`, `copy`, `Clip::keys`,
  `Clip::holds`, `landing`, `replaced`, `Paste`, `Question::Paste` (Shared formats). COPY + pad
  still copies at the hit, one pad's sound over the pattern, until Task 3.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/copy.rs`, rewriting the tests whose design changed (the old bar, sound and pitch
  tests and the "Paste over" questions go), on T1 with Syn 1 on pad 1 and Syn 2 on pad 2, stopped,
  at 120 BPM in 4/4:

```rust
#[test] fn a_tap_of_copy_copies_the_selected_sounds_bar() {
    // S1, S2: 2 bars, Syn 1 and Syn 2 in bar 2, Syn 1 selected, the cursor in bar 2: COPY tapped:
    // clip { tree of T1, Bar(1), One(syn_1, None) }, "Syn 1, bar 2 copied" in ACCENT; on ROLL with
    // Syn 1 at 60 and 64 in bar 2 both are held (`holds`); in KEYS mode the same; playing and
    // following, COPY pressed in bar 1 and let go in bar 2: "Syn 1, bar 1 copied"; held 400 ms:
    // nothing said, the clip unchanged
}
#[test] fn a_tap_with_no_sound_selected_or_none_of_its_notes_copies_nothing() {
    // an empty pad selected: "Nothing to copy"; Syn 1 selected with only Syn 2 in the bar: the
    // same; a bar copied before stays the clip both times
}
#[test] fn copy_and_a_pad_copies_its_sounds_notes() {
    // COPY + pad 2: { Pattern(1), One(syn_2, None) }, "Syn 2 copied", no NoteOn, pad 1 selected
}
#[test] fn copy_and_a_track_button_copies_that_track() {
    // 2 bars, COPY + T2: { T2's tree, Pattern(2), All }, "T2 copied", T1 current
}
#[test] fn a_long_name_shortens_in_its_notice() {
    // a sound named over the header's room: the message's `name` spans the name, and the drawn
    // header ends ", bar 1 copied" whole after the "…"
}
#[test] fn a_sounds_bar_lands_in_the_cursors_bar_on_the_selected_sound() {
    // S13 to S15: Syn 1 at 60 on step 1 and 64 on step 5 of bar 1 copied; T2 with Syn 3 selected
    // holding a note in bars 1 and 2 and Syn 4 one in bar 2, the cursor in bar 2: SHIFT + COPY asks
    // nothing; bar 2 holds Syn 3 at 60 and 64 on steps 1 and 5 with the copied lengths and
    // velocities, Syn 4's note, and no old Syn 3 note; bar 1 as it was; one version; Syn 3's and
    // Syn 4's counts follow; SHIFT + CANCEL brings back T2 as it was
}
#[test] fn pitches_stay_as_they_were() {
    // a sample sound with Root note C3 holding 48 and 50 copied with a tap, a synth selected: 48 and
    // 50; at 120 too
}
#[test] fn a_sounds_pattern_lands_from_bar_1_on_the_bars_it_covers() {
    // S13, S14: LENGTH 2, Syn 1 in bars 1 and 2 copied with COPY + pad 1; LENGTH 4, Syn 3 selected
    // with a note in each bar: SHIFT + COPY: bars 1 and 2 hold Syn 1's notes as Syn 3's, bars 3 and
    // 4 keep Syn 3's own; copied from 4 bars, pasted into 2: bars 3 and 4 of the clip dropped
}
#[test] fn a_track_from_a_shorter_pattern_keeps_the_bars_after_it() {
    // T1 of 2 bars copied, LENGTH 4, T2 with notes of two sounds in each bar: bars 1 and 2 hold
    // T1's notes, bars 3 and 4 keep T2's; from a pattern as long, T2's tree is the clip's and no
    // block is taken (as built)
}
#[test] fn what_lands_outside_the_landing_time_is_dropped() {
    // S14: a 4/4 bar of Syn 1 with notes on steps 1 and 16 copied, signature 3/4, 2 bars, the
    // cursor in bar 1: only step 1's note comes, nothing in bar 2; a track of 4 bars with a note on
    // step 16 pasted into 3/4: that note dropped
}
#[test] fn a_paste_never_asks_unless_its_undo_is_too_big() {
    // S16: onto the selected sound's 3 notes: no question, replaced, SHIFT + CANCEL brings them
    // back; with the replaced notes' `cut_cost` over UNDO_BLOCKS: Paste { count, at } drawn
    // "Can't undo. Paste on T1?" in TEXT, "N notes" and "OK pastes, Cancel keeps" in DIM; a CANCEL
    // tap keeps; playing and following, SHIFT + COPY in bar 1 and OK in bar 2: it lands in bar 1,
    // and SHIFT + CANCEL says "Nothing to undo"
}
#[test] fn a_sound_pasted_onto_itself_changes_nothing() {
    // Syn 1's bar 1 copied, Syn 1 selected, the cursor in bar 1: no question, the same notes,
    // count(syn_1) as it was
}
```

Kept as they are, but for the new clip and notices: `copying_nothing_keeps_the_clipboard`,
`a_new_copy_lets_go_of_the_old_tree_after_the_latest_report`,
`deleting_a_sound_empties_a_clipboard_holding_its_notes` (a tapped bar of Syn 2, a track holding a
Syn 2 note), `nothing_to_paste_and_no_sound_selected`, `with_a_step_held_shift_copy_does_nothing`,
`a_paste_is_one_action_and_undo_brings_back_what_it_replaced`,
`a_paste_into_the_bar_playing_plays_from_its_moment`,
`a_paste_gives_the_notes_as_they_were_at_the_copy`, `a_paste_waits_for_reports_before_it_builds`,
`a_paste_short_of_room_changes_nothing`,
`a_paste_while_recording_joins_the_pass_and_can_lose_its_undo`.

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- copy`. Expected: the new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S1, S2 and S13 to S17**

  - `press` keeps `copy_at = cursor_at(sample)`; the tap's release copies
    `(Bar(copy_at.bar), One(selected, None))`, "Nothing to copy" with none selected. COPY + pad
    copies `(Pattern(bars), One(sound, None))` and COPY + T `(Pattern(bars), All)`.
  - `copy` asks `Clip::holds` over `Clip::keys` for a note and writes S2's notice from `what`,
    `sounds` and `track`.
  - `shift_copy` takes `at` from `cursor_at(sample)` (S13), says "No sound selected" for `One` with
    none, counts the notes `replaced` takes in `landing` and their `cut_cost`, and either waits a
    `Paste` with `keep` true or asks S16's question. Its OK waits the paste at the question's `at`
    with `keep` false.
  - `next_paste`: `All` from a pattern at least as long keeps the shared-tree path as built.
    Otherwise it removes what `replaced` takes in `landing` from the track's tree, then inserts each
    clip note `holds` takes in `keys`, moved by S14 and taking the selected sound for `One`,
    dropping those outside `landing` or past a bar's end. It counts each removed note off and each
    inserted one on (`counted`). Room, `gives_way`, "Not enough memory" and "Undo lost" as built.
  - `empty_clip_of`: `One` of the sound, or a note of it in `keys` for `All` (S17).
  - `draw`: S16's lines.

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Copy one groovebox sound's notes and paste them onto the selected sound"`

---

### Task 3: Pads' notes, and what decides under COPY

**Files:**

- Modify: `src/project/pool.rs`, `src/control/clipboard.rs`, `src/control/mod.rs`,
  `src/control/tests/copy.rs`.

**Interfaces:**

- **Consumes:** `copy`, `landing`, `replaced`, `Clip::holds` (Task 2); `holder`, `beat_blink`,
  `lights`, `on_tracks`, `copy_of`.
- **Produces:** `SoundSet`, `Pool::position`, `Sounds::Several`, `Copying::{Pads, Track}`, `copying`
  (Shared formats). Task 4 adds `Copying::Region` to the first-decides rule.

- [ ] **Step 1: Write the failing tests**

  In `clipboard.rs`' own tests:

```rust
#[test] fn a_sound_set_holds_sounds_by_their_place_in_the_pool() {
    // three synths: insert 1 and 3: contains 1 and 3, not 2, len 2, only none; with 3 alone only
    // Some(3); forget 2, then `pool.delete(2)`: contains 1 and 3 still, len 2
}
```

In `control/tests/copy.rs`, with Syn 3 on pad 3 and Syn 1 on pad 4 too (a copy pad):

```rust
#[test] fn copy_and_pads_copy_their_sounds_when_copy_is_let_go() {
    // S3: Syn 1, 2 and 3 with notes: COPY, pads 1, 2, 1, 3: before the release the clip and the
    // header unchanged; let go: { Pattern(1), Several(syn 1, 2, 3) }, "3 sounds copied"; pads 1 and
    // 4: One(syn_1), "Syn 1 copied"; pad 5 (empty) and pad 6 (Syn 4, no note on T1): "Nothing to
    // copy" and the clip unchanged; KEYS: two keys give One(selected)
}
#[test] fn the_first_of_the_pads_and_a_track_button_decides() {
    // S4: COPY, pad 1, T2: T1 stays current, the release copies Syn 1 alone; COPY, T2, pad 1: "T2
    // copied", the release changes nothing; COPY, T2, T3: "T3 copied"
}
#[test] fn pads_already_hit_stay_lit_under_copy() {
    // S5, Syn 1 and Syn 2 with notes, stopped, COPY at 10_000: pads 1, 2 and 4 blink; pad 1 hit:
    // pads 1 and 4 lit at 22_000
    // (the dark half), pad 2 dark there; KEYS: every key lit there after a key; COPY + T2: at
    // 10_000 and 22_000 the pads as without COPY
}
#[test] fn several_sounds_keep_their_own_when_pasted() {
    // S15: Syn 1 and Syn 2 copied with pads; T2 with Syn 3 selected and notes of Syn 1 and Syn 3:
    // SHIFT + COPY: Syn 1's and Syn 2's notes as copied, T2's old Syn 1 notes gone, Syn 3's stay;
    // the counts follow
}
#[test] fn deleting_a_sound_and_a_clip_of_several_sounds() {
    // Review Focus 4, S17: Syn 1 and Syn 3 copied with pads; Syn 2 (between them in the pool)
    // deleted on POOL: the clip still holds Syn 1 and Syn 3 and pastes both; then Syn 3 deleted: the
    // clipboard empty, "Nothing to paste"
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- copy sound_set`. Expected: the new tests FAIL to build
  or FAIL.

- [ ] **Step 3: Implement S3 to S5 and S17**

  - `hit` under `Holder::Copy`: with `copying` none or `Pads`, adds the pointed sound to the set
    when it has notes on the track; otherwise nothing. `press` of a T under `Holder::Copy`: with
    `copying` none or `Track`, copies as Task 2 and sets `Track`; otherwise only taken.
  - `release` of COPY takes `copying`: `Pads` copies `(Pattern(bars), sounds)`, one sound as `One`
    (`only`), none saying "Nothing to copy"; `Track` nothing; none acts as the tap.
  - `lights` under `Holder::Copy`: S5.
  - `landing`, `replaced` and `Clip::holds` take `Several` by `contains`; `empty_clip_of` empties a
    `Several` that contains the sound and otherwise `forget`s it, in `copying`'s set too.

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Copy groovebox pads' notes when COPY is let go, keeping their sounds"`

---

### Task 4: Growing a region and drawing it

**Files:**

- Create: `src/control/tests/region.rs`.
- Modify: `src/control/clipboard.rs`, `src/control/mod.rs` (`nudge`, `hit`, `press`, `lights`),
  `src/control/step_view.rs`, `src/control/roll.rs`, `src/control/draw.rs`, `src/ui/step.rs`,
  `src/control/tests.rs`.

**Interfaces:**

- **Consumes:** `copying`, `Copying` (Task 3); `copy_at` (Task 2); `cursor_lane`, `lanes`,
  `cell_of`, `kept`, `draw_cursor`.
- **Produces:** `Copying::Region`, `Region`, `grow_region`, `Outline` (Shared formats). COPY's
  release drops a region until Task 5 copies it.

- [ ] **Step 1: Write the failing tests**

  In `ui/step.rs`' tests, beside `the_cursor_outline_and_the_music_line`:

```rust
#[test] fn an_outline_goes_around_the_shown_cells_and_leaves_open_sides_out() {
    // S10: lanes (1, 2), columns (2, 5): `outlined` 1 px outside the four cells by two lanes, in
    // ACCENT; columns (-3, 2): no left side; lanes (0, 20) with 16 lanes shown: no bottom side;
    // columns (-5, -1): no ACCENT pixel; a 1-cell outline is the cursor's as before
}
```

In `control/tests/region.rs`, on T1 with Syn 1 to 3 on pads 1 to 3, STEP shown, 2 bars of 4/4,
stopped, the cursor in bar 1 on step 6 (beat 2) and pad 2:

```rust
#[test] fn copy_and_the_arrows_grow_a_region_from_the_cursor() {
    // S6, S7: COPY, right: Region { Step, beats (1, 2), lanes (1, 1) }; right twice: (1, 4), in bar
    // 2; left four times: (1, 0); up: lanes (1, 0); down twice: (1, 2); SHIFT + right: beats (1, 1);
    // the cursor, the selected pad and `following` as they were
}
#[test] fn on_roll_a_region_grows_by_pitches() {
    // ROLL, the cursor's pitch 60: COPY, up: lanes (60, 61); down three times: (60, 58)
}
#[test] fn a_region_stays_inside_the_pattern() {
    // Review Focus 1: from the last beat, right: beats (7, 7); from beat 0, left: (0, 0); from lane
    // 0, up: (0, 0); from the last lane, down: unchanged; ROLL at G9 up and at C-1 down: unchanged
}
#[test] fn in_x_8_a_beat_is_an_eighth() {
    // 7/8, the cursor on step 1: COPY, right seven times: beats (0, 7), bar 2's first eighth
}
#[test] fn the_arrows_repeat_under_copy() {
    // right held 400 ms and 3 repeats of 50 ms: beats (1, 5)
}
#[test] fn the_first_of_the_arrows_the_pads_and_a_track_button_decides() {
    // S4: an arrow, then pad 1 and T2: no pad collected, T1 current, the region as it was; pad 1
    // first, then right: no region, the cursor as it was; T2 first, then right: no region; on SOUND
    // under COPY, down: no region, the page's cursor as it was, and pad 1 then still collects
}
#[test] fn no_pad_blinks_once_the_arrows_decide() {
    // S5: Syn 1 with notes, COPY at 10_000, right: pad 1 lit at 10_001 and 22_000, as without COPY
}
#[test] fn while_following_a_region_starts_at_copys_press_and_the_view_keeps_its_end() {
    // Review Focus 2, S6, S9: playing 4 bars and following, COPY pressed in bar 1 with the cursor on
    // step 1, right in bar 2: beats (0, 1); right until the end passes the view's last column:
    // `first_cell` moves by a beat, not with the music; COPY let go: the view follows again
}
#[test] fn a_region_takes_the_cursors_place_on_the_screen() {
    // S8, S10: after COPY, right, up: the picture `outlined` around the cells of steps 5 to 12 on
    // pad 1's and pad 2's lanes, and no outline around the cursor's cell alone; on ROLL the same
    // around the rows of 60 and 61; a region of STEP while MENU + 2 shows ROLL: ROLL draws only its
    // cursor
}
#[test] fn a_region_across_a_short_bar_line_takes_in_its_dark_cells() {
    // S10, 3/4, the cursor on step 9 of bar 1: COPY, right: one outline from step 9 of bar 1 to
    // step 4 of bar 2, the four dark cells inside it
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- region outline`. Expected: the new tests FAIL to build
  or FAIL.

- [ ] **Step 3: Implement S4, S5's arrows and S6 to S10**

  - `nudge`, after the panel and the picker: an arrow while `holder` is `Copy` goes to `grow_region`
    and returns, so neither its press nor its repeats move a cursor. `grow_region` starts the region
    with `copying` none on STEP or ROLL (S6), moves its end on its own screen (S7), and otherwise
    does nothing.
  - `hit` and `press` ignore pads and T1 to T4 while `copying` is a region; `lights` blinks no pad
    then.
  - `keep_step_view` and `keep_roll_view` take S9's end in place of the cursor while a region shows
    on its screen.
  - `draw_step` draws `Outline` by S10. `draw` gives the cursor's cell as a one-cell outline (as now
    only while it shows), or the region's cells in place of it on its screen.
  - COPY's release sets `copying` to none.

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Grow a groovebox region to copy with COPY and the arrows on STEP and ROLL"`

---

### Task 5: Copying and pasting a region

**Files:**

- Modify: `src/control/clipboard.rs`, `src/control/mod.rs` (`release`),
  `src/control/tests/region.rs`.

**Interfaces:**

- **Consumes:** `Region`, `copying` (Task 4); `copy`, `landing`, `replaced`, `Clip::keys`,
  `Clip::holds` (Task 2); `SoundSet` (Task 3); `lane_sound`, `copy_of`, `lanes`.
- **Produces:** `Clipped::Region`, `Sounds::One`'s pitches, `copy_region` (Shared formats).

- [ ] **Step 1: Write the failing tests**

  In `control/tests/region.rs`, as in Task 4, with Syn 1 to 3 on every beat of bar 1 at 60:

```rust
#[test] fn letting_go_of_copy_copies_the_region() {
    // S11, S12, answer 1: beats (1, 2) over pad 2's and pad 3's lanes let go: { Region { bar 0,
    // place 1_920, ticks 3_840, bar_ticks 7_680 }, Several(syn 2, 3) }, "2 sounds, 2 beats copied";
    // pad 2's lane alone: One(syn_2, None), "Syn 2, 2 beats copied"; one beat: "Syn 2, 1 beat
    // copied"
}
#[test] fn every_sound_lane_counts_but_copy_lanes_and_empty_pads() {
    // answer 1: Syn 3 with no note in the region, over pad 2's and pad 3's lanes: Several(syn 2,
    // 3); pad 3 given Syn 2 and pad 4 empty, over pads 2 to 4: One(syn_2, None); over pads 3 and 4
    // alone: "Nothing to copy"; an extra lane counts as a pad's does
}
#[test] fn a_roll_region_copies_the_selected_sounds_pitches() {
    // ROLL, Syn 2 at 60, 62 and 64 on beat 2: rows 60 to 62 over beat 2: One(syn_2, Some((60, 62))),
    // the 64 not held; an empty pad selected: "Nothing to copy"
}
#[test] fn a_region_lands_on_the_cursors_beat() {
    // S13 to S15: pad 2's and pad 3's lanes over beats 2 and 3 copied; the cursor on step 15 of
    // bar 2 (beat 4):
    // SHIFT + COPY puts them on bar 2's beat 4 and bar 3's beat 1 (LENGTH 3), keeping their sounds,
    // the old Syn 2 and Syn 3 notes there gone, Syn 1's staying; one lane pasted with Syn 1
    // selected: Syn 1's notes there replaced by the copied as Syn 1's
}
#[test] fn a_roll_region_lands_on_its_pitches_and_replaces_only_them() {
    // pitches 60 to 62 copied, Syn 1 selected with 60 and 67 in the landing beats: 60 and 62 come
    // as Syn 1's, the old 60 goes, 67 stays
}
#[test] fn a_region_pasted_near_the_end_drops_what_runs_past_it() {
    // Review Focus 3: 4 beats copied, the cursor on the last bar's beat 3: beats 3 and 4 filled,
    // the rest dropped, nothing replaced or added past the end, one version
}
#[test] fn a_region_keeps_its_notes_distances_across_a_signature_change() {
    // Review Focus 5: Syn 1 on every beat of two 4/4 bars, beats 1 to 6 of pad 1's lane copied,
    // signature 3/4 (after its question), 4 bars, pasted on beat 1: each note 1_920 ticks after the
    // one before, as copied, the 5th on bar 2's beat 2
}
#[test] fn deleting_a_sound_empties_a_region_holding_it() {
    // S17: a region of Syn 2 and Syn 3, Syn 3 deleted: the clipboard empty; a ROLL region of Syn 2,
    // Syn 1 deleted: the clip stays
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- region`. Expected: the new tests FAIL to build or
  FAIL.

- [ ] **Step 3: Implement S11 to S14 for regions**

  - COPY's release with `copying` a region calls `copy_region`: beats cut to the pattern become
    `Clipped::Region` (S12); STEP's lanes give a `SoundSet` of every lane's sound but copy lanes and
    empty pads, one as `One` (S11); ROLL gives `One(selected, Some((low, high)))`. Then `copy`.
  - `copy`'s notice counts a region's beats as `ticks / (7_680 / unit)` at the copy (S2).
  - `Clip::keys`, `Clip::holds`, `landing`, `replaced` and S14's move take `Region` and a pitch
    range; `at` for a region is the start of `cursor_at`'s beat.

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Copy a groovebox region when COPY is let go and paste it on the cursor's beat"`

---

### Task 6: The scene, the gallery, the changeset and a look

**Files:**

- Modify: `scenes/copy-paste.scene`, `apps/groovebox/source/gallery/states.ts`,
  `.changeset/groovebox-erase-clear-copy.md`.

**What the scene does** (Workflow B's "copy and paste, undo and redo"; Project model's "a paste of
thousands of notes while playing" and "a deleted sound with notes in the clipboard"; through the
panel only, each frame named in its comments), on the factory project's T1 with Kick on 1, 5, 9 and
13, Snare on 5 and 13, Hat on all 16, Hat selected:

- COPY tapped (frame: "Hat, bar 1 copied").
- COPY held, up twice and right three times (frame: STEP with the region over Kick, Snare and Hat
  and the whole bar), let go: "3 sounds, 4 beats copied".
- LENGTH 64; SHIFT + right and SHIFT + COPY in each of bars 2 to 64 (1,408 notes); PLAY; COPY + T1,
  T4, SHIFT + COPY (a track pasted while playing); T1, COPY + Hat's pad let go, Cowbell's pad, SHIFT
  - COPY (Hat's 1,024 notes as Cowbell's while playing); SHIFT + CANCEL twice; STOP.
- ROLL with Hat: COPY held, up twice and right (frame: ROLL with the region over three pitches and
  two beats), let go: "Hat, 2 beats copied".
- POOL, DELETE of Hat and OK, SHIFT + COPY (frame: POOL with "Nothing to paste").

- [ ] **Step 1: Rewrite the scene**
- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: PASS in every
  build. Only `copy-paste`'s frames and audio change (S19); restore byte-only PNG re-encodes of
  other scenes as in plans 2 to 4, and stop and report any other frame or audio that changes. The
  core builds within the working memory budget and the worst case within `worst_batch_operations`.

- [ ] **Step 3: The gallery**

  `states.ts`: "STEP with a bar copied" becomes "STEP with a sound's bar copied" on the new frame;
  "STEP with a region being copied" and "ROLL with a region being copied" are new; "POOL with
  nothing to paste" takes its new frame.

  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

  Its last sentence becomes: "COPY copies a sound's notes in a bar, a region of beats outlined with
  the arrows, pads' notes or a track, and SHIFT + COPY pastes them at the cursor. SHIFT + CANCEL
  takes each of them back."

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Copy regions in the groovebox copy scene and gallery"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: a tapped bar onto another sound, a region on STEP
  and on ROLL growing and pasted, pads' notes, the pads' lights under COPY, a track, and a paste too
  big for its undo. What the owner changes is built, re-blessed as in Step 2 and committed; nothing
  changed: no commit.
