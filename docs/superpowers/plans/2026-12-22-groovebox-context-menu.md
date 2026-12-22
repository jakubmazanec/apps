# Groovebox Context Menu Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or
> superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`)
> syntax for tracking.

**Goal:** One context menu, opened with OK or SHIFT + OK, for a cell's notes and for the rows of the
pattern, project, POOL and SAMPLES lists. It replaces the NOTE panel and its two pages, the four
action pickers and the held step's second page.

**Architecture:** `View::context_menu` holds what the open menu is for (`ContextMenu`). Its lines
are value items, which are a page's items, then action lines. The cell's menu keeps the NOTE panel's
editing code (`control/held.rs`). The held step's strip uses the same item list as the cell's menu,
so it shows the four items that have an encoder.

**Tech Stack:** Rust 1.99.1 (`no_std` core), TypeScript and Vitest for the gallery. No new
dependency.

**Spec:** [the context menu](../specs/2026-12-22-groovebox-context-menu-design.md), written against
`3fa88fcc`.

## My calls, for you to check

The spec leaves these open.

- **SHIFT + OK while TEMPO is held does nothing,** as OK belongs to tapping the tempo there.
- **SHIFT + PLAY acts in the cell's menu and does nothing in the row menus.** That is what the NOTE
  panel and the pickers do today.
- **"The line used last" is where the menu's cursor was when it closed,** with OK or with CANCEL. So
  after Copy on one pattern, the next pattern's menu opens on Copy.
- **More than frames changes in two blessed scenes.** `conditions` and `ratchet` now set each value
  with several presses, so their `applied` lines (one per edit) change too. Their audio must not.
- **Until the bless after plan 6 the gallery shows old pictures** for the eight frames in Task 4.

## Global Constraints

- Never add anything about Claude, Claude Code or Anthropic to commits or repo files. Commit with
  exactly the message the task gives. Do not push, merge or open a PR.
- Never remove comments; reword those that describe what changed. Comment only the why, in one line.
- Inline variables and functions used only once. YAGNI, DRY, a small diff.
- Prose: no em-dashes, no Oxford commas, plain words. Shell: `&>/dev/null`.
- No dependency changes: no `npm install`, no regenerated lockfile.
- The core is `no_std`, never allocates and stays within `working_memory` (`device.rs` checks it at
  compile time; if that fails, stop and report the size).
- The format stays version 2: the remembered lines are not saved.
- Do not bless any scene and do not run the full drift test.
- Paths under `src/` mean `packages/groovebox-core/crates/groovebox-core/src/`. Run cargo from
  `packages/groovebox-core`: focused tests while iterating
  (`cargo test -p groovebox-core --lib -- <filter>`), then the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit of code.
- A run stopped for low memory is simply run again.

## Review Focus

- **SHIFT still held after SHIFT + OK:** + on Length is a fine click, arrows do nothing and the menu
  stays open. Task 2.
- **A step still held when the cell's menu opens:** − and + change the menu's line and do not nudge
  the held notes. Task 2.
- **− or + held from before the menu opens on a remembered value line:** the value does not run
  away. Task 2.
- **Two quick OKs on a row whose menu was left on Delete:** a question, never a delete. Task 3.
- **A dropped file replaces the file whose menu is open:** the menu closes, so no OK deletes the new
  audio. Task 3.

## Not in this plan

- Everything under the spec's "Not doing now", and redrawing Look's pictures.
- Noticed, and the same today: if a project's delete finishes while that project's menu is open, the
  menu stays open for a row that is gone, and its Delete asks about it. Nothing is lost.

## Files

- Create `src/control/context_menu.rs`: `ContextMenu`, `MenuAction`, finding the target, opening the
  menu and running an action.
- Modify in `src/control/`: `mod.rs`, `view.rs`, `pages.rs`, `held.rs`, `draw.rs`, `steps.rs`,
  `switch.rs`, `undo.rs`, `patterns.rs`, `pool.rs`, `projects.rs`, `samples.rs`.
- Modify in `src/ui/`: `layout.rs`, `question.rs` (a comment).
- Tests in `src/control/tests/`: rename `panel.rs` to `context_menu.rs` with `git mv`; adapt the
  others as each task says.
- Scenes, `apps/groovebox/source/gallery/states.ts`, a changeset and six specs.

---

### Task 1: The specs

**Files:** in `docs/superpowers/specs/`: `2026-10-26-groovebox-core-browser-design.md`,
`2026-11-03-groovebox-workflow-a-design.md`, `2026-11-05-groovebox-workflow-b-design.md`,
`2026-11-06-groovebox-project-model-design.md`, `2026-11-07-groovebox-look-design.md`,
`2026-12-13-groovebox-groove-design.md`.

- [ ] **Step 1: Apply the spec's "Changes to other specs",** its seven bullets, taking the wording
      from its sections "The context menu" and "The held step's strip". Keep owner's-choice marks on
      what still holds. These places are easy to miss:
  - Workflow A: the summary's second levels, the CANCEL and COPY rule with the panel open, "No
    hierarchy" and the closing note on free SHIFT combinations.
  - Workflow B: the summary table's Cursor and Editing rows, following, the undo rules, "A third
    kind of second level", "their actions are in their pickers" and both "still free" lists.
  - Groove: the lists of changed specs and of screens near its end.
  - Look: the item's height rule, the strip's section, PROJECT's row and the list of gallery
    screens.
- [ ] **Step 2: Add my first two calls above** to Workflow B's section on the cell's context menu
      and to its controls table, marked **(my call)**.
- [ ] **Step 3: Check.** `grep -n "NOTE panel" docs/superpowers/specs/*.md` finds only the context
      menu's own spec. The same grep for `second page` finds only the short pages of long bars and
      that spec.
- [ ] **Step 4: Commit:** `git commit -m "Bring the groovebox specs in line with the context menu"`

---

### Task 2: The cell's context menu

**Files:** create `src/control/context_menu.rs`; modify `mod.rs`, `view.rs`, `pages.rs`, `held.rs`,
`draw.rs`, `steps.rs`, `switch.rs`, `undo.rs`, `ui/layout.rs`, `ui/question.rs`; tests
`context_menu.rs` (was `panel.rs`), `extras.rs`, and renames only in `step_view.rs`, `switch.rs`,
`timing.rs`, `undo.rs`, `opening.rs`.

**Interfaces, produced:**

```rust
// src/control/context_menu.rs
pub enum ContextMenu {
    /// The cell it opened on, from which Position counts, and the ticks NUDGE moved its notes since.
    Cell { from: StepCursor, nudge: i32 },
}
impl ContextMenu {
    pub const KINDS: usize = 1;                     // Task 3: 5
    pub fn kind(self) -> usize;                     // its place in `View::menu_cursors`
    pub fn values(self) -> &'static [ItemDef];      // NOTE for a cell
    pub fn lines(self) -> usize;
}
impl Control {
    fn menu_target(&self, sample: u64, store: &Store<'_>) -> Option<ContextMenu>;
    fn open_context_menu(&mut self, menu: ContextMenu, sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>);
}

// src/control/view.rs: replaces `NotePanel` and `note_panel`
pub context_menu: Option<ContextMenu>,
pub menu_cursors: [Cursor; ContextMenu::KINDS],     // kept after a menu closes
pub fn menu_cursor(&self) -> Option<Cursor>;        // the open menu's
pub fn move_in_menu(&mut self, line: usize);        // scrolls by CONTEXT_MENU_VISIBLE

// src/control/pages.rs: `NOTE` grows, `NOTE_EXTRAS` goes
pub(super) const NOTE: [ItemDef; 8];
// Pitch, Velocity, Length, Position on encoders 0 to 3, then Condition, Ratchet, Shape, Nudge on none

// src/ui/layout.rs
pub const CONTEXT_MENU_VISIBLE: usize = 12;
pub const CONTEXT_MENU_INSET: i32 = 3;
```

- [ ] **Step 1: Write the test helpers.** `panel_shows` becomes `menu_shows`:

```rust
/// Whether the control part draws the strip as the first four of `lines` and the cell's menu as
/// `lines`, a page's items in a box over whatever lies under it, with the cursor on line `cursor`.
pub(super) fn menu_shows(rig: &Rig<'_>, lines: &[ItemView; 8], cursor: i32) -> bool {
    let mut expected = Screen::new();
    expected.outline_rect(rect(157, 60, 166, 149), LINE);
    for (y, line) in (63..).step_by(18).zip(lines) {
        draw_item(&mut expected, 160, y, 160, line, true, None);
    }
    draw_cursor(&mut expected, 160, 63 + 18 * cursor, 160, 17);
    draw_strip(&mut expected, &[0, 1, 2, 3].map(|line| Some(lines[line])));
    let actual = picture(&rig.control);
    let shows = |x, y| actual.pixel(x, y) == expected.pixel(x, y);
    (157..323).all(|x| (60..209).all(|y| shows(x, y)))
        && (0..WIDTH).all(|x| (STRIP_LINE as usize..HEIGHT).all(|y| shows(x, y)))
}
```

In `extras.rs`, `second_page` becomes
`extras_lines(condition, ratchet, shape, nudge) -> [ItemView; 4]` with `encoder: None`, and
`cell_lines(note_strip(..), extras_lines(..)) -> [ItemView; 8]` joins the two.

- [ ] **Step 2: Write the new tests.**
  - `the_cells_menu_draws_eight_lines_as_a_pages_items`:
    `outlined(&screen, 157, 60, 166, 149, LINE)`, `outlined(&screen, 159, 62, 162, 19, ACCENT)`,
    `filled(&screen, 158..=158, 61..=207, BACKGROUND)`, and `menu_shows` with the chord's four
    items, "Always", "1", "–" and "+0", cursor 0.
  - `shift_ok_opens_the_menu_ok_opens`: on `chord`, OK and SHIFT + OK each give
    `Some(ContextMenu::Cell { from: StepCursor { bar: 0, place: 1_440 }, nudge: 0 })`, leave the
    track's tree as it was and send no version. With SHIFT still held, Down leaves the cursor on
    Pitch; with the cursor put on Length, + makes 480 ticks 510.
  - `shift_ok_does_nothing_without_a_target`: on an empty cell no menu, no note, no version. With
    the menu open on Length, a sound picker open and a question open, `view` stays equal. While
    MENU, PAGE or TEMPO is held, no menu opens and the tempo is not tapped (`tapped == 0`).
  - `the_menu_opens_on_the_line_used_last`: with notes in two cells, Down five times, CANCEL, OK on
    the other cell: line 5. Encoder 2 turned: line 1. CANCEL, OK: line 1 again. With + held from
    before that OK until five repeats later, Velocity does not change.
  - `page_does_nothing_in_the_menu_or_under_a_held_step`: with the menu open a tap of PAGE leaves
    `view` equal. With step 1 held on STEP, and again on SOUND, PAGE leaves the strip on Pitch to
    Position, `tiles()` is `None`, and step 5 pressed meanwhile joins the held steps.
  - `a_held_step_does_not_count_in_the_menu`: step 1 held, OK on its note, cursor on Velocity, −:
    velocity 126, and the note still starts at tick 0.
- [ ] **Step 3: Adapt the existing tests.** Assertions stay unless listed here.
  - `ok_on_a_cell_with_notes…`, `cancel_closes…` and the rest of the old `panel.rs`: `context_menu`
    and `menu_cursor()` in place of `note_panel`, new names without "panel". Down past the last line
    now stops on line 7.
  - The scrolling-name test uses notes of 7,679 and 7,681 ticks ("7679/7680–7681/7680"), as shorter
    ranges now fit beside "Length", and draws at (160, 99), 160 px wide and numbered, encoder 3.
  - `extras.rs`: Condition, Ratchet and Shape are set with − and + in the menu on one chord's cell,
    as no encoder holds them; `held` becomes `opened`, with the notes at pitches 60, 61 and on. The
    nudge tests drop their PAGE taps and read `held_values.map(|held| held.nudge)`; turns of Nudge
    become taps of − or +. The two flipping tests go, as Step 2's PAGE test replaces them.
  - `ui/layout.rs`, `as_many_items_and_rows_fit_as_are_visible`: a box of
    `ITEM_PITCH * lines - 1 + 2 * CONTEXT_MENU_INSET` rows fits the main area's 238 with 12 lines
    (221) and not with 13 (239).
- [ ] **Step 4: Run** `cargo test -p groovebox-core --lib -- context_menu extras`. Expected: it does
      not compile, as `ContextMenu` does not exist.
- [ ] **Step 5: Implement.**
  - `menu_target`: on STEP and ROLL, `ok_on_cell`'s test for a note of the selected sound in the
    cursor's cell; none elsewhere.
  - `open_context_menu`: for a cell, `ok_on_cell`'s side effects (`view.steps`, `following`); for
    all, `end_held_repeats`. It leaves `menu_cursors` as they are.
  - `press`: one arm `Button::Ok if let Some(menu) = self.menu_target(sample, store)`, after the
    TEMPO arm and before the screens' arms. `ok_on_cell` goes; its other half is a direct
    `enter_note` call. The SHIFT + OK arm still takes the press, then opens the same target unless
    an overlay, a picker, a question or a menu is open or TEMPO is held.
  - PAGE under a held step or in the cell's menu is only taken; `extras_page` and `note_items` go,
    and comparisons use `NOTE`.
  - `encoder_items` gives the open menu's `values()`; `reach` moves the menu's cursor; `nudge` turns
    the value line under the cursor with `turn_held`.
  - Any open menu counts where the panel blocked a control (`holder`, `hit`, `press`). Only
    `ContextMenu::Cell` counts in `held.rs`, `shown_bar`, `follow_pattern` and `going`, since the
    row menus of Task 3 must not stop following or hold an undo action open.
  - `Focus::note_panel` becomes the menu's line, `Option<usize>`.
  - `draw`: `draw_box` 166 px wide, `draw_item` with `numbered: true`, lines from the cursor's
    `scroll`, 12 at most.
- [ ] **Step 6: Run** the two filters again, then the full core lib suite and clippy. Expected:
      PASS, no warnings. `grep -rniE "note.?panel|extras_page|NOTE_EXTRAS" src` finds nothing.
- [ ] **Step 7: Commit:**
      `git commit -m "Turn the groovebox NOTE panel into the cell's context menu"`

---

### Task 3: The row menus

**Files:** modify `context_menu.rs`, `mod.rs`, `view.rs`, `draw.rs`, `patterns.rs`, `pool.rs`,
`projects.rs`, `samples.rs`; tests `tests.rs`, `context_menu.rs`, `patterns.rs`, `pool.rs`,
`projects.rs`, `library.rs`.

**Interfaces.** Consumes Task 2's `ContextMenu`, `menu_target`, `open_context_menu`, `menu_cursors`.
Produces:

```rust
ContextMenu::{Pattern(u16), Project(u32), Sound(SoundNumber), File(FileId)}   // KINDS = 5
pub enum MenuAction { Switch, Open, Copy, Paste, Clear, Delete }
impl MenuAction { pub fn name(self) -> &'static str; }                        // "Switch", "Open", …
impl ContextMenu {
    pub fn actions(self) -> &'static [MenuAction];
    pub fn action(self, line: usize) -> Option<MenuAction>;                   // none on a value line
}
impl Control {
    fn run_action(&mut self, menu: ContextMenu, action: MenuAction, sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>, store: &mut Store<'_>);
}
```

Actions by target: Pattern has Switch, Copy, Paste, Clear, Delete; Project has Open, Copy, Delete;
Sound and File have Delete.

- [ ] **Step 1: Write the test helpers** in `tests.rs`:

```rust
/// `screen` with a context menu of these action lines over it, the cursor on line `cursor`.
fn with_menu(mut screen: Screen, lines: &[&str], cursor: i32) -> Screen {
    let height = 18 * lines.len() as i32 + 5;
    let y = (269 - height) / 2;
    screen.fill_rect(rect(157, y, 166, height), BACKGROUND);
    screen.outline_rect(rect(157, y, 166, height), LINE);
    for (row, line) in (0..).zip(lines) {
        text::draw(&mut screen, 174, y + 3 + 18 * row, line, TEXT);
    }
    draw_cursor(&mut screen, 160, y + 3 + 18 * cursor, 160, 17);
    screen
}
```

And `Rig::menus_on_first_lines(&mut self)`, which sets `view.menu_cursors` to those of
`View::new()`. The helpers `pick` in `patterns.rs`, and `pick` and `pick_open` in `projects.rs`,
call it first, so their samples and their callers stay as they are.

- [ ] **Step 2: Write the failing tests.**
  - The four tests that a row's OK opens its picker now expect `context_menu` to be `Pattern(1)`,
    `Project(2)`, `DeleteSound`'s number as `Sound(syn_1)` and `File(FileId(0))`, `picker` to be
    `None`, and the picture to be `with_menu` over the list, strip empty, cursor 0. CANCEL closes
    the menu with the list's cursor on its row.
  - `shift_ok_on_a_row_opens_its_menu`: the same four menus with SHIFT + OK. On New the list keeps
    its length, on Remove unused no question opens, on a folder and on ".." SAMPLES stays where it
    is, and no menu opens on any of them.
  - `a_row_menu_ignores_the_other_controls`: in a pattern's menu on Copy, −, +, left, right, SHIFT +
    down, turns of encoders 1 to 4 and their pushes, PAGE, SHIFT + CANCEL, SHIFT + PLAY and SHIFT +
    OK leave `view` equal and send nothing.
  - `each_kind_of_menu_keeps_its_own_line`: Copy left on a pattern, then a project's menu opens on
    Open, and another pattern's on Copy. After another project opens, both open on their first line.
  - `a_menu_left_on_delete_asks_first`: Pattern 3's menu left on Delete with CANCEL, then OK and OK
    on Pattern 2: `Question::Pattern` with `PatternAction::Delete` is open and the list keeps its
    length.
  - `a_row_menu_lets_the_bar_follow_and_ends_the_action`: with the music playing and followed, in
    bar 2, a project's menu leaves `shown_bar` on 1 (from 0) and `going()` false.
  - `a_replace_closes_the_delete_picker_or_question_of_its_file`: renamed to `…closes_the_menu…`,
    same assertions on `context_menu`.
- [ ] **Step 3: Run** `cargo test -p groovebox-core --lib -- menu`. Expected: it does not compile,
      as the new variants do not exist.
- [ ] **Step 4: Implement.**
  - `menu_target` gains PATTERN's Patterns page, PROJECT, POOL (a row below the first) and a file on
    SAMPLES while no delete runs and the import replaces nothing. `open_context_menu` stops the
    preview for a file.
  - OK with a menu open: on an action line it closes the menu, calls `end_held_repeats`, then
    `run_action`; on a value line it only takes the press. The bodies in `run_action` are the ten
    `Entry` arms moved from `press` with every guard they have.
  - `Entry` loses those ten variants and `Picker` loses `Delete`, `DeleteSound`, `Pattern` and
    `Project`, with their rows in `entry`, `picker_rows` and `draw`. `ok_in_patterns` goes for a
    direct `new_pattern` call; `ok_in_pool` keeps Remove unused, `ok_in_projects` New,
    `ok_in_samples` folders, ".." and the sample picker.
  - SHIFT + PLAY is taken in a picker, a question and a row menu, not in the cell's.
  - `follow_import` closes `ContextMenu::File(old)`.
  - `draw`: an action line is its name at the item's name column in `TEXT`, with no bar.
- [ ] **Step 5: Run** the filter, the full core lib suite and clippy. Expected: PASS, no warnings.
- [ ] **Step 6: Commit:** `git commit -m "Open groovebox list rows' actions in a context menu"`

---

### Task 4: The scenes, the gallery and a look

**Files:** scenes `conditions`, `ratchet`, `worst-case`, `pattern-list`, `projects` (inputs and
comments), `roll`, `samples-delete`, `sample-delete` (comments only);
`apps/groovebox/source/gallery/states.ts`; `.changeset/groovebox-context-menu.md`.

Keep every `frame` line's sample, since the gallery names frames by it, and every PLAY and STOP.

- [ ] **Step 1: Rewrite the inputs.** "Tap" is a press and a release.
  - `conditions`, in place of the inputs from 20,800 to 41,600, a tap every 160 samples, released
    after 80: OK, down × 4, + × 1, CANCEL; right × 4, OK, + × 7, CANCEL; right × 4, OK, + × 38,
    CANCEL; right × 4, OK, + × 39, CANCEL; left × 12. Drop the inputs of step 1 and PAGE from 60,800
    to 65,600 and of PAGE at 70,400 and 72,000: OK at 67,200 opens the menu on Condition.
  - `ratchet`, in place of the inputs from 17,600 to 35,200, a tap every 400 samples, released after
    200: left × 8, OK, down × 5, + × 1, CANCEL; right × 4, OK, + × 2, down, + × 1, CANCEL; right ×
    4, OK, up, + × 7, down, + × 2. The frame at 38,400 shows the open menu. A tap of CANCEL at
    39,200, released at 40,000, replaces the release of step 13.
  - `worst-case`, in place of the inputs from 254,440 to 254,448, one input every 12 samples: MENU +
    step 1; left × 15, OK, down × 5, + × 7, CANCEL, right × 15; MENU + step 3.
  - `pattern-list`: drop the second down (59,200 and 60,800), as Pattern 4's menu opens on Copy. Add
    two taps of up between 151,600 and 153,200, as its next menu opens on Paste.
  - `projects`: drop the second down (65,600 and 67,200), as the menu opens on Copy. Add two taps of
    up between 83,200 and 84,800, as it opens on Delete.
- [ ] **Step 2: Check the scenes without blessing.** Write a throwaway
      `crates/groovebox-drift/tests/scratch.rs` that plays every scene with `NativeRunner`, prints
      the lines that differ from its `.fingerprints` file and writes the frames of those scenes to
      `target/drift/<scene>/`, with `drift.rs`'s `fingerprints` and `write_frames` copied in. Run it
      with `-- --nocapture --test-threads=1`. Expected differences, and no others:
  - `conditions`: frames 57600 and 76800, `applied` lines. `ratchet`: frame 38400, `applied` lines.
  - `pattern-list`: frame 35200. `projects`: frame 40704. `roll`: frames 636800 and 670464.
    `samples-delete`: frame 17664.
  - `worst-case`, whose blessed file is stale since `cfe02c21`: compare its `audio` line with the
    one the same file prints in a `git worktree` of `3fa88fcc` in the scratch directory. They are
    equal.

  Stop and report any other difference. Delete `scratch.rs` and the worktree.

- [ ] **Step 3: Check the budget.** `node build.js`, then
      `cargo test -p groovebox-drift --test operations`. Expected: PASS at 46,141,999.
- [ ] **Step 4: Retitle the gallery's states:** "The cell's context menu on ROLL", "The cell's
      context menu on STEP", "A pattern's context menu", "A project's context menu", "A file's
      context menu", "The cell's context menu with a ratchet" (`ratchet/frame-38400.png`) and "The
      cell's context menu with a condition" (`conditions/frame-76800.png`). Run from
      `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
      `npx eslint source/gallery/states.ts`, `npm run typecheck`. Expected: PASS.
- [ ] **Step 5: Write the changeset,** `minor` for `groovebox` and `groovebox-core`:

  > OK or SHIFT + OK opens a context menu for what the cursor is on: a cell's notes, a pattern, a
  > project, a sound or a file. It replaces the NOTE panel and the lists' action pickers and opens
  > on the line used last. A held step's strip shows Pitch, Velocity, Length and Position only.

- [ ] **Step 6: Commit:** `git commit -m "Drive the groovebox scenes through the context menu"`
- [ ] **Step 7: You look.** In the app: OK and SHIFT + OK on a cell on STEP and ROLL, and on each
      kind of row; a menu opening on its last line; a held step with − and + and with PAGE. I give
      you the eight new frames from `target/drift/`, as the gallery keeps the old ones until the
      bless after plan 6.
