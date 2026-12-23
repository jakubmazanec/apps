# Groovebox part 1 – Project model and saving

Status: design, approved by the owner. The fifth of six subpart specs of part 1; see
[the part 1 overview](./2026-10-26-groovebox-core-browser-design.md) for the intent, the goals and
the decision register, [Foundation](./2026-11-02-groovebox-foundation-design.md) for the ground
rules, [Sound](./2026-11-03-groovebox-sound-design.md) for the engines and sample import,
[Workflow A](./2026-11-03-groovebox-workflow-a-design.md) for sounds, pads and projects as they are
used, and [Workflow B](./2026-11-05-groovebox-workflow-b-design.md) for patterns, notes, recording
and undo.

**Nothing here is final.** The data model follows how the device is used, and that is what part 1
exists to find out. This spec records the starting point. Format changes in part 1 are clean breaks:
old projects are not migrated (see "The files and their format").

Every section of this spec was presented to the owner and approved. Points where the owner chose
between options are marked **(owner's choice)**. Details settled while writing the spec, which the
owner has not confirmed, are marked **(my call)**. The note store and the file format were each
reviewed by an independent researcher before approval; what they changed is folded in.

## What the Project model decides

What a project is made of and how its parts refer to each other; what happens to the pads and notes
of a deleted sound; what a project remembers when it is opened again; what happens when a sample
file is missing; where samples and projects live and how they move; the note store, which part of
the core writes to it and how edits reach the part that plays; pressure curves; how undo and the
clipboard are kept and what happens when note memory runs out; the files, their format and how they
are saved safely; and how projects and the library behave in use.

It does not decide how any of it is drawn (Look), nor the companion's transfer and backup (part 2).
"Changes to Workflow A", "Changes to Workflow B", "Changes to Foundation" and "Changes to Sound"
list what this spec alters in the earlier specs; "Assumptions about other specs" lists what it
expects from the rest.

## Two memories

Every device of this kind has two memories, and this spec always names them:

- **Storage** keeps files when the power is off: the library's copy (the library itself lives in
  RAM), the projects, the settings. Big and slow. In the browser it is the browser's private storage
  for the site.
- **RAM** is what the sound engine reads while playing. Fast, empty at power-on and filled with the
  library at start-up. In the browser it is the program's memory.

Foundation decided that the whole library lives in RAM, as on the EP-133 **(owner's choice)**.
Storage keeps the library's copy for power-off, beside the projects and the settings. At start-up
the core loads the entire library into RAM, then opens the last project; from then on every sample
is there, so opening a project loads nothing and picking a sample never loads. The library can never
be bigger than the sample RAM, a budget-profile number, provisionally 64 MB for the whole device;
import refuses a file that does not fit, and that is the only "no room". Sample RAM changes only
when the library changes, by an import or a delete on the SAMPLES screen, both explicit.

Rejected: **the per-project budget, the first design,** in which the library sat on storage, could
be far bigger than RAM, and opening a project copied the samples its sounds used into RAM within 64
MB per project. It needed a cost preview, a "no room" mark in the picker, a NO ROOM state for a
sound and rules for freeing and refilling RAM while a project ran. Replaced for one limit, one meter
and one place where it is met, as on the EP-133, and so that opening a project and picking a sample
are instant and cannot fail for room **(owner's choice)**.

## Decisions at a glance

| Topic                    | Decision                                                                                                                                                                                           |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Deleting a used sound    | After a question that counts its pads and notes, the sound, its notes and its pads all go (owner's choice)                                                                                         |
| What a project remembers | Where you were: current pattern, track and screen, each screen's page, the STEP and ROLL cursor and view (owner's choice)                                                                          |
| A missing sample         | The project opens; the sound keeps its settings, plays silence, is marked MISSING and is repaired from the sound (owner's choice)                                                                  |
| Storage                  | Internal, nothing removable, as on the EP-133: the copy of one sample library shared by all projects, the projects beside it (owner's choice)                                                      |
| Library in RAM           | The whole library is loaded into RAM at start-up and capped by the sample RAM, provisionally 64 MB; import is the only refusal; one library meter on POOL, SAMPLES and the picker (owner's choice) |
| Moving things            | Samples in by dropping files on the shell now, into storage and RAM at once; projects out, backup and restore are the companion's job in part 2 (owner's choice)                                   |
| Deleting samples         | A SAMPLES screen (MENU + 10) with DELETE after a question, like POOL and PROJECT; the one way sample RAM is freed (owner's choice)                                                                 |
| Note store               | The screen side owns the notes in copy-on-write blocks; the sound side plays published versions and switches at a recorded moment                                                                  |
| Note memory              | One pool of half-kilobyte blocks, provisionally 8 MB (about 500,000 notes); pattern length costs nothing                                                                                           |
| Undo                     | A kept-back version; an undo budget decides "too big"; a recording pass drops its undo first when memory runs out                                                                                  |
| Clipboard                | Keeps hold of blocks, never copies; never taken away when memory runs out; emptied when a sound whose notes it holds is deleted                                                                    |
| Files                    | One binary chunk format with a version number and a checksum per chunk; a project is a folder of small files                                                                                       |
| Saving                   | All-or-nothing replace through the storage interface; pattern files first, then the project; a previous copy of the project and settings                                                           |
| Versions                 | One format version; a file of another version is OLD and can only be deleted; no migrations in part 1                                                                                              |
| Sample files             | WAV at 48 kHz and 16 bits with a private chunk: original name and a 128-bit fingerprint of the audio                                                                                               |
| Same name on import      | A dropped file whose name is taken in its folder replaces the old file, whatever its sound; no numbering (owner's choice)                                                                          |

## The project and its parts

**The project** holds, as the earlier specs decided: the pool of sounds; four tracks; the patterns;
the tempo, KEY and SCALE (Groove), time signature and QUANTIZE; the master level; and where you were
(see "What a project remembers"). A device holds at most `projects` (999) of them, a budget-profile
number **(owner's choice, 2026-12-05)**.

**A track** holds its 12 pads, its selected sound, pad mode and octave, its six effect slots (each a
type and its parameters), its level, its mute and its GRID, SWING, REPEAT, MODE, RANGE, LENGTH,
CHORD and own chord shape (Groove), saved in the track's pairs.

**A sound** has a number that is unique within the project and never reused while the project lives,
even after a delete **(my call)**, so a number in any file or on any screen only ever meant one
sound. It carries its automatic name, its engine, and its parameters as "ID = number" pairs,
addressed by layer and engine as Sound decided; they include its four random amounts (Groove). A
sample sound also carries which library file it plays: the file's path in the library. The
fingerprint of the file's audio (see "Sample files") joins it with the companion (see "Later, with
the companion"). A file replaced by a dropped file of the same name keeps being found by its path,
so the sound plays the new audio; the fingerprint, once it comes with the companion, will not make
it missing **(owner's choice)**.

**Pads, notes and the selected sound refer to sounds by number.** "Deleting a sound in use" means a
number that appears anywhere always points at a sound that exists, undo, redo and the clipboard
included; a file that breaks this rule (hand-edited or damaged) has the stray notes dropped on
opening, with a count shown.

**Patterns** are shown by position, 1, 2, 3 and so on, since Workflow B renumbers the ones after a
deleted pattern, and carry an internal number that never changes and is never reused, so a message
in flight or a file name is never confused by a renumbering. Each holds its length in bars, whether
it has ever been changed (set once a length other than its own was chosen or a note added; CLEAR and
undo keep it), its note count and the notes of the four tracks. A project lists at most `patterns`
(999) of them, a budget-profile number **(owner's choice)**, held in working memory.

**A note:** its bar, its place in the bar in ticks, its length in ticks, its pitch (0 to 127, MIDI's
range, with KEYS mode's C0 to B8 inside it; C4 is 60), its velocity (0 to 127, what pads and MIDI
deliver **(my call)**), its sound's number, its pressure curve or none and its CONDITION, RATCHET
and SHAPE (Groove). A few spare bits are reserved for the features that come later (hidden notes),
so adding them changes no note's size: the place's bit 15, the curve's bits 14 and 15 and the top
bits of pitch and velocity are left. Storing bar and place rather than a tick from the pattern's
start is what Workflow B asks for hidden notes, and it means a signature change moves no note.

**Samples** belong to the library, never to a project. A project only points at them, and a copy of
a project points at the same files. The library is in RAM whichever project is open, so a project
has no sample cost of its own.

**Used.** A sample is used by a project when any sound of that project plays it. A sound is used
when it is on any pad of any track or played by any note of any pattern. This one definition serves
the DELETE question, REMOVE UNUSED and the count on POOL.

**Device settings** are not part of any project: output volume, VELOCITY, metronome on or off,
metronome level, count-in, and which project was open last.

## Deleting a sound in use

**(owner's choice)**

DELETE on a sound shows a question, "Delete Kick?", then a dim line that counts every pad on every
track and every note in every pattern that use it, such as "On 2 pads, 24 notes", then "OK deletes,
Cancel keeps". A part whose count is 0 is left out ("24 notes", "On 1 pad") and one note reads "1
note". A sound nothing uses has no count line, as the question on SAMPLES leaves out its count when
no sound uses the file: "Delete Syn 4?", then "OK deletes, Cancel keeps". OK removes all of it: the
pads go empty and the notes are gone from every pattern and track. The sound leaves the pool and its
number is never reused. A track that had selected it on no pad selects pad 1, its default, as every
remembered item does when its target is gone (see "What a project remembers"). Its voices fade
within one 32-sample chunk, as a deleted file's voices do. The project therefore never contains a
note whose sound does not exist, STEP never needs a lane for a sound that is gone, and nothing can
play silence by mistake. The sample file stays in the library for other projects, and the library
and the sample RAM stay as they are. Deleting a sound also empties the undo and redo versions, and
empties the clipboard when it holds any note of the sound, so neither an undo nor a paste can bring
back a note of a sound that is gone. REMOVE UNUSED removes every unused sound at once, a sound
selected on POOL that sits on no pad included, by the one definition of used (see "The project and
its parts"), and follows the same rule for the sounds it removes, which have no notes in any pattern
but may still have some in undo or the clipboard **(owner's choice)**. Undo does not cover it, and
undo and redo are emptied by it; the question is the safeguard, as Workflow B decided for sounds.

Of the nine devices researched, none refuses to delete an in-use sound; the MPC lists the tracks
that use a sample before asking, the Deluge guidebook says it "will not notify you", and all leave
the notes pointing at nothing, lit but silent. Deleting the notes with the sound is a stronger
promise than any of them makes.

Rejected: refusing while in use (clearing a sound's notes on three tracks first takes six steps),
and keeping the notes silent (a lit step that plays nothing looks like a bug, and the project would
hold notes pointing at nothing).

## What a project remembers

**(owner's choice)** The project remembers where you were, like the Deluge, whose song file saves
the open view, scroll, zoom, the open clip and each clip's keyboard mode and octave, and the OP-XY,
which promises "everything will still be there, exactly as you left it":

- the current pattern, by internal number;
- the current track;
- each track's selected pad, an empty one too, or the sound picked on POOL when it sits on none of
  the track's pads **(owner's choice, 2026-12-04)**, pad mode and octave;
- the current screen and each screen's page;
- the STEP and ROLL cursor (bar, its place in ticks from the bar's start and each screen's row) and
  view, whose left edge is also counted in ticks;
- the sample picker's folder.

Reopen a project, or restart the browser, and you see what you left: the same screen, bar and sound
under the encoders. A copied project carries it too. Never saved: playback (a project always opens
stopped and disarmed), the clipboard, the undo step, any held button and the cursor of each page,
which Workflow A keeps only until the project closes. Each remembered item names things by number
and falls back to its default when its target is gone. A new project has nothing remembered yet and
opens on the STEP screen with track 1 (T1) selected and pad 1 selected on every track. The factory
project, like a new one, has nothing remembered yet. A lost or damaged view file opens the project
as a new project opens, and nothing is said: no music was lost **(owner's choice)**.

Which project was open last is a device setting, so starting up opens it (Workflow A).

## A missing sample

**(owner's choice)** The project opens and plays. A sound whose file is gone keeps every setting and
plays silence: its note takes a voice that sounds nothing and ends. On opening, one line reports the
total, such as "2 samples missing"; on POOL the sound is marked MISSING with the file's name, and so
are its lane on STEP, its row in the sound picker and its name in the header, all in red (Look). On
POOL a long file name is shortened with "…" so that the label takes at most half the row. Its Sample
item shows the file's name; its waveform area shows only the middle line and the marks; and turning
Start, End, Loop start or Loop end does nothing until a file is chosen, since those points are
frames of a file. The repair is what Workflow A already has: the Sample item on the sound's engine
page opens the sample picker, and choosing a file fixes the sound everywhere it is used. A missing
sound keeps its file's path. A file listed under that path, ignoring case, by an import makes it
play again; a file replaced by a drop of its name keeps its sounds, which play the new audio (see
"The library"). There is no other way for a sound to lack its sample: the whole library is in RAM,
so a file that is in the library always plays. The one exception is a library bigger than the sample
RAM after a hardware change or a lowered budget; the files start-up could not load count as missing
until something is deleted (see "Starting up"). The sample picker lists them in red as "not loaded"
and never previews them, and choosing one makes the sound MISSING.

Every device researched that points at files (Deluge, Digitakt II, M8, OP-XY) opens the project and
plays silence; the Deluge keeps the broken reference and writes it back on save, and the M8 offers a
per-instrument browse. Rejected: stopping to ask for each missing file before opening, which no
device does, and saying nothing, which makes the silence look like a broken sound.

## Where things live and how they move

**(owner's choice)**, in the shape of the EP-133: everything is inside the device, nothing is
removable, the user never sees files.

- **Internal storage** holds the copy of the one sample library shared by every project, arranged in
  folders, with the projects and the device settings beside it. The library is played from RAM,
  where start-up loads all of it (see "Two memories").
- **Samples get in now, in part 1:** drop WAV files or folders onto the browser shell and they land
  in the library, converted on import as Sound decided, written to storage and placed in RAM at
  once. A file that does not fit the library's free space is refused with a message; the rest of the
  drop still imports. Later, recording adds samples on the device alone, straight into the library
  in RAM as on the EP-133, and the companion (part 2) moves samples to and from a computer, like the
  EP sample tool.
- **Projects out, backup and restore** over USB are the companion's job in part 2, like the EP
  sample tool's backup. The device itself never shows files to move.
- **The library is arranged in folders (owner's choice).** A dropped folder keeps its name and its
  subfolders; loose dropped files sit at the top level. Folders are listed first, then files, each A
  to Z ignoring case, with a run of digits compared by its value, so kick 2.wav comes before kick
  10.wav, and kick.wav comes before kick 2.wav; an accented letter sorts with its plain letter, so
  déšť.wav comes between clap.wav and hat-closed.wav; a new import lands in its place by name. The
  EP-133 has nothing to copy here: its guide shows only numbered slots, with no sorting by name.
  Inside a folder a dim line names the folder and the first row is "..": OK on it goes up, and so
  does CANCEL; at the top level both are left out. Writing a file makes the folders on its path, and
  deleting a file removes the folders it leaves empty, so a folder whose last file is deleted
  vanishes from the list and you land in the folder above, on the nearest row above where it was.
- **Deleting samples works like deleting everything else.** A SAMPLES screen (MENU + 10) lists the
  library the way the sample picker does: by folder, each file with its length and size, the
  highlighted file playing once from RAM through Sound's preview player exactly as in the picker,
  with the library meter: how full the library is, the same number as on POOL and in the picker. OK
  or SHIFT + OK on a file opens its context menu with DELETE; a question comes first, "Delete
  clap.wav?", then "2 sounds use it" or "1 sound uses it" when sounds of the open project play the
  file, then "OK deletes, Cancel keeps". Deleting frees the file's share of storage and of sample
  RAM; it is the one way sample RAM is freed. SAMPLES is a list, so the encoders hold nothing and
  the strip is empty, as on POOL and PROJECT; DELETE is reached only through the file's context
  menu. Sounds that used the file, in this or any other project, show as MISSING afterwards.
- **In the browser,** how the device's storage is imitated is an implementation choice inside
  Foundation's storage interface: the browser's private storage for the site, which the shell asks
  to keep permanently. Nothing else about the browser shows through, and no browser feature shapes
  any of this.

## The note store

The core has two halves (Foundation): the **sound side** (the audio part: makes audio, hard
deadline) and the **screen side** (the control part: controls, display, saving, soft deadline).
Notes are read by both: the sound side plays them, the screen side draws, edits, saves and undoes
them. An independent review compared three designs on concrete cases (one note during recording, a
10,000-note paste, a clear, a 1,000-bar pattern, autosave, undo, drawing, bit-identical replay,
memory); a second review attacked the chosen one. This is the result.

### One pool of equal blocks

All note data lives in one pool of fixed half-kilobyte blocks **(my call)**: blocks of notes, the
index blocks that order them, pressure-curve blocks and the clipboard's holdings. The pool's size is
a budget-profile number, provisionally **8 MB, about 500,000 notes** **(my call)**: 300 bars of all
four tracks playing twelve sounds on every sixteenth, with room over. It is read a few blocks at a
time, so on a device it can live in slow external RAM, like the samples. The budget profile states
it as `note_ram`, 8,000,000 bytes beside the sample RAM: 15,384 blocks of 512 bytes, each with 8
bytes of bookkeeping. Pattern length costs nothing: an empty pattern, even of 1,000 bars, uses no
block, and a bar number runs to 65,535 (about 36 hours at 120 BPM in 4/4).

### How notes are arranged

Each track of each pattern keeps its notes in a balanced tree of blocks, ordered by bar, then place
in the bar, then sound, then pitch. A note block holds about thirty notes; with 500,000 notes any
note is four block reads away. Sparse and dense bars pack alike, so "one hat per bar for 1,000 bars"
costs 4,000 notes, not 4,000 blocks. Everything the screen does (the lanes of STEP, the rows of
ROLL, the step buttons' bar, a tap on a step) reads one bar at a time. The order of notes is total
and identical in every build, so two notes at the same tick always trigger in the same order. Blocks
left less than a quarter full by deletions are merged when next copied.

### Who writes

The screen side is the only writer. The sound side holds, per track, which version it plays, and
never writes a note. Blocks are never changed in place once the sound side can see them: an edit
copies the blocks on the path to the note it touches (about 2.5 KB), changes the copies and
publishes a version: "track T of pattern P becomes this version from this moment". The sound side
switches at the first 32-sample chunk boundary at or after the moment, moves its cursor into the new
version and reports back; only after that report may the old blocks be reused. Undo, redo and the
clipboard simply keep hold of older versions, and unchanged blocks are shared between versions.
Reference counts are kept by the screen side alone.

Rejected: the sound side owning the notes and applying edits sent as messages (the Deluge's way,
which works there only because the Deluge has no separate audio thread; here the screen would draw,
save and snapshot while the sound side shuffled notes about, and undo would need a log kept on the
side with the hard deadline); and publishing a complete copy of the pattern after every edit (the
DAW approach: two full copies at all times, and recording into a long pattern slows with every
note).

### One version per edit, at its own moment

The moment is computed from the timestamp of the input that caused the edit, plus a fixed lead, a
budget-profile number measured in Foundation's spike: `edit_lead`, 1,024 samples (21 ms), since the
spike measured deliveries up to 512 samples late and one step of the screen side is added. A moment
is never earlier than the moment before it, so versions apply in the order they were made. Every
message is numbered; the sound side records the sample at which it applied each one, and these
records belong to the session log, so a replay applies every edit at the same sample as the live
session, late ones included. This is Foundation's own rule ("the delay used is recorded with the
input") applied to edits; without it, a late browser would make a live session differ from its
replay.

The screen side never decides anything about notes from what the sound side reports: which pattern
was playing when a pad was hit, which pass, which tempo anchor all come from its own transport
model, a pure function of the inputs. Reports drive only the reuse of memory: the sound side reports
one thing, that a message or a version was applied. The playhead, the lights and the header come
from the screen side's own sequencer, so every frame is a pure function of the inputs. That
sequencer takes an edit at once, while the sound side takes it at its moment, so a note added in the
21 ms just ahead of the music lights its pad on that pass without sounding, and one removed there
sounds with its pad dark **(owner's choice)**. Versions are not sent for a pattern the sound side
neither plays nor has queued; queueing a pattern sends its versions. The sound side switches all
four tracks at the switch's tick. The screen side then sends the new pattern's trees again as
versions of the playing pattern, and the old pattern's trees wait for their reports, which come only
once the sound side is past the switch. A waiting switch's tick lies a chunk past the latest
version's moment, so its trees are there before it. The version queue holds 64 versions,
`VERSION_QUEUE`. While it is full the screen side's step handles no event until there is room; the
sound side never waits. The sound side takes a message or a version only while its report has room,
so no report is ever lost; one it leaves is taken in a later chunk **(owner's choice)**.

In the browser, the sound side's per-batch wake-up paces the screen side, so "a step" means "all
inputs stamped before this batch", a pure function of the log.

### Recording

The screen side turns the pad's press and release timestamps into ticks with Foundation's formula
and the tempo anchor in effect at the hit, quantizes if QUANTIZE is on and inserts the note when the
pad is released, or at the first beat for a hit let go in the count-in, which STOP or REC before
then drops, giving back any curve block it holds. Each side keeps the meter that ended last, so a
hit within the output delay after a switch, a length or a signature change still finds the bar and
the pattern that played it. A note with the same track, sound, pitch, bar and place replaces the old
one, so two quantized hits in one cell within a pass become one. A hit that quantize snaps forward
has already sounded live; its version's moment is one sample after the snapped start's sample in its
pass, so the sequencer never plays it again in that pass, and nothing is stored or cleared on the
sound side. A note pressed in one pattern and released after a switch belongs to the pattern it was
pressed in; STOP, REC off or a jump while a pad is held ends the note there, at that press less the
output delay; the later release adds nothing; a note can never be longer than its pattern. A note is
dropped at its end, with no version made, in three cases. Its sound has left the pool. Its bar or
place no longer fits the pattern after a length or signature change since the hit. The pass is full.
A dropped note gives back the curve block it holds.

### Erasing while playing

From the hit of CANCEL + pad both sequencers, the sound side's and the screen side's own, start no
note of that sound on that track (of the pitches of the key's chord in KEYS mode), and notes already
sounding keep ringing. Up to 16 erases run at once, and the sound stays silent while any erase of it
runs. An erase ends at the release of its pad or key, or of CANCEL, which ends every erase. Its
removal is then one edit with a moment of its own, the release plus the edit lead and never earlier
than the moment before it, and both sequencers go on skipping the sound's notes until that moment.
STOP ends every erase at its press instead, and both sequencers drop every erase when they stop, so
no message is needed and a pad still held after it erases nothing more. A jump carries a held erase
on: what was erased so far goes at the jump, as a removal of what went silent up to its press, and
erasing goes on from the bar it lands on until let go, as one action. Both sequencers keep the erase
running through the jump, as it matches notes and not ticks, so no message is needed there either.

The removal takes exactly the notes that went silent: those of that sound (the pitches of the key's
chord) on the track that the sequencer would have started from the hit to the end of the erase,
taken as places in the pattern, split at the loop point if the end lies before the start. A hold of
a pass or more removes them all, and a hold in the count-in none. It runs as a length cut's does, in
rounds, one after another before any later event (see "Big edits"). Until it runs the trees are
unchanged, but STEP, ROLL and the step lights leave out each note from the moment the music's line
reaches it **(owner's choice)**: they skip what a running erase silenced so far and what a removal
that waits or runs will take, so no note comes back before its removal lands. A sound's clear leaves
the screen at once in the same way. Each removal takes only the notes of its own stretch, and a
sound stays silent until the last erase of it ends. An action lasts while an erase runs or a removal
waits.

### Big edits

A copy builds nothing: the clipboard holds a tree (see "Undo, the clipboard and running out of
memory"). A paste builds its new tree on the side and goes in whole or not at all:

- A track paste from a pattern at least as long starts from the clipboard's tree and shares every
  block of it, removing only the notes that no longer fit: bars past the pattern's length and places
  past a bar's end. From a shorter pattern it keeps the current track's bars after the copied ones:
  it removes the track's notes in the copied bars and inserts the clipboard's.
- Every other paste (a bar, a region, pads' notes) removes the notes it replaces, those of the
  pasted sounds (on ROLL, of the pitches it covers) that start in the time it lands on, and inserts
  the clipboard's notes that start in the copied time, taking the blocks its inserts need. Each
  comes with its place moved by as much as the landing time lies from the copied time and, for one
  sound's paste, with the selected sound's number; its pitch never changes. A note whose new place
  lies past the pattern's end is dropped.

It runs before any later event once no version waits for its report, so every free block can be
taken. An insert takes a block only while at least `RESERVE` are free, and a removal only while the
blocks it copies are free. If it falls short, the half-built tree is let go and nothing has changed;
the kept version then gives way when that frees blocks (see "Undo, the clipboard and running out of
memory"), and the paste tries again once the reports are in, and otherwise "Not enough memory" shows
in red, or "Not enough memory. Undo lost" when the kept version gave way for this paste. When it is
done the counts of notes follow and the track takes the tree as one version, its moment the press,
or the OK of its question, plus the edit lead. While playing, the pasted notes after that moment in
the bar playing sound in this pass and those before it from the next.

A clear of a track publishes an empty version. A clear of a sound removes its notes bar by bar, as a
signature change's removal does, so it never needs more blocks than are free.

**A length or signature change removes the notes it no longer fits at once.** Notes past a bar's new
end or past the pattern's new end are removed from the trees like any deleted notes, copying only
the blocks on the way to them, so a pattern over half the pool can still be changed. The kept
version holds the old trees as for any action, so its undo puts back the old length or signature and
the notes with it. While stopped, a new length or signature applies at once. While playing it takes
hold at the next bar line from the input's moment plus the edit lead, so the bar being played never
changes under the playhead, and a playhead past a new shorter length wraps to bar 1 at that bar line
**(my call)**. A change made while another still waits for its bar line takes that same bar line and
replaces it, so at most one waits; one that reaches the sound side after its bar line has passed
takes hold at once, from where the music is, and starts nothing that has started already.

Rejected: leaving the cut notes in the trees, hidden, until undo has moved on. Every reader on the
screen side (STEP, ROLL, the strip, the step lights, the counts) would have to skip them, and a
later lengthening would show them again.

Notes already sounding keep their own end, copied at the moment they start: versions decide only
when notes start.

The sound side starts no note of a sound it does not hold. So a version that still has the notes of
a deleted sound plays nothing in the chunks before the version that removes them takes over, and it
never panics.

## Pressure curves

- **One block per note, at most.** A note that has pressure points at its curve block; a note with
  none (every step-entered note, and any hit whose pressure never changed) stores nothing, so
  pressure costs nothing where it is not played.
- **A point is "ticks since the point before, value 0 to 127".** The first point is the first
  pressure that arrives after the hit, its ticks counted from the hit. A long pause holds its ticks
  at 65,535.
- **The block** says in its first byte that it is a curve block, 255, a kind no tree block has; the
  next two bytes count its points, which follow from byte 4, three bytes each: two for the ticks and
  one for the value. 169 points fit.
- **Recording keeps a point only when it says something new:** the value has moved by at least 2, or
  a 1/32 beat, 60 ticks, has passed since the last kept point **(my call)**. When the block fills,
  every second point is dropped (the second, the fourth and so on) and each adds its ticks to the
  point after it; the minimum spacing doubles, so a long expressive hold ends with a complete but
  coarser curve that keeps its first and last points and every tick. Both rules are whole-number
  arithmetic on timestamps and values, so they replay identically.
- **While a pad is held,** its points go into a block nobody else can see yet; the curve joins the
  note's version when the note goes in, at release or for a hit let go in the count-in at the first
  beat, and from then on the block is never changed. A note block holds the curve blocks of its
  notes the way an index block holds its children, so copies, undo and the clipboard share a curve
  like any other block, and it goes with the last note block that held it. MIDI channel aftertouch,
  one value for the whole keyboard (Workflow A), gives every held recorded note the same point.
- **A curve starts only while more than 256 blocks are free** (`RESERVE`), at the note's first
  pressure; with 256 or fewer the note is kept without its curve, never dropped for its curve's
  sake.
- **Later,** when modulation plays pressure, the sound side walks the points with the same
  tick-to-sample formula the sequencer uses; automation lanes can use this block kind with a lane
  header instead of a note.

In part 1 only a MIDI controller with aftertouch fills a curve; the mouse, the computer keyboard and
the on-screen pads have none.

## Undo, the clipboard and running out of memory

**Undo is a kept-back version.** Before an action's first change, the project's notes are kept: the
signature, the list of patterns and, of every pattern, its length and the four trees of its tracks,
each held by the kept version. Holding the list means an undo brings back a deleted pattern, at its
number and with its length and notes. There is one kept version at a time: the undo, or after an
undo the redo. SHIFT + CANCEL publishes the kept version and keeps the one it replaced, so a second
press puts back what the first took away, and the next action's first change lets go of it. One
level means one kept action. Keeping costs only the blocks the old and new versions do not share: a
few blocks for a note edit, about one block per bar recorded into for a recording pass, the replaced
bar's blocks for a bar paste, and everything removed for a clear or for a length or signature
change, which are the cases that can be big. Undoing a length or signature change puts back the old
length or signature and the old trees, and with them the notes it removed (see "Big edits"). A kept
tree let go of waits for the report of the latest version sent, since the sound side may read a tree
it has switched away from until then, and is free at once when every version is reported.

**An undo budget decides "too big".** Undo may hold at most a budget-profile number of blocks,
provisionally a quarter of the pool **(my call)**. Before a clear, a paste over notes or a length or
signature change, the screen side counts what its undo would hold; if that exceeds the budget it
asks, with "Can't undo." opening its line, and on OK runs without an undo entry. The count depends
only on the notes, so it is the same in every build. For a length or signature change that cuts
notes, and for a clear, which cuts the notes it takes, the count is at most the blocks its undo
would hold and its removal would copy: twice each block on the way to a cut note (a block left short
joins a neighbour) and each cut note's curve block, over every tree the change cuts. When it is over
the budget, or over the free blocks less `RESERVE`, the question reads "Can't undo. Delete 24
notes?" (for a clear, "Can't undo. Clear Kick on T1?") and its OK changes without undo, letting go
of the kept version. Otherwise it is "Delete 24 notes?" and its OK keeps the undo. A clear of a
whole track copies no block, since it publishes an empty version and its undo only keeps hold of the
old tree, so it asks "Can't undo. Clear T2?" over the budget alone, however few blocks are free.
Both are decided when the question opens, and Cancel changes nothing. A paste counts the notes it
replaces in the same way against the budget alone: when they are over it, it asks "Can't undo. Paste
on T1?", and otherwise it asks nothing and keeps its undo. A pattern's delete counts its four trees
against the budget as a clear does: it always asks, and opens its line with "Can't undo." when they
are over it. A recording pass, a held step and the cell's context menu cannot ask: such an action
stays undoable as long as it fits, and if memory runs out during it, its undo is dropped first and
the header shows UNDO LOST.

**The clipboard keeps hold, it does not copy.** COPY makes the clipboard hold the whole tree it
copies from and what was copied of it: a bar of one sound, a region (its beats and its sounds or
pitches), some sounds' notes across the pattern or the track (a whole pattern holds its four trees).
No block is copied, so copying costs nothing until the original is edited, and a paste gives the
notes as they were at the copy. One clipboard, replaced by the next copy, never saved.

**Counting memory.** Blocks wait after a release until the sound side reports the version that let
go of them. Decisions use what is free once the sound side has let go of superseded versions, even
if the report has not arrived yet, so they depend only on the inputs; the actual reuse of a block
waits for the report. No reserve is kept for versions in flight: while fewer than 256 blocks are
ready for reuse and some wait, the screen side's step handles no event until their reports arrive. A
tap on a step adds nothing while fewer than 256 blocks are free (`RESERVE`) and shows "Not enough
memory" in red; removals may use the reserve. Everything in the pool is one of: the live versions,
versions on their way to the sound side, the undo and redo versions, the clipboard, the autosave
snapshot and free blocks.

**When an action does not fit,** things give way in this order, a kept version only when giving it
up frees memory, that is when one of its tracks holds notes and they differ from the live ones: the
kept version of an action that has ended (the redo version after an undo), silently, since the
change replaces it anyway; then that of the action going on, with the question for a deliberate
action and UNDO LOST during recording, a held step or the cell's context menu; then the action is
refused: step entry and paste say NOT ENOUGH MEMORY, a paste being all or nothing and saying "Not
enough memory. Undo lost" when its undo went first; recording keeps the pad sounding but stores
nothing and shows FULL until the pass ends or an undo or redo clears it; a pressure curve that does
not fit is dropped before its note. The first step is silent; the lost undo and the refusals are
shown in the header. The action going on then lasts without undo, so a press of SHIFT + CANCEL after
it says "Nothing to undo". **The clipboard is never taken away** for memory; only deleting a sound
whose notes it holds empties it (see "Deleting a sound in use"). A length or signature change frees
memory only without undo; with it, the question makes sure it fits, and its removal makes the same
check as any change.

## The files and their format

### No migrations in part 1

**(owner's choice)** One build runs in one place and projects are experiments, so a format change is
a clean break: a file whose format version is not the current one is OLD, shown on the PROJECT list
and deletable, never opened. The library survives every change, since WAV files are WAV files and a
change to our private chunk is rewritten at the next import. Everything needed for two versions to
read the same files waits for part 2; see "Later, with the companion". What stays is what protects
today's work: a version number so new code never misreads an old file, checksums so damage is
detected, all-or-nothing saves so a crash never destroys the project being worked on, and a previous
copy of the small files.

### Layout of the internal storage

```
settings, settings.prev           the device settings and their previous good copy
samples/<folder>/<name>.wav       the library
projects/<n>/project              everything but the notes and the view
projects/<n>/project.prev         its previous good copy
projects/<n>/view                 where you were, saved lazily
projects/<n>/pattern-<k>          one file per pattern that has notes, named by internal number
projects/<n>/pattern-<k>.damaged  a pattern file that failed its check, kept for a later tool
tmp/                              half-written files, emptied at start-up
```

Project numbers are never reused: NEW and COPY take the next number, the larger of the settings'
next number and the highest folder plus 1 (Workflow A's "next number"), and the settings are saved
at once with the number after it. The number is written inside the project file too, and a copy
writes its own number there, not the one it was copied from. The project file holds the pool, the
pads, each track's effects, mix and GRID, tempo, KEY and SCALE, signature, QUANTIZE, the master
level and each pattern's record: internal number, position, length, "changed" and note count. Each
track's SWING, REPEAT, MODE, RANGE, LENGTH, CHORD and own chord shape are saved beside its GRID
(Groove). It is a few kilobytes; a pattern file is 16 bytes per note plus its curves. The PROJECT
screen is drawn from the folder names and the start of each project file; a name chunk is reserved
for typed names later.

### Saving

The core asks the platform to "replace file X with these parts, all or nothing". The browser does it
with the file system's open, write and close, which swaps a finished file in; a device does it with
a temp file and a rename on a file system that renames atomically and levels wear, a requirement for
part 3. A saved file may still be lost to a power cut before the browser flushes it; accepted in
part 1.

The project and settings files keep a previous good copy: just before a new file replaces the old
one, the old one is renamed to `.prev`, and if the replace fails the `.prev` is renamed back. Only
an old file known to be good, one that was read or written good, is renamed; after a restore, or
when there is no old file, the new file just replaces the old one and the good `.prev` stays.

Autosave runs 2 seconds after the last change and at least every 10 seconds while changes continue,
recording included **(my call)**: every save is of a consistent snapshot (a set of versions the
screen side keeps hold of while it writes), so a save mid-pass is simply an earlier consistent
state. Only files whose contents changed are written, pattern files first, then the project file,
then deletions, so the only mismatch a crash can leave is a pattern file newer than its project. The
view file waits 10 seconds and is also saved when you switch projects. Settings follow the same
rule, so the volume knob does not rewrite them per click. A change is any input the screen side
takes once the project is open: a press, a release, a turn, a pad, a MIDI note, MIDI pressure or a
drop; so is a change to a pattern's notes or a relinked sound that comes without an input, such as
the takes of a count-in going in at its end. Delays count samples of the audio clock, as the hold
and repeat times do. A file counts as changed when its bytes differ from those last read or written,
judged by a fingerprint of the whole file, so a press that changes nothing writes nothing; a CRC of
the whole file cannot be that check, as it does not see a change inside a chunk whose own CRC
follows it.

If storage is full, the old file is untouched and the screen says "Storage full. Not saved" in red;
any other failure of a save says "Not saved" in red. A save that fails ends there: what it did not
finish stays unsaved and the next change tries again, and a failed replace changes nothing, since
the old file comes back from `.prev` if it had been renamed. Importing a sample checks the free
space on storage and in the sample RAM first, and keeps a storage reserve of 9 MB, the note memory
(8 MB) plus 1 MB, so that a project with every note slot used can always be saved **(owner's
choice)**. An import that would reach into the reserve is refused with "kick.wav not imported:
storage full".

### Opening

The loader has a rule for everything it can meet, and every message below is red but the count of
missing samples, which is in the accent (Look):

- a settings file that fails its check is replaced by its `.prev` copy, with "Settings restored from
  last save"; when neither is good but one is there, the settings take their defaults, with
  "Settings can't be read"; when neither is there, or the file is OLD, they take their defaults and
  nothing is said;
- a project file that fails its check is replaced by its `.prev` copy, with "Restored from last
  save"; when both fail, both are gone or the file is OLD, the message is "Project 3 can't be
  opened" and, at start-up, a fresh factory project opens under the next number (see "Starting up";
  a failed OPEN keeps you in the project you had, see "Switching projects"), while the old folder
  stays untouched; a restored project and a fresh factory project are saved at once;
- a pattern file that fails its check is renamed `pattern-<k>.damaged`, kept for a later tool, and
  the pattern is empty, with "Pattern 3 damaged";
- a pattern whose record says it has notes but whose file is gone shows "Pattern 5 missing"; no
  record and no file is simply empty;
- notes whose sound is not in the pool are dropped with "4 notes of a missing sound dropped"; so are
  notes in a bar past the pattern's length or at a place past the bar's end under the signature,
  with "4 notes past a pattern's end dropped";
- a pattern is named by its position, from 1; its note count comes from the notes kept and its
  "changed" mark from its record;
- pattern files no record mentions are deleted;
- the view file names things by number and falls back to defaults for anything that is gone;
- a file with another format version is OLD: listed, deletable, not opened;
- a sound whose sample is in the library, found by its path ignoring case, is fitted to the file as
  a repaired sound is; otherwise it is MISSING (see "A missing sample"), and the header counts the
  missing paths, each once: "2 samples missing" or "1 sample missing"; nothing is loaded on opening,
  since the library is already in RAM.

When storage fails a request while opening (a missing file is not a failure), the opening stops: a
fresh factory project opens and "Storage can't be read. Not saved" in red takes the place of the
problems found so far. Nothing is saved until the next start, so every file stays as it was
**(owner's choice, 2026-12-05)**.

Several problems at once: one shows in the header; two or more show in one box, a line each, closed
with OK or CANCEL **(owner's choice)**.

### Chunks

A file is a header (a magic word, the format version, the chunk count) and chunks: a tag, a length,
the content padded to four bytes and a CRC-32 of its own, which covers the tag, the length and the
content. An unknown tag is skipped. A file of another version is OLD; a wrong magic word, a file too
short or a wrong CRC is damaged. A damaged chunk fails a project, settings or pattern file as a
whole; in the view file it takes its defaults, so a broken view chunk never empties a pattern. The
format is version 2 since Groove, so a project saved before it is OLD (owner's choice, 2026-12-19).

Records are fixed-size and little-endian: a note is 16 bytes, bar and place 16-bit (a place runs to
65,535 ticks; a 16/4 bar needs 30,720), length in a 32-bit word's low 21 bits, CONDITION, the hits
less 1 and SHAPE in its top 11; a note's curve points follow the note in its track's chunk, as the
reader needs them before it inserts the note; strings are capped at 255 bytes for paths and 64 for
names. Parameters are "ID = number" pairs nested in a chunk per sound and per effect slot, so every
pair's owner is unambiguous; list choices are saved by a permanent key, never by the label, which
stays free to change (a Foundation clarification). Notes are written in key order, so a file depends
on the notes alone and the drift tests can fingerprint it. A sound's fingerprint is not written in
part 1: only part 2's search for moved files reads it, and part 2 changes the format anyway (see
"Later, with the companion").

One binary format for everything **(my call)**; the test build, which has a standard library, gets a
dump tool that prints any file as text for inspection and diffing. A text format for the small files
was considered and declined: one reader in the core is simpler, and the dump tool gives the
readability.

### Sample files

WAV at 48 kHz and 16 bits, channels kept, as Sound decided, with the sampler chunk rescaled to the
new rate (loop ends inclusive, as the WAV rules say; loop types other than forward are read as
forward) and one private chunk of our own before the audio data: the original file name and a
fingerprint of the converted audio, BLAKE3 cut to 128 bits with the channel count in front **(my
call)**, computed once at import. A dropped file is never compared by it, since a taken name is
replaced (see "The library"). Names are trimmed and reduced on import to the letters the font draws,
digits, space, dash, underscore and dot, so they survive Windows, FAT and the browser alike. A name
loses its leading dots, so no name is hidden, and a folder name loses its trailing dots too, which
Windows drops **(owner's choice)**. A file name keeps ".wav" and is cut at a character boundary to
64 bytes, a folder name to 32; a name with nothing left before ".wav" becomes "sample.wav" and a
folder name with nothing left becomes "sample" **(owner's choice)**. A path has at most four folder
levels: deeper files go into the fourth, so a path fits in 255 bytes. Two names differing only in
case are the same name. The root note and loop points in the file are the defaults a new sound
takes; the sound's own values live in the project.

### Later, with the companion

In part 2 two builds will read the same files, and the format grows what part 1 leaves out, as the
independent review laid out: an "oldest version that can read it" number beside the writing version;
unknown chunks carried forward on save by the platform, which has the old file and can stream them
without a heap in the core; a "must not be lost" bit on chunks that makes an older reader open the
project read-only; migrations with one pre-migration copy per project; a library index; a sound's
fingerprint written into its chunk, which only the search for moved files by fingerprint reads;
chunk layouts that never change once shipped. The companion will read and write files by running the
same core, not a second parser, and part 2 decides how it and the device avoid writing the same
files at once; the format needs nothing for that beyond a sequence number in the file header, which
is reserved now.

## Projects and the library in use

**Starting up** empties `tmp/`, loads the whole library from storage into RAM, folder by folder,
then opens the project named in the settings. When none is named, as at the first start, the factory
project (Workflow A) opens as a new project under the next number, 1 on empty storage, and is saved
at once with the settings naming it, like any project. When the project named cannot be opened, a
fresh factory project opens the same way under the next number, and the broken project stays
untouched **(owner's choice)**. While the library loads the header says "Loading library"; the
project opens once it is done, so a project never meets a half-loaded library **(owner's choice)**.
A library bigger than the sample RAM, possible only after a hardware change or a lowered budget, is
loaded in the order SAMPLES lists it as far as it fits: the first file that does not fit and every
file after it stay on storage unloaded and are marked "not loaded" on SAMPLES, even a smaller one
that would fill the gap; one line says in red "Library too big. 3 files not loaded", and sounds that
use those files are MISSING until something is deleted and the device restarts **(owner's choice)**.
A file whose header is not this device's (damaged or foreign) is not loaded either, and neither is a
file that has our private chunk but is not 16-bit at 48 kHz **(owner's choice)**; when the RAM did
not run out, the line counts it as "1 file not loaded". Every file not loaded is listed in red as
"not loaded" and can be deleted. If storage fails while the library is listed, the project opens
with whatever has loaded and the header says in red "Library can't be read" instead of the count
**(owner's choice)**. The library is listed and loaded again at every start, which takes about 7
seconds for 300 files in the browser; that stays as it is in part 1 **(owner's choice)**.

**The list of projects** is read after the library, before the project named in the settings opens:
`projects/` is listed and the start of each one's project file is read, which marks the OLD ones. A
folder whose name is not a number above 0 is not listed, and a project whose file is damaged or
missing is listed plain, so that it can be deleted. Past 999 folders, which only a hand-made storage
can hold, the first 999 in the storage's order of names (by characters, so 1000 comes before 2) are
listed and the rest are not. When the listed folders raise the next number above the settings' own,
the settings are saved at once as the project opens, so a number found at start is never reused,
even if its folder is deleted before the next save.

**Opening a project** reads its project, view and pattern files and nothing else: every sample is
already in RAM, so every sound plays at once. A sample that is not in the library makes its sound
MISSING, and one line reports the total. A project always opens stopped and disarmed, on the screen,
page, bar and sound the view file names (OPEN shows PROJECT instead; see "Switching projects").

**Switching projects.** OPEN and NEW stop playback as STOP does, with recording turned off, and save
the open project, its view and the settings at once, then open the other. A failed save ends the
switch there with its message in red and you stay in the open project, as leaving would lose the
changes. Before the other project opens, undo, redo, the clipboard and COPY's region are emptied,
since they hold the old project's notes and sounds. OPEN shows PROJECT, with the opened project
marked "open", instead of the screen its view file names; the rest of its view (pattern, track,
sound, bar and pages) comes back from the view file, and the settings name it and are saved at once
**(owner's choice, 2026-12-05)**. A project that cannot be opened leaves you in the project you had,
on PROJECT, and the header says "Project 3 can't be opened" in red; the broken project stays on the
list, untouched, so that it can be deleted **(owner's choice, 2026-12-05)**. NEW makes an empty
project under the next number, in 4/4 at the default tempo, on STEP, listed and saved at once with
the settings naming it. With 999 projects listed, NEW and COPY make nothing and say "999 projects at
most" in red.

COPY writes the highlighted project's files under the next number: it lists the folder, checks that
the files plus the storage reserve fit in the free space, as an import does, then reads each file
and writes it anew. The copy points at the same sample files, so it costs kilobytes, and you stay
where you are, playing and editing. Copying the open project saves it first, so the copy holds what
you see, and a failed save ends the copy with its message. No save starts while a copy runs, and no
other action on PROJECT does anything until it ends. The files are copied in the order of the list,
so the pattern files come before `project`: a copy cut short has no project file, so it is listed,
cannot be opened and can be deleted. When the copy is done the header says "Copied to Project 7" in
the accent, the list gains it and the settings are saved at once. When a request fails, the header
says "Storage full. Not copied" for a full storage and otherwise "Not copied", in red, and the
half-made folder is deleted; the number stays used.

DELETE asks "Delete Project 3?", then "OK deletes, Cancel keeps"; OK removes the folder with
everything in it; the open project cannot be deleted (Workflow A). The row goes at the reply
whatever the storage answers, and a folder the storage kept comes back at the next start. Undo does
not cover it.

**The library.** A drop on the shell reaches the core as one message **(owner's choice)**. The
browser copies all of the drop's .wav files into `tmp/`, numbered in the order dropped, and then
sends one input, such as "3 files dropped". Only names ending in .wav count, in any case; the rest
are skipped and not mentioned. So are hidden files and folders: a name that starts with "." does not
count, and nothing inside a folder whose name starts with "." is taken **(owner's choice)**. A drop
that arrives during an import joins it, and the header counts the joined files ("Importing 5
files"). A drop that arrives while the library loads waits for the project; the import then starts
and its progress replaces the start-up message at once, without waiting for a press **(owner's
choice)**. The core takes the files in the dropped order and checks each one in this order
**(owner's choice)**: whether it can be read (a header and a format the device converts), whether
the library has room (the converted file fits the free sample RAM and the library stays within 4,096
files and 1,024 folders) and whether storage has room (the converted size fits the free space less
the 9 MB reserve). A file that fails a check is refused with the first reason that applies,
"kick.wav not imported: can't be read", "kick.wav not imported: library full" or "kick.wav not
imported: storage full", and does not stop the ones after it. Storage that fills up while a file is
being written gives "storage full" too, not "can't be read" **(owner's choice)**. Otherwise it
converts the file in pieces through the storage interface into `samples/`, in the folder it was
dropped with, places the converted audio in RAM and removes the original. A dropped file whose name
is already taken in its folder, ignoring case, replaces the old file, whatever its sound **(owner's
choice)**: nothing is compared and nothing is numbered, and the new file keeps its own spelling
**(my call)**, so KICK.wav dropped over kick.wav leaves KICK.wav. It passes the same three checks,
so a full library still refuses it with "kick.wav not imported: library full". The old file stays
until the new one is written whole, and the old file's sample is let go of as DELETE does it
(below). Two different files of one drop whose names end up the same after the device cleans names
(see "Sample files") are no exception: "Bass_C2.wav" and "Bass_C#2.wav" both become "Bass_C2.wav",
the later one replaces the earlier one like any file whose name is taken, and the result counts both
as imported **(owner's choice)**.

The library in RAM carries each file's length, channels and size, which the picker, POOL and the
SAMPLES screen show; file headers are read only at start-up. DELETE on the SAMPLES screen removes
the file from storage and from RAM: voices reading it fade out within one 32-sample chunk first, as
a taken voice does, and the preview player stops the same way; the file's RAM is reused, and the
meter drops, only after the sound side reports, the handshake the note store uses **(owner's
choice)**; sounds of the open project that use it turn MISSING when the delete ends, and other
projects find out when they are opened. A delete the storage refuses counts as done all the same:
the file leaves the library and the RAM but comes back at the next start-up **(owner's choice)**.
Deletes run one at a time: while one runs, OK or SHIFT + OK on a file opens nothing and moving onto
the file being deleted plays nothing, with no message **(owner's choice)**. If storage says the file
is already gone, the delete counts as done **(owner's choice)**. REMOVE UNUSED on POOL removes
sounds from the project and never touches a file or sample RAM.

**The library meter** is one number, how full the library is: the converted size of every file in
the library against the sample RAM, such as "41.2 of 64 MB", where a MB is 1,000,000 bytes and the
number shows one decimal **(owner's choice)**. POOL, the SAMPLES screen and the sample picker show
the same meter, and it moves only on import and delete. Nothing in a project changes it, so a
project has no sample cost of its own and nothing in a project can be refused for room.

## Testing

On top of the other specs' testing:

- **Ordinary tests:** the note store against a plain reference model fed random edit sequences; the
  block accounting checked after every action (every block reachable or free, counts exact); the
  queue and the handover under a model checker that permutes interleavings; every loader rule with a
  damaged, missing, orphan or old file; the save order and a simulated crash between any two writes;
  "too big" counting; the give-way order; the replace rule, the forward-snap rule, erase across the
  loop point, a switch mid-pass; name sanitising, a dropped file replacing its name and the order of
  names with numbers; the fingerprint against known vectors.
- **Drift scenes:** autosave during recording; a project closed and reopened with its view intact; a
  1,000-bar sparse pattern and a dense bar; a paste of thousands of notes while playing; a clear
  with and without undo; a hit just before a grid line with quantize on; a signature change while
  playing; a deleted sound with notes; a deleted sound with notes in undo and in the clipboard; a
  missing sample; an import refused by a full library; a dropped file replacing the file of its
  name; a start-up that loads the library and then opens a project; a library file deleted while a
  voice plays it. Saved files are fingerprinted like audio.
- **The screen gallery** shows the SAMPLES screen, the MISSING and OLD marks, the library meter, the
  delete questions, the notices and the header messages.

## Changes to the part 1 overview

Applied to the overview together with this spec:

- The Project model part of the decision register points to this spec; its open questions are
  answered here.
- The Look part gains the SAMPLES screen, the MISSING and OLD marks, the library meter, the header
  messages and a development meter for note memory.
- The non-goals gain migrations and files shared between versions, until part 2.
- The glossary gains storage, RAM, library, version, block, fingerprint and SAMPLES screen; sample
  memory becomes RAM.

## Changes to Workflow A

Applied to Workflow A in the consistency pass of 2026-11-10. Where a decision of that pass differs
from a bullet below, the target spec's current text holds.

- A **SAMPLES screen** at MENU + 10 lists the library by folder with each file's length and size and
  the library meter; the highlighted file plays once through the preview player, as in the picker;
  OK opens a context menu with DELETE, after a question that names the file and, when the open
  project uses it, counts its sounds; the strip is empty, as on POOL and PROJECT.
- **POOL's DELETE** question counts pads and notes ("DELETE KICK? ON 2 PADS, 24 NOTES") and removes
  them with the sound. "Used" has one definition (see "The project and its parts").
- **The MISSING mark** on POOL, on the STEP lane and in the header, with a one-line notice on
  opening. (NO ROOM existed in the first design and is gone with the per-project budget.)
- **The sample picker** lists lengths and sizes from the library in RAM and shows the library meter;
  it never refuses a file.
- **NEW and COPY** take the next project number; numbers are never reused.
- **The library lives in RAM:** POOL's meter is the library meter, REMOVE UNUSED tidies the pool and
  frees no RAM, and the spec says "library" and "RAM" where it said "sample memory" and "sample
  budget".

## Changes to Workflow B

Applied to Workflow B in the consistency pass of 2026-11-10. Where a decision of that pass differs
from a bullet below, the target spec's current text holds.

- The header messages UNDO LOST, FULL and NOT ENOUGH MEMORY, and the trigger of the "CAN'T UNDO"
  question: the undo budget.
- A new signature takes hold at the next bar line; a playhead past a shortened length wraps to bar 1
  at the next bar line.
- Two quantized hits in one cell within a pass become one note.
- A note pressed in one pattern and released after a switch belongs to the first; STOP or REC off
  while a pad is held ends the note.
- Patterns carry an internal number beside their position.
- Deleting a sound empties undo and redo, and the clipboard when it holds the sound's notes.

## Changes to Foundation

Applied to Foundation in the consistency pass of 2026-11-10. Where a decision of that pass differs
from a bullet below, the target spec's current text holds.

- **No removable card.** The device has internal storage; "storage card" becomes "the device's
  storage". The browser's storage stays the site's private storage with persistence requested.
- **The two memories** are called storage and RAM; "sample memory" becomes "sample RAM", the whole
  library lives in it, and the per-project budget becomes one library budget.
- **"Recorded notes" leaves the sound-to-screen traffic:** the screen side records from timestamps
  with Foundation's formula.
- **The storage interface** gains "replace file, all or nothing, in parts", a free-space check and
  header reads for listings.
- **The budget profile** gains the note pool (8 MB), the undo budget (a quarter of it), the edit
  lead and the version queue's size.
- **The session log** gains the sample at which each edit was applied, so late edits replay exactly.
- **In the browser,** the sound side's per-batch wake-up paces the screen side.
- **List choices** get permanent keys separate from their labels, held in the master list entry.

## Changes to Sound

Applied to Sound in the consistency pass of 2026-11-10. Where a decision of that pass differs from a
bullet below, the target spec's current text holds.

- The converted WAV carries a private chunk (original name, fingerprint) before the audio data and a
  rescaled sampler chunk with inclusive loop ends; loop types other than forward are read as
  forward.
- The root note and loop points in the file are the defaults a new sound takes; the sound's own
  values live in the project.
- Import sanitises file names; a dropped file replaces the file of the same name.

## Assumptions about other specs

- **Look:** draws the SAMPLES screen, the MISSING and OLD marks, the library meter on POOL, SAMPLES
  and the sample picker, the notices and header messages (UNDO LOST, FULL, NOT ENOUGH MEMORY,
  STORAGE FULL. NOT SAVED, "<file> not imported: library full", "Library can't be read", "Loading
  library", RESTORED FROM LAST SAVE, PATTERN n DAMAGED, PATTERN n MISSING), the delete questions and
  a development meter for note memory; the browser shell's file drop puts files into `tmp/` for the
  core to import.
- **Part 2 (companion):** transfer and backup over USB; the format's growth listed under "Later,
  with the companion"; the companion runs the same core to read and write files.
- **Part 3 (hardware):** a file system with atomic rename and wear levelling; RAM for the whole
  library (the sample RAM, provisionally 64 MB) and for the note pool beside it; storage at least as
  big as the library plus the projects; the two-slot save as the fallback where atomic rename is
  missing.

## Research sources

- **Devices:** [EP-133 K.O. II guide](https://teenage.engineering/guides/ep-133/modes) (storage,
  slots, erase);
  [EP sample tool](https://support.teenage.engineering/hc/en-us/articles/11639171890204-how-to-use-the-EP-sample-tool);
  [OP-XY project](https://teenage.engineering/guides/op-xy/project) and
  [sample](https://teenage.engineering/guides/op-xy/sample);
  [Digitakt II manual](https://www.elektron.se/wp-content/uploads/2026/10/Digitakt-2-User-Manual_ENG_OS1.17_260930.pdf)
  (hash-based samples, unload unused);
  [MPC 3.4 user guide](https://cdn.inmusicbrands.com/akai/MPC3-NI/MPC%20Standalone%20OS%20-%20User%20Guide%20-%20v3.4.pdf)
  (delete warning listing tracks);
  [M8 manual](https://cdn.shopify.com/s/files/1/0455/0485/6229/files/m8_operation_manual_v20260421.pdf)
  (missing samples, bundles); [Deluge firmware](https://github.com/SynthstromAudible/DelugeFirmware)
  (song view state, `ignoreNoteOnsBefore_`, NoteRow and ResizeableArray, ActionLogger, expression
  nodes, temp-file save) and
  [guidebook](https://synthstrom-audible-deluge.s3.us-east-2.amazonaws.com/Deluge-Guidebook-4p1-OLED.pdf);
  [Ableton Move manual](https://www.ableton.com/en/move/manual/) (autosave);
  [Westlicht Performer](https://github.com/westlicht/performer) (fixed-size model, versioned
  reader).
- **Real-time data exchange:**
  [Ardour RCU](https://github.com/Ardour/ardour/blob/master/libs/pbd/pbd/rcu.h) and
  [session events](https://github.com/Ardour/ardour/blob/master/libs/ardour/ardour/session_event.h);
  [farbot](https://github.com/hogliux/farbot);
  [Tracktion LockFreeObject](https://github.com/Tracktion/tracktion_engine/blob/develop/modules/tracktion_graph/utilities/tracktion_LockFreeObject.h);
  [Timur Doumler on locks in real-time audio](https://timur.audio/using-locks-in-real-time-audio-processing-safely);
  [Linux RCU](https://www.kernel.org/doc/html/latest/RCU/whatisRCU.html);
  [deterministic lockstep](https://gafferongames.com/post/deterministic_lockstep/);
  [WebAssembly threads](https://github.com/WebAssembly/threads/blob/main/proposals/threads/Overview.md);
  [HTML agents and blocking](https://html.spec.whatwg.org/multipage/webappapis.html);
  [Chrome audio worklet design pattern](https://developer.chrome.com/blog/audio-worklet-design-pattern/).
- **Structures and undo:** [B+ tree](https://en.wikipedia.org/wiki/B%2B_tree);
  [LMDB](https://en.wikipedia.org/wiki/Lightning_Memory-Mapped_Database);
  [im-rs](https://docs.rs/im/latest/im/); [heapless](https://docs.rs/heapless/latest/heapless/);
  [loom](https://github.com/tokio-rs/loom);
  [Emacs undo limits](https://www.gnu.org/software/emacs/manual/html_node/elisp/Maintaining-Undo.html);
  [Hapax MPE](https://squarp.net/hapax/manual/modempe/);
  [Live MPE editing](https://www.ableton.com/en/live-manual/12/editing-mpe/).
- **Files and formats:** [File System standard](https://fs.spec.whatwg.org/) (createWritable,
  close);
  [Chromium file writer](https://raw.githubusercontent.com/chromium/chromium/main/content/browser/file_system_access/file_system_access_file_writer_impl.cc);
  [littlefs](https://github.com/littlefs-project/littlefs/blob/master/README.md);
  [FatFs application note](http://elm-chan.org/fsw/ff/doc/appnote.html);
  [SQLite atomic commit](https://www.sqlite.org/atomiccommit.html);
  [Pillai et al., crash consistency](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/pillai);
  [PNG chunk structure](https://libpng.org/pub/png/spec/1.2/PNG-Structure.html);
  [ext4 feature tiers](https://docs.kernel.org/filesystems/ext4/super.html);
  [Protocol Buffers unknown fields](https://protobuf.dev/programming-guides/proto3/);
  [RIFF chunk rules](https://www.tactilemedia.com/info/MCI_Control_Info.html);
  [WAV smpl chunk](https://www.recordingblogs.com/wiki/sample-chunk-of-a-wave-file);
  [libsndfile wav.c](https://raw.githubusercontent.com/libsndfile/libsndfile/master/src/wav.c);
  [Koopman CRC-32 tables](https://users.ece.cmu.edu/~koopman/crc/crc32.html);
  [BLAKE3](https://raw.githubusercontent.com/BLAKE3-team/BLAKE3/master/README.md);
  [Windows file names](https://learn.microsoft.com/en-us/windows/win32/fileio/naming-a-file);
  [Ardour sessions](https://manual.ardour.org/working-with-sessions/whats-in-a-session/);
  [Renoise doc_version](https://forum.renoise.com/t/rns-files-have-the-renoise-version-info/47530).
