//! The context menu: SHIFT + OK, or OK on a list's row, opens it for what the cursor is on, one
//! list of its values and actions (Workflow A).

use super::pages::{ItemDef, NOTE};
use super::samples::Row;
use super::steps::{grid_keys, is_of};
use super::view::{PatternAction, Question, Screen, StepCursor};
use super::{Control, To};
use crate::library::FileId;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::store::Store;

/// What the open context menu is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenu {
    /// The notes of a cell of STEP or ROLL: the cell it opened on, from which Position counts, and
    /// the ticks NUDGE moved its notes since (Groove S12).
    Cell { from: StepCursor, nudge: i32 },
    /// The pattern in this slot, on PATTERN's Patterns page (S8).
    Pattern(u16),
    /// The project with this number, on PROJECT (S5).
    Project(u32),
    /// This sound of the pool, on POOL (S11).
    Sound(SoundNumber),
    /// This file of the library, on SAMPLES.
    File(FileId),
}

/// What an action line of a context menu does with the menu's target (`Control::run_action`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuAction {
    Switch,
    Open,
    Copy,
    Paste,
    Clear,
    Delete,
}

impl MenuAction {
    /// The name its line shows.
    pub fn name(self) -> &'static str {
        match self {
            Self::Switch => "Switch",
            Self::Open => "Open",
            Self::Copy => "Copy",
            Self::Paste => "Paste",
            Self::Clear => "Clear",
            Self::Delete => "Delete",
        }
    }
}

impl ContextMenu {
    /// How many kinds of targets have a menu.
    pub const KINDS: usize = 5;

    /// The place of this kind of target in `View::menu_cursors`.
    pub fn kind(self) -> usize {
        match self {
            Self::Cell { .. } => 0,
            Self::Pattern(_) => 1,
            Self::Project(_) => 2,
            Self::Sound(_) => 3,
            Self::File(_) => 4,
        }
    }

    /// The values its lines change, from the top, those an encoder holds with its number.
    pub fn values(self) -> &'static [ItemDef] {
        match self {
            Self::Cell { .. } => &NOTE,
            Self::Pattern(_) | Self::Project(_) | Self::Sound(_) | Self::File(_) => &[],
        }
    }

    /// The actions its lines run, under its values.
    pub fn actions(self) -> &'static [MenuAction] {
        match self {
            Self::Cell { .. } => &[],
            Self::Pattern(_) => &[
                MenuAction::Switch,
                MenuAction::Copy,
                MenuAction::Paste,
                MenuAction::Clear,
                MenuAction::Delete,
            ],
            Self::Project(_) => &[MenuAction::Open, MenuAction::Copy, MenuAction::Delete],
            Self::Sound(_) | Self::File(_) => &[MenuAction::Delete],
        }
    }

    /// The action that line `line` runs; none on a value's line.
    pub fn action(self, line: usize) -> Option<MenuAction> {
        self.actions()
            .get(line.checked_sub(self.values().len())?)
            .copied()
    }

    /// How many lines it has.
    pub fn lines(self) -> usize {
        self.values().len() + self.actions().len()
    }
}

impl Control {
    /// The context menu of what the cursor is on: on STEP and ROLL its cell's where a note of the
    /// selected sound starts in the cell, the cursor's grid step, of the row's pitch on ROLL (S11);
    /// on the Patterns page, PROJECT and POOL the row's, below the first; and on SAMPLES a file's,
    /// unless a delete runs or the import replaces a file: deletes run one at a time, and never
    /// with a replace. None anywhere else.
    pub(super) fn menu_target(&self, sample: u64, store: &Store<'_>) -> Option<ContextMenu> {
        match self.view.screen {
            Screen::Step | Screen::Roll => {
                let sound = self.track().selected_sound?;
                let from = self.cursor_at(sample);
                let pitch = self.cell_pitch();
                let keys = grid_keys(from, self.grid(), self.project.signature);
                store
                    .reader()
                    .notes(self.track_tree(), keys.start)
                    .take_while(|note| keys.contains(&note.key()))
                    .any(|note| is_of(&note, sound, pitch))
                    .then_some(ContextMenu::Cell { from, nudge: 0 })
            }
            Screen::Pattern if self.on_patterns() => {
                let position = self.view.patterns.item.checked_sub(1)?;
                Some(ContextMenu::Pattern(
                    self.project.list.slot(position as u16),
                ))
            }
            Screen::Project => {
                let position = self.view.projects.item.checked_sub(1)?;
                Some(ContextMenu::Project(self.projects.get(position).0))
            }
            Screen::Pool => {
                let position = self.view.pool.cursor.item.checked_sub(1)?;
                Some(ContextMenu::Sound(
                    self.project.pool.sounds()[position].number,
                ))
            }
            Screen::Samples if self.delete.is_none() && self.import.replacing().is_none() => {
                match self.view.samples.on? {
                    Row::File(file) => Some(ContextMenu::File(file)),
                    Row::Up | Row::Folder(_) => None,
                }
            }
            _ => None,
        }
    }

    /// Opens `menu` on the line its kind used last (`View::menu_cursors`), and the held arrows, -
    /// and + stop repeating. For a cell the step cursor takes the cell as shown and following stops
    /// (S11), and for a file the preview stops (`stop_preview`).
    pub(super) fn open_context_menu(
        &mut self,
        menu: ContextMenu,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        match menu {
            ContextMenu::Cell { from, .. } => {
                self.view.steps = from;
                self.view.following = false;
            }
            ContextMenu::File(_) => self.stop_preview(sample, messages),
            ContextMenu::Pattern(_) | ContextMenu::Project(_) | ContextMenu::Sound(_) => {}
        }
        self.view.context_menu = Some(menu);
        self.end_held_repeats();
    }

    /// Runs `action` on what `menu`, which just closed, was for. In a pattern's menu Switch acts as
    /// SHIFT + the pattern's step (`switch_pattern`), and does nothing with a step held or once the
    /// waiting switch is set (`may_switch`, S9, S10); Copy copies the pattern (`copy_pattern`,
    /// S11), also with a step held; Paste pastes onto it (`paste_pattern`, S12), Clear asks to
    /// clear it and Delete to delete it (`ask_pattern`, S13, S14), none of which acts with a step
    /// held (S10); Clear asks nothing of a pattern with no notes and Delete nothing while one
    /// pattern alone is listed. In a project's Open switches to it (`begin_switch`), Copy copies it
    /// (`copy_project`) and Delete asks to delete it, none of which acts while PROJECT is `busy`;
    /// Open and Delete do nothing on the open project, and Open and Copy nothing on one that is not
    /// `usable` (S5). In a sound's and a file's Delete asks to delete it.
    pub(super) fn run_action(
        &mut self,
        menu: ContextMenu,
        action: MenuAction,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        match (menu, action) {
            (ContextMenu::File(file), MenuAction::Delete) => {
                self.view.question = Some(Question::DeleteFile(file));
            }
            (ContextMenu::Sound(sound), MenuAction::Delete) => {
                self.view.question = Some(Question::DeleteSound(sound));
            }
            (ContextMenu::Pattern(slot), MenuAction::Switch) => {
                if self.may_switch(sample) {
                    self.stand_in = false;
                    self.switch_pattern(slot, sample, messages, versions, store);
                }
            }
            (ContextMenu::Pattern(slot), MenuAction::Copy) => self.copy_pattern(slot, store),
            (ContextMenu::Pattern(slot), MenuAction::Paste) => {
                if self.held_steps().next().is_none() {
                    self.paste_pattern(slot, sample, store);
                }
            }
            (ContextMenu::Pattern(slot), MenuAction::Clear) => {
                if self.held_steps().next().is_none()
                    && self.project.patterns[usize::from(slot)].notes != 0
                {
                    self.ask_pattern(PatternAction::Clear, slot, store);
                }
            }
            (ContextMenu::Pattern(slot), MenuAction::Delete) => {
                if self.held_steps().next().is_none() && self.project.list.len() > 1 {
                    self.ask_pattern(PatternAction::Delete, slot, store);
                }
            }
            (ContextMenu::Project(number), MenuAction::Open) => {
                if !self.busy() && number != self.project_number && self.projects.usable(number) {
                    self.begin_switch(To::Project(number), sample, messages, versions, store);
                }
            }
            (ContextMenu::Project(number), MenuAction::Copy) => {
                if !self.busy() && self.projects.usable(number) {
                    self.copy_project(number);
                }
            }
            (ContextMenu::Project(number), MenuAction::Delete) => {
                if !self.busy() && number != self.project_number {
                    self.view.question = Some(Question::DeleteProject(number));
                }
            }
            _ => unreachable!("a menu runs only its own actions"),
        }
    }

    /// Whether the open context menu is a cell's, which keeps its cell, its bar and its pattern and
    /// whose notes are the edited ones until it closes.
    pub(super) fn in_cell_menu(&self) -> bool {
        matches!(self.view.context_menu, Some(ContextMenu::Cell { .. }))
    }
}
