//! The PROJECT screen: New, then a picker for each project of the list (Workflow A).

use super::open::listed;
use super::view::{Cursor, Picker, moved, scrolled};
use super::{Control, Switch, To};
use crate::budget;
use crate::format::{HEADER, put_chunk, take_chunk};
use crate::input::Button;
use crate::label::Label;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::queue::Producer;
use crate::storage::{Memory, Path, Reply, Request, Status};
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

    /// Whether `number` is listed and not OLD, so that OPEN and COPY act on it (S5).
    pub fn usable(&self, number: u32) -> bool {
        self.position(number)
            .is_some_and(|position| !self.old[position])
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

/// The copy of project `from` (S12 to S14): the number it makes, 0 until its first request takes
/// it, the list entry of the next file to copy and how many the source folder lists, the name of
/// the file it copies and the request it waits for.
pub(super) struct ProjectCopy {
    from: u32,
    to: u32,
    entry: u32,
    files: u32,
    name: Path,
    stage: Stage,
}

/// The request a copy waits for.
#[derive(Clone, Copy)]
enum Stage {
    /// The source folder's `List` page from `entry`, and the bytes of the files before it.
    Sizing(u64),
    /// The `Free`, which the files' bytes and the storage reserve must fit in.
    Freeing(u64),
    /// The `List` page whose first record names the file at `entry`.
    Naming,
    Beginning,
    /// The `Read` of the file from byte `at`.
    Reading(u64),
    /// The `Append` of the `length` bytes read from byte `at`.
    Appending {
        at: u64,
        length: u32,
    },
    Committing,
    /// The `Delete` of the half-made folder, after a failed request.
    Deleting,
}

impl ProjectCopy {
    fn request(&self) -> Request {
        let file = |number| {
            let mut path = folder(number);
            write!(path, "/{}", self.name.as_str()).expect("writing to a label never fails");
            path
        };
        match self.stage {
            Stage::Sizing(_) | Stage::Naming => Request::List {
                folder: folder(self.from),
                from: self.entry,
            },
            Stage::Freeing(_) => Request::Free,
            Stage::Beginning => Request::Begin {
                file: file(self.to),
            },
            Stage::Reading(at) => Request::Read {
                file: file(self.from),
                at,
                length: budget::IO_BUFFER as u32,
            },
            Stage::Appending { length, .. } => Request::Append {
                from: Memory::Io,
                offset: 0,
                length,
            },
            Stage::Committing => Request::Commit,
            Stage::Deleting => Request::Delete {
                path: folder(self.to),
            },
        }
    }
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

    /// Whether a PROJECT action must do nothing: a switch, a copy or a project delete runs, or the
    /// open project has no number, as after a storage failure (S5).
    pub(super) fn busy(&self) -> bool {
        self.switch.is_some()
            || self.copy.is_some()
            || self.deleting_project.is_some()
            || self.project_number == 0
    }

    /// Copy in project `from`'s picker (S12): with 999 listed it says so and does nothing else
    /// (answer 1). Otherwise the copy waits for its turn (`start_copy`), after a save at once when
    /// it copies the open project, so that the copy holds what you see.
    pub(super) fn copy_project(&mut self, from: u32) {
        if self.projects.len() == budget::PROJECTS {
            return self.say("999 projects at most", RECORD);
        }
        self.save_now |= from == self.project_number;
        self.copy = Some(ProjectCopy {
            from,
            to: 0,
            entry: 0,
            files: 0,
            name: Path::new(),
            stage: Stage::Sizing(0),
        });
        self.put_request();
    }

    /// Whether a copy runs, from its first request to its last reply: its requests go first and no
    /// save starts meanwhile (S14).
    pub(super) fn copying(&self) -> bool {
        self.copy.as_ref().is_some_and(|copy| copy.to != 0)
    }

    /// Puts out the first request of a copy that waits, once it may start as a save does (S8): no
    /// request is out or waits, no save is due, no sample delete runs and the import writes no
    /// file. The copy takes the next number, which the settings skip from now on (S3). Gives
    /// whether it did.
    pub(super) fn start_copy(&mut self) -> bool {
        let Some(copy) = &mut self.copy else {
            return false;
        };
        if self.request.is_some() || self.save_now || self.delete.is_some() || self.import.writing()
        {
            return false;
        }
        copy.to = self.settings.next_project;
        self.settings.next_project = copy.to.saturating_add(1);
        self.request = Some(copy.request());
        true
    }

    /// Takes the reply to the copy's request, with `io` as the request left it, and moves on (S12
    /// to S14). The source folder's `List` pages sum its files' sizes, which with the storage
    /// reserve must fit in the free bytes, else "Storage full. Not copied" in red. Then each file in
    /// list order, named by a `List` from its entry, is begun in the copy's folder, read a buffer at
    /// a time and appended up to the first `Read` that gives less, and committed. The first page of
    /// `project` or `project.prev` gets the copy's number in a `PROJ` chunk that is good, with its
    /// CRC anew (S13). Once done the header says "Copied to Project 7" in the accent and the list
    /// gains it; a failed request says "Storage full. Not copied" or "Not copied" in red and deletes
    /// the half-made folder. Either way the number stays used and the settings are saved at once.
    pub(super) fn copy_reply(&mut self, reply: Reply, io: &mut [u8]) {
        let mut copy = self.copy.take().expect("a copy runs");
        let ok = matches!(reply.status, Status::Done | Status::More);
        let next = match copy.stage {
            // Whatever the storage answers.
            Stage::Deleting => None,
            Stage::Sizing(size) if ok => {
                let size = size
                    + listed(io, reply.value)
                        .map(|(_, bytes)| u64::from(bytes))
                        .sum::<u64>();
                copy.entry += reply.value as u32;
                if reply.status == Status::More && reply.value > 0 {
                    Some(Stage::Sizing(size))
                } else {
                    (copy.files, copy.entry) = (copy.entry, 0);
                    Some(Stage::Freeing(size))
                }
            }
            Stage::Freeing(size)
                if ok && reply.value.saturating_sub(budget::STORAGE_RESERVE as u64) < size =>
            {
                self.say("Storage full. Not copied", RECORD);
                None
            }
            Stage::Freeing(_) | Stage::Committing if ok && copy.entry < copy.files => {
                Some(Stage::Naming)
            }
            Stage::Freeing(_) | Stage::Committing if ok => {
                let mut text = Label::<32>::new();
                write!(text, "Copied to Project {}", copy.to)
                    .expect("writing to a label never fails");
                self.say(text.as_str(), ACCENT);
                self.projects.add(copy.to);
                None
            }
            Stage::Naming
                if ok
                    && let Some(name) = listed(io, reply.value)
                        .next()
                        .and_then(|(name, _)| core::str::from_utf8(name).ok()) =>
            {
                copy.name = Path::of(name);
                copy.entry += 1;
                Some(Stage::Beginning)
            }
            Stage::Beginning if ok => Some(Stage::Reading(0)),
            Stage::Reading(at) if ok => {
                let page = &mut io[..reply.value.min(budget::IO_BUFFER as u64) as usize];
                if at == 0
                    && matches!(copy.name.as_str(), "project" | "project.prev")
                    && let Some(Ok((tag, content, _))) = page.get(HEADER..).and_then(take_chunk)
                    && tag == *b"PROJ"
                    && content.len() >= 4
                {
                    let length = content.len();
                    put_chunk(&mut page[HEADER..], tag, length, |content| {
                        content[..4].copy_from_slice(&copy.to.to_le_bytes());
                    });
                }
                Some(Stage::Appending {
                    at,
                    length: page.len() as u32,
                })
            }
            Stage::Appending { at, length } if ok && length as usize == budget::IO_BUFFER => {
                Some(Stage::Reading(at + u64::from(length)))
            }
            Stage::Appending { .. } if ok => Some(Stage::Committing),
            _ => {
                self.say(
                    if reply.status == Status::Full {
                        "Storage full. Not copied"
                    } else {
                        "Not copied"
                    },
                    RECORD,
                );
                Some(Stage::Deleting)
            }
        };
        match next {
            Some(stage) => {
                copy.stage = stage;
                self.request = Some(copy.request());
                self.copy = Some(copy);
            }
            None => {
                self.save_now = true;
                self.put_request();
            }
        }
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
