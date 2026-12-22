//! The context menu: OK or SHIFT + OK opens it for what the cursor is on, one list of its values
//! (Workflow A).

use super::Control;
use super::pages::{ItemDef, NOTE};
use super::steps::{grid_keys, is_of};
use super::view::{Screen, StepCursor};
use crate::message::{MESSAGE_QUEUE, Message};
use crate::queue::Producer;
use crate::store::Store;

/// What the open context menu is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContextMenu {
    /// The notes of a cell of STEP or ROLL: the cell it opened on, from which Position counts, and
    /// the ticks NUDGE moved its notes since (Groove S12).
    Cell { from: StepCursor, nudge: i32 },
}

impl ContextMenu {
    /// How many kinds of targets have a menu.
    pub const KINDS: usize = 1;

    /// The place of this kind of target in `View::menu_cursors`.
    pub fn kind(self) -> usize {
        match self {
            Self::Cell { .. } => 0,
        }
    }

    /// The values its lines change, from the top, those an encoder holds with its number.
    pub fn values(self) -> &'static [ItemDef] {
        match self {
            Self::Cell { .. } => &NOTE,
        }
    }

    /// How many lines it has.
    pub fn lines(self) -> usize {
        self.values().len()
    }
}

impl Control {
    /// The context menu of what the cursor is on: on STEP and ROLL its cell's where a note of the
    /// selected sound starts in the cell, the cursor's grid step, of the row's pitch on ROLL (S11).
    /// None anywhere else.
    pub(super) fn menu_target(&self, sample: u64, store: &Store<'_>) -> Option<ContextMenu> {
        if !matches!(self.view.screen, Screen::Step | Screen::Roll) {
            return None;
        }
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

    /// Opens `menu` on the line its kind used last (`View::menu_cursors`), and the held arrows, -
    /// and + stop repeating. For a cell the step cursor takes the cell as shown and following stops
    /// (S11).
    pub(super) fn open_context_menu(
        &mut self,
        menu: ContextMenu,
        _sample: u64,
        _messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        match menu {
            ContextMenu::Cell { from, .. } => {
                self.view.steps = from;
                self.view.following = false;
            }
        }
        self.view.context_menu = Some(menu);
        self.end_held_repeats();
    }

    /// Whether the open context menu is a cell's, which keeps its cell, its bar and its pattern and
    /// whose notes are the edited ones until it closes.
    pub(super) fn in_cell_menu(&self) -> bool {
        matches!(self.view.context_menu, Some(ContextMenu::Cell { .. }))
    }
}
