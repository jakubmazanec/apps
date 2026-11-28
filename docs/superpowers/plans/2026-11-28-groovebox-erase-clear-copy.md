# Groovebox Erasing, Clearing and Copying Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 4 of 4 for Milestone 4 ("Play it in"). Plan 1 was recording, plan 2 ROLL and the NOTE panel,
plan 3 undo and redo. This plan is written against `375cf841`: plan 3, built and looked at, not
pushed.

**Goal:** CANCEL held with a pad erases that sound's notes as the music passes and, while stopped,
clears them after a question; CANCEL held with T1 to T4 clears a track. COPY copies the cursor's
bar, a sound's notes or a track, and SHIFT + COPY pastes into what is selected. Each of them is one
action that SHIFT + CANCEL takes back.

**Architecture:**

- **One rule decides what a pad does under a hold** (`holder`): the first pressed of CANCEL, COPY
  and the held steps. Under CANCEL or COPY a pad only points, and the pads it would act on blink.
- **A clear of a sound and an erase are removals that run in rounds,** as a signature change's
  removal does: `Trim` gains a third kind of cut, a sound's notes in a span of one track.
- **An erase silences first and removes at its end.** Both sequencers start nothing of the erased
  sound from the hit; at the end the control part sends the moment the removal plays, and the
  sequencers skip the sound's notes until then. The removal takes exactly the notes that went
  silent.
- **The clipboard holds a tree and what was copied,** never copying a block. A paste builds its new
  tree off to the side once every version is reported, and goes in whole or not at all.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the gallery. No new dependency.

**Spec:**

- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md) is the main spec: "Erasing and
  clearing", "Copying", "Undo" (an erase and a paste as actions, "too big"), "When a button acts",
  "Bindings", "Testing".
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "Erasing while playing",
  "Big edits", "Undo, the clipboard and running out of memory", "Deleting a sound in use",
  "Testing".
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "PADS mode" (a pad under CANCEL
  or COPY only points), "Pickers and questions".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "The header" (messages), "Shared parts" (a
  question), "Lights" (pads blinking under CANCEL or COPY).
- [Overview](../specs/2026-10-26-groovebox-core-browser-design.md): "Open points for planning", "On
  the device".
- The saved EP-133 guide (`play-and-record.txt`, `modes.txt`): ERASE held with pads while playing
  erases as the pattern runs, several pads at once; while stopped ERASE and a pad held until the
  screen blinks erase the pad's notes; SHIFT + GROUP C copies a bar (twice a pattern) and SHIFT +
  GROUP D pastes. It says nothing about two held buttons, what the screen shows or pitches.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have. A part of the final design that needs a later
feature comes with that feature (see "Not in this plan").

### The owner's answers

| #   | Point                        | Answer (2026-11-28)                                                                                                                                                                            |
| --- | ---------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Two holds at once            | Of CANCEL, COPY and a step, the button pressed first decides what a pad does; the others are ignored until both are let go                                                                     |
| 2   | CANCEL or COPY held + a step | Nothing happens, and the step does not act when it is let go either                                                                                                                            |
| 3   | The clear question           | It opens at the pad's hit and stays after CANCEL goes up; OK clears, a new tap of CANCEL keeps. A sound with no notes there asks nothing and nothing happens                                   |
| 4   | The screen during an erase   | The sound is silent at once, but the notes stay on STEP, ROLL and the step lights until the erase ends; then they all go together                                                              |
| 5   | A sign after a copy          | "Bar 2 copied", "Kick copied" or "T1 copied" in the accent until the next press; copying nothing keeps the clipboard and says "Nothing to copy"; an empty clipboard says "Nothing to paste"    |
| 6   | Pitch of a pasted sound      | Each note keeps its distance from the sound's unchanged pitch (a sample sound's Root note, C4 for a synth), so a part plays the new sound as recorded; a note pushed past C−1 or G9 is dropped |
| 7   | How the pads blink           | With the beat, as REC while armed                                                                                                                                                              |

### Settled by the specs, the code or the EP-133

| #   | Point                     | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| --- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| S1  | Who decides a pad         | Answer 1, read with what counts as held: of CANCEL, COPY and the steps that `held_steps` gives, the one pressed first. A taken CANCEL or COPY (under MENU or PAGE, SHIFT + CANCEL, SHIFT + COPY) does not count. With a picker, a question or the NOTE panel open, neither makes a pad point: the pads act as built there (sound, record, no select), since CANCEL belongs to what is open                                                                                                                                                                                                                                                                               |
| S2  | Pointing                  | Workflow A: under CANCEL or COPY a pad or a MIDI note sends no `NoteOn`, selects nothing, moves no cursor, lands nothing on POOL and records nothing; it uses the held buttons as any hit, so CANCEL's or COPY's release is no tap. In PADS mode it points at the pad's sound (a MIDI note at pad `note % 12`), in KEYS mode at the selected sound at the key's pitch (MIDI notes outside C0 to B8 ignored, as built)                                                                                                                                                                                                                                                    |
| S3  | A step under CANCEL, COPY | Answer 2: a step pressed while CANCEL or COPY decides (S1) is taken at its press: no tap, no hold, no NOTE strip; under MENU or PAGE it still shows its screen or page                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S4  | Which pads blink          | Look: while CANCEL or COPY decides (S1). In PADS mode the pads whose sound has notes on the current track (`on_tracks`), a copy lane's pad too. In KEYS mode under CANCEL the keys of the shown octave whose pitch the selected sound has a note at on the track (`key_notes`, read every round only while CANCEL decides in KEYS mode, `shortcut:` comment); under COPY every key while the selected sound has notes there. Other pads keep their lights; T1 to T4 do not blink                                                                                                                                                                                         |
| S5  | Blink timing              | Answer 7: playing, the music's beat (`beat_on`); stopped, beats at the current tempo from the press of CANCEL or COPY (`Buttons::pressed_at`), on for the first half, as REC armed while stopped counts from its press                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| S6  | Clearing                  | Answer 3: stopped, CANCEL + pad asks for the pad's sound on the current track (KEYS: the selected sound at the key's pitch); CANCEL + T1 to T4 asks for that track, playing or not. The T is taken and the current track stays, as with SHIFT. Nothing to clear: no question. Lines: "Clear Kick on T1?", "Clear Acid E4 on T1?" (the pitch as ROLL's rows name it) or "Clear T2?" in text; "24 notes" ("1 note") and "OK clears, Cancel keeps" in dim                                                                                                                                                                                                                   |
| S7  | A clear's undo            | As a length cut's (plan 3 S9): `cut_cost` over the notes the clear takes; undoable when at most `UNDO_BLOCKS` and the free blocks are at least it plus `RESERVE`, decided when the question opens; otherwise the line opens "Can't undo. " and OK clears without undo. A track's clear publishes an empty tree; a sound's runs as a removal bar by bar (`Cut::Notes`), as a signature's does, so it never needs more blocks than are free                                                                                                                                                                                                                                |
| S8  | An erase starts           | While playing, the count-in included, CANCEL + a pad whose sound has notes on the current track (KEYS: the selected sound has notes there, the key's pitch only) sends `Erase` at the hit, and both sequencers start nothing of it on the track from then on. Notes sounding keep ringing. At most `ERASES` (16) run at once; a pad past that does nothing. Several pads erase at once, as on the EP-133                                                                                                                                                                                                                                                                 |
| S9  | An erase ends             | At the release of its pad or key, or of CANCEL (every erase): `until` is the moment its removal will play, the later of the release plus `EDIT_LEAD` and the latest moment sent, and one `EndErase` carries it (CANCEL's names no erase and ends all). STOP and a jump (SHIFT + PLAY while playing) end every erase at their press, and both sequencers drop every erase at `play` and `stop`, so no message goes. A pad still held after them erases nothing more                                                                                                                                                                                                       |
| S10 | What an erase removes     | What went silent: the notes of its sound (pitch) on the track whose start tick lies from the first tick due at or after the hit to the first tick due at or after its end (`until`, or the press of STOP or the jump), as places in the pattern: split at the loop point when the end lies before the start, every note when it lasted a pass or more, none in the count-in. A meter change during the hold is read at the end (`shortcut:` comment)                                                                                                                                                                                                                     |
| S11 | An erase and undo         | An erase changes nothing until its removal, which runs as a `Cut::Notes` removal at its end, one after another before any later event. An action lasts while an erase runs or a removal waits, so erases that overlap are one action and a pad erased after the last was let go begins another. Answer 4: nothing is drawn differently during the hold                                                                                                                                                                                                                                                                                                                   |
| S12 | The sequencers' table     | `2 * ERASES` entries: the control part's own sequencer drops an ended entry once it advances past `until`, the audio part up to a chunk later, so at most `ERASES` running and `ERASES` ended within that chunk are held. A new entry into a full table is dropped (a note that should be silent plays once), never a panic                                                                                                                                                                                                                                                                                                                                              |
| S13 | Copying                   | Workflow B: a tap of COPY at its release copies the current track's bar the cursor showed at its press (`copy_at`, as `cancel_at`); COPY + pad at the hit copies the pointed sound's notes on the current track (KEYS: the selected sound's); COPY + T1 to T4 at the T's press copies that track, the T taken and the current track staying. The clipboard holds the tree and what was copied (`Clip`), copying no block; the next copy replaces it                                                                                                                                                                                                                      |
| S14 | Copy notices              | Answer 5: "Bar 2 copied" (the bar counted from 1), "Kick copied" or "T2 copied" in `ACCENT`, the sound's name as the message's `name`, so a long one shortens with "…". Nothing to copy (an empty bar, an empty pad, a sound or a track with no notes on it): the clipboard stays and "Nothing to copy" shows                                                                                                                                                                                                                                                                                                                                                            |
| S15 | Emptying the clipboard    | Project model: DELETE of a sound and REMOVE UNUSED empty it when it holds a note of a removed sound, read from its tree: the bar's notes, the copied sound, or any note of the tree                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| S16 | Where a paste goes        | SHIFT + COPY at its press, on every screen. With a picker, a question or the panel open, or under MENU or PAGE, COPY is taken as built; with a step held it does nothing, as SHIFT + CANCEL. An empty clipboard: "Nothing to paste". A bar goes into the cursor's bar at the press on the current track; a sound's notes onto the selected sound on the current track ("No sound selected" in the accent with none); a track's notes into the current track                                                                                                                                                                                                              |
| S17 | What a paste replaces     | A bar: the track's notes starting in that bar go and the clip's come with their bar changed. A sound: the selected sound's notes on the track go and the clip's come with their sound changed and their pitch moved by the two sounds' unchanged pitches as they are at the paste (answer 6). A track: the clip's tree takes the track's place, sharing every block. Dropped: notes in a bar past the pattern's length, past a bar's end, or at a pitch past 0 to 127; lengths stay                                                                                                                                                                                      |
| S18 | A paste asks              | A sound or track paste onto notes asks "Paste over Kick on T1?" or "Paste over T2?" in text, "24 notes" (those it replaces) and "OK pastes, Cancel keeps" in dim; "Can't undo. " opens the line when `cut_cost` of the replaced notes is over `UNDO_BLOCKS`. A bar never asks and keeps its undo whatever its size (`shortcut:` comment)                                                                                                                                                                                                                                                                                                                                 |
| S19 | A paste and memory        | All or nothing (Project model): the paste runs before any later event once no version waits for its report, so every free block can be taken. It builds the tree on the side, taking blocks only while `RESERVE` are free (each insert) or while a removal's `cut_cost` leaves them. Short: the half-built tree goes and nothing changed; the kept version gives way when that frees blocks (`gives_way`: an ended action's silently, the open one's with "Undo lost") and the paste tries again once the reports are in; otherwise "Not enough memory" in red. Done: the counts move and the track takes the tree (`edit`), its moment the press or OK plus `EDIT_LEAD` |
| S20 | Scenes                    | A clear without undo needs a quarter of the note memory filled, tens of thousands of taps through the panel: unit tests cover it, no scene                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| S21 | Pictures and sounds       | Only the new questions and messages are new; no earlier scene's frames or audio change                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

## Global Constraints

- **The rule above.**
- Chromium only. Bit-identical: the same inputs and storage replies give the same audio, frames,
  lights, messages and written files in every build.
- The core is `no_std`, never allocates, has no statics and no platform code. Code under the
  `harness` feature and `cfg(test)` may use `std`.
- Time: 1,920 ticks a beat, 480 a sixteenth, 7,680 a whole note.
- Working memory stays within `budget.toml`'s 2 MB, checked when the core builds: 2,087,712 of
  2,097,152 bytes are used. This plan adds about 2 KB (the erase tables, the removal ring, the
  clipboard and the paste). If the device outgrows the budget, or the worst case outgrows
  `worst_batch_operations`, report the size and stop: the budgets are the owner's.
- Note memory rules as before: the audio part never waits and never writes note memory; a block is
  taken only while `step`'s room rules hold (`RESERVE`); removals may use the reserve. An event
  sends at most `MAX_MESSAGES_PER_EVENT` (9) messages and publishes each track at most once.
- Look's rules as before: mixed case; colours are the palette's named entries.

## Review Focus

The five cases the specs imply but the rules above do not test, most likely first. Each has its test
in the task named.

1. **Two pads of one sound held under CANCEL, one let go:** the sound stays silent until the second
   is let go, and each removal takes only its own span (Task 4,
   `two_pads_of_one_sound_erase_until_both_are_let_go`).
2. **A paste into the bar playing:** the pasted notes after its moment play in this pass, those
   before it from the next, and no note starts twice (Task 6,
   `a_paste_into_the_bar_playing_plays_from_its_moment`).
3. **A sound's notes pasted onto that same sound:** it asks, and OK leaves the same notes, not
   doubled, with the counts as they were (Task 6, `a_sound_pasted_onto_itself_changes_nothing`).
4. **A copy whose source changes before the paste:** the paste gives the notes as they were at the
   copy (Task 6, `a_paste_gives_the_notes_as_they_were_at_the_copy`).
5. **STOP or a jump while an erase is held, then the pad let go:** the removal ends at the press,
   the music plays the sound again, and the release sends and removes nothing (Task 4,
   `stop_or_a_jump_ends_a_held_erase`).

## Not in this plan

- Whole patterns: CLEAR, COPY and PASTE in a pattern's picker on PATTERN's Patterns page come with
  the pattern list in Milestone 5, and so does the clipboard's pattern kind.
- A pattern switch during an erase, and a meter change during an erase read exactly (S10's
  `shortcut:`): Milestone 5, which keeps the old meter for the output delay anyway.
- The open plan 3 question (an ended action's undo dropped only when that makes enough room):
  `gives_way` follows the rule as built, so a paste that is refused can still cost it.

## Shared formats

### Holds (`src/control/held.rs`)

- `pub(super) enum Holder { Cancel, Copy, Steps }` and `Control::holder(&self) -> Option<Holder>`
  (S1).
- `Buttons::pressed_at(&self, button: Button) -> Option<u64>`: the sample of a held button's press.
- `Control` gains `key_notes: u16`: a bit for each key of the shown octave at whose pitch the
  selected sound has a note on the track, as the latest round left it (S4).

### Erasing and clearing (`src/control/erase.rs`, new)

- `MessageKind::Erase { track: u8, sound: SoundNumber, pitch: Option<u8> }` and
  `MessageKind::EndErase { of: Option<(u8, SoundNumber, Option<u8>)>, until: u64 }`.
- `sequencer::ERASES = 16`.
  `Sequencer::erase(&mut self, track: u8, sound: SoundNumber, pitch: Option<u8>)`,
  `Sequencer::end_erase(&mut self, of: Option<(u8, SoundNumber, Option<u8>)>, until: u64)` (the
  first running entry of that kind, or every running one) and
  `Sequencer::due_tick(&self, sample: u64) -> u64` (the first tick whose sample is `sample` or
  later). `play` and `stop` drop every entry (S9, S12).
- `pub(super) struct Erasing { source: Source, sound: SoundNumber, pitch: Option<u8>, tick: u64, from: Key }`:
  a running erase, `tick` the first due at its hit and `from` that tick's place. `Control` gains
  `erases: [Option<Erasing>; ERASES]` and `removals: Ring<(Cut, u64), ERASES>` (each ended erase's
  cut and the sample its removal is stamped with).
- `Control::erase(&mut self, source: Source, sound: SoundNumber, pitch: Option<u8>, sample: u64, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>)`
  and
  `Control::end_erases(&mut self, of: Option<Source>, sample: u64, ended_by_transport: bool, messages: &mut Producer<'_, Message, MESSAGE_QUEUE>)`.
- `Question::Clear { track: u8, notes: Option<(SoundNumber, Option<u8>)>, count: u32, undoable: bool }`
  (`view.rs`): `notes` none for the whole track.
- `Control::ask_clear(&mut self, track: u8, notes: Option<(SoundNumber, Option<u8>)>, store: &Store<'_>)`
  and
  `Control::clear(&mut self, track: u8, notes: Option<(SoundNumber, Option<u8>)>, keep: bool, sample: u64, versions: &mut Producer<'_, Version, VERSION_QUEUE>, store: &mut Store<'_>)`.

### Removals (`src/control/bars.rs`)

- `pub(super) enum Cut { Change(Change), Notes { track: u8, sound: SoundNumber, pitch: Option<u8>, from: Key, to: Key } }`:
  `Notes` takes the notes of `sound` (of `pitch`, or every pitch) keyed in `from..to`, or outside
  `to..from` when `to <= from`; a whole sound is `Key::at(0, 0)..Key::MAX`. `Trim` holds a `cut` in
  place of its `change`; a `Notes` cut walks the current pattern's bars one move each, as a
  signature's does, on its own track only.

### The clipboard (`src/control/clipboard.rs`, new)

- `pub(super) struct Clip { tree: Tree, what: Clipped }` and
  `pub(super) enum Clipped { Bar(u16), Sound(SoundNumber), Track }`. `Control` gains
  `clip: Option<Clip>`, `copy_at: u16` and `paste: Option<Paste>`.
- `Control::copy(&mut self, track: u8, what: Clipped, store: &mut Store<'_>)` (S13, S14) and
  `Control::empty_clip_of(&mut self, sound: SoundNumber, store: &mut Store<'_>)` (S15).
- `Question::Paste { count: u32, undoable: bool }` (`view.rs`).
- `pub(super) struct Paste { sample: u64, bar: u16, keep: bool }`: `bar` the target of a bar clip.
- `Control::shift_copy(&mut self, sample: u64, store: &Store<'_>)` (S16, S18) and
  `Control::next_paste(&mut self, versions: &mut Producer<'_, Version, VERSION_QUEUE>, store: &mut Store<'_>) -> ControlFlow<()>`
  (S17, S19).
- `Control::gives_way(&self) -> bool` (`undo.rs`): `room`'s condition, a kept tree that differs from
  the live one and is not empty; `room` uses it.

## File structure

**`packages/groovebox-core/crates/groovebox-core/src/`:**

- `control/held.rs` (`Holder`, `holder`), `control/buttons.rs` (`pressed_at`), `control/mod.rs`
  (`hit`, `press`, `lights`, `step`'s `key_notes`, the field): Task 2.
- `control/erase.rs` (create), `control/bars.rs` (`Cut`, `Trim`, `next_removal`), `control/view.rs`,
  `control/draw.rs`, `control/mod.rs` (`mod erase`, `hit`, `press`, the question's OK): Task 3.
- `message.rs`, `sequencer.rs`, `audio/mod.rs`, `control/erase.rs`, `control/undo.rs` (`going`),
  `control/transport.rs`, `control/mod.rs` (`end`, `release`, `step`'s removals): Task 4.
- `control/clipboard.rs` (create), `control/pool.rs` (`delete_sound`), `control/mod.rs`
  (`mod clipboard`, the fields, `hit`, `press`, `release`, REMOVE UNUSED): Task 5.
- `control/clipboard.rs`, `control/undo.rs` (`gives_way`), `control/view.rs`, `control/draw.rs`,
  `control/mod.rs` (SHIFT + COPY, the question's OK, `step`'s paste): Task 6.
- Tests: `control/tests/holds.rs` (Task 2), `control/tests/erase.rs` (Tasks 3, 4),
  `control/tests/copy.rs` (Tasks 5, 6), each listed in `control/tests.rs`; `sequencer.rs`' and
  `audio/mod.rs`' tests (Task 4).

**`packages/groovebox-core/scenes/`:** create `erase.scene` and `copy-paste.scene` (Task 7).

**`apps/groovebox/`:** `source/gallery/states.ts`, `tests/gallery.test.ts` (Task 7).

**Repo root:** `.changeset/groovebox-erase-clear-copy.md`: create (Task 7). The specs: modify (Task
1).

---

### Task 1: The specs record the decisions

Docs only, stated as the current design.

**Files:**

- Modify, in `docs/superpowers/specs/`: `2026-11-05-groovebox-workflow-b-design.md`,
  `2026-11-06-groovebox-project-model-design.md`, `2026-11-07-groovebox-look-design.md`,
  `2026-11-03-groovebox-workflow-a-design.md`, `2026-10-26-groovebox-core-browser-design.md`.

**What each spec gains:**

- **Workflow B:** "When a button acts": answers 1 and 2 (S1, S3). "Erasing and clearing": answer 3
  and S6's lines; answer 4; S8 to S11 in plain words (silent from the hit, the notes go when the
  erase ends, STOP and a jump end it, several pads at once, the action). "Copying": S13, answer 5
  and S14, S16 and S17 with answer 6, S18. "Bindings": COPY held + T1–T4 and CANCEL held + T1–T4
  keep the current track; CANCEL held + pad, key and COPY held + pad name what they point at in KEYS
  mode. "What the header gains": the copy notices, Nothing to copy, Nothing to paste and No sound
  selected.
- **Project model:** "Erasing while playing": S9 and S10 in place of "between the two timestamps",
  the removal running as a length cut's does. "Big edits": a sound's clear removes bar by bar (S7);
  a paste builds on the side once every version is reported and goes in whole (S19), a bar paste no
  longer "copies one bar's blocks" but inserts its notes. "Undo, the clipboard and running out of
  memory": the clipboard holds a tree and what was copied (S13); a clear's and a paste's "too big"
  (S7, S18).
- **Look:** "The header", messages: the copy notices, Nothing to copy, Nothing to paste and No sound
  selected in the accent. "Shared parts", a question: the clear and paste questions of S6 and S18.
  "Lights", pads: which pads blink (S4) and answer 7 with S5.
- **Workflow A:** "PADS mode": under CANCEL or COPY with a picker, a question or the panel open a
  pad acts as there (S1).
- **Overview:** the three points of "On the device" leave "Open points for planning"; the Milestone
  4 line notes that whole patterns' clear, copy and paste come with the pattern list.

- [ ] **Step 1: Edit the five specs**
- [ ] **Step 2: Check them**

  Run: `npx prettier --check docs/superpowers/specs/*.md` from the repo root. Expected: no file
  needs formatting.

- [ ] **Step 3: Commit**

  `git commit -m "Record the groovebox erase, clear and copy decisions in the specs"`

---

### Task 2: What a pad does under a hold, and which pads blink

**Files:**

- Create: `src/control/tests/holds.rs`.
- Modify: `src/control/held.rs`, `src/control/buttons.rs`, `src/control/mod.rs`,
  `src/control/tests.rs`.

**Interfaces:**

- **Consumes:** `held_steps`, `Buttons::first_held`, `toggle_held`, `take`, `beat_on`.
- **Produces:** `Holder`, `holder`, `pressed_at`, `key_notes` (Shared formats). Tasks 3 to 5 give
  the pointing pad its action in `hit`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/holds.rs`, on T1 with Syn 1 on pads 1 and 3 and Syn 2 on pad 2 (`synth_on`),
  notes put by hand (`put`) where said, STEP shown:

```rust
#[test] fn under_cancel_or_copy_a_pad_only_points() {
    // S2: CANCEL held, pad 2 hit: no NoteOn, pad 1 and Syn 1 stay selected, STEP's cursor stays on
    // lane 1; recording: no take goes in at the release; CANCEL let go: the cell's notes stay (no
    // tap); the same under COPY and for a MIDI note 61 in PADS mode
}
#[test] fn the_first_of_cancel_copy_and_a_step_decides_a_pad() {
    // answer 1: step 5 held, then CANCEL, pad 2: Syn 2 sounds and goes in at step 5; CANCEL, then
    // step 5, then pad 2: no NoteOn, no note added; COPY then CANCEL: pad 2 sends no NoteOn
}
#[test] fn a_step_under_cancel_or_copy_does_nothing() {
    // answer 2: CANCEL held, step 5 pressed and let go: no note, no NOTE strip, the cursor's step
    // stays; held 400 ms: no strip; the same under COPY; under MENU step 8 still shows SETTINGS
}
#[test] fn a_taken_cancel_or_copy_makes_no_pad_point() {
    // CANCEL pressed under MENU, MENU let go: pad 2 plays and selects; SHIFT + CANCEL, SHIFT let
    // go, CANCEL held: pad 2 plays; a picker open and CANCEL held: pad 2 sounds, selects nothing
    // and the picker stays
}
#[test] fn the_pads_with_notes_blink_with_the_beat_under_cancel_or_copy() {
    // S4, S5, answer 7: notes of Syn 1 only; stopped at 120 BPM (24,000 samples a beat), CANCEL
    // pressed at 10_000: pads 1 and 3 lit at 10_000 and 21_999, dark at 22_000 and 33_999, lit at
    // 34_000; pad 2 as without CANCEL; T1 lit as usual; playing: pads 1 and 3 lit exactly when
    // `beat_on`; the same under COPY; CANCEL let go: pad 1 lit steadily again
}
#[test] fn in_keys_mode_the_keys_with_notes_blink() {
    // KEYS on T1, Syn 1 selected with notes at C4 and E4: under CANCEL keys 1 and 5 blink, the
    // others as without; under COPY all twelve blink; with no note of Syn 1 none blinks
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run, from `packages/groovebox-core`: `cargo test -p groovebox-core --lib -- holds`. Expected: the
  new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S1 to S5**

  - `holder` is `first_held` over CANCEL, COPY and the steps `held_steps` gives, none while a
    picker, a question or the panel is open. `hit` replaces its `held` with it: `Steps` acts as
    `held` did; `Cancel` and `Copy` return before it selects a pad or sets `last_key`, since a
    pointed key is not played, with `buttons.used()` as any hit.
  - `press`: a step with `holder` at `Cancel` or `Copy` is taken, after the MENU and PAGE step arms.
  - `lights`: while `holder` is `Cancel` or `Copy`, the pads of S4 show the blink of S5 in place of
    their own light. `step` fills `key_notes` from the track's tree while CANCEL decides in KEYS
    mode, with the `shortcut:` comment "reads the whole track every round while CANCEL is held in
    KEYS mode; keep a per-pitch count if a long pattern makes it slow on the device".

- [ ] **Step 4: Run every core test**

  Run: `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Let a groovebox pad only point under CANCEL or COPY and blink the pads they act on"`

---

### Task 3: Clearing a sound's or a track's notes

**Files:**

- Create: `src/control/erase.rs`, `src/control/tests/erase.rs`.
- Modify: `src/control/bars.rs`, `src/control/view.rs`, `src/control/draw.rs`, `src/control/mod.rs`,
  `src/control/tests.rs`.

**Interfaces:**

- **Consumes:** `holder` (Task 2); `changes`, `forget`, `edit`, `cut_cost`, `UNDO_BLOCKS`, `Trim`,
  `next_removal`, `counted`, `name`, `draw_question`.
- **Produces:** `Cut`, `Question::Clear`, `ask_clear`, `clear` (Shared formats). Task 4 queues
  `Cut::Notes` for each erase.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/erase.rs`, on T1 with Syn 1 on pad 1 and Syn 2 on pad 2, stopped:

```rust
#[test] fn cancel_and_a_pad_while_stopped_asks_to_clear_its_sound() {
    // answer 3, S6: Syn 1 on steps 1 and 5, Syn 2 on 9; CANCEL + pad 1: Clear { track 0, notes
    // (syn_1, None), count 2, undoable true }, drawn "Clear Syn 1 on T1?" in TEXT, "2 notes" and
    // "OK clears, Cancel keeps" in DIM; CANCEL let go: still open; OK: Syn 1's notes gone, Syn 2's
    // stays, count(syn_1) 0, one version of track 0; SHIFT + CANCEL brings them back with "Undo"
}
#[test] fn a_new_tap_of_cancel_keeps_the_notes() {
    // the question open, CANCEL tapped: closed, both notes stay, SHIFT + CANCEL takes back the
    // action before
}
#[test] fn nothing_to_clear_asks_nothing() {
    // Syn 2 with notes on T2 only: CANCEL + pad 2 on T1: no question; an empty pad: none; an
    // empty T3: none
}
#[test] fn in_keys_mode_cancel_and_a_key_clears_that_pitch() {
    // KEYS, Syn 1 at C4 twice and E4 once: CANCEL + key 5: "Clear Syn 1 E4 on T1?", "1 note"; OK:
    // only the E4 goes
}
#[test] fn cancel_and_a_track_button_asks_to_clear_that_track() {
    // three notes of two sounds on T2, T1 current: CANCEL + T2: "Clear T2?", "3 notes"; T1 stays
    // current; OK: T2's tree empty, one version of track 1, the counts 0; the same while playing
}
#[test] fn a_clear_while_playing_lets_sounding_notes_ring() {
    // playing, a 2-beat note of Syn 1 sounding: CANCEL + T1, OK at s: the version's moment is
    // s + EDIT_LEAD, no NoteOff before the note's own end, no T1 note starts after the moment
}
#[test] fn a_clear_over_the_undo_budget_asks_cant_undo() {
    // notes of Syn 1 put until `cut_cost` exceeds UNDO_BLOCKS (the helper of the undo tests that
    // lets go of each tree it replaces), a tap to undo before: "Can't undo. Clear Syn 1 on T1?";
    // Cancel: nothing changes and SHIFT + CANCEL still takes back the tap; again and OK: gone and
    // "Nothing to undo"
}
#[test] fn a_sound_clear_short_of_room_runs_bar_by_bar() {
    // Syn 1 and Syn 2 alternate over 16 bars; `fill_until` leaves fewer free blocks than the
    // removal copies: `undoable` false; OK: the removal sends versions over several rounds,
    // waiting for reports, never panics, and ends with no Syn 1 note and every Syn 2 note
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- erase`. Expected: the new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S6 and S7**

  - `hit`: with `holder` at `Cancel` while stopped, `ask_clear(track, Some((sound, pitch)))` for the
    pointed sound (`pitch` some in KEYS mode). `press`: T1 to T4 with `holder` at `Cancel` take the
    T and call `ask_clear(t, None)`, after the SHIFT + T arm.
  - `ask_clear` counts the notes (`on_tracks` for a sound or a track, the tree for a pitch) and asks
    only with some, `undoable` as S7.
  - `clear`: `changes`, then `forget` unless `keep`; a whole track `edit`s `Tree(None)` and counts
    its notes off; a sound or pitch starts `trim` with `Cut::Notes` over the whole pattern.
    `next_removal` matches on the cut: a `Notes` cut removes, bar by bar on its track, the notes
    `is_of` takes in its keys, counting each off; `doomed` and `undo_cost` keep `Change`.
  - The question's OK calls `clear` with `undoable` as `keep`; `draw` writes its lines.

- [ ] **Step 4: Run every core test**

  Run: `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Clear a groovebox sound's or track's notes with CANCEL after a question"`

---

### Task 4: Erasing while playing

**Files:**

- Modify: `src/message.rs`, `src/sequencer.rs`, `src/audio/mod.rs`, `src/control/erase.rs`,
  `src/control/undo.rs`, `src/control/transport.rs`, `src/control/mod.rs`,
  `src/control/tests/erase.rs`.

**Interfaces:**

- **Consumes:** `holder` (Task 2); `Cut::Notes`, `Trim` (Task 3); `send`, `moment`, `player`,
  `Sequencer::place`, `going`.
- **Produces:** `MessageKind::Erase`, `MessageKind::EndErase`, `ERASES`, `Sequencer::erase`,
  `end_erase`, `due_tick`, `Erasing`, `Control::erase`, `end_erases`, `erases`, `removals` (Shared
  formats).

- [ ] **Step 1: Write the failing tests**

  In `sequencer.rs`' tests:

```rust
#[test] fn an_erase_starts_nothing_of_its_sound_until_it_ends() {
    // two tracks, sound 1 and 2 on every beat: erase(0, 1, None) at beat 2: track 0's sound 1
    // starts nothing on beats 2 to 4, sound 2 and track 1 play; with a pitch only that pitch
}
#[test] fn an_ended_erase_skips_its_notes_until_its_until() {
    // end_erase at beat 3 with `until` just past beat 3's sample: beat 3 silent, beat 4 plays; the
    // entry is gone after it
}
#[test] fn end_erase_ends_the_first_running_entry_of_its_kind_or_all() {
    // two entries of sound 1 on track 0: one ended, sound 1 still silent; `of` none: both end
}
#[test] fn play_and_stop_drop_every_erase() {}
#[test] fn a_full_table_drops_a_new_erase() {
    // 2 * ERASES entries, one more: nothing panics and its notes play
}
#[test] fn due_tick_is_the_first_tick_at_or_after_a_sample() {}
```

In `audio/mod.rs`' tests:

```rust
#[test] fn the_audio_part_plays_no_note_of_an_erase() {
    // a version with a note on beat 2, `Erase` before it: no voice starts; `EndErase` with an
    // `until` before the next pass's beat 2: it plays there
}
```

In `control/tests/erase.rs`, playing 1 bar of 4/4 at 120 BPM with Syn 1 on every beat and Syn 2 on
every off-beat on T1:

```rust
#[test] fn cancel_and_a_pad_while_playing_silences_its_sound_at_once() {
    // S8: CANCEL, pad 1 hit at s: `Erase { 0, syn_1, None }` at s, no NoteOn for the pad; the
    // control part's sequencer starts no Syn 1 note due at s or later, Syn 2's play; a pad with no
    // notes on the track sends nothing
}
#[test] fn letting_go_removes_what_went_silent() {
    // S9, S10, answer 4: hit between beats 1 and 2, pad let go at r between beats 3 and 4:
    // `EndErase { Some((0, syn_1, None)), until: r + EDIT_LEAD }` at r; before r the step lights
    // still show beats 2 and 3; after the removal beats 2 and 3 are gone, beats 1 and 4 stay, one
    // version at `until`, count(syn_1) 2
}
#[test] fn an_erase_across_the_loop_point_removes_both_ends() {
    // hit after beat 4, let go between beats 1 and 2 of the next pass: beats 4 and 1 gone
}
#[test] fn an_erase_held_a_pass_or_more_removes_every_note_of_the_sound() {}
#[test] fn cancel_let_go_first_ends_every_erase_as_one_action() {
    // pads 1 and 2 held under CANCEL, CANCEL let go: one `EndErase { None, .. }`, both removals;
    // one SHIFT + CANCEL brings back both
}
#[test] fn two_pads_of_one_sound_erase_until_both_are_let_go() {
    // Review Focus 1: Syn 1 also on pad 3; pads 1 and 3 hit under CANCEL a beat apart; pad 1 let
    // go: only pad 1's span removed, Syn 1 still silent; pad 3 let go: its span removed
}
#[test] fn stop_or_a_jump_ends_a_held_erase() {
    // Review Focus 5: STOP while held: the span up to STOP's press removed, no `EndErase`; PLAY
    // with the pad still held: Syn 1 plays, its release sends and removes nothing; the same with
    // SHIFT + PLAY jumping while held
}
#[test] fn in_keys_mode_an_erase_takes_only_that_pitch() {}
#[test] fn an_erase_in_the_count_in_starts_at_the_patterns_start() {
    // REC armed with COUNT-IN, PLAY, CANCEL + pad 1 in the count-in, let go after beat 2: beats 1
    // and 2 gone; let go in the count-in: nothing removed
}
#[test] fn an_erase_while_recording_joins_the_pass() {
    // REC on, a hit of Syn 2 goes in, an erase of Syn 1, REC off: one undo takes back both
}
#[test] fn at_most_sixteen_erases_run_at_once() {
    // KEYS, Syn 1 with notes at 17 pitches, CANCEL and 17 MIDI notes: the 17th sends no `Erase`
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- erase`. Expected: the new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S8 to S12**

  - The sequencer's table holds `{ track, sound, pitch, until: Option<u64> }` entries; `advance`
    starts nothing for a note an entry matches while it runs or while the note's sample is before
    its `until`, and drops an ended entry once `until` is at or before what it advanced to. The
    audio part applies both messages to its sequencer.
  - `hit`: with `holder` at `Cancel` while playing, `erase` for the pointed sound when it has notes
    on the track and fewer than `ERASES` run: it sends `Erase`, tells `player`, and keeps
    `due_tick(sample)` and its place (the pattern's start in the count-in).
  - `end_erases`: each ended erase's `to` is the place of `due_tick` at its end, as S10; its cut
    goes on `removals` with the end's sample. Unless `ended_by_transport`, `until` is the later of
    `sample + EDIT_LEAD` and `moment`, and one `EndErase` goes (`of` none when ending all), also to
    `player`. `end` calls it for its source, `release` of CANCEL for all, `stop` and a jump in
    `play` before their message with `ended_by_transport`.
  - `step`: with no `trim` running, the next of `removals` starts one before any later event.
    `going` also holds while an erase runs or `removals` is not empty.
  - The `shortcut:` comment at the place reading: "a meter change during the hold is read at the
    end, so a note can stay silent once or go after sounding; keep each erase's meter if Milestone
    5's pattern switches make that common".

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Erase a groovebox sound's notes as the music passes while CANCEL and its pad are held"`

---

### Task 5: Copying

**Files:**

- Create: `src/control/clipboard.rs`, `src/control/tests/copy.rs`.
- Modify: `src/control/pool.rs`, `src/control/mod.rs`, `src/control/tests.rs`.

**Interfaces:**

- **Consumes:** `holder` (Task 2); `say`, `HeaderMessage`, `cursor_at`, `unreported`, `Store::hold`,
  `Store::release`, `delete_sound`.
- **Produces:** `Clip`, `Clipped`, `clip`, `copy_at`, `copy`, `empty_clip_of` (Shared formats).

- [ ] **Step 1: Write the failing tests**

  In `control/tests/copy.rs`, on T1 with Syn 1 on pad 1 and Syn 2 on pad 2, stopped:

```rust
#[test] fn a_tap_of_copy_copies_the_bar_the_cursor_showed_at_its_press() {
    // S13, answer 5: 2 bars, notes in bar 2, the cursor there: COPY tapped: `clip` is the track's
    // tree with `Bar(1)`, "Bar 2 copied" in ACCENT; playing and following, COPY pressed in bar 1
    // and let go in bar 2: "Bar 1 copied"; on SOUND too; held 400 ms: nothing
}
#[test] fn copy_and_a_pad_copies_its_sounds_notes() {
    // Syn 2 with notes, pad 1 selected: COPY + pad 2: `Sound(syn_2)`, "Syn 2 copied", no NoteOn,
    // pad 1 still selected; KEYS: COPY + any key copies the selected sound's notes
}
#[test] fn copy_and_a_track_button_copies_that_track() {
    // COPY + T2: `Track` of T2's tree, "T2 copied", T1 stays current
}
#[test] fn copying_nothing_keeps_the_clipboard() {
    // S14: a bar copied first; then an empty bar, an empty pad, Syn 2 with notes on T2 only, an
    // empty T3: "Nothing to copy" each time and the clipboard still the bar
}
#[test] fn a_long_name_shortens_in_its_notice() {
    // a sound named over the header's room: the message's `name` spans the name
}
#[test] fn a_new_copy_lets_go_of_the_old_tree_after_the_latest_report() {
    // copy a bar, remove its notes (version n, not reported), copy another track: the old tree's
    // blocks are not ready before `applied(n)` and are after it
}
#[test] fn deleting_a_sound_empties_a_clipboard_holding_its_notes() {
    // S15: `Sound(syn_2)`, DELETE of Syn 2 on POOL: none; a bar holding a Syn 2 note: none; a
    // track without Syn 2: stays; a sound copied and its notes then cleared, REMOVE UNUSED: none
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- copy`. Expected: the new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S13 to S15**

  - `press` keeps `copy_at` as the cursor's bar at COPY's press (`cursor_at`); `release` copies
    `Bar(copy_at)` of the current track on a tap. `hit` with `holder` at `Copy` copies the pointed
    sound (KEYS: the selected sound); T1 to T4 with `holder` at `Copy` take the T and copy that
    track, after the SHIFT + T arm.
  - `copy` checks the tree for a note in what it would copy, then holds the tree, releases the old
    clip's tree with `after: self.unreported` and says the notice, the sound's name as `name`.
  - `delete_sound` calls `empty_clip_of` after `forget`; REMOVE UNUSED's OK calls it for each sound
    it removes.

- [ ] **Step 4: Run every core test**

  Run: `cargo test -p groovebox-core --lib`. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Copy a groovebox bar, sound's notes or track with COPY"`

---

### Task 6: Pasting

**Files:**

- Modify: `src/control/clipboard.rs`, `src/control/undo.rs`, `src/control/view.rs`,
  `src/control/draw.rs`, `src/control/mod.rs`, `src/control/tests/copy.rs`.

**Interfaces:**

- **Consumes:** `clip` (Task 5); `edit`, `changes`, `forget`, `room`, `cut_cost`, `counted`,
  `Store::insert`, `Store::remove`, `unchanged_pitch`, `held_steps`, `say`.
- **Produces:** `Question::Paste`, `Paste`, `paste`, `shift_copy`, `next_paste`, `gives_way` (Shared
  formats).

- [ ] **Step 1: Write the failing tests**

  In `control/tests/copy.rs`:

```rust
#[test] fn shift_copy_pastes_a_bar_into_the_cursors_bar() {
    // S16, S17: bar 1 of T1 (Syn 1 on steps 1 and 5, Syn 2 on 9) copied; T2 with a Syn 2 note in
    // bar 2, the cursor there: SHIFT + COPY asks nothing; bar 2 of T2 holds the three at their
    // places and lengths, the old note gone, one version, the counts moved; SHIFT + CANCEL: back
}
#[test] fn shift_copy_pastes_a_sounds_notes_onto_the_selected_sound() {
    // Syn 1 at 60 and 64 on T1 copied; T2 with Syn 3 selected and no notes: they come as Syn 3's
    // at 60 and 64 in the same places, no question
}
#[test] fn a_pasted_sounds_notes_move_with_the_root_note() {
    // answer 6: a sample sound with Root note C3 holding notes at 48 and 50 and one at 120, pasted
    // onto one with Root note C4: 60 and 62, the third (132) dropped
}
#[test] fn pasting_over_notes_asks_first() {
    // S18: onto a sound with 3 notes on the track: Paste { count 3, undoable true }, "Paste over
    // Syn 2 on T2?", "3 notes", "OK pastes, Cancel keeps"; a CANCEL tap keeps; OK replaces; a track
    // onto a track with notes: "Paste over T2?"
}
#[test] fn shift_copy_pastes_a_track_sharing_its_blocks() {
    // COPY + T1, T2 current and empty: SHIFT + COPY: T2's tree is the clip's, no block taken
}
#[test] fn what_no_longer_fits_is_dropped() {
    // a track of 4 bars copied, LENGTH 2 after the question, pasted onto T2: bars 3 and 4 not
    // there; a bar copied in 4/4 with a note on step 16, signature 3/4, pasted: that note dropped
}
#[test] fn nothing_to_paste_and_no_sound_selected() {
    // an empty clipboard: "Nothing to paste"; a sound's notes with an empty pad selected: "No
    // sound selected", both in ACCENT, nothing changed
}
#[test] fn with_a_step_held_shift_copy_does_nothing() {}
#[test] fn a_paste_is_one_action_and_undo_brings_back_what_it_replaced() {
    // the counts and POOL's "no pad, no notes" follow the undo
}
#[test] fn a_paste_into_the_bar_playing_plays_from_its_moment() {
    // Review Focus 2: playing a 1-bar pattern, a bar pasted at s in beat 2: notes after
    // s + EDIT_LEAD start in this pass, those before it in the next, none starts twice
}
#[test] fn a_sound_pasted_onto_itself_changes_nothing() {
    // Review Focus 3: Syn 1 copied and selected: it asks; OK: the same notes, count(syn_1) as it was
}
#[test] fn a_paste_gives_the_notes_as_they_were_at_the_copy() {
    // Review Focus 4: bar 1 copied, a note of it removed, the bar pasted into bar 2: bar 2 holds
    // the removed note too
}
#[test] fn a_paste_waits_for_reports_before_it_builds() {
    // a version not reported: SHIFT + COPY sends no version until `applied`, then one whose moment
    // is the press plus EDIT_LEAD
}
#[test] fn a_paste_short_of_room_changes_nothing() {
    // S19: a sound's notes over many bars, `fill_until` short of the copies: "Not enough memory"
    // in RECORD, the tree, counts and blocks as before, no version, SHIFT + CANCEL takes back the
    // action before; with an ended action's undo whose blocks make the room: the paste goes in, no
    // "Undo lost", and SHIFT + CANCEL takes back the paste
}
#[test] fn a_paste_while_recording_joins_the_pass_and_can_lose_its_undo() {
    // REC on, a hit goes in, a paste: one undo takes back both; memory short during the paste:
    // "Undo lost" and the paste goes in
}
#[test] fn a_paste_over_the_undo_budget_asks_cant_undo() {
    // "Can't undo. Paste over Syn 2 on T1?"; OK: pasted and "Nothing to undo"
}
```

- [ ] **Step 2: Run them to verify they fail**

  Run: `cargo test -p groovebox-core --lib -- copy`. Expected: the new tests FAIL to build or FAIL.

- [ ] **Step 3: Implement S16 to S19**

  - `press`: SHIFT + COPY takes COPY after the overlay arm and calls `shift_copy` unless a step is
    held (`held_steps`). `shift_copy` says S16's notices, asks S18's question or starts `paste` with
    `keep` true; the question's OK starts it with `undoable` as `keep`.
  - `step` runs `next_paste` after a removal and before any later event, breaking while
    `store.waiting()` or the version queue lacks room.
  - `next_paste` builds from the track's tree as S17 says, inserting the clip's notes in key order;
    on a shortage it releases what it built and either lets the kept version go (`gives_way`, with
    "Undo lost" while an action is open) and breaks to wait for the reports, or says "Not enough
    memory" and ends. Done, it moves the counts (a bar: the bar's notes in both trees; a sound: two
    counts; a track: both trees, as `undo` does with its `shortcut:`), calls `edit` with the paste's
    sample, then `forget` unless `keep`, and ends.
  - The `shortcut:` comment where a bar is pasted: "a bar never asks, so its undo is kept whatever
    its size; ask as a sound's paste does if a bar can outgrow `UNDO_BLOCKS`".

- [ ] **Step 4: Run every core test and clippy**

  Run: `cargo test -p groovebox-core --lib` and
  `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Paste the groovebox clipboard with SHIFT + COPY"`

---

### Task 7: The scenes, the gallery, the changeset and a look

**Files:**

- Create: `scenes/erase.scene`, `scenes/copy-paste.scene`,
  `.changeset/groovebox-erase-clear-copy.md`.
- Modify: `apps/groovebox/source/gallery/states.ts`, `apps/groovebox/tests/gallery.test.ts`.

**What the scenes do** (Workflow B's drift scenes "overdub passes and an erase" and "copy and paste,
undo and redo"; Project model's "a paste of thousands of notes while playing", "a clear with undo"
and "a deleted sound with notes in the clipboard"; through the panel only, each frame named in the
scene's comments):

- `erase.scene`, on the factory project's T1: Kick on steps 1, 5, 9 and 13 by taps; PLAY; two
  overdub passes, Hat on the off-beats, then Snare on beats 2 and 4; CANCEL held and the Hat pad
  held from beat 4 into beat 2 of the next pass (frame: STEP during the hold with every hat still
  drawn, answer 4), then let go (frame: the hats of beats 4 and 1 gone; the audio of the next pass
  without them); SHIFT + CANCEL brings them back; STOP; CANCEL + Snare's pad (frame: "Clear Snare on
  T1?"), OK, SHIFT + CANCEL; CANCEL + T1 (frame: "Clear T1?"), a CANCEL tap.
- `copy-paste.scene`, on T1: Hat on all 16 steps, Kick on 1, 5, 9 and 13, Snare on 5 and 13; COPY
  tapped (frame: "Bar 1 copied"); LENGTH 64 on PATTERN's Bars page; the cursor moved a bar at a time
  with SHIFT + right and SHIFT + COPY in each of bars 2 to 64 (1,536 notes); PLAY; COPY + T1, T4,
  SHIFT + COPY (a track of 1,536 notes pasted while playing); T1, COPY + Hat's pad, Cowbell's pad
  selected, SHIFT + COPY (frame: "Paste over Cowbell on T1?" if it has notes, or straight in: 1,024
  notes copied while playing); SHIFT + CANCEL and again; STOP; POOL, DELETE of Hat and OK, SHIFT +
  COPY (frame: POOL with "Nothing to paste").

- [ ] **Step 1: Write the scenes**
- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected: PASS: every scene
  plays the same natively and in both `.wasm` builds. No earlier scene's frames or `expect-audio`
  change (S21), and 104 byte-only PNG re-encodes are restored as in plans 2 and 3: stop and report
  any frame or audio that does change. The core builds within the working memory budget and the
  worst case within `worst_batch_operations`.

- [ ] **Step 3: The gallery**

  `states.ts` gains "STEP during an erase", "The clear question", "STEP with a bar copied", "The
  paste question" (when the scene opens it) and "POOL with nothing to paste". `gallery.test.ts`
  lists `erase` and `copy-paste` among the scenes whose every frame has a state.

  Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

Added erasing, clearing and copying to the groovebox: CANCEL held with a pad erases its sound as the
music passes or clears it while stopped, CANCEL with T1 to T4 clears a track, and COPY copies a bar,
a sound's notes or a track that SHIFT + COPY pastes. SHIFT + CANCEL takes each of them back.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox erase and copy scenes"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: an erase while playing and its undo, the clear
  questions, the blinking pads, copy and paste of a bar, a sound onto another sound and a track.
  What the owner changes is built, re-blessed as in Step 2 and committed; nothing changed: no
  commit.
