# Groovebox Scales and Chords Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 3 of 6 for Milestone 6 ("Groove"), the first milestone of version 2. The owner split Groove
into six plans on 2026-12-13: the grid; swing and tap tempo; scales and chords; note repeat and the
arpeggiator; step extras; randomization. This plan is written against `c309bb36`.

**Goal:** In KEYS mode the pads play the project's key and scale from pad 1 up, and each track's
CHORD turns a key into a chord: Triads or Sevenths built from the scale, or a shape of its own,
stored by holding PADS/KEYS and playing it. KEY, SCALE, CHORD and OCTAVE sit on a new Keys page of
the PATTERN screen and in a strip while PADS/KEYS is held.

**Architecture:**

- **KEY and SCALE are project entries** of the master list, kept in two project fields as QUANTIZE
  is, and saved in `PROJ`'s pairs. **CHORD and the own shape are track entries**, saved in `TRAK`'s
  pairs. OCTAVE stays the track's field, kept in the view file as today.
- **One small type answers what a key plays:** `Keyboard` (`src/keys.rs`), built from the project
  and a track, gives a pad's note, a pad's chord and the pad that plays a pitch. A `Chord` is a
  lowest pitch and a bit for each semitone above it that sounds, so a single note is a chord of one.
  Nothing else does scale or chord arithmetic.
- **A hit is still one source with one note on,** but that note is a `Chord`: it takes an ID for
  each of its pitches, sends a `NoteOn` and a `NoteOff` for each, records each as an ordinary note
  and edits notes by the whole chord. Every pitch filter (`is_of`, CANCEL's clear and erase) takes
  an `Option<Chord>`.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the shell's gallery. No new dependency.

**Spec:**

- [Groove](../specs/2026-12-13-groovebox-groove-design.md): "Scales and chords", "What else
  changes", "Changes to other specs", "Testing".
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "Selection" (KEYS mode),
  "Octave", "Actions and bindings".
- [Workflow B](../specs/2026-11-05-groovebox-workflow-b-design.md): "Entering and editing notes",
  "Erasing and clearing", "The PATTERN screen", "Bindings".
- [Look](../specs/2026-11-07-groovebox-look-design.md): the header, the strip, the PATTERN screen,
  the lights.
- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): what a project and a track
  keep.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                              | Answer                                                                                                                                                                                                                                                                                 |
| --- | ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | A MIDI keyboard in KEYS mode       | Its own note only (2026-12-18): each key plays exactly the note pressed, as today and as the EP-133's MIDI map does in KEYS mode, whatever KEY, SCALE and CHORD say. Scale and CHORD change only the pads, and a shape is stored from the pads only. The MIDI milestone may revisit it |
| 2   | Chord keys and the notes they edit | The whole chord everywhere (2026-12-18): a step tap enters the last chord played, a held step + chord key adds the chord or takes its notes off if any of them is there, and CANCEL + chord key clears or erases the chord's notes. For single notes, CHORD goes to Off                |

Teenage Engineering's guides (EP-133, OP-XY, OP-Z, read 2026-12-18) have no chord keys like these:
the OP-XY puts a chord on a step by holding the chord and pressing the step, and its and the
EP-133's removal by key works one note at a time.

### Settled by the specs, earlier rulings or the code

| #   | Point                       | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | KEY and SCALE               | Groove: the project's. `KEY` is `ParamId(103)`, `Scope::Project`, a list of C, C#, D, D#, E, F, F#, G, G#, A, A#, B keyed 0 to 11, default 0. `SCALE` is `ParamId(104)`, `Scope::Project`, a list keyed 0 to 12 in the spec's order (Chromatic, Major, Minor, Dorian, Phrygian, Lydian, Mixolydian, Locrian, Harmonic minor, Melodic minor, Major pentatonic, Minor pentatonic, Blues), default 0. They live in `Project::key` and `Project::scale` and travel in `PROJ`'s pairs                                                                              |
| S2  | CHORD and the own shape     | Groove: each track's. `CHORD` is `ParamId(204)`, `Scope::Track`, a list of Off, Triads, Sevenths and Own shape keyed 0 to 3, default 0. `OWN_SHAPE` is `ParamId(205)`, `Scope::Track`, a count from 1 to `i32::MAX`, default 145 (a major triad: bits 0, 4 and 7); no page shows it as a value. Both travel in `TRAK`'s pairs. A `TRAK` whose shape lacks bit 0 or has more than 12 bits is damaged                                                                                                                                                           |
| S3  | OCTAVE                      | Groove's page and strip item; Workflow A: 0 to 8, each track's, kept in the view file as today. `ItemKind::Octave`, shown as its number with its bar filled by octave out of 8. A turn moves it a click an octave, stopping at 0 and 8, in either pad mode. PADS/KEYS + up or down keeps its rule (nothing in PADS mode)                                                                                                                                                                                                                                      |
| S4  | What a pad plays            | Groove: pad 1 is the root `12 × (octave + 1) + KEY` and pad `p` (0 to 11) is degree `p` of the scale: `root + 12 × (p / n) + steps[p % n]`, `n` being the scale's notes. Past 119 (B8) a pad plays nothing: no note, no pointing, no edit, no last key. Chromatic in C is today's mapping                                                                                                                                                                                                                                                                     |
| S5  | What a pad's chord is       | Groove: Off, the pad's note alone. Triads and Sevenths: degrees `p`, `p + 2`, `p + 4` and for Sevenths `p + 6`, by S4's formula past pad 12 too; in Chromatic the shapes 145 (0, 4, 7) and 2,193 (0, 4, 7, 11). Own shape: the stored shape from the pad's note. Notes above 127 are left out                                                                                                                                                                                                                                                                 |
| S6  | One hit, one chord          | Answer 2 and the code: a source still has one note on, now a `Chord`. It takes consecutive IDs, the lowest pitch first, and sends a `NoteOn` for each pitch at the hit's velocity, then a `NoteOff` for each at its release, whatever changed since. `MAX_MESSAGES_PER_EVENT` becomes 12 (a 12-note chord); the audio part holds 12 keys for each pad                                                                                                                                                                                                         |
| S7  | The last chord played       | Workflow B ("a step entered in KEYS mode gets the last key played") and answer 2: `Track::last_key` becomes `Option<Chord>`, set by every KEYS-mode hit to what it played. A step tap in KEYS mode enters it, or before any key the chord pad 1 plays                                                                                                                                                                                                                                                                                                         |
| S8  | Recording a chord           | Groove: each pitch goes in as an ordinary note with the take's start, length, velocity and curve, counted each. The take's room is checked once (`RESERVE` covers 12 notes), so a chord goes in whole or not at all. Its notes share the curve block: each leaf entry holds it (`hold_new`), so it goes with the last note that held it                                                                                                                                                                                                                       |
| S9  | Chord keys and notes        | Answer 2 and Workflow B's rules for one pitch: a held step + key removes the selected sound's notes at any of the chord's pitches there, or where it removed none adds the chord. CANCEL + key asks to clear (stopped) or erases (playing) the notes at the chord's pitches; under CANCEL a key blinks while any of its chord's pitches has notes. The question names a one-note chord as today ("Clear Acid E4 on T1?") and a chord by its lowest note ("Clear Acid A3 chord on T1?")                                                                        |
| S10 | MIDI notes                  | Answer 1: in KEYS mode a MIDI note from 12 to 119 plays itself alone, as today, and is the last chord played as a one-note chord. It never joins a stored shape, and under PADS/KEYS it uses no held button (Workflow A)                                                                                                                                                                                                                                                                                                                                      |
| S11 | Header and lights           | Groove's call: the header shows pad 1's note, "Keys A3", named as Root note names it. Look's lights, read for a scale: pad 1 (the root) is lit, and a pitch with a MIDI note on or sounding in the selected sound lights the pad that plays it, if one does                                                                                                                                                                                                                                                                                                   |
| S12 | The keys strip              | Groove: while PADS/KEYS is held, on every screen, the strip holds the Keys page's Key, Scale, Chord and Octave on encoders 1 to 4. It counts among TEMPO and the held steps by which was pressed first. A turn uses PADS/KEYS, so letting go does not switch the mode. The cursor moves only where the screen shows the Keys page                                                                                                                                                                                                                             |
| S13 | The Keys page               | Groove puts it on PAGE + 5, after REPEAT's page on PAGE + 4. Until plan 4 builds REPEAT's page, Keys is PATTERN's fourth page, PAGE + 4, and plan 4 puts REPEAT's page before it: PATTERN's pages are a list without gaps, and a placeholder for step 4 would be temporary code. It holds Key (1), Scale (2), Chord (3), Octave (4) and Shape (no encoder), header "Pattern Keys". Shape (`ItemKind::Shape`) names the shape's notes counted from C, one space apart ("C E G"), as the strip's values never scroll and the page's value under the cursor does |
| S14 | Storing a shape by the hold | Groove: in KEYS mode, with no picker, question or NOTE panel open and no step, CANCEL or COPY deciding, each pad hit while PADS/KEYS is held plays its note alone and joins the keys pressed since PADS/KEYS went down. At each such hit the shape becomes those keys counted from the lowest and CHORD goes to Own shape, both sent as values. A key that would make the shape span more than 31 semitones or hold more than 12 notes (possible only across octave moves under PADS/KEYS) sounds but does not join. The hit is recorded as any hit           |
| S15 | Storing a shape by the menu | Groove: OK on Shape (or its push) starts a wait, shown as "Play a chord" and then as the names of the keys pressed so far. Pad hits in KEYS mode play their note alone and join as in S14; when the last held pad is let go, the shape and CHORD are stored and the wait ends. OK on Shape again, a press of CANCEL, T1 to T4, a press of PADS/KEYS or another page or screen showing end the wait without storing                                                                                                                                            |
| S16 | Saved projects              | No new format: KEY and SCALE are two pairs more in `PROJ`, CHORD and the shape two more in each `TRAK`. A project saved before this plan opens in C Chromatic with CHORD Off and a major triad                                                                                                                                                                                                                                                                                                                                                                |
| S17 | Working memory              | Each note on gains a `u32`, the audio part 132 held keys, each track two values and the control part a `Shaping`. If the compile-time check asks for more, raise by what it asks rounded up to 4 KB and name it in the report                                                                                                                                                                                                                                                                                                                                 |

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
- In C Chromatic with CHORD Off, a new project's state, every task leaves playing, recording,
  editing and the screens exactly as they are, but for the Keys page and its tile under PAGE on
  PATTERN and the keys strip while PADS/KEYS is held: existing tests keep their assertions, changing
  only how they spell a note's pitch (`Chord::note(60)` where a `Chord` is now asked) and, where
  they draw while PADS/KEYS is held, their strip.
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only in Task 9, with `-- --test-threads=1`. A run stopped for low memory is simply run again.

## Review Focus

- **The top of the range:** key B at octave 8, Sevenths, and a 12-note own shape on the highest pad:
  no pad past B8 sounds and no pitch above 127 is sent, stored or lit. Tasks 3 and 5.
- **A 12-note chord against a nearly full message queue:** the hit waits for room and then sends all
  12 `NoteOn`s, never panicking in `send`. Task 5.
- **KEY, SCALE, CHORD or OCTAVE turned while a chord key is held:** its release ends exactly the
  notes its hit started, by their IDs, and the next hit plays the new chord. Task 5.
- **A damaged project file** whose shape lacks bit 0 or has 13 notes is refused as damaged, never
  played. Task 2.
- **A shape stored across octave moves** under PADS/KEYS, wider than 31 semitones or past 12 notes:
  the extra key sounds and the shape stays as it was. Task 8.

## Not in this plan

- One chord pad held with REPEAT arpeggiating the chord (plan 4), REPEAT's page (plan 4), PITCH
  randomization within the scale (plan 6).
- A MIDI keyboard playing chords (answer 1).
- Look's pictures: none is redrawn; the gallery shows the core's frames beside the old pictures.

## Shared interfaces

```rust
// src/keys.rs (new)
/// The most notes a chord has.
pub const CHORD_NOTES: usize = 12;
/// A major triad: the semitones 0, 4 and 7 (S2).
pub const MAJOR_TRIAD: u32 = 0b1001_0001;
/// Each scale's semitones above its root, in SCALE's key order (S1).
pub const SCALES: [&[u8]; 13];

/// Notes that sound together from one key: `pitch`, the lowest, and `pitch + i` for every bit `i`
/// of `shape`; bit 0 always is set. A single note has shape 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub pitch: u8,
    pub shape: u32,
}
impl Chord {
    pub const fn note(pitch: u8) -> Self;
    /// The pitches, the lowest first.
    pub fn pitches(self) -> impl Iterator<Item = u8>;
    pub fn contains(self, pitch: u8) -> bool;
    /// `self` with `pitch` added, or none when it would span more than 31 semitones or hold more
    /// than `CHORD_NOTES` notes (S14).
    pub fn with(self, pitch: u8) -> Option<Self>;
}

/// What the pads play in KEYS mode on a track (S4, S5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keyboard {
    /// Pad 1's note: `12 × (octave + 1) + KEY`, at most 119.
    pub root: u8,
    /// SCALE's key.
    pub scale: u8,
    /// CHORD's key.
    pub chord: u8,
    /// OWN_SHAPE.
    pub shape: u32,
}
impl Keyboard {
    pub fn note(self, pad: u8) -> Option<u8>;
    pub fn chord(self, pad: u8) -> Option<Chord>;
    /// The pad whose note is `pitch`, if one is.
    pub fn pad(self, pitch: u8) -> Option<u8>;
}

// src/param/mod.rs
pub const KEY: Entry;        // ParamId(103)
pub const SCALE: Entry;      // ParamId(104)
pub const CHORD: Entry;      // ParamId(204)
pub const OWN_SHAPE: Entry;  // ParamId(205)
/// Note names from C, a sharp being "#": `format`'s for a note and the Shape item's.
pub const NOTE_NAMES: [&str; 12];

// src/project/mod.rs
pub key: u8, pub scale: u8                        // Project fields, KEY's and SCALE's values
impl Project { pub fn keyboard(&self, track: u8) -> Keyboard; }

// src/project/track.rs
pub last_key: Option<Chord>                       // was Option<u8>; `key_pitch` goes

// src/control/notes.rs
pub struct Note { /* … */ pub chord: Chord, /* … */ }   // was `pitch: u8`
pub fn start(&mut self, source: Source, track: u8, pad: Option<u8>, chord: Chord, take: Option<Take>) -> Option<NoteId>;

// src/control/pages.rs
ItemKind::Octave, ItemKind::Shape
pub(super) const KEYS: PageDef;

// src/control/mod.rs
fn keyboard(&self) -> Keyboard;                   // the current track's
shaping: Option<Shaping>
enum Shaping { Held(Option<Chord>), Asked(Option<Chord>) }   // S14, S15: the keys joined so far

// Pitch filters, everywhere one was `Option<u8>`: none for every pitch
is_of(note, sound, pitch: Option<Chord>); Cut::Notes::pitch; Erasing::pitch;
Question::Clear::notes: Option<(SoundNumber, Option<Chord>)>;
MessageKind::Erase::pitch, MessageKind::EndErase::of; Sequencer::erase, Sequencer::end_erase
```

## File structure

- `src/keys.rs` (new): `Chord`, `Keyboard`, `SCALES`. `src/lib.rs`: `pub mod keys;`.
- `src/param/mod.rs`: the four entries, `ENTRIES`, `NOTE_NAMES`. `src/project/mod.rs`: `key`,
  `scale`, `keyboard`. `src/project/track.rs`: `last_key`. `src/project/file.rs`: `PROJ`'s pairs,
  the shape's check.
- `src/control/notes.rs`: chords. `src/control/mod.rs`: `hit`, `end`, the lights, `key_notes`,
  `encoder_items`, `set_on`, `value_of`, `change`, `use_item`, PADS/KEYS, `shaping`.
  `src/control/draw.rs`: the header, the Octave and Shape items, the clear question.
  `src/control/pages.rs`: the Keys page. `src/control/steps.rs`, `held.rs`, `erase.rs`, `bars.rs`,
  `record.rs`, `view.rs`: chords and pitch filters. `src/message.rs`, `src/sequencer.rs`,
  `src/audio/mod.rs`, `src/audio/voices.rs`: pitch filters, `MAX_MESSAGES_PER_EVENT`, `HELD`.
- Tests: `src/keys.rs`, `src/param/mod.rs`, `src/project/file.rs`, `src/control/notes.rs`,
  `src/sequencer.rs`, `src/audio/mod.rs`, `src/control/tests/keys.rs` (new, with `mod keys;`),
  `src/control/tests/record.rs`, `holds.rs`, `erase.rs`, `src/control/tests.rs`.
- `scenes/keys.scene` (new) and re-blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`; `.changeset/groovebox-scales-and-chords.md`.
- Specs: Groove, Workflow A, Workflow B, Look, Project model.

---

### Task 1: The specs record scales and chords

**Files:**

- Modify: `docs/superpowers/specs/2026-12-13-groovebox-groove-design.md`,
  `docs/superpowers/specs/2026-11-03-groovebox-workflow-a-design.md`,
  `docs/superpowers/specs/2026-11-05-groovebox-workflow-b-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`.

- [ ] **Step 1: Groove**

  "Chords" gains, after "Recording and the arpeggiator":

  - "**A MIDI keyboard plays its own note (owner's choice, 2026-12-18):** in KEYS mode each key
    plays exactly the note pressed, as on the EP-133, whatever the key, scale and CHORD. They change
    only the pads, and a shape is stored from the pads only."
  - "**A chord key acts as its whole chord (owner's choice, 2026-12-18):** a step tap enters the
    last chord played, a held step + chord key adds the chord or takes its notes off if any of them
    is there, and CANCEL + chord key clears or erases the chord's notes."
  - "My calls: the keys pressed while a shape is stored sound alone and record as any hit; a key
    that would make the shape span more than 31 semitones or hold more than 12 notes sounds but does
    not join."

  "Where key, scale and chord are set" gains: "My calls: OCTAVE turns in either pad mode. The shape
  reads as its notes counted from C ("C E G"). The menu way's wait shows "Play a chord"; OK on the
  shape again, CANCEL, T1 to T4, PADS/KEYS or another page or screen end it without storing."

- [ ] **Step 2: Workflow A**

  - "Selection": KEYS mode's "play the selected sound chromatically" becomes "play the selected
    sound in the project's key and scale, or as chords with the track's CHORD (Groove)".
  - "Octave": "Pad 1 is always C" becomes "Pad 1 is the key's root (Groove)"; "The header shows the
    octave (KEYS C4)" becomes "The header shows pad 1's note (Keys C4, Keys A3)".
  - "Bindings": PADS/KEYS gains "held, shows KEY, SCALE, CHORD and OCTAVE on encoders 1 to 4"; a row
    "PADS/KEYS held + pads | In KEYS mode, store the keys played as the track's chord shape
    (Groove)"; the Pads row's KEYS mode reads "play the selected sound's note or chord".

- [ ] **Step 3: Workflow B**

  - "What a step-entered note gets": in KEYS mode "the last key played" becomes "the last chord
    played, a single note with CHORD Off, or before any key the chord pad 1 plays (Groove)".
  - In KEYS mode a held step + key removes the selected sound's notes at any pitch of the key's
    chord there, or where it removed none adds the chord; CANCEL + key clears or erases the notes at
    the chord's pitches, and the question names a chord by its lowest note ("Clear Acid A3 chord on
    T1?"). With CHORD Off the chord is the key's own note, as before.
  - "The PATTERN screen": a Keys page (KEY, SCALE, CHORD, OCTAVE and the shape, Groove's "Where key,
    scale and chord are set"), PAGE + 4 until REPEAT's page comes before it.

- [ ] **Step 4: Look and the Project model**

  - Look: the header's pad mode is "Keys A3, pad 1's note"; the strip gains "the keys strip (Key,
    Scale, Chord, Octave) while PADS/KEYS is held"; PATTERN gains "Keys, PAGE + 4 until REPEAT's
    page comes before it, header "Pattern Keys", Key on encoder 1, Scale on 2, Chord on 3, Octave on
    4, then Shape, which no encoder holds"; the pads' row reads "pad 1, the key's root, in Keys
    mode".
  - Project model: a project keeps "KEY and SCALE" beside the tempo; a track keeps "CHORD and its
    own chord shape" beside GRID and SWING.

- [ ] **Step 5: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the five specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox scales and chords decisions in the specs"`

---

### Task 2: KEY, SCALE, CHORD and the shape

**Files:**

- Modify: `src/param/mod.rs`, `src/project/mod.rs`, `src/project/track.rs` (the `values` comment),
  `src/project/file.rs`.

**Interfaces:**

- Produces: `KEY`, `SCALE`, `CHORD`, `OWN_SHAPE`, `NOTE_NAMES`, `Project::key`, `Project::scale`.

- [ ] **Step 1: Write the failing tests**

  In `param/mod.rs`: `key_and_scale_are_the_projects_and_chord_and_its_shape_the_tracks`:
  `(KEY.id, KEY.scope, KEY.default) == (ParamId(103), Scope::Project, 0)`,
  `(SCALE.id, SCALE.scope, SCALE.default) == (ParamId(104), Scope::Project, 0)`,
  `(CHORD.id, CHORD.scope, CHORD.default) == (ParamId(204), Scope::Track, 0)`,
  `(OWN_SHAPE.id, OWN_SHAPE.scope, OWN_SHAPE.default) == (ParamId(205), Scope::Track, 145)`;
  `text(&KEY, 10) == "A#"`, `text(&SCALE, 0) == "Chromatic"`, `text(&SCALE, 12) == "Blues"`,
  `text(&CHORD, 3) == "Own shape"`; `SCALE.choices.len() == 13`. The track defaults test becomes
  `defaults::<6>(ENTRIES, Scope::Track) == [65_535, 0, 480, 50, 0, 145]`.

  In `project/file.rs`:

  - `a_project_with_every_saved_field_changed_comes_back_whole` also sets `key = 9`, `scale = 2`,
    `tracks[2]` CHORD 1 and OWN_SHAPE 137.
  - The test of a `TRAK` with only TRACK_LEVEL and MUTE also asserts CHORD 0 and OWN_SHAPE 145, and
    a `PROJ` without the new pairs reads `key == 0` and `scale == 0`.
  - `a_shape_without_its_lowest_note_or_with_13_notes_is_damaged`: a `TRAK` with an OWN_SHAPE pair
    of 136, and another of 8,191: `Err(Bad::Damaged)`; one of 4,095 reads back.
  - The listing test's `PROJ 36` becomes `PROJ 52` and each `TRAK 81` becomes `TRAK 97`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- param:: file::`. Expected: FAIL (no `KEY`).

- [ ] **Step 3: Implement**

  The four entries as S1 and S2, in `ENTRIES` after QUANTIZE and after SWING; KEY's labels are
  `NOTE_NAMES`, which `format` uses for a note's name in place of its local list. `Project` gains
  `key` and `scale`, 0 in `new`. `write_project` and `read_project` give them their `PROJ` pairs as
  they do QUANTIZE. `read_project`'s `TRAK` checks the shape after `take_pairs`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Give groovebox projects a key and scale and tracks a chord"`

---

### Task 3: The keyboard

**Files:**

- Create: `src/keys.rs`. Modify: `src/lib.rs`, `src/project/mod.rs`.

**Interfaces:**

- Consumes: `KEY`, `SCALE`, `CHORD`, `OWN_SHAPE`, `Project::key`, `Project::scale` (Task 2).
- Produces: `Chord`, `Keyboard`, `SCALES`, `CHORD_NOTES`, `MAJOR_TRIAD`, `Project::keyboard`.

- [ ] **Step 1: Write the failing tests**

  In `keys.rs`, with `fn at(root: u8, scale: u8, chord: u8, shape: u32) -> Keyboard` and
  `fn chord(pitch: u8, shape: u32) -> Chord`:

  - `chromatic_in_c_plays_a_semitone_a_pad`: `at(60, 0, 0, 145).note(p) == Some(60 + p)` for every
    pad.
  - `a_scale_puts_its_notes_on_the_pads_from_the_root`: A minor, `at(57, 2, 0, 145)`: 57, 59, 60,
    62, 64, 65, 67, 69, 71, 72, 74, 76; C major pentatonic, `at(60, 10, 0, 145)`: 60, 62, 64, 67,
    69, 72, 74, 76, 79, 81, 84, 86; C blues, `at(60, 12, 0, 145)`: 60, 63, 65, 66, 67, 70, 72, 75,
    77, 78, 79, 82.
  - `pads_past_b8_play_nothing`: `at(119, 0, 0, 145)`: pad 0 119, pad 1 none, `chord(1)` none; C
    major from 108: pad 6 119, pad 7 none.
  - `off_plays_each_pads_note_alone`: `at(57, 2, 0, 145).chord(3) == Some(chord(62, 1))`.
  - `triads_and_sevenths_stay_in_the_scale`: `at(57, 2, 1, 145)`: pad 0 `chord(57, 137)`, pad 2
    `chord(60, 145)`, pad 4 `chord(64, 137)`; `at(57, 2, 2, 145).chord(0) == chord(57, 1_161)`;
    `at(60, 10, 1, 145).chord(0) == chord(60, 529)`.
  - `chromatic_triads_are_major_and_sevenths_major_sevenths`: `at(60, 0, 1, 145).chord(3)` is
    `chord(63, 145)`, `at(60, 0, 2, 145).chord(3)` is `chord(63, 2_193)`.
  - `an_own_shape_starts_on_each_pads_note_whatever_the_scale`: `at(57, 2, 3, 137).chord(1)` is
    `chord(59, 137)`.
  - `chord_notes_above_g9_are_left_out`: `at(108, 0, 2, 145).chord(11) == chord(119, 145)`;
    `at(108, 0, 3, 513).chord(11) == chord(119, 1)`.
  - `pad_finds_the_pad_that_plays_a_pitch`: `at(57, 2, 0, 145)`: 60 → 2, 76 → 11, 61, 56 and 77 →
    none; `at(60, 0, 0, 145)`: 71 → 11, 72 → none.
  - `a_chord_lists_and_holds_its_pitches`: `chord(57, 137).pitches()` is 57, 60, 64; it contains 60
    and not 61 or 56.
  - `a_chord_takes_keys_within_31_semitones_and_12_notes`: `Chord::note(67).with(60)` is
    `chord(60, 129)`, then `.with(63)` is `chord(60, 137)`, `.with(60)` the same;
    `Chord::note(60).with(91)` is `chord(60, 1 | 1 << 31)`, `.with(92)` none; a chord of 12 notes
    `.with` a 13th is none.

  In `project/mod.rs`: `a_tracks_keyboard_takes_the_projects_key_and_scale`: `key = 9`, `scale = 2`,
  `tracks[1]` at octave 3, CHORD 1 and OWN_SHAPE 137:
  `keyboard(1) == Keyboard { root: 57, scale: 2, chord: 1, shape: 137 }`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- keys:: keyboard`. Expected: FAIL (no module).

- [ ] **Step 3: Implement `src/keys.rs` and `Project::keyboard`**

  S4 and S5. `chord` drops the bits whose pitch would pass 127. `pad` is the inverse of `note`
  within the 12 pads. `Track::key_pitch` and its two tests go in Task 4, where its callers change.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox keyboard's scales and chords"`

---

### Task 4: The keys play the scale

**Files:**

- Modify: `src/control/mod.rs` (`PadHit`, `hit`, the lights, `key_notes`, `keyboard`),
  `src/control/steps.rs` (`enter_note`), `src/control/draw.rs` (the header), `src/project/track.rs`
  (`key_pitch` goes), `src/control/tests/keys.rs` (new), `src/control/tests.rs` (`mod keys;`).

**Interfaces:**

- Consumes: `Keyboard`, `Project::keyboard` (Task 3).
- Produces: `Control::keyboard`; `hit` takes `key: Option<u8>`, none being a pad that plays nothing
  in KEYS mode.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/keys.rs`, with `fn a_minor(rig: &mut Rig<'_>)` setting `key = 9`, `scale = 2`
  and the current track's octave to 3, the selected synth on pad 1 and KEYS mode:

  - `keys_play_the_scale_from_the_keys_root`: pad 2 → `note_on(0, 0, sound, 60, 100)`; pad 11 → 76;
    the header ends in "Keys A3".
  - `a_pad_past_b8_does_nothing`: `key = 11`, octave 8, Chromatic: pad 1 sends nothing, is not lit
    and leaves `last_key`; pad 0 plays 119.
  - `the_lights_show_the_pads_of_the_scale`: a MIDI note of 64 lights `pad(4)`, one of 61 only
    `pad(0)` (the root).
  - `under_cancel_the_keys_of_the_scale_with_notes_blink`: the sound's notes at 60 and 61, CANCEL
    held: `rig.control.key_notes == 1 << 2`.
  - `a_step_tap_enters_pad_1s_note_before_any_key`: a tap of step 1 enters `entered(0, sound, 57)`.
  - `a_midi_note_plays_its_own_pitch_whatever_the_scale`: a MIDI note of 61 sends one `NoteOn`
    at 61.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::keys`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `PadHit` passes `self.keyboard().note(pad)`, a MIDI note `Some(note)`. In KEYS mode a `None` key
  returns at once (S4). The header writes "Keys " and `keyboard().root` named by `ROOT_NOTE`'s
  `format`. The lights and `key_notes` find a pitch's pad with `Keyboard::pad`; pad 1 stays lit.
  `enter_note`'s KEYS default before any key is `keyboard().root`. `Track::key_pitch` and its tests
  go; `keys.rs`' first test covers them.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Play the groovebox scale on the keys"`

---

### Task 5: Chords play and record

**Files:**

- Modify: `src/control/notes.rs`, `src/control/mod.rs` (`PadHit`, `hit`, `end`, the lights),
  `src/control/record.rs` (`recorded`), `src/control/steps.rs` (`enter_note`, `added`),
  `src/project/track.rs` (`last_key`), `src/message.rs` (`MAX_MESSAGES_PER_EVENT`),
  `src/audio/voices.rs` (`HELD`), `src/audio/mod.rs` (its test), `src/control/tests/keys.rs`,
  `src/control/tests/record.rs`, `src/control/tests.rs`.

**Interfaces:**

- Consumes: `Chord`, `Keyboard::chord` (Task 3), `Control::keyboard` (Task 4).
- Produces: `notes::Note::chord`, `Notes::start(…, chord, …)`, `Track::last_key: Option<Chord>`,
  `enter_note(place, chord: Option<Chord>)`, `added(tree, at, sound, chord: Chord, store)`; `hit`
  takes `key: Option<Chord>`.

- [ ] **Step 1: Write the failing tests**

  In `control/notes.rs`: `a_chord_takes_an_id_for_each_of_its_notes`: `start` of
  `Chord { pitch: 57, shape: 137 }` gives `NoteId(0)` and the next start `NoteId(3)`.

  In `control/tests/keys.rs`, `a_minor` with `tracks[0]` CHORD set as said:

  - `a_chord_key_plays_and_ends_each_of_its_notes`: Triads, pad 0 at 10, let go at 20:
    `message(0, 10, note_on(0, 0, sound, 57, 100))`, then 60 as note 1 and 64 as note 2, then
    `note_off` of 0, 1 and 2 at 20.
  - `an_own_shape_plays_on_each_pad`: Own shape, OWN_SHAPE 137, pad 1: `NoteOn`s at 59, 62 and 66.
  - `a_midi_note_plays_alone_whatever_chord`: Triads, a MIDI note of 62: one `NoteOn`; `last_key` is
    `Some(Chord::note(62))`.
  - `a_chord_key_is_the_last_chord_played`: Triads, pad 0:
    `last_key == Some(Chord { pitch: 57, shape: 137 })`.
  - `a_change_while_a_chord_key_is_held_ends_its_own_notes`: Triads, pad 0 held, `key = 0` and CHORD
    0 set, pad 0 let go: `note_off` of 0, 1 and 2; pad 0 again plays one `NoteOn` at 48.
  - `a_12_note_chord_waits_for_room_and_goes_out_whole`: Own shape, OWN_SHAPE 4,095,
    `fill_the_message_queue`, pad 0: nothing sent; once `rig.sent()` has emptied the queue the next
    step sends all 12 `NoteOn`s.
  - `a_step_tap_enters_the_last_chord_played`: Triads, pad 2 hit and let go, step 1 tapped:
    `entered(0, sound, 60)`, 64 and 67, the sound's count 3. In a fresh rig with Triads and no key
    played: 57, 60 and 64.

  In `control/tests.rs`, `keys_hits_and_accepted_midi_notes_are_the_last_key_played` spells its keys
  as `Some(Chord::note(64))` and `Some(Chord::note(40))`.

  In `control/tests/record.rs`, T4 in KEYS mode with CHORD 1, C Chromatic at octave 4:

  - `a_chord_records_each_of_its_notes`: as
    `a_hit_goes_in_at_its_release_snapped_to_the_nearest_sixteenth`, the same note at pitches 60, 64
    and 67, `count(&rig, synth) == 3`, one version.
  - `a_chord_goes_in_whole_or_not_at_all`: as
    `a_note_short_of_room_even_with_its_curve_given_back_is_dropped`, on a chord key: none of its
    three notes go in and "Full" shows.
  - `a_chords_notes_share_its_pressure_curve`: as
    `pressure_while_recording_goes_into_the_notes_curve`, on a chord key: each of the three notes
    has the same `curve` block, and `a_dropped_note_gives_its_curve_back` on a chord key gives it
    back once.

  In `audio/mod.rs`: `every_pad_with_a_12_note_chord_and_every_midi_note_play_at_once`: `NoteOn`s of
  one synth for `12 × 12 + 128` distinct notes, then their `NoteOff`s: no panic.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- chord notes:: every_pad`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S6, S7 and S8. `PadHit` passes `keyboard().chord(pad)`, a MIDI note `Some(Chord::note(note))`;
  PADS mode plays `Chord::note` of the sound's unchanged pitch. `hit` sends a `NoteOn` for each
  pitch with `NoteId(first + i)`; `end` a `NoteOff` for each. The lights read a MIDI note's
  `chord.pitch`. `MAX_MESSAGES_PER_EVENT` is 12, its comment naming a 12-note chord; `HELD` is
  `PADS as usize * CHORD_NOTES + 128 + SOUNDING`, its comment naming the chords. `recorded` checks
  room and the curve once, then inserts a note at each pitch and counts each. `added` inserts a note
  at each of the chord's pitches; ROLL's single pitch passes `Chord::note`.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Play and record groovebox chords from one key"`

---

### Task 6: Chord keys edit whole chords

**Files:**

- Modify: `src/control/steps.rs` (`is_of`, `remove_notes`, `cleared`), `src/control/held.rs`
  (`toggle_held`, `taken`), `src/control/erase.rs`, `src/control/bars.rs` (`Cut::Notes`),
  `src/control/view.rs` (`Question::Clear`), `src/control/draw.rs` (the clear question),
  `src/control/mod.rs` (`hit`'s pointing, `key_notes`), `src/message.rs`, `src/sequencer.rs`,
  `src/audio/mod.rs`, `src/control/tests/holds.rs`, `src/control/tests/erase.rs`,
  `src/control/tests/keys.rs`.

**Interfaces:**

- Consumes: `Chord`, `Keyboard::chord` (Task 3), `hit`'s chord (Task 5).
- Produces: every pitch filter as `Option<Chord>`; `toggle_held(sound, chord: Chord, …)`.

- [ ] **Step 1: Write the failing tests**

  - `holds.rs`: `a_chord_key_under_a_held_step_adds_its_chord_and_takes_it_off`: `a_minor`, Triads,
    step 1 held, pad 0: the step holds 57, 60 and 64; pad 0 again: none. With only a note at 60 put
    there by hand, pad 0 takes it off and adds nothing.
  - `erase.rs`: `cancel_and_a_chord_key_ask_to_clear_its_notes`: stopped, the sound's notes at 57,
    60, 62 and 64; CANCEL + pad 0 under Triads asks "Clear Syn 1 A3 chord on T1?" with "3 notes";
    yes leaves the note at 62. A one-note chord still asks "Clear Syn 1 A3 on T1?".
    `an_erase_by_a_chord_key_takes_its_notes_as_the_music_passes`: as
    `in_keys_mode_an_erase_takes_only_that_pitch`, with Triads: the notes at 57, 60 and 64 go and
    the one at 62 stays. `in_keys_mode_cancel_and_a_key_clears_that_pitch` keeps passing with CHORD
    Off.
  - `keys.rs`: `under_cancel_a_chord_key_blinks_while_any_of_its_notes_has_notes`: Triads, a note at
    64 only: `key_notes == 0b1_0101`.
  - `sequencer.rs`: `an_erase_of_a_chord_starts_none_of_its_pitches`: notes at 57, 60, 62 and 64,
    `erase(0, sound, Some(Chord { pitch: 57, shape: 137 }))`: only 62 starts.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- chord erase`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S9. `is_of` keeps a note whose pitch the chord contains; the other filters pass their `Chord`
  through. KEYS mode points at `(sound, Some(chord))`. `toggle_held` removes at any of the chord's
  pitches in KEYS mode, every pitch in PADS mode, and where it removed none adds the chord. The
  question writes the lowest pitch by `ROOT_NOTE`'s `format`, then " chord" when the shape is not 1.
  `key_notes` sets a pad's bit when its chord contains a note's pitch.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Edit groovebox notes by whole chords"`

---

### Task 7: The Keys page and the keys strip

**Files:**

- Modify: `src/control/pages.rs`, `src/control/mod.rs` (`encoder_items`, `set_on`, `value_of`,
  `change`), `src/control/draw.rs` (`item_view`, `VALUE_BYTES`, the strip on SAMPLES and POOL),
  `src/control/tests/keys.rs`, the `src/control/tests` that draw while PADS/KEYS is held.

**Interfaces:**

- Consumes: the entries (Task 2), `NOTE_NAMES`, `Project::key`, `Project::scale`.
- Produces: `KEYS`, `ItemKind::Octave`, `ItemKind::Shape`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/keys.rs`:

  - `the_keys_page_holds_key_scale_chord_and_octave_then_the_shape`: MENU + 9, PAGE + 4: header
    "Pattern Keys"; items Key "C", Scale "Chromatic", Chord "Off", Octave "4" (`Bar::Fill(4, 8)`)
    and Shape "C E G"; the strip holds the first four.
  - `holding_pads_keys_shows_the_keys_strip_on_every_screen`: on STEP, PADS/KEYS held: the strip as
    the page's four; encoder 1 +9: `project.key == 9`, sent
    `SetParam { target: Project, id: KEY.id, value: 9 }`, header "Keys A4"; encoder 2 +2: scale 2;
    encoder 3 +1: `tracks[0]` CHORD 1, sent as `Track(0)`; encoder 4 −1: octave 3; let go: still
    PADS mode. The same strip on POOL.
  - `octave_stops_at_0_and_8_in_either_mode`: PADS mode, encoder 4 under PADS/KEYS +10: 8; −20: 0.
  - `the_first_of_tempo_pads_keys_and_the_steps_pressed_counts`: TEMPO then PADS/KEYS: the timing
    strip; PADS/KEYS then TEMPO: the keys strip.
  - `a_turn_under_pads_keys_moves_the_cursor_on_the_keys_page_only`: on the Keys page, PADS/KEYS +
    encoder 3: cursor on item 2; on the Timing page the cursor stays.
  - `the_shape_reads_as_its_notes_from_c`: OWN_SHAPE 137: "C D# G"; 4,095: "C C# D D# E F F# G G# A
    A# B"; bits 0 and 12: "C C".

  The existing tests that draw while PADS/KEYS is held expect the keys strip.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::keys`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `KEYS` as S13, listed after PATTERNS. `encoder_items` counts `[Tempo, PadsKeys, steps…]` and gives
  `KEYS.items` for PADS/KEYS (S12). `set_on` and `value_of` pick KEY and SCALE out of the project as
  QUANTIZE. `change` moves `Octave` (S3) and does nothing on `Shape`. `item_view` shows them (S3,
  S13); `VALUE_BYTES` grows to 35, the longest shape. The strip shows on SAMPLES and POOL while
  PADS/KEYS is held as while TEMPO is.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Add the groovebox Keys page and keys strip"`

---

### Task 8: Storing your own shape

**Files:**

- Modify: `src/control/mod.rs` (`shaping`, `hit`, `end`, PADS/KEYS, T1 to T4, CANCEL, `show`,
  `use_item`), `src/control/view.rs` (a page shown), `src/control/draw.rs` (Shape while asked),
  `src/control/tests/keys.rs`.

**Interfaces:**

- Consumes: `Chord::with` (Task 3), `ItemKind::Shape` (Task 7).
- Produces: `Shaping`.

- [ ] **Step 1: Write the failing tests**

  In `control/tests/keys.rs`, C Chromatic at octave 4 in KEYS mode with a synth:

  - `keys_played_under_pads_keys_become_the_shape`: PADS/KEYS held, pads 7, 0 and 3: one `NoteOn`
    each, at 67, 60 and 63; then OWN_SHAPE 137 and CHORD 3, sent as values; let go: still KEYS mode;
    pad 0 plays 60, 63 and 67.
  - `pads_under_pads_keys_store_nothing_in_pads_mode`: OWN_SHAPE and CHORD stay.
  - `a_key_past_31_semitones_or_12_notes_sounds_but_does_not_join`: octave 0, PADS/KEYS held, pad 0
    (12), up three times, pad 0 (48): it sounds; OWN_SHAPE stays 1.
  - `midi_notes_never_join_a_shape`: a short press of PADS/KEYS with a MIDI note under it: OWN_SHAPE
    stays 145, CHORD 0, and letting go switches to PADS mode.
  - `ok_on_the_shape_stores_the_next_chord_played`: Keys page, cursor on Shape, OK: Shape reads
    "Play a chord"; pad 0, pad 3, pad 0 let go: "C D#" and nothing stored; pad 7, then pads 3 and 7
    let go: OWN_SHAPE 137, CHORD 3, Shape "C D# G"; pad 2 afterwards plays 62, 65 and 69.
  - `the_wait_ends_without_storing`: each of OK on Shape again, CANCEL, T2, PADS/KEYS and PAGE + 1
    ends it: Shape reads its stored shape and the next keys store nothing.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- control::tests::keys`. Expected: FAIL.

- [ ] **Step 3: Implement**

  S14 and S15. A PADS/KEYS press that is not taken ends an `Asked` and, in KEYS mode, sets
  `Held(None)`; its release ends a `Held`. `hit`, after CANCEL, COPY and the held steps had their
  say and with nothing open, plays a pad's note alone while `shaping` is some, joins it with
  `Chord::with`, and for `Held` sets OWN_SHAPE and CHORD at once. `end` stores an `Asked` chord when
  no pad is held any more. `use_item` on Shape flips `Asked(None)`. T1 to T4, CANCEL and a screen or
  page shown end an `Asked`. `item_view` shows "Play a chord" or the joined keys while asked.

- [ ] **Step 4: Run the full core lib suite and clippy**

  Expected: PASS, no warnings.

- [ ] **Step 5: Commit**

  `git commit -m "Store a groovebox chord shape from the keys"`

---

### Task 9: The scene, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/keys.scene`, `.changeset/groovebox-scales-and-chords.md`.
- Modify: blessed `.fingerprints` and frames; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scene**

  `keys.scene`, on the factory project: T3; a hit of pad 3 selects Strings; a tap of PADS/KEYS. Hold
  PADS/KEYS: encoder 1 +9 (A), encoder 2 +2 (Minor), encoder 3 +1 (Triads), encoder 4 −1 (octave 3).
  Frame: STEP with the keys strip. Let go; pads 1, 3 and 5 a beat each (A minor, C major, E minor).
  MENU + 9, PAGE + 4. Frame: the Keys page. Hold PADS/KEYS, pads 1, 5 and 8 (A3, E4, A4), let go;
  pad 2 a beat (its own shape on B3). Frame: the Keys page at Own shape, Shape "C G C". The audio
  fingerprint holds the chords.

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: the
  `storage` lines of the scenes that save (`PROJ` and each `TRAK` two pairs longer), the frames of
  PATTERN under PAGE (a Keys tile), frames drawn while PADS/KEYS is held (the keys strip), the new
  scene's fingerprints. Stop and report any other frame or audio change. Restore byte-only PNG
  re-encodes as in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts` gains "STEP with the keys strip", "PATTERN's Keys page" and "The Keys page with an own
  shape". `gallery.test.ts` lists `keys/`. Run, from `apps/groovebox`:
  `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

In KEYS mode the groovebox pads now play the project's key and scale, and each track's CHORD turns a
key into a chord: Triads or Sevenths from the scale, or your own shape, stored by holding PADS/KEYS
and playing it. A Keys page on PATTERN and a strip under PADS/KEYS set them.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox scales and chords scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: KEYS mode in a few scales and keys, Triads,
  Sevenths and an own shape stored both ways, chords entered on steps, recorded and cleared, and a
  MIDI keyboard alongside. What the owner changes is built, re-blessed as in Step 2 and committed;
  nothing changed: no commit.
