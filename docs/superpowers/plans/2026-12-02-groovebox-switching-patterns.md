# Groovebox Switching Patterns Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 1 of 4 for Milestone 5 ("Keep it"). Plan 2 is the pattern list, plan 3 saving and opening, plan
4 the PROJECT screen. This plan is written against `7294207e`: Milestone 4 and the copy-regions
follow-up, built and pushed, and the arrow fix after it.

**Goal:** SHIFT + step n switches to pattern n of 1 to 16: at once while stopped, at the end of the
playing pattern while playing. While SHIFT is held the step buttons show which patterns have notes,
which plays and which waits. Recording carries on into the new pattern, and a hit just after a
switch or a length change still lands where it was heard.

**Architecture:**

- **Both sequencers hold a waiting pattern:** its four trees, sent as queued versions, and its
  meter, sent as a `Queue` message whose tick the control part picks where the playing pattern next
  starts bar 1. At that tick the waiting trees and meter take over, before anything else due there.
- **The sequencers keep the meter that ended** (`previous`), so a tick just before a switch or a
  length change is still placed in the bar and pattern that played it.
- **The control part tells three patterns apart:** the current one (`project.pattern`, shown and
  edited), the playing one (`playing`, what the sequencers play) and the waiting one (`queued`).
  They differ only around a switch. Versions go to the playing and the waiting pattern only.
- **At a takeover the control part sends the new pattern's four trees again** as ordinary versions,
  and lets go of the old trees after their reports, which come only once the audio part is past the
  switch.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md), the main spec: "Patterns and the
  project", "Switching patterns", "Following the music", "Live recording", "When a button acts",
  "Bindings", "What the header gains", "Testing".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "The project and its
  parts" (a pattern's "changed"), "One version per edit, at its own moment" (versions of a queued
  pattern), "Recording", "Undo, the clipboard and running out of memory".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header" (P3→4), "The lights" (SHIFT
  held), `step-queued-keys.png`.
- [Overview](../specs/2026-10-26-groovebox-core-browser-design.md): "Open points for planning", "A
  hit just after a change takes hold, while recording".
- The saved EP-133 guide (`modes.txt`, `buttons-and-combos.txt`): a pattern is picked by holding a
  group and pressing − and + or typing its number; nothing on when a switch takes hold, STOP, lights
  or recording. The OP-XY and OP-Z guides (researched 2026-12-02, report in that session's
  scratchpad, `te-pattern-switching.md`) are silent on these too; the OP-XY switches scenes at once
  by default and copies the current scene into an empty one.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have. A part of the final design that needs a later
feature comes with that feature (see "Not in this plan").

### The owner's answers

| #   | Point                      | Answer (2026-12-02)                                                                                                                                 |
| --- | -------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | STOP while a pattern waits | The waiting pattern becomes current at the stop, as any switch does while stopped; the next PLAY starts it                                          |
| 2   | A recorded hit at a switch | A note goes where the hit's time, less the output delay and quantized, lands: a hit just early for the switch lands on the new pattern's first step |
| 3   | Wider research             | Teenage Engineering's OP-XY and OP-Z only; both are silent on these points                                                                          |

### Settled by the specs or the code

| #   | Point                         | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| --- | ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | SHIFT + step n                | Workflow B: switches to pattern n. Stopped: at once. Playing, the count-in included: it waits for the playing pattern's next start of bar 1, which during the count-in is the pattern's start, so the new pattern is the one that starts after the clicks (as a length change made in the count-in takes hold at the start, Workflow B "Count-in")                                                                                                                                                                                                                                                                |
| S2  | Which step does what          | SHIFT + step acts at the step's press, as MENU + step does, so a switch asked for near the end is timed by the press. Playing: the waiting pattern's step does nothing; the playing pattern's step drops a waiting one; any other step replaces it. Stopped: the current pattern's step does nothing. SHIFT + step does nothing with a picker, a question or the NOTE panel open (Workflow A, as built) or a step held (a held step is a step on its own, Workflow B, so the combination is not one)                                                                                                              |
| S3  | When "the end" is             | The first start of bar 1 whose sample is a chunk past both the edit lead and the latest version's moment, so the audio part holds the waiting trees before it (`next_start`). A switch asked for less than about 21 ms before the end waits for the end after it, as a length change waits for the bar line after the lead                                                                                                                                                                                                                                                                                        |
| S4  | A length change while waiting | The switch moves to where the playing pattern now next starts bar 1: a shortening that wraps at its bar line switches there, a lengthening plays the new bars first. Every length or signature change, and an undo of one, sends the waiting switch again (`requeue`). At one tick a switch takes over before a waiting meter, which it drops with any meter after it                                                                                                                                                                                                                                             |
| S5  | A jump while waiting          | SHIFT + PLAY keeps the waiting pattern; its switch is timed again from the new run. PLAY while playing changes nothing, as built                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| S6  | A fresh pattern's length      | Workflow B: a pattern never changed takes the playing pattern's length when the switch to it is asked for. "Changed" (Project model) is set by a chosen length other than the current one and by a note added (every add goes through `counted` with a positive change); CLEAR and undo keep it                                                                                                                                                                                                                                                                                                                   |
| S7  | The view at a takeover        | Workflow B: following, the view moves to the new pattern (the bar playing). Not following, the cursor keeps its bar and step inside the new pattern's length, as after a length change (`send_meter` clamps). ROLL keeps its row and does not centre again: that happens only for another sound or track                                                                                                                                                                                                                                                                                                          |
| S8  | A held step or the panel      | Workflow B ("A step acts on what it showed when it went down"; the panel's view "stays on that bar until the panel is closed"): while a step is held or the NOTE panel is open, the current pattern, the screen and their edits stay on the pattern they were opened on; once the last step is let go and the panel closed, the current pattern becomes the playing one (`follow_pattern`)                                                                                                                                                                                                                        |
| S9  | An erase across a switch      | As through a jump (Milestone 4 plan 4, answer 1): what was erased so far is removed from the pattern that played, up to its end, and the erase goes on in the new pattern until let go, all one action                                                                                                                                                                                                                                                                                                                                                                                                            |
| S10 | A note held across a switch   | Workflow B: it belongs to the pattern it was pressed in (its take's pattern, as built), at most as long as that pattern                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| S11 | The kept meter                | Overview's open point (owner's choice, 2026-11-26): each sequencer keeps the one meter that ended last, by a switch, a length or a signature change, and places ticks back to its start; PLAY and STOP forget it. A tick before it is placed nowhere, as before                                                                                                                                                                                                                                                                                                                                                   |
| S12 | The lights under SHIFT        | Look, as written: a pattern lights while any of its four tracks has a note, the playing pattern lights, the waiting one blinks with the beat (`beat_blink`). MENU's or PAGE's tiles win when either is held. With others lit, the buttons cannot tell the playing pattern; the header names it                                                                                                                                                                                                                                                                                                                    |
| S13 | The header                    | Look: "P3" for the current pattern, "P3→4" while 4 waits. While S8 keeps the current pattern, the header names it                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| S14 | Versions                      | Project model: versions go only to the playing pattern and the waiting one (`queued: true`). Edits to any other pattern (an undo, a sound's delete, a signature's cut) change the project and send nothing                                                                                                                                                                                                                                                                                                                                                                                                        |
| S15 | Letting go of old trees       | Project model ("Who writes"): a tree the audio part switched away from is free only after a report from after the switch. At a takeover the control part publishes the four new playing trees again and lets go of the old ones with those versions' numbers. Dropping or replacing a waiting pattern publishes its queued trees as empty, or as the new ones, the same way. `replace` lets go of a replaced tree with the latest version sent (`unreported`) instead of at once, as `forget` does, so a tree of a pattern that played a moment ago waits for that report when the project is the last to hold it |
| S16 | Room for versions             | `MAX_VERSIONS_PER_EVENT` becomes 8: one for each track of the playing and of the waiting pattern (STOP with a waiting pattern ends the takes and publishes the takeover)                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S17 | Counting a pattern's lanes    | `on_tracks` counts the current pattern. When the current pattern changes, it is counted again by walking the new pattern's four trees (`shortcut:` comment: a walk of every note of the pattern at each switch; keep counts per pattern if a device measures it too slow)                                                                                                                                                                                                                                                                                                                                         |
| S18 | Undo                          | A switch is no action and changes no note: undo neither takes it back nor ends the open action. An undo restores every pattern's length and trees as built, and sends versions only per S14                                                                                                                                                                                                                                                                                                                                                                                                                       |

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
  within `working_memory = 2_097_152` bytes (`device.rs` checks it at compile time; 6,392 bytes were
  left before this plan).
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only with `-- --test-threads=1`. A run stopped for low memory is simply run again.
- At 120 BPM in 4/4 a tick is 12.5 samples, a sixteenth 480 ticks (6,000 samples), a bar 7,680 ticks
  (96,000 samples).

## Review Focus

- **A switch asked for just before the pattern's end:** a person expects either a switch at that end
  or, inside the lead, at the next one, never a pattern that starts mid-bar or twice. Task 5 pins
  both sides of the lead.
- **A length change, a jump or STOP while a pattern waits:** the switch must follow the playing
  pattern's real end, keep its place after a jump and become current at STOP (answer 1). Task 5.
- **Memory after a switch:** the old pattern's blocks must not be reused while the audio part may
  still read them, and must come free once it is past. Task 5 checks the ready blocks around the
  republished versions' reports.
- **A held step or the NOTE panel when the music switches:** their notes stay those of the pattern
  they were opened on (S8), never the new pattern's, and drawing must not panic. Task 5.
- **Recording at the seam:** a hit a little early for the new pattern lands on its first step
  (answer 2), a hit heard at the end of the old pattern but handled after the switch lands in the
  old pattern (S11), and a held note stays in the pattern it was pressed in. Task 6.

## Not in this plan

- Patterns from 17 on, NEW, the PATTERNS page with SWITCH, COPY, PASTE, CLEAR and DELETE, internal
  pattern numbers and whole-pattern copies: plan 2. Until then a pattern is its index, 0 to 15, in
  the control part only; no message names a pattern.
- Saving the current pattern and each pattern's "changed": plan 3.

## Shared formats

### The sequencer (`src/sequencer.rs`)

```rust
pub struct Sequencer {
    // ... as now, plus:
    /// The meter of a waiting pattern, from its tick bar 1 of `bars`: none while none waits.
    switch: Option<Meter>,
    /// The waiting pattern's trees, which take over with `switch`.
    queued: [Tree; 4],
    /// The meter in force before the last switch or meter took over, which places the ticks from
    /// its own tick up to the one in force (S11): none after PLAY and STOP.
    previous: Option<Meter>,
    /// The trees a takeover replaced, until `take_ended` (S15).
    ended: Option<[Tree; 4]>,
}

impl Sequencer {
    /// Playing, `meter` waits to take over at its tick with the queued trees; none drops it and
    /// keeps the trees. Stopped it is never sent (S1).
    pub fn queue(&mut self, meter: Option<Meter>);
    /// The waiting pattern's track `track` takes `tree`.
    pub fn queue_tree(&mut self, track: u8, tree: Tree);
    pub fn queued_tree(&self, track: u8) -> Tree;
    /// The tick of the waiting switch.
    pub fn switch_tick(&self) -> Option<u64>;
    /// The tick where the music next starts its pattern's bar 1 at `sample` or later, counting the
    /// waiting meters; during the count-in the pattern's start. Only while playing (S3, S4).
    pub fn next_start(&self, sample: u64) -> u64;
    /// The trees the last takeover replaced, once.
    pub fn take_ended(&mut self) -> Option<[Tree; 4]>;
}
```

`place(tick)` and `snap(tick)` count `previous` behind the meter in force and the waiting switch
ahead of it. `stop` lets a waiting switch take over at once (answer 1); `play` drops the waiting
switch and keeps the queued trees (S5).

### Messages (`src/message.rs`)

```rust
pub struct Version {
    pub number: u32,
    pub moment: u64,
    pub track: u8,
    pub tree: Tree,
    /// Whether `tree` is the waiting pattern's.
    pub queued: bool,
}

/// While playing, the pattern of `meter`'s bars waits to take over at its tick with the queued
/// trees, or with none no pattern waits (S1).
MessageKind::Queue { meter: Option<Meter> }

pub const MAX_VERSIONS_PER_EVENT: usize = 8;
```

### The control part (`src/control/`)

```rust
// In `Control`:
/// The pattern the sequencers play, or start at PLAY: the current one, except while a held step
/// or the NOTE panel keeps the current one after a switch (S8).
playing: u8,
/// The pattern waiting to take over while playing.
queued: Option<u8>,
/// The pattern the last switch ended and the tick it ended at: a take starting before it goes
/// there (S11).
ended: Option<(u8, u64)>,

// In `project::Pattern`:
/// Whether a length was chosen for it or a note added since it was new (S6).
pub changed: bool,
```

## File structure

- `src/sequencer.rs`: the kept meter, the waiting pattern and its takeover, `next_start`.
- `src/message.rs`: `Version::queued`, `MessageKind::Queue`, `MAX_VERSIONS_PER_EVENT`.
- `src/audio/mod.rs`: applies `Queue` and queued versions.
- `src/project/mod.rs`: `Pattern::changed`.
- `src/control/switch.rs` (new): SHIFT + step, queueing, the takeover, `follow_pattern`,
  `pattern_at`.
- `src/control/steps.rs`: `replace` and `publish` send to the playing or the waiting pattern.
- `src/control/bars.rs`: `send_meter` sends the playing pattern's meter and calls `requeue`.
- `src/control/mod.rs`: the binding, the hooks in `step`, the lights, `MAX_VERSIONS_PER_EVENT` room.
- `src/control/draw.rs`: the header's "→".
- `src/control/record.rs`, `src/control/erase.rs`, `src/control/transport.rs`,
  `src/control/lanes.rs`, `src/control/undo.rs`: the pattern a take goes into, an erase across a
  switch, STOP and a jump with a waiting pattern, "changed", versions after an undo.
- Tests: `src/sequencer.rs` (its module), `src/audio/mod.rs` (its module),
  `src/control/tests/switch.rs` (new), `src/control/tests/record.rs`.
- `scenes/switching.scene` (new), `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`, `.changeset/groovebox-switching-patterns.md`.

---

### Task 1: The specs record the decisions

**Files:**

- Modify: `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md` ("Switching patterns",
  "Live recording", "Following the music"),
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md` ("The project and its
  parts", "One version per edit, at its own moment", "Recording"),
  `docs/superpowers/specs/2026-10-26-groovebox-core-browser-design.md` ("Open points for planning").

- [ ] **Step 1: Workflow B, "Switching patterns"**

  Add, after "When it happens":

  - **STOP while a pattern waits** makes it current at once, as a switch while stopped does; the
    next PLAY starts it **(owner's choice)**.
  - **The steps under SHIFT while playing:** SHIFT + step acts at the step's press, as MENU + step
    does. The waiting pattern's step does nothing, the playing pattern's drops the waiting one and
    any other replaces it. During the count-in a switch waits for the pattern's start, so the new
    pattern is the one that starts after the clicks **(my call)**.
  - **The end moves with the length:** a length change of the playing pattern, or a signature
    change, moves a waiting switch to where the pattern now ends; SHIFT + PLAY keeps the waiting
    pattern, which then waits for the end counted from the jump **(my call)**.
  - **A held step or the open NOTE panel keeps its pattern:** while one is held or open when the
    switch takes over, the screen and their edits stay on the pattern they were opened on; once the
    last step is let go and the panel closed, the screen moves to the new pattern **(my call, as a
    step acts on what it showed and the panel's view stays on its bar)**.
  - **An erase held across a switch** goes on in the new pattern, as through a jump: what it erased
    is removed from the pattern that played **(my call)**.

- [ ] **Step 2: Workflow B, "Live recording"**

  In "Recorded notes", after "A hit just before the loop restarts": "**A hit at a switch** goes
  where its time, less the output delay and quantized, lands: a hit a little early for the new
  pattern lands on its first step, and one heard at the end of the old pattern but late in reaching
  the device goes into the old pattern **(owner's choice)**."

- [ ] **Step 3: Project model**

  - "The project and its parts", Patterns: "whether it has ever been changed (set once a length
    other than its own was chosen or a note added; CLEAR and undo keep it)".
  - "One version per edit": after "queueing a pattern sends its versions" add: "The sound side
    switches all four tracks at the switch's tick. The screen side then sends the new pattern's
    trees again as versions of the playing pattern, and the old pattern's trees wait for their
    reports, which come only once the sound side is past the switch. A waiting switch's tick lies a
    chunk past the latest version's moment, so its trees are there before it."
  - "Recording": "Each side keeps the meter that ended last, so a hit within the output delay after
    a switch, a length or a signature change still finds the bar and the pattern that played it."

- [ ] **Step 4: The overview**

  Replace the open point "A hit just after a change takes hold, while recording" with: "Settled in
  Milestone 5's first plan (2026-12-02): both sequencers keep the meter that ended last, so such a
  hit lands in the old bar, or after a switch in the old pattern."

- [ ] **Step 5: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the three specs. Read the changed paragraphs
  for em-dashes and Oxford commas.

  `git commit -m "Record the groovebox pattern switching decisions in the specs"`

---

### Task 2: The sequencers keep the meter that ended

**Files:**

- Modify: `src/sequencer.rs` (`previous`, `take`, `play`, `stop`, `place`, `snap`, `meter_at`).
- Test: `src/sequencer.rs` (its module), `src/control/tests/record.rs`.

**Interfaces:**

- Produces: `place` and `snap` behind the meter in force (S11), which Task 6's takes rely on.

- [ ] **Step 1: Write the failing tests**

```rust
// src/sequencer.rs, tests
#[test]
fn a_tick_before_a_new_meter_is_placed_by_the_one_before() {
    let ram = NoteRam::boxed();
    let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
    rig.sequencer.meter(THREE_FOUR, &rig.notes);
    rig.heard(100_000);

    assert_eq!(rig.sequencer.place(7_679), Some((0, 7_679)));
    assert_eq!(rig.sequencer.place(7_680), Some((1, 0)));
    assert_eq!(rig.sequencer.snap(7_500), 7_680);
}

#[test]
fn only_the_last_meter_that_ended_is_kept_and_play_forgets_it() {
    let ram = NoteRam::boxed();
    let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
    rig.sequencer.meter(THREE_FOUR, &rig.notes);
    rig.heard(100_000);
    // Bar 2 of 3/4 starts at tick 7,680 + 5,760.
    rig.sequencer.meter(Meter { tick: 13_440, bar: 2, ..FOUR_BARS }, &rig.notes);
    rig.heard(170_000);

    assert_eq!(rig.sequencer.place(7_679), None);
    assert_eq!(rig.sequencer.place(13_439), Some((1, 5_759)));
    rig.sequencer.play(Run { tick: 7_680, ..RUN }, false, &rig.notes);
    assert_eq!(rig.sequencer.place(7_679), None);
}
```

```rust
// src/control/tests/record.rs: Milestone 4's open point 4, settled
#[test]
#[allow(unsafe_code)]
fn a_hit_heard_before_a_length_change_keeps_its_bar() {
    let queue = Queue::new();
    let (mut rig, synth) = recording(&queue, 2);
    rig.control.project.quantize = false;
    rig.step(50_000);
    // SAFETY: the store lives while no step runs. Bar 2 becomes bar 1 again at sample 96,000.
    rig.control.reshape(Change::Length(1), true, 50_000, &mut rig.producer, &mut unsafe { rig.notes.store() });
    rig.queue(50_010, Input::OutputDelay { samples: 1_200 });
    // Heard at 95,400, tick 7,632 of bar 1, handled after the change took hold; let go at 98,800,
    // tick 7,904.
    hit_and_release(&mut rig, 96_600, 100_000);

    assert_eq!(on_t4(&rig), [played(7_632, 272, synth)]);
}
```

- [ ] **Step 2: Run them to see them fail**

  Run:
  `cargo test -p groovebox-core --lib -- a_tick_before_a_new_meter only_the_last_meter a_hit_heard_before`
  Expected: FAIL: `place(7_679)` is `None` and the take is dropped.

- [ ] **Step 3: Keep the previous meter**

  `take` sets `previous = Some(self.meter)` before replacing it; `play` and `stop` set it to `None`.
  `meter_at(tick)` falls back to `previous` for a tick before the meter in force's tick and at or
  after `previous`'s; `place` gives `None` before that. The count-in keeps its rule (no `previous`
  after `play`, so a count-in tick still snaps from the meter in force).

- [ ] **Step 4: Run the tests and the suite**

  Run: the three tests, then `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Keep the groovebox meter that ended so a late hit finds its bar"`

---

### Task 3: A waiting pattern in both sequencers

**Files:**

- Modify: `src/sequencer.rs`, `src/message.rs`, `src/audio/mod.rs` (applying `Queue` and queued
  versions), every `Version { .. }` literal (add `queued: false`).
- Test: `src/sequencer.rs`, `src/audio/mod.rs`.

**Interfaces:**

- Consumes: Task 2's `previous`.
- Produces: everything under "Shared formats" for the sequencer and the messages.

- [ ] **Step 1: Write the failing sequencer tests**

```rust
/// Track 0's waiting tree of `notes`, held.
fn queued(rig: &mut Rig<'_>, notes: impl IntoIterator<Item = Note>) { /* as `switch`, with `queue_tree` */ }

#[test]
fn a_waiting_pattern_takes_over_where_the_playing_one_next_starts() {
    let ram = NoteRam::boxed();
    let mut rig = Rig::with(&ram, Meter { bars: 2, ..FOUR_BARS }, [step(0)]);
    queued(&mut rig, [step(4)]);
    rig.sequencer.queue(Some(Meter { tick: 15_360, bars: 1, ..FOUR_BARS }));

    // Up to tick 25,600: pattern 1's step 1, then the new pattern's step 5 at 17,280 and 24,960.
    assert_eq!(
        rig.starts(320_000),
        [(0, 1, 60, 0), (0, 1, 60, 1_920), (0, 1, 60, 1_920)]
    );
    assert_eq!(rig.sequencer.switch_tick(), None);
    assert!(rig.sequencer.take_ended().is_some());
    assert_eq!(rig.sequencer.take_ended(), None);
    assert_eq!(rig.sequencer.place(15_359), Some((1, 7_679)));
}

#[test]
fn a_switch_takes_over_before_a_meter_at_its_tick() { /* queue at 15,360 and `meter(Meter { tick: 15_360, bar: 2, bars: 4, .. })`: at 15,360 the waiting pattern's bar 1 plays and the meter is gone */ }

#[test]
fn the_next_start_counts_the_waiting_meters() {
    let ram = NoteRam::boxed();
    let rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
    // Samples 100,000 (bar 2) and 400,000 (tick 32,000, past the first end).
    assert_eq!(rig.sequencer.next_start(100_000), 30_720);
    assert_eq!(rig.sequencer.next_start(400_000), 61_440);

    let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
    rig.sequencer.meter(Meter { tick: 15_360, bars: 2, ..FOUR_BARS }, &rig.notes);
    assert_eq!(rig.sequencer.next_start(100_000), 15_360);

    let mut rig = Rig::with(&ram, FOUR_BARS, [step(0)]);
    rig.sequencer.meter(Meter { tick: 23_040, bar: 3, bars: 8, ..FOUR_BARS }, &rig.notes);
    assert_eq!(rig.sequencer.next_start(100_000), 61_440);

    let rig = Rig::with(&ram, FOUR_BARS, [step(0)]).counting_in(0);
    assert_eq!(rig.sequencer.next_start(100), 7_680);
}

#[test]
fn stop_lets_a_waiting_pattern_take_over_at_once() {
    // queue as above, `stop`: `tree(0)` is the waiting tree, `queued_tree(0)` empty, `take_ended`
    // gives the old trees, and the next `play(RUN)` loops 1 bar.
}

#[test]
fn play_drops_the_waiting_switch_and_keeps_its_trees() {
    // queue as above, `play(RUN)` again: `switch_tick()` is `None`, `queued_tree(0)` is still the
    // waiting tree and tick 15,360 starts pattern 1's step 1 again.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- sequencer::tests`. Expected: FAIL: no `queue`.

- [ ] **Step 3: Implement the waiting pattern**

  In `advance`, before the waiting meter's check and with the same conditions (its sample at or
  before `until`, at or before the next beat and the next start), a due `switch` takes over:
  `previous` takes the meter, `ended` the trees, the trees the queued ones, the queued ones empty,
  the meter the switch's, the waiting and queued meters are dropped, the beat and every track go on
  from its tick as `take` does. `next_start` follows `next_bar_line`'s shape: from the first tick at
  `sample` or later, under the meter that holds it, the start of the next pass, or a waiting meter's
  tick when it starts bar 1 before that. `place` and `snap` count `switch` ahead as a waiting meter.
  `stop` takes over a waiting switch at once (its trees, `ended`, and its bars and signature at tick
  0, ahead of any waiting meter) and forgets `previous`; `play` drops `switch` and keeps `queued`.

- [ ] **Step 4: Messages and the audio part**

  `Version` gains `queued`, `MessageKind::Queue` its variant, `MAX_VERSIONS_PER_EVENT` 8 with the
  doc "one for each track of the playing and the waiting pattern". The audio part applies `Queue`
  with `sequencer.queue` and a queued version with `queue_tree`; every other `Version` literal gains
  `queued: false`.

```rust
// src/audio/mod.rs, tests, beside the version tests near line 478
#[test]
fn a_queued_pattern_plays_from_its_switch() {
    // A playing 2-bar pattern with a note on bar 1's step 1; a `Queue` of a 1-bar pattern at tick
    // 15,360 and a queued version of a tree with a note on step 5: the voice starts at sample
    // 216,000 (tick 17,280) and not at 192,000.
}
```

- [ ] **Step 5: Run the tests, the suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 6: Commit**

  `git commit -m "Let a waiting groovebox pattern take over where the playing one ends"`

---

### Task 4: SHIFT + step while stopped, "changed" and the lights

**Files:**

- Create: `src/control/switch.rs`, `src/control/tests/switch.rs`.
- Modify: `src/project/mod.rs` (`changed`), `src/control/mod.rs` (fields, the binding, `lights`,
  `mod switch`), `src/control/steps.rs` (`replace`, `publish`), `src/control/bars.rs` (`send_meter`,
  `reshape` sets `changed`), `src/control/lanes.rs` (`counted` sets `changed`),
  `src/control/tests.rs` (`mod switch`), `src/control/tests/pattern.rs` (the new project's patterns
  have `changed: false`).

**Interfaces:**

- Consumes: Task 3's messages.
- Produces: `Control::playing`, `Control::queued`, `Control::ended`;
  `fn switch_pattern(&mut self, pattern: u8, sample: u64, messages, versions, store)` (SHIFT + step;
  this task binds it while stopped and Task 5 adds playing);
  `fn follow_pattern(&mut self, store: &Store<'_>)` (S8, S17);
  `fn publish(&mut self, track: u8, tree: Tree, queued: bool, sample, versions, store)`.

- [ ] **Step 1: Write the failing tests**

```rust
//! SHIFT + step switches patterns, and the step buttons show them while SHIFT is held. At 120 BPM
//! in 4/4 a bar is 96,000 samples.

/// SHIFT held over a tap of step `step` (from 0) at `sample`, stepped past.
pub(super) fn shift_step(rig: &mut Rig<'_>, sample: u64, step: u8) { /* press SHIFT, tap, let go */ }

#[test]
fn stopped_shift_and_a_step_switch_at_once() {
    // A note on pattern 2's T1 (`put`). SHIFT + step 2: `project.pattern` and `playing` are 1, the
    // messages are one `Meter { tick: 0, bar: 0, bars: 1, signature: FOUR_FOUR }`, the versions
    // four with `queued: false`, pattern 2's trees in track order, and the header reads "P2".
}

#[test]
fn a_fresh_pattern_takes_the_length_it_came_from() {
    // LENGTH 4 bars on pattern 1 (`on_bars`, `choose`): `patterns[0].changed`. SHIFT + step 2:
    // `patterns[1].bars` is 4. Back with step 1, LENGTH 2 bars, then step 2 again: 2 bars.
    // A note added on pattern 3 marks it changed; with 1 bar it stays 1 bar after a switch from a
    // 4-bar pattern. Choosing a pattern's own length leaves `changed` false.
}

#[test]
fn shift_and_the_current_patterns_step_or_a_held_step_do_nothing() {
    // Stopped on pattern 1: SHIFT + step 1 sends nothing. A step held, then SHIFT + step 2:
    // nothing, and the held step still shows the NOTE strip.
}

#[test]
fn the_lanes_count_the_new_patterns_notes() {
    // Kick with 3 notes on pattern 1's T1, 1 on pattern 2's: `on_tracks[0]` is 3, then 1 after
    // SHIFT + step 2, and the STEP lanes follow.
}

#[test]
fn holding_shift_lights_the_patterns_with_notes_and_the_playing_one() {
    // Notes on patterns 3 and 9, pattern 1 current and empty: with SHIFT held the step lights are
    // steps 1, 3 and 9 (`rig.lit()`), with MENU held too its tiles; let go, the bar's notes again.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::switch`. Expected: FAIL to compile.

- [ ] **Step 3: Implement**

  - `Pattern::changed`, false in `Project::new`; `counted` with a positive change sets it on its
    pattern; `reshape` sets it for a `Change::Length` that differs from the pattern's length.
  - `replace` lets go of the replaced tree with `unreported` (S15) and publishes a pattern's track
    when the pattern is `playing` (queued false) or `queued` (queued true), nothing otherwise (S14).
    `publish` takes `queued` and releases the player's `tree` or `queued_tree` of the track. The
    existing memory tests (`two_quick_taps_free_the_first_trees_blocks_only_after_both_reports` and
    the undo and pool ones) stay green; stop and report if one does not.
  - `send_meter` builds its meter from the playing pattern's length and clamps the cursor to the
    current one's.
  - The binding: at its press, `Button::Step(step) if SHIFT is held` calls
    `switch_pattern(step, ..)` while stopped, unless a step is held (`held_steps`) or the pattern is
    the current one; the step stays taken as now, and the picker, question and panel arm before it
    still takes it.
  - `switch_pattern` while stopped: a fresh pattern takes the playing one's length (S6); the current
    and playing pattern become `pattern`; `send_meter`; `publish` of its four trees;
    `follow_pattern`.
  - `follow_pattern`: unless a step is held or the NOTE panel is open, makes `playing` the current
    pattern and counts its lanes again (S17, with the `shortcut:` comment's text from S17). The step
    loop calls it after every event, beside `follow_selection`.
  - `lights`: with SHIFT held and no tiles, the step lights are the patterns 1 to 16 with a note on
    any track, and `playing`.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Switch groovebox patterns with SHIFT and a step while stopped"`

---

### Task 5: Switching while playing

**Files:**

- Modify: `src/control/switch.rs` (queueing, `requeue`, `switched`, `pattern_at`),
  `src/control/mod.rs` (the hooks in `step`, the waiting pattern's blink), `src/control/draw.rs`
  (`transport`), `src/control/transport.rs` (STOP, a jump), `src/control/bars.rs` and
  `src/control/undo.rs` (`requeue`), `src/control/erase.rs` (S9).
- Test: `src/control/tests/switch.rs`.

**Interfaces:**

- Consumes: Task 4's `switch_pattern`, `publish`, `follow_pattern`.
- Produces: `fn switched(&mut self, sample: u64, messages, versions, store) -> bool` (the takeover,
  called after each `player.advance` as `count_in_over` is);
  `fn requeue(&mut self, sample: u64, messages)`; `fn pattern_at(&self, tick: u64) -> u8` (Task 6).

- [ ] **Step 1: Write the failing tests**

  Each starts from `playing_4_bars` (pattern 1 of 4 bars from sample 100: it ends at tick 30,720,
  sample 384,100) unless it says otherwise.

```rust
#[test]
fn playing_a_switch_waits_for_the_end_of_the_pattern() {
    // SHIFT + step 2 at 200,000: a `Queue { meter: Some(Meter { tick: 30_720, bar: 0, bars: 4,
    // signature: FOUR_FOUR }) }` and four versions with `queued: true` of pattern 2's trees;
    // `project.pattern` 0, `queued` Some(1), the header "P1→2", step 2 blinking with the beat under
    // SHIFT. Stepped to 384,100: `project.pattern` and `playing` 1, `queued` None, four versions
    // with `queued: false` of pattern 2's trees, the header "P2", the bar "1/4 ▶1".
}

#[test]
fn a_switch_inside_the_lead_waits_for_the_next_end() {
    // SHIFT + step 2 at 384,100 − 1,000: the `Queue`'s tick is 61,440. At 384,100 − 1,100 it is
    // 30,720 (the moment 1,024 later plus a chunk is still before the end).
}

#[test]
fn the_playing_patterns_step_drops_the_wait_and_another_replaces_it() {
    // Step 2 then step 3: a `Queue` at 30,720 of pattern 3 and queued versions of its trees.
    // Then step 1: `Queue { meter: None }`, four queued versions of `Tree(None)`, the header "P1".
    // Step 2 again then step 2: nothing more.
}

#[test]
fn stop_makes_the_waiting_pattern_current() {
    // Answer 1: step 2, STOP at 200,000: `project.pattern` 1, a PLAY then starts pattern 2.
}

#[test]
fn a_jump_or_a_length_change_moves_the_switch() {
    // Step 2, then SHIFT + PLAY in bar 2 (cursor on bar 2): a `Queue` timed from the new run.
    // Step 2, then LENGTH 8 bars chosen in bar 2: the `Queue` is sent again at 61,440; LENGTH
    // 1 bar instead: at the next bar line, where bar 1 starts again.
}

#[test]
fn a_switch_in_the_count_in_waits_for_the_first_beat() {
    // REC armed, COUNT-IN on, PLAY at 0, step 2 at 10,000: the `Queue`'s tick is 7,680; the
    // first beat plays pattern 2, which recording goes into.
}

#[test]
fn following_moves_to_the_new_pattern_and_otherwise_keeps_the_bar() {
    // Following: at the takeover the step buttons show bar 1 of pattern 2. Not following (cursor
    // moved to bar 3 with SHIFT + right): bar 3 of pattern 2 when it has 4 bars, its last bar
    // when it has 2.
}

#[test]
fn a_held_step_or_the_open_panel_keeps_the_pattern_until_let_go() {
    // S8: step 5 held over the takeover: `project.pattern` stays 0, `playing` 1, a VELOCITY turn
    // changes pattern 1's note; let go, `project.pattern` 1. The same with the NOTE panel open on
    // a note of pattern 1, closed with CANCEL; drawing the panel over the takeover does not panic.
}

#[test]
fn a_switched_away_tree_waits_for_its_replacements_report() {
    // S15: a synth on pad 1 tapped onto pattern 1's step 1 at 150,000 (a tree the player holds),
    // step 2 waits, stepped to 384,200 past the takeover. `rig.control.replace(0, 0, Tree(None),
    // ..)`, as an edit of pattern 1 would: `ready` is unchanged until `rig.applied` of the last
    // version republished at the takeover, then grows by the tree's block.
}

#[test]
fn an_erase_goes_on_across_a_switch() {
    // S9: Hat on every step of patterns 1 and 2; CANCEL + Hat's pad held from bar 4 over the
    // takeover into pattern 2's bar 1, let go: pattern 1 lost the hats of bar 4 from the hit,
    // pattern 2 those of bar 1 up to the release; one SHIFT + CANCEL brings both back.
}

#[test]
fn edits_to_the_waiting_pattern_go_out_as_queued_versions() {
    // Step 2 waits; POOL's DELETE of a sound with notes on pattern 2: queued versions of pattern
    // 2's new trees, none for patterns 3 to 16.
}
```

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::switch`. Expected: FAIL.

- [ ] **Step 3: Implement**

  - The binding calls `switch_pattern` while playing too.
  - `switch_pattern` while playing (S2): a fresh pattern takes the playing one's length (S6); four
    queued `publish`es of its trees (or of `Tree(None)` to drop), then `queued` and `requeue`.
  - `requeue`: with a pattern waiting, sends `Queue` with
    `Meter { tick: player.next_start((sample + EDIT_LEAD).max(self.moment) + CHUNK), bar: 0, bars, signature }`
    and gives it to the player; with none, `Queue { meter: None }`. Called by `switch_pattern`,
    after `send_meter` (S4), after an undo that changes the waiting pattern's length or the
    signature (S18), and after a jump's `Play` (S5).
  - `switched`: when `player.take_ended()` gives the old trees, `ended` is `(playing, tick)`,
    `playing` the waiting pattern, `queued` none; each track's tree is published again (queued
    false) and its old tree released with that version's number (`unreported`, S15); running erases
    end at the switch's sample with their removal in the ended pattern and go on (`end_erases`,
    `erase_on`, as `play` does for a jump, S9); then `follow_pattern`. Called after both
    `player.advance` calls in `step`, a `true` continuing the loop as `count_in_over` does, and in
    `stop` after `player.stop` (answer 1).
  - `transport` writes "P1→2" while a pattern waits.
  - `lights`: under SHIFT the waiting pattern's step blinks with the beat (`beat_blink` with the
    player's run).
  - `erase.rs`'s cuts and `silenced` take the playing pattern, not the current one.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Switch groovebox patterns at the end of the playing pattern"`

---

### Task 6: Recording across a switch

**Files:**

- Modify: `src/control/record.rs` (`take`), `src/control/switch.rs` (`pattern_at`).
- Test: `src/control/tests/switch.rs`.

**Interfaces:**

- Consumes: Task 2's `place` and `snap`, Task 5's `ended`, `queued`, `switch_tick`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn a_hit_just_early_for_the_switch_lands_on_the_new_patterns_first_step() {
    // Answer 2: recording, pattern 2 waits at tick 30,720 (sample 384,100): a hit at 383,000
    // (tick 30,632, snapped to 30,720) goes into pattern 2 at bar 1, place 0, not pattern 1.
}

#[test]
fn a_hit_heard_before_the_switch_goes_into_the_pattern_that_played() {
    // S11: output delay 1,200, quantize off, a hit at 384,700 handled after the takeover: its tick
    // 30,672 lies before the switch, so it goes into pattern 1, bar 4, place 7,632.
}

#[test]
fn recording_carries_on_into_the_new_pattern() {
    // A hit in pattern 2's bar 1 after the takeover goes into pattern 2.
}

#[test]
fn a_note_held_across_a_switch_stays_in_the_pattern_it_was_pressed_in() {
    // S10: pressed in pattern 1's bar 4, released in pattern 2's bar 1: in pattern 1, as long as
    // held.
}
```

- [ ] **Step 2: Run them to see them fail**

  Expected: the first two FAIL (the take goes into the current pattern).

- [ ] **Step 3: Implement**

  `pattern_at(tick)`: the waiting pattern from its switch tick on, `ended`'s pattern before its
  tick, else `playing`. `take` uses `pattern_at(start)` for its pattern; `place(start)` already
  gives the bar and place (Tasks 2 and 3). PLAY and SHIFT + PLAY clear `ended`, as the sequencers
  forget `previous`, since a new run's ticks do not continue the old one's.

- [ ] **Step 4: Run the tests and the suite, clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Record groovebox hits into the pattern their time lands in"`

---

### Task 7: The scene, the gallery, the changeset and a look

**Files:**

- Create: `packages/groovebox-core/scenes/switching.scene`,
  `.changeset/groovebox-switching-patterns.md`.
- Modify: `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

**What the scene does** (Workflow B's drift scene "switching patterns while recording" and its
gallery item "the step buttons showing patterns while SHIFT is held"; through the panel only, each
frame named in the scene's comments): on the factory project's T1, Kick on steps 1, 5, 9 and 13 of
pattern 1 by taps; SHIFT + step 2 while stopped (frame: STEP of the empty pattern 2, "P2"); SHIFT +
step 1; REC, PLAY with COUNT-IN off; SHIFT held and step 2 pressed in beat 3 (frame: the step lights
under SHIFT with 1 lit and 2 blinking, the header "P1→2"), let go; Snare hit on beats 2 and 4 of
pattern 2 once it plays, and one hit a little early for pattern 2's first beat on the next pass
(answer 2); SHIFT + step 1 and the switch back; STOP (frame: STEP of pattern 1 with its kicks). The
audio of the passes is fingerprinted.

- [ ] **Step 1: Write the scene**

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: PASS: every scene
  plays the same natively and in both `.wasm` builds. No earlier scene's frames or `expect-audio`
  change; the 104 byte-only PNG re-encodes are restored as in the earlier plans. Stop and report any
  earlier frame or audio that does change. The core builds within the working memory budget.

- [ ] **Step 3: The gallery**

  `states.ts` gains "Pattern 2 while stopped", "The steps under SHIFT with pattern 2 waiting" and
  "Pattern 1 after switching back", none with `approved` (`step-queued-keys.png` is in KEYS mode).
  `gallery.test.ts` lists `switching` among the scenes whose every frame has a state.

  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Added pattern switching to the groovebox: SHIFT and a step button switch to pattern 1 to 16, at once
while stopped and at the end of the playing pattern while playing, and while SHIFT is held the step
buttons show which patterns have notes, which plays and which waits. Recording carries on into the
new pattern.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox pattern switching scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: switching while stopped, a switch waiting while
  playing with SHIFT held, STOP while one waits, recording into the new pattern and a hit just early
  for it. What the owner changes is built, re-blessed as in Step 2 and committed; nothing changed:
  no commit.
