# Groovebox part 1, version 2 – Milestone 6: Groove

Status: design, approved by the owner section by section on 2026-12-13. The first milestone of
[version 2](./2026-12-11-groovebox-version-2-design.md). It builds on
[Workflow A](./2026-11-03-groovebox-workflow-a-design.md) for the controls, screens and selection,
[Workflow B](./2026-11-05-groovebox-workflow-b-design.md) for patterns, the grid and STEP and ROLL,
the [Project model](./2026-11-06-groovebox-project-model-design.md) for notes and files and
[Look](./2026-11-07-groovebox-look-design.md) for how screens are drawn.

Points where the owner chose between options are marked **(owner's choice)**. Proposals the owner
approved in the section review are marked **(approved proposal)**. Details settled while writing
this spec, which the owner has not yet seen, are marked **(my call)**.

## What Groove decides

Everything that shapes how a pattern feels and how notes get played in:

- a grid that each track can change, from 1/1 to 1/64 with triplets, and how STEP and ROLL draw it;
- swing;
- note repeat and the arpeggiator, with a new REPEAT button;
- scales and chords in KEYS mode;
- step extras: Condition (when a note plays), Ratchet (one note played as several quick hits) with
  its Shape, and Nudge (moving a note slightly off the grid);
- randomization of notes as they play;
- tap tempo.

It does not decide where REPEAT sits on the panel (Look and the enclosure) or anything about how
long recordings, songs or automation work (later milestones).

## Research

The EP-133's guide was read first, then, with the owner's go-ahead, the OP-XY's and OP-Z's guides
for what the EP-133 lacks (2026-12-12). In short:

- **EP-133:** a grid ("note interval") of 1/1 to 1/32 with 1/8T and 1/16T; one swing for the
  project, written into notes as they are recorded; note repeat by holding TIMING and a pad, kept
  running with SHIFT; an arpeggio since OS 2.5, as note repeat on several keys in KEYS mode, in the
  order pressed; key and scale per project; nudging a note by ticks; tap tempo on TEMPO. No
  probability, conditions, ratchets, randomization or chord mode.
- **OP-XY and OP-Z:** per-step "components": play on every Nth pass or at random, 1 to 8 hits in a
  step, random pitch inside the scale and random velocity. Swing per project at playback, which the
  OP-XY lets a track override, with groove styles that also change velocity. Key and scale per
  pattern. An arpeggiator with up, down, up and down, random and as-played orders, an octave range
  and a hold. Nudging with − and + while a step is held. Neither has a 1/64 grid.

## The grid

- **Each track has its own grid (owner's choice).** It decides, for its track, what Workflow B's
  GRID decides: where a step-entered note lands and how long it is, what recording with quantize on
  snaps to, the speed of note repeat and the arpeggiator, and what swing works on. Changing it never
  moves a stored note (Workflow B).
- **Every step button works at every grid (owner's choice, 2026-12-13):** a tap puts its note on its
  own sixteenth, one grid step long, triplet grids included (owner's choice, 2026-12-14). Triplet
  positions and positions between sixteenths are reached with the cursor on STEP or ROLL, or by
  recording with quantize on.
- **Values (approved proposal):** 1/1, 1/2, 1/4, 1/8, 1/16, 1/32 and 1/64, and the triplets 1/2T,
  1/4T, 1/8T, 1/16T, 1/32T and 1/64T, written as on the EP-133. Each is a whole number of ticks (480
  to a sixteenth): 7,680, 3,840, 1,920, 960, 480, 240 and 120; 2,560, 1,280, 640, 320, 160 and 80. A
  new project starts every track at 1/16.
- **Where it is set (approved proposal):** GRID stays on the PATTERN screen's TIMING page and in the
  strip while TEMPO is held, and shows the current track's value, as does SWING. TEMPO and QUANTIZE
  stay the project's. Screens are grouped by use, not by where a value is saved (Workflow B).
  Holding REPEAT also shows GRID (see "Note repeat and the arpeggiator").

### STEP and ROLL at every grid

**(owner's choice)** The view zooms with the track's grid, so that one grid step is always a whole
number of pixels and at least 8 px wide:

| Grid                       | Pixels a sixteenth | A grid step | Sixteenths on screen with names up to 8 characters |
| -------------------------- | ------------------ | ----------- | -------------------------------------------------- |
| 1/16 and coarser           | 8, as today        | 8 px and up | about 53, 3.3 bars of 4/4                          |
| 1/32                       | 16                 | 8 px        | 26.5                                               |
| 1/64                       | 32                 | 8 px        | 13.25, under a bar                                 |
| 1/2T, 1/4T, 1/8T and 1/16T | 12                 | 8 px and up | about 35                                           |
| 1/32T                      | 24                 | 8 px        | about 17.7                                         |
| 1/64T                      | 48                 | 8 px        | about 8.8                                          |

- Everything else on STEP and ROLL keeps its size and rules: the 5 px block, the tails, the chord
  digit, the cursor outline, bar and beat lines, the tint of the bar the step buttons show, and
  scrolling by whole beats to keep the cursor in sight. Only the ticks a pixel stand for change.
- Each track's view follows its own grid, so selecting a track with another grid, or turning GRID,
  changes the scale. The view then puts the cursor in sight by the usual rule.
- The step buttons always show sixteenths, whatever the scale (Workflow B).
- Workflow B's "one long view at a fixed scale" and Look's "8 px per sixteenth" become "a fixed
  scale for each grid".

Rejected: a fixed scale with cells as narrow as the grid (2 px at 1/64, uneven triplet cells, no
room for the marks below); cells that stay a sixteenth wide with a 1 px mark for the cursor's
position inside (a 1/64 roll would show as blocks labelled "4", hiding its rhythm); buttons whose
sixteenth holds no grid position going dark (Workflow B's first rule).

## Swing

- **Swing moves timing only (owner's choice):** every second grid step comes late, the classic
  shuffle. Velocity changes are randomization's job. It is applied as the pattern plays and never
  written into notes (Workflow B).
- **Each track has its own SWING (owner's choice),** working on that track's grid (Workflow B).
- **Range (approved proposal):** 50% (straight) to 75%, 1% a click, SHIFT too, as every counted
  value moves. On a triplet grid swing does nothing.
- **Notes off the grid (approved proposal)** move in proportion: in each pair of grid steps, a note
  at the pair's start stays, one at the middle moves to the swing's place, and one between moves by
  the same share of the way.
- **A note's end follows the swing too (owner's choice, 2026-12-16):** notes that touched still
  touch, so a mono sound gets no legato or glide that was not entered. A late note plays a little
  shorter and the one before it a little longer.
- **A pair the bar's end cuts short still swings (owner's choice, 2026-12-16):** its second step
  moves the same share of its shorter room, so at 75% beat 3 of 1/2 in 3/4 moves half of the way to
  the bar's end. A step the bar holds without its pair stays. No note leaves its bar.
- **Recording with swing on (approved proposal):** a hit plays back where it was played, so it is
  stored where it lands once swing is taken back out. With quantize on it snaps to the nearest swung
  grid position you heard, and that grid position is stored. A note's length is measured with swing
  taken out. The count-in does not swing, so a hit in it snaps as with swing off and one just early
  for the first beat lands on it (owner's choice, 2026-12-18).
- **Turning SWING or GRID while playing** takes hold at once: a note not yet started plays at its
  new time, or at once if that has passed.
- Note repeat and the arpeggiator take the track's swing. A note with several hits is swung by its
  first hit, and the others keep even spacing after it (see "Step extras").

Rejected: groove styles that move timing and velocity together (OP-XY); one swing for the project
(EP-133, OP-Z); a project swing that a track can override (OP-XY).

## Note repeat and the arpeggiator

### The REPEAT button

**(owner's choice)** A new REPEAT button, the 23rd function button.

- **Hold REPEAT and hold pads:** each pad repeats at the track's grid while held. Several pads
  repeat together.
- **A tap of REPEAT** keeps repeat on, REPEAT lit, until the next tap: every pad you hold repeats.
  Like every button that also does something while held, its tap acts when you let go, and only if
  the press was short and no other control was used meanwhile (Workflow A).
- **SHIFT + REPEAT + pad:** that pad keeps repeating on its own after you let go, so the hats can
  run while you play kick and snare. The same again stops it. SHIFT comes first, as in every SHIFT
  combination (owner's choice).
- **While REPEAT is held** only the strip changes, as with TEMPO: GRID, MODE, RANGE and LENGTH of
  the current track on encoders 1 to 4. Turning GRID changes the speed. The step buttons do not pick
  the speed: they are only for the step sequencer, and act as usual while REPEAT is held (owner's
  choice).
- **The menu home (owner's choice):** a REPEAT page on the PATTERN screen, PAGE + 4, after TIMING,
  BARS and PATTERNS. It holds a REPEAT switch, which does what a tap of REPEAT does, then GRID,
  MODE, RANGE and LENGTH, which the encoders hold.

My proposals, approved:

- **The REPEAT switch belongs to the track:** REPEAT's light shows the current track's state.
- **Something kept running** with SHIFT + REPEAT blinks its pad light with the beat, keeps the
  velocity its repeats had when you let go. STOP ends everything kept running.
- **With a picker, a question or a context menu open** REPEAT does nothing, as TEMPO does.

**A kept arpeggio (owner's choice, 2026-12-18):** while a track's arpeggio is kept running, SHIFT +
REPEAT + any key stops it and starts nothing; the next SHIFT + REPEAT + keys starts a new one.

**The menu way (owner's choice, 2026-12-18):** a Keep line on the REPEAT page. OK on it waits,
showing "Play to keep", and each pad or key played meanwhile acts as with SHIFT + REPEAT; OK again,
CANCEL, T1 to T4, PADS/KEYS or another page or screen end the wait.

My calls: a hit repeats while REPEAT is held or its track's REPEAT is on, unless it points under
CANCEL or COPY, edits a held step or joins a chord shape; a pad held before repeat came on keeps its
plain note. When repeat goes off, the held pads stop repeating and sound nothing more until let go.
A hit on a pad already repeating holds that repeat. A kept pad pressed under SHIFT + REPEAT stops
and sounds nothing. Deleting a sound or opening a project ends its repeats.

### When repeats fall and how loud they are

- **Timing (owner's choice):** the first hit sounds the moment you press, like any hit. It counts
  for its nearest grid position, as quantize would snap it, and the repeats fall on the following
  grid positions, with the track's swing, so there is never a double hit. While stopped, the repeats
  count from the press at the tempo.
- **Loudness (owner's choice):** each repeat takes its velocity from how hard you press at that
  moment, so a roll swells and fades with your finger. With VELOCITY off, and from the mouse and
  computer keys, every repeat plays at full velocity, as every hit does.
- **Recording (approved proposal):** each repeat is recorded as an ordinary note at its grid
  position, LENGTH long.

My calls: while stopped, each repeat falls a grid step after the one before at the tempo, every
second one late by the swing; STOP counts on from the last. Let go of, the repeat sounding plays to
its LENGTH. A repeat takes the latest pressure, at least 1, and before any the hit's velocity; a
kept one keeps the velocity it had at its release. Repeats sound on a muted track as live hits do. A
recorded repeat has no pressure curve.

Rejected: holding TEMPO instead of a new button (TEMPO would get a fourth job, and you could not
leave repeat on); a Repeat switch only (a single roll in a fill would need switching on and off);
every repeat at the first hit's velocity; repeats spaced from the press (a late press keeps the
whole roll late, and quantize then records something else); waiting for the next grid position
(silence after the press at slow grids).

### The arpeggiator

- **It plays the keys you hold (owner's choice).** While recording, what you hear is recorded as
  ordinary notes, so STEP and ROLL show what plays.
- **It is started by REPEAT in KEYS mode (owner's choice):** hold REPEAT, or tap it on, and hold
  several keys, and they play one after another at the track's grid. In PADS mode REPEAT stays plain
  note repeat.
- **In KEYS mode, SHIFT + REPEAT + keys** keeps that arpeggio running on its own, as a pad keeps
  repeating (approved proposal).
- **A MIDI keyboard (owner's choice, 2026-12-18)** repeats and arpeggiates as the pads do: in PADS
  mode a key repeats the pad it plays, in KEYS mode its note joins the arpeggio.

Its settings belong to the track (owner's choice), with these values (approved proposal):

- **MODE:** As played (in the order the keys were pressed), Up, Down, Up and down, Random, Chord.
  Chord plays the held keys together on every grid step, so chord stabs can repeat. Random comes out
  the same on every replay (Foundation's seeds).
- **RANGE:** 1 to 4 octaves: the held keys, then the same an octave up for each octave of range.
- **LENGTH:** how long each repeat or arpeggio note sounds, 10% to 100% of a grid step, starting at
  50%. It applies to note repeat on pads too.

My calls: Up and down plays its top and bottom notes once each turn. A key held alone repeats, with
its octaves when RANGE is more than 1. Each key's chord counts from its lowest note, keys in the
order pressed, a note two keys share once; RANGE adds the same an octave up for each octave. Chord
with RANGE plays the held keys, then the same an octave up, a step each. A key pressed or let go
changes what plays from the next step on, counted from the arpeggio's first step. Keys played with
REPEAT beside a kept arpeggio run their own.

Rejected: an arpeggiator that breaks up the chords in the pattern as it plays (OP-Z, OP-XY), since
STEP and ROLL would show the chord instead of what you hear; its own ARP switch per track.

## Scales and chords

### Scales

- **With a scale, the pads in KEYS mode play only its notes (owner's choice):** pad 1 is the key's
  root and each pad after it the next note of the scale, so a seven-note scale covers an octave and
  five notes on 12 pads. Notes outside the scale need the scale set to Chromatic.
- **The key and the scale belong to the project (owner's choice).**
- **Scales (approved proposal):** Chromatic, Major, Minor, Dorian, Phrygian, Lydian, Mixolydian,
  Locrian, Harmonic minor, Melodic minor, Major pentatonic, Minor pentatonic and Blues. A new
  project is in C Chromatic, so the pads play as they do today.
- **Octave (approved proposal):** PADS/KEYS + up or down still moves an octave, and pad 1 is the
  root in that octave. Pads past B8, the top of KEYS mode, play nothing. My call: the header shows
  pad 1's note as today ("Keys A3").
- Notes are stored as pitches (Project model), so changing the key or the scale never moves a
  recorded note.

Rejected: chromatic pads with the scale lit (still one octave, wrong notes still under your
fingers); chromatic pads snapping to the nearest scale note (neighbouring pads play the same note);
key and scale per track (four changes to move a song); per pattern (Workflow B: a pattern holds only
its notes and its length).

### Chords

- **CHORD offers Off, Triads, Sevenths and Own shape (owner's choice).**
  - **Triads and Sevenths** are built from the scale: each pad plays the chord that starts on its
    note and takes every other note of the scale, so it stays in the key. In A minor, pad 1 plays A
    minor, pad 3 C major and pad 5 E minor. In Chromatic, Triads play a major triad on every pad and
    Sevenths a major seventh (approved proposal).
  - **Own shape** plays a stored shape starting on each pad's note, whatever the scale, for the
    parallel chord stabs of house and techno.
- **CHORD belongs to each track (approved proposal),** so a bass plays single notes while a keys
  track plays chords.
- **Storing your own shape:** on the Keys page, OK on the shape, then the chord you play is stored
  **(owner's choice, 2026-12-18)**: the keys pressed sound and become the shape, counted from the
  lowest, and CHORD switches to Own shape. Holding PADS/KEYS only shows and changes the settings,
  since a pad played to hear a new key would have replaced the shape.
- **The shape (approved proposal):** up to 12 notes. A new project's shape is a major triad.
- **Recording and the arpeggiator (approved proposal):** a chord pad records each of its notes as an
  ordinary note, and one chord pad held with REPEAT arpeggiates the chord.
- **A MIDI keyboard plays its own note (owner's choice, 2026-12-18):** in KEYS mode each key plays
  exactly the note pressed, as on the EP-133, whatever the key, scale and CHORD. They change only
  the pads, and a shape is stored from the pads only.
- **A chord key acts as its whole chord (owner's choice, 2026-12-18):** a step tap enters the last
  chord played; a held step + chord key adds the chord or takes its notes off if any of them is
  there; CANCEL + chord key clears or erases the chord's notes.
- My calls: the keys pressed while a shape is stored sound alone and record as any hit; a key that
  would make the shape span more than 30 semitones or hold more than 12 notes sounds but does not
  join.
- My call: a chord note above G9 (127) is left out.

Rejected: chords from the scale only; own shapes only; storing a shape with SHIFT + pads while
PADS/KEYS + pad sets the key (EP-133); storing it by holding PADS/KEYS and playing, since a pad
played to hear a new key would have replaced the shape.

### Where key, scale and chord are set

**(approved proposal)**

- **Holding PADS/KEYS** shows KEY, SCALE, CHORD and OCTAVE on encoders 1 to 4, as TEMPO and REPEAT
  show their strips; PADS/KEYS + up or down still moves the octave.
- **A KEYS page on the PATTERN screen, PAGE + 5,** holds KEY, SCALE, CHORD, OCTAVE and the stored
  shape, written as note names. OK on the shape, then the next chord you play is stored: the menu
  way. My call: that chord is every key pressed from the first key down until all keys are up.
- My calls: OCTAVE turns in either pad mode. The shape reads as its notes counted from C ("C E G").
  The menu way's wait shows "Play a chord"; OK on the shape again, CANCEL, T1 to T4, PADS/KEYS or
  another page or screen end it without storing. In PADS mode the wait plays the pads as keys and
  the track stays in PADS mode **(owner's choice, 2026-12-18)**.

## Step extras

These are settings on each note, stored in the note.

### Condition: when a note plays

**(owner's choice)** One CONDITION value per note:

- **Always:** every time through the pattern.
- **1:2, 2:2, 1:3, 2:3, 3:3 and so on up to 8:8:** "A:B" plays on time A of every B times through
  the pattern. 1:2 plays every other time; 4:4 only every fourth time, for a fill at the end of a
  four-bar phrase.
- **90%, 75%, 50%, 25% and 10%:** at random, about that share of the times.

Random choices come from seeds (Foundation), so a pattern plays out the same whenever you play it
from the start, while still varying from one time through to the next.

My proposals, approved:

- **Counting times through:** the first time through after PLAY, or after switching to the pattern,
  is time 1. A jump with SHIFT + PLAY keeps the count going.
- **A percentage** gives each note a fresh random choice every time through.
- **A note with several hits and a Condition** plays all of its hits or none.

My calls: time 1 is the pass PLAY starts, from whatever bar, and the first pass after a switch; the
count goes up each time the music plays on from the pattern's end into bar 1, a shorter length
wrapping at a bar line included; a jump leaves it, wherever it lands.

**A chord with a chance (owner's choice, 2026-12-19):** each note tosses its own coin, so a chord at
50% sometimes plays only some of its notes.

**How it looks (owner's choice):** on STEP and ROLL a note whose CONDITION is not Always has a block
7 px tall instead of 11, centred in its row, in its usual grey. A chord's digit still fits on it,
and the ratchet comb gets shorter teeth. My call: a STEP cell is 7 px tall only when every note it
shows has a condition.

Rejected: a chance alone or pass conditions alone; a checkered block (the chord digit would not
read), a dotted line under the block (easy to miss) or no mark.

### Ratchet: one note played as several quick hits

- **RATCHET, 1 to 8 hits (owner's choice),** 1 being an ordinary note. It is a setting on the note,
  so one turn changes it at any time.
- **The hits split the note's own length evenly (owner's choice):** stretching the note slows the
  roll, and changing the grid never changes how an existing note plays. Each hit lasts its share of
  the note (approved proposal).
- **SHAPE, how loud the hits are (owner's choice):** Flat, all at the note's velocity; Rising, in
  equal steps from a quarter of the note's velocity up to all of it; Falling, the other way
  (approved proposal for the steps). With 1 hit SHAPE shows "–" and does nothing.
- **Swing moves only the first hit (approved proposal);** the others keep even spacing after it.

My calls: the hits split the note as heard, from its swung start to its swung end, so notes that
touched still touch; each lasts a sample at the least. They are fixed when the note starts, as its
end is. Rising rounds half up and gives at least 1. A muted track or an erase stops the hits still
to come; the one sounding plays to its end.

**How it looks (owner's choice):** on STEP the note's block becomes a comb: 1 px gaps split it into
2 teeth for 2 hits and 3 teeth for 3 or more. On ROLL, where a note is drawn at its real length, the
bar breaks into its hits where they fit (my call: when each hit gets at least 1 px with a 1 px gap,
otherwise the bar stays whole). A chord with a ratchet shows its digit instead of the comb. The
exact count is on the RATCHET line of the cell's context menu.

Rejected: ratchets as an edit that writes real notes (changing the count later would fail for slow
rolls, and recording with REPEAT already gives real notes); hits splitting one grid step (changing
the grid would change every ratchet); no SHAPE.

### Nudge: moving a note slightly off the grid

- **Hold a note's step and press − or + (owner's choice),** as on the EP-133, OP-XY and OP-Z, or
  change NUDGE in the cell's context menu.
- **A note still belongs to the step whose sixteenth it starts in (owner's choice),** so a note
  nudged earlier than its step's start moves to the step before, as loose recorded hits already do.
  The edit follows the note, as it does for POSITION (Workflow B).
- **Sizes (approved proposal):** a click moves the notes 10 ticks, about 2.6 ms at 120 BPM, and 1
  tick with SHIFT. NUDGE reads how far the notes moved since the menu opened, such as "+30".
- My call: a nudge stops at the pattern's first and last tick and hops over a taken tick, as
  POSITION hops over a taken spot (Workflow B).

My calls: a click hops over taken ticks, counting only free ones; NUDGE and POSITION each count only
their own moves, so a nudge leaves POSITION at "+0"; the menu's cell keeps its grid step and the
cursor stays.

Rejected: a note belonging to its nearest step (it would change how STEP, the step lights, taps,
erasing and copying find notes, and draw notes left of their cell).

### Where the extras are edited

**(owner's choice)**

- **In the cell's context menu** ([Context menu](./2026-12-22-groovebox-context-menu-design.md)),
  one list: PITCH, VELOCITY, LENGTH, POSITION, CONDITION, RATCHET, SHAPE and NUDGE.
- **The NOTE strip shows the first four only:** it has no second page, no page used last is kept,
  and a held step + PAGE does nothing.
- **New notes,** step-entered or recorded, start at Always, 1 hit and Flat (approved proposal).
  Copying, pasting and undo carry these settings with the notes.

**Differing values (owner's choice, 2026-12-19):** CONDITION, RATCHET and SHAPE move every note of
the cell by the same number of places, each stopping at its list's ends, as VELOCITY does.

My calls: a press of PAGE under a held step is still taken; SHAPE shows "–" while every note has 1
hit; − and + nudge on every screen while the strip shows for held steps.

Rejected: each encoder's push swapping its cell between two values (pairs nobody can guess); a
gesture per extra, such as hold step + REPEAT taps for hits (the reason at that time: CONDITION
would end up in a menu only, which was chosen since).

## Randomization

Small random changes to notes as the pattern plays.

- **Set per sound (owner's choice),** on a new RANDOM page of the SOUND screen (my call: its last
  page), so the hats can vary while the kick on the same track stays steady.
- **Four amounts (owner's choice),** each how far a note may stray from its stored value, either
  way, with a fresh change every time through:
  - **VELOCITY:** up to so much louder or softer.
  - **TIMING:** up to half a grid step early or late. It moves only when the note sounds, never the
    step it belongs to.
  - **PITCH:** up to so many notes of the project's scale up or down, so it never leaves the key; in
    Chromatic, semitones.
  - **LENGTH:** up to a percentage of the note's length, longer or shorter.
- **Never stored (Workflow B):** the changes exist only as the pattern plays, come from seeds, and
  come out the same whenever you play from the start.

My proposals, approved:

- **Ranges:** VELOCITY 0 to 127, an amount of 20 meaning up to 20 louder or softer, kept within 1 to
  127; TIMING 0% to 50% of the track's grid step; PITCH 0 to 12 notes of the scale; LENGTH 0% to
  100%. A new sound starts with all four at 0.
- **Only notes the pattern plays vary.** Pads played live, note repeat and the arpeggiator included,
  sound as played; once recorded they are pattern notes and vary too.
- **A note with several hits** gets one change, which all its hits share.
- **STEP and ROLL show the stored notes,** not the changes.

**A chord (owner's choice, 2026-12-23):** each note of a chord gets its own change of velocity,
timing and length. PITCH moves the whole chord by the same number of scale notes. A chord is the
notes of one sound on one track that start together.

My calls:

- The first note after PLAY, a jump, a pattern switch or a change of length or signature is never
  early. It sounds on time or late. When the pattern loops, its first note can be early.
- When the old pattern's next pass has already begun early as a switch is asked for, its early notes
  and the new pattern's are both heard.
- A note whose early moment has passed, at PLAY or after a turn or an edit, sounds at once.
- Every change within an amount is equally likely. Timing 20% is as often 20% late as 3% late.
- Pitch counts scale notes from the note itself. A note outside the scale goes to a scale note when
  it moves and stays where it is when it does not. At the lowest and highest MIDI notes it stops at
  the last scale note.
- Pads light for what you hear: at the moment the note sounds and, in KEYS mode, on the pitch it
  plays. A pitch no pad plays lights none.
- CANCEL + pad silences a sound's notes when they would sound and removes them by their place. So an
  early note whose place comes just after you let go can be silent once and stay in the pattern.
- An amount turned while playing counts for notes that have not been moved yet. A note already
  waiting to sound late still does after a pattern switch. STOP and a jump drop it.
- At most 128 notes are off their place at one moment. Any more play on their place.

Rejected: amounts per track (a drum track's kick would vary with its hats); per note (humanizing a
whole recorded part would mean editing every note); both per sound and per note; VELOCITY and TIMING
only.

## Tap tempo

From the version 2 overview: hold TEMPO and tap another button in time; the strip shows the tempo
while you tap; a tap of TEMPO alone still turns the metronome on or off.

My proposals, approved:

- **The button is OK,** which does nothing while TEMPO is held.
- **The menu way:** with the cursor on the TEMPO item of the TIMING page, tap OK in time.
- **From the second tap,** the tempo is set from the average gap between the last 4 taps, rounded to
  0.1 BPM, at once as a turn of TEMPO would, within 30 to 300 BPM.
- **A pause of more than 2 seconds** starts the count again.
- **Tapping never turns the metronome on or off,** since a tap of TEMPO counts only when no other
  control was used while it was held (Workflow A).

This reverses Workflow B's rejection of tap tempo, as the version 2 overview decided.

## What else changes

**(approved proposal)**

- **Saved projects.** The grid needs no new format, as GRID travels in each track's pairs; the
  note's new fields bring the change, so under version 2's rule projects saved before Groove can no
  longer be opened, only deleted.
- **Hardware.** REPEAT makes 23 function buttons; where it sits is Look's and the enclosure's job.
  In the browser it gets a free computer key, which the plan names for the owner to check.
- **Room in each note.** CONDITION (41 values), RATCHET (8) and SHAPE (3) need 11 bits, and a note
  has 6 spare: the place's bit 15, the length's bit 31, the curve's bits 14 and 15, and the top bits
  of pitch and velocity. The plans try to keep a note at 16 bytes by narrowing fields wider than
  needed, and ask the owner before a note grows, since bigger notes mean fewer fit in note memory.
  Built in plan 5: the length keeps 21 bits, as a pattern note never reaches 2^21 ticks, and its
  word's other 11 bits hold CONDITION, the hits less 1 and SHAPE; a note stays 16 bytes. The format
  became version 2 (owner's choice, 2026-12-19).
- **Working memory** may need raising; the owner is asked with real numbers once the plans know
  them. Raised by 65,536 to 2,293,760 for randomization (owner's choice, 2026-12-23).

## Changes to other specs

Applied by the plans, each with the part it builds:

- **Workflow A:** REPEAT among the controls and bindings; holding PADS/KEYS shows KEY, SCALE, CHORD
  and OCTAVE; KEYS mode with scales and chords; SOUND's RANDOM page.
- **Workflow B:** GRID and SWING per track, with GRID's values; swing; note repeat and the
  arpeggiator; the REPEAT and KEYS pages on PATTERN; the step extras, NUDGE and where they are
  edited; tap tempo moves from "Rejected" to the TEMPO button; "one long view at a fixed scale"
  becomes a fixed scale for each grid; the "Later" list loses what Groove builds.
- **Project model:** GRID, SWING, CHORD, the shape and the REPEAT settings per track; KEY and SCALE
  per project; the RANDOM amounts per sound; CONDITION, RATCHET and SHAPE in each note; the format
  change.
- **Look:** REPEAT; the scales of STEP and ROLL for each grid; the comb; the 7 px block; the context
  menu's lines for the extras; the strips of REPEAT and PADS/KEYS; the REPEAT, KEYS and RANDOM
  pages; the header's note with a scale; a kept-running pad's blinking light.

## Testing

As in version 1:

- **Unit tests** for every rule above.
- **Picture scenes** for the gallery: STEP and ROLL at 1/32, 1/64 and the triplet grids; the comb
  and the 7 px block; the extras in the cell's context menu; the strips of REPEAT and PADS/KEYS;
  KEYS mode with a scale; the REPEAT, KEYS and RANDOM pages.
- **Sound scenes:** swing; note repeat with pressure; the arpeggiator in each mode; ratchets with
  each shape; conditions over several times through; randomization.
- **The worst case,** the busiest moment measured against the processing budget, gains many notes of
  8 hits each together with note repeat and the arpeggiator.

## Plans

Once this spec is approved, the split into plans is proposed to the owner. The grid comes first,
since note repeat, the arpeggiator, swing and ratchets depend on it. Split on 2026-12-13 into six
plans: the grid; swing and tap tempo; scales and chords; note repeat and the arpeggiator; step
extras; randomization.

## Research sources

Read on 2026-12-12, Teenage Engineering's guides only:

- **EP-133 K.O. II:** [functions](https://teenage.engineering/guides/ep-133/functions) (note
  interval, swing, note repeat, arpeggio, timing correct);
  [play and record](https://teenage.engineering/guides/ep-133/play-and-record) (KEYS mode, nudging);
  [how-to](https://teenage.engineering/guides/ep-133/how-to) (scales);
  [release notes](https://teenage.engineering/guides/ep-133/whats-new) (arpeggio and scales in OS
  2.5).
- **OP-XY:** [guide](https://teenage.engineering/guides/op-xy) (step components, players, brain,
  grooves); [downloads](https://teenage.engineering/downloads/op-xy) (release notes).
- **OP-Z:** [guide](https://teenage.engineering/guides/op-z) (step components, arpeggiator, master
  track, swing); [downloads](https://teenage.engineering/downloads/op-z) (release notes).
