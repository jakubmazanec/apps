//! The PROJECT screen: New, then a picker for each project of the list (Workflow A).

use super::view::{Cursor, Picker, moved, scrolled};
use super::{Control, Switch, To};
use crate::budget;
use crate::input::Button;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::RECORD;
use crate::queue::Producer;
use crate::storage::Path;
use crate::store::Store;
use crate::ui::layout::LIST_VISIBLE;
use core::fmt::Write;

/// The projects the PROJECT screen lists, in number order, each with whether it is OLD (S1, S2).
pub(super) struct ProjectList {
    numbers: [u32; budget::PROJECTS],
    old: [bool; budget::PROJECTS],
    len: u16,
}

impl ProjectList {
    pub const fn new() -> Self {
        Self {
            numbers: [0; budget::PROJECTS],
            old: [false; budget::PROJECTS],
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        usize::from(self.len)
    }

    /// The number and OLD mark of the project at `position`, from 0.
    pub fn get(&self, position: usize) -> (u32, bool) {
        (self.numbers[position], self.old[position])
    }

    /// Where `number` is listed, or where it would go.
    fn search(&self, number: u32) -> Result<usize, usize> {
        self.numbers[..self.len()].binary_search(&number)
    }

    pub fn position(&self, number: u32) -> Option<usize> {
        self.search(number).ok()
    }

    /// Adds `number` in number order; false when it is listed already or 999 are.
    pub fn add(&mut self, number: u32) -> bool {
        let Err(at) = self.search(number) else {
            return false;
        };
        if self.len() == budget::PROJECTS {
            return false;
        }
        let end = self.len();
        self.numbers.copy_within(at..end, at + 1);
        self.old.copy_within(at..end, at + 1);
        (self.numbers[at], self.old[at]) = (number, false);
        self.len += 1;
        true
    }

    pub fn remove(&mut self, number: u32) {
        let Some(at) = self.position(number) else {
            return;
        };
        let end = self.len();
        self.numbers.copy_within(at + 1..end, at);
        self.old.copy_within(at + 1..end, at);
        self.len -= 1;
    }

    pub fn mark_old(&mut self, number: u32) {
        if let Some(at) = self.position(number) {
            self.old[at] = true;
        }
    }

    /// 0 with none listed.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "the PROJECT screen's NEW takes it")
    )]
    pub fn highest(&self) -> u32 {
        self.numbers[..self.len()].last().copied().unwrap_or(0)
    }
}

/// The folder of project `number`.
pub(super) fn folder(number: u32) -> Path {
    let mut path = Path::new();
    write!(path, "projects/{number}").expect("writing to a label never fails");
    path
}

impl Control {
    /// An arrow, - or + on PROJECT moves its cursor over New and the listed projects as in a list
    /// (`moved`) by as many rows as fit (S4).
    pub(super) fn move_in_projects(&mut self, button: Button) {
        let cursor = &mut self.view.projects;
        let item = moved(button, cursor.item, self.projects.len(), LIST_VISIBLE);
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, LIST_VISIBLE),
        };
    }

    /// Puts PROJECT's cursor on project `number`'s row, scrolled as far as it must, or on New
    /// while that project is not listed (S4).
    pub(super) fn land_on_project(&mut self, number: u32) {
        let item = self
            .projects
            .position(number)
            .map_or(0, |position| position + 1);
        let cursor = &mut self.view.projects;
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, LIST_VISIBLE),
        };
    }

    /// Whether a PROJECT action must do nothing: a switch or a project delete runs, or the open
    /// project has no number, as after a storage failure (S5).
    pub(super) fn busy(&self) -> bool {
        self.switch.is_some() || self.deleting_project.is_some() || self.project_number == 0
    }

    /// The storage's reply to the `Delete` of project `number`: whatever it answers, the row goes,
    /// and a folder the storage kept comes back at the next start (S6). The cursor goes to the
    /// row's place, or to the last row, wherever it moved meanwhile (S4).
    pub(super) fn project_deleted(&mut self, number: u32) {
        self.deleting_project = None;
        let cursor = &mut self.view.projects;
        let item = self
            .projects
            .position(number)
            .map_or(cursor.item, |position| position + 1);
        self.projects.remove(number);
        let item = item.min(self.projects.len());
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, LIST_VISIBLE),
        };
        self.put_request();
    }

    /// OK on PROJECT: on a project it opens the project's picker (S5), taking the arrows, - and +
    /// that are held, as a picker does. On New it switches to an empty project under the next
    /// number, or with 999 listed says so and does nothing else (S10, answer 1).
    pub(super) fn ok_in_projects(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        match self.view.projects.item.checked_sub(1) {
            Some(position) => {
                self.view
                    .highlight(Picker::Project(self.projects.get(position).0), 0);
                self.end_held_repeats();
            }
            None if self.busy() => {}
            None if self.projects.len() == budget::PROJECTS => {
                self.say("999 projects at most", RECORD);
            }
            None => self.begin_switch(
                To::New(self.settings.next_project),
                sample,
                messages,
                versions,
                store,
            ),
        }
    }

    /// Starts the switch to `to`: it stops as STOP does, and the open project, its view and the
    /// settings are saved at once, before the close (S7).
    pub(super) fn begin_switch(
        &mut self,
        to: To,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.stop(sample, messages, versions, store);
        self.switch = Some(Switch {
            to,
            from: self.project_number,
            closed: false,
        });
        self.save_now = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_are_listed_in_number_order() {
        let mut list = ProjectList::new();

        for number in [7, 2, 30] {
            assert!(list.add(number));
        }

        assert_eq!(list.len(), 3);
        assert_eq!([0, 1, 2].map(|position| list.get(position).0), [2, 7, 30]);
    }

    #[test]
    fn a_listed_number_is_added_once() {
        let mut list = ProjectList::new();

        assert!(list.add(5));
        assert!(!list.add(5));

        assert_eq!(list.len(), 1);
    }

    #[test]
    fn the_list_holds_999() {
        let mut list = ProjectList::new();

        assert!((1..=999).all(|number| list.add(number)));

        assert!(!list.add(1_000));
        assert_eq!(list.len(), 999);
    }

    #[test]
    fn remove_and_highest() {
        let mut list = ProjectList::new();
        assert_eq!(list.highest(), 0);
        for number in [7, 2, 30] {
            list.add(number);
        }

        list.remove(30);

        assert_eq!((list.highest(), list.len()), (7, 2));
        list.remove(7);
        list.remove(2);
        assert_eq!(list.highest(), 0);
    }
}
