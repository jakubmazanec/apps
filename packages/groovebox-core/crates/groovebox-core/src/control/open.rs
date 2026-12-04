//! The opening (S10): once the library is loaded it reads the settings, the last project, its view
//! and its pattern files, one request at a time, repairing or reporting what it finds (S11 to
//! S15).

use super::Control;
use super::problems::SettingsProblem;
use crate::format::{Bad, Crc, HEADER, crc_of, read_chunks, read_header, take_chunk};
use crate::library::name;
use crate::project::Project;
use crate::project::file::{read_project, read_settings};
use crate::project::pool::{Engine, Sample};
use crate::storage::{Path, Reply, Request, Status};
use crate::store::curve::CURVE;
use crate::store::file::PatternReader;
use crate::store::note::Note;
use crate::store::{Store, Tree};
use core::fmt::{self, Write};
use core::ops::ControlFlow;

/// The CRC of each whole file as last read or written good (`Control::files`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SavedFiles {
    pub project: Option<u32>,
    pub view: Option<u32>,
    pub settings: Option<u32>,
}

/// What the opening waits for (S10).
pub(super) enum Opening {
    /// `settings`, or its `.prev` with `prev`; `damaged` once `settings` was there but bad.
    Settings {
        prev: bool,
        damaged: bool,
    },
    /// The page of `projects/` from entry `from`, and the highest project number before it (S11).
    Projects {
        from: u32,
        highest: u32,
    },
    /// The project file, or its `.prev` with `prev`, from byte `at`: the chunks left, none before
    /// its header is read, and the CRC of the bytes before `at`.
    Project {
        prev: bool,
        at: u64,
        chunks: Option<u32>,
        crc: Crc,
    },
    View,
    Sweep(Sweep),
    /// The file of the pattern at list position `position` from byte `at`, and the notes it dropped
    /// so far as their sound is not in the pool and as they lie past the pattern's end (S13).
    Pattern {
        position: u16,
        at: u64,
        reader: PatternReader,
        missing_sound: u32,
        past_end: u32,
    },
    /// The rename of the damaged file of the pattern at `position`.
    Damaged {
        position: u16,
    },
}

/// What the sweep waits for (S7): the page of the open project's folder from entry `from`, or the
/// `Delete` of the file at entry `from`, `pattern-<number>`, which no listed record with notes
/// names. `.damaged` files stay.
#[derive(Clone, Copy)]
pub(super) enum Sweep {
    Listing { from: u32 },
    Deleting { from: u32, number: u16 },
}

/// The paths of the first `count` records of a `List` page, as far as the page holds them.
fn listed(mut page: &[u8], count: u64) -> impl Iterator<Item = &[u8]> {
    (0..count).map_while(move |_| {
        let (&length, rest) = page.split_first()?;
        let (path, rest) = rest.split_at_checked(usize::from(length))?;
        page = rest.get(4..)?;
        Some(path)
    })
}

/// Reads the header, while `chunks` is none, then the whole chunks at the start of `page`, the
/// project file's next bytes, into `project`: gives the bytes taken and the chunks left.
fn take_project(
    project: &mut Project,
    page: &[u8],
    chunks: Option<u32>,
) -> Result<(usize, u32), Bad> {
    let (mut taken, mut chunks) = match chunks {
        Some(chunks) => (0, chunks),
        None => (HEADER, read_header(page)?),
    };
    while chunks > 0
        && let Some(chunk) = take_chunk(&page[taken..])
    {
        let (tag, content, size) = chunk?;
        read_project(project, tag, content)?;
        taken += size;
        chunks -= 1;
    }
    Ok((taken, chunks))
}

impl Control {
    /// Starts the opening once the start-up loaded the library.
    pub(super) fn start_opening(&mut self, io: &[u8]) {
        let _ = self.wait_for(
            Some(Opening::Settings {
                prev: false,
                damaged: false,
            }),
            io,
        );
    }

    /// Takes the reply to the opening's request, with `io` as the request left it, and moves on:
    /// it continues while it has another request to wait for, and breaks once the project is
    /// open. A `Read` asks for the whole buffer from the first byte not yet taken, and a file ends
    /// at the first `Read` that gives less.
    pub(super) fn opening_reply(
        &mut self,
        reply: Reply,
        io: &[u8],
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let page = &io[..reply.value.min(io.len() as u64) as usize];
        let ended = page.len() < io.len();
        let next = match self.opening.take().expect("the opening runs") {
            Opening::Settings { prev, damaged } => {
                let read = match reply.status {
                    Status::Done => read_settings(page).map_err(Some),
                    Status::Missing => Err(None),
                    _ => Err(Some(Bad::Damaged)),
                };
                match read {
                    Ok(settings) => {
                        self.settings = settings;
                        if prev {
                            self.problems.settings = Some(SettingsProblem::Restored);
                        } else {
                            self.files.settings = Some(crc_of(page));
                        }
                        self.open_last()
                    }
                    // OLD settings take their defaults: a `.prev` is never read over a newer file.
                    Err(bad) if !prev && bad != Some(Bad::Old) => Some(Opening::Settings {
                        prev: true,
                        damaged: bad.is_some(),
                    }),
                    Err(bad) => {
                        if damaged || bad == Some(Bad::Damaged) {
                            self.problems.settings = Some(SettingsProblem::Unreadable);
                        }
                        Some(Opening::Projects {
                            from: 0,
                            highest: 0,
                        })
                    }
                }
            }
            Opening::Projects { from, mut highest } => {
                if matches!(reply.status, Status::Done | Status::More) {
                    for path in listed(io, reply.value) {
                        if let Some(number) = core::str::from_utf8(path)
                            .ok()
                            .and_then(|path| path.split('/').next()?.parse::<u32>().ok())
                        {
                            highest = highest.max(number);
                        }
                    }
                }
                if reply.status == Status::More && reply.value > 0 {
                    Some(Opening::Projects {
                        from: from + reply.value as u32,
                        highest,
                    })
                } else {
                    self.settings.next_project = highest.saturating_add(1);
                    self.open_last()
                }
            }
            Opening::Project {
                prev,
                at,
                chunks,
                mut crc,
            } => {
                let read = if reply.status == Status::Done {
                    take_project(&mut self.project, page, chunks)
                } else {
                    Err(Bad::Damaged)
                };
                match read {
                    Ok((taken, chunks)) if !ended && taken > 0 => {
                        crc.add(&page[..taken]);
                        Some(Opening::Project {
                            prev,
                            at: at + taken as u64,
                            chunks: Some(chunks),
                            crc,
                        })
                    }
                    Ok((taken, 0)) if taken == page.len() => {
                        crc.add(page);
                        self.files.project = (!prev).then(|| crc.value());
                        self.problems.restored = prev;
                        self.link_samples();
                        Some(Opening::View)
                    }
                    // OLD is never opened from its `.prev`, which a newer file replaced.
                    Ok(_) | Err(Bad::Damaged) if !prev => {
                        self.project = const { Project::new() };
                        Some(Opening::Project {
                            prev: true,
                            at: 0,
                            chunks: None,
                            crc: Crc::new(),
                        })
                    }
                    _ => {
                        self.problems.cant_open = Some(self.project_number);
                        self.open_fresh();
                        None
                    }
                }
            }
            Opening::View => {
                if reply.status == Status::Done {
                    self.view.read_from(page, &mut self.project, &self.library);
                    self.files.view = read_chunks(page, |_, _| Ok(()))
                        .is_ok()
                        .then(|| crc_of(page));
                }
                // Stopped, the current pattern is the one that plays (`follow_pattern`).
                self.playing = self.project.pattern;
                Some(Opening::Sweep(Sweep::Listing { from: 0 }))
            }
            Opening::Sweep(sweep) => match self.sweep(sweep, reply, io) {
                Some(sweep) => Some(Opening::Sweep(sweep)),
                None => self.read_pattern(0),
            },
            Opening::Pattern {
                position,
                at,
                mut reader,
                mut missing_sound,
                mut past_end,
            } => {
                let slot = usize::from(self.project.list.slot(position));
                let record = self.project.patterns[slot];
                let bar_ticks = self.project.signature.bar_ticks();
                let pool = &self.project.pool;
                let tracks = &mut self.project.patterns[slot].tracks;
                let mut unfit = false;
                let taken = (reply.status == Status::Done).then(|| {
                    reader.take(page, |track, note, points| {
                        // A note the note memory cannot hold makes the file damaged.
                        unfit |= note.place >= 1 << 15
                            || note.length >= 1 << 31
                            || note.pitch > 127
                            || !(1..=127).contains(&note.velocity);
                        if unfit {
                            return;
                        }
                        if pool.get(note.sound).is_none() {
                            missing_sound += 1;
                        } else if note.bar >= record.bars || u32::from(note.place) >= bar_ticks {
                            past_end += 1;
                        } else {
                            // shortcut: a project whose notes outgrow the note memory, possible
                            // only after the budget shrinks, panics in take; stop at the reserve
                            // and count the rest as dropped if a budget ever shrinks
                            let curve = (!points.is_empty()).then(|| {
                                let block = store.take();
                                let bytes = store.block_mut(block);
                                bytes[0] = CURVE;
                                bytes[1..3].copy_from_slice(&(points.len() as u16).to_le_bytes());
                                bytes[4..][..3 * points.len()]
                                    .copy_from_slice(points.as_flattened());
                                block
                            });
                            let tree = &mut tracks[usize::from(track)];
                            let (made, _) = store.insert(*tree, Note { curve, ..note });
                            store.hold(made);
                            store.release(*tree, None);
                            *tree = made;
                        }
                    })
                });
                match taken {
                    None if reply.status == Status::Missing => {
                        self.problems.missing.add(position);
                        self.project.patterns[slot].notes = 0;
                        self.read_pattern(position + 1)
                    }
                    Some(Ok(taken)) if !unfit && !ended && taken > 0 => Some(Opening::Pattern {
                        position,
                        at: at + taken as u64,
                        reader,
                        missing_sound,
                        past_end,
                    }),
                    Some(Ok(taken)) if !unfit && reader.done() && taken == page.len() => {
                        self.project.patterns[slot].notes = 0;
                        self.count_notes(slot as u16, 1, store);
                        self.project.patterns[slot].changed = record.changed;
                        self.problems.missing_sound_notes += missing_sound;
                        self.problems.past_end_notes += past_end;
                        // A file that held dropped notes no longer holds the pattern's notes.
                        self.written[slot] = missing_sound + past_end == 0;
                        self.read_pattern(position + 1)
                    }
                    _ => {
                        let pattern = &mut self.project.patterns[slot];
                        for tree in pattern.tracks {
                            store.release(tree, None);
                        }
                        pattern.tracks = [Tree(None); 4];
                        pattern.notes = 0;
                        self.problems.damaged.add(position);
                        Some(Opening::Damaged { position })
                    }
                }
            }
            Opening::Damaged { position } => self.read_pattern(position + 1),
        };
        self.wait_for(next, io)
    }

    /// Waits for the request of `next`, or breaks without one.
    fn wait_for(&mut self, next: Option<Opening>, io: &[u8]) -> ControlFlow<()> {
        let Some(opening) = next else {
            return ControlFlow::Break(());
        };
        let length = io.len() as u32;
        let pattern = |position, suffix| {
            let number =
                self.project.patterns[usize::from(self.project.list.slot(position))].number;
            self.in_project(format_args!("pattern-{number}{suffix}"))
        };
        self.request = Some(match opening {
            Opening::Settings { prev, .. } => Request::Read {
                file: Path::of(if prev { "settings.prev" } else { "settings" }),
                at: 0,
                length,
            },
            Opening::Projects { from, .. } => Request::List {
                folder: Path::of("projects"),
                from,
            },
            Opening::Project { prev, at, .. } => Request::Read {
                file: self.in_project(format_args!("project{}", if prev { ".prev" } else { "" })),
                at,
                length,
            },
            Opening::View => Request::Read {
                file: self.in_project(format_args!("view")),
                at: 0,
                length,
            },
            Opening::Sweep(sweep) => self.sweep_request(sweep),
            Opening::Pattern { position, at, .. } => Request::Read {
                file: pattern(position, ""),
                at,
                length,
            },
            Opening::Damaged { position } => Request::Rename {
                from: pattern(position, ""),
                to: pattern(position, ".damaged"),
            },
        });
        self.opening = Some(opening);
        ControlFlow::Continue(())
    }

    /// Reads the project the settings name last, or opens a fresh factory project when they name
    /// none (answer 2).
    fn open_last(&mut self) -> Option<Opening> {
        if self.settings.last_project == 0 {
            self.open_fresh();
            return None;
        }
        self.project_number = self.settings.last_project;
        self.project = const { Project::new() };
        Some(Opening::Project {
            prev: false,
            at: 0,
            chunks: None,
            crc: Crc::new(),
        })
    }

    /// Opens a fresh factory project under the next number, which the settings now name (answer
    /// 2, S12, S17). Neither its project file nor the settings are saved yet.
    fn open_fresh(&mut self) {
        self.project = const { Project::factory() };
        self.project_number = self.settings.next_project;
        self.settings.last_project = self.project_number;
        self.settings.next_project = self.project_number.saturating_add(1);
        self.files.settings = None;
    }

    /// Fits each sample sound to the library's file at its path ignoring case, as a relink fits
    /// it; a sound whose file is gone or was not loaded stays missing, and each such path counts
    /// once (S14).
    fn link_samples(&mut self) {
        for index in 0..self.project.pool.sounds().len() {
            let sound = &self.project.pool.sounds()[index];
            let (number, Engine::Sample(Sample::Missing(path))) = (sound.number, sound.engine)
            else {
                continue;
            };
            match self
                .library
                .find(path.as_str())
                .filter(|&file| self.library.file(file).loaded)
            {
                Some(file) => self
                    .project
                    .pool
                    .get_mut(number)
                    .expect("a sound of the pool is in the pool")
                    .link(file, self.library.file(file)),
                None => {
                    self.problems.samples_missing +=
                        u32::from(!self.project.pool.sounds()[..index].iter().any(|earlier| {
                            matches!(&earlier.engine, Engine::Sample(Sample::Missing(gone))
                                if name::same(gone.as_str(), path.as_str()))
                        }));
                }
            }
        }
    }

    /// Waits for the file of the first pattern from list position `from` on whose record has notes;
    /// none after the last.
    fn read_pattern(&mut self, from: u16) -> Option<Opening> {
        let position = (from..self.project.list.len()).find(|&position| {
            self.project.patterns[usize::from(self.project.list.slot(position))].notes > 0
        })?;
        Some(Opening::Pattern {
            position,
            at: 0,
            reader: PatternReader::new(),
            missing_sound: 0,
            past_end: 0,
        })
    }

    /// The path of `name` in the open project's folder.
    fn in_project(&self, name: fmt::Arguments<'_>) -> Path {
        let mut path = Path::new();
        write!(path, "projects/{}/{name}", self.project_number)
            .expect("writing to a label never fails");
        path
    }

    /// The request the sweep waits for.
    pub(super) fn sweep_request(&self, sweep: Sweep) -> Request {
        match sweep {
            Sweep::Listing { from } => {
                let mut folder = Path::new();
                write!(folder, "projects/{}", self.project_number)
                    .expect("writing to a label never fails");
                Request::List { folder, from }
            }
            Sweep::Deleting { number, .. } => Request::Delete {
                path: self.in_project(format_args!("pattern-{number}")),
            },
        }
    }

    /// Takes the reply to the sweep's request, with `io` as the request left it, and gives what it
    /// waits for next; none once the folder is listed to its end. A failed `List` ends it, and
    /// after a failed `Delete` it goes on past that file.
    pub(super) fn sweep(&self, sweep: Sweep, reply: Reply, io: &[u8]) -> Option<Sweep> {
        let from = match sweep {
            // The entry after a deleted file takes its place.
            Sweep::Deleting { from, .. } => {
                return Some(Sweep::Listing {
                    from: from + u32::from(!matches!(reply.status, Status::Done | Status::Missing)),
                });
            }
            Sweep::Listing { from } => from,
        };
        if !matches!(reply.status, Status::Done | Status::More) {
            return None;
        }
        for (entry, path) in (from..).zip(listed(io, reply.value)) {
            if let Some(number) = core::str::from_utf8(path)
                .ok()
                .and_then(|path| path.strip_prefix("pattern-")?.parse::<u16>().ok())
                && !self.project.list.slots().any(|slot| {
                    let pattern = &self.project.patterns[usize::from(slot)];
                    pattern.number == number && pattern.notes > 0
                })
            {
                return Some(Sweep::Deleting {
                    from: entry,
                    number,
                });
            }
        }
        (reply.status == Status::More && reply.value > 0).then(|| Sweep::Listing {
            from: from + reply.value as u32,
        })
    }
}
