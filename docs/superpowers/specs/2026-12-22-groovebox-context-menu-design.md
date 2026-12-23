# Groovebox part 1, version 2 – the context menu

Status: design, agreed with the owner point by point on 2026-12-22. It comes between Groove's plan 5
(step extras) and plan 6 (randomization) of [Groove](./2026-12-13-groovebox-groove-design.md), and
changes [Workflow A](./2026-11-03-groovebox-workflow-a-design.md),
[Workflow B](./2026-11-05-groovebox-workflow-b-design.md), the
[Project model](./2026-11-06-groovebox-project-model-design.md),
[Look](./2026-11-07-groovebox-look-design.md) and Groove.

Points where the owner chose between options are marked **(owner's choice)**. Proposals the owner
saw and let stand are marked **(approved proposal)**. Details settled while writing this spec, which
the owner has not yet seen, are marked **(my call)**.

## Why

Every new feature needs a way to reach it, and quick button combinations are running out. Holding a
step + PAGE flips the NOTE strip to a second page, and the NOTE panel (OK on a cell) copies that
split into two pages behind PAGE, which feels odd. More features would make it worse.

The goal is one general way to open a menu for whatever the cursor is on: a single list, as long as
it needs to be, each line a value to change or an action to run. New features add lines instead of
new combinations; only the most used things also get a quick combination, as shortcuts, since every
action is possible through the menus (Workflow A).

## What this decides

- the gesture that opens a menu at the cursor;
- which cursor targets have one now;
- how it is drawn and how the controls act inside it;
- what becomes of the NOTE panel, the action pickers on list rows and the held step's second page.

It adds no new values or actions. Which lines later features add, and which actions a note gets
(copy, delete, quantize), is later work on how the device flows **(owner's choice)**.

## Research

Done before the options, as the brief asked: Teenage Engineering first, then Elektron, Synthstrom
Deluge, Polyend, Akai MPC and briefly Dirtywave M8, Squarp Hapax and Ableton Push 3, from their
official manuals (2026-12-22). In short:

- **EP-133, OP-XY, OP-Z, Polyend Play+ and M8 have no such menu.** Every step edit is its own
  combination.
- **Only the Deluge opens it the same way everywhere:** hold the note, row or clip and press its
  SELECT encoder (community firmware's Note Editor, Note Row Editor and Clip Settings, which
  Synthstrom's repository now points to). Its written rules: "All parameters should have a menu
  entry", "Menus should never feel mandatory". Its note menu holds values first, then cut, copy and
  paste, then Delete alone at the end.
- **Elektron** opens an actions-only list for the highlighted preset, kit, sample or project with
  RIGHT; the Analog Rytm's TRACK menu mixes settings and actions, each action with its own two-key
  shortcut. A held step turns the knobs into the step's knobs, and extras that do not fit get small
  pop-ups on the arrows.
- **No device maps the knobs to "the lines in view".** Knobs are either fixed to values (Elektron,
  Hapax, Push) or one encoder edits the highlighted line (Deluge, MPC, Tracker+).
- **What went badly elsewhere:** the Digitone II's NOTE EDIT opened by accident while people played
  the step keys, so Elektron added a setting to restrict it; the Play+ manual warns that a short tap
  deletes the step you meant to hold.

## The context menu

### Opening it

- **SHIFT + OK opens the context menu of what the cursor is on (owner's choice),** on every screen
  where that target has one. SHIFT + OK was free on every screen.
- **OK keeps its meanings (approved proposal).** Where OK opened the NOTE panel (a cell with notes)
  or an action picker (a list row), it now opens the context menu, so there OK and SHIFT + OK do the
  same. Where OK does something else, such as adding a note on an empty cell, flipping a switch,
  opening a value picker or running NEW, it still does that. **Changed for cells (owner's choice,
  2026-12-23):** OK on a cell with notes removes them, as a tap on a lit step does, so only SHIFT +
  OK opens a cell's menu. On list rows both still open it.
- **Where the target has no menu, SHIFT + OK does nothing (approved proposal):** an empty cell, an
  item on a page, a tile, NEW, REMOVE UNUSED, a folder or ".." on SAMPLES. With a picker, a
  question or a context menu open it does nothing either **(my call)**.

So SHIFT + OK is the gesture where OK already has another job: a cell with notes, and later targets
such as an item on a page.

### Targets now

**(owner's choice)**

- **A cell with notes, on STEP or ROLL:** the cell's notes, the lines the NOTE panel had, in one
  list: Pitch, Velocity, Length, Position, Condition, Ratchet, Shape, Nudge. Only the notes, as the
  panel today: no lines for the lane's sound or the track.
- **A pattern on PATTERN's Patterns page:** Switch, Copy, Paste, Clear, Delete.
- **A project on PROJECT:** Open, Copy, Delete, always all three.
- **A sound on POOL:** Delete.
- **A file on SAMPLES:** Delete.

The four list rows' menus replace their action pickers, so there is one kind of menu, in look and in
code **(owner's choice: "consistency in code base is important, so let's unify it")**. Pickers that
choose a value (the sound picker, the sample picker, the FX TYPE picker, LENGTH and SIGNATURE) stay
pickers.

### Lines

- **Every line is drawn as a page's item (owner's choice, from mockups on real frames):** 160 px
  wide, and a line an encoder holds shows the encoder's number before its name, dim, while the
  others leave that column blank so the names stay aligned. The cell's menu shows "1 Pitch" to "4
  Position", then Condition, Ratchet, Shape and Nudge with the column blank. The row menus hold no
  encoders, so all their lines leave it blank **(my call: drawn the same, so every menu line is a
  page's item)**.
- **A value line** is a parameter item as everywhere (Look): name at the left, dim; value at the
  right, bright; the 2 px bar under them. The cell's lines keep every rule of the NOTE strip and
  panel: their ranges, clicks, stops, ranges of differing values ("C3–E3"), what the bars fill by,
  and how the edit follows the notes (Workflow B, Groove).
- **An action line** is as tall as a value line, 17 px, with its name after the blank digit column
  in the text colour and no value or bar **(my call: bright, so it reads as something to run)**.
- **Values come before actions** where a menu has both, as on the Deluge **(my call)**. No menu has
  both yet.

### How it is drawn

**(approved proposal)**

- A box over the main area, as the NOTE panel's: filled black with a 1 px outline in the line grey,
  its lines 18 px apart, starting 3 px inside the box. **It is 166 px wide at x 157,** centred, so
  its lines are a page's 160 px; the NOTE panel's 124 px box had lines of 118 px, too narrow for the
  digit column **(owner's choice)**.
- **It grows to fit its lines:** 18 × lines + 5 px tall (149 for eight), centred in the main area
  (rows 15 to 252), a half pixel going down as the NOTE panel's did (y 60 for eight lines). The main
  area holds 12 lines at most: a menu with more lines shows 12 and scrolls a line at a time as the
  cursor moves, as a long page does.
- The cursor is the usual orange outline around one line. The outline of the cell or row the menu is
  for stays where it shows under the box.
- On list screens the box sits over the list, as on STEP and ROLL; the rows around it stay visible
  **(my call)**.

### Controls inside it

**(approved proposal; the NOTE panel's rules without PAGE)**

- **Up and down** move the cursor one line and stop at the first and last. SHIFT + up or down, left
  and right do nothing, as on a page of one column.
- **− and +** change a value line by one click, a fine one with SHIFT, repeating while held. On an
  action line they do nothing, as on a page's item that opens a picker. In the four row menus this
  replaces the pickers' rule, where − and + moved the highlight and left and right jumped 16 rows
  **(my call)**.
- **The encoders** hold a fixed four lines that each menu names, as each page names its four
  **(owner's choice)**: the cell's menu Pitch, Velocity, Length and Position; the row menus none, so
  there the encoders do nothing and the strip is empty, as with the pickers today. A turn changes its
  line and moves the cursor onto it, scrolling if needed, and the strip shows the four.
- **OK** runs an action line; on a value line it does nothing, and so does an encoder's push, as on
  the NOTE strip's items. Running an action closes the menu, as choosing closed the picker; each
  action then does exactly what its picker row did, its question, its message and where the list's
  cursor lands included **(my call)**.
- **CANCEL** closes the menu; the cursor stays on its cell or row. SHIFT + CANCEL does nothing, as
  with the NOTE panel.
- **PAGE does nothing** while a menu is open **(approved proposal)**.
- **It opens on the line used last** for that kind of target (a cell, a pattern, a project, a POOL
  sound, a SAMPLES file), as each page remembers its cursor: kept until the project closes, not saved
  **(approved proposal)**. The NOTE panel opened on the first item of the page used last.
- **While it is open,** the rule for an open picker holds (Workflow A): the music carries on; PLAY,
  STOP, REC, SHIFT + T1–T4 and the volume act; pads and keys sound and are recorded but do not
  select or move anything; every other control does nothing until the menu is closed. Arrows, − and
  + held when it opens stop repeating.
- **The cell's menu keeps everything else the NOTE panel did** (Workflow B "The NOTE panel"):
  opening it stops following and keeps the cell, the view and the step buttons on that bar while
  the music plays on; POSITION and PITCH move the cursor with the notes; the notes grabbed at the
  first turn stay the ones edited until it closes; held steps do not count; all clicks while it is
  open count as one undo action; it closes held repeats.

## The held step's strip

**(owner's choice)**

- **While a step is held, the strip shows Pitch, Velocity, Length and Position only,** the four the
  cell's menu gives the encoders, as the strip elsewhere repeats a page's four. The strip has no
  pages of its own anywhere else, so its second page goes. Condition, Ratchet, Shape and Nudge are
  edited in the cell's menu.
- **− and + still nudge the held notes,** 10 ticks a click and 1 with SHIFT, on every screen, as
  Groove decided.
- **Held step + PAGE does nothing.** The press is still taken, so no page tiles show and steps
  pressed meanwhile still join the held ones **(my call)**.
- The "page used last" that the strip and the panel shared goes away.

What this costs: giving many steps a condition or ratchet means opening the cell's menu once per
cell, where the strip's second page changed all held steps at once.

## Approaches considered

- **What a cell's menu holds (owner's choice: 1, "it can be always changed, so let's just make it
  similar to current behavior"):**
  1. The cell's notes only. Chosen.
  2. The cell's notes, then its lane's sound under the sound's name, with plan 6's random amounts;
     on an empty cell only the sound part. It would have given per-sound settings a place at the
     cursor, at the cost of mixing lines for this note with lines for every note of the sound.
  3. As 2, plus the track's GRID, SWING and the like. The longest list; those are one hold away
     already (TEMPO, PADS/KEYS).
- **The held step's strip (owner's choice: 2):**
  1. Keep the PAGE flip, the strip remembering its own page. The owner took it only if the strip
     already had pages, which it has not.
  2. The first four only. Chosen.
- **Encoder numbers on the lines (owner's choice: 1, from mockups on real frames):**
  1. Numbers, as on a page, in a box widened to a page's 160 px lines. Chosen.
  2. No numbers, as the NOTE panel, keeping its 124 px box; only the strip tells which lines the
     encoders hold. At that width a range on Condition already cuts its name to "Conditi…", and a
     digit column would cut it to "Condi…".
- **How it is built (owner's choice: 2):**
  1. Reshape only the NOTE panel; the list rows keep their action pickers, which fill the main area
     with 13 px rows. The smallest change, but two looks and two pieces of code for one idea.
  2. One context menu for every target: the four action pickers become the same box. Chosen, for
     consistency in look and code.
  3. Rejected while choosing: every menu in the picker's look, filling the main area (it hides the
     pattern, and value lines would still need 17 px items among 13 px rows); the looks kept apart
     with code shared underneath.

## Not doing now

- Lines for a lane's sound, a track or an item on a page; a menu on an empty cell.
- New actions in any menu (copying, deleting or quantizing a note).
- Choosing several rows so one action hits them all (Elektron's ticks).

## Changes to other specs

Applied by the plan:

- **Workflow A:** SHIFT + OK opens the context menu, and leaves the "still free" lists; the second
  levels are a picker, a question and the context menu; POOL's "OK on a sound opens a picker of one
  row" and PROJECT's "opens a picker with OPEN, COPY and DELETE" become context menus, their
  "reached only through the picker" sentences now name the menu; the cursor rule for pickers (up,
  down, − and + move a row, left and right a page) is left to value pickers.
- **Workflow B:** "The NOTE panel" becomes the cell's context menu (one list of eight, no PAGE, the
  line used last, the encoders' fixed four); "The NOTE strip" loses its second page; the controls
  table drops "Held step + PAGE" and gains SHIFT + OK; OK's row and the encoders' row name the
  context menu; the Patterns page's "OK on a pattern opens a picker" becomes a context menu; every
  other mention of the NOTE panel, in following, switching patterns, undo, erasing and copying,
  names the cell's context menu instead.
- **Groove:** "Where the extras are edited" says the extras are edited in the cell's context menu,
  the NOTE strip shows the first four only, and the shared page is gone.
- **Project model:** SAMPLES' "OK on a file opens a picker with DELETE" becomes a context menu;
  its two mentions of the NOTE panel, in the undo budget's rules, name the cell's context menu.
- **The version 1 overview** (`2026-10-26-groovebox-core-browser-design.md`): its glossary's NOTE
  strip and NOTE panel entries follow the above.
- **Look:** the NOTE panel's box becomes the context menu's box, as above, for cells and rows, and
  its sentence "The items carry no encoder numbers, which belong to a page's items" turns round: a
  menu's lines are a page's items, numbers included; the NOTE strip's second page goes; the action pickers' rows go from POOL, PROJECT, SAMPLES and the
  Patterns page; `note-panel.png` and any picture of the four action pickers get a note that they
  predate this design, which the text overrules, as earlier pictures did (the picture rig's fonts
  are gone, so they are not redrawn).
- **Glossary:** "NOTE panel" goes; "context menu" comes in.

## What else changes

- **Nothing saved changes:** the line each menu remembers is not saved, so the format stays version
  2.
- **The gallery and the scenes:** frames that show the NOTE panel, the strip's second page or the
  four action pickers change. The drift bless stays after plan 6, as the owner chose on 2026-12-22,
  so those scenes fail drift until then, as worst-case already does. Scenes that set extras with
  held step + PAGE, or move through a row picker with − and +, are rewritten to reach the same
  values through the new controls, so they play the same and only their frames change.
- **Working memory:** a few bytes for the remembered lines, against the page flag that goes.

## Left to the builder

- Names in code, with one type for the context menu replacing the NOTE panel's and the four action
  pickers' own; how a target lists its lines.
- Which tests, scenes and gallery frames show the new menus.
