# Groovebox part 1 – Workflow B: sequencing and patterns

Status: design, approved by the owner. The fourth of six subpart specs of part 1; see
[the part 1 overview](./2026-10-26-groovebox-core-browser-design.md) for the intent, the goals and
the decision register, [Foundation](./2026-11-02-groovebox-foundation-design.md) for the ground
rules, [Sound](./2026-11-03-groovebox-sound-design.md) for the engines and effects, and
[Workflow A](./2026-11-03-groovebox-workflow-a-design.md) for the controls, screens and selection
this spec builds on.

**Nothing here is final.** The owner is not yet sure how patterns should work, and the workflow is
what part 1 exists to find out. This spec records the starting point. Bindings, pages and screens
are code, changed by editing code (Foundation).

Every section of this spec was presented to the owner and approved. Points where the owner chose
between options or proposed the design are marked **(owner's choice)**. Details settled while
writing the spec, which the owner has not confirmed, are marked **(my call)**.

## What Workflow B decides

How patterns are made and played: what belongs to a pattern and what to the project, bars, time
signatures and the grid, transport and tempo, the metronome and the count-in, what the STEP and ROLL
screens show and how their cursor works, entering and editing notes, live recording, undo, erasing,
clearing and copying, switching patterns, the PATTERN screen, and the actions and bindings behind
all of it. It also lists what comes after the first version.

It does not decide how screens are drawn or where controls sit on the panel (Look), or how patterns
and notes are stored (Project model). It changes a few of Workflow A's decisions; "Changes to
Workflow A" lists them. "Assumptions about other specs" lists what this spec expects from the
others.

## Principles

**(owner's choice)**

- **The step buttons are always one bar.** Each button is a sixteenth, and every bar starts on
  button 1.
- **One grid for each track** decides where entered notes land and what recording snaps to, as the
  EP-133's note interval does.
- **STEP and ROLL work the same.** Only their rows differ: sounds on STEP, pitches on ROLL.
- **Everything acts on the selected sound,** on STEP and ROLL as on the step buttons.
- **The strip only shows what the encoders do,** and nothing else; it is empty where they hold
  nothing. The cursor never goes there, and every strip has a screen route somewhere else.
- **CANCEL removes and COPY copies.** A tap acts on the cursor's cell, or for COPY on the selected
  sound's notes in the cursor's bar; held with pads or a track button, they act on those sounds or
  that track, and COPY held with the arrows copies a region of beats.
- **Big deletions ask, small ones don't,** and one level of undo catches the rest.
- **A button that also does something when held acts when you let go.** Every other button acts when
  pressed.

## Decisions at a glance

The sections below mark which points the owner chose.

| Topic          | Decision                                                                                                                                          |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Version 1      | One shared length and a fixed loop; many features come later (see "Scope")                                                                        |
| Pattern        | Its notes and its length; everything else belongs to the project                                                                                  |
| Patterns       | Up to 999; 1–16 always exist and switch with SHIFT + step; a switch waits for the end of the pattern                                              |
| Time signature | 1 to 16 over 4 or 8, per project; a pattern is a whole number of bars                                                                             |
| Step buttons   | One bar of sixteenths for the selected sound; a long bar continues on a short second page                                                         |
| Grid           | Each track's: step entry, quantize, note repeat and the arpeggiator; a new track is at 1/16                                                       |
| Tempo          | Per project, 30 to 300 BPM; holding TEMPO shows the timing strip, a tap turns the metronome on or off                                             |
| STEP and ROLL  | One scrolling view at a fixed scale for each grid; rows are sounds on STEP and pitches on ROLL                                                    |
| Cursor         | A cell; OK adds a note or removes the cell's, CANCEL removes them, SHIFT + OK opens the cell's context menu                                       |
| Editing        | Hold a step for the NOTE strip: pitch, velocity, length and position; condition, ratchet, shape and nudge are in the cell's context menu (Groove) |
| Recording      | REC drops in and out while playing and arms when stopped; overdub; quantize to the nearest grid position                                          |
| Undo           | One level of undo and redo with SHIFT + CANCEL                                                                                                    |
| Erasing        | CANCEL held with a pad or a track button                                                                                                          |
| Copying        | A new COPY button copies notes, never sounds; SHIFT + COPY pastes; whole patterns only on PATTERN                                                 |
| PATTERN screen | MENU + 9: timing, bars and the pattern list                                                                                                       |
| Buttons        | A button with a hold function acts when you let go; the others when pressed                                                                       |

## Scope

### Version 1

- One length shared by the four tracks, and a fixed loop: the length is set by hand and recording
  wraps round at the end **(owner's choice)**.
- Everything else in this spec.

### Later

**(owner's choice)** Each of these comes after version 1. Version 1 builds none of them, but nothing
in it may get in their way.

- **Per-track lengths** (polymeter), as a setting.
- **Growing while recording,** as a setting that chooses between growing and a fixed loop. When a
  pattern grows and how growing ends is designed with it.
- **When a pattern switch happens:** at once or at the end of the pattern, as a choice.
- **Automation:** knob movements recorded into the pattern; see "Automation, later".
- **Hidden notes and CROP:** keeping notes that a shorter bar or pattern no longer plays; see
  "Changing the signature or the length".
- **Time signatures per pattern.**
- **Editing pressure,** once modulation makes it audible.
- **More than one level of undo.**

### Not doing

**(owner's choice)**

- **Quantizing on playback** while keeping the played timing. Notes are stored quantized.
- **Per-step parameter locks** in the Elektron style.
- **Pad mappings per pattern.** They belong to the project.

### Automation, later

Recorded knob movements would be stored in the pattern next to its notes, wherever the parameter's
home value lives. While the pattern plays they set the value through Foundation's single
parameter-read step; where the pattern has none, the home value applies, and automation never
changes the home value. Tempo automation is a series of tempo jumps, which Foundation's time maths
already handles. A lane on a shared sound moves that sound on every track that plays it. Which
parameters can be automated, how lanes are shown and cleared, what turning a knob does while its
lane plays and what a pattern switch does to an automated value are designed with it.

## Patterns and the project

**(owner's choice)**

- **A pattern** holds its notes and its length, nothing else.
- **The project** holds everything else: the pool, the pad mappings, the tempo, the time signature,
  the track effects, the track levels and mutes, and the master level. The four tracks behave like
  the channels of a mixer that stays the same whatever pattern plays, so switching patterns keeps
  the tempo, the mix and any echoes or reverb that are ringing.
- **A project lists up to 999 patterns (owner's choice, 2026-12-02).** Patterns 1 to 16 are always
  there, empty to begin with: a delete that would leave fewer than 16 adds an empty pattern at the
  end. They are the ones SHIFT + step reaches. NEW on the PATTERN screen adds 17, 18 and so on.
- **The time signature** belongs to the project, but the code always reads it as "this pattern's
  signature". Moving it to the pattern later is then a lossless migration: each pattern takes the
  project's signature, under a new parameter ID with a conversion rule (Foundation).

Rejected:

- **Tempo, effects or mix per pattern:** a pattern switch would make the tempo or the mix jump.
- **A time signature per pattern in version 1:** meter changes inside a piece are rare in this kind
  of music, and moving to it later is cheap.

## Bars, time signatures and the grid

### Time signatures and bars

- **Signatures** run from 1 to 16 over 4 or 8, one for the whole project **(owner's choice)**. A new
  project is in 4/4 **(my call)**.
- **A pattern's length** is a whole number of bars of the signature. Odd loop lengths come from the
  signature itself: a 7/8 bar is 14 sixteenths. A pattern that has never been given a length is 1
  bar long, as on the EP-133, in a new project and later; switching to it gives it the length of the
  pattern you came from (see "Switching patterns").
- **Tempo** is always counted in quarter notes, as on every device researched. A 6/8 groove is not
  shown in dotted quarters.

### The step buttons

**(owner's choice)**

- The 16 step buttons always show one bar, one sixteenth each, for the selected sound; with no
  selected sound no note lights; the step under the music still does (Workflow A).
- Every bar starts on button 1. A bar shorter than 16 sixteenths leaves the buttons after its end
  dark: 3/4 uses 12.
- A bar longer than 16 sixteenths continues on a short second page: 5/4 is 16 + 4 and 12/8 is 16 +
  8; 16/4 takes four pages. Moving between pages works like moving between bars.
- They show the bar, or the page of a long bar, that the cursor is in (see "STEP and ROLL").

### The grid

**(owner's choice)**, like the EP-133's TIMING note interval.

- Each track's GRID (Groove) decides:
  - where a step-entered note lands: the start of the button's sixteenth;
  - what recording with quantize on snaps to;
  - how long a step-entered note is: one grid step;
  - what its track's swing works on and the rate of note repeat and the arpeggiator.
- Changing it never moves a stored note.
- Grid positions are counted from the start of each bar. A bar the grid does not divide ends its
  last cell with the bar, so that cell is shorter than a grid step: 1/4 in 7/8 or 1/1 in 3/4.
- GRID is a track entry of the master list (Foundation); a new project starts every track at 1/16.
  It ranges from 1/1 to 1/64, triplets included; every value is a whole number of ticks, which is
  also its permanent key (Foundation), and they are ordered by length, as DELAY_TIME's choices are:
  1/64T 80, 1/64 120, 1/32T 160, 1/32 240, 1/16T 320, 1/16 480, 1/8T 640, 1/8 960, 1/4T 1,280, 1/4
  1,920, 1/2T 2,560, 1/2 3,840 and 1/1 7,680. A turn to the right lengthens it.
- **Every step button works at every grid (owner's choice, 2026-12-13).** A tap puts its note on its
  own sixteenth, one grid step long, at every grid, triplets included (owner's choice, 2026-12-14):
  at 1/8T step 2 puts a note at 480 ticks, 640 long. The light under the music runs over all 16
  buttons at every grid. Triplet positions and positions between sixteenths are reached with the
  cursor on STEP or ROLL, or by recording with quantize on.

### Changing the signature or the length

**(owner's choice)**

- **Each note keeps its bar and its place in the bar.** A 4-bar groove in 4/4 switched to 3/4 stays
  4 bars, and every bar loses its fourth beat.
- **Notes that no longer fit are deleted:** notes past the end of a shorter bar, and notes in bars
  past the end of a shorter pattern.
- **LENGTH and SIGNATURE open a picker,** like ENGINE in Workflow A: OK, or a push of the item's
  encoder, opens it on the current value. Turning their encoder or pressing − or + does nothing, so
  a stray turn cannot delete notes. Their items read "Length" and "4 bars", "Signature" and "7/8",
  with the bar unfilled.
  - **LENGTH's picker lists** 1 bar, 2 bars, 4 bars and on to 64 bars: 1, 2, 4, 8, 16, 32 and 64
    **(owner's choice)**. The EP-133 has every length to 99.
  - **SIGNATURE's picker lists** 1/4 to 16/4, then 1/8 to 16/8.
- **A choice that would delete notes asks first.** Choosing the current value changes nothing.
  Otherwise the notes the choice no longer fits are counted over the four tracks: for LENGTH those
  of the current pattern in bars past the new length, for SIGNATURE those of every pattern past each
  bar's new end. With none, the choice applies at once. With some, the question reads "Delete 24
  notes?" ("Delete 1 note?") over "OK deletes, Cancel keeps", with no count line (Look's questions).
  OK applies the choice, and a tap of CANCEL keeps everything. Shortening from 8 bars to 2 asks
  once, not once per click.
- **Lengthening adds empty bars.**
- **A note that starts inside a bar and lasts past its end** keeps its length and rings into the
  next bar.
- **While playing,** a new length or signature takes hold at the next bar line, so the bar being
  played never changes under the playhead, and a playhead past a new shorter length wraps to bar 1
  at the next bar line **(the Project model's call)**. A change made while another still waits for
  its bar line takes that same bar line and replaces it, so at most one change waits.
- **Hidden notes come later.** Shrinking would then keep the notes that no longer fit, silent, and
  play them again when the bar or the pattern grows. A note hidden past a bar's end sits inside the
  pattern, where its tick time would overlap the next bar, so the note store would have to keep its
  place as a bar and an offset. Projects from before have no hidden notes and convert without loss.

### Alternatives rejected

- **Each note keeping its time while the bar lines move,** as DAWs and Move do. Whole bars force the
  length to round: 4 bars of 4/4 become 6 bars of 3/4, and switching back gives 5 bars of 4/4.
- **Hidden notes in version 1:** the owner does not want to deal with them yet.
- **Buttons covering eighths in long bars:** no device does it, and sixteenths could no longer be
  entered.
- **Continuous 16-step pages** (Elektron): bar starts drift across the pages, the weak spot Elektron
  users complain about.
- **A signature that only changes the metronome:** the fake that devices without signatures use.
- **A step size per pattern,** or a zoom that changes what a button covers: the owner wants the
  buttons to always be one bar.

## Transport and tempo

### PLAY and STOP

- **PLAY** starts the pattern from its first bar. Tick 0 of the run is the sample of the press, with
  no edit lead (Project model), so PLAY answers as fast as a pad; notes due before the audio part
  applies the message start in the chunk where it applies it. While playing it never touches the
  music, so a stray press cannot restart or pause the loop; it only makes the view follow again (see
  "Following the music").
- **SHIFT + PLAY** starts from the beginning of the cursor's bar. While playing it jumps there at
  once, with a new run anchored at the press. With a picker, a question or a list row's context menu
  open it does nothing: PLAY, STOP and REC work there, and every other combination waits (Workflow
  A). In the cell's context menu it acts **(my call)**.
- **STOP** stops playback and recording, and disarms recording. Sounding notes fade with their own
  release, and echoes and reverb ring out, as when muting. Pads and keys held by hand sound on, and
  so does the sample preview: only STOP while stopped stops the preview (Sound). The next PLAY
  starts from the first bar.
- **STOP while stopped** silences everything at once, echoes, reverb and the sample preview
  included.

Rejected: PLAY while playing restarting from the first bar, and PLAY toggling pause. Both make a
stray press stop the music, and SHIFT + PLAY covers listening from a bar.

### Tempo

- **Per project,** from 30 to 300 BPM, stored in hundredths (Foundation). A new project starts at
  120 BPM. Down to about 31 BPM a tick stays shorter than a millisecond, so free-played notes keep
  their feel across the range.
- **The TEMPO item** moves 1 BPM per click and 0.1 BPM with SHIFT. Tempo is an exception to Workflow
  A's "16 times finer with SHIFT", since whole and tenth BPM steps are how tempos are written.
- **Changes take effect at once,** even while playing, as jumps (Foundation). The delay effect
  follows the new tempo at once, crossfading as Sound decided.
- **Tap tempo (Groove):** OK, while TEMPO is held or with the cursor on the TIMING page's Tempo, is
  a tap. The last 4 taps count, and a pause of more than 2 seconds starts the count again. From the
  second tap the tempo is set from the time between the first and the last counted tap, within 30 to
  300 BPM, as a turn of TEMPO sets it.

### The TEMPO button

**(owner's choice)**

- **Held:** the strip shows TEMPO, GRID, SWING and QUANTIZE, the PATTERN screen's TIMING page, from
  any screen, and the encoders hold those items there. Letting go brings back what was there. A turn
  moves the value; the cursor moves to the item where the screen shows the TIMING page and stays
  everywhere else, since the item is not there to move to. GRID shows the current track's grid;
  SWING shows the current track's swing (Groove).
- **Dropped,** press and release alike, while a picker, a question or a context menu is open: it
  neither turns the metronome on or off nor brings the timing strip.
- **A tap** turns the metronome on or off. It acts when you let go, and only if the press was short
  and no encoder was turned while TEMPO was held.
- **Held, with OK tapped in time,** sets the tempo (Groove's tap tempo); the taps leave the
  metronome as it was.

Rejected:

- **A tap opening the TIMING page:** Workflow A gives a screen its own button only for ROLL, and
  MENU + 9 gets there in two presses.
- **Tempo changes waiting for the next beat or bar:** turning would feel sluggish.
- **SHIFT moving 1/16 or 1/100 BPM:** odd values such as 120.06, or 100 clicks per BPM.

### Metronome

**(owner's choice)**

- **On or off** is a device setting, like VELOCITY, so opening a project never switches it. A tap of
  TEMPO flips it, and SETTINGS shows it as the screen route. It starts off **(my call)**.
- **The click** is a short sound made by the core, at the METRONOME LEVEL set on SETTINGS. It joins
  the master after the master level and before the soft clipper, like the sample preview in Workflow
  A (Sound): track effects, mutes and the master level do not touch it, and the volume knob does.
  METRONOME LEVEL starts at 32,768 of 65,535 (Foundation's range for smooth values), a number tuned
  by ear while building and kept as a named constant. The click's starting sound is a sine from
  phase 0 at 1,000 Hz, and at 2,000 Hz on a bar's first beat, fading with a 5 ms time constant and
  30 ms long; each beat restarts it. It too is tuned by ear while building.
- **It clicks** whenever it is on and the pattern plays, on every beat as the signature counts them:
  every quarter note (1,920 ticks) in x/4, every eighth note (960) in x/8, counted from each bar's
  start. The first beat of each bar clicks higher. At one sample, notes end first, then the click
  sounds, then notes start.
- **The header** shows when it is on.

Rejected:

- **Clicking only while recording:** a metronome that is on but silent looks broken, and you cannot
  practise along without recording.
- **Grouped beats in x/8,** such as 6/8 as two dotted quarters: groupings such as 2 + 3 in 5/8
  cannot be guessed and would need another setting.

### Count-in

- When recording starts from a stop, one bar of clicks plays first, even with the metronome off.
- COUNT-IN, OFF or 1 BAR, is a device setting on SETTINGS. It starts at 1 BAR **(my call)**.
- **The bar before the start.** PLAY or SHIFT + PLAY while REC is armed and COUNT-IN is on starts
  one bar of the signature, clicked beat by beat with the first click high. The pattern starts one
  bar later, from the bar the press would have started it from. No note starts in the count-in bar.
  The clicks are timed like any beats of the run, so a tempo change during the count-in moves the
  first beat, and a length or signature change made during it takes hold at the pattern's start.
  With COUNT-IN off, PLAY while armed starts recording together with the pattern, at the press.
- **What shows (owner's choice):** only the clicks and REC show the count-in. PLAY lights at the
  press, REC keeps blinking and the header's record dot stays dim; the screen, the music line and
  the step buttons stand still on the start bar. At the first beat REC turns steady, the dot turns
  red and the music line starts moving.
- **REC during the count-in** only cancels the recording **(owner's choice)**: the clicks finish and
  the pattern starts on time without recording. REC again before the first beat puts recording back.
  So REC means the same during the count-in as while playing.
- **STOP during the count-in** ends it: nothing has played, nothing is recorded and recording is
  disarmed.
- **PLAY and SHIFT + PLAY during the count-in** change nothing at all: the count-in is not
  restarted, the start point is not moved and nothing is made to follow.
- **Pads and keys hit during the count-in** sound but are not recorded. One exception: with quantize
  on, a hit just before the first beat, whose nearest grid position is the first step that plays,
  lands on that step, as a hit just before the loop restarts does (see "Recorded notes"), so a
  slightly early first note is not swallowed. Such a hit let go before the first beat goes into the
  track at the first beat; one still held then goes in when it is let go, as any hit does; its
  length is as held. So STOP or REC during the count-in records nothing of it, whether its pad is
  still held or already let go **(owner's choice)**.

Rejected: REC during the count-in calling the whole start off. REC would then stop the transport in
this one case, which is STOP's job.

## STEP and ROLL

### One model

**(owner's choice)** STEP and ROLL differ only in their rows: STEP has one lane per sound, ROLL one
row per pitch. Everything else in this section works the same on both.

### The view

- **One long view that scrolls,** at a fixed scale for each grid (Groove): on one grid a sixteenth
  always takes the same width and every row has the same height. The view fills the screen's width
  with as many bars as fit, for example 1.5 bars. Its left edge is kept as a time, not as a number
  of columns, so when the scale changes, by selecting a track with another grid or by turning GRID,
  the view keeps the moment at its left edge, rounded down to a whole column (Look), and the
  cursor's cell is then brought into sight as below.
- **A cell is one grid step wide,** a sixteenth at 1/16; a coarser grid makes the cells wider and a
  finer one narrower. Where the grid does not divide a bar, the bar's last cell ends with the bar.
- **The bar the step buttons show** is drawn slightly lighter.
- How many pixels a sixteenth takes, and so how much fits, is the Look spec's choice.

### The cursor

- **The cursor is a cell:** one row and one grid step. It keeps its place in ticks from its bar's
  start and shows, and acts on, the grid step of the current track's grid that this place lies in.
  Selecting a track with another grid, or turning GRID, changes only which cell shows, so coming
  back finds the old place.
- **Left and right** move from the shown cell to the next or the previous one, over the dark cells
  at a bar's end into the next or previous bar, and stop at the pattern's first and last cell. An
  arrow starts from the cursor as it shows when the arrow is pressed: while following, from the bar
  playing. One that moves the cursor into another bar stops following, and the cursor keeps that
  bar.
- **Up and down** move one row and stop at the first and last. On STEP that is the next lane: a pad
  lane selects its pad as hitting it would (an empty pad too) and an extra lane selects its sound,
  which is on no pad; this is also how a lane whose sound is on no pad is reached. On ROLL it is one
  semitone.
- **SHIFT + left or right** jumps a page of 16 sixteenths (7,680 ticks), the bar's page or a page of
  a long bar: to the same place on that page, or to the bar's last cell where that page is shorter.
  In 5/4, from the fourth sixteenth of the first page the jump lands on the fourth of the short
  second page, the bar's last; from the fifth or any later one it lands on that same last sixteenth.
  A jump past the pattern's first or last cell does nothing. **SHIFT + up or down** jumps 12 rows
  and stops at the first and last: an octave on ROLL, and between the pad lanes and the extra lanes
  on STEP.
- **The cursor never leaves the screen.** When it lands on the last visible cell and more cells
  follow, the view moves on by whole beats until that cell is before the last one; when it lands on
  the first visible cell and cells precede, the view moves back by whole beats until it is after the
  first. Lanes and rows work the same, one at a time. A jump moves the view in one go, by as many
  beats or rows as it needs. This holds after every control and as following carries the cursor into
  the next bar. The view never starts before the first cell or lane and never ends past the last; a
  pattern narrower than the grid starts at its first cell. The cursor does not wrap round.
- **The step buttons show the bar, or the page, the cursor is in.**
- **STEP and ROLL share the cursor's bar and place,** so switching between them keeps your place;
  each keeps its own row **(my call)**.
- **On STEP the cursor's lane is the selection's:** the selected pad's lane, or the selected sound's
  extra lane. A pad hit, T1–T4 and a sound selected on POOL therefore move the cursor, and STEP
  keeps only which lane and cell its view starts at.
- **Using a control moves the cursor to what it acts on,** as using an encoder does in Workflow A.
  Pressing a step puts the cursor's place on that step's sixteenth, scrolling if needed. Hitting a
  pad in PADS mode moves the STEP cursor to its lane. Keys in KEYS mode do not move the ROLL cursor,
  since playing a melody would make the view jump about.
- **T1–T4** show that track. The cursor keeps its bar and place and moves to the new track's
  selected sound.
- **− and +** do nothing on a cell: a cell has no value that moves by a click, and OK and CANCEL are
  what act on it.

### Following the music

**(owner's choice)**

- **While playing, the view follows.** As the music reaches each new bar, the cursor jumps to the
  same spot in it, and the step buttons and the view go along.
- **Moving the cursor into another bar,** with the arrows or SHIFT + left or right, stops following.
  Opening the cell's context menu does too.
- **Pressing PLAY while playing** follows again **(owner's choice)**: the cursor and view return to
  the bar that is playing and keep following, whatever screen is shown, unless the cell's context
  menu is open: the view then stays on its bar until the menu is closed (see "The cell's context
  menu"). The music, the playhead, recording and the count-in are untouched. Starting playback also
  follows, with PLAY or with SHIFT + PLAY, and SHIFT + PLAY while playing jumps to the cursor's bar
  and follows from there.
- **A bar past a new shorter length** that is still playing out shows the pattern's last bar.
- **A step's tap acts on the bar the buttons showed when the step went down,** so a bar line between
  the press and the release never moves the note into the next bar.
- **When a queued pattern takes over** while following, the view moves to the new pattern.
- **The header** shows the bar the buttons show and the bar playing, such as "BAR 2/4 ▶3".

### Markings on both screens

- A vertical line that moves with the music.
- An outline on the cursor's cell.
- A thin line at each beat as the signature counts them: at 1/16 every 4 cells in 4/4, every 2 in
  7/8.
- The bar the step buttons show, slightly lighter.
- Dark cells after the end of a bar shorter than 16 sixteenths.

### Alternatives rejected

- **One lane plus a roll** (Elektron, Push drums, Circuit): the kit is invisible on STEP, and ROLL
  cannot take over the overview, since drums stack up on one row.
- **One merged roll** whose rows switch between sounds and pitches with PADS/KEYS, as the Deluge,
  Maschine and MPC switch them by track type: PADS/KEYS is how you play, not a track type, so
  switching to KEYS to play a bass line would hide the drums.
- **A grid plus a note list** (Digitone II, MC-707, M8): the least visual option.
- **A ROLL cursor that jumps from note to note** (Push, Maschine): ROLL would work differently from
  STEP.
- **Exactly one bar per screen,** or the bar stretched to the screen's width: space is wasted, or
  the scale changes with the signature.
- **Never following,** or always following while playing: the first loses the playhead, the second
  the chance to edit another bar while playing.
- **One gesture moving the cursor into the strip** on every screen: every screen would get two zones
  and a hop between them. The strip is never a cursor target instead (see "Changes to Workflow A").

## STEP

**(owner's choice)**

### Lanes

- **Always the 12 pad lanes** of the current track, in pad order. An empty pad is an empty lane, so
  lane 3 is always pad 3. On an empty lane OK and the step buttons do nothing; the PAD page can put
  a sound on the pad. While an empty pad is selected there is no selected sound (Workflow A), so no
  note lights on the step buttons (the step under the music still does) and the strip under STEP and
  ROLL is empty.
- **Below them, an extra lane** for each sound that has notes on this track but sits on none of its
  pads, in pool order. That happens after a pad's sound is swapped, or when notes are entered for a
  sound selected on POOL. The extra lanes scroll into view. A sound's notes are counted for each
  track of the current pattern, so which lanes there are is known without reading the notes.
- **A selected sound on no pad gets an extra lane at once, even with no notes (owner's choice):**
  the cursor is on it and its name is selected. The lane stays once the sound has notes; while it
  has none, it goes when another lane is selected.
- **A sound on two pads** of the same track shows its notes in the first of those lanes. Each other
  lane is marked as a copy, such as "= PAD 3", that names that first pad and shows no notes of its
  own; the cursor can stand on it, which selects its pad and so the same sound.
- **The cursor's lane is highlighted (owner's choice):** the selected pad's lane, or the selected
  sound's extra lane. A selected copy lane and a selected empty pad are highlighted too, so the
  highlight always marks the cursor's lane.
- **A sound whose sample is missing** has its lane marked MISSING; its notes stay and are silent
  (Project model).

### Cells

- **Empty:** no note starts here.
- **Filled:** a note starts here; the brighter, the louder.
- **A tail to the right:** the note keeps sounding over the next cells.
- **A tail in from the left edge:** a note that started before the shown cells is still sounding
  **(owner's choice)**.
- **Drawn slightly to the right:** the note starts later than the first tick of its sixteenth, as a
  note recorded with quantize off can. A note off the grid is drawn at its real start and end (Look)
  and belongs to the step whose sixteenth it starts in, so a slightly early loose hit lights the
  step before the one aimed at. Nothing is drawn left of centre **(owner's choice)**.
- **A small number:** more than one note starts here, such as a chord.
- **Pitch is not shown on STEP.** It is on ROLL, and in PITCH when a note is edited.

Rejected: lanes only for pads that have a sound, or only for sounds that have notes. Lanes would
move, or appear and disappear as notes are entered.

## ROLL

- **Every note of the current track,** each in its sound's colour. The selected sound's notes are
  bright and the others dim, there for context such as the bass against the kick. Adding, removing
  and editing only ever touch the selected sound's notes.
- **Rows:** one per semitone for every pitch a note can have, from C−1 (0) at the bottom to G9 (127)
  at the top, so every note shows and can be edited there **(owner's choice)**, with note names at
  the left edge. KEYS mode still plays C0 to B8 only; a sample's Root note and the NOTE strip's
  PITCH already reach the whole range. About an octave fits on screen.
- **Where the view opens:** ROLL scrolls to the selected sound's notes only the first time it shows
  that sound: on its first showing, or after another sound or track was selected (a pad hit, T1–T4
  or POOL) **(owner's choice)**. Going from ROLL to STEP and back with the same sound brings ROLL
  back on the row you left. The cursor goes to the middle of the sound's notes on the current track
  of the current pattern, halfway between the lowest and the highest pitch, rounded down, and the
  view puts it on the eighth of the 16 rows shown, as near as the ends of the range allow. A sound
  with no notes there opens at the pitch where it plays unchanged: C4 for a synth, its Root note for
  a sample.
- **An empty pad selected** leaves ROLL on its row, since there is no selected sound, and the next
  sound selected scrolls it to that sound's notes. Every note is dim, OK and CANCEL do nothing and
  the strip is empty.
- **The encoders act in full** as on STEP (Workflow A): a turn changes the item it holds on SOUND's
  page and moves that page's remembered cursor to it, and ROLL's own cursor stays.
- **A note** is a bar from its exact start, as long as the note, brighter when louder. A chord is
  several bars stacked on different rows.
- **Drums** sit on one or two rows, since a drum hit plays at its unchanged pitch. Hits of different
  sounds on the same row overlap, with the selected sound on top. ROLL is not meant for drums; STEP
  is.

Notes can be edited on ROLL, which ends the overview's non-goal of a piano roll that is only shown.

## Entering and editing notes

### The step buttons

They work the same on STEP, ROLL and every other screen. They show the selected sound's sixteenths
in the bar, or page, of the STEP and ROLL cursor, so on other screens they keep the bar last used
there. A step is lit when the selected sound has a note starting in its sixteenth.

- **Tap an unlit step:** adds a note when you let go, if the press was short.
- **Short tap on a lit step:** removes the selected sound's notes in that sixteenth when you let go,
  if nothing changed while it was held. Holding longer, or changing anything, keeps the notes.
- **Hold a step:** the NOTE strip for the selected sound's notes on it, while held.
- **Hold a step and hit pads or keys (owner's choice).** In PADS mode each pad adds or removes its
  sound on the step, without changing the selected sound. In KEYS mode each key adds or removes its
  pitch, or its chord's pitches (Groove), of the selected sound, so chords need no extra mode. The
  pad or key sounds, so you hear what you add, but it does not select or move the cursor, and it is
  not recorded. Precedent: OP-XY, Move, Circuit Tracks and MC-707.
  - With no picker, question or context menu open, the hit acts on each held step on its own. In
    PADS mode a held step where the pad's sound has notes in its sixteenth loses them, and one where
    it has none gets a note at the sound's unchanged pitch. In KEYS mode a held step with notes of
    the selected sound at any pitch of the key's chord loses them, and one without gets the chord
    (Groove). With CHORD Off the chord is the key's own note, as before.
  - An added note is a step-entered note and is refused with NOT ENOUGH MEMORY when it does not fit,
    while the removals on the other held steps still go ahead. Each add checks the room left on its
    own, so near the limit the first held steps can get the note and the later ones not **(owner's
    choice)**. All the held steps change together as one edit.
  - An empty pad, or KEYS mode with no selected sound, sounds nothing and adds nothing. A key hit
    here is still the last key played, as every key is. The step's release after a hit is no tap.
- **Hold several steps:** the encoders change all their notes together.
- **A step acts on what it showed when it went down:** its bar and its sixteenth, so a bar line or a
  page change between the press and the release never moves its note. The cursor still moves to the
  step when its tap acts. A step pressed past a short bar's end does nothing, held too.
- The core decides whether a press was short from the times of press and release in its recorded
  input (Foundation), so replays come out the same.

### What a step-entered note gets

**(owner's choice)**

- the current pattern and track, and the bar the cursor is in;
- the selected sound;
- the start of the button's sixteenth, one grid step long; with OK, the cell's start (see "The
  cursor on cells"): with the grid at 1/16 its place in the bar is the sixteenth, counted from 0,
  times 480 ticks, and its length is 480 ticks;
- full velocity, as with the VELOCITY switch off, so the sound plays exactly as set: 127;
- no pressure;
- its pitch:
  - in PADS mode, the pitch where the sound plays unchanged: the root note of a sample and C4 for a
    synth, the same pitch a pad hit records;
  - in KEYS mode on a plain tap, the last chord played (a key hit under a held step counts; a single
    note with CHORD Off), or before any key the chord pad 1 plays (Groove); after a shape is
    recorded with OK, the last chord played is the recorded chord **(owner's choice, 2026-12-18)**;
  - when the step is held, the keys hit.

A short tap on a lit step removes every note of the selected sound that starts in that sixteenth,
whatever its pitch.

### The NOTE strip

**(owner's choice)**, like Maschine, MC-707 and Elektron.

While a step is held, the strip shows PITCH, VELOCITY, LENGTH and POSITION on encoders 1 to 4
instead of the sound's page, drawn on screen like the timing strip. Like the timing strip it shows
on every screen, the encoders then changing the held notes there too **(owner's choice)**. Letting
go brings back what the strip showed before.

- **A held step** is a step held down on its own, not as part of a combination (SHIFT + step, or a
  step under MENU or PAGE) and with no picker, question or context menu open, whose sixteenth, the
  one it showed when it went down, lies inside the bar. The strip is the NOTE strip from that press,
  unless TEMPO was pressed before it: the first pressed counts, as with MENU and PAGE (Workflow A)
  **(my call)**.
- **Its notes** are the selected sound's notes in the held steps' sixteenths. With none, or with no
  selected sound, the strip is empty. A turn changes them and moves no cursor, since the items are
  not on the screen; a push does nothing **(my call)**. The notes you grab stay yours: the first
  turn takes the notes the held steps hold then, and every turn after that changes those notes
  wherever they move, and no others, so notes they pass never join. The edit ends when no step is
  held, and the next turn grabs again once a step joins or leaves or anything else changes the
  track's notes, GRID, the signature, the selected sound, the pattern or the track **(owner's
  choice, 2026-12-15)**.
- **PITCH** in semitones, in PADS mode too, for tuned drums. It is written as a note name, as Root
  note is ("C3"), and runs from 0 to 127 **(my call)**. It moves one per click, SHIFT too **(owner's
  choice)**, as every counted value does.
- **VELOCITY** runs from 1 to 127 **(my call)** and moves one per click, SHIFT too **(owner's
  choice)**.
- **LENGTH,** one grid step per click, 16 times finer with SHIFT, as for every smooth value, rounded
  half up to whole ticks (at 1/64, 120 ticks divided by 16 is 7.5, so a SHIFT click is 8): while the
  grid is 1/16, 480 ticks a click and 30 with SHIFT. At every grid it runs from 30 ticks, one SHIFT
  click at 1/16, to one bar of the signature, as the EP-133's runs from one tick to one bar
  **(owner's choice)**. It is written as the shortened fraction of a whole note: 1/16, 1/8, 3/16,
  1/4 and on to 1/1, up to 2/1 in an 8/4 bar; a length between steps is shortened as far as it goes,
  so 510 ticks is 17/256 and 60 is 1/128 **(owner's choice)**. A fraction of a whole note also stays
  exact when triplet grids come.
- **POSITION,** one grid step per click, SHIFT too **(my call)**, so a note can move onto another
  step; the edit follows the note, not the button. It reads as the number of grid steps the notes
  lie from the sixteenth their step showed when it went down: "+0", "+1", "−2", with the minus sign
  of signed values **(my call)**. A note moves through the pattern's grid positions in order, bar
  after bar and over dark cells, between the pattern's first and last, keeping its ticks past its
  grid position as far as its new cell allows; each held step stands for 480 ticks from its place,
  its sixteenth when it went down, and its place moves with its notes, so it keeps editing the same
  notes even at a grid finer than 1/16. Each turn counts from where the notes lay before the edit's
  first turn, so notes stopped at the end of a bar's short last cell get their places back when they
  move on **(owner's choice, 2026-12-15)**. A turn stops where a held step's first or last tick,
  notes there or not, reaches the pattern's first or last grid step. A click hops over every taken
  spot, where a held note would land on a note of the same sound and pitch at the same start or on
  another held note, to the next free grid position in the direction you turn: with kicks on every
  beat at 1/16, turning step 1's kick right takes it to steps 2, 3, 4, then 6, and POSITION reads
  "+5". The clicks left once no free position is left before the pattern's first or last grid step
  do nothing **(owner's choice, 2026-12-15)**. Held steps whose ticks overlap edit a shared note
  once **(my call)**. Finer positions come from NUDGE (Groove) and from recording with quantize off.
- **Several notes,** such as a chord, several notes in one sixteenth or several held steps, change
  by the same amount. Values that differ show as a range, as on Push and Maschine: the lowest and
  the highest joined by an en dash, such as "C3–E3", "60–100", "1/16–1/8" and "−1–+2" **(my call)**.
- **Where a turn stops several notes (my call).** VELOCITY and LENGTH stop note by note at their
  ends: a note at its end stays there while the others go on, as Maschine's manual implies. The
  range each note stops within reaches the note's own value, so a recorded note longer than a bar or
  a tap shorter than 30 ticks never moves against the turn: a turn further out leaves it where it
  is, and a turn the other way moves it as usual. PITCH and POSITION move the notes together and
  stop where the first of them reaches its end, so that two held notes never land on one pitch and
  start, where one would replace the other. PITCH hops over a taken pitch as POSITION hops over a
  taken spot: a click goes on to the next pitch where no held note lands on a note of the same sound
  and pitch at the same start. Putting new notes in (recording, paste) overwrites the place you put
  them; changing a note you hold never deletes another note **(owner's choice, 2026-12-15)**. A turn
  that does not fit in memory changes nothing and shows NOT ENOUGH MEMORY (Project model).

**Four values only (owner's choice).** The strip has no second page: CONDITION, RATCHET, SHAPE and
NUDGE (Groove) are edited in the cell's context menu, whose first four lines are the strip's four. A
press of PAGE while a step is held does nothing: it is still taken, so no page tiles show and steps
pressed meanwhile join the held ones **(my call)**. − and + nudge the held notes (Groove), 10 ticks
a click and 1 with SHIFT, on every screen, repeating while held, by NUDGE's rules (see "The cell's
context menu"). A held step's place moves by the same ticks, never before tick 0, so its 480 ticks
keep holding its notes. As the edit follows the note, POSITION reads the grid steps it moved the
notes, so a nudge alone leaves POSITION "+0".

Rejected: holding a step and pressing a later one to set the length (OP-XY, Deluge, Hapax). It
clashes with holding several steps, and LENGTH covers it.

### The cursor on cells

**(owner's choice)**

- **OK on an empty cell** adds a note: the lane's sound on STEP, the selected sound at the cursor's
  pitch on ROLL. On STEP a cell is empty when the lane's sound has no note starting in the cell, and
  the note is the one a step's tap enters (see "What a step-entered note gets"), in the bar and cell
  the cursor shows, in the cursor's lane. On ROLL a cell is one pitch: it is empty when the selected
  sound has no note of the row's pitch starting in the cell, whatever other sounds have there, and
  the note is a step-entered one at that pitch. It is refused with NOT ENOUGH MEMORY when it does
  not fit, as every step entry is. On the lane of an empty pad, and on ROLL with no selected sound,
  OK does nothing.
- **OK on a cell with notes** removes them, as a short tap on a lit step does **(owner's choice,
  2026-12-23)**: the notes CANCEL removes there. It acts at its press. Put back with a second press,
  a note is a new step-entered one; an undo brings the removed notes back (see "Undo").
- **SHIFT + OK on a cell with notes** opens the cell's context menu: on STEP where the selected
  sound has notes starting in the cell, whatever their pitch, and on ROLL where it has notes of the
  row's pitch.
- **CANCEL on a cell with notes** removes them: on STEP every note of the lane's sound that starts
  in the cell, whatever its pitch; on ROLL the selected sound's notes of the row's pitch that start
  in it. Like every button that also does something when held, its tap acts when you let go, on the
  cell the cursor showed when CANCEL went down, so a bar line between the press and the release
  moves nothing, and a tap cannot change the row. On an empty cell it does nothing. A removal works
  even when memory is nearly full, as every removal does (Project model).
- **SHIFT + OK on an empty cell** does nothing **(approved proposal)**.
- **With a picker, a question or a context menu open** OK and CANCEL act on that instead (Workflow
  A).

### The cell's context menu

- A second level like a picker, drawn over the main area of STEP or ROLL: the context menu of a cell
  with notes, opened with SHIFT + OK
  ([Context menu](./2026-12-22-groovebox-context-menu-design.md)). One list holds PITCH, VELOCITY,
  LENGTH, POSITION, CONDITION, RATCHET, SHAPE and NUDGE (Groove), for the cell's notes only
  **(owner's choice)**. It opens on the line used last for a cell, kept until the project closes and
  not saved **(approved proposal)**. Arrows, − and + held when it opens stop repeating.
- **Opening it stops following (owner's choice),** as moving the cursor into another bar does. The
  cursor takes the cell as it showed, and the cell, the view and the step buttons stay on that bar
  while the music plays on. While the menu is open the bar shown ignores following, so PLAY or
  SHIFT + PLAY act on the music as usual and the following they turn on takes the view once the menu
  is closed. SHIFT + PLAY acts here and does nothing in the list rows' menus **(my call)**.
- **SHIFT + OK does nothing while TEMPO is held,** as OK belongs to tapping the tempo there **(my
  call)**.
- Up and down move one line and stop at the first and the last; SHIFT + up or down, left and right
  do nothing, as on a page of one column. PAGE does nothing **(approved proposal)**. − and + change
  the line by one click, a fine one while SHIFT is held, and repeat while held. The encoders hold
  PITCH, VELOCITY, LENGTH and POSITION **(owner's choice)**, so a turn changes its line and moves
  the cursor onto it, scrolling if needed, and the strip shows the four. OK and an encoder's push do
  nothing, as on the NOTE strip's items.
- A tap of CANCEL closes it and the cursor stays on the cell. SHIFT + CANCEL does nothing. The menu
  closes by itself when an erase leaves its cell without notes **(my call)**.
- Apart from the controls described here, the menu follows the rule for an open picker (Workflow A):
  the music carries on; PLAY, STOP, REC, SHIFT + T1–T4 and the volume act; pads and keys sound and
  are recorded but do not select or move anything; and T1–T4, MENU, PAGE, ROLL, PADS/KEYS, TEMPO,
  COPY and the step buttons do nothing until the menu is closed.
- PITCH, VELOCITY, LENGTH and POSITION are the NOTE strip's, with the same ranges, clicks and stops,
  and POSITION counts in grid steps from the cell the menu opened on, "+0" at first; NUDGE counts
  ticks the same way (Groove). The menu stands for the cell its notes moved to, as the edit follows
  the note: POSITION moves the cursor with them, the view scrolling to keep it in sight, on ROLL
  PITCH moves the row with them, and NUDGE leaves the cursor, the menu's cell keeping its grid step
  and adding its nudge to it (Groove), so every turn edits the same notes. As on the NOTE strip,
  those are the notes the cell holds at the first turn, and notes they pass never join, until the
  menu closes **(owner's choice, 2026-12-15)**. While the menu is open the held steps do not count,
  and a pad hit does not edit the notes.
- **CONDITION, RATCHET and SHAPE (Groove)** move every note by the same number of places, one place
  a click, SHIFT too, each note stopping at its own end of its list **(owner's choice,
  2026-12-19)**: notes at Always and 1:2 turned one click right become 1:2 and 2:2, and making them
  equal takes a turn to an end first, as for VELOCITY. A turn that changes nothing does nothing.
  Values that differ show as a range from the lowest to the highest in the list, joined by an en
  dash: "Always–1:2", "2–4", "Flat–Rising". SHAPE shows "–" while every note has 1 hit, and a turn
  of it then does nothing; otherwise it shows the shapes of the notes with more than 1 hit, and a
  turn moves every note's.
- **NUDGE (Groove)** moves the notes 10 ticks a click and 1 with SHIFT. They move together through
  the pattern's ticks, across bar lines too, and stop where the earliest reaches the pattern's first
  tick or the latest its last. A click hops over every tick where a note would land on another note
  of its sound and pitch, counting only free ticks. NUDGE reads the ticks it moved the notes since
  the menu opened, so a nudge alone leaves POSITION "+0", and each turn counts from where the notes
  lay before the edit's first turn, as for POSITION.
- On ROLL a cell is one pitch, so this is how a single note of a chord is edited.
- It is the screen route for a note's values; a held step is the fast route.

### Note values

A note's values are plain data in the note store, not entries on Foundation's parameter list.
Without parameter locks nothing needs them there, and saving "ID = number" for every note would
waste memory. The NOTE strip and the cell's context menu borrow the parameter list's display formats
and click sizes.

### Pressure

**(owner's choice)** Notes record pressure as played (Workflow A), but in version 1 it is not
edited: nothing plays it until modulation exists, and a change that cannot be heard cannot be
judged. Pressure is therefore the one exception to "every parameter is reachable" until modulation
arrives. Step-entered notes have none.

Rejected: a PRESSURE amount that scales the curve, and a way to clear it. Both edit something
inaudible and would need a fifth item in the NOTE strip.

## Live recording

### REC

**(owner's choice)**

- **REC while playing** starts recording at once, and REC again stops recording while the music
  keeps playing: dropping in and out on the fly.
- **REC while stopped** arms recording: REC blinks and the header shows it. The next PLAY or SHIFT +
  PLAY starts playback and recording together, after the count-in if it is on.
- **REC while armed and stopped** disarms.
- **STOP** stops playback and recording, and disarms.
- **Overdub:** recorded notes are always added to what is there.
- **On every screen:** recording works wherever you are, into the current track. T1–T4 while
  recording switch the track recorded into. REC acts under MENU or PAGE too, and with a picker, a
  question or a context menu open, as PLAY and STOP do. SHIFT + REC does nothing and stays free.
- **On a muted track** recording works as usual: what you play sounds, and the recorded notes stay
  silent until the track is unmuted (Sound).
- **Across pattern switches:** recording carries on into the next pattern when it takes over.

Rejected: REC while stopped starting playback and recording at once. It saves a press, but there is
no way to arm and then start at a moment you choose, for example from the cursor's bar.

### Recorded notes

**(owner's choice)**

- **What is recorded:** a pad hit or a MIDI note that plays a sound while REC is on (or armed and
  counting in, see "Count-in"), into the current track and the pattern its time lands in. It is
  recorded with a picker, a question or a context menu open (Workflow A) and not under a held step.
  A hit from before REC turned on is not recorded, even when it is still held after. A hit recorded
  while counting in and let go before the first beat goes into the track at the first beat (see
  "Count-in").
- **Sound and pitch:** in PADS mode the pad's sound at its unchanged pitch; in KEYS mode the
  selected sound at each pitch of the key's chord (the key's pitch with CHORD Off).
- **Note repeat and the arpeggiator** record each repeat as an ordinary note at its grid position,
  LENGTH long (Groove).
- **Velocity** from the hit when VELOCITY is on, full when it is off.
- **Pressure** as played, and **length** as held: the note's end less its hit, both corrected for
  the output delay (Foundation), so the delay does not change it. A note is at least 1 tick long.
- **Quantize on,** the default: the start snaps to the nearest grid position of the current track's
  grid, counted from each bar's start, the next bar's start included, so a hit slightly early lands
  on the step it was aimed at, and a hit exactly halfway between two positions lands on the later
  one. The count-in's bar counts the same way. The length stays as played: the note moves, it does
  not stretch. The stored note is quantized for good.
- **Quantize off:** the start is kept exactly as played, corrected for the output delay
  (Foundation).
- **A hit just before the loop restarts,** whose nearest grid position is the pattern's start, snaps
  to the start of bar 1.
- **A hit at a switch** goes where its time, less the output delay and quantized, lands: a hit a
  little early for the new pattern lands on its first step, and one heard at the end of the old
  pattern but late in reaching the device goes into the old pattern **(owner's choice)**.
- **A note on the same sound, pitch and start** as an existing one replaces it, so overdub passes do
  not pile up doubled notes that sound like flams.
- **A note held across the loop point** keeps its full length and rings on into the start of the
  next pass, but is never longer than the pattern.
- **A note held across a pattern switch** belongs to the pattern it was pressed in. STOP, REC off or
  a jump (SHIFT + PLAY while playing) while a pad is held ends the note there, at that press
  corrected for the output delay; the later release adds nothing (Project model).
- **A note is dropped,** not stored, in three cases. Its sound has left the pool by its end. Its bar
  or place no longer fits the pattern after a length or signature change since the hit. The pass is
  full.
- **When memory runs out,** the pads keep sounding and nothing more is stored for the rest of the
  pass. The header shows "Full" in red; a press clears it as it clears any message, and each later
  hit while recording shows it again. REC turning on starts a pass that is not full (Project model).
- **Mono legato and glide** come from overlapping notes: playing legato, or lengths that reach the
  next note.
- **No accents** in part 1; velocity does the job.

Rejected: adding the new note next to the old one, and cutting notes where the loop restarts.

## Undo, erasing, clearing and copying

### Undo

**(owner's choice)**, as on the OP-XY and the electribe.

- **SHIFT + CANCEL** undoes the last action, and pressing it again redoes it, until the next action
  begins.
  - It acts at the press on every screen, since notes change from every screen: the steps, recording
    and PATTERN's Bars page. On SAMPLES it does not go up a folder.
  - With a picker or a question open it stays CANCEL there; under MENU or PAGE it is dropped, as
    every CANCEL is.
  - With the cell's context menu open or a step held it does nothing, since that action is still
    going: close the menu or let go of the step first. It does nothing in a list row's context menu
    either.
  - Its release does nothing, whichever of SHIFT and CANCEL goes up first.
- **One action** is every change to the notes from its first until nothing keeps it going. Recording
  keeps it going, and so do a held step, the cell's open context menu, a held erase, the removal it
  leaves waiting and the removal a length or signature change runs. A change made while none of
  these lasts is an action by itself. A hold is every strip turn and every pad that adds or removes
  under it, and a step tapped meanwhile. An action begins at its first change, so a pass that
  recorded nothing, or a hold that changed nothing, leaves the action before it undoable. Separate
  actions inside a pass would each replace the pass's undo, so a pass is one. The actions are:
  - a whole recording pass, from REC on to REC off, on any track and whether by pads, steps or the
    cell's context menu;
  - adding or removing notes, where a note put in with a step, or OK, right after a step, OK or
    CANCEL removed the notes at that same spot counts as one action with the removal, so one undo
    brings them back **(owner's choice, 2026-12-23)**. The spot is the same when both were made for
    the same sound, start and, on ROLL's cells, pitch, and no other change to the notes came
    between;
  - editing notes' values, all clicks while one NOTE strip or cell's context menu is shown counting
    as one;
  - an erase, until its notes have gone;
  - a paste;
  - a clear;
  - a pattern's paste, clear or delete;
  - a length or signature change.
- **Undoing while recording** **(owner's choice)** takes back everything the pass recorded so far,
  and REC stays on. What is played from then on is a new action: a second press at once puts the
  take back (redo), and once a new note goes in, a press takes back only the notes since the undo. A
  pad held over the undo goes in at its release as that new action. An undo or redo clears FULL, so
  the pass records again until a note finds no room.
- **Notes only.** A deleted pattern comes back at its number with an undo, the ones after it moving
  back down, and plays on if it was still playing out its pass **(owner's choice)**. Sounds,
  effects, the mix and projects are not covered: a value can be turned back by hand, and deleting a
  sound already asks first. Deleting a sound also empties undo and redo, since they could hold its
  notes (Project model).
- **An action too big to keep** for undo asks first instead, such as "Can't undo. Clear Kick on
  T1?". Too big means bigger than the undo budget (Project model). A recording pass cannot ask: if
  memory runs out during the pass, its undo is dropped first and the header shows UNDO LOST; if
  there is still no room, the pads keep sounding, nothing more is stored and the header shows FULL
  until the pass ends or an undo or redo clears it. Step entry and a paste that do not fit are
  refused with NOT ENOUGH MEMORY.
- **A length or signature change that cuts notes** asks in the same way. When its undo would be too
  big to keep, the question opens "Can't undo. Delete 24 notes?" and its OK changes without undo;
  otherwise it is "Delete 24 notes?" and its OK keeps the undo (Project model).
- More levels can grow from this later; one level is a history of length one.

Rejected: no undo, since autosave keeps every mistake; several levels in version 1, which cost more
memory and work.

### Erasing and clearing

**(owner's choice)**, like the EP-133's ERASE.

- **Hold CANCEL and a pad while playing:** that sound's notes on the current track are silenced as
  the music passes over them, for as long as both are held, and go when the erase ends. In KEYS mode
  CANCEL and a key erase the pitches of the key's chord of the selected sound (the key's own pitch
  with CHORD Off, Groove). The pad or key only points at the sound or pitch and is not played,
  selected or recorded. It works whether recording or not, and in the count-in, so a take can be
  fixed without stopping. A pad whose sound has no notes on the track starts no erase; in KEYS mode
  a key starts one whenever the selected sound has notes on the track, and it erases only the
  pitches of that key's chord.
  - **The sound goes silent at the hit:** the track starts none of that sound's notes, or of the
    pitches of that key's chord in KEYS mode, from then on. Notes already sounding ring out.
  - **A note leaves the screen as it goes silent (owner's choice).** STEP, ROLL and the step lights
    stop showing each note as the music reaches it, and the notes it has not reached yet stay. The
    notes go from the pattern when the erase ends or at a jump, and none of them comes back on the
    screen.
  - **An erase ends** when its pad or key is let go, or CANCEL. STOP ends every erase at its press,
    so the music plays the sound again, and a pad still held erases nothing more.
  - **A jump (SHIFT + PLAY while playing) carries a held erase on (owner's choice):** what was
    erased so far goes at the jump, the sound stays silent through it and erasing goes on from the
    bar it lands on until the pad or key is let go, as one action.
  - **What goes** is what went silent: that sound's notes on the track that were to start from the
    hit to the end of the erase, as places in the pattern. A hold across the loop point takes both
    ends of the pattern, one of a whole pass or more takes every note of the sound; one in the
    count-in takes none.
  - **Several pads at once** erase together, as on the EP-133, each taking only its own stretch. Two
    pads of one sound keep it silent until both are let go. At most 16 erase at once; a pad past
    that does nothing.
  - **An erase is one action** for undo, lasting while any erase is held or its notes wait to go.
    Erases that overlap are one action, and a pad erased after the last was let go begins another.
- **Hold CANCEL and a pad while stopped:** the question "Clear Kick on T1?" asks whether all of that
  sound's notes on the current track go. In KEYS mode it asks about the selected sound's notes at
  the pitches of the key's chord. A single note is named as before, "Clear Acid E4 on T1?", with its
  pitch named as ROLL's rows name it; a chord is named by its lowest note, "Clear Acid A3 chord on
  T1?" (Groove). The question counts the notes that go. Here too the pad only points and is not
  played, selected or recorded.
  - **The question opens at the hit and stays open after CANCEL goes up (owner's choice).** OK
    clears; a new tap of CANCEL keeps.
  - **A sound, or in KEYS mode a chord's pitches, with no notes there asks nothing,** and nothing
    happens (owner's choice).
- **Hold CANCEL and T1–T4:** the question "Clear T2?" asks whether that track's notes in the pattern
  go, playing or not. The track button is taken: the current track stays, as with SHIFT. A track
  with no notes asks nothing. It opens "Can't undo. Clear T2?" only when the notes are too big to
  keep for undo (the budget in Project model); few free blocks never make it so, since a track's
  clear takes an empty tree and needs none.
- **CLEAR on the PATTERN screen** empties a pattern, after a question.
- **Big deletions ask, small ones don't.** Removing notes or erasing while playing does not ask.
  Clearing a sound, a track or a pattern does, and so do length and signature changes that delete
  notes.

Rejected: SHIFT + pad for erasing. SHIFT means "the finer or other version", and CANCEL already
means "remove" on STEP and ROLL.

### Copying

**(owner's choice)**: a new COPY button. A copy takes notes and never a sound, as on the EP-133: one
sound's notes are played by the sound they are pasted onto, so a lead's part can become the bass's
and be changed there until the two groove together.

- **Tap COPY:** copies the selected sound's notes on the current track in the cursor's bar: every
  note that starts in it, at its full length **(owner's choice)**. In KEYS mode that is the selected
  sound with all its pitches. Like CANCEL's tap it acts when you let go, on the bar the cursor
  showed when COPY went down.
- **Hold COPY and press the arrows, on STEP or ROLL (owner's choice):** copies a region, every note
  that starts in it, when COPY is let go.
  - The region starts as the beat the cursor showed when COPY went down, as for the tap's bar, on
    the cursor's lane: the selected sound on STEP, the cursor's pitch of the selected sound on ROLL.
    A beat is what STEP's beat lines mark, a quarter in x/4 and an eighth in x/8.
  - Right adds the next beat and left takes the last one away; past the beat it started on, left
    grows it backwards and right takes those beats away again. The region can cross bar lines and
    stays inside the pattern.
  - Up and down do the same with lanes: neighbouring sounds on STEP, neighbouring pitches on ROLL.
  - **On STEP every lane the region covers counts (owner's choice),** whether or not its sound has a
    note in the region, except a copy lane and an empty pad's lane, which add no sound. A region
    over Kick, Snare and Hat copies three sounds though Snare has no note in it, and its paste
    replaces Snare's notes where it lands too. One such sound is one sound's notes, which a paste
    puts onto the selected sound; two or more are several sounds' notes, which keep their own
    sounds. On ROLL the region copies the selected sound's notes at the pitches it covers, one
    sound. A region with no note of its sounds in it, or on ROLL with no sound selected, says
    "Nothing to copy".
  - SHIFT changes nothing under COPY: with an arrow it still grows the region by a beat or a lane,
    not a page or 12 rows.
  - The cursor stays where it is, and the view scrolls to keep the region's growing end in view, as
    it follows the cursor **(my call)**. The region is outlined on the screen while it grows (Look).
    The arrows repeat while held, as always.
  - The region grows only on the screen it started on and shows only there; letting go of COPY
    copies it as it was, whatever screen shows.
- **Hold COPY and hit pads (owner's choice):** copies those sounds' notes on the current track
  across the whole pattern, when COPY is let go. A pad whose sound has no notes on the track adds
  nothing, and a pad hit twice counts once. In KEYS mode a key points at the selected sound, so it
  copies the selected sound's notes. The pads or keys only point and are not played, selected or
  recorded.
- **Hold COPY and T1–T4:** copies that track's notes across the whole pattern, every sound, at the
  press of the track button. The track button is taken: the current track stays, as with SHIFT.
- **Under COPY, the first of the arrows, the pads and T1–T4 decides (my call),** and the others are
  ignored until COPY is let go, as with CANCEL, COPY and a held step; only a later T1–T4 under a T
  copies its own track in place of the first's, as each copy replaces the last.
- **Whole patterns** are copied only on the PATTERN screen.
- **A sign after a copy (owner's choice):** the header says what was copied, in the accent until the
  next press: "Kick, bar 2 copied" after a tap (the bar counted from 1), "Kick, 6 beats copied" or
  "3 sounds, 6 beats copied" after a region, "Kick copied" or "3 sounds copied" after pads, and "T2
  copied" after a track **(my call for the wording)**. Copying nothing, from an empty bar or region,
  pads or a track with no notes, keeps what the clipboard holds and says "Nothing to copy".
- **SHIFT + COPY pastes** at its press on every screen, on the current track, so no paste needs
  three controls at once:
  - one sound's notes become the selected sound's, which is how a closed hi-hat part becomes an open
    one; with no sound selected the header says "No sound selected on T4" and nothing changes;
  - several sounds' notes and a track's keep their own sounds;
  - a pattern goes into the current pattern, after a question.

  **Pitches stay exactly as they were (owner's choice),** so a melody copied from a lead plays the
  same notes on the bass. With a picker, a question or a context menu open, or under MENU or PAGE,
  COPY does nothing (Workflow A), so nothing is pasted; with a step held it does nothing either, as
  SHIFT + CANCEL. With an empty clipboard the header says "Nothing to paste".

- **Where a paste lands:**
  - a tapped bar in the cursor's bar;
  - a region with its first beat on the cursor's beat; a region from ROLL keeps its pitches, so it
    lands on the rows it came from;
  - a whole pattern's copy, of pads or a track, from the first bar on. A copy from a longer pattern
    loses the bars past the current pattern's end; one from a shorter pattern fills only its own
    bars, and the bars after them keep their notes **(owner's choice)**;
  - a whole pattern, from a pattern's context menu or SHIFT + COPY, replaces the pattern with the
    copied length and notes; notes past a bar's end under the current signature are dropped.

  A note that would land outside the time the paste covers is dropped: past the cursor's bar, past
  the end of a shorter bar, past the copied bars or past the pattern's end. The notes that stay keep
  their lengths.

- **A paste replaces what lies under it (owner's choice),** and one undo takes it back: the notes of
  the pasted sounds that start in the time it covers go, and nothing else.
  - One sound's paste replaces the selected sound's notes; one of several sounds replaces those
    sounds' notes.
  - A track's paste replaces all the current track's notes in the bars it covers **(my call)**.
  - A region from ROLL replaces only the pitches it covers, so the other pitches in that time stay
    **(my call)**.

  **A paste never asks first (owner's choice),** except a whole pattern's, as above, and one whose
  undo would be too big to keep: that one asks "Can't undo. Paste on T1?", counting the notes it
  replaces (Project model). A paste with too little memory changes nothing and says "Not enough
  memory" in red; when the undo had to be let go to make room, it says "Not enough memory. Undo
  lost", and SHIFT + CANCEL then says "Nothing to undo" (Project model).

- **There is one clipboard.** It keeps the notes as they were when copied, whatever is edited
  afterwards, until the next copy replaces them. It keeps the last copy while you switch tracks or
  patterns, and it is not saved; deleting a sound whose notes it holds empties it (Project model).

Rejected:

- **COPY and PASTE on SHIFT + REC and SHIFT + STOP,** Elektron's pairing: what was copied depended
  on more combinations, and the labels would not say what the buttons do.
- **A double tap of COPY for a whole pattern,** as on the EP-133: the owner wants no double taps.
- **A tap copying the whole track's bar,** the first version built: each note kept its sound, so a
  lead's bar could not become the bass's. A region over several lanes copies several sounds instead.
- **Pasted notes keeping their distance from the sound's unchanged pitch,** the first version built:
  a melody moved onto a sample with another root note changed its notes. Moving the notes by octaves
  to suit the new sound was rejected too: pitches stay as they were.
- **Growing a region by steps or by bars:** steps are too fine and bars too coarse; a beat it is.
- **A short pattern's copy repeating to fill a longer pattern,** or emptying the bars after it: the
  bars it does not reach keep their notes.
- **A question before pasting over notes:** one undo takes a paste back.

## Switching patterns

**(owner's choice)**

- **SHIFT + step n** switches to pattern n, for patterns 1 to 16. While SHIFT is held, the step
  buttons light to show which patterns have notes, which one is playing and which is queued.
- **When it happens:** at once when stopped; while playing, at the end of the playing pattern, with
  the header showing the queued pattern.
- **STOP while a pattern waits** makes it current at once, as a switch while stopped does; the next
  PLAY starts it **(owner's choice)**.
- **The steps under SHIFT while playing:** SHIFT + step acts at the step's press, as MENU + step
  does. The waiting pattern's step does nothing, the playing pattern's drops the waiting one and any
  other replaces it. During the count-in a switch waits for the pattern's start, so the new pattern
  is the one that starts after the clicks **(my call)**.
- **The end moves with the length:** a length change of the playing pattern, or a signature change,
  moves a waiting switch to where the pattern now ends; SHIFT + PLAY keeps the waiting pattern,
  which then waits for the end counted from the jump **(my call)**.
- **A held step or the cell's open context menu keeps its pattern:** while one is held or open when
  the switch takes over, the screen and their edits stay on the pattern they were opened on; once
  the last step is let go and the menu closed, the screen moves to the new pattern **(my call, as a
  step acts on what it showed and the menu's view stays on its bar)**.
- **An erase held across a switch** goes on in the new pattern, as through a jump: what it erased is
  removed from the pattern that played **(my call)**.
- **The last moment before a switch,** about 21 ms, when the switch is already on its way to the
  sound: SHIFT + step and SHIFT + PLAY do nothing; a length or signature change or an undo changes
  the pattern but is heard only after the switch; note edits of the playing or the waiting pattern
  go with the switch instead of on their own **(owner's choice, 2026-12-09)**.
- **A tempo change in that moment,** or one that would bring the switch into it, takes hold at the
  switch, at most about 21 ms late and a little more for a big jump **(owner's choice,
  2026-12-09)**.
- **A hit that lands on the waiting pattern's first step** stays there even when SHIFT + step drops
  or replaces the wait while the pad is still held **(owner's choice, 2026-12-09)**.
- **A CANCEL or COPY tap across a switch** acts on the pattern shown when it went down; COPY held
  with pads across a switch copies from the pattern current when it is let go **(owner's choice,
  2026-12-09)**.
- **A pattern that has never been changed** takes the length of the pattern you came from, so a
  variation lines up with the original.
- **Patterns from 17 on** are reached on the PATTERN screen.

Rejected:

- **A PATTERN button held with a step:** clearer to label, but another button where a free
  combination does the job.
- **Switching at the next bar line:** quicker in long patterns, but a pattern could then start in
  its middle.

## The PATTERN screen

MENU + 9. Its pages, picked with PAGE + step as on every screen:

| PAGE + step | Page     | Main area and strip                                                                                                                          |
| ----------- | -------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| 1           | TIMING   | TEMPO, GRID, SWING and QUANTIZE, all four on the encoders; holding TEMPO shows this strip from any screen                                    |
| 2           | BARS     | LENGTH and SIGNATURE, both pickers, on encoders 1 and 2; encoders 3 and 4 hold nothing                                                       |
| 3           | PATTERNS | The pattern list; the encoders hold nothing and the strip is empty; SWITCH, COPY, PASTE, CLEAR and DELETE are in a pattern's context menu    |
| 4           | REPEAT   | REPEAT, a switch OK flips; GRID, MODE, RANGE and LENGTH on encoders 1 to 4; then Keep, which no encoder holds (Groove's "The REPEAT button") |
| 5           | KEYS     | KEY, SCALE, CHORD and OCTAVE on encoders 1 to 4, then the shape, which no encoder holds (Groove's "Where key, scale and chord are set")      |

- **The list** starts with NEW, as PROJECT's does, then every pattern. Empty patterns are marked,
  and so are the one playing, the one waiting and, while stopped, the current one (Look).
- **OK on NEW** adds an empty 1-bar pattern, never changed, at the end and switches to it, with the
  usual timing. With 999 patterns it changes nothing and says "999 patterns at most" in red, and so
  it does with fewer when no place is left, as the device keeps a deleted pattern that an undo can
  bring back **(my call)**. NEW, SHIFT + step, SWITCH and OK on DELETE's question do nothing in the
  last moment, about 21 ms, before a waiting pattern takes over, when its switch can no longer
  change **(my call)**.
- **OK or SHIFT + OK on a pattern** opens its context menu:
  - **SWITCH** switches to it, with the usual timing.
  - **COPY** puts the whole pattern into the clipboard.
  - **PASTE** replaces it with the clipboard's pattern, after a question if it has notes: "Paste on
    pattern 3?", counting the notes it replaces, over "OK pastes, Cancel keeps", or "Can't undo.
    Paste on pattern 3?" when they are over the undo budget. With no pattern copied the header says
    "Nothing to paste".
  - **CLEAR** empties it, after a question if it has notes: "Clear pattern 3?", counting its notes,
    over "OK clears, Cancel keeps", or "Can't undo. Clear pattern 3?" when they are over the undo
    budget. A pattern with no notes asks nothing and nothing happens.
  - **DELETE** removes it, after a question, and the ones after it move up a number; while fewer
    than 16 are left an empty pattern is added at the end, so SHIFT + step always finds 16. Every
    pattern can be deleted, as the list can do everything and the step buttons are only shortcuts
    **(owner's choice)**. The question is always asked: "Delete pattern 17?", counting its notes
    (left out when it has none), over "OK deletes, Cancel keeps", or "Can't undo. Delete pattern
    17?" when its notes are over the undo budget. Deleting the playing pattern lets it play to its
    end, then the pattern that took its number plays, unless another pattern already waits, which
    then plays, as after a switch; notes recorded into it meanwhile go with it. Deleting the waiting
    pattern cancels its switch; while stopped, the pattern now at the current one's number becomes
    current **(owner's choice)**. A deleted pattern that played out keeps its notes in memory until
    the next switch or PLAY, as a late hit can still land in it **(my call)**. While a deleted
    pattern plays out, deleting the pattern that waits to take over from it lets the pattern now at
    that one's number wait instead; an undo that brings the deleted pattern back drops that switch
    and the deleted pattern plays on **(my call)**. The number shown is a pattern's position; each
    pattern also carries an internal number that never changes and is never reused (Project model).
- **LENGTH** belongs to the current pattern, GRID and SWING to the current track (Groove); TEMPO,
  SIGNATURE and QUANTIZE to the project **(my call for QUANTIZE)**. Screens are grouped by use, not
  by where a value is saved, as on MIX.

## Controls and bindings

### Controls

A new **COPY** button **(owner's choice)** makes 22 function buttons, since there is no STEP button
(Look). Where it sits is the Look spec's job.

### When a button acts

**(owner's choice)**

- **A button that also does something when held acts when you let go,** and only if the press was
  short and no other control was used while it was held: the step buttons, CANCEL, COPY, TEMPO and
  PADS/KEYS. A long press on its own does nothing **(my call, extending the short-press rule the
  owner chose for lit steps and TEMPO to every such button)**.
- **Every other button acts when pressed:** PLAY, STOP, REC, T1–T4, the arrows, − and +, OK, ROLL
  and the encoder presses. Starting, stopping, dropping into recording and muting must land on the
  beat, and the arrows and − and + repeat while held.
- **Pads** always play the moment they are hit, with two exceptions **(owner's choice)**. Under a
  held step a pad or key sounds, so you hear what you add, but it does not select or move the cursor
  and is not recorded. Under CANCEL or COPY it only points at the sound or pitch and makes no sound.
  - **Of CANCEL, COPY and a held step, the one pressed first decides what a pad does (owner's
    choice).** The others are ignored until all are let go. A CANCEL or COPY used with SHIFT, or
    under MENU or PAGE, is taken by that and does not count.
  - **A step pressed while CANCEL or COPY decides does nothing (owner's choice),** and does not act
    when it is let go either: no tap, no hold and no NOTE strip. Under MENU or PAGE it still shows
    its screen or page.
  - **Under COPY an arrow grows the region to copy** on STEP and ROLL and does nothing elsewhere,
    where it decides nothing either; it never moves the cursor. Letting go of COPY after the arrows
    grew a region stops every held arrow, which acts again only after a new press **(owner's
    choice)**. Of the arrows, the pads and T1–T4, the first used under COPY decides, and the others
    are ignored until COPY is let go, except that a later T1–T4 under a T copies its own track in
    place of the first's **(my call)**.
  - **With a picker, a question or a context menu open,** CANCEL and COPY belong to what is open, so
    a pad does not point: it sounds, is recorded and does not select, as it does there (Workflow A).
- Acting on release also makes holding work cleanly: holding an empty step and hitting pads or keys
  adds exactly what was hit, without the selected sound first.
- **How long a press must last to count as a hold, the delay before a held arrow starts to repeat
  and how fast it then repeats** are one fixed value each, kept as named constants counted in
  samples of the audio clock, which stamps every press and release (Foundation) **(owner's
  choice)**: `HOLD` is 14,400 samples (300 ms), `REPEAT_DELAY` 19,200 (400 ms) and `REPEAT_EVERY`
  2,400 (50 ms). They are tuned by hand during the build.
  - The arrows and − and + share them.
  - Each repeat reads SHIFT at its own moment.

Rejected: every button acting when you let go. Transport and mutes would come late by however long
the button is held, and holding could no longer repeat.

### Bindings

The starting bindings, written in code (Foundation) and expected to change. Workflow A's bindings
stay as they are except where "Changes to Workflow A" says otherwise.

| Control                   | Action                                                                                                                                                                                                                                                                             |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| T1–T4                     | Select the track; STEP and ROLL show it                                                                                                                                                                                                                                            |
| SHIFT + T1–T4             | Mute or unmute the track                                                                                                                                                                                                                                                           |
| COPY held + T1–T4         | Copy that track's notes across the pattern, every sound; the current track stays                                                                                                                                                                                                   |
| CANCEL held + T1–T4       | Clear that track's notes, after a question; the current track stays                                                                                                                                                                                                                |
| PADS/KEYS                 | Switch the current track's pad mode, when you let go                                                                                                                                                                                                                               |
| PADS/KEYS held + up, down | Octave up or down, in KEYS mode                                                                                                                                                                                                                                                    |
| ROLL                      | Show that screen                                                                                                                                                                                                                                                                   |
| MENU held + step n        | Show screen n; 9 is PATTERN                                                                                                                                                                                                                                                        |
| PAGE held + step n        | Show page n of the current screen                                                                                                                                                                                                                                                  |
| SHIFT + step n            | Switch to pattern n, 1 to 16                                                                                                                                                                                                                                                       |
| Step buttons              | The selected sound's sixteenths in the cursor's bar: a tap on an unlit step adds a note, a short tap on a lit step removes its notes, a hold shows the NOTE strip, a hold + pads or keys adds or removes that sound or chord                                                       |
| Held step + − or +        | Nudge its notes 10 ticks, 1 with SHIFT (Groove)                                                                                                                                                                                                                                    |
| Arrows                    | Move the cursor; on STEP and ROLL one grid step left or right, one lane or semitone up or down, and the view scrolls                                                                                                                                                               |
| SHIFT + left, right       | Jump the cursor a page; into another bar, that stops following                                                                                                                                                                                                                     |
| SHIFT + up, down          | Jump the cursor 12 rows                                                                                                                                                                                                                                                            |
| OK                        | Use the item under the cursor; on the Timing page's Tempo, tap the tempo; on STEP and ROLL, add a note on an empty cell or remove the notes of a cell that has some; on a list row, open its context menu                                                                          |
| SHIFT + OK                | Open the context menu of what the cursor is on; nothing while TEMPO is held **(my call)**                                                                                                                                                                                          |
| CANCEL                    | Back out; on STEP and ROLL, remove the cell's notes; a tap acts when you let go                                                                                                                                                                                                    |
| CANCEL held + pad, key    | While playing, silence that sound's or pitch's notes and remove them when the erase ends; while stopped, clear them, after a question; the pad or key only points, in KEYS mode at the selected sound at the chord's pitches                                                       |
| SHIFT + CANCEL            | Undo; again to redo; on every screen, but nothing with a context menu open or a step held                                                                                                                                                                                          |
| − and +                   | Change the value under the cursor; nothing on STEP and ROLL cells                                                                                                                                                                                                                  |
| Encoders 1–4              | The items they hold on the page, shown in the strip; while a step is held, the note's values; while TEMPO is held, TEMPO, GRID, SWING and QUANTIZE; in the cell's context menu, PITCH, VELOCITY, LENGTH and POSITION; nothing in a picker, a question or a list row's context menu |
| Encoder press             | OK on the item it holds; nothing while a step is held or in a context menu                                                                                                                                                                                                         |
| Volume encoder            | Output volume                                                                                                                                                                                                                                                                      |
| Pads                      | Play; in PADS mode also select and move the STEP cursor to the pad's lane; recorded while recording; under a held step only play and add or remove; under CANCEL or COPY only point                                                                                                |
| REC                       | While playing, start or stop recording; while stopped, arm or disarm                                                                                                                                                                                                               |
| PLAY                      | Start from the first bar; while playing, follow again                                                                                                                                                                                                                              |
| SHIFT + PLAY              | Start from the cursor's bar, or jump there while playing; acts in the cell's context menu, not in a list row's **(my call)**                                                                                                                                                       |
| STOP                      | Stop playing and recording; while stopped, silence everything                                                                                                                                                                                                                      |
| TEMPO                     | A tap turns the metronome on or off; held, the strip shows TEMPO, GRID, SWING and QUANTIZE; held, OK taps the tempo                                                                                                                                                                |
| COPY                      | A tap copies the selected sound's notes in the cursor's bar, when you let go                                                                                                                                                                                                       |
| COPY held + arrows        | On STEP and ROLL, grow the region to copy by a beat left or right and by a lane or a pitch up or down; letting go of COPY copies it                                                                                                                                                |
| COPY held + pads          | Copy those sounds' notes across the pattern when COPY is let go; the pads only point, in KEYS mode at the selected sound                                                                                                                                                           |
| SHIFT + COPY              | Paste at the cursor, one sound's notes onto the selected sound; nothing with a step held                                                                                                                                                                                           |

Still free: SHIFT + pad, SHIFT + encoder press, SHIFT + REC, SHIFT + STOP and SHIFT + TEMPO, and
screens 11 to 16.

### What the header gains

- the current pattern, and a queued one;
- the bar the step buttons show and the bar playing;
- recording armed or running;
- the metronome, when it is on;
- the messages UNDO LOST, FULL and NOT ENOUGH MEMORY, which reads "Not enough memory. Undo lost"
  when a refused paste let go of its undo first (Project model);
- the notices Undo and Redo after SHIFT + CANCEL, and Nothing to undo when there is nothing to take
  back (Look);
- the notices Kick, bar 2 copied, Kick, 6 beats copied, 3 sounds copied and T2 copied after a copy,
  Nothing to copy when there is nothing to copy, Nothing to paste when the clipboard is empty and No
  sound selected when a sound's notes have no sound to go onto (Look).

## Testing

On top of Foundation's and Workflow A's testing:

- **Ordinary tests** for every action and rule:
  - placing step-entered notes on the grid;
  - pages of long bars;
  - signature and length changes keeping each note's bar and place, deleting what no longer fits,
    and their questions;
  - taps and holds for every kind of button, timed by the core;
  - cursor moves, scrolling by a beat or a row, stopping at the ends, the SHIFT jumps;
  - ROLL's rows covering every pitch from C−1 to G9;
  - following and when it stops;
  - PLAY while playing leaving the music untouched and following again;
  - step entry in PADS and KEYS mode, and adding sounds or pitches by holding a step;
  - pads under a held step, CANCEL and COPY, and which of two holds decides: what sounds, selects,
    moves the cursor and is recorded;
  - the NOTE strip and the context menus, and several notes changing together;
  - recording: snapping to the nearest position, the snap to bar 1, replacing notes in the same
    place, notes held across the loop point, overdub, arming and the count-in;
  - during the count-in: REC dropping recording while the pattern still starts on time, STOP leaving
    nothing recorded, and an early first hit landing on the first step with quantize on;
  - metronome clicks and accents in x/4 and x/8;
  - undo and redo of every kind of action, and the question for an action too big to keep;
  - erasing while playing, and clearing with its questions;
  - copy and paste of bars, regions, pads' notes, tracks and patterns: growing a region, where a
    paste lands, the sound it takes, what it replaces and what it drops;
  - pattern switches at the end of the pattern, the queued state and the length a fresh pattern
    takes;
  - the pattern list's actions, and pattern numbers after DELETE.
- **Drift scenes** that drive the panel only:
  - a beat entered by steps on the factory project's empty T4;
  - a take played in with quantize on, and one with it off;
  - overdub passes and an erase;
  - tempo changes while the delay rings;
  - a signature change;
  - switching patterns while recording;
  - copy and paste, undo and redo;
  - the metronome and the count-in.
- **The screen gallery** shows, in fixed states:
  - STEP and ROLL in 4/4, 3/4, 7/8 and 5/4 with its short page;
  - extra lanes and copy lanes, chords, notes off the grid, long notes;
  - a region being copied on STEP and on ROLL;
  - a following and a stopped view;
  - the NOTE strip, the context menus and the timing strip;
  - the PATTERN screen's pages and pickers and the questions;
  - the step buttons showing patterns while SHIFT is held.

## Changes to the part 1 overview

Applied to the overview together with this spec:

- The Workflow B part of the decision register points to this spec and sums it up; its open
  questions are answered here.
- The non-goal of editing notes in the piano roll is gone; the features this spec puts after the
  first version join the non-goals.
- The Workflow A part notes the octave's new binding and that the strip is never a cursor target.
- The Project model part gains: up to 999 patterns with 1 to 16 always there, the signature read per
  pattern, notes as plain data, one level of undo, and the new device settings (the metronome, its
  level and the count-in).
- The Look part gains the COPY button.
- Milestones 3 to 5 follow this spec **(my call)**.
- The glossary gains bar, grid, cell, NOTE strip, context menu, clipboard and following; pattern,
  project, screen and strip are updated.

## Changes to Workflow A

Applied to Workflow A in the consistency pass of 2026-11-10. Where a decision of that pass differs
from a bullet below, the target spec's current text holds.

- **The strip is never a cursor target (owner's choice).** Every item lives in a main area, and the
  strip shows the items the encoders hold, up to four, and nothing else.
  - FX CHAIN's TYPE and MOVE become main-area items rather than the strip's; encoders 1 and 2 hold
    them.
  - SOUND's and MIX's main areas show their page's items; the strip repeats the ones the encoders
    hold.
  - POOL's and PROJECT's strips are empty: a list holds nothing for the encoders, and their actions
    are in their context menus.
  - Every strip has a screen route: a screen's own page in its main area, the sound page under STEP
    and ROLL on SOUND, the timing strip on PATTERN's TIMING page, and the NOTE strip in the cell's
    context menu.
- **A third kind of second level,** the context menu, joins the picker and the question.
- **The octave moves** from SHIFT + up or down to PADS/KEYS held with up or down **(owner's
  choice)**. SHIFT + up or down now jumps the cursor 12 rows on STEP and ROLL.
- **Taps of buttons that also do something when held act when you let go:** CANCEL, COPY, TEMPO,
  PADS/KEYS and the step buttons.
- **CANCEL** also removes notes on STEP and ROLL cells, erases and clears when held with a pad, a
  key or a track button, and undoes with SHIFT.
- **A new COPY button,** making 23 function buttons; 22 since Look removed the STEP button.
- **A pad hit under a held step, CANCEL or COPY does not select,** so PADS mode's selection rule
  gains these exceptions.
- **The strip under STEP and ROLL** shows the selected sound's page except while a step is held (the
  NOTE strip) or TEMPO is held (the timing strip).
- **SETTINGS** gains METRONOME, METRONOME LEVEL and COUNT-IN, so VELOCITY is no longer its only
  setting.
- **Screen 9 is PATTERN.** Screens 10 to 16 stay free.
- **The SHIFT combinations Workflow A left free:** SHIFT + left or right jumps a page, SHIFT +
  CANCEL undoes and SHIFT + step switches patterns. SHIFT + pad and SHIFT + encoder press stay free;
  SHIFT + OK opens the context menu.
- **Copying bars, patterns and a pad's notes,** which Workflow A left to this spec, is the COPY
  button and the PATTERN screen.

## Assumptions about other specs

- **Foundation:**
  - a note's values are plain note data, not parameters;
  - quantizing while recording is permanent; no played offset is kept;
  - swing is applied at playback, each track's on its grid;
  - grids are whole numbers of ticks, counted from the start of each bar;
  - tempo changes stay jumps; no ramps are needed;
  - the abstract controls gain the COPY button;
  - the core times button presses and releases to tell taps from holds;
  - the metronome click and the count-in are part of the core's output, so the drift tests cover
    them;
  - device settings gain METRONOME, METRONOME LEVEL and COUNT-IN.

  These are applied to Foundation in the consistency pass.

- **Sound:**
  - the delay follows tempo changes at once, through its crossfade;
  - no accent marks in part 1;
  - mono legato and glide come from overlapping notes;
  - STOP while stopped needs a way to silence every voice and clear every effect's memory;
  - the metronome click is a small sound made by the core, mixed into the master after the master
    level and before the soft clipper like the sample preview.
- **Workflow A:** see "Changes to Workflow A".
- **Project model:**
  - stores up to 999 patterns, with 1 to 16 always present and cheap while empty, each with its
    notes, its length and whether it has ever been changed;
  - stores the tempo, the time signature and QUANTIZE with the project and GRID and SWING with each
    track, and reads the signature as "this pattern's signature";
  - stores notes as plain data (time and length in ticks, pitch, velocity, pressure curve and
    sound), and adds, replaces and removes notes while the pattern loops;
  - sizes one level of undo and tells the workflow when an action is too big to keep;
  - keeps the clipboard out of saved files;
  - decides whether each track's selected sound, pad mode and octave, each screen's page, the cursor
    and view, following and the current pattern are saved with the project;
  - later, hidden notes need a note's place stored as a bar and an offset.
- **Look:**
  - places COPY;
  - chooses the scale of STEP and ROLL (pixels per sixteenth, row heights) and draws them with every
    marking above, including the copy-lane mark and the lighter bar;
  - draws the NOTE strip, the context menu, the timing strip, the PATTERN screen's pages, the MENU
    tile for PATTERN and the header's additions;
  - lights the step buttons for patterns while SHIFT is held.

## Research sources

- **EP-133 K.O. II:** [modes](https://teenage.engineering/guides/ep-133/modes) (time signature);
  [play and record](https://teenage.engineering/guides/ep-133/play-and-record) (step entry, copy and
  paste, erase and undo); [functions](https://teenage.engineering/guides/ep-133/functions) (note
  interval, quantize, note repeat, timing correct);
  [buttons and combos](https://teenage.engineering/guides/ep-133/buttons-and-combos).
- **Other Teenage Engineering:**
  [OP-XY sequencer](https://teenage.engineering/guides/op-xy/sequencer) and
  [project](https://teenage.engineering/guides/op-xy/project);
  [OP-Z track](https://teenage.engineering/guides/op-z/track).
- **Elektron:**
  [Digitakt II manual](https://www.elektron.se/wp-content/uploads/2026/10/Digitakt-2-User-Manual_ENG_OS1.17_260930.pdf);
  [Digitone II manual](https://www.elektron.se/wp-content/uploads/2026/10/Digitone-2-User-Manual_ENG_OS1.12_261008.pdf);
  [steps per page](https://www.elektronauts.com/t/sequencers-please-add-steps-per-pages/51119?page=5)
  and
  [hidden trigs](https://www.elektronauts.com/t/automatic-doubling-pattern-length-when-pattern-steps-have-been-p/10497)
  (forum).
- **Deluge:**
  [guidebook](https://synthstrom-audible-deluge.s3.us-east-2.amazonaws.com/Deluge-Guidebook-4p1-OLED.pdf);
  [Sean Luke's review](https://people.cs.gmu.edu/~sean/projects/synth/deluge.html);
  [firmware](https://github.com/SynthstromAudible/DelugeFirmware).
- **Akai MPC:**
  [3.4 user guide](https://cdn.inmusicbrands.com/akai/MPC3-NI/MPC%20Standalone%20OS%20-%20User%20Guide%20-%20v3.4.pdf);
  [3.6 notes](https://cdn.inmusicbrands.com/Software/36/MPC%203.6%20Firmware%20Update.pdf);
  [3.9 notes](https://cdn.inmusicbrands.com/Software/15JM26PSBC/MPC%203.9%20Release%20Notes.pdf);
  [3.10 user guide](https://cdn.inmusicbrands.com/Software/M310PCFIN26OCT/MPC%20Software%20-%20User%20Guide%20-%20v3.10.pdf).
- **Ableton:** [Push 3 manual](https://www.ableton.com/en/push/manual/);
  [Move manual](https://www.ableton.com/en/move/manual/);
  [Move release notes](https://www.ableton.com/en/release-notes/move-1/);
  [Live clip view](https://www.ableton.com/en/live-manual/12/clip-view/).
- **Native Instruments:**
  [Maschine patterns and clips](https://docs.native-instruments.com/online-guides/maschine-mk3-manual/en/working-with-patterns-and-clips).
- **Novation:**
  [Circuit Tracks guide](https://fael-downloads-prod.focusrite.com/customer/prod/downloads/Circuit%20Tracks%20User%20Guide%20Version%202%20-%20EN.pdf);
  [Circuit Rhythm guide](https://fael-downloads-prod.focusrite.com/customer/prod/s3fs-public/downloads/Circuit%20Rhythm%20User%20Guide%20v1.0%20English%20-%20EN.pdf).
- **Roland:**
  [MC-707 reference](https://static.roland.com/assets/media/pdf/MC-707_Reference_eng02_W.pdf);
  [TR-8S reference](https://static.roland.com/assets/media/pdf/TR-8S_Reference_eng05_W.pdf).
- **Squarp:** [Hapax step mode](https://squarp.net/hapax/manual/modestep/) and
  [project mode](https://squarp.net/hapax/manual/modeproject/);
  [Pyramid track mode](https://squarp.net/legacy/pyramid/manual/trackmode/).
- **Polyend:**
  [Tracker+ manual](https://polyend-website.fra1.digitaloceanspaces.com/wp-content/uploads/2024/05/29122414/Polyend-TrackerPlus-Manual-1v2v0a.pdf);
  [Play+ manual](https://polyend-website.fra1.digitaloceanspaces.com/wp-content/uploads/2023/11/14185311/Polyend-Play-Manual-1v3.0.pdf).
- **Korg:**
  [electribe 2 guide](https://cdn.korg.com/us/support/download/files/b77b1482084a8677d7f5ba24efc6cd5e.pdf).
- **Dirtywave:**
  [M8 operation manual](https://cdn.shopify.com/s/files/1/0455/0485/6229/files/m8_operation_manual_v20260421.pdf).
- **DAWs:**
  [Logic global changes](https://support.apple.com/guide/logicpro/global-changes-overview-lgcp4eac0ab9/mac);
  [FL Studio piano roll](https://www.image-line.com/fl-studio-learning/fl-studio-online-manual/html/pianoroll.htm);
  [Reaper user guide](https://www.reaper.fm/userguide/ReaperUserGuide784c.pdf);
  [Bitwig user guide](https://www.bitwig.com/userguide/latest/arranger_clips_and_the_browser_panel/).
