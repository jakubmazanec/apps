# Groovebox Step Extras Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 5 of 6 for Milestone 6 ("Groove"), the first milestone of version 2. The owner split Groove
into six plans on 2026-12-13: the grid; swing and tap tempo; scales and chords; note repeat and the
arpeggiator; step extras; randomization. This plan is written against `b26415af`.

**Goal:** Every note gets a CONDITION (when it plays: Always, every Bth time through from time A, or
a chance), a RATCHET (1 to 8 even hits within its length) with its SHAPE (Flat, Rising or Falling
loudness) and can be NUDGED off the grid by ticks. A tap of PAGE flips the NOTE strip and the NOTE
panel to a second page of CONDITION, RATCHET, SHAPE and NUDGE; − and + under a held step nudge its
notes. STEP and ROLL show a 7 px block for a note with a condition and a comb for its hits.

**Architecture:**

- **The extras live in the note,** in 11 bits of its 16 bytes: a pattern note's length never reaches
  2^21 ticks (64 bars of 16/4), so the length's word keeps 21 bits for the length and gives the rest
  to CONDITION, the hits and SHAPE. `src/extras.rs` (new) holds `Extras`, the texts and two pure
  rules: whether a condition plays and how loud a hit is. The file format becomes version 2.
- **Both parts play them in the sequencer,** which reads the same trees: the control part's player
  for the lights and the audio part's sequencer for the voices. A note's condition is decided as it
  comes due; a skipped note only passes, as a muted one does. A ratcheted note's first hit is its
  `Event::Start` and the later hits `Event::Hit`, all fixed in samples when the note starts, as a
  note's end already is, and waiting in a table of `SOUNDING` entries.
- **The NOTE strip and panel edit them** through the existing grab (`control/held.rs`): CONDITION,
  RATCHET and SHAPE as values, like VELOCITY; NUDGE as a move, like POSITION, but by ticks.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Groove](../specs/2026-12-13-groovebox-groove-design.md): "Step extras", "Swing", "What else
  changes", "Changes to other specs", "Testing".
- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md): "The NOTE strip", "The NOTE
  panel", "Following the music", "Bindings".
- [Look](../specs/2026-11-07-groovebox-look-design.md): STEP, ROLL, the strip, the NOTE panel.
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): a note, "Chunks".

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                    | Answer                                                                                                                                                                                                                                                          |
| --- | ------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Projects saved before    | Stop opening, as the Groove spec says (2026-12-19): the format becomes version 2, so a project saved before this plan shows as OLD and can only be deleted, though the extras' bits are 0 in every note saved so far                                            |
| 2   | Turning differing values | Each note moves by the same amount, as VELOCITY does (2026-12-19, "more consistent"): held notes at Always and 1:2 turned one click right become 1:2 and 2:2, each stopping at its list's ends. Making them equal takes a turn to an end first, as for VELOCITY |
| 3   | A chord with a chance    | Each note tosses its own coin (2026-12-19): three notes of a chord at 50% sometimes play only two of them                                                                                                                                                       |

Teenage Engineering's guides (EP-133, OP-XY, OP-Z, read 2026-12-19): the OP-XY and OP-Z give every
selected step the value picked from fixed value keys; what a turn does to differing values, whether
a chord passes a condition as one and how loud ratchet hits are is not stated. The OP-Z nudges 1 of
24 ticks a press with − and +; the OP-XY nudges with − and + while a step is held; the EP-133 nudges
recorded notes by ticks while stopped. None states how a nudge shows or what happens at the
pattern's ends.

### Settled by the specs, earlier rulings or the code

| #   | Point                        | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| --- | ---------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | Values                       | Groove: CONDITION's keys in the spec's order: 0 Always; A:B is key `B × (B − 1) / 2 + A − 1` for B 2 to 8 and A 1 to B (1:2 is 1, 2:2 is 2, 1:3 is 3, 4:4 is 9, 8:8 is 35); 90%, 75%, 50%, 25% and 10% are 36 to 40. Written "Always", "3:4", "50%". RATCHET is the hits, 1 to 8, written as the number. SHAPE's keys 0 Flat, 1 Rising, 2 Falling. NUDGE is written as POSITION is, a signed count ("+0", "+30", "−10"). A new note is `Extras::NEW`: Always, 1 hit, Flat                                                                                                                                                                                                                                                                                                                                                           |
| S2  | The note's bytes             | Groove's "Room in each note": bytes 4 to 7 are one little-endian word, the length in bits 0 to 20, CONDITION's key in 21 to 26, the hits less 1 in 27 to 29 and SHAPE's key in 30 and 31. The other spare bits stay spare: the place's bit 15, the curve's 14 and 15, the top bits of pitch and velocity. `Note` holds `extras: Extras` beside its fields; `Key` is unchanged                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S3  | Opening                      | Answer 1: `format::VERSION` is 2, so a file of version 1 is OLD (Project model). A note whose CONDITION key is past 40 or whose SHAPE key is 3 makes its file damaged, as a pitch past 127 does; its length can no longer reach 2^31, so that check goes                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S4  | Times through                | Groove: time 1 is the pass that PLAY starts, from whatever bar it starts in (the count-in belongs to it), and the first pass of a pattern a switch takes over. The count goes up by one each time the music plays on from the pattern's end into its bar 1, a shorter length wrapping at a bar line included. A jump (SHIFT + PLAY while playing) leaves it as it is, wherever it lands. The sequencer keeps the count of the pass holding the meter's tick: a meter's takeover carries it on, adding 1 when the new meter starts at bar 0; a switch's takeover makes it 1; `play` makes it 1 when stopped and keeps the count of the last tick played on a jump                                                                                                                                                                    |
| S5  | Whether a note plays         | Groove and answer 3: A:B plays when `(times − 1) % B == A − 1`. A chance plays when its draw is below its percent, the draw being `seed(seed(times ^ (u32::from(bar) << 15) + u32::from(place)) ^ sound.0.wrapping_mul(128) ^ u32::from(pitch) ^ u32::from(track) << 29) % 100` (`dsp::osc::seed`), so a replay draws the same and each note of a chord its own. Decided as the note comes due; a note that does not play only passes, as a muted track's: no number, no slot, no hit. A note's hits play all or none                                                                                                                                                                                                                                                                                                               |
| S6  | When hits fall               | Groove: the hits split the note as heard, from its start to its end, both with the track's swing as today, so only the first hit sits where swing put the note and notes that touched still touch. In samples: `d = max(end − start, hits)`; hit k (from 0) starts at `start + k × d / hits` and ends at `start + (k + 1) × d / hits`, so each lasts a sample at the least. They are fixed when the note starts, as its end is: a tempo change, a jump, a switch or a meter leaves them                                                                                                                                                                                                                                                                                                                                             |
| S7  | How loud hits are            | Groove: Flat and 1 hit at the note's velocity. Rising: hit k of n at `velocity × (n − 1 + 3k) / (4 (n − 1))`, rounded half up, at least 1: 100 with 4 hits is 25, 50, 75, 100; 127 with 3 is 32, 79, 127. Falling: the same backwards                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| S8  | Hits and the rest            | Workflow B's rules for notes: STOP drops the hits to come. A hit due on a muted track, or of a note under a running erase or an ended one before its `until`, starts nothing and the note's later hits go too; the hit sounding plays to its end. At one sample: ends, the beat, then starts by track, a track's hits before its pattern note, then the repeat steps. Each hit takes a number and a slot of the table as a note does, so a full table ends the note ending soonest and the pads light while a hit sounds (`sounding`). The waiting hits fit a table of `SOUNDING` entries; a ratcheted note that starts while it is full plays its first hit only (`shortcut:`)                                                                                                                                                     |
| S9  | The strip's second page      | Groove: while the NOTE strip shows for held steps (`encoder_items` gives it and no NOTE panel is open), PAGE's press flips it from Pitch, Velocity, Length and Position to Condition, Ratchet, Shape and Nudge or back, and is taken: no page tiles show, and steps pressed meanwhile join the held ones. The page used last is the control part's, not saved, and is shared with the panel: the next held step or panel opens on it                                                                                                                                                                                                                                                                                                                                                                                                |
| S10 | The panel's pages            | Groove: the NOTE panel opens on the page used last, its cursor on that page's first item. PAGE flips its page (it was taken before) and the cursor keeps its row. Up and down stop at the page's first and last item; − and + change the item under the cursor, as before                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| S11 | Turning Condition to Shape   | Answer 2: one place a click, SHIFT too, as every counted value. Every edited note moves by the same places and stops at its own ends: CONDITION 0 to 40, RATCHET 1 to 8, SHAPE 0 to 2. A turn that changes nothing does nothing. Differing values show lowest to highest by key, joined by an en dash: "Always–1:2", "2–4", "Flat–Rising". SHAPE shows "–" while every edited note has 1 hit, and a turn of it then does nothing; otherwise it shows the shapes of the notes with more than 1 hit, and a turn moves every edited note's. Ratchet's bar fills by its hits in 8 when they agree; the others show the bar's track                                                                                                                                                                                                      |
| S12 | Nudge                        | Groove: a click moves the edited notes 10 ticks, 1 with SHIFT, by an encoder turn of NUDGE or by − and + while the strip shows for held steps, whichever page it shows and on every screen, repeating while held. On the panel, − and + nudge while its cursor is on Nudge. The notes move together through the pattern's ticks, across bar lines too; they stop where the earliest reaches the pattern's first tick or the latest its last (bars × bar ticks − 1). A click hops over every tick where an edited note would land on another note of its sound and pitch, counting only free ticks (`hop`). A held step's place moves by the same ticks, never before tick 0, so its 480 ticks keep holding its notes; the panel's cell keeps its grid step and adds its nudge to it (`NotePanel::nudge`), and the step cursor stays |
| S13 | What Position and Nudge read | Workflow B's "the edit follows the note": NUDGE reads the ticks NUDGE moved the notes since the step went down or the panel opened, POSITION the grid steps POSITION moved them, so a nudge alone leaves POSITION "+0". Several held steps pressed apart show a range. As for POSITION, the grab keeps the counts from its first turn and the control part the current ones                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S14 | STEP                         | Groove: a cell's block is 7 px tall, on its rows 3 to 9, when every note it shows has a condition other than Always, since a full block means something always plays there. A cell of one note with hits is a comb: column 2 of the 5 px block left out for 2 hits, columns 1 and 3 for 3 or more, its teeth as tall as the block. A cell of several notes shows its digit instead. Tails are unchanged                                                                                                                                                                                                                                                                                                                                                                                                                             |
| S15 | ROLL                         | Groove: a note with a condition is drawn on its row's rows 3 to 9. A ratcheted note's bar breaks where it fits: hit k (from 1) begins at the pixel of the tick `start + k × length / hits`, placed as the note's first pixel is, and the pixel before it is left out, when every hit keeps at least 1 px; otherwise the bar stays whole. A 1/4 note of 4 hits at 1/16 shows four parts; a 1/16 note of 4 hits stays whole. Each pixel keeps the 7 px mark beside its colour in one byte (`RollPixel`)                                                                                                                                                                                                                                                                                                                               |
| S16 | Notes made and moved         | Groove: step entry, OK on a cell, a pad under a held step, recording, chord entry and repeat steps make `Extras::NEW` notes. Copy, paste, undo, the pattern list and saving carry a note's extras, as they copy whole notes. An erase removes the notes it passes, played or not                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S17 | Working memory               | Each sequencer gains its hits table, STEP's marks two bytes each. Groove: "the owner is asked with real numbers", so if `device.rs`'s check fails, stop and report the size                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S18 | The worst case               | Groove's "Testing": the busiest batch of `worst-case.scene` also starts hits of many notes of 8 hits. If its operation count passes `worst_batch_operations`, stop and report the count: raising it is the owner's call                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |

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
- With every note at `Extras::NEW` and no nudge, every task leaves playing, recording, editing and
  the screens exactly as they are, but for the strip's and panel's second page under PAGE, − and +
  nudging under a held step and the format's version. Existing tests keep their assertions, changing
  only `"GBOX 1"` to `"GBOX 2"` and the `Note` literals, which gain `extras: Extras::NEW`.
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only in Task 9, with `-- --test-threads=1`. A run stopped for low memory is simply run again.

## Review Focus

- **A ratcheted note at the loop point or a switch:** its hits play on once each and the next pass's
  notes start as usual; nothing twice. Task 6.
- **A track muted, or an erase begun, between a note's hits:** the hit sounding ends at its end and
  no later hit starts, in both parts, so no pad stays lit. Task 6.
- **The count across a jump, a shorter length and a switch:** a jump keeps it, a wrap counts on, a
  switch and PLAY start at 1; the control part's lights agree with the audio part. Task 7.
- **Nudge at the pattern's first and last tick and over a bar line:** it stops there and hops over a
  taken tick; a held step whose place would go before tick 0 keeps editing its notes. Task 5.
- **A full table with ratchets of 8 hits beside repeats:** no panic, ends before starts at one
  sample, a new ratchet past a full hits table plays its first hit. Task 6.

## Not in this plan

- Randomization (plan 6).
- Playing pressure curves back: nothing plays them yet (Workflow B "Pressure"), so hits ignore them
  as notes do.
- Look's pictures: none is redrawn; the gallery shows the core's frames beside the old pictures.

## Shared interfaces

```rust
// src/extras.rs (new)
/// CONDITION's keys: Always, A:B, then the chances (S1).
pub const CONDITIONS: u8 = 41;
pub const SHAPES: [&str; 3] = ["Flat", "Rising", "Falling"];

/// A note's step extras (Groove): CONDITION's key, its hits (1 to 8) and SHAPE's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras { pub condition: u8, pub hits: u8, pub shape: u8 }
impl Extras { pub const NEW: Self = Self { condition: 0, hits: 1, shape: 0 }; }

/// Writes CONDITION `key` (S1).
pub fn write_condition(key: u8, out: &mut impl core::fmt::Write) -> core::fmt::Result;
/// Whether a note of CONDITION `key` plays on time `times` through, `draw` being its toss, 0 to 99
/// (S5).
pub fn plays(key: u8, times: u32, draw: u32) -> bool;
/// The velocity of hit `hit` (from 0) of `hits` of a note of `velocity` and SHAPE `shape` (S7).
pub fn hit_velocity(velocity: u8, hits: u8, shape: u8, hit: u8) -> u8;

// src/store/note.rs
pub struct Note { /* … */ pub extras: Extras }

// src/sequencer.rs
Event::Hit { id: NoteId, track: u8, sound: SoundNumber, pitch: u8, velocity: u8 }   // a later hit
// private: a hits table of SOUNDING entries; `times`, the count of the meter's pass (S4)

// src/control/pages.rs
ItemKind::{NoteCondition, NoteRatchet, NoteShape, NoteNudge}
pub(super) const NOTE_EXTRAS: [ItemDef; 4];   // encoders 1 to 4

// src/control/held.rs
pub struct Held { /* … */ pub condition: (u8, u8), pub hits: (u8, u8), pub shape: Option<(u8, u8)>, pub nudge: (i32, i32) }
// Grab gains `nudge: i32`; `lands(note, position, nudge, semitones)`

// src/control/view.rs
pub struct NotePanel { pub item: usize, pub from: StepCursor, pub nudge: i32 }

// src/control/mod.rs
extras_page: bool                  // the page the strip and the panel show (S9)
nudged: [i32; STEPS as usize]      // ticks NUDGE moved each held step's notes since its press (S13)
fn note_items(&self) -> &'static [ItemDef; 4];   // NOTE or NOTE_EXTRAS

// src/ui/step.rs
pub struct Mark { /* … */ pub hits: u8, pub short: bool }   // `hits` of a cell's single note
pub struct RollPixel(pub u8);   // a palette index in bits 0 to 6, the 7 px mark in bit 7
impl RollPixel { pub const NONE: Self; pub fn new(color: Color, short: bool) -> Self; pub fn color(self) -> Color; pub fn short(self) -> bool; }
GridNotes::Pixels(&[[RollPixel; ROLL_PIXELS]])
```

## File structure

- `packages/groovebox-core/.cargo/config.toml`: the test threads' stack.
- `src/extras.rs` (new), `src/lib.rs`: `pub mod extras;`. `src/store/note.rs`: the field and its
  bytes. `src/format.rs`: `VERSION`. `src/control/open.rs`: the damaged checks. Every `Note` literal
  in `src/` gains `extras: Extras::NEW` (about 40, most in tests).
- `src/sequencer.rs`: hits, `times`, conditions. `src/audio/mod.rs`: `Event::Hit`.
- `src/control/pages.rs`, `src/control/view.rs`, `src/control/held.rs`, `src/control/mod.rs`
  (`encoder_items`, PAGE's and − and +'s presses, the panel), `src/control/draw.rs` (`item_view`,
  the panel), `src/control/tests/extras.rs` (new, with `mod extras;` in `src/control/tests.rs`).
- `src/ui/step.rs`, `src/control/mod.rs` (STEP's marks, ROLL's pixels), their tests in
  `src/ui/step.rs`, `src/control/tests/step_view.rs` and `src/control/tests/roll.rs`.
- `scenes/ratchet.scene` and `scenes/conditions.scene` (new), `scenes/worst-case.scene` and
  re-blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`; `.changeset/groovebox-step-extras.md`.
- Specs: Groove, Workflow B, Look, Project model.

---

### Task 1: Test threads get an 8 MiB stack

The step the owner approved on 2026-12-19: the audio tests build the audio part on the test thread's
2 MiB stack and use about 1.8 to 1.9 MB of it; the hits tables would overflow it. Only the tests
change; the device and the app build the audio part elsewhere.

**Files:**

- Modify: `packages/groovebox-core/.cargo/config.toml`.

- [ ] **Step 1: Add the setting**

  At the end of the file:

  ```toml
  # The audio tests build the audio part on a test thread's stack, which 2 MiB no longer holds.
  [env]
  RUST_MIN_STACK = "8388608"
  ```

  A probe on this machine (2026-12-19) showed that cargo's `[env]` reaches libtest's threads: a test
  with 3 MB on its stack overflowed without the setting and passed with it.

- [ ] **Step 2: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 3: Commit**

  `git commit -m "Give the groovebox core's test threads an 8 MiB stack"`

---

### Task 2: The specs record the step extras

**Files:**

- Modify: `docs/superpowers/specs/2026-12-13-groovebox-groove-design.md`,
  `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`.

- [ ] **Step 1: Groove**

  "Step extras" gains, each where its subject is:

  - Condition: "My calls: time 1 is the pass PLAY starts, from whatever bar, and the first pass
    after a switch; the count goes up each time the music plays on from the pattern's end into bar
    1, a shorter length wrapping at a bar line included; a jump leaves it, wherever it lands."
  - Condition: "**A chord with a chance (owner's choice, 2026-12-19):** each note tosses its own
    coin, so a chord at 50% sometimes plays only some of its notes."
  - Ratchet: "My calls: the hits split the note as heard, from its swung start to its swung end, so
    notes that touched still touch; each lasts a sample at the least. They are fixed when the note
    starts, as its end is. Rising rounds half up and gives at least 1. A muted track or an erase
    stops the hits still to come; the one sounding plays to its end."
  - Where the extras are edited: "**Differing values (owner's choice, 2026-12-19):** CONDITION,
    RATCHET and SHAPE move every held note by the same number of places, each stopping at its list's
    ends, as VELOCITY does." and "My calls: PAGE flips the strip at its press; the page used last is
    shared by the strip and the panel; SHAPE shows "–" while every held note has 1 hit; − and +
    nudge on every screen while the strip shows for held steps, whichever page it shows."
  - Nudge: "My calls: a click hops over taken ticks, counting only free ones; NUDGE and POSITION
    each count only their own moves, so a nudge leaves POSITION at "+0"; the panel's cell keeps its
    grid step and the cursor stays."
  - The block: "My call: a STEP cell is 7 px tall only when every note it shows has a condition."

  "What else changes", "Room in each note" ends: "Built in plan 5: the length keeps 21 bits, as a
  pattern note never reaches 2^21 ticks, and its word's other 11 bits hold CONDITION, the hits less
  1 and SHAPE; a note stays 16 bytes. The format became version 2 (owner's choice, 2026-12-19)."

- [ ] **Step 2: Workflow B**

  - "Decisions at a glance", Editing: "pitch, velocity, length and position, and on PAGE condition,
    ratchet, shape and nudge (Groove)".
  - "The NOTE strip" gains a paragraph on the second page (S9, S11 to S13) and loses "Finer
    positions belong to micro-timing, which comes later, so in version 1 a note's time is set by
    hand only on the grid. Times off the grid come only from recording with quantize off.", which
    becomes "Finer positions come from NUDGE (Groove) and from recording with quantize off."
  - "The NOTE panel": "It lists PITCH, VELOCITY, LENGTH and POSITION" becomes "It lists PITCH,
    VELOCITY, LENGTH and POSITION, and on its second page CONDITION, RATCHET, SHAPE and NUDGE
    (Groove), and opens on the page used last"; "stop at PITCH and POSITION" becomes "stop at the
    page's first and last item"; PAGE leaves the list of buttons that do nothing and flips the page.
  - "Later" loses the step extras and micro-timing's nudge; the bindings table gains "Held step + −
    or + | Nudge its notes 10 ticks, 1 with SHIFT (Groove)" and "Held step + PAGE | Flip the NOTE
    strip to Condition, Ratchet, Shape and Nudge (Groove)".

- [ ] **Step 3: Look and the Project model**

  - Look, STEP: "A note with a condition has a block 7 px tall on rows 3 to 9; a cell of several
    notes only when all have one. A single note with hits is a comb: column 2 left out for 2 hits,
    columns 1 and 3 for 3 or more." ROLL: S15. The strip and the panel: the second page's names
    Condition, Ratchet, Shape and Nudge and their values (S1, S11).
  - Project model, "A note": "and its CONDITION, RATCHET and SHAPE (Groove)"; the spare bits
    sentence lists the ones left (S2). "Chunks": "length 32-bit" becomes "length in a 32-bit word's
    low 21 bits, CONDITION, the hits less 1 and SHAPE in its top 11"; the format is version 2.

- [ ] **Step 4: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the four specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox step extras decisions in the specs"`

---

### Task 3: Notes hold their extras

**Files:**

- Create: `src/extras.rs`. Modify: `src/lib.rs`, `src/store/note.rs`, `src/format.rs`,
  `src/control/open.rs`, every `Note` literal in `src/`, the tests that spell `"GBOX 1"`
  (`src/project/file.rs`, `src/store/file.rs`), `src/control/tests/opening.rs`.

**Interfaces:**

- Produces: `Extras`, `CONDITIONS`, `SHAPES`, `write_condition`, `plays`, `hit_velocity`,
  `Note::extras`, `format::VERSION == 2`.

- [ ] **Step 1: Write the failing tests**

  In `extras.rs`:

  - `conditions_read_as_groove_writes_them`: keys 0, 1, 2, 3, 5, 9, 35, 36, 38 and 40 write
    "Always", "1:2", "2:2", "1:3", "3:3", "4:4", "8:8", "90%", "50%" and "10%".
  - `a_b_plays_on_time_a_of_every_b`: over times 1 to 8, key 1 (1:2) plays on 1, 3, 5, 7; key 4
    (2:3) on 2, 5, 8; key 9 (4:4) on 4, 8; key 0 on all, whatever the draw.
  - `a_chance_plays_below_its_percent`: `plays(38, 1, 49)` and not `plays(38, 1, 50)`;
    `plays(40, 7, 9)` and not `plays(40, 7, 10)`.
  - `hits_step_from_a_quarter_of_the_velocity`: `hit_velocity(100, 4, 1, k)` for k 0 to 3 is 25, 50,
    75, 100; shape 2 the same backwards; shape 0 all 100; `hit_velocity(127, 3, 1, k)` is 32, 79,
    127; `hit_velocity(1, 8, 1, 0)` is 1; `hit_velocity(90, 1, 1, 0)` is 90.

  In `store/note.rs`, `a_note_reads_back_from_its_16_bytes`: `most` takes length `0x1F_FFFF` and
  `Extras { condition: 40, hits: 8, shape: 2 }`, its bytes 4 to 7 `0xFF, 0xFF, 0x1F, 0xBD`; `least`
  takes `Extras::NEW` and keeps its bytes; `mixed` takes length `0x0012_3456` and
  `Extras { condition: 13, hits: 3, shape: 1 }`, its bytes 4 to 7 `0x56, 0x34, 0xB2, 0x51`. The
  spare-bits comment names the ones left (S2).

  In `control/tests/opening.rs`:
  `a_note_with_an_unknown_condition_or_shape_makes_its_pattern_file_damaged`, written as the
  existing damaged-note test writes its file, once with CONDITION key 41 and once with SHAPE key 3;
  `a_project_saved_in_format_1_shows_as_old`, as the existing OLD test with version 1.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- extras:: note:: opening`. Expected: FAIL (no
  `extras`).

- [ ] **Step 3: Implement**

  S1 to S3. `Note::from_bytes` and `to_bytes` split and join the length's word; `Note` literals take
  `extras: Extras::NEW` (repeat steps, step entry, recording, chord entry and the tests alike).
  `open.rs`'s `unfit` checks CONDITION and SHAPE in place of `length >= 1 << 31`. `"GBOX 1"` becomes
  `"GBOX 2"` in the dump tests.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Give groovebox notes a condition, hits and a shape"`

---

### Task 4: The NOTE strip's and panel's second page

**Files:**

- Modify: `src/control/pages.rs` (`NOTE_EXTRAS`), `src/control/view.rs` (`NotePanel`),
  `src/control/held.rs` (`Held`, `summary`, `turn_held`), `src/control/mod.rs` (`extras_page`,
  `note_items`, `encoder_items`, PAGE's press, the panel's PAGE, up and down, opening the panel),
  `src/control/draw.rs` (`item_view`, the panel's items), `src/control/tests.rs` (`mod extras;`),
  `src/control/tests/extras.rs` (new).

**Interfaces:**

- Consumes: `Extras`, `write_condition`, `SHAPES` (Task 3).
- Produces: `NOTE_EXTRAS`, the four `ItemKind`s, `Held`'s new fields, `extras_page`, `note_items`,
  `NotePanel::nudge` (0 until Task 5). `NoteNudge` shows "+0" and its turns do nothing until Task 5.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/extras.rs`, with a synth on pad 1 (`synth_on(0)`), STEP shown and notes entered
  by step taps, reading the strip with `strip_shows` (`control/tests/timing.rs`) and the notes with
  a helper like `control/tests/panel.rs`'s `notes`:

  - `page_flips_a_held_steps_strip_to_its_second_page`: step 1 held: Pitch, Velocity, Length,
    Position; PAGE pressed: Condition "Always", Ratchet "1", Shape "–", Nudge "+0"; no page tiles
    drawn; PAGE again: the first page. With the second page shown, step 1 let go and held again: the
    second page. On SOUND with step 1 held, PAGE flips the strip too.
  - `condition_moves_through_its_list_and_stops_at_its_ends`: second page, encoder 1 +1: "1:2" and
    the note's key 1; +2: "1:3"; +100: "10%" (key 40); −100: "Always".
  - `ratchet_runs_from_1_to_8_and_shape_shows_once_a_note_has_hits`: encoder 2 +1: Ratchet "2",
    Shape "Flat"; encoder 3 +1: "Rising"; +5: "Falling"; encoder 2 +20: "8"; −20: "1", Shape "–",
    and encoder 3 +1 changes nothing and sends no version.
  - `differing_values_move_by_the_same_amount` (answer 2): steps 1 and 5, their notes at Always and
    1:2, held together: "Always–1:2"; encoder 1 +1: "1:2–2:2"; −5: "Always". Ratchets 2 and 3:
    "2–3"; +6: "8" for both; shapes of a 1-hit note and a 3-hit Rising note: Shape "Rising".
  - `the_panel_flips_between_the_same_two_pages`: OK on step 1's cell: Pitch to Position, cursor on
    Pitch; PAGE: Condition to Nudge, cursor on Condition; down four times: the cursor stops on
    Nudge; up three times to Condition and +: "1:2"; PAGE: Pitch to Position, cursor on Position;
    CANCEL, then OK on the cell again: the first page, as it was used last.
  - `extras_travel_with_copy_paste_and_undo`: a note made 1:2, 3 hits, Rising, copied and pasted
    onto step 9 as `control/tests/copy.rs` copies a step: the pasted note has those extras; undo of
    the paste, then of the turns: the note is `Extras::NEW` again.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::extras`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S9 to S11. `NOTE_EXTRAS` holds the four kinds on encoders 0 to 3; `encoder_items` gives
  `note_items()` where it gave `&NOTE`. PAGE's press, before its overlay rule, flips `extras_page`
  and is taken while the strip shows for held steps or the panel is open. The panel draws and moves
  through `note_items()`. `summary` spreads the three values (SHAPE over notes with hits) and
  `turn_held` changes them as VELOCITY, stopping each note at its own ends. `item_view` writes them
  as S1 and S11.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox NOTE strip's Condition, Ratchet and Shape page"`

---

### Task 5: Nudge

**Files:**

- Modify: `src/control/held.rs` (`Grab::nudge`, `lands`, `taken`, `edited_keys`, `turn_held`),
  `src/control/mod.rs` (`nudged`, − and + under held steps, the step's press resets its count),
  `src/control/draw.rs` (NUDGE's value), `src/control/tests/extras.rs`.

**Interfaces:**

- Consumes: `ItemKind::NoteNudge`, `NotePanel::nudge` (Task 4).
- Produces: `nudged`, `Grab::nudge`, `lands(note, position, nudge, semitones)`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/extras.rs`, at 1/16 with notes of the selected sound at pitch 60:

  - `minus_and_plus_under_a_held_step_nudge_its_notes`: step 5 (note at 1,920) held, + : the note at
    1,930 and Nudge "+10" on the second page; SHIFT + −: 1,929, "+9"; on the first page Position
    still "+0"; held on POOL, + nudges too.
  - `a_note_nudged_before_its_step_belongs_to_the_step_before`: step 5's note, − twice: at 1,900,
    Nudge "−20", Position "+0"; the step lights show it on step 4; + three times while still held:
    1,930, so the step kept editing it.
  - `nudge_stops_at_the_patterns_first_and_last_tick`: a note at 0, step 1 held, −: nothing changes
    and no version is sent; a 1-bar pattern's note at 7,675, step 16 held, + : 7,679, Nudge "+4", +
    again: nothing.
  - `nudge_crosses_a_bar_line`: 2 bars, a note at bar 0 place 7,675, step 16 held, + twice: bar 1
    place 15.
  - `nudge_hops_over_a_taken_tick`: notes at 1,910 (step 4) and 1,920 (step 5), step 4 held, + : the
    first at 1,921 and Nudge "+11".
  - `a_held_step_at_the_patterns_start_keeps_its_notes_nudged_back`: loose notes at 100 and 300 on
    step 1 (pitches 60 and 64), step 1 held, − ten times: at 0 and 200, Nudge "−100"; + : 10
    and 210.
  - `the_panel_nudges_its_cell_and_the_cursor_stays`: OK on step 5's cell, PAGE, down to Nudge, −:
    the note at 1,910, Nudge "−10", the step cursor on 1,920; − again: 1,900; encoder 4 +3: 1,930.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::extras`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S12 and S13. `turn_held` on `NoteNudge` takes `hop(clicks × (1 or 10), range, taken)` in ticks,
  the range from the earliest edited note to tick 0 and from the latest to the pattern's last tick;
  `lands` adds `nudge` ticks after POSITION's `moved`, carrying into the next or previous bar. A
  held place moves by the nudge, not before tick 0; the panel's `edited_keys` add `NotePanel::nudge`
  to its grid step. A step's press resets `nudged` for it. − and + call
  `turn_held(NoteNudge, ±1, …)` while the strip shows for held steps, before every other use they
  have; on the panel they do on its Nudge item as on every item.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Nudge groovebox notes by ticks with − and + or NUDGE"`

---

### Task 6: Ratchets play

**Files:**

- Modify: `src/sequencer.rs` (`Event::Hit`, the hits table, `advance`, `stop`), `src/audio/mod.rs`
  (voices for `Event::Hit`).

**Interfaces:**

- Consumes: `Note::extras`, `hit_velocity` (Task 3).
- Produces: `Event::Hit`.

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`, on the 1-bar rig at 120 BPM (12.5 samples a tick), with
  `fn ratchet(place: u16, length: u32, hits: u8, shape: u8) -> Note` of sound 1, pitch 60, velocity
  100, and a rig helper `fn hits(&mut self, until: u64, by: u64) -> Vec<(u64, u8)>` advancing `by`
  samples at a time and listing each `Start`'s and `Hit`'s sample and velocity:

  - `a_ratchet_splits_its_note_into_even_hits`: `ratchet(0, 480, 4, 0)`: (0, 100), (1,500, 100),
    (3,000, 100), (4,500, 100), each ending where the next starts and the last at 6,000.
  - `rising_and_falling_hits_step_their_velocity`: shape 1: 25, 50, 75, 100; shape 2: 100, 75,
    50, 25.
  - `swing_moves_the_first_hit_and_the_hits_split_what_is_heard`: `swung()`,
    `ratchet(480, 480, 2, 0)`: hits at 9,000 and 10,500, ends at 10,500 and 12,000.
  - `every_hit_lasts_a_sample_at_the_least`: `ratchet(0, 1, 8, 0)`: starts at 0, 1, 3, 4, 6, 7, 9
    and 10, ends at 1, 3, 4, 6, 7, 9, 10 and 12.
  - `a_ratchet_over_the_loop_point_plays_each_hit_once`: `ratchet(7_200, 960, 4, 0)`: hits at
    90,000, 93,000, 96,000 and 99,000, the next at 186,000, none twice.
  - `a_mute_or_an_erase_drops_the_hits_to_come`: `ratchet(0, 480, 4, 0)`, `mute(0, true)` after the
    advance to 2,000: the hit from 1,500 ends at 3,000 and nothing starts at 3,000 or 4,500; the
    same with `erase(0, SoundNumber(1), None)`.
  - `stop_drops_the_hits_to_come`: `stop` at 2,000 ends the sounding hit and nothing more comes.
  - `a_tempo_change_a_jump_or_a_switch_leaves_the_hits_where_they_were`: a `retime` to 60 BPM from
    2,000; in another rig a jump to tick 0 at 2,000; in a third `ratchet(7_200, 960, 4, 0)` with a
    switch to an empty pattern queued for the bar line: the hits still start where they did.
  - `at_one_sample_a_hit_starts_after_every_end`: track 1's note ends at 1,500, where track 0's
    second hit starts: the `End` comes before the `Hit`.
  - `a_ratchet_past_a_full_hits_table_plays_its_first_hit`: `SOUNDING + 1` notes of 8 hits at place
    0 (two sounds): no panic; the last note gives one `Start` and no `Hit`.

  In `audio/mod.rs`: `a_ratchet_starts_a_voice_for_each_hit`: a synth, `Play` at 0 and a version
  with `ratchet(0, 480, 4, 1)`: voices start at 0, 1,500, 3,000 and 4,500 at velocities 25, 50, 75
  and 100, each ending as the next starts.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- sequencer:: audio::`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S6 to S8. A ratcheted note's start gives its `Event::Start` with `note.velocity` its first hit's
  and puts its later hits in the hits table: track, sound, pitch, velocity, shape, hits, the next
  hit and the samples of its start and end. `advance` treats the earliest waiting hit as a start,
  after the ends and the beat at its sample and before its track's pattern note, dropping it and the
  note's later hits where the track is muted or erasing. `stop` empties the table. A full table gets
  the `shortcut:` comment (more than `SOUNDING` ratchets waiting at once). The audio part starts a
  voice for `Event::Hit` as for `Start`, with its velocity.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Play groovebox ratchets as even hits shaped by SHAPE"`

---

### Task 7: Conditions play

**Files:**

- Modify: `src/sequencer.rs` (`times`, `play`, `take`, `take_queued`, `advance`),
  `src/control/tests/extras.rs`.

**Interfaces:**

- Consumes: `plays`, `Note::extras` (Task 3); the hits (Task 6).

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`, with `fn conditioned(pitch: u8, condition: u8) -> Note` at place 0 and a rig
  helper `fn played(&mut self, passes: u32) -> Vec<Vec<u8>>` listing the pitches started in each
  pass:

  - `a_b_plays_on_time_a_of_every_b`: pitches 60 to 63 at keys 0, 1, 4 and 9 over 8 passes: 60 in
    every pass, 61 in 1, 3, 5 and 7, 62 in 2, 5 and 8, 63 in 4 and 8.
  - `a_chance_plays_about_its_share_and_the_same_every_replay`: key 38 over 1,000 passes: between
    400 and 600; key 40: between 50 and 150; a second rig given the same calls plays the same.
  - `each_note_of_a_chord_tosses_its_own_coin` (answer 3): pitches 60, 64 and 67 at key 38 over 100
    passes: some pass plays some of them and not all.
  - `a_skipped_note_takes_no_number_and_plays_no_hit`: a 1:2 note of 4 hits: no `Hit` in pass 2, and
    the next note's ID follows the last one given without a gap.
  - `a_jump_keeps_the_count`: `FOUR_BARS`, a 1:2 note at bar 0: it plays at 0; a jump to tick 0 in
    bar 2: it plays again; after the next loop not; after the one after, it plays.
  - `stop_then_play_counts_from_1`: a 1:2 note, stopped in pass 2 and played again: it plays.
  - `a_switch_counts_from_1`: a 1:2 note, a switch queued in pass 1 to the same notes at the bar
    line: it plays in the switch's first pass.
  - `a_shorter_length_counts_its_wrap_as_the_next_time`: `FOUR_BARS`, a 1:2 note at bar 0, in bar 1
    a `meter` of 2 bars: at tick 15,360 it wraps to bar 0, time 2, and the note does not play; at
    the next wrap it does.
  - `the_count_in_belongs_to_time_1`: `counting_in`, a 1:2 note: it plays on the pattern's first
    beat.

  In `control/tests/extras.rs`: `a_pad_lights_only_on_the_times_its_note_plays`: a 1:2 note on pad
  1's step 1, PLAY: pad 1 lit in pass 1 at the step, dark in pass 2, lit in pass 3.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- sequencer:: control::tests::extras`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S4 and S5. The count of a note's tick is `times` plus its pass under the meter that holds it.
  `advance` asks `plays` before it starts a note, with S5's draw for a chance, and lets a note that
  does not play pass as a muted track's does.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Play groovebox notes only on the times their condition names"`

---

### Task 8: STEP and ROLL show the extras

**Files:**

- Modify: `src/ui/step.rs` (`Mark`, `RollPixel`, `draw_step`), `src/control/mod.rs` (STEP's marks,
  ROLL's pixels), `src/control/tests/step_view.rs`, `src/control/tests/roll.rs`.

**Interfaces:**

- Consumes: `Note::extras` (Task 3).
- Produces: `Mark::{hits, short}`, `RollPixel`.

- [ ] **Step 1: Write the failing tests**

  In `ui/step.rs`:

  - `a_mark_with_a_condition_draws_a_7_px_block`: a mark with `short`: its block on rows 3 to 9 of
    the lane, rows 1, 2, 10 and 11 the background; with a count of 3 the digit still shows.
  - `a_single_note_with_hits_draws_a_comb`: hits 2: column 2 of the block the background; hits 3 and
    8: columns 1 and 3; with `short`, the teeth on rows 3 to 9; count 2 with hits 4: the digit and
    no gap.
  - `a_short_roll_pixel_draws_7_px`: a `Pixels` row with a short pixel: rows 3 to 9 only.

  In `control/tests/step_view.rs`:
  `a_cell_is_7_px_only_when_every_note_has_a_condition_and_a_comb_only_alone`: step 1 a 1:2 note,
  step 2 a 1:2 and an Always note, step 3 a note of 3 hits, step 4 two notes of 3 hits: the marks
  read `short` true, false, false, false and `hits` 1, _, 3, _ with counts 1, 2, 1, 2.

  In `control/tests/roll.rs`: `a_ratchet_breaks_into_its_hits_where_they_fit`: at 1/16, a 1/4 note
  of 4 hits: its row has the background at 7, 15 and 23 px after the block's first pixel and the
  note's colour between; a 1/16 note of 4 hits and one of 3: whole; one of 2: one gap at 3 px; a 1:2
  note: drawn on rows 3 to 9.

- [ ] **Step 2: Run them to see them fail**

  Run:
  `cargo test -p groovebox-core --lib -- ui::step control::tests::step_view control::tests::roll`.
  Expected: FAIL.

- [ ] **Step 3: Implement**

  S14 and S15. A mark spreads `short` with `&&` and keeps `hits` of its first note. `RollPixel::new`
  asserts the palette index fits 7 bits. ROLL puts each note's parts in by S15's rule from its real
  start and length, so a note from before the view breaks where its hits are.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Show groovebox conditions as short blocks and ratchets as combs"`

---

### Task 9: The scenes, the worst case, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/ratchet.scene`,
  `packages/groovebox-core/scenes/conditions.scene`, `.changeset/groovebox-step-extras.md`.
- Modify: `packages/groovebox-core/scenes/worst-case.scene`, blessed `.fingerprints` and frames;
  `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scenes**

  - `ratchet.scene`, on the factory project at 120 BPM: T1, pad 3 (Hat) selected, step taps on 1, 5,
    9 and 13. Step 5 held, PAGE, Ratchet 2; step 9 held, Ratchet 3, Shape Rising; step 13 held,
    Ratchet 8, Shape Falling. Frame: STEP with the strip's second page while step 13 is held. SWING
    60 on the Timing page. Frame: STEP with the combs. ROLL. Frame: ROLL with the hits. PLAY two
    bars, STOP. The audio fingerprint holds each shape.
  - `conditions.scene`: T3, pad 2 (Pluck) selected, a 1-bar pattern; step taps on 1, 5, 9 and 13;
    their Conditions 1:2, 2:4, 50% and 25%. Step 9 held, − three times. Frame: STEP with the 7 px
    blocks and Nudge "−30" on the strip. OK on step 1's cell, PAGE. Frame: the NOTE panel's second
    page. CANCEL. PLAY eight bars with a jump in the fourth, STOP. The audio fingerprint holds the
    passes.
  - `worst-case.scene`: in the busiest batch also the first hits of 16 notes of pad on T1 with 8
    hits each, beside the kept pads and arpeggios (S18).

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: every
  scene's `storage` line (format version 2), the new scenes' fingerprints and the worst case's. Stop
  and report any other frame or audio change, and the worst case's operation count if it passes the
  budget (S18). Restore byte-only PNG re-encodes as in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts`: "The NOTE strip's second page", "STEP with ratchets", "ROLL with ratchets", "STEP
  with conditions" and "The NOTE panel's second page". `gallery.test.ts` lists `ratchet/` and
  `conditions/`. Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Groovebox notes get a Condition (every Bth time through, or a chance), a Ratchet of up to 8 hits
with a Rising or Falling Shape, and Nudge by ticks with − and + under a held step. PAGE flips the
NOTE strip and panel to them. Projects saved before open as old.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox ratchet and condition scenes"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: the strip's and panel's second page; conditions
  heard over several times through, with a jump and a pattern switch; chances on a chord; ratchets
  of each shape with swing; nudging with − and + and NUDGE, across a step and a bar line; the 7 px
  blocks and the combs on STEP and ROLL; an older project showing as OLD. What the owner changes is
  built and then blessed once, as in Step 2; nothing changed: no commit.
