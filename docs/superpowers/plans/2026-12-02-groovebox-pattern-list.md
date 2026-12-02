# Groovebox Pattern List Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 2 of 4 for Milestone 5 ("Keep it"). Plan 1 was switching patterns, plan 3 is saving and
opening, plan 4 the PROJECT screen. This plan is written against `5f45f265`: plan 1 built, with its
Task 5b and final fixes, not pushed.

**Goal:** PATTERN's Patterns page lists New and every pattern, up to 999. NEW adds a pattern, and a
pattern's picker switches to it, copies it, pastes over it, clears it or deletes it, the ones after
a deleted pattern moving up a number. Clear, paste and delete are undoable, and deleting the playing
pattern lets it play to its end first.

**Architecture:**

- **Patterns live in 999 fixed slots** in working memory, as the 16 do now. A separate list holds
  the slots in list order, so a pattern's number is its place in the list and its slot never
  changes. The current, playing, waiting and ended patterns, takes, trims, removals and a waiting
  paste name slots, so renumbering moves none of them, and a deleted pattern that still plays out
  keeps its slot until nothing names it.
- **The undo's kept version copies all slots and the list,** so undoing a delete brings the pattern
  back at its number. NEW adds its pattern to both lists, as a switch already patches the kept
  version (plan 1, S18).
- **One rule settles every list change** (a delete, an undo, a redo): a waiting pattern that left
  the list stops waiting; a playing one that left it plays out while the pattern now at its number
  waits; a current one that left it while stopped is replaced by the pattern now at its number.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md), the main spec: "Patterns and the
  project", "The PATTERN screen", "Switching patterns", "Undo", "Erasing and clearing", "Copying".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "The project and its
  parts" (internal numbers, "changed", note count), "One pool of equal blocks", "Undo, the clipboard
  and running out of memory".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header", the PATTERN screen's lists, "A
  picker", "A question", `pattern-patterns.png`.
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "Pickers and questions", the
  kept cursor of each page.
- The saved EP-133 guide (`modes.txt`, `workflow.txt`, `whats-new.txt`): 99 fixed patterns per
  group, SHIFT + GROUP A finds the next empty one, a double tap of COPY copies a pattern; no delete
  and no renumbering. Its OS notes say a single track's paste "no longer shortens the destination
  pattern", so a whole pattern's paste does set the length.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have. A part of the final design that needs a later
feature comes with that feature (see "Not in this plan").

### The owner's answers

| #   | Point                        | Answer (2026-12-02)                                                                                                                                                                                                                                                                      |
| --- | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Deleting patterns 1 to 16    | Everything is possible from the menus; the step buttons are only shortcuts. Every pattern can be deleted: the ones after it move up a number, and while fewer than 16 are left an empty pattern is added at the end, so SHIFT + step always has 16                                       |
| 2   | Deleting the playing pattern | It leaves the list at once but plays to its end; then the pattern that took its number plays, as after a switch. Notes recorded into it before its end go with it. Stopped, the pattern now at its number (or the last) becomes current. Deleting the waiting pattern cancels its switch |
| 3   | Undo of a delete             | Undoable, as CLEAR and PASTE: the pattern comes back at its number with its notes and length, the ones after it move back down, an empty pattern added for 16 goes away. If it still plays out its pass, it plays on. Too big for undo asks "Can't undo. Delete pattern 5?"              |
| 4   | Undo only while stopped?     | Raised by the owner and taken back: undo works while playing, as built                                                                                                                                                                                                                   |
| 5   | The list while stopped       | The current pattern's row ends in "current" where "playing" would be                                                                                                                                                                                                                     |
| 6   | How many patterns            | At most 999, kept in working memory where the 16 are now; working memory grows by about 64 KB                                                                                                                                                                                            |

### Settled by the specs or the code

| #   | Point                  | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| --- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| S1  | Slots                  | `Project::patterns` holds `budget::PATTERNS` (999) slots and `Project::list` the listed ones in order. Position n (from 0) is "Pattern n+1", "P" n+1 in the header and SHIFT + step n+1 below 16. A pattern keeps its slot from NEW (or a new project) on. Current, playing, waiting, ended, takes, trims, removals and a waiting paste name slots                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| S2  | Letting go of a slot   | After every event the control part lets go of the trees of each slot that is not listed and that nothing in S1 names (`let_go`, with `unreported`). NEW and the refill take the lowest slot that neither the list nor the kept version's list has and that nothing names, so undo never finds its slot taken                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| S3  | Internal numbers       | Project model: each pattern carries `number`, never changed and never reused: 1 to 16 for a new project's, then `next_number` for NEW and the refill. Undo brings a deleted pattern back with its number. Not shown; plan 3 saves by it. NEW past number 65,535 does nothing (`shortcut:` comment: a project that made 65,535 patterns gets no more; widen `number` to `u32` if one ever does)                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S4  | Memory                 | Answer 6: `budget.toml` gains `patterns = 999`; `working_memory` grows by 65,536 bytes to 2,162,688. The kept version copies all 999 slots and the list (about 30 KB each)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S5  | Note counts            | Look's rows and the questions count a pattern's notes: `Pattern::notes`, kept by `counted` (every add and remove goes through it) and by `delete_sound`, which counts each listed pattern's removed notes off it. The patterns' and the sounds' counts cover listed patterns only: a delete counts its pattern's notes off, `counted` does nothing for a slot that is not listed (hits into a pattern playing out), and an undo or redo counts a pattern that leaves or rejoins the list off or on                                                                                                                                                                                                                                                                                                                                               |
| S6  | The Patterns page      | PAGE + 3 on PATTERN, "Patterns", header "Pattern Patterns" (as the picture), no items, strip empty. Rows: "New", then "Pattern n" with, dim at the right, "4 bars 120 notes" ("1 bar", "1 note"), or "empty" for a pattern with no notes, whose whole row is dim; then two spaces and "playing" (the playing pattern while playing), "queued" (the waiting one) or "current" (the current one while stopped, answer 5). As many rows and the same scrolling as POOL                                                                                                                                                                                                                                                                                                                                                                              |
| S7  | Its cursor             | Workflow A: each page keeps its cursor while the project is open, starting on New. NEW leaves it on New. DELETE moves it to the row above, as on POOL. A list made shorter by an undo keeps it on its last row                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S8  | The picker             | OK on a pattern opens a picker of five rows, "Switch", "Copy", "Paste", "Clear", "Delete", the same for every pattern (answer 1's rule)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S9  | SWITCH and NEW         | SWITCH acts as SHIFT + step on that pattern (plan 1 S2). NEW adds an empty 1-bar pattern, never changed, at the end of the list and of the kept version's list (it is no action, as a switch), then switches to it. Both, and OK on Delete's question, do nothing while the waiting switch is set (plan 1 Task 5b). With 999 listed, NEW changes nothing and says "999 patterns at most" in red, as "Pool full"                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| S10 | A held step            | While a step is held, OK on New and on Switch, Paste, Clear and Delete does nothing: the step's action is still going, as SHIFT + CANCEL and SHIFT + step then do nothing                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S11 | COPY                   | The clipboard holds the pattern's four trees and its length; "Pattern 3 copied" in the accent. A pattern with no notes says "Nothing to copy" and keeps the clipboard (Workflow B)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| S12 | PASTE                  | A pattern is its notes and its length (Workflow B), so the pattern takes the copied length and four tracks. Each track shares the copied tree less the notes whose place lies past a bar's end under the current signature, as a track paste from a longer pattern does; all or nothing for memory, as every paste; one action. Only a pattern with notes asks: "Paste on pattern 3?", "120 notes" (those it replaces), "OK pastes, Cancel keeps"; "Can't undo. Paste on pattern 3?" when they are over the undo budget. With no pattern copied: "Nothing to paste" in the accent. SHIFT + COPY with a pattern copied pastes it into the current pattern the same way. A new length of the playing pattern goes to both sequencers (`send_meter`), of the waiting one into its switch (`requeue`), neither while the switch is set, as undo does |
| S13 | CLEAR                  | "Clear pattern 3?", "120 notes", "OK clears, Cancel keeps"; "Can't undo. Clear pattern 3?" over the undo budget alone, as a track's clear (empty trees copy nothing). A pattern with no notes asks nothing and nothing happens. Length and "changed" stay; one action                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S14 | DELETE's question      | Always asks, as a sound's delete: "Delete pattern 17?", "120 notes" (left out when it has none), "OK deletes, Cancel keeps"; "Can't undo. Delete pattern 17?" when its four trees are over the undo budget                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S15 | Joining an action      | CLEAR, PASTE and DELETE join an open action as a track's clear does (`changes`): during a recording pass, one undo takes back the pass with them                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| S16 | Deleting while stopped | Answers 1 and 2: the ones after move up; under 16 the refill is added as part of the delete. A deleted current pattern is replaced by the pattern now at its number, or the last, as a switch while stopped (`switch_pattern`, so a fresh pattern takes the deleted one's length, plan 1 S6)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| S17 | Deleting what waits    | Answer 2: the switch is dropped. While the playing pattern plays out (S18), the pattern now at the deleted one's number waits instead                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S18 | Deleting what plays    | Answer 2: its slot keeps playing; unless a pattern waits already, the pattern now at its number (or the last) waits, a stand-in switch (`stand_in`). The current pattern becomes the waiting one; no row says "playing"; hits and held notes that land in it go with it. At the takeover the current pattern follows as always                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S19 | Undo and redo          | Answer 3: the kept list comes back. A pattern that leaves the list by an undo or a redo is handled as deleted (S16 to S18). A playing pattern listed again while its stand-in switch waits drops that switch and plays on, unless the switch is set. While the switch is set `settle` leaves it alone (`shortcut:` comment: an undo or redo within ~21 ms of a switch that takes the waiting pattern out of the list lets it take over and play on unlisted until the next switch; settle it at the takeover if anyone meets it)                                                                                                                                                                                                                                                                                                                 |
| S20 | Following              | The current pattern follows the playing one while that is listed, else the waiting one (`follow_pattern`)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |
| S21 | Header and lights      | "P" and the current pattern's number; "→" and the waiting one's unless it is the current one (S18), up to "P999→998". Under SHIFT steps 1 to 16 show positions 1 to 16; a playing or waiting pattern from 17 on lights no step                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S22 | Versions               | Plan 1 S14: versions go only to the playing and the waiting slot. A delete, clear or paste of any other pattern changes the project and sends nothing                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |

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
  within `working_memory` (`device.rs` checks it at compile time; 5,976 bytes were left before this
  plan, and Task 2 raises it).
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only with `-- --test-threads=1`. A run stopped for low memory is simply run again.
- At 120 BPM in 4/4 a tick is 12.5 samples, a sixteenth 480 ticks (6,000 samples), a bar 7,680 ticks
  (96,000 samples).
- In this plan "slot" is an index of `Project::patterns` and "position" an index of `Project::list`,
  both from 0. Every `u8` that names a pattern becomes a `u16` slot.

## Review Focus

- **Deleting a pattern before the one that plays:** the music, the screen and every waiting change
  must stay on the same pattern while its number drops, and a held note or a late hit must land in
  the pattern it was played in. Task 6.
- **Undo and redo of a delete with NEW in between:** the deleted pattern returns at its number, the
  refill goes, NEW's pattern stays last, and no slot is handed out twice. Task 6.
- **Deleting the playing pattern while recording:** hits until its end go with it, nothing panics,
  and recording carries on into the pattern that takes over. Task 7.
- **Memory after a delete:** the deleted pattern's blocks stay while undo can bring it back and come
  free once the undo lets go and the audio part is past them. Task 6 checks `ready`.
- **A pasted pattern of another length while playing, or after a signature change:** the meter and
  the waiting switch follow the new length, notes past a bar's end are dropped and drawing does not
  panic. Task 4.

## Not in this plan

- Saving each pattern's record (number, position, length, "changed", note count) and the current
  pattern by internal number: plan 3.
- The PROJECT screen: plan 4.

## Shared formats

### The budget (`packages/groovebox-core/budget.toml`)

```toml
working_memory = 2_162_688
# The most patterns a project lists (owner's choice, 2026-12-02).
patterns = 999
```

### The project (`src/project/mod.rs`)

```rust
pub struct Pattern {
    pub bars: u16,
    pub tracks: [Tree; 4],
    pub changed: bool,
    /// Its internal number, from 1: never changed and never reused in the project (S3).
    pub number: u16,
    /// Its notes on all four tracks (S5).
    pub notes: u32,
}

/// The listed patterns' slots in list order (S1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternList {
    slots: [u16; budget::PATTERNS],
    len: u16,
}

impl PatternList {
    pub fn len(&self) -> u16;
    /// # Panics
    /// When `position` is not below `len`.
    pub fn slot(&self, position: u16) -> u16;
    pub fn position(&self, slot: u16) -> Option<u16>;
    pub fn slots(&self) -> impl Iterator<Item = u16> + '_;
    /// # Panics
    /// When the list holds `budget::PATTERNS`.
    pub fn push(&mut self, slot: u16);
    /// Takes out the pattern at `position`; the ones after it move up.
    pub fn remove(&mut self, position: u16) -> u16;
}

pub struct Project {
    // ... as now, but:
    /// Every slot: the listed patterns, those a pattern still plays out of or a kept version
    /// lists, and free ones (S1, S2).
    pub patterns: [Pattern; budget::PATTERNS],
    pub list: PatternList,
    /// The internal number the next new pattern takes.
    pub next_number: u16,
    /// The current pattern's slot.
    pub pattern: u16,
}
```

`Project::new` lists slots 0 to 15 with numbers 1 to 16, every slot 1 bar, empty and unchanged,
`next_number` 17 and the current slot 0.

### The control part (`src/control/`)

```rust
// In `Control`, every pattern named by its slot:
playing: u16,
queued: Option<u16>,
ended: Option<(u16, u64)>,
/// Whether the waiting pattern only waits because the playing one left the list (S18).
stand_in: bool,
clip: Option<Clipboard>,

// `Take::pattern`, `Trim::pattern`, the removals' pattern and `counted`, `copy`, `switch_pattern`
// and the steps' functions take `u16` slots.

// In `undo::Kept`:
pub patterns: [Pattern; budget::PATTERNS],
pub list: PatternList,

// In `clipboard.rs`:
/// What the clipboard holds: notes of a track's tree, or a whole pattern (S11).
pub(super) enum Clipboard {
    Notes(Clip),
    Pattern { tracks: [Tree; 4], bars: u16 },
}
// `Paste` gains:
/// A whole pattern's paste into this slot (S12); none pastes notes on the current track.
pub(super) into: Option<u16>,

// In `view.rs`:
Picker::Pattern(u16)           // the slot; Switch, Copy, Paste, Clear, Delete
Question::Pattern { action: PatternAction, slot: u16, count: u32, undoable: bool }
pub enum PatternAction { Paste, Clear, Delete }

// In `ui/list.rs`'s `Row`:
/// Whether the text is dim too, as an empty pattern's (S6).
pub dim: bool,
```

## File structure

- `budget.toml`: `patterns`, `working_memory`.
- `src/project/mod.rs`: `Pattern::number` and `notes`, `PatternList`, the slots.
- `src/control/patterns.rs` (new): the Patterns page's rows and keys, NEW, the picker's actions,
  `delete_pattern`, `clear_pattern`, `settle`, `let_go`, `fresh_slot`.
- `src/control/view.rs`, `src/control/pages.rs`, `src/control/draw.rs`, `src/ui/list.rs`: the page,
  the picker, the questions, the header, dim rows.
- `src/control/clipboard.rs`: `Clipboard`, a pattern's copy and paste.
- `src/control/undo.rs`: the kept list.
- `src/control/switch.rs`, `src/control/mod.rs`, `src/control/lanes.rs`, `src/control/pool.rs` and
  the other control modules that name patterns: `u16` slots, positions for SHIFT + step, the lights,
  `follow_pattern`, the bindings.
- Tests: `src/project/mod.rs` (its module), `src/ui/list.rs` (its module),
  `src/control/tests/patterns.rs` (new), the existing control tests for the new fields.
- `scenes/pattern-list.scene` (new), `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`, `.changeset/groovebox-pattern-list.md`.

---

### Task 1: The specs record the decisions

**Files:**

- Modify: `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-02-groovebox-foundation-design.md`.

- [ ] **Step 1: Workflow B**

  - "Patterns and the project": "Patterns are unlimited, bounded only by memory" becomes "**A
    project lists up to 999 patterns (owner's choice, 2026-12-02).** Patterns 1 to 16 are always
    there, empty to begin with: deleting one of 16 adds an empty pattern at the end. NEW on the
    PATTERN screen adds 17, 18 and so on."
  - "The PATTERN screen", replace the DELETE bullet: "**DELETE** removes it, after a question, and
    the ones after it move up a number; while fewer than 16 are left an empty pattern is added at
    the end, so SHIFT + step always finds 16. Every pattern can be deleted, as the list can do
    everything and the step buttons are only shortcuts **(owner's choice)**. Deleting the playing
    pattern lets it play to its end, then the pattern that took its number plays, as after a switch;
    notes recorded into it meanwhile go with it. Deleting the waiting pattern cancels its switch;
    while stopped, the pattern now at the current one's number becomes current **(owner's choice)**.
    The number shown is a pattern's position; each pattern also carries an internal number that
    never changes and is never reused (Project model)." Add the questions of S12 to S14 and "OK on
    NEW ... (my call); with 999 patterns it says "999 patterns at most"".
  - "Undo", the list of actions: add "a pattern's paste, clear or delete". After "Notes only." add:
    "A deleted pattern comes back at its number with an undo, the ones after it moving back down,
    and plays on if it was still playing out its pass **(owner's choice)**."
  - "Copying", "Where a paste lands": "a whole pattern, from PATTERN's picker or SHIFT + COPY,
    replaces the pattern with the copied length and notes; notes past a bar's end under the current
    signature are dropped".

- [ ] **Step 2: Project model**

  - "The project and its parts", Patterns: add "A project lists at most `patterns` (999) of them, a
    budget-profile number, held in working memory".
  - "One pool of equal blocks": drop "pattern records" from what the pool holds and the sentence
    "patterns 1 to 16 together use half a block while empty"; an empty pattern uses no block.
  - "Undo, the clipboard and running out of memory": the kept version holds the list of patterns
    too, so an undo brings back a deleted pattern; a pattern's delete counts its four trees against
    the undo budget as a clear does.

- [ ] **Step 3: Look**

  - "The header": "P3→4 while pattern 4 is queued; while the waiting pattern is the current one,
    only P4".
  - The PATTERN screen's Patterns page (around "the Patterns page lists New"): the rows of S6, with
    "current" for the current pattern while stopped **(owner's choice)**.
  - "A question": the pattern questions of S12 to S14.

- [ ] **Step 4: Foundation**

  The budget profile's list gains "the most patterns a project lists, `patterns` (999, owner's
  choice)".

- [ ] **Step 5: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the four specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox pattern list decisions in the specs"`

---

### Task 2: 999 slots and the list

**Files:**

- Modify: `packages/groovebox-core/budget.toml`, `src/project/mod.rs`, `src/control/undo.rs`,
  `src/control/lanes.rs` (`counted`), `src/control/pool.rs` (`delete_sound`),
  `src/control/switch.rs`, `src/control/mod.rs` (fields, SHIFT + step, `lights`),
  `src/control/draw.rs` (`transport`), every control module and test that names a pattern by `u8`.
- Test: `src/project/mod.rs`, `src/control/tests/patterns.rs` (new, `mod patterns` in
  `src/control/tests.rs`).

**Interfaces:**

- Produces: `Pattern::number`, `Pattern::notes`, `PatternList` and its methods, `Project::list`,
  `Project::next_number`, `budget::PATTERNS`; `u16` slots in `Control::playing`, `queued`, `ended`,
  `Project::pattern`, `Take::pattern`, `Trim`, the removals and
  `fn counted(&mut self, pattern: u16, track: u8, sound: SoundNumber, change: i32)`; `Kept::list`.

- [ ] **Step 1: Write the failing tests**

```rust
// src/project/mod.rs
#[test]
fn a_new_project_lists_16_patterns_numbered_1_to_16() {
    // `Project::new()`: `list.len()` 16, `list.slot(n) == n` and `patterns[n].number == n + 1`
    // for n below 16, `next_number` 17, every slot 1 bar, empty, unchanged, 0 notes.
}

#[test]
fn a_pattern_list_keeps_its_order_through_removes_and_pushes() {
    // From the new list: `remove(2)` returns 2 and slot 3 is at position 2; `push(40)` puts 40 at
    // position 15; `position(40) == Some(15)`, `position(2) == None`.
}
```

```rust
// src/control/tests/patterns.rs
//! The PATTERN screen's Patterns page: NEW, SWITCH, COPY, PASTE, CLEAR and DELETE of whole
//! patterns. At 120 BPM in 4/4 a bar is 96,000 samples.

#[test]
fn each_pattern_counts_its_notes() {
    // Taps add 3 Kick notes on pattern 1's T1 and 2 on T2: `patterns[0].notes` is 5. A tap
    // removing one: 4. SHIFT + step 2, one tap: `patterns[1].notes` 1. Deleting Kick on POOL
    // (`delete_sound`): pattern 1 keeps T2's 2, pattern 2 has 0.
}

#[test]
fn shift_and_a_step_reach_the_pattern_at_that_place_in_the_list() {
    // Notes on slot 1 by `put`. The list rebuilt by hand with slot 1 moved last
    // (`list.remove(1)`, `list.push(1)`): SHIFT + step 2 stopped switches to slot 2
    // (`project.pattern == 2`) and the header reads "P2"; with SHIFT held the step lights are 2
    // (playing) and 16 (slot 1's notes).
}
```

- [ ] **Step 2: Run them to see them fail**

  Run:
  `cargo test -p groovebox-core --lib -- a_new_project_lists a_pattern_list control::tests::patterns`.
  Expected: FAIL to compile.

- [ ] **Step 3: Implement**

  - The budget entries of "Shared formats"; `Pattern`, `PatternList` and `Project` as there.
  - `counted` adds `change` to its pattern's `notes` (with `checked_add_signed`, as the sound's
    count) and does nothing for a slot that is not listed (S5). `delete_sound` removes the sound's
    notes from every slot's trees and counts those of each listed pattern off it.
  - `Kept` copies `patterns` and `list`; `undo` restores each slot of the kept list as now, then the
    list.
  - Every pattern index becomes a `u16` slot (Global Constraints). SHIFT + step n switches to
    `list.slot(n)`; the SHIFT lights test `list.slot(0..16)`; `transport` writes
    `list.position(slot) + 1` for the current and the waiting pattern.
  - Raise `working_memory` as "Shared formats"; `the_device_fits_the_working_memory` must pass. Stop
    and report if the device does not fit.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings. Every earlier test passes once its `Pattern` literals gain `number`
  and `notes` and its pattern indices are `u16`; stop and report one that needs more.

- [ ] **Step 5: Commit**

  `git commit -m "Keep groovebox patterns in 999 slots with a list"`

---

### Task 3: The Patterns page, SWITCH and NEW

**Files:**

- Create: `src/control/patterns.rs` (`mod patterns` in `src/control/mod.rs`).
- Modify: `src/control/pages.rs` (`PATTERNS` page), `src/control/view.rs` (`Picker::Pattern`),
  `src/control/mod.rs` (arrows and OK on the page, the picker's entries), `src/control/draw.rs` (the
  rows), `src/ui/list.rs` (`Row::dim`, and `dim: false` at every existing row).
- Test: `src/control/tests/patterns.rs`, `src/ui/list.rs`.

**Interfaces:**

- Consumes: Task 2's list; `switch_pattern(slot, ..)` (plan 1).
- Produces: `Picker::Pattern(u16)`; `fn fresh_slot(&mut self, store: &mut Store<'_>) -> Option<u16>`
  (takes the lowest free slot of S2, lets go of any trees it still holds and gives it an empty 1-bar
  unchanged pattern with `next_number`, which it raises; none with no free slot or no number left);
  `fn new_pattern(&mut self, sample, messages, versions, store)`.

- [ ] **Step 1: Write the failing tests**

```rust
// src/ui/list.rs
#[test]
fn a_dim_row_draws_its_text_dim() {
    // `Row { left: "Pattern 5", right: Some("empty"), alert: false, dim: true }`: the text's pixels
    // are `DIM`, as the label's.
}
```

```rust
// src/control/tests/patterns.rs

/// MENU + 9, then PAGE + 3: the Patterns page.
pub(super) fn on_patterns(rig: &mut Rig<'_>, sample: u64) { /* menu(9), page(3) */ }

#[test]
fn the_page_lists_new_then_every_pattern() {
    // Notes on pattern 1 (3 on T1, 1 bar) and pattern 3 (LENGTH 2 bars, 1 note), stopped on
    // pattern 1: the header is "Pattern Patterns"; the rows read "New", "Pattern 1" with
    // "1 bar  3 notes  current", "Pattern 2" "empty" dim, "Pattern 3" "2 bars  1 note", then
    // "Pattern 4" "empty" dim. PLAY, SHIFT + step 3: "Pattern 1" ends in "playing", "Pattern 3"
    // in "queued".
}

#[test]
fn ok_on_a_pattern_opens_its_picker() {
    // Down twice, OK: `Picker::Pattern(1)`, rows "Switch", "Copy", "Paste", "Clear", "Delete".
    // CANCEL closes it.
}

#[test]
fn switch_acts_as_shift_and_a_step() {
    // Stopped: Switch on Pattern 3 makes slot 2 current, "P3", the meter and versions of plan 1's
    // `stopped_shift_and_a_step_switch_at_once`. Playing: Switch on Pattern 2 sends `Queue` for
    // the end, "P1→2"; Switch on Pattern 2 again sends nothing; on Pattern 1 drops it.
}

#[test]
fn new_adds_a_pattern_and_switches_to_it() {
    // OK on New stopped: 17 listed, `list.slot(16)` slot 16 with number 17, current, header
    // "P17"; the cursor stays on New. A second New: 18, number 18. Playing: New waits as a switch.
}

#[test]
fn undo_keeps_a_pattern_new_added() {
    // A tap adds a note (an action), New, SHIFT + CANCEL: the note is gone and Pattern 17 is still
    // listed and current.
}

#[test]
fn new_with_999_patterns_says_so() {
    // The list filled to 999 by `fresh_slot` and `push`: New leaves 999 listed and says
    // "999 patterns at most" in `RECORD`.
}

#[test]
fn the_list_does_nothing_while_a_step_is_held() {
    // A step held: OK on New changes nothing, and Switch in a picker opened before changes
    // nothing.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::patterns ui::list`. Expected: FAIL.

- [ ] **Step 3: Implement**

  - `PATTERNS`, a `PageDef` named "Patterns" with no items, third in PATTERN's pages.
  - On it the arrows, − and + move the cursor over `list.len() + 1` rows and scroll it as POOL's
    (`moved`, `scrolled`, the page's own `Cursor`); OK on row 0 is NEW, on row n opens
    `Picker::Pattern(list.slot(n - 1))`.
  - The picker's rows and its Switch entry; Copy, Paste, Clear and Delete do nothing until Tasks 4
    to 6.
  - `new_pattern`: S9, S10; the new slot goes into `list` and, while one is kept, the kept version's
    list.
  - The rows of S6, drawn as POOL's with `draw_rows`; "current" while stopped, "playing" and
    "queued" while playing.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "List groovebox patterns on the PATTERN screen with NEW and SWITCH"`

---

### Task 4: Copying and pasting a pattern

**Files:**

- Modify: `src/control/clipboard.rs` (`Clipboard`, the pattern's copy, `Paste::into`, `next_paste`,
  `shift_copy`), `src/control/patterns.rs` (Copy, Paste), `src/control/view.rs`
  (`Question::Pattern`, `PatternAction`), `src/control/draw.rs` (the question), `src/control/mod.rs`
  (OK on the question).
- Test: `src/control/tests/patterns.rs`.

**Interfaces:**

- Consumes: Task 3's picker.
- Produces: `Clipboard`; `Question::Pattern { action, slot, count, undoable }` and `PatternAction`
  (Tasks 5 and 6 add Clear and Delete); `Paste::into`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn copy_holds_the_whole_pattern() {
    // Pattern 1 of 2 bars with notes on T1 and T2: Copy says "Pattern 1 copied" in `ACCENT` and
    // the clipboard is `Clipboard::Pattern` with its four trees and 2 bars. Copy on the empty
    // Pattern 2 says "Nothing to copy" and keeps it.
}

#[test]
fn paste_onto_an_empty_pattern_takes_its_length_and_notes() {
    // Copy Pattern 1, Paste on Pattern 4: no question; slot 3 has 2 bars, the same four trees
    // (shared, no block taken: `ready` unchanged), `notes` and the sounds' counts as pattern 1's,
    // `changed`. SHIFT + CANCEL: empty and 1 bar again.
}

#[test]
fn paste_onto_notes_asks_first() {
    // Pattern 4 with 3 notes: Paste asks "Paste on pattern 4?", "3 notes", "OK pastes, Cancel
    // keeps"; CANCEL keeps them; OK replaces them.
}

#[test]
fn paste_without_a_pattern_copied_says_nothing_to_paste() {
    // A COPY tap (a bar) then Paste on Pattern 4: "Nothing to paste" in `ACCENT`, nothing changes.
}

#[test]
fn shift_copy_pastes_a_copied_pattern_into_the_current_one() {
    // Copy Pattern 1, SHIFT + step 3, SHIFT + COPY on STEP: slot 2 holds pattern 1's trees.
}

#[test]
fn a_paste_into_the_playing_or_waiting_pattern_moves_the_meter() {
    // Playing the 1-bar Pattern 1: a 2-bar pattern pasted onto it sends both sequencers a 2-bar
    // `Meter` and four versions; with Pattern 2 waiting, a paste onto Pattern 2 sends its `Queue`
    // again with 2 bars and four queued versions.
}

#[test]
fn a_paste_after_a_signature_change_drops_what_no_longer_fits() {
    // Pattern 1 in 4/4 with notes on beats 1 and 4, copied; SIGNATURE 3/4; Paste on Pattern 2:
    // only beat 1's note is there, and `notes` is 1.
}

#[test]
fn a_paste_too_big_for_undo_asks_cant_undo() {
    // Pattern 4's T1 filled until its `cut_cost` is over `UNDO_BLOCKS`, as `copy.rs`'s
    // over-budget paste test fills one: Paste asks "Can't undo. Paste on pattern 4?"; OK pastes
    // and SHIFT + CANCEL then says "Nothing to undo".
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::patterns`. Expected: FAIL.

- [ ] **Step 3: Implement**

  - `Clipboard` replaces `Option<Clip>` in `Control::clip`; the existing notes code matches
    `Clipboard::Notes`, and `empty_clip_of` also empties a pattern clipboard that holds a note of
    the sound.
  - Copy: S11. Paste and SHIFT + COPY with a pattern copied: S12, asking per S12 or waiting as a
    `Paste` with `into: Some(slot)`, which `next_paste` builds as four shared track pastes, all
    built before any track takes its tree, so short of room nothing changes; then the slot takes the
    copied length and the meter or switch follows (S12).
  - The question, drawn by Look's rule for questions.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Copy and paste whole groovebox patterns"`

---

### Task 5: Clearing a pattern

**Files:**

- Modify: `src/control/patterns.rs` (`clear_pattern`), `src/control/view.rs`
  (`PatternAction::Clear`), `src/control/draw.rs`, `src/control/mod.rs`.
- Test: `src/control/tests/patterns.rs`.

**Interfaces:**

- Produces: `fn clear_pattern(&mut self, slot: u16, keep: bool, sample, versions, store)`: every
  track takes an empty tree (`edit`), its notes counted off (S13, S15).

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn clear_asks_and_empties_the_pattern() {
    // Pattern 2 of 2 bars, 3 notes: Clear asks "Clear pattern 2?", "3 notes", "OK clears, Cancel
    // keeps"; OK: four empty trees, 2 bars, `changed`, `notes` 0, the sounds' counts down.
    // SHIFT + CANCEL brings the notes back.
}

#[test]
fn clear_of_an_empty_pattern_asks_nothing() {
    // Clear on the empty Pattern 5: no question, nothing sent.
}

#[test]
fn clear_of_the_playing_pattern_sends_empty_versions() {
    // Playing Pattern 1 with notes: OK on the question sends four versions of `Tree(None)`.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::patterns`. Expected: FAIL.

- [ ] **Step 3: Implement** S13 and S15, the undo budget counted as `ask_clear` counts a whole
      track's, summed over the four trees.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Clear whole groovebox patterns"`

---

### Task 6: Deleting a pattern, its undo and the slots

**Files:**

- Modify: `src/control/patterns.rs` (`delete_pattern`, `settle`, `let_go`), `src/control/view.rs`
  (`PatternAction::Delete`), `src/control/draw.rs`, `src/control/mod.rs` (OK on the question,
  `let_go` after every event), `src/control/undo.rs` (`settle` after an undo or redo).
- Test: `src/control/tests/patterns.rs`.

**Interfaces:**

- Consumes: `fresh_slot` (Task 3), `switch_pattern` and `requeue` (plan 1).
- Produces:
  - `fn delete_pattern(&mut self, slot: u16, keep: bool, sample, messages, versions, store)`: S15,
    S16, answer 1, then `settle`.
  - `fn settle(&mut self, before: PatternList, sample, messages, versions, store)`: after the list
    changed from `before`, S16 and S17 for a current or waiting pattern that left it, the pattern
    "at its number" being `list.slot(before.position(slot).min(list.len() - 1))`. Task 7 adds S18
    and S19's stand-in.
  - `fn let_go(&mut self, store: &mut Store<'_>)`: S2.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn delete_asks_and_the_ones_after_move_up() {
    // Two NEWs (18 listed), Pattern 2 with 3 notes: Delete asks "Delete pattern 2?", "3 notes",
    // "OK deletes, Cancel keeps"; OK: 17 listed, "Pattern 2" is slot 2 (number 3), no refill. The
    // cursor is on the row above.
}

#[test]
fn deleting_one_of_16_adds_an_empty_pattern_at_the_end() {
    // Delete Pattern 5: 16 listed, position 15 a fresh slot (16) with number 17, empty, 1 bar.
}

#[test]
fn deleting_an_empty_pattern_asks_without_a_count() {
    // "Delete pattern 6?", then "OK deletes, Cancel keeps".
}

#[test]
fn stopped_deleting_the_current_pattern_makes_the_one_at_its_number_current() {
    // Current Pattern 3 (2 bars) deleted: current is slot 3, "P3", the meter and versions of a
    // switch while stopped; slot 3, never changed, took 2 bars. Current Pattern 16 deleted: the
    // refill is the last and becomes current.
}

#[test]
fn deleting_a_pattern_before_the_playing_one_keeps_the_music() {
    // Playing Pattern 5 (slot 4): Delete Pattern 2: nothing is sent, `playing` is 4, the header
    // reads "P4", and SHIFT + step 4 then sends nothing (the playing pattern's step).
}

#[test]
fn deleting_the_waiting_pattern_cancels_its_switch() {
    // Playing Pattern 1, Pattern 3 waiting: Delete Pattern 3 sends `Queue { meter: None }`, the
    // header reads "P1".
}

#[test]
fn undo_puts_a_deleted_pattern_back_and_takes_the_refill_away() {
    // Pattern 2 with 3 Kick notes deleted: Kick's `notes` drop by 3. New (17 listed, its slot 17,
    // number 18), SHIFT + CANCEL: Pattern 2 is slot 1 with its notes and number 2, Kick's count is
    // back, the refill is gone, Pattern 17 is slot 17; SHIFT + CANCEL again deletes it with a
    // refill and Kick's count drops again.
}

#[test]
fn a_slot_is_not_handed_out_while_undo_can_bring_it_back() {
    // Pattern 2 deleted (the refill takes slot 16): New takes slot 17, never slot 1. After a new
    // action lets go of the undo, the next New takes slot 1 with a new number.
}

#[test]
fn a_deleted_patterns_blocks_come_free_once_the_undo_lets_go() {
    // Pattern 2 with one note on each track (four blocks) deleted: `ready` unchanged. A tap on the
    // empty Pattern 1 (a new action, one block) and the report of its version (`applied`):
    // `ready` is 3 higher than before the delete.
}

#[test]
fn a_delete_too_big_for_undo_asks_cant_undo() {
    // As Task 4's: "Can't undo. Delete pattern 2?"; OK, then SHIFT + CANCEL says "Nothing to undo".
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::patterns`. Expected: FAIL.

- [ ] **Step 3: Implement**

  - `delete_pattern`, `settle` and `let_go` as their Interfaces say; `undo` takes the list before it
    restores, counts a pattern that leaves or rejoins the list off or on (S5) and calls `settle`
    with it.
  - The question per S14, the undo budget counted as Clear's.
  - The step loop calls `let_go` after every event, beside `follow_pattern`.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Delete groovebox patterns and renumber the list"`

---

### Task 7: Deleting the pattern that plays

**Files:**

- Modify: `src/control/patterns.rs` (`settle`), `src/control/switch.rs` (`follow_pattern`,
  `switched` clears `stand_in`, SHIFT + step clears it), `src/control/draw.rs` (`transport`, the
  rows), `src/control/mod.rs` (`stand_in`).
- Test: `src/control/tests/patterns.rs`.

**Interfaces:**

- Consumes: Task 6's `settle`.
- Produces: `Control::stand_in`; `settle` with S18 and S19.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn deleting_the_playing_pattern_plays_it_out_then_the_next() {
    // Playing Pattern 3 (slot 2, Kick on its steps), Delete Pattern 3 in its bar: `Queue` for its
    // end, four queued versions of slot 3, `playing` still 2, the header "P3" and the list's
    // "Pattern 3" (slot 3) "queued", no row "playing". The sequencer still plays slot 2's Kick to
    // the end; after the takeover slot 3 plays, slot 2's trees wait for the report, then come free
    // once the undo lets go.
}

#[test]
fn a_pattern_already_waiting_takes_over_from_the_deleted_one() {
    // Playing Pattern 3, Pattern 6 waiting: Delete Pattern 3 sends no message; the current
    // pattern is slot 5, the header "P5".
}

#[test]
fn hits_into_the_deleted_pattern_go_with_it() {
    // REC on, Pattern 3 deleted while playing, a hit before its end and a pad held across it: the
    // notes go into slot 2, which is not listed; after the takeover hits go into slot 3. Nothing
    // panics, drawing included.
}

#[test]
fn undo_before_the_end_keeps_the_deleted_pattern_playing() {
    // Delete Pattern 3 while playing, SHIFT + CANCEL before its end: `Queue { meter: None }`, the
    // header "P3", the list's "Pattern 3" "playing"; at the end slot 2 starts again.
}

#[test]
fn undo_after_the_end_only_brings_the_pattern_back() {
    // After the takeover SHIFT + CANCEL: Pattern 3 is slot 2 again, the music stays on slot 3,
    // the header "P4".
}

#[test]
fn deleting_the_waiting_one_while_the_deleted_one_plays_out_waits_on_the_next() {
    // Pattern 3 deleted while playing (slot 3 waits), then Delete Pattern 3 again (slot 3): slot
    // 4, now at that number, waits.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::patterns`. Expected: FAIL.

- [ ] **Step 3: Implement**

  - `settle` while playing: a playing slot that left the list with none waiting makes the slot at
    its number wait (`switch_pattern`) and sets `stand_in`; a waiting slot that left it while the
    playing one is unlisted makes the slot at its number wait; a playing slot listed again with
    `stand_in` drops the switch (`switch_pattern(playing)`) unless `switch_set`.
  - `follow_pattern`: S20. `switched` and every switch the user asks for clear `stand_in`.
  - `transport`: S21's "→".

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Let a deleted groovebox pattern play to its end"`

---

### Task 8: The scene, the gallery, the changeset and a look

**Files:**

- Create: `packages/groovebox-core/scenes/pattern-list.scene`,
  `.changeset/groovebox-pattern-list.md`.
- Modify: `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

**What the scene does** (through the panel only, each frame named in the scene's comments): on the
factory project's T1, Kick on steps 1, 5, 9 and 13 of pattern 1 by taps; MENU + 9, PAGE + 3 (frame:
the list while stopped, "Pattern 1 1 bar 4 notes current"); OK on Pattern 1 (frame: its picker);
Copy; Paste on Pattern 4; PLAY; Switch on Pattern 4 (frame: Pattern 1 "playing", Pattern 4 "queued",
the header "P1→4", as `pattern-patterns.png`); after the takeover, Delete on Pattern 1 (frame: the
question "Delete pattern 1?", "4 notes"); OK; STOP (frame: the list, Pattern 3 the old pattern 4,
"current", and the refill as Pattern 16). The audio of the passes is fingerprinted.

- [ ] **Step 1: Write the scene**

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: PASS: every scene
  plays the same natively and in both `.wasm` builds. No earlier scene's frames or `expect-audio`
  change; the 104 byte-only PNG re-encodes are restored as in the earlier plans. Stop and report any
  earlier frame or audio that does change. The core builds within the working memory budget.

- [ ] **Step 3: The gallery**

  `states.ts` gains "The Patterns page while stopped", "A pattern's picker", "The Patterns page with
  pattern 4 queued" (`approved: 'pattern-patterns.png'`), "The question deleting pattern 1" and "The
  list after deleting pattern 1". `gallery.test.ts` lists `pattern-list` among the scenes whose
  every frame has a state.

  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Added the pattern list to the groovebox: PATTERN's Patterns page lists up to 999 patterns, NEW adds
one, and a pattern's picker switches to it, copies it, pastes over it, clears it or deletes it. The
patterns after a deleted one move up a number, and undo brings a cleared, pasted or deleted pattern
back.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox pattern list scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: the list stopped and playing, NEW, copy and paste
  of a pattern, a clear and a delete with their undo, deleting the playing pattern. What the owner
  changes is built, re-blessed as in Step 2 and committed; nothing changed: no commit.
