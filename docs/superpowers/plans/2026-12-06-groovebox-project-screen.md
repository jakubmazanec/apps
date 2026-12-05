# Groovebox PROJECT Screen Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

Plan 4 of 4 for Milestone 5 ("Keep it"), the last plan of part 1. Plans 1 to 3 are built; plan 3
(saving and opening) and the owner's three follow-up decisions are committed up to `152080cc`, not
pushed. This plan is written against `152080cc`.

**Goal:** The PROJECT screen lists every project with NEW first; a project's picker opens, copies or
deletes it. Opening another project or a new one saves the open project first and brings the other
back as it was saved.

**Architecture:**

- **The list is read at start-up.** The opening always lists `projects/` and reads each project
  file's header, so the list knows every project and which are OLD; it lives in working memory
  (`ProjectList`, at most 999) and NEW, COPY and DELETE keep it up to date.
- **A switch is the opening run again.** OPEN and NEW stop, save the open project at once, let go of
  it (trees, undo, clipboard) and open the other through plan 3's opening from its project file on,
  or reset it for NEW. The sending then sends every value, as the audio part holds the old project.
- **COPY is a storage job** like the save: it reads each file of the source folder and writes it
  under the new number with the existing requests. DELETE is one `Delete` of the folder.

**Tech Stack:** as before: Rust 1.99.1, `libm`, `png` 0.18, `wasmtime` 50 with fuel in the drift
crate; TypeScript, Vite, Vitest for the shell's gallery. No new dependency, no new storage request.

**Spec:**

- [Project model](../specs/2026-11-06-groovebox-project-model-design.md): "Projects and the library
  in use" (switching projects), "The files and their format" (layout, saving, opening), "What a
  project remembers".
- [Workflow A](../specs/2026-11-03-groovebox-workflow-a-design.md): "Projects", "Copying".
- [Look](../specs/2026-11-07-groovebox-look-design.md): "PROJECT" under the screens, "The header"
  (messages), "A question", `project.png`.
- [Overview](../specs/2026-10-26-groovebox-core-browser-design.md): "Open points for planning":
  "Folder requests" and "Fixed table sizes", settled below.
- [Foundation](../specs/2026-11-02-groovebox-foundation-design.md): "Storage" ("There is no request
  to copy; copying a project comes with Milestone 5").
- Research (this session): the EP-133 has 9 fixed project slots, no NEW or COPY on the device, an
  erase while stopped with no question, and switches at the bar's end while playing. The OP-XY lists
  "thousands" of projects with new, duplicate and delete. The Deluge numbers songs 0 to 999 and asks
  before a delete.

## Decisions for this plan

### The rule

As every plan so far: everything is built in its final state, as the later plans expect it. Nothing
temporary, nothing the final version does not have.

### The owner's answers

| #   | Point                     | Answer (2026-12-05)                                                                                                                                                                      |
| --- | ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | How many projects         | At most 999, as patterns. With 999 listed, NEW and COPY make nothing and say "999 projects at most" in red. The list costs a few KB of working memory                                    |
| 2   | The screen after OPEN     | PROJECT, with the opened project marked "open"; the rest of its view (pattern, track, sound, bar, pages) comes back from its view file. At start-up the view file's screen still applies |
| 3   | A project OPEN can't open | You stay in the project you had, on PROJECT, and the header says "Project 3 can't be opened" in red. The broken project stays on the list, untouched, so it can be deleted               |

### Settled by the specs, the overview's proposals, earlier rulings or the code

| #   | Point            | Settled                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | ---------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| S1  | The screen       | Look and `project.png`: MENU + step 7. "New", then every listed project in number order as "Project 3"; the open one with "open" dim at the right; an OLD one with its name dim and "old format" in red. 16 rows show at a time and scroll as the Patterns page's do. It has no pages: the encoders hold nothing and the strip is empty (Workflow A)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S2  | Reading the list | The opening, after the settings, always lists `projects/` (the stage that today runs only when no project is named), then reads the first `HEADER` (16) bytes of each listed project's `project` file: `Bad::Old` marks it OLD; a damaged or missing file lists it plain, and its OPEN fails (answer 3). A folder whose name is not a number above 0 is not listed. One read per project at each start, accepted. Past 999 folders, which only a hand-made storage can hold, the 999 lowest are listed (`shortcut:` comment)                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| S3  | The next number  | Project model: numbers are never reused. The opening sets `settings.next_project` to the larger of the settings' and the highest listed number plus 1, also when the last project opens normally (plan 3's final review note). NEW and COPY take it and add 1, and the settings are saved at once. 0, the storage-failed state's number, is no number                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S4  | The cursor       | `View::projects`, not saved in the view file, as the Patterns page's (plan 3 S15). Showing PROJECT puts it on the open project's row, as POOL lands on the selection; after OPEN on the opened project's row; after a failed OPEN on the broken project's row; after COPY it stays; after DELETE it moves to the row that took the deleted one's place, or the last row                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| S5  | The picker       | OK on a project opens its picker: Open, Copy, Delete, always all three. Open does nothing on the open project and on an OLD one, Copy on an OLD one and Delete on the open project (Workflow A), as Clear on an empty pattern and Delete on the last pattern do nothing (plan 2). Every PROJECT action does nothing while a switch, a copy or a project delete runs, as a busy sample delete does nothing (library plan), and while the open project's number is 0: after a storage failure nothing is saved until the next start (owner's decision, 2026-12-05)                                                                                                                                                                                                                                                                                                                                                                                                              |
| S6  | DELETE           | The question "Delete Project 3?", then "OK deletes, Cancel keeps", as a sound's. OK sends `Delete` of `projects/3`, which removes the folder with everything in it (Foundation). The row goes at the reply whatever the storage answers, as a refused sample delete counts as done; a folder the storage kept comes back at the next start. Undo does not cover it (Workflow B: projects are not covered)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| S7  | Switching        | OPEN and NEW (Project model, "Switching projects"): OK stops as STOP does, REC turning off. From then until the other project is open every input is dropped but the volume, a drop and the output delay, as during the opening, and the header says "Opening Project 3" in the accent over an empty main area and strip, as "Loading library" does at start-up. First the open project, its view (on PROJECT) and the settings are saved at once; a failed save ends the switch there with its red message and you stay, as leaving would lose the changes. Then the close (S8)                                                                                                                                                                                                                                                                                                                                                                                              |
| S8  | The close        | An empty version for each track whose tree is not empty in the playing pattern, every tree let go of (`unreported`), undo and redo (`forget`, the redo), the clipboard and COPY's region emptied, as they hold the old project's notes and sounds (Workflow B: not saved; Project model: no note names a sound that does not exist), `written` cleared, `files` none, `problems` and `view` new. It waits until no paste, trim, removal or unsent `DeleteSound` runs. The opening's first request waits until nothing waits in the store, so a big old project's blocks are free before a big new one is read                                                                                                                                                                                                                                                                                                                                                                 |
| S9  | OPEN             | Reads the project as start-up does from its project file on (`.prev`, view, sweep, patterns, the problems), then shows PROJECT on its row whatever its view file names (answer 2); the settings name it and are saved at once. When its project file and `.prev` both fail, the project you left opens again the same way, on PROJECT with the cursor on the broken project's row and "Project 3 can't be opened" in red (answer 3); undo, redo and the clipboard stay emptied. If that opening fails too, start-up's rule applies: a fresh factory project under the next number                                                                                                                                                                                                                                                                                                                                                                                             |
| S10 | NEW              | Workflow A and Project model: an empty project (`Project::reset`: no sounds, 4/4, the default tempo) under the next number, on STEP with `View::new()`, listed and saved at once with the settings naming it. With 999 listed: "999 projects at most" in red and nothing else happens: no stop, no save (answer 1)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S11 | The audio part   | After a switch the sending sends every value: each sound, each track's values, each slot's effect and values, master, tempo and the meter, not only those unlike a new project's (plan 3 S18), as the audio part holds the old project's; `ClearSounds` always. The close already gave it empty trees                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| S12 | COPY             | Project model ("COPY writes the highlighted project's files under the next number") and the overview's proposal "COPY reads and replaces": no new request. Copying the open project first saves it at once, so the copy holds what you see; a failed save ends the copy with its message. Then a `List` of the source folder, page by page, summing the sizes; a `Free` (the sizes plus the 9 MB `storage_reserve` must fit, as for an import, else "Storage full. Not copied"); and each listed file in list order: a `List` from its entry (the I/O buffer holds one page at a time, so no names are kept), `Begin` of `projects/7/<name>`, then a `Read` of up to 64 KB from `projects/3/<name>` and its `Append`, page by page, then `Commit`. Nothing changes the source meanwhile: no save runs and DELETE waits (S5, S14). List order puts the pattern files before `project`, so a copy cut short has no project file: listed, it cannot be opened and can be deleted |
| S13 | COPY's number    | The `PROJ` chunk of `project` and `project.prev` gets the new number and a new CRC when its CRC was good, as the number is written inside the project file (Project model); a bad chunk is copied as it is                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| S14 | COPY's end       | Done: "Copied to Project 7" in the accent, the list gains Project 7, the settings are saved at once. A failed request: "Storage full. Not copied" for `Full`, else "Not copied", in red, then a `Delete` of `projects/7`; the number stays used. You stay in your project and keep playing and editing meanwhile (Workflow A); no save starts while a copy runs and its requests go first until it ends, as a save's do (plan 3 S8). 999 listed: "999 projects at most" (answer 1)                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| S15 | The view file    | `Screen::Project` joins `Screen::ALL` at its MENU place, so the `VIEW` chunk holds 10 page bytes. View files written before this plan, which only the owner's browser holds, read shifted values, each checked as any value is: at worst a project opens on another screen or cursor                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| S16 | Messages         | New in red: "999 projects at most", "Not copied", "Storage full. Not copied". New in the accent: "Copied to Project 7", "Opening Project 3". Look's message list gains them                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |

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
  within `working_memory` (`device.rs` checks it at compile time). Raise `working_memory` in
  `budget.toml` only by what the check asks for, rounded up to 4 KB, and name it in the report.
- The platform owns the I/O buffer while a request is out: a job writes into it only in the reply
  handler of the request before an `Append`, or in a step while `out` is `None`.
- One request at a time; a job that writes (the save, the copy) runs alone from its first request to
  its last reply (plan 3 S8).
- Focused tests while iterating (`cargo test -p groovebox-core --lib -- <filter>` from
  `packages/groovebox-core`), the full core lib suite and
  `cargo clippy --workspace --all-targets -- --deny warnings` before each commit. Drift scenes run
  only with `-- --test-threads=1`. A run stopped for low memory is simply run again.
- Existing tests that break only because the opening now lists `projects/` and reads headers are
  fixed by serving them or by adding the new requests to their expected lists, never by changing
  what they test; each is named in the task's report.

## Review Focus

- **The tab closed in the middle of a switch or a copy:** the next start opens a good project, the
  one left or the one opened; a copy cut short is listed without a project file, can't be opened and
  can be deleted; no number is reused. Tasks 5 and 7 cut after each request and open the storage
  left.
- **Switching with something going on:** while playing, recording, in the count-in, with a step held
  or a paste running (no other picker, question or NOTE panel can be open on PROJECT). Nothing of
  the old project sounds or shows in the new one: no note, sound, mute, effect or meter. Task 5.
- **Two big projects:** switching from a project whose notes fill most of the note memory to another
  such project never runs out of blocks (`take` panics). Task 5.
- **Copying the open project while editing and playing:** the copy holds what was saved when COPY
  was chosen; edits made during the copy land only in the open project, in the save after the copy
  ends. Task 7.
- **Numbers never reused:** after DELETE of the highest project, a restart, a stale or missing
  settings file, or a failed copy, NEW takes a number above every folder ever made this session or
  found at start. Tasks 2, 6 and 7.

## Not in this plan

- Typed project names (a non-goal of part 1; the name chunk stays reserved).
- Switching projects at the bar's end while playing, as the EP-133 does: the spec stops playback.
- Plan 1's rulings R10, R13, R15, R16, R19 and R20, which the owner put on hold.

## Shared interfaces

```rust
// budget.toml: projects = 999  ->  budget::PROJECTS

// src/control/projects.rs (new): the list, the PROJECT screen, DELETE and COPY.
/// The projects the PROJECT screen lists, in number order, each with whether it is OLD (S1, S2).
pub(super) struct ProjectList { /* numbers: [u32; PROJECTS], old: [bool; PROJECTS], len: u16 */ }
impl ProjectList {
    pub const fn new() -> Self;
    pub fn len(&self) -> usize;
    /// The number and OLD mark of the project at `position`, from 0.
    pub fn get(&self, position: usize) -> (u32, bool);
    pub fn position(&self, number: u32) -> Option<usize>;
    /// Adds `number` in number order; false when it is listed already or 999 are.
    pub fn add(&mut self, number: u32) -> bool;
    pub fn remove(&mut self, number: u32);
    pub fn mark_old(&mut self, number: u32);
    /// 0 with none listed.
    pub fn highest(&self) -> u32;
}

// src/control/view.rs
pub enum Screen { Step, Roll, Sound, Fx, Mix, Pool, Project, Settings, Pattern, Samples }
pub enum Picker { /* as now, and */ Project(u32) }   // Open, Copy, Delete
pub enum Question { /* as now, and */ DeleteProject(u32) }
pub struct View { /* as now, and */ pub projects: Cursor }  // row 0 New, row n position n - 1

// src/control/mod.rs, `Entry`: OpenProject(u32), CopyProject(u32), DeleteProject(u32).

// In `Control`:
projects: ProjectList,
/// The switch while it runs: what it opens and the project it left (S7 to S10).
switch: Option<Switch>,      // Switch { to: To, from: u32, stage }, To::Project(u32) | To::New
/// The copy while it runs (S12 to S14).
copy: Option<ProjectCopy>,   // in projects.rs: the source, the new number, the entry and stage
/// The project folder being deleted, until its `Delete`'s reply (S6).
deleting_project: Option<u32>,
/// The next save writes the project, the view and the settings at once (S3, S7, S9, S12).
save_now: bool,
/// The audio part holds another project's values, so the sending sends every value (S11).
resend: bool,

// src/control/open.rs
Opening::Headers { position: u16 }   // after `Opening::Projects`, which now always runs (S2)
```

## File structure

- `packages/groovebox-core/budget.toml`: `projects`, and `working_memory` if the check asks.
- `src/control/projects.rs` (new): `ProjectList`, the screen's cursor and OK, DELETE, COPY.
- `src/control/open.rs`: the list stages, the next number, the switch's opening, the failed OPEN,
  the full sending. `src/control/save.rs`: `save_now`, no save while a copy runs.
- `src/control/view.rs`: `Screen::Project`, `Picker::Project`, `Question::DeleteProject`,
  `View::projects`. `src/control/pages.rs`: `MENU[6]`. `src/control/mod.rs`: the fields, entries,
  routing, the input gate, the reply chain, the switch and the close.
- `src/control/draw.rs`: the list, the picker's rows, the question, "Opening Project 3".
  `src/ui/list.rs`: a dim alert row.
- Tests: `src/control/tests/projects.rs` (new), `src/control/tests/opening.rs`,
  `src/control/tests/library.rs` (the rig's `finish`).
- `scenes/projects.scene` (new), blessed fingerprints; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`, `.changeset/groovebox-project-screen.md`.
- Specs: Project model, Workflow A, Look, Foundation, the overview.

---

### Task 1: The specs record the decisions

**Files:**

- Modify: `docs/superpowers/specs/2026-11-06-groovebox-project-model-design.md`,
  `docs/superpowers/specs/2026-10-26-groovebox-core-browser-design.md`,
  `docs/superpowers/specs/2026-11-03-groovebox-workflow-a-design.md`,
  `docs/superpowers/specs/2026-11-07-groovebox-look-design.md`,
  `docs/superpowers/specs/2026-11-02-groovebox-foundation-design.md`.

- [ ] **Step 1: Project model**

  - "The project and its parts": "A device holds at most `projects` (999) of them, a budget-profile
    number **(owner's choice, 2026-12-05)**."
  - "Switching projects": answers 2 and 3 **(owner's choice, 2026-12-05)**; S7's save first and its
    failure; S8's emptied undo, redo and clipboard; S12 to S14 for COPY; S6 for DELETE.
  - "Layout of the internal storage": the number sentence gains S3 (the larger of the settings' next
    number and the highest folder plus 1) and S13 (a copy writes its own number).
  - "Starting up": the list of projects and their headers is read before the last project (S2).

- [ ] **Step 2: The overview, Workflow A, Look and Foundation**

  - Overview, "Open points for planning": "Folder requests" and "Fixed table sizes" get "Settled in
    Milestone 5's fourth plan (2026-12-06):" with S12 and answer 1 (the queue entries stay as
    proposed).
  - Workflow A, "Projects": OPEN keeps you on PROJECT (answer 2); a project that can't be opened
    leaves you where you were (answer 3); "999 projects at most".
  - Look, "PROJECT": the cursor (S4) and the picker (S5); "The header": S16's messages and "Opening
    Project 3" while a switch runs.
  - Foundation, "Storage": "There is no request to copy; copying a project comes with Milestone 5"
    becomes "There is no request to copy: COPY on PROJECT reads each file and writes it anew
    (Project model)."

- [ ] **Step 3: Check the prose and commit**

  Run, from the repo root: `npx prettier --write` on the five specs. Read the changed paragraphs for
  em-dashes and Oxford commas.

  `git commit -m "Record the groovebox project screen decisions in the specs"`

---

### Task 2: The project list at start-up

**Files:**

- Create: `src/control/projects.rs` (`ProjectList` only for now).
- Modify: `budget.toml`, `src/control/open.rs`, `src/control/mod.rs` (the field),
  `src/control/tests/opening.rs`, `src/control/tests/library.rs` and other tests whose request lists
  grow (Global Constraints).

**Interfaces:**

- Produces: `Control::projects`, `ProjectList`, `budget::PROJECTS`; `settings.next_project` always
  above every listed number (S3).

- [ ] **Step 1: Write the failing tests**

  `ProjectList`'s own, in `projects.rs`: `projects_are_listed_in_number_order` (add 7, 2, 30: get
  gives 2, 7, 30), `a_listed_number_is_added_once`, `the_list_holds_999` (the 1,000th `add` is
  false), `remove_and_highest` (remove 30: highest 7; empty: 0).

  In `tests/opening.rs`, with `Rig::with_files`:

  - `the_opening_lists_every_project`: folders 1, 3 and 12, each with a project file, plus a
    `projects/notes/x` file; after `open()`, `projects` lists 1, 3, 12, none OLD.
  - `an_old_project_is_marked`: project 3's file has version 2 in its header: `get(1)` is (3, true).
  - `a_project_without_a_good_file_is_listed_plain`: project 3 has only a `view`: listed, not OLD.
  - `the_requests_of_an_opening`: after the settings' `Read`, a `List` of `projects`, then a `Read`
    of 16 bytes of `projects/1/project`, `projects/3/project` and `projects/12/project`, in that
    order, then the opening's requests as before.
  - `the_next_number_passes_every_folder`: settings naming project 1 with next 2, folders 1 and 9:
    `settings.next_project` is 10.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects opening`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `ProjectList` in `projects.rs` with `budget::PROJECTS` from `projects = 999`. In `open.rs`,
  `Opening::Settings` always goes on to `Opening::Projects`, which adds each listed path's first
  part that parses as a number above 0 (`ProjectList::add`) and keeps the highest; then
  `Opening::Headers { position }` reads `HEADER` bytes of each listed project's `project` file and
  marks it OLD on `read_header`'s `Bad::Old` (a `Missing` reply or a damaged header lists it plain);
  then `open_last`, which opens the named project or, with none, `open_fresh`. The next number is
  set once the list is read (S3). `open_fresh` adds the fresh project to the list, unless its number
  is 0. A failed request of these stages fails the opening as every request does (plan 3).
  `shortcut: past 999 project folders the highest ones go unlisted; list them in pages if a device ever holds more`.
  The start-up's own "can't be opened" path no longer lists again: the list is known.

- [ ] **Step 4: Run the full core lib suite**

  Fix the tests whose request lists or step counts grow (Global Constraints). Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "List the groovebox projects at start-up"`

---

### Task 3: The PROJECT screen and its picker

**Files:**

- Modify: `src/control/view.rs`, `src/control/pages.rs`, `src/control/mod.rs` (routing, entries,
  `show`), `src/control/projects.rs` (cursor and OK), `src/control/draw.rs`, `src/ui/list.rs`.
- Test: `src/control/tests/projects.rs` (new; add the module to `src/control/tests.rs`).

**Interfaces:**

- Consumes: Task 2's `projects`.
- Produces: `Screen::Project`, `Picker::Project(u32)`, `Entry::OpenProject`, `CopyProject` and
  `DeleteProject` (each does nothing until Tasks 4 to 7), `View::projects`. A `Row` with both
  `alert` and `dim` draws its text dim and its label red.

- [ ] **Step 1: Write the failing tests**

  In `tests/projects.rs`, a rig with projects 1 (open), 2 and 4 (OLD):

  - `menu_and_step_7_show_project`: MENU + step 7 shows PROJECT; the header starts "Project"; the
    strip is empty; no encoder holds an item.
  - `the_list_draws_new_and_the_projects`: rows "New", "Project 1" with "open", "Project 2",
    "Project 4" with "old format"; pixel checks as `pattern-patterns`' tests do: Project 4's text
    dim, its label red.
  - `showing_project_lands_on_the_open_project` (S4): from STEP, MENU + 7: the cursor is on row 1.
  - `arrows_move_over_the_list` and `seventeen_projects_scroll` (as the Patterns page's).
  - `ok_on_a_project_opens_its_picker`: rows Open, Copy, Delete; CANCEL closes it.

  In `view.rs`'s tests: `the_view_file_keeps_project_as_the_screen` (written and read back). In
  `list.rs`'s tests: `a_dim_alert_row_has_a_red_label`.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects view list`. Expected: FAIL.

- [ ] **Step 3: Implement**

  `Screen::Project` between `Pool` and `Settings`, named "Project", in `ALL` (S15) and at `MENU[6]`;
  `paged` gives itself; `pages.rs` gives it no items. `show` lands the cursor on the open project's
  row (S4). Arrows, - and + move `View::projects` as `move_in_patterns` does over
  `projects.len() + 1` rows; OK on row 0 does nothing until Task 6, on a project opens
  `Picker::Project(number)` and ends held repeats. `entry` and `picker_rows` give its three rows.
  `draw.rs` draws the list as the Patterns page's (`ROW_FIRST`, `LIST_VISIBLE`) and the picker's
  rows "Open", "Copy", "Delete". `draw_rows`: alert and dim together give (`DIM`, `RECORD`).

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Show the groovebox projects on the PROJECT screen"`

---

### Task 4: DELETE

**Files:**

- Modify: `src/control/projects.rs`, `src/control/mod.rs` (the entry, the question's OK, the reply
  chain, `put_request`), `src/control/view.rs`, `src/control/draw.rs`.
- Test: `src/control/tests/projects.rs`.

**Interfaces:**

- Produces: `Question::DeleteProject(u32)`, `Control::deleting_project`, and `busy(&self) -> bool`
  in `projects.rs`: a switch, a copy or a project delete runs, or the open project's number is 0
  (S5), used by every PROJECT action from here on.

- [ ] **Step 1: Write the failing tests**

  - `delete_asks_first`: Delete on Project 2: the question "Delete Project 2?" and "OK deletes,
    Cancel keeps"; CANCEL keeps it.
  - `ok_deletes_the_folder`: OK sends exactly `Delete { path: "projects/2" }`; after `settle`, the
    list is 1 and 4 and storage holds no file under `projects/2/`; the cursor is on Project 4's row
    (S4).
  - `a_refused_delete_still_takes_the_row` (S6): the storage answers `Failed`: the row goes.
  - `the_open_project_is_not_deleted` (S5): Delete on Project 1 does nothing: no question.
  - `deleting_the_highest_keeps_its_number` (S3): delete Project 4, then a restart (`Rig` built on
    the storage left): `settings.next_project` is still 5.
  - `nothing_happens_while_a_delete_runs`: a second OK on a picker entry before the reply does
    nothing.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects`. Expected: FAIL.

- [ ] **Step 3: Implement**

  The question is drawn as a sound's (`draw.rs`, the `Question` match). Its OK sets
  `deleting_project` and puts the `Delete` out through `put_request`, as a sample delete's turn
  does; its reply, whatever its status, removes the number from `projects`, keeps the cursor on its
  position (clamped) and clears `deleting_project`.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Delete groovebox projects"`

---

### Task 5: OPEN

**Files:**

- Modify: `src/control/mod.rs` (the switch, the close, the input gate, the reply chain),
  `src/control/open.rs` (the switch's opening, the failed OPEN, `resend`), `src/control/save.rs`
  (`save_now`), `src/control/draw.rs` ("Opening Project 3"), `src/control/tests/library.rs`
  (`Rig::finish`).
- Test: `src/control/tests/projects.rs`.

**Interfaces:**

- Consumes: Task 2's list, Task 4's `busy`, plan 3's opening and save.
- Produces: `Control::switch`, `save_now`, `resend`; `close(&mut self, sample, versions, store)`
  (S8), used again by Task 6; `Rig::finish(&mut self, sample) -> Vec<Request>`: steps and serves
  until no request is out and neither a switch nor a copy runs, panicking after 10,000 rounds.

- [ ] **Step 1: Write the failing tests**

  Rig: project 1 open (a synth on T1 pad 1, notes in pattern 1, T2 muted, a delay in T1's slot 1,
  tempo 100, 3/4); project 2 saved by `write_project` with its own sound, notes in pattern 2 and a
  view on ROLL, T3.

  - `open_shows_the_other_project_on_project` (answer 2): Open on Project 2, `finish`: project 2's
    sound, notes and tempo; pattern 2 current, T3 selected; the screen is PROJECT with the cursor on
    Project 2's row, marked "open"; `settings.last_project` 2, saved in storage.
  - `open_saves_the_project_left_first` (S7): a turn on project 1 just before OK: the requests start
    with project 1's save (its project file and view; the settings still name project 1 and are
    unchanged) before any `Read` of `projects/2/`; project 1's view file names PROJECT.
  - `a_failed_save_keeps_you_where_you_were` (S7): the save's `Commit` answers `Full`: "Storage
    full. Not saved", project 1 still open, inputs taken again.
  - `open_stops_and_disarms` (S7): playing with REC on: a `Stop` is sent, REC is off.
  - `a_switch_in_the_count_in_with_a_step_held` (Review Focus): REC armed, PLAY in the count-in,
    step 3 held, a paste of a track running: Open on Project 2; no take or pasted note lands in
    either project; project 2's notes are as saved; project 1's file holds no half paste.
  - `inputs_wait_for_the_switch`: a turn during the switch changes nothing; the header says "Opening
    Project 2", the main area and strip are empty; the volume still turns.
  - `the_audio_part_hears_only_the_new_project` (S8, S11): the messages after OK: empty versions of
    T1's tree, `ClearSounds`, project 2's sound, every track and slot value (T1 slot 1 back to
    Empty), master, tempo 120 and the meter of 1 bar in 4/4, then project 2's pattern 2 trees.
  - `the_old_project_lets_go` (S8): after the switch undo says "Nothing to undo", paste says
    "Nothing to paste" and the store holds only project 2's blocks.
  - `a_project_that_cant_open_leaves_you_where_you_were` (answer 3): project 3 with a damaged
    `project` and no `.prev`: after Open on it, project 1 is open with its sound and notes, PROJECT
    shows with the cursor on Project 3, the header says "Project 3 can't be opened" in red, and
    nothing under `projects/3/` changed.
  - `open_does_nothing_on_the_open_or_an_old_project` (S5).
  - `two_full_projects_switch` (Review Focus): projects 1 and 2 each with notes filling 90% of the
    note memory: Open on 2 and back on 1 finish without a panic, each with all its notes.
  - `a_switch_cut_after_each_request_opens_a_good_project` (Review Focus): for each request of a
    switch, a rig on a copy of the storage left at that point opens project 1 or project 2, whole.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects`. Expected: FAIL.

- [ ] **Step 3: Implement**

  OK on Open (not `busy`, not the open or an OLD project) stops (`stop`), closes the picker, sets
  `switch` and `save_now`. `start_save` treats the project, the view and the settings as due while
  `save_now` is set and clears it as it starts; `end_save` with a failure ends a waiting switch. The
  input gate (`open` in `step`) also needs `switch` to be none; `draw` says "Opening Project n"
  while `switch` runs. When the save has ended good (or found nothing to write) and no paste, trim,
  removal or unsent message runs, `close` (S8) runs, `project_number` takes the new number,
  `project.reset()`, `audio_sounds` and `resend` are set and `Opening::Project` starts, its first
  request once `store.waiting()` is false. In `send_part`, `resend` makes every value, slot effect
  and the meter go; it clears at the end. `opened` ends the switch: PROJECT, the cursor on the row
  (S4), `settings.last_project`, `save_now`. The project stage's "can't be opened" goes, during a
  switch whose `from` was not tried yet, to the opening of `from` with `cant_open` kept (answer 3);
  otherwise as today.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Open another groovebox project from the PROJECT screen"`

---

### Task 6: NEW

**Files:**

- Modify: `src/control/projects.rs`, `src/control/mod.rs`, `src/control/open.rs`.
- Test: `src/control/tests/projects.rs`.

**Interfaces:**

- Consumes: Task 5's switch, `close`, `resend`, `save_now`.

- [ ] **Step 1: Write the failing tests**

  - `new_opens_an_empty_project_on_step` (S10): with projects 1 and 4 listed and next 5: OK on New,
    `finish`: project 5 open, no sounds, 4/4 at the default tempo, STEP with T1; the list is 1, 4,
    5; storage holds `projects/5/project` and settings naming 5 with next 6.
  - `new_saves_the_project_left_first` (S7).
  - `new_resets_the_audio_part` (S11): every track and slot value at its default, `ClearSounds`, the
    meter of a new project, no sound.
  - `with_999_projects_new_says_so` (answer 1): "999 projects at most" in red; no `Stop`, no
    request, the same project open.
  - `new_after_deleting_the_highest_skips_its_number` (S3): delete Project 4, NEW makes Project 5.

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects`. Expected: FAIL.

- [ ] **Step 3: Implement**

  OK on row 0, not `busy`, with fewer than 999 listed: a switch to `To::New`. After `close`, the
  project number is `settings.next_project` (then plus 1), `project.reset()`, the list gains it, and
  the opening starts at `Opening::Sending`. `opened` leaves the view `View::new()` (STEP) and sets
  `save_now`, which saves the new project's file and the settings at once.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Make new groovebox projects"`

---

### Task 7: COPY

**Files:**

- Modify: `src/control/projects.rs` (the copy job), `src/control/mod.rs` (the entry, the reply
  chain, `put_request`), `src/control/save.rs` (no save while a copy runs).
- Test: `src/control/tests/projects.rs`.

**Interfaces:**

- Consumes: `busy`, `save_now`, `format::Crc`, `HEADER`, the `PROJ` layout (plan 3, Shared formats:
  the number is the content's first `u32`).

- [ ] **Step 1: Write the failing tests**

  - `copy_writes_every_file_under_the_next_number` (S12): Copy on Project 2 (pattern files 1 and 3,
    `project`, `project.prev`, `view`, one `pattern-5.damaged`): storage holds the same names under
    `projects/5/`, byte for byte but for `PROJ`'s number; "Copied to Project 5" in the accent; the
    list gains 5; the cursor stays on Project 2; settings next 6, saved.
  - `the_requests_of_a_copy`: `List projects/2` from 0, `Free`, then per file a `List projects/2`
    from its entry, `Begin`, `Read` and `Append` pairs, `Commit`, in list order (`pattern-1`,
    `pattern-3`, `pattern-5.damaged`, `project`, `project.prev`, `view`).
  - `a_copied_project_names_its_number` (S13): opening Project 5's `project` with `read_chunks`
    passes every CRC and its `PROJ` number is 5; a `project.prev` with a bad `PROJ` CRC is copied
    unchanged.
  - `a_big_pattern_file_is_copied_in_pages`: a 200 KB pattern file comes out the same.
  - `copying_the_open_project_saves_it_first` (S12): a turn on project 1, then Copy on Project 1:
    the save's requests come first and the copy holds the turned value.
  - `editing_during_a_copy_lands_after_it` (Review Focus): a turn between the copy's requests: no
    save request until the copy's last reply; the copy lacks the turn, project 1's next save has it.
  - `storage_too_full_for_a_copy` (S12): `Free` answers less than the sizes plus 9,000,000: "Storage
    full. Not copied" in red, no `Begin`, the number used (next 6).
  - `a_failed_copy_deletes_its_folder` (S14): the second `Append` answers `Failed`: "Not copied" in
    red, then `Delete projects/5`; the list has no 5; NEW then makes Project 6.
  - `a_copy_cut_short_lists_without_opening` (Review Focus): storage left after the `pattern-3`
    `Commit`: a restart lists 5 plain and Open on it says "Project 5 can't be opened".
  - `copy_does_nothing_on_an_old_project` and `with_999_projects_copy_says_so` (answer 1).

- [ ] **Step 2: Run them to see them fail**

  Run: `cargo test -p groovebox-core --lib -- projects`. Expected: FAIL.

- [ ] **Step 3: Implement**

  OK on Copy (not `busy`, not OLD, fewer than 999 listed): for the open project `save_now` first and
  the copy waits for the save's end (a failure ends it, its message stays); then the number
  (`settings.next_project`, plus 1, `save_now` for the settings once the copy ends), the `List` of
  the source in pages summing the sizes, `Free`, and the files as S12 says: each file's name comes
  from a `List` from its entry, each `Read` asks for the whole I/O buffer from the first byte not
  yet copied and its `Append` writes what came; a `Read` that gives less than the buffer ends the
  file. In the first page of a file named `project` or `project.prev`, when the `PROJ` chunk's CRC
  is good, its first content `u32` takes the new number and the CRC is computed anew (`Crc`).
  `start_save` returns while `copy` runs. The end and the failures as S14 says.

- [ ] **Step 4: Run them to see them pass**

  Same command, then the full core lib suite. Expected: PASS.

- [ ] **Step 5: Commit**

  `git commit -m "Copy groovebox projects"`

---

### Task 8: The scene, the gallery and a look

**Files:**

- Create: `packages/groovebox-core/scenes/projects.scene`, `.changeset/groovebox-project-screen.md`.
- Modify: blessed `.fingerprints` and frames; `apps/groovebox/source/gallery/states.ts`,
  `apps/groovebox/tests/gallery.test.ts`.

- [ ] **Step 1: Write the scene**

  `projects.scene`, on the factory project (Project 1): Kick on T1 is put on step 1 and step 9.
  MENU + step 7. Frame: New and Project 1 "open". OK on New. Frame: STEP of the empty Project 2.
  MENU + step 7, up onto Project 1, OK. Frame: the picker. Down onto Copy, OK; wait for the copy.
  Frame: "Copied to Project 3". Down onto Project 3, OK, down twice onto Delete, OK. Frame: "Delete
  Project 3?". OK. Up onto Project 1, OK, Open. Frame: PROJECT with Project 1 "open". PLAY for one
  bar: its audio is fingerprinted (the Kick steps sound again, so the audio part got project 1).

- [ ] **Step 2: Build and bless**

  Run, from `packages/groovebox-core`: `node build.js && node build.js --fallback`, then
  `GROOVEBOX_BLESS=1 cargo test -p groovebox-drift -- --test-threads=1`. Expected changes: every
  frame with MENU held gains the Project tile on step 7; `reopen` and `open-problems` change their
  `storage` and second start-up (the list and header reads), moving no frame; the new scene's
  fingerprints. Stop and report any other frame or audio change. Restore byte-only PNG re-encodes as
  in the earlier plans.

- [ ] **Step 3: The gallery**

  `states.ts` gains "PROJECT with Project 1 open" (approved `project.png`), "A project's picker",
  "Delete Project 3?" (approved `question.png`) and "PROJECT after OPEN". `gallery.test.ts` lists
  `projects`. Run, from `apps/groovebox`: `npx vitest run tests/gallery.test.ts`,
  `npx eslint source/gallery/states.ts tests/gallery.test.ts`, `npm run typecheck`. Expected: PASS.

- [ ] **Step 4: The changeset**

```markdown
---
'groovebox': minor
'groovebox-core': minor
---

The groovebox now keeps several projects: the PROJECT screen lists them with NEW first, and each
project's picker opens, copies or deletes it. The open project is saved before another one opens.
```

- [ ] **Step 5: Run clippy and commit**

  Run: `cargo clippy --workspace --all-targets -- --deny warnings`. Expected: no warnings.

  `git commit -m "Add the groovebox project screen scene"`

- [ ] **Step 6: The owner looks**

  Ask the owner to open the gallery and the app: NEW, OPEN, COPY and DELETE in the browser, a reload
  after each. What the owner changes is built, re-blessed as in Step 2 and committed; nothing
  changed: no commit.
