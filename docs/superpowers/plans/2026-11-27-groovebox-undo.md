# Groovebox Undo and Redo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 3 of 4 for Milestone 4 ("Play it in"). Plan 1 was recording, plan 2 ROLL and the NOTE panel,
and plan 4 is erasing, clearing and copying, each with its undo. This plan is written against
`d19b6d7b`: plan 2 and its STEP tails follow-up, pushed.

**Goal:** SHIFT + CANCEL takes back the last action on the notes and a second press puts it back: a
step tap, OK or CANCEL on a cell, everything under one hold of the steps, the NOTE panel from open
to close, a whole recording pass and a length or signature change. A cut too big to keep asks first,
a pass that runs out of memory loses its undo with "Undo lost" and deleting a sound empties undo and
redo.

**Architecture:**

- **Undo keeps a version of all the project's notes.** At an action's first change the control part
  keeps every track's tree of every pattern, each pattern's length and the signature (`Kept`),
  holding each tree, so whatever the action leaves unchanged costs nothing. SHIFT + CANCEL swaps the
  kept version with the live one, which becomes the redo; the next action's first change lets go of
  it.
- **An action lasts while something keeps it going:** REC on, a held step, the open NOTE panel or
  the removal a length or signature change runs. Every change meanwhile joins it; `step` ends it at
  the first round where none is left.
- **Every note change already goes through `edit`,** which now begins or joins the action before it
  swaps the tree in. Undo and deleting a sound swap trees through `replace`, today's `edit`, so they
  begin no action.
- **Memory gives way in the spec's order through one check, `room`:** the kept version of an ended
  action silently, the open action's with "Undo lost", then the change is refused as built.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md) is the main spec: "Undo" (what
  one action is, notes only, too big, UNDO LOST), "Controls and bindings" (SHIFT + CANCEL), "What
  the header gains", "Testing".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "Undo, the clipboard and
  running out of memory" (the kept version, the undo budget, the give-way order), "Big edits" (a
  length or signature change), "Deleting a sound in use" (undo and redo emptied), "Testing".
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "How the cursor moves" (CANCEL;
  SHIFT + CANCEL undoes), "Pickers and questions".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header" (messages in red and in the
  accent), "Shared parts" (a question).
- [Foundation](../specs/2026-11-02-groovebox-foundation-design.md): the budget profile's undo
  budget.
- The saved EP-133 guide (`modes.txt`, `play-and-record.txt`): SHIFT + GROUP B undoes, an umbrella
  icon lights while an undo is possible and undo works while recording. It has no redo and says
  nothing on what one undo step is.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have. A part of the final design that needs a later
feature comes with that feature (see "Not in this plan").

### The owner's answers

| #   | Point                          | Answer (2026-11-27)                                                                                                                                                                                                                     |
| --- | ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | What the screen shows          | A header notice after the press: "Undo" or "Redo" in the accent, until the next button press, as the other notices; "Nothing to undo" when there is nothing. No icon                                                                    |
| 2   | SHIFT + CANCEL while recording | It takes back everything the pass recorded so far and REC stays on. What is played from then on is a new action: a second press at once puts the take back (redo); once a new note goes in, it takes back only the notes since the undo |

### Settled by the specs, the code or the EP-133

| #   | Point                     | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| --- | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | One action                | Workflow B's list, read with one level of undo: an action is every note change from its first until nothing keeps it going: REC on, a held step (`held_steps`, the NOTE strip), the open NOTE panel or the removal a length or signature change runs. A change while none of these lasts is an action alone: a step tap, OK or CANCEL on a cell, a length or signature change. So a pass is everything changed from REC on to REC off, on any track, by pads, steps or the panel; a hold is every strip turn and every pad that adds or removes under it, and a step tapped meanwhile. Separate actions inside a pass would each replace the pass's undo. An action begins at its first change: a pass that recorded nothing, or a hold that changed nothing, leaves the action before it undoable                     |
| S2  | What is kept              | Before an action's first change: the signature and every pattern's four trees and length (`Kept`), each tree held by it. One kept version at a time: the undo, or after an undo the redo. SHIFT + CANCEL swaps it with the live notes; the next action's first change lets go of it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S3  | Where SHIFT + CANCEL acts | At its press, on every screen, since actions start from every screen (the steps, REC, PATTERN's Bars page). With a picker or a question open it stays CANCEL there, as built; under MENU or PAGE it is taken, as every CANCEL is; with the NOTE panel open or a step held it is taken and does nothing, since that action is still going: close the panel or let go first. Its release does nothing, whichever of SHIFT and CANCEL goes up first. On SAMPLES it no longer goes up a folder                                                                                                                                                                                                                                                                                                                             |
| S4  | The notices               | Answer 1: "Undo" after a swap to the kept version before the action, "Redo" after a swap back, "Nothing to undo" with no kept version, each in `ACCENT` through `say`. A later press clears it as any message                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S5  | Undo while recording      | Answer 2: the undo ends the open pass and the next change begins a new action, which lets go of the redo. A pad held over the undo goes in at its release as that new action. An undo or redo clears Full, so the pass records again until a note finds no room                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S6  | Nothing else moves        | Workflow B's "Notes only": the track, the screen, the cursors, the view, the selection, the pad mode and the octave stay. The step cursor stays inside a restored length and bar, as a length change keeps it. While playing, each changed track of the current pattern takes its version at the press plus the edit lead, and a restored length or signature takes hold at the next bar line, as a change does (`send_meter`); other patterns' trees swap at once                                                                                                                                                                                                                                                                                                                                                     |
| S7  | Counts                    | Undo counts the notes of each tree it replaces off their sounds and those of the tree it restores on (`counted`), so POOL's "no pad, no notes" and DELETE's count match what is there. It reads both trees in full (`shortcut:` comment)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| S8  | Length and signature cuts | The removal of the notes a change no longer fits runs at once, as built, and the kept version holds the old trees as for any action; undo puts back the old length or signature and the trees. The Project model's other way, leaving the cut notes hidden in the live trees until undo moves on, would make every reader on the screen side skip them (STEP, ROLL, the strip, the step lights, the counts) and let a later lengthening show them again. What the person sees is the same. Task 1 rewrites the Project model's paragraphs                                                                                                                                                                                                                                                                              |
| S9  | The undo budget           | `undo_blocks = 3_846` in `budget.toml`: a quarter of the 15,384 blocks. Before a length or signature change that cuts notes, `undo_cost` gives at most the blocks its undo would hold and its removal would copy: twice each block on the way to a cut note (a block left short joins a neighbour) and each cut note's curve block, over every tree the change cuts. Over `UNDO_BLOCKS`, or more than the free blocks less `RESERVE`, the question reads "Can't undo. Delete 24 notes?" (the spec's "CAN'T UNDO. CLEAR?" in Look's mixed case) and its OK changes without undo, letting go of the kept version. Otherwise it is "Delete 24 notes?" as built, and its OK keeps the undo. Both are decided when the question opens; Cancel changes nothing. A pass, a hold and the panel never ask: memory decides (S10) |
| S10 | Giving way                | When a change finds fewer free blocks than it needs (`RESERVE`, or one more for a curve's first block): the kept version of an ended action goes silently, since the change replaces it anyway; then that of the open action, when it differs from the live notes, with "Undo lost" in `RECORD` red; then the change goes on, or is refused as built ("Not enough memory"; in a pass the curve before the note, then "Full"). The open action then lasts without undo, so a press after it says "Nothing to undo". A length change's removal makes the same check                                                                                                                                                                                                                                                      |
| S11 | Deleting sounds           | DELETE of a sound and REMOVE UNUSED let go of the kept version, undo or redo, before anything else (Project model); their removals begin no action, and an open action lasts without undo. `delete_sound`'s `shortcut:` comment stays, amended: undo now gives way first, and a delete whose copies still need more blocks than are free panics                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S12 | Letting go safely         | A kept tree let go of waits for the report of the latest version sent (`unreported`), or is free at once when every version is reported. The audio part may read a tree it switched away from until that report, and the kept version's hold kept those blocks out of the waiting ring when the audio part let go                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| S13 | Pictures and sounds       | Only the header's new messages and the question's line are new; no earlier scene's frames or audio change                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

## Global Constraints

- **The rule above.**
- Chromium only. Bit-identical: the same inputs and storage replies give the same audio, frames,
  lights, messages and written files in every build.
- The core is `no_std`, never allocates, has no statics and no platform code. Code under the
  `harness` feature and `cfg(test)` may use `std`.
- Time: 1,920 ticks a beat, 480 a sixteenth, 7,680 a whole note.
- Working memory stays within `budget.toml`'s 2 MB, checked when the core builds: 2,087,400 of
  2,097,152 bytes are used. This plan adds about 300 bytes (`Kept`, `open`, `unreported`). If the
  device outgrows the budget, report the size and stop: the budget is the owner's.
- Note memory rules as before: the audio part never waits and never writes note memory; a block is
  taken only while `step`'s room rules hold (`RESERVE`); removals may use the reserve. An event
  publishes each track at most once (`MAX_VERSIONS_PER_EVENT` is 4).
- Look's rules as before: mixed case; colours are the palette's named entries.

## Review Focus

The five cases the specs imply but the rules above do not test, most likely first. Each has its test
in the task named.

1. **An undo of a change out of sight,** on another track or in another bar: the notes come back
   there, nothing else moves and the counts and the current track's step lights are right (Task 2,
   `undo_acts_on_every_screen_and_moves_nothing`).
2. **An undo of a length cut while playing past the new end:** the old length takes hold at the next
   bar line and the cut notes play in the next pass (Task 3,
   `undo_of_a_length_cut_while_playing_takes_hold_at_the_next_bar_line`).
3. **A pad held across an undo while recording:** its note goes in at its release as the next
   action, and a second press takes back only it (Task 2,
   `a_pad_held_over_an_undo_while_recording_goes_in_as_the_next_action`).
4. **The blocks of a let-go kept version given out before the audio part let go of them:** they wait
   for the latest version's report (Task 2,
   `a_kept_version_waits_for_the_latest_report_before_its_blocks_are_reused`).
5. **A pass that switches tracks:** one undo takes back every track it recorded on, with one version
   each (Task 2, `a_recording_pass_is_one_action_with_whatever_changed_during_it`).

## Not in this plan

- Erasing, clearing and pasting, and their questions: plan 4. Their changes go through `edit`, so
  they are actions already; plan 4 adds "CANCEL held with a pad" to what keeps an action going (an
  erase lasts while held) and counts a clear's or paste's undo with `cut_cost`.
- Pattern switches during a pass, patterns past 16 and a project opened or made (which lets go of
  the kept version): Milestone 5. `Kept` holds the 16 patterns there are.
- More than one level of undo: later (Workflow B).
- A sound's delete in steps, waiting for reports, when its copies need more blocks than are free
  (S11).

## Shared formats

### Undo (`src/control/undo.rs`, new)

- `pub(super) struct Kept { pub patterns: [Pattern; 16], pub signature: Signature, pub redo: bool }`:
  the kept notes (each tree held by it) and whether the next press redoes.
- `Control` gains `kept: Option<Kept>`, `open: bool` (the current action began and lasts) and
  `unreported: Option<u32>` (the number of the latest version sent, until its report).
- `Control::changes(&mut self, store: &mut Store<'_>)`: a change begins or joins the action (S1,
  S2). Unless one is open it lets go of the kept version (`forget`), keeps the project's notes and
  opens one.
- `Control::forget(&mut self, store: &mut Store<'_>)`: lets go of the kept version's trees after
  `unreported` (S12).
- `Control::going(&self) -> bool`: REC on, a held step, the panel open or a removal running (S1).
- `Control::room(&mut self, blocks: usize, store: &mut Store<'_>) -> bool`: whether at least
  `blocks` are free once the kept version gave way (S10).
- `Control::undo(&mut self, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>, versions: &mut Producer<'_, Version, VERSION_QUEUE>, store: &mut Store<'_>)`:
  SHIFT + CANCEL (S4 to S7).

### Notes and lengths

- `edit` (`steps.rs`) is `changes`, then `replace(pattern, track, tree, sample, versions, store)`:
  today's `edit` body. `publish` sets `unreported`; `Control::applied` clears it on its number.
- `reshape(change: Change, keep: bool, sample, messages, store: &mut Store<'_>)` and
  `send_meter(&mut self, sample: u64, messages, store: &Store<'_>)`: reshape's middle, the meter
  both sequencers take and the cursor kept inside, which undo also calls (`bars.rs`).
- `Question::DeleteNotes { count: u32, change: Change, undoable: bool }` (`view.rs`).
- `Store::cut_cost(&self, tree: Tree, from: Key, to: Key, take: impl FnMut(&Note) -> bool) -> usize`
  (`store/tree.rs`) and `Control::undo_cost(&self, change: Change, store: &Store<'_>) -> usize`:
  `cut_cost` over every tree `change` cuts, as `doomed` counts their notes (`bars.rs`).
- `budget::UNDO_BLOCKS`, from `undo_blocks = 3_846`.

## File structure

**`packages/groovebox-core/crates/groovebox-core/src/`:**

- `control/undo.rs` (create), `control/mod.rs` (`mod undo`, the fields, `new`, `applied`, `step`,
  `press`), `control/steps.rs` (`edit`, `replace`, `publish`): Task 2.
- `control/bars.rs`, `control/view.rs`, `control/draw.rs`, `control/mod.rs` (the question's OK and
  the Length and Signature pickers' OK), `store/tree.rs`, `control/undo.rs` (the record and meter in
  `undo`); `budget.toml` one level up: Task 3.
- `control/undo.rs` (`room`), `control/steps.rs`, `control/held.rs`, `control/record.rs`,
  `control/bars.rs` (`next_removal`), `control/pool.rs`, `control/mod.rs` (REMOVE UNUSED): Task 4.
- Tests: `control/tests/undo.rs` (create, Tasks 2 to 4), `control/tests.rs` (`mod undo;`),
  `control/tests/step_view.rs` and `control/tests/roll.rs` (the SHIFT + CANCEL tests, Task 2),
  `control/tests/record.rs` (`recording` calls `reshape` with `keep`, Task 3), the `DeleteNotes`
  tests in `control/tests/timing.rs` (Task 3).

**`packages/groovebox-core/scenes/`:** create `undo.scene` (Task 5).

**`apps/groovebox/`:** `source/gallery/states.ts`, `tests/gallery.test.ts` (Task 5).

**Repo root:** `.changeset/groovebox-undo.md`: create (Task 5). The specs: modify (Task 1).

---

### Task 1: The specs record the decisions

Docs only, stated as the current design.

**Files:**

- Modify, in `docs/superpowers/specs/`: `2026-11-05-groovebox-workflow-b-design.md`,
  `2026-11-06-groovebox-project-model-design.md`, `2026-11-07-groovebox-look-design.md`,
  `2026-11-02-groovebox-foundation-design.md`.

**What each spec gains:**

- **Workflow B:** "Undo": S1's rule in place of nothing said on overlaps, with the list kept; answer
  2 and S5; S3; "too big" for a length or signature change (S9). "Controls and bindings": SHIFT +
  CANCEL is "Undo; again to redo; on every screen, but nothing with the NOTE panel open or a step
  held". "What the header gains": the notices Undo, Redo and Nothing to undo.
- **Project model:** "Undo, the clipboard and running out of memory": S2, S8 in place of "the notes
  it hid are still there", S9's count and question, S10, S12. "Big edits": a length or signature
  change removes the notes at once and its undo keeps them (S8); the sentences on reclaiming once
  undo has moved on, and on the substrate for hidden notes, go. "When an action does not fit": a
  length or signature change frees memory only without undo; with it, the question makes sure it
  fits (S9).
- **Look:** "The header", messages: Undo, Redo and Nothing to undo in the accent, Undo lost in red.
  "Shared parts", a question: "Can't undo." opens the line of a cut too big to keep.
- **Foundation:** the budget profile's undo budget is `undo_blocks`, 3,846 blocks.

- [ ] **Step 1: Edit the four specs**
- [ ] **Step 2: Check them**

  Run: `npx prettier --check docs/superpowers/specs/*.md` from the repo root. Expected: no file
  needs formatting.

- [ ] **Step 3: Commit**

  `git commit -m "Record the groovebox undo decisions in the specs"`

---

### Task 2: Undo and redo of note changes

**Files:**

- Create: `src/control/undo.rs`, `src/control/tests/undo.rs`.
- Modify: `src/control/mod.rs`, `src/control/steps.rs`, `src/control/tests.rs`,
  `src/control/tests/step_view.rs` (`shift_and_cancel_remove_nothing_on_step`),
  `src/control/tests/roll.rs` (`shift_cancel_is_taken_on_roll`).

**Interfaces:**

- **Consumes:** `edit`, `publish`, `counted`, `held_steps`, `say`, `Rec`.
- **Produces:** `Kept`, `changes`, `forget`, `going`, `undo`, `replace` and the three fields (Shared
  formats). Task 3 adds the record and the meter to `undo`; Task 4 adds `room`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/undo.rs`, on T1 with Syn 1 on pad 1 and Syn 2 on pad 2 (`synth_on`) unless said,
  STEP shown; `versions`, `notes_in`, `count`, `entered` and `said` (move it from `tests/record.rs`
  to `tests.rs`) as in the other tests.

```rust
#[test] fn shift_cancel_takes_back_a_tapped_note_and_again_puts_it_back() {
    // step 5 tapped: entered(4, syn_1, 60); SHIFT + CANCEL at 1_000: no note, one version of
    // track 0 at 1_000 + EDIT_LEAD, said "Undo" in ACCENT, count(syn_1) 0; again: the note back,
    // "Redo", count 1; a third press: "Undo" again
}
#[test] fn a_new_change_after_an_undo_lets_go_of_the_redo() {
    // step 5 tapped, undo, step 9 tapped: SHIFT + CANCEL takes back step 9 only and again redoes
    // it; step 5's note never comes back
}
#[test] fn nothing_to_undo_says_so() {
    // a new project: "Nothing to undo" in ACCENT, no version; notes put by hand are no action
}
#[test] fn ok_and_cancel_on_cells_are_one_action_each() {
    // OK adds a note on an empty STEP cell, then CANCEL removes a chord of two on another: one
    // undo brings back the two and the OK's note stays; the same on ROLL at one pitch
}
#[test] fn undo_acts_on_every_screen_and_moves_nothing() {
    // Review Focus 1: a note tapped on T2 in bar 2 of 2 bars, then T1, bar 1 and SOUND shown:
    // SHIFT + CANCEL takes it back on T2; the track, screen, step cursor, view, selected pad and T1's
    // step lights stay, count(T2's sound) and its `on_tracks` drop; on SAMPLES inside a folder it
    // undoes and the folder stays
}
#[test] fn shift_cancel_acts_at_its_press_whichever_button_goes_up_first() {
    // a note in the cell under STEP's cursor and an earlier tap to undo: the press undoes the
    // tap, and the cell's note stays at CANCEL's release in both orders, as on ROLL
}
#[test] fn with_a_picker_or_a_question_open_shift_cancel_is_cancel() {
    // a picker closes, a question closes, nothing is undone; with MENU or with PAGE held: taken,
    // nothing undone
}
#[test] fn with_the_panel_open_or_a_step_held_shift_cancel_does_nothing() {
    // a tap to undo first; the panel open on a note: it stays open, nothing undone, no message;
    // step 3 held: the strip still shows, nothing undone
}
#[test] fn everything_under_one_hold_of_the_steps_is_one_action() {
    // step 5 held: pad 2 adds Syn 2's note there, encoder 2 turns Velocity -10, step 9 tapped
    // adds a note; step 5 let go: one undo takes all three back; a second hold is a second action
}
#[test] fn a_hold_that_changed_nothing_leaves_the_action_before_undoable() {}
#[test] fn the_panel_from_open_to_close_is_one_action() {
    // OK on a note opens it, Pitch +2 and Velocity -5, CANCEL closes it: one undo brings back the
    // note as it was
}
#[test] fn a_recording_pass_is_one_action_with_whatever_changed_during_it() {
    // Review Focus 5: playing, REC on; hits on T1, T2 selected and a hit there, a step tapped on
    // T2; REC off: one undo takes all of it back with one version each for tracks 0 and 1, and
    // redo puts it back
}
#[test] fn a_pass_that_recorded_nothing_leaves_the_action_before_undoable() {
    // a tap, then REC on and off while playing with no hit: SHIFT + CANCEL takes back the tap
}
#[test] fn undo_while_recording_takes_back_the_pass_so_far_and_recording_goes_on() {
    // answer 2: REC on, two hits; SHIFT + CANCEL: both gone, REC still on, "Undo"; again: back,
    // "Redo"; a third hit, then SHIFT + CANCEL: only the third goes
}
#[test] fn a_pad_held_over_an_undo_while_recording_goes_in_as_the_next_action() {
    // Review Focus 3: a hit, SHIFT + CANCEL while it is held, its release: the note goes in; the
    // next press takes back only it
}
#[test] fn an_undo_while_recording_lets_a_full_pass_record_again() {
    // as `a_full_pass_stores_nothing_more_and_says_full`, after an earlier hit went in: the block
    // given back, SHIFT + CANCEL and the next hit is recorded
}
#[test] fn a_kept_version_waits_for_the_latest_report_before_its_blocks_are_reused() {
    // Review Focus 4: T1 holds notes put by hand over several leaves; a tap on a lit step removes
    // one (version n, not reported); a tap elsewhere begins a new action and lets go of the kept
    // tree: its own blocks are not ready before `applied(n)` and are after it
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run, from `packages/groovebox-core`: `cargo test -p groovebox-core --lib -- undo`. Expected: the
  new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S1 to S7 and S12**

  - `edit` calls `changes` and then `replace`. `changes` holds all 64 trees of a new `Kept`
    (`Tree(None)` holds nothing). `forget` releases each kept tree with `after: self.unreported`.
    `publish` sets `unreported` to its number; `applied` sets it to none when `number` is it.
  - `step`: at the top of each round of its loop, before the deletes, the removal and
    `count_in_over`, an open action whose `going` is false ends (`open = false`), so the first
    beat's takes after a tap begin a pass of their own.
  - `undo`: with no kept version, "Nothing to undo". Otherwise a new `Kept` of the live notes, held,
    with `redo` flipped; for each pattern and track whose kept tree differs, the live tree's notes
    counted off and the kept tree's on, then `replace`; then the old kept version's trees let go of
    as `forget` does, `open` and `full` false and "Undo" or "Redo" said as the old `redo` was false
    or true.
  - `press`: one arm before every other CANCEL arm takes SHIFT + CANCEL with no picker or question
    open and neither MENU nor PAGE held, and calls `undo` unless the panel is open or `held_steps`
    gives a step. The arm that took it on STEP and ROLL goes. The two old tests keep their
    assertions; their comments now say the press undoes and that a note put by hand is no action.

- [ ] **Step 4: Run every core test**

  Run: `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Undo and redo groovebox note changes with SHIFT + CANCEL"`

---

### Task 3: Length and signature changes, and the undo budget

**Files:**

- Modify: `src/control/bars.rs`, `src/control/undo.rs`, `src/control/view.rs`,
  `src/control/draw.rs`, `src/control/mod.rs`, `src/store/tree.rs`, `budget.toml`,
  `src/control/tests/undo.rs`, `src/control/tests/record.rs` (`recording`),
  `src/control/tests/timing.rs` (`DeleteNotes`).

**Interfaces:**

- **Consumes:** `changes`, `forget`, `undo` (Task 2); `doomed`, `next_removal`, `Trim`.
- **Produces:** `reshape` with `keep`, `send_meter`, `Question::DeleteNotes::undoable`,
  `Store::cut_cost`, `Control::undo_cost`, `budget::UNDO_BLOCKS` (Shared formats). Plan 4 counts a
  clear's and a paste's undo with `cut_cost`.

- [ ] **Step 1: Write the failing tests**

  In `store/tree.rs`' tests:

```rust
#[test] fn cut_cost_bounds_what_a_removal_copies_and_lets_go_of() {
    // trees of 1, 40 and 3,000 notes over several bars, some with curves; cuts of a bar's tail, of
    // the bars from 2 on and of one sound: the blocks a `remove` takes with the old tree still held
    // and the blocks the old tree frees once released after the new one is held are each at most
    // `cut_cost` with the same arguments
}
#[test] fn cut_cost_counts_twice_each_block_on_the_way_and_each_curve() {
    // an empty tree and a cut with no note in it: 0; one leaf with a cut note: 2; with the cut
    // note's curve: 3; a two-level tree cut in one leaf: 4
}
```

In `control/tests/undo.rs`, on PATTERN's Bars page (`on_bars`, `choose`):

```rust
#[test] fn undo_brings_back_the_notes_a_shorter_length_cut() {
    // 4 bars, notes in bars 3 and 4 put by hand, LENGTH 2 after "Delete 3 notes?": SHIFT + CANCEL:
    // 4 bars, the notes and their counts back, "Undo"; redo: 2 bars, the notes gone; a cursor in
    // bar 4 before the cut is in bar 2 after it and stays there on undo
}
#[test] fn undo_of_a_length_cut_while_playing_takes_hold_at_the_next_bar_line() {
    // Review Focus 2: `playing_4_bars`, a note in bar 4, LENGTH 2 in bar 1: the music wraps after
    // bar 2; SHIFT + CANCEL in bar 2: the track's version at the press + EDIT_LEAD and a Meter of
    // 4 bars at the next bar line; the note in bar 4 sounds in the pass after
}
#[test] fn undo_brings_back_every_patterns_notes_a_signature_cut() {
    // 4/4 notes in step 16 of bars of patterns 1 and 2, put by hand; 3/4 after the question:
    // SHIFT + CANCEL: 4/4 and both patterns' notes back, pattern 2's swapped without a version
}
#[test] fn undo_of_a_lengthening_shortens_it_again() {
    // 1 bar to 4 bars, no question: SHIFT + CANCEL: 1 bar
}
#[test] fn a_length_change_during_a_pass_undoes_with_the_pass() {
    // recording, a hit, LENGTH 4 to 2 cutting a note, a hit: one undo puts back 4 bars, the cut
    // note and no hit
}
#[test] fn a_cut_over_the_undo_budget_asks_cant_undo() {
    // notes put past bar 2 until `undo_cost` exceeds UNDO_BLOCKS, by a helper that, unlike `put`,
    // lets go of each tree it replaces; a tap to undo before:
    // LENGTH 2 asks with `undoable` false; Cancel: nothing changes and SHIFT + CANCEL still takes
    // back the tap; LENGTH 2 again and OK: 2 bars and "Nothing to undo"
}
#[test] fn a_cut_short_of_room_for_its_undo_asks_cant_undo_too() {
    // a small cut with `fill_until` leaving fewer than its cost + RESERVE blocks: `undoable` false
}
#[test] fn the_usual_question_keeps_the_undo() {
    // `undoable` true: OK cuts and SHIFT + CANCEL brings the notes back
}
#[test] fn the_cant_undo_question_draws_its_first_line() {
    // "Can't undo. Delete 24 notes?" in TEXT, then "OK deletes, Cancel keeps" in DIM, in the box
    // `draw_question` draws for them
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- undo cut_cost`. Expected: the new tests FAIL to build
  or FAIL.

- [ ] **Step 3: Implement S8 and S9**

  - `budget.toml` gains, after `note_ram`, `undo_blocks = 3_846` with the comment "The most blocks
    of the note memory that an undo holds before a cut asks first: a quarter of its 15,384."
  - `cut_cost` walks the tree as `remove_in` does: a leaf with a taken note in the range counts 2
    and 1 for each such note's curve, an index counts 2 when its reached children counted any.
    `undo_cost` sums it as `doomed` sums its counts: from `Key::at(bars, 0)` on the current
    pattern's four trees for a length, and for a signature each tree of each pattern from its first
    note, taking the notes whose `place` is at or past the new bar's ticks.
  - The pickers' OK asks `DeleteNotes` with `undoable` when `undo_cost` is at most `UNDO_BLOCKS` and
    the free blocks are at least it plus `RESERVE`; with no note cut it calls `reshape` with `keep`
    true. The question's OK passes `undoable` as `keep`.
  - `reshape` calls `changes` first and `forget` after it when `keep` is false, then sets the record
    and calls `send_meter`, then starts the removal as built. `going` covers the removal, so its
    edits join the change.
  - `undo` also swaps each pattern's length and the signature with the kept ones, and calls
    `send_meter` when the current pattern's length or the signature changed.
  - `draw` writes "Can't undo. " before "Delete 24 notes?" when `undoable` is false.

- [ ] **Step 4: Run every core test**

  Run: `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Undo groovebox length and signature changes and ask before a cut too big to keep"`

---

### Task 4: Running out of memory, and deleting sounds

**Files:**

- Modify: `src/control/undo.rs`, `src/control/steps.rs`, `src/control/held.rs`,
  `src/control/record.rs`, `src/control/bars.rs`, `src/control/pool.rs`, `src/control/mod.rs`,
  `src/control/tests/undo.rs`.

**Interfaces:**

- **Consumes:** `changes`, `forget`, `kept`, `open` (Task 2); `next_removal` (Task 3).
- **Produces:** `room` (Shared formats). Plan 4's erase and paste check their room with it.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn a_pass_short_of_room_drops_its_undo_and_says_undo_lost() {
    // recording, a hit goes in; `fill_until(RESERVE - 1)`; the next note goes in, said "Undo
    // lost" in RECORD; REC off; SHIFT + CANCEL: "Nothing to undo"
}
#[test] fn a_pass_still_short_once_its_undo_is_gone_is_full() {
    // as above with no room even then: "Full" as built and nothing more stored
}
#[test] fn pressure_short_of_room_drops_the_passs_undo_before_its_curve() {
    // recording, a hit went in, `fill_until(RESERVE)`: the next note's first pressure starts its
    // curve once the pass's undo gave way, with "Undo lost"
}
#[test] fn the_kept_version_of_an_ended_action_gives_way_without_a_word() {
    // CANCEL removes a chord whose old tree only the kept version holds; memory filled until only
    // those blocks would bring it to RESERVE: a tap goes in, no "Undo lost" and SHIFT + CANCEL
    // takes back the tap
}
#[test] fn a_tap_still_short_is_refused_with_not_enough_memory() {}
#[test] fn a_strip_turn_short_of_room_drops_the_holds_undo() {
    // step 5 held, Velocity -1 went in, memory filled: the next click goes in with "Undo lost"
}
#[test] fn a_removal_short_of_room_drops_the_length_changes_undo() {
    // the question opened undoable, memory then filled by hand, OK: the cut finishes, "Undo lost",
    // and SHIFT + CANCEL says "Nothing to undo"
}
#[test] fn deleting_a_sound_empties_undo_and_redo() {
    // a note of Syn 2 tapped and undone, so only the redo holds it: DELETE on POOL asks "Delete
    // Syn 2?" with "On 1 pad" and no note count; OK: SHIFT + CANCEL says "Nothing to undo"; the
    // same with the note in the undo version
}
#[test] fn remove_unused_empties_undo_and_redo() {}
#[test] fn a_sound_deleted_while_recording_leaves_the_pass_without_undo() {
    // REC on, a hit of Syn 1, Syn 2 deleted on POOL, another hit, REC off: "Nothing to undo"
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- undo`. Expected: the new tests FAIL.

- [ ] **Step 3: Implement S10 and S11**

  - `room`: with fewer than `blocks` free, a kept version goes (`forget`) when `open` is false, or
    when it is true and some kept tree differs from the live one, then with "Undo lost"; it answers
    whether `blocks` are free after.
  - It takes the place of the `store.free() < RESERVE` checks in `enter_note`, `turn_held`,
    `toggle_held`, `recorded` (both: the curve's and the note's) and `next_removal`'s `short`;
    `pressure` calls it with `RESERVE + 1` before `Curve::start`.
  - `delete_sound` calls `forget` first and swaps trees with `replace`; the OK of REMOVE UNUSED
    calls `forget` first. The `shortcut:` comment in `delete_sound` reads: "a delete whose copies
    need more blocks than are free even once undo gave way panics; make it run in steps that wait
    for reports, as a length change's removal does, if a project can be that full".

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Let groovebox undo give way when the note memory runs out and empty it on a sound's delete"`

---

### Task 5: The scene, the gallery, the changeset and a look

**Files:**

- Create: `scenes/undo.scene`, `.changeset/groovebox-undo.md`.
- Modify: `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

**What the scene does** (Workflow B's "undo and redo"; Project model's drift scene "a deleted sound
with notes in undo"; through the panel only, each frame named in the scene's comments):

- `undo.scene`, on the factory project's T1: Kick on steps 1, 5, 9 and 13, Hat on 3, 7, 11 and 15,
  each a tap; SHIFT + CANCEL (frame: STEP without the last hat, "Undo" in the header) and again (the
  hat back); PLAY; REC on, Snare hits over a bar, REC off; SHIFT + CANCEL (the snares gone in the
  audio); REC on, two hits, SHIFT + CANCEL, one more hit, REC off; PATTERN's Bars page: LENGTH 2,
  Snare on step 5 of bar 2, LENGTH 1 after "Delete 1 note?", SHIFT + CANCEL while playing (bar 2
  back at the next bar line); STOP; Cowbell on step 16, SHIFT + CANCEL, POOL, DELETE of Cowbell and
  OK, SHIFT + CANCEL (frame: POOL with "Nothing to undo").

- [ ] **Step 1: Write the scene**
- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: PASS: every scene
  plays the same natively and in both `.wasm` builds. No earlier scene's frames or `expect-audio`
  change (S13): stop and report any that does. The core builds within the working memory budget.

- [ ] **Step 3: The gallery**

  `states.ts` gains "STEP after an undo" and "POOL with nothing to undo". `gallery.test.ts` lists
  `undo` among the scenes whose every frame has a state.

  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Added undo and redo to the groovebox: SHIFT + CANCEL takes back the last change to the notes, a
whole recording pass or a length change included, and a second press puts it back.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox undo scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: undo and redo of taps, a hold, the panel and a
  take, undo while recording and a length cut undone while playing. What the owner changes is built,
  re-blessed as in Step 2 and committed; nothing changed: no commit.
