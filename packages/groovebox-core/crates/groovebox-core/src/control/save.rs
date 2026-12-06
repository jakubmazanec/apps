//! Autosave (S4 to S9): once its delays are due, the save writes the open project's changed pattern
//! files, its project file and the sweep, then the view and the settings, one request at a time.

use super::Control;
use super::open::Sweep;
use crate::budget;
use crate::fingerprint::Fingerprint;
use crate::palette::RECORD;
use crate::project::file::{write_project, write_settings};
use crate::storage::{Memory, Path, Reply, Request, Status};
use crate::store::file::PatternWriter;
use crate::store::{Store, Tree};

/// The samples the project waits after the last change, and every file at most after the first
/// (S5).
const AFTER_LAST: u64 = 96_000;
const AFTER_FIRST: u64 = 480_000;
/// The samples the floppy shows at least, from the save's first request: half a second.
const FLOPPY_AT_LEAST: u64 = 24_000;

/// What the save still writes after its file, the file and the request it waits for (S7).
pub(super) struct Save {
    project: bool,
    view: bool,
    settings: bool,
    file: File,
    stage: Stage,
}

enum File {
    /// The file of the pattern in `slot`, at list position `position`; from its `Begin`'s reply
    /// on, the slot's trees, held until its `Commit`'s reply, and their writer.
    Pattern {
        position: u16,
        slot: u16,
        writing: Option<([Tree; 4], PatternWriter)>,
    },
    /// The project file: the chunk its next page starts with, none once it is whole, the pool's
    /// length, its next sound and the next pattern number at its first page, and the fingerprint
    /// of the bytes appended.
    Project {
        next: Option<u32>,
        counts: (usize, u32, u16),
        fingerprint: Fingerprint,
    },
    Sweep(Sweep),
    /// The view or the settings file and the fingerprint of its bytes.
    View(u64),
    Settings(u64),
}

/// The request of a file the save waits for (S4).
#[derive(Clone, Copy)]
enum Stage {
    Beginning,
    /// The page of this many bytes in the I/O buffer.
    Appending(u32),
    /// The old file, known good, goes to its `.prev`.
    Renaming,
    /// With whether the old file went to its `.prev`.
    Committing(bool),
    /// After a failed `Commit`, the old file comes back from its `.prev`.
    Restoring,
}

impl Control {
    /// A change at `sample`, the last since the project was saved, and the first if none came before
    /// it (S5).
    pub(super) fn unsaved_at(&mut self, sample: u64) {
        self.unsaved = Some((self.unsaved.map_or(sample, |(first, _)| first), sample));
    }

    /// Starts a save that is due at `now`, unless a save runs, a request is out, a delete
    /// runs or the import is between a file's `Begin` and its `Commit`'s reply (S8). The project
    /// and its patterns are due 2 s after the last change and 10 s after the first, and at once
    /// while storage holds no good project or settings file (S12, S17); the view and the settings
    /// 10 s after the first change (S5). The save covers the changes before it, so its marks go;
    /// changes from then on are the next save's. It writes each file whose bytes, encoded in the
    /// I/O buffer, differ from the last ones read or written good, and storage no longer holds the
    /// notes of a pattern that is not listed or has none, as the sweep takes its file (S6). A
    /// project without a number, 0, is never saved. While `save_now` is set the project, the view
    /// and the settings are due at once, and it clears as the save starts (S7, S9); no other save
    /// starts while a switch holds the storage (`switching`), and none while a copy runs (S14).
    pub(super) fn start_save(&mut self, now: u64, io: &mut [u8]) {
        let project = self.save_now
            || self.unsaved.is_some_and(|(first, last)| {
                now >= (last + AFTER_LAST).min(first + AFTER_FIRST)
                    || self.files.project.is_none()
                    || self.files.settings.is_none()
            });
        let view = self.save_now
            || self
                .unsaved_view
                .is_some_and(|first| now >= first + AFTER_FIRST);
        if !(project || view)
            || self.project_number == 0
            || self.save.is_some()
            // An untaken import request gives way: `end_save` remakes it from the import's state.
            || self.out.is_some()
            || self.delete.is_some()
            // `end_save` remakes only the import's request, not a project's untaken `Delete`.
            || self.deleting_project.is_some()
            || self.import.writing()
            || self.switching()
            || self.copying()
        {
            return;
        }
        self.save_now = false;
        if project {
            self.unsaved = None;
            let mut listed = [false; budget::PATTERNS];
            for slot in self.project.list.slots() {
                listed[usize::from(slot)] = self.project.patterns[usize::from(slot)].notes > 0;
            }
            for (written, listed) in self.written.iter_mut().zip(listed) {
                *written &= listed;
            }
        }
        if view {
            self.unsaved_view = None;
        }
        let mut fingerprint = Fingerprint::new();
        let mut next = project.then_some(0);
        while let Some(chunk) = next {
            let (after, size) =
                write_project(&self.project, self.project_number, &self.library, chunk, io);
            fingerprint.bytes(&io[..size]);
            next = after;
        }
        let save = Save {
            project: project && self.files.project != Some(fingerprint.value()),
            view: view && {
                let size = self.view.write_to(&self.project, &self.library, io);
                self.files.view != Some(Fingerprint::of(&io[..size]))
            },
            settings: (view || project && self.files.settings.is_none()) && {
                let size = write_settings(&self.settings, io);
                self.files.settings != Some(Fingerprint::of(&io[..size]))
            },
            file: File::View(0),
            stage: Stage::Beginning,
        };
        self.next_file(save, if project { 0 } else { u16::MAX });
        // A save that found nothing to write sent no request.
        if self.save.is_some() {
            self.floppy_until = now.saturating_add(FLOPPY_AT_LEAST);
        }
    }

    /// Whether the header shows the floppy at `sample`: from a save's first request until it ends
    /// and at least half a second from that request.
    pub(super) fn floppy(&self, sample: u64) -> bool {
        self.save.is_some() || sample < self.floppy_until
    }

    /// Takes the reply to the save's request, with `io` as the request left it, and moves on. After
    /// a `Begin` or an `Append` the file's next page goes into the I/O buffer; a whole file goes on
    /// with the `Rename` of its old file to `.prev` when storage holds a good one, then its `Commit`
    /// (S4). A pattern file takes its slot's trees at its `Begin`'s reply and holds them until its
    /// `Commit`'s reply, as an edit may replace them meanwhile; storage holds the slot's notes from
    /// then on, unless an edit replaces them (S6). A project file whose pool's length, next sound
    /// or next pattern number changed between two pages is dropped without its `Rename` or
    /// `Commit`, as its pages no longer match; the change saves it again. After a project file the
    /// folder is swept, and an undo may list a swept file's pattern again, so storage no longer
    /// holds its notes (S6, S7). A failure says "Storage full. Not saved" or "Not saved" in red and
    /// ends the save, once a failed `Commit` has brought the old file back from its `.prev` (S9).
    /// It ends a switch waiting for the save at once, as leaving would lose the changes (S7), and a
    /// copy waiting for it, before it takes a number (S12).
    pub(super) fn save_reply(&mut self, reply: Reply, io: &mut [u8], store: &mut Store<'_>) {
        let mut save = self.save.take().expect("a save runs");
        let done = reply.status == Status::Done;
        let first = matches!(save.stage, Stage::Beginning);
        match (&mut save.file, save.stage) {
            (File::Sweep(sweep), _) => {
                if let Sweep::Deleting { number, .. } = *sweep
                    && let Some(slot) = self
                        .project
                        .patterns
                        .iter()
                        .position(|pattern| pattern.number == number)
                {
                    self.written[slot] = false;
                }
                match self.sweep(*sweep, reply, io) {
                    Some(next) => *sweep = next,
                    None => return self.next_file(save, u16::MAX),
                }
            }
            (file, Stage::Beginning | Stage::Appending(_)) if done => {
                let length = match file {
                    File::Pattern { slot, writing, .. } => {
                        let (_, writer) = writing.get_or_insert_with(|| {
                            let tracks = self.project.patterns[usize::from(*slot)].tracks;
                            for tree in tracks {
                                store.hold(tree);
                            }
                            self.written[usize::from(*slot)] = true;
                            (tracks, PatternWriter::new(tracks, &store.reader()))
                        });
                        writer.fill(&store.reader(), io)
                    }
                    File::Project {
                        next,
                        counts,
                        fingerprint,
                    } => {
                        let now = (
                            self.project.pool.sounds().len(),
                            self.project.pool.next(),
                            self.project.next_number,
                        );
                        match *next {
                            Some(chunk) if chunk > 0 && *counts != now => {
                                return self.next_file(save, u16::MAX);
                            }
                            Some(chunk) => {
                                let size;
                                (*next, size) = write_project(
                                    &self.project,
                                    self.project_number,
                                    &self.library,
                                    chunk,
                                    io,
                                );
                                fingerprint.bytes(&io[..size]);
                                *counts = now;
                                size
                            }
                            None => 0,
                        }
                    }
                    File::View(fingerprint) if first => {
                        let size = self.view.write_to(&self.project, &self.library, io);
                        *fingerprint = Fingerprint::of(&io[..size]);
                        size
                    }
                    File::Settings(fingerprint) if first => {
                        let size = write_settings(&self.settings, io);
                        *fingerprint = Fingerprint::of(&io[..size]);
                        size
                    }
                    _ => 0,
                };
                save.stage = match file {
                    _ if length > 0 => Stage::Appending(length as u32),
                    File::Project { .. } if self.files.project.is_some() => Stage::Renaming,
                    File::Settings(_) if self.files.settings.is_some() => Stage::Renaming,
                    _ => Stage::Committing(false),
                };
            }
            // An old file that is gone has nothing to keep.
            (_, Stage::Renaming) if matches!(reply.status, Status::Done | Status::Missing) => {
                save.stage = Stage::Committing(done);
            }
            (file, Stage::Committing(_)) if done => match file {
                File::Pattern {
                    position,
                    writing: Some((tracks, _)),
                    ..
                } => {
                    let position = *position;
                    for tree in *tracks {
                        store.release(tree, self.unreported);
                    }
                    return self.next_file(save, position + 1);
                }
                File::Project { fingerprint, .. } => {
                    self.files.project = Some(fingerprint.value());
                    save.file = File::Sweep(Sweep::Listing { from: 0 });
                }
                File::View(fingerprint) => {
                    self.files.view = Some(*fingerprint);
                    return self.next_file(save, u16::MAX);
                }
                File::Settings(fingerprint) => {
                    self.files.settings = Some(*fingerprint);
                    return self.next_file(save, u16::MAX);
                }
                File::Pattern { writing: None, .. } | File::Sweep(_) => {
                    unreachable!(
                        "a pattern's `Begin` took its trees, and the sweep commits nothing"
                    )
                }
            },
            (file, stage) => {
                self.switch = None;
                self.copy = None;
                if !matches!(stage, Stage::Restoring) {
                    self.say(
                        if reply.status == Status::Full {
                            "Storage full. Not saved"
                        } else {
                            "Not saved"
                        },
                        RECORD,
                    );
                }
                if let File::Pattern {
                    slot,
                    writing: Some((tracks, _)),
                    ..
                } = file
                {
                    for tree in *tracks {
                        store.release(tree, self.unreported);
                    }
                    self.written[usize::from(*slot)] = false;
                }
                if !matches!(stage, Stage::Committing(true)) {
                    return self.end_save();
                }
                save.stage = Stage::Restoring;
            }
        }
        self.wait_for_save(save);
    }

    /// Moves `save` on to its next file: the next listed pattern from list position `from` on with
    /// notes whose file storage does not hold (S6), then the project file, the view and the
    /// settings, as far as it writes them; after the last it ends.
    fn next_file(&mut self, mut save: Save, from: u16) {
        let list = self.project.list;
        save.file = if let Some(position) = (from..list.len()).find(|&position| {
            let slot = usize::from(list.slot(position));
            self.project.patterns[slot].notes > 0 && !self.written[slot]
        }) {
            File::Pattern {
                position,
                slot: list.slot(position),
                writing: None,
            }
        } else if core::mem::take(&mut save.project) {
            File::Project {
                next: Some(0),
                counts: (0, 0, 0),
                fingerprint: Fingerprint::new(),
            }
        } else if core::mem::take(&mut save.view) {
            File::View(0)
        } else if core::mem::take(&mut save.settings) {
            File::Settings(0)
        } else {
            return self.end_save();
        };
        save.stage = Stage::Beginning;
        self.wait_for_save(save);
    }

    /// Waits for the request of `save`.
    fn wait_for_save(&mut self, save: Save) {
        let file = match save.file {
            File::Pattern { slot, .. } => {
                let number = self.project.patterns[usize::from(slot)].number;
                self.in_project(format_args!("pattern-{number}"))
            }
            File::Project { .. } => self.in_project(format_args!("project")),
            File::Sweep(sweep) => {
                self.request = Some(self.sweep_request(sweep));
                self.save = Some(save);
                return;
            }
            File::View(_) => self.in_project(format_args!("view")),
            File::Settings(_) => Path::of("settings"),
        };
        let mut prev = file;
        prev.push_str(".prev");
        self.request = Some(match save.stage {
            Stage::Beginning => Request::Begin { file },
            Stage::Appending(length) => Request::Append {
                from: Memory::Io,
                offset: 0,
                length,
            },
            Stage::Renaming => Request::Rename {
                from: file,
                to: prev,
            },
            Stage::Committing(_) => Request::Commit,
            Stage::Restoring => Request::Rename {
                from: prev,
                to: file,
            },
        });
        self.save = Some(save);
    }

    /// Ends the save: the import or the delete goes on.
    fn end_save(&mut self) {
        self.save = None;
        self.put_request();
    }
}
