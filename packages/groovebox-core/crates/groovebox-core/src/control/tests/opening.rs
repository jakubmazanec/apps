//! Opening the last project at start-up: the settings, the project, its view and its pattern files,
//! each repaired or reported (S10 to S17).

use super::erase::asks;
use super::pattern::{count, entered, notes_in, put, ready, versions};
use super::sample_sounds::{KICK, library, sample_on};
use super::step_view::on_tracks;
use super::*;
use crate::extras::Extras;
use crate::format::HEADER;
use crate::library::wav::{self, Encoding};
use crate::param::{DELAY_TIME, END, MASTER_LEVEL, SWING};
use crate::project::FOUR_FOUR;
use crate::project::file::{write_project, write_settings};
use crate::project::pool::SOUND_DEFAULTS;
use crate::sequencer::Meter;
use crate::storage::Path;
use crate::store::curve::{self, Curve};
use crate::store::file::PatternWriter;
use crate::store::note::Note;
use crate::store::{NOTE_BLOCKS, Tree};
use crate::swing::Swing;
use std::format;
use std::string::String;
use view::StepCursor;

type Files = Vec<(String, Vec<u8>)>;

/// The files of the project `rig` holds, saved as project `number`: its project file, its view and
/// the file of each listed pattern with notes.
#[allow(unsafe_code)]
pub(super) fn saved(rig: &Rig<'_>, number: u32) -> Files {
    let control = &rig.control;
    let mut out = std::vec![0; budget::IO_BUFFER];
    let mut project = Vec::new();
    let mut from = Some(0);
    while let Some(chunk) = from {
        let (next, size) =
            write_project(&control.project, number, &control.library, chunk, &mut out);
        project.extend_from_slice(&out[..size]);
        from = next;
    }
    let size = control
        .view
        .write_to(&control.project, &control.library, &mut out);
    let mut files = std::vec![
        (format!("projects/{number}/project"), project),
        (format!("projects/{number}/view"), out[..size].to_vec()),
    ];
    // SAFETY: the reader lives while no step runs.
    let reader = unsafe { rig.notes.reader() };
    for slot in control.project.list.slots() {
        let pattern = control.project.patterns[usize::from(slot)];
        if pattern.notes > 0 {
            let mut writer = PatternWriter::new(pattern.tracks, &reader);
            let mut file = Vec::new();
            loop {
                let size = writer.fill(&reader, &mut out);
                if size == 0 {
                    break;
                }
                file.extend_from_slice(&out[..size]);
            }
            files.push((
                format!("projects/{number}/pattern-{}", pattern.number),
                file,
            ));
        }
    }
    files
}

/// A settings file at `path` naming project `last` as the last one and `next` as the next.
pub(super) fn settings_at(path: &str, last: u32, next: u32) -> (String, Vec<u8>) {
    let mut settings = DeviceSettings::new();
    settings.last_project = last;
    settings.next_project = next;
    let mut out = [0; 128];
    let size = write_settings(&settings, &mut out);
    (String::from(path), out[..size].to_vec())
}

/// A rig before its first step whose storage holds `files`, and the seeded ones it does not name.
pub(super) fn holding<'a>(
    queue: &'a Queue<Message, MESSAGE_QUEUE>,
    files: &[(String, Vec<u8>)],
) -> Rig<'a> {
    let files: Vec<_> = files
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.clone()))
        .collect();
    Rig::with_files(queue, &files)
}

/// The bytes of the file at `path` among `files`, to change.
fn file<'a>(files: &'a mut Files, path: &str) -> &'a mut Vec<u8> {
    &mut files.iter_mut().find(|(at, _)| at == path).unwrap().1
}

/// The project of Syn 1 on T1's pad 1, with a note in pattern 1 and two in pattern 2.
fn two_patterns(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    put(
        &mut rig,
        1,
        0,
        &[entered(4, synth, 60), entered(8, synth, 62)],
    );
    rig
}

/// The files of `two_patterns` as project 3, with settings naming it.
fn two_patterns_files() -> Files {
    let queue = Queue::new();
    let mut files = saved(&two_patterns(&queue), 3);
    files.push(settings_at("settings", 3, 4));
    files
}

/// The notes of `tree`, each with its curve's points.
#[allow(unsafe_code)]
fn with_points(rig: &Rig<'_>, tree: Tree) -> Vec<(Note, Vec<(u16, u8)>)> {
    // SAFETY: the reader lives while no step runs.
    let reader = unsafe { rig.notes.reader() };
    notes_in(rig, tree)
        .into_iter()
        .map(|note| {
            let points = note.curve.map_or(Vec::new(), |block| {
                curve::points(reader.block(block)).collect()
            });
            (
                Note {
                    curve: None,
                    ..note
                },
                points,
            )
        })
        .collect()
}

/// The paths in storage under `folder`.
fn stored_in<'a>(rig: &'a Rig<'_>, folder: &str) -> Vec<&'a str> {
    rig.storage
        .files()
        .keys()
        .filter(|path| path.starts_with(folder))
        .map(String::as_str)
        .collect()
}

fn read(file: &str) -> Request {
    Request::Read {
        file: Path::of(file),
        at: 0,
        length: budget::IO_BUFFER as u32,
    }
}

/// The read of a project file's header, which marks an OLD project.
fn header(file: &str) -> Request {
    Request::Read {
        file: Path::of(file),
        at: 0,
        length: HEADER as u32,
    }
}

/// The projects the PROJECT screen lists, in number order, each with its OLD mark.
fn listed_projects(rig: &Rig<'_>) -> Vec<(u32, bool)> {
    let projects = &rig.control.projects;
    (0..projects.len())
        .map(|position| projects.get(position))
        .collect()
}

#[test]
fn an_empty_storage_opens_the_factory_project_as_project_1() {
    let queue = Queue::new();
    let mut rig = Rig::unseeded(&queue, &[]);

    rig.open();

    assert_eq!(rig.control.project_number, 1);
    assert_eq!(rig.control.project.pool.sounds().len(), 13);
    assert_eq!(said(&rig), None);
    let settings = &rig.control.settings;
    assert_eq!((settings.last_project, settings.next_project), (1, 2));
    // Neither file is saved yet, so both are saved at once (S17).
    let files = &rig.control.files;
    assert_eq!((files.project, files.settings), (None, None));
}

#[test]
#[allow(unsafe_code)]
fn the_last_project_opens_where_it_was_left() {
    let source_queue = Queue::new();
    let mut source = Rig::with_files(&source_queue, &library());
    source.open();
    let synth = source.synth_on(0);
    source.control.project.track = 1;
    let kick = sample_on(&mut source, 4, KICK.file);
    put(
        &mut source,
        0,
        0,
        &[entered(0, synth, 60), entered(4, synth, 62)],
    );
    source.control.project.patterns[1].bars = 2;
    let curved = {
        // SAFETY: the store lives while no step runs.
        let mut store = unsafe { source.notes.store() };
        let mut pressure = Curve::start(&mut store, 60, 90).unwrap();
        pressure.point(&mut store, 120, 40);
        Note {
            curve: Some(pressure.block()),
            ..entered(8, kick, 50)
        }
    };
    put(
        &mut source,
        1,
        1,
        &[
            Note {
                bar: 1,
                ..entered(2, kick, 48)
            },
            curved,
        ],
    );
    // Pattern 1's mark comes from its record, not from the notes counted in (S13).
    source.control.project.patterns[0].changed = false;
    source.control.project.pattern = 1;
    let t2 = &mut source.control.project.tracks[1];
    t2.select(4);
    t2.mode = PadMode::Keys;
    t2.octave = 3;
    source.control.view.screen = view::Screen::Roll;
    source.control.view.steps = StepCursor { bar: 1, place: 0 };
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    files.extend(library().map(|(path, bytes)| (String::from(path), bytes)));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    let control = &rig.control;
    assert_eq!(control.project_number, 3);
    assert_eq!(
        (control.view.screen, control.view.steps.bar),
        (view::Screen::Roll, 1)
    );
    assert_eq!((control.project.track, control.project.pattern), (1, 1));
    let t2 = rig.track();
    assert_eq!(
        (t2.selected_pad, t2.mode, t2.octave),
        (Some(4), PadMode::Keys, 3)
    );
    for (slot, track) in [(0, 0), (1, 1)] {
        let tree = |rig: &Rig<'_>| rig.control.project.patterns[slot].tracks[track];
        assert_eq!(
            with_points(&rig, tree(&rig)),
            with_points(&source, tree(&source))
        );
    }
    assert_eq!(
        with_points(&rig, rig.control.project.patterns[1].tracks[1])[0]
            .1
            .len(),
        2
    );
    assert_eq!((count(&rig, synth), count(&rig, kick)), (2, 2));
    assert_eq!(
        (on_tracks(&rig, synth), on_tracks(&rig, kick)),
        ([0; 4], [0, 2, 0, 0])
    );
    let patterns = &rig.control.project.patterns;
    assert_eq!(
        [patterns[0], patterns[1]].map(|pattern| (pattern.notes, pattern.changed, pattern.bars)),
        [(2, false, 1), (2, true, 2)]
    );
    assert_eq!(
        rig.control.project.pool.get(kick).unwrap().engine,
        Engine::Sample(Sample::File(KICK.file))
    );
    assert_eq!(said(&rig), None);
    assert_eq!(rig.control.written[..3], [true, true, false]);
    let files = &rig.control.files;
    assert!(files.project.is_some() && files.view.is_some() && files.settings.is_some());
}

#[test]
fn the_opening_lists_every_project() {
    let queue = Queue::new();
    let source = Rig::new(&queue);
    let mut files: Files = [1, 3, 12]
        .into_iter()
        .flat_map(|number| saved(&source, number))
        .collect();
    files.push((String::from("projects/notes/x"), std::vec![1]));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(listed_projects(&rig), [(1, false), (3, false), (12, false)]);
}

#[test]
fn an_old_project_is_marked() {
    let queue = Queue::new();
    let mut files = saved(&two_patterns(&queue), 3);
    file(&mut files, "projects/3/project")[4] = 3;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.projects.get(1), (3, true));
    assert_eq!(listed_projects(&rig), [(1, false), (3, true)]);
}

#[test]
fn a_project_saved_in_format_1_shows_as_old() {
    let queue = Queue::new();
    let mut files = saved(&two_patterns(&queue), 3);
    file(&mut files, "projects/3/project")[4] = 1;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.projects.get(1), (3, true));
}

#[test]
fn a_project_without_a_good_file_is_listed_plain() {
    let files = [(String::from("projects/3/view"), std::vec![1, 2, 3])];
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(listed_projects(&rig), [(1, false), (3, false)]);
}

#[test]
fn the_next_number_passes_every_folder() {
    let files = [
        (String::from("projects/9/project"), std::vec![1, 2, 3]),
        settings_at("settings", 1, 2),
    ];
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.settings.next_project, 10);
}

#[test]
fn a_next_number_raised_by_the_folders_is_saved_at_once() {
    let files = [
        (String::from("projects/9/project"), std::vec![1, 2, 3]),
        settings_at("settings", 1, 2),
    ];
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();
    rig.settle(2);

    assert_eq!(
        rig.storage.files().get("settings"),
        Some(&settings_at("settings", 1, 10).1)
    );
}

#[test]
fn the_requests_of_an_opening() {
    let mut files = two_patterns_files();
    files.push((String::from("projects/12/project"), std::vec![1, 2, 3]));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    assert_eq!(
        requests[2..],
        [
            read("settings"),
            Request::List {
                folder: Path::of("projects"),
                from: 0
            },
            header("projects/1/project"),
            header("projects/3/project"),
            header("projects/12/project"),
            read("projects/3/project"),
            read("projects/3/view"),
            Request::List {
                folder: Path::of("projects/3"),
                from: 0
            },
            read("projects/3/pattern-1"),
            read("projects/3/pattern-2"),
        ]
    );
}

#[test]
fn files_bigger_than_the_buffer_are_read_page_by_page() {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    let synths: Vec<_> = (0..12).map(|pad| source.synth_on(pad)).collect();
    let notes: Vec<_> = (0..16)
        .flat_map(|sixteenth| {
            synths
                .iter()
                .map(move |&synth| entered(sixteenth, synth, 60))
        })
        .collect();
    put(&mut source, 0, 0, &notes);
    let mut files = saved(&source, 3);
    let fingerprint = crate::fingerprint::Fingerprint::of(&files[0].1);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);
    rig.io.truncate(1_024);

    let requests = rig.open();

    let reads = |path: &str| {
        requests
            .iter()
            .filter(
                |request| matches!(request, Request::Read { file, .. } if file.as_str() == path),
            )
            .count()
    };
    assert!(reads("projects/3/project") > 3, "{requests:?}");
    assert!(reads("projects/3/pattern-1") > 3, "{requests:?}");
    assert!(rig.control.project.pool == source.control.project.pool);
    let tree = |rig: &Rig<'_>| rig.control.project.patterns[0].tracks[0];
    assert_eq!(notes_in(&rig, tree(&rig)), notes_in(&source, tree(&source)));
    assert_eq!(rig.control.files.project, Some(fingerprint));
    assert_eq!(said(&rig), None);
}

#[test]
fn a_damaged_project_file_opens_its_prev() {
    let queue = Queue::new();
    let mut source = two_patterns(&queue);
    let earlier = saved(&source, 3).remove(0).1;
    source.control.project.pool.new_synth().unwrap();
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    files.push((String::from("projects/3/project.prev"), earlier));
    file(&mut files, "projects/3/project")[HEADER + 8] ^= 1;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.project_number, 3);
    assert_eq!(rig.control.project.pool.sounds().len(), 1);
    assert_eq!(said(&rig), Some(("Restored from last save", RECORD)));
    assert_eq!(rig.control.files.project, None);
}

#[test]
fn a_project_file_the_core_cannot_hold_opens_its_prev() {
    let queue = Queue::new();
    let mut source = two_patterns(&queue);
    let earlier = saved(&source, 3).remove(0).1;
    source.control.project.signature.unit = 0;
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    files.push((String::from("projects/3/project.prev"), earlier));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.project.signature, FOUR_FOUR);
    assert_eq!(rig.control.project.pool.sounds().len(), 1);
    assert_eq!(said(&rig), Some(("Restored from last save", RECORD)));
}

#[test]
fn a_damaged_project_and_prev_open_a_fresh_factory_project() {
    let mut files = two_patterns_files();
    let damaged = {
        let project = file(&mut files, "projects/3/project");
        project[HEADER + 8] ^= 1;
        project.clone()
    };
    files.push((String::from("projects/3/project.prev"), damaged));
    *file(&mut files, "settings") = settings_at("settings", 3, 5).1;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    assert_eq!(rig.control.project_number, 5);
    assert_eq!(rig.control.project.pool.sounds().len(), 13);
    assert_eq!(said(&rig), Some(("Project 3 can't be opened", RECORD)));
    let settings = &rig.control.settings;
    assert_eq!((settings.last_project, settings.next_project), (5, 6));
    // The old folder stays as it was, for the PROJECT screen's list, which the start-up knows.
    assert_eq!(requests.last(), Some(&read("projects/3/project.prev")));
    for (path, bytes) in &files {
        assert_eq!(rig.storage.files().get(path), Some(bytes), "{path}");
    }
    let files = &rig.control.files;
    assert_eq!((files.project, files.settings), (None, None));
}

#[test]
fn a_fresh_factory_project_takes_a_number_past_every_folder() {
    let queue = Queue::new();
    let project_4 = saved(&two_patterns(&queue), 4);
    let mut files = project_4.clone();
    for path in ["projects/3/project", "projects/3/project.prev"] {
        files.push((String::from(path), std::vec![1, 2, 3]));
    }
    // Settings restored from a `.prev` older than project 4 still name 4 as the next.
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();
    rig.settle(2);

    assert_eq!(rig.control.project_number, 5);
    assert!(rig.storage.files().contains_key("projects/5/project"));
    for (path, bytes) in &project_4 {
        assert_eq!(rig.storage.files().get(path), Some(bytes), "{path}");
    }
}

#[test]
fn a_fresh_factory_project_is_never_saved_when_the_projects_cannot_be_listed() {
    let queue = Queue::new();
    let mut files = saved(&two_patterns(&queue), 1);
    let mut damaged = settings_at("settings", 1, 2);
    damaged.1[HEADER + 8] ^= 1;
    files.push(damaged);
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);
    let stored = rig.storage.files().clone();

    open_failing(
        &mut rig,
        Request::List {
            folder: Path::of("projects"),
            from: 0,
        },
    );
    // The settings' line found before is not shown.
    assert_eq!(said(&rig), Some((STORAGE_FAILED, RECORD)));
    rig.settle(2);
    rig.menu(1_000, 0);
    rig.settle(1_000_000);

    assert_eq!(rig.control.project.pool.sounds().len(), 13);
    assert_eq!(rig.storage.files(), &stored);
}

const STORAGE_FAILED: &str = "Storage can't be read. Not saved";

/// Serves every request of the start-up and the opening as `open` does, but fails `failed`. Gives
/// the requests.
fn open_failing(rig: &mut Rig<'_>, failed: Request) -> Vec<Request> {
    rig.step(1);
    let mut requests = Vec::new();
    while rig.control.startup.is_some() || rig.control.opening.is_some() {
        requests.push(if rig.control.request == Some(failed) {
            rig.fail(0)
        } else {
            rig.serve(0)
        });
        rig.step(1);
    }
    requests
}

#[test]
fn a_failed_request_opens_a_fresh_factory_project_and_touches_nothing() {
    let queue = Queue::new();
    let mut source = two_patterns(&queue);
    // A view that is not a new one, so that a view read before the failure shows.
    source.control.project.pattern = 1;
    source.control.view.screen = view::Screen::Roll;
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let good = file(&mut files, "projects/3/project").clone();
    files.push((String::from("projects/3/project.prev"), good));
    let mut damaged = files.clone();
    file(&mut damaged, "projects/3/pattern-2")[HEADER + 12 + 16 + 12] ^= 1;
    let mut unnamed = files.clone();
    unnamed.push((String::from("projects/3/pattern-99"), std::vec![1, 2, 3]));
    let no_project = std::vec![settings_at("settings", 0, 4)];
    for (files, failed) in [
        (&files, read("settings")),
        (&files, read("projects/3/project")),
        (&files, read("projects/3/view")),
        (
            &files,
            Request::List {
                folder: Path::of("projects/3"),
                from: 0,
            },
        ),
        (&files, read("projects/3/pattern-2")),
        (
            &damaged,
            Request::Rename {
                from: Path::of("projects/3/pattern-2"),
                to: Path::of("projects/3/pattern-2.damaged"),
            },
        ),
        (
            &unnamed,
            Request::Delete {
                path: Path::of("projects/3/pattern-99"),
            },
        ),
        (
            &no_project,
            Request::List {
                folder: Path::of("projects"),
                from: 0,
            },
        ),
    ] {
        let queue = Queue::new();
        let mut rig = holding(&queue, files);
        let stored = rig.storage.files().clone();

        let requests = open_failing(&mut rig, failed);

        assert_eq!(requests.last(), Some(&failed));
        let control = &rig.control;
        assert_eq!(control.project_number, 0, "{failed:?}");
        assert_eq!(control.project.pool.sounds().len(), 13, "{failed:?}");
        assert_eq!(control.view.screen, view::Screen::Step, "{failed:?}");
        assert_eq!(ready(&rig), NOTE_BLOCKS, "{failed:?}");
        assert_eq!(said(&rig), Some((STORAGE_FAILED, RECORD)), "{failed:?}");
        rig.tap(1_000, Button::Step(0));
        rig.menu(2_000, 1);
        assert_eq!(rig.settle(1_000_000), [], "{failed:?}");
        // The note went into the fresh project's pattern 1, which plays.
        assert_eq!(
            (
                rig.control.project.pattern,
                rig.control.project.patterns[0].notes
            ),
            (0, 1),
            "{failed:?}"
        );
        assert_eq!(rig.storage.files(), &stored, "{failed:?}");
    }
}

#[test]
fn a_failed_request_and_the_library_line_open_the_box() {
    let files = [
        settings_at("settings", 3, 4),
        (
            String::from("samples/plain.wav"),
            wav::sine(440.0, 0.5, 44_100, Encoding::Int16, 1),
        ),
    ];
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    open_failing(&mut rig, read("settings"));

    assert_eq!(rig.control.view.question, Some(Question::Problems));
    assert_eq!(said(&rig), None);
    assert!(asks(
        &mut rig,
        &[
            (STORAGE_FAILED, RECORD),
            ("1 file not loaded", RECORD),
            ("OK closes", DIM)
        ]
    ));
}

#[test]
fn an_old_project_cannot_be_opened() {
    let mut files = two_patterns_files();
    let good = file(&mut files, "projects/3/project").clone();
    // Its `.prev` is not opened over a file a newer version wrote.
    files.push((String::from("projects/3/project.prev"), good));
    file(&mut files, "projects/3/project")[4] = 3;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    assert_eq!(requests.last(), Some(&read("projects/3/project")));
    assert_eq!(rig.control.project_number, 4);
    assert_eq!(rig.control.project.pool.sounds().len(), 13);
    assert_eq!(said(&rig), Some(("Project 3 can't be opened", RECORD)));
}

#[test]
fn damaged_settings_open_their_prev() {
    let mut files = two_patterns_files();
    files.push(settings_at("settings.prev", 3, 4));
    file(&mut files, "settings")[HEADER + 8] ^= 1;
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.project_number, 3);
    assert_eq!(rig.control.project.pool.sounds().len(), 1);
    assert_eq!(
        said(&rig),
        Some(("Settings restored from last save", RECORD))
    );
    assert_eq!(rig.control.files.settings, None);
}

#[test]
fn settings_that_cannot_be_read_take_defaults() {
    let mut damaged = settings_at("settings", 3, 4);
    damaged.1[HEADER + 8] ^= 1;
    let mut files = std::vec![damaged];
    for folder in [2, 7] {
        files.push((format!("projects/{folder}/project"), std::vec![1, 2, 3]));
    }
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    assert_eq!(
        requests[2..],
        [
            read("settings"),
            read("settings.prev"),
            Request::List {
                folder: Path::of("projects"),
                from: 0
            },
            header("projects/1/project"),
            header("projects/2/project"),
            header("projects/7/project"),
        ]
    );
    // Folders 1 (seeded), 2 and 7.
    assert_eq!(rig.control.project_number, 8);
    assert_eq!(rig.control.project.pool.sounds().len(), 13);
    let settings = &rig.control.settings;
    assert_eq!((settings.last_project, settings.next_project), (8, 9));
    assert_eq!(said(&rig), Some(("Settings can't be read", RECORD)));
}

#[test]
fn a_missing_pattern_file_is_reported() {
    let mut files = two_patterns_files();
    files.retain(|(path, _)| path != "projects/3/pattern-2");
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(said(&rig), Some(("Pattern 2 missing", RECORD)));
    let patterns = &rig.control.project.patterns;
    assert_eq!(
        (patterns[1].tracks, patterns[1].notes),
        ([Tree(None); 4], 0)
    );
    assert_eq!(patterns[0].notes, 1);
    assert_eq!(count(&rig, SoundNumber(1)), 1);
    assert_eq!(rig.control.written[..2], [true, false]);
}

#[test]
fn a_damaged_pattern_file_is_renamed_and_reported() {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    let synth = source.synth_on(0);
    put(
        &mut source,
        0,
        0,
        &[entered(0, synth, 60), entered(4, synth, 62)],
    );
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    // The second note's pitch: the first note goes in before the chunk's CRC fails.
    file(&mut files, "projects/3/pattern-1")[HEADER + 12 + 16 + 12] ^= 1;
    let damaged = file(&mut files, "projects/3/pattern-1").clone();
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    assert_eq!(
        requests.last(),
        Some(&Request::Rename {
            from: Path::of("projects/3/pattern-1"),
            to: Path::of("projects/3/pattern-1.damaged"),
        })
    );
    assert_eq!(
        rig.storage.files().get("projects/3/pattern-1.damaged"),
        Some(&damaged)
    );
    assert_eq!(said(&rig), Some(("Pattern 1 damaged", RECORD)));
    let pattern = rig.control.project.patterns[0];
    assert_eq!((pattern.tracks, pattern.notes), ([Tree(None); 4], 0));
    assert_eq!(count(&rig, synth), 0);
    assert_eq!(ready(&rig), NOTE_BLOCKS);
    assert!(!rig.control.written[0]);
}

#[test]
fn a_note_the_note_memory_cannot_hold_damages_its_file() {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    let synth = source.synth_on(0);
    put(
        &mut source,
        0,
        0,
        &[
            entered(0, synth, 60),
            Note {
                velocity: 0,
                ..entered(4, synth, 60)
            },
        ],
    );
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(said(&rig), Some(("Pattern 1 damaged", RECORD)));
    assert!(stored_in(&rig, "projects/3/").contains(&"projects/3/pattern-1.damaged"));
    assert_eq!(rig.control.project.patterns[0].tracks, [Tree(None); 4]);
    assert_eq!(ready(&rig), NOTE_BLOCKS);
}

#[test]
fn a_note_with_an_unknown_condition_or_shape_makes_its_pattern_file_damaged() {
    for extras in [
        Extras {
            condition: 41,
            ..Extras::NEW
        },
        Extras {
            shape: 3,
            ..Extras::NEW
        },
    ] {
        let queue = Queue::new();
        let mut source = Rig::new(&queue);
        let synth = source.synth_on(0);
        put(
            &mut source,
            0,
            0,
            &[
                entered(0, synth, 60),
                Note {
                    extras,
                    ..entered(4, synth, 60)
                },
            ],
        );
        let mut files = saved(&source, 3);
        files.push(settings_at("settings", 3, 4));
        let queue = Queue::new();
        let mut rig = holding(&queue, &files);

        rig.open();

        assert_eq!(
            said(&rig),
            Some(("Pattern 1 damaged", RECORD)),
            "{extras:?}"
        );
        assert!(stored_in(&rig, "projects/3/").contains(&"projects/3/pattern-1.damaged"));
        assert_eq!(rig.control.project.patterns[0].tracks, [Tree(None); 4]);
        assert_eq!(ready(&rig), NOTE_BLOCKS);
    }
}

#[test]
fn notes_of_a_missing_sound_are_dropped_and_counted() {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    let kept = source.synth_on(0);
    let gone = source.synth_on(1);
    put(
        &mut source,
        0,
        0,
        &[
            entered(0, kept, 60),
            entered(4, gone, 60),
            entered(8, gone, 60),
        ],
    );
    // The pattern file still holds its notes.
    source.control.project.pool.delete(gone);
    source.control.project.put(1, None);
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(
        said(&rig),
        Some(("2 notes of a missing sound dropped", RECORD))
    );
    let tree = rig.control.project.patterns[0].tracks[0];
    assert_eq!(notes_in(&rig, tree), [entered(0, kept, 60)]);
    assert_eq!(
        (rig.control.project.patterns[0].notes, count(&rig, kept)),
        (1, 1)
    );
    // Its file no longer holds what the pattern holds, so a save writes it again.
    assert!(!rig.control.written[0]);
}

#[test]
fn notes_past_a_patterns_end_are_dropped_and_counted() {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    let synth = source.synth_on(0);
    put(
        &mut source,
        0,
        0,
        &[
            entered(0, synth, 60),
            // A place past the end of a bar of 4/4, and a bar past the pattern's 1.
            entered(16, synth, 60),
            Note {
                bar: 1,
                ..entered(0, synth, 60)
            },
        ],
    );
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(
        said(&rig),
        Some(("2 notes past a pattern's end dropped", RECORD))
    );
    let tree = rig.control.project.patterns[0].tracks[0];
    assert_eq!(notes_in(&rig, tree), [entered(0, synth, 60)]);
    assert_eq!(
        (rig.control.project.patterns[0].notes, count(&rig, synth)),
        (1, 1)
    );
}

#[test]
fn a_pattern_file_no_record_names_is_deleted() {
    let mut files = two_patterns_files();
    // Pattern 3 is listed without notes, pattern 99 not at all.
    for name in ["pattern-3", "pattern-99", "pattern-4.damaged"] {
        files.push((format!("projects/3/{name}"), std::vec![1, 2, 3]));
    }
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    let requests = rig.open();

    let deleted: Vec<_> = requests
        .iter()
        .filter_map(|request| match request {
            Request::Delete { path } => Some(path.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        deleted,
        ["tmp", "projects/3/pattern-3", "projects/3/pattern-99"]
    );
    assert_eq!(
        stored_in(&rig, "projects/3/"),
        [
            "projects/3/pattern-1",
            "projects/3/pattern-2",
            "projects/3/pattern-4.damaged",
            "projects/3/project",
            "projects/3/view",
        ]
    );
    assert_eq!(said(&rig), None);
}

/// The files of a project 3 whose sounds play the samples at `paths`, without the samples.
fn sample_sounds(paths: &[&str]) -> Files {
    let queue = Queue::new();
    let mut source = Rig::new(&queue);
    for (pad, &path) in (0..).zip(paths) {
        let sound = source.synth_on(pad);
        let sound = source.control.project.pool.get_mut(sound).unwrap();
        sound.engine = Engine::Sample(Sample::Missing(Path::of(path)));
        sound.set(END.id, 9_000);
    }
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    files
}

#[test]
fn a_gone_sample_makes_its_sound_missing() {
    let queue = Queue::new();
    let mut rig = holding(&queue, &sample_sounds(&["samples/drums/kick.wav"]));

    rig.open();

    assert_eq!(
        rig.control.project.pool.sounds()[0].engine,
        Engine::Sample(Sample::Missing(Path::of("samples/drums/kick.wav")))
    );
    assert_eq!(said(&rig), Some(("1 sample missing", ACCENT)));
}

#[test]
fn two_sounds_of_one_gone_file_count_one_sample() {
    let queue = Queue::new();
    let mut rig = holding(
        &queue,
        &sample_sounds(&[
            "samples/drums/kick.wav",
            "samples/snare.wav",
            "samples/drums/kick.wav",
        ]),
    );

    rig.open();

    assert_eq!(said(&rig), Some(("2 samples missing", ACCENT)));
    let queue = Queue::new();
    let mut rig = holding(
        &queue,
        &sample_sounds(&["samples/drums/kick.wav", "samples/drums/kick.wav"]),
    );

    rig.open();

    assert_eq!(said(&rig), Some(("1 sample missing", ACCENT)));
}

#[test]
fn a_sound_of_a_file_the_start_up_did_not_load_stays_missing() {
    let mut files = sample_sounds(&["samples/plain.wav"]);
    files.push((
        String::from("samples/plain.wav"),
        wav::sine(440.0, 0.5, 44_100, Encoding::Int16, 1),
    ));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    let sound = rig.control.project.pool.sounds()[0];
    assert_eq!(
        sound.engine,
        Engine::Sample(Sample::Missing(Path::of("samples/plain.wav")))
    );
    assert_eq!(sound.value(END.id), 9_000);
    // The start-up's line comes first (S16), and with the sample's it makes two, so the box says them.
    let lines: Vec<_> = rig
        .control
        .problems
        .lines()
        .map(|(text, color)| (String::from(text.as_str()), color))
        .collect();
    assert_eq!(
        lines,
        [
            (String::from("1 file not loaded"), RECORD),
            (String::from("1 sample missing"), ACCENT)
        ]
    );
    assert_eq!(said(&rig), None);
    assert_eq!(rig.control.view.question, Some(Question::Problems));
}

#[test]
fn a_sample_found_by_another_case_plays() {
    let mut files = sample_sounds(&["samples/Drums/KICK.wav"]);
    files.extend(library().map(|(path, bytes)| (String::from(path), bytes)));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    let sound = rig.control.project.pool.sounds()[0];
    assert_eq!(sound.engine, Engine::Sample(Sample::File(KICK.file)));
    // Fitted to the file as a relink fits it: End at most its last frame.
    assert_eq!(sound.value(END.id), 4_799);
    assert_eq!(said(&rig), None);
}

/// The files of `two_patterns_files` without pattern 2's file and with Syn 1 playing a sample that
/// is gone: two problems.
fn two_problems() -> Files {
    let queue = Queue::new();
    let mut source = two_patterns(&queue);
    source
        .control
        .project
        .pool
        .get_mut(SoundNumber(1))
        .unwrap()
        .engine = Engine::Sample(Sample::Missing(Path::of("samples/gone.wav")));
    let mut files = saved(&source, 3);
    files.retain(|(path, _)| path != "projects/3/pattern-2");
    files.push(settings_at("settings", 3, 4));
    files
}

#[test]
fn one_problem_shows_in_the_header() {
    let mut files = two_patterns_files();
    files.retain(|(path, _)| path != "projects/3/pattern-2");
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(said(&rig), Some(("Pattern 2 missing", RECORD)));
    assert_eq!(rig.control.view.question, None);
}

#[test]
fn two_problems_open_the_box() {
    let queue = Queue::new();
    let mut rig = holding(&queue, &two_problems());

    rig.open();

    assert_eq!(rig.control.view.question, Some(Question::Problems));
    assert_eq!(said(&rig), None);
    assert!(asks(
        &mut rig,
        &[
            ("Pattern 2 missing", RECORD),
            ("1 sample missing", ACCENT),
            ("OK closes", DIM)
        ]
    ));
}

#[test]
fn ok_or_cancel_closes_the_box() {
    for button in [Button::Ok, Button::Cancel] {
        let queue = Queue::new();
        let mut rig = holding(&queue, &two_problems());
        rig.open();

        rig.tap(1_000, button);
        rig.step(1_010);

        assert_eq!(rig.control.view.question, None);
        assert_eq!(said(&rig), None);
        // OK on the cell of a note would open its context menu, and CANCEL would remove the note.
        assert!(rig.control.view.context_menu.is_none());
        assert_eq!(rig.control.project.patterns[0].notes, 1);
    }
}

#[test]
fn a_long_list_of_patterns_becomes_a_count() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    for position in 0..99 {
        rig.control.problems.damaged.add(position);
    }
    rig.control.problems.samples_missing = 1;
    rig.control.view.question = Some(Question::Problems);

    assert!(asks(
        &mut rig,
        &[
            ("99 patterns damaged", RECORD),
            ("1 sample missing", ACCENT),
            ("OK closes", DIM)
        ]
    ));
}

#[test]
fn inputs_wait_for_the_opening() {
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &[]);
    let loading = drawn(&[], Some(("Loading library", ACCENT)), |_| {}, &[None; 4]);
    rig.step(1);
    // The start-up's `Delete` and `List`.
    for _ in 0..2 {
        rig.serve(0);
        rig.step(1);
    }
    assert!(rig.control.opening.is_some());

    rig.menu(1, 2);
    rig.step(10);

    assert!(shows(&rig.control, &loading));
    rig.serve(10);
    rig.step(11);
    assert!(rig.control.opening.is_some());
    assert!(shows(&rig.control, &loading));
    rig.open();
    assert!(rig.control.opening.is_none());
    assert_eq!(rig.control.view.screen, view::Screen::Step);
    assert!(shows_step(&rig.control, &STEP_HEADER));
}

#[test]
fn the_seeded_rig_opens_an_empty_saved_project() {
    let queue = Queue::new();
    let rig = Rig::new(&queue);

    assert_eq!(rig.control.project_number, 1);
    assert!(rig.control.project.pool.sounds().is_empty());
    assert_eq!(said(&rig), None);
    assert!(rig.control.files.project.is_some() && rig.control.files.settings.is_some());
}

/// The messages sent so far, without their numbers and samples.
fn kinds(rig: &mut Rig<'_>) -> Vec<MessageKind> {
    rig.sent().into_iter().map(|message| message.kind).collect()
}

pub(super) fn set(target: Target, id: ParamId, value: i32) -> MessageKind {
    MessageKind::SetParam { target, id, value }
}

/// `rig` as the device starts it: from the factory project, whose sounds the audio part holds.
fn as_device(mut rig: Rig<'_>) -> Rig<'_> {
    rig.control.project = const { Project::factory() };
    rig
}

#[test]
fn an_opened_project_is_sent_to_the_audio_part() {
    let source_queue = Queue::new();
    let mut source = Rig::with_files(&source_queue, &library());
    source.open();
    let first = source.synth_on(0);
    let second = source.synth_on(1);
    let kick = sample_on(&mut source, 2, KICK.file);
    let project = &mut source.control.project;
    project.pool.get_mut(first).unwrap().set(CUTOFF.id, 5_000);
    project.tracks[1].set(TRACK_LEVEL.id, 30_000);
    project.tracks[1].slots[2] = Slot::new(Effect::Delay);
    project.tracks[1].slots[2].set(DELAY_TIME.id, 1_920);
    project.tracks[2].set(MUTE.id, 1);
    project.tempo = 9_800;
    project.master = 40_000;
    project.key = 9;
    project.scale = 2;
    // Quantize is not the audio part's.
    project.quantize = false;
    project.patterns[0].bars = 2;
    for track in 0..4 {
        put(&mut source, 0, track, &[entered(0, first, 60)]);
    }
    // Another pattern's notes are not sent.
    put(&mut source, 1, 0, &[entered(4, second, 62)]);
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    files.extend(library().map(|(path, bytes)| (String::from(path), bytes)));
    let queue = Queue::new();
    let mut rig = as_device(holding(&queue, &files));

    rig.open();

    let sent = rig.sent();
    let pool = &source.control.project.pool;
    let kick_values = ENTRIES
        .iter()
        .filter(|entry| entry.scope == Scope::Sound)
        .zip(pool.get(kick).unwrap().values)
        .zip(SOUND_DEFAULTS)
        .filter(|&((_, value), default)| value != default)
        .map(|((entry, value), _)| set(Target::Sound(kick), entry.id, value));
    let mut expected = std::vec![
        MessageKind::ClearSounds,
        MessageKind::NewSound { sound: first },
        set(Target::Sound(first), CUTOFF.id, 5_000),
        MessageKind::NewSound { sound: second },
        MessageKind::NewSound { sound: kick },
    ];
    expected.extend(kick_values);
    expected.extend([
        MessageKind::SoundEngine {
            sound: kick,
            engine: NoteEngine::Sample(Some(KICK)),
        },
        set(Target::Track(1), TRACK_LEVEL.id, 30_000),
        MessageKind::SlotEffect {
            track: 1,
            slot: 2,
            effect: Effect::Delay,
        },
        set(Target::Slot { track: 1, slot: 2 }, DELAY_TIME.id, 1_920),
        set(Target::Track(2), MUTE.id, 1),
        set(Target::Project, MASTER_LEVEL.id, 40_000),
        set(Target::Project, TEMPO.id, 9_800),
        set(Target::Project, KEY.id, 9),
        set(Target::Project, SCALE.id, 2),
        MessageKind::Meter {
            meter: Meter {
                tick: 0,
                bar: 0,
                bars: 2,
                signature: FOUR_FOUR,
            },
        },
    ]);
    assert_eq!(
        sent.iter().map(|message| message.kind).collect::<Vec<_>>(),
        expected
    );
    assert!(expected.contains(&set(Target::Sound(kick), END.id, 4_799)));
    // Then the four trees of pattern 1, numbered after the messages.
    let trees = rig.control.project.patterns[0].tracks;
    assert!(trees.iter().all(|&tree| tree != Tree(None)));
    let versions: Vec<_> = versions(&mut rig)
        .into_iter()
        .map(|version| (version.number, version.track, version.tree, version.queued))
        .collect();
    let next = sent.len() as u32;
    assert_eq!(
        versions,
        (0..4)
            .map(|track| (
                next + u32::from(track),
                track,
                trees[usize::from(track)],
                false
            ))
            .collect::<Vec<_>>()
    );
    assert!((0..4).all(|track| rig.control.player.tree(track) == trees[usize::from(track)]));
    assert_eq!(said(&rig), None);
}

#[test]
fn an_empty_saved_project_sends_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn an_empty_saved_project_opened_from_the_factory_project_only_clears_the_sounds() {
    let queue = Queue::new();
    let mut rig = as_device(Rig::with_files(&queue, &[]));

    rig.open();

    assert_eq!(kinds(&mut rig), [MessageKind::ClearSounds]);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn a_fresh_factory_project_sends_nothing() {
    let queue = Queue::new();
    let mut rig = as_device(Rig::unseeded(&queue, &[]));

    rig.open();

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    // A project that cannot be opened leaves the factory project too.
    let mut files = two_patterns_files();
    file(&mut files, "projects/3/project")[HEADER + 8] ^= 1;
    let queue = Queue::new();
    let mut rig = as_device(holding(&queue, &files));

    rig.open();

    assert_eq!(said(&rig), Some(("Project 3 can't be opened", RECORD)));
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn the_sending_waits_for_room() {
    let source_queue = Queue::new();
    let mut source = Rig::new(&source_queue);
    let sounds: Vec<_> = (0..152)
        .map(|index| {
            let pool = &mut source.control.project.pool;
            let sound = pool.new_synth().unwrap();
            pool.get_mut(sound).unwrap().set(CUTOFF.id, 1_000 + index);
            sound
        })
        .collect();
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    // The queue fills before every sound is sent, and the opening goes on. An input meanwhile is
    // dropped, not kept for later.
    rig.settle(10);
    assert!(rig.control.opening.is_some());
    rig.press(12, Button::Play);
    rig.step(13);

    assert!(rig.control.opening.is_some());
    let mut sent = kinds(&mut rig);
    assert!(sent.len() > 100 && sent.len() < 400);

    rig.step(14);

    assert!(rig.control.opening.is_none());
    sent.extend(kinds(&mut rig));
    let expected: Vec<_> = sounds
        .iter()
        .zip(1_000..)
        .flat_map(|(&sound, cutoff)| {
            [
                MessageKind::NewSound { sound },
                set(Target::Sound(sound), CUTOFF.id, cutoff),
            ]
        })
        .collect();
    assert_eq!(sent, expected);
    assert_eq!(rig.control.player.run(), None);
    assert_eq!(said(&rig), None);
}

#[test]
fn a_saved_volume_is_sent_at_the_opening_unless_a_turn_sent_it() {
    let volume = OUTPUT_VOLUME.default + 2 * 512;
    let mut settings = DeviceSettings::new();
    settings.last_project = 1;
    settings.next_project = 2;
    settings.set(OUTPUT_VOLUME.id, volume);
    let mut out = [0; 128];
    let size = write_settings(&settings, &mut out);
    let files = [("settings", out[..size].to_vec())];
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &files);

    rig.open();

    let sent = set(Target::Device, OUTPUT_VOLUME.id, volume);
    assert_eq!(kinds(&mut rig), [sent]);
    // The volume turned to it while the library loaded was told to the audio part by the turn.
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &files);
    rig.step(1);
    for _ in 0..2 {
        rig.serve(0);
        rig.step(1);
    }
    rig.turn(2, VOLUME, 2);
    rig.step(3);

    rig.open();

    assert_eq!(kinds(&mut rig), [sent]);
}

#[test]
fn the_control_parts_own_sequencer_mutes_a_track_the_opened_project_mutes() {
    for muted in [false, true] {
        let source_queue = Queue::new();
        let mut source = Rig::new(&source_queue);
        let synth = source.synth_on(0);
        put(&mut source, 0, 0, &[entered(0, synth, 60)]);
        source.control.project.tracks[0].set(MUTE.id, i32::from(muted));
        let mut files = saved(&source, 3);
        files.push(settings_at("settings", 3, 4));
        let queue = Queue::new();
        let mut rig = holding(&queue, &files);
        rig.open();

        rig.press(1_000, Button::Play);
        rig.step(1_001);

        assert_eq!(rig.control.player.sounding().count(), usize::from(!muted));
    }
}

#[test]
fn the_control_parts_own_sequencer_swings_as_the_opened_project() {
    let source_queue = Queue::new();
    let mut source = Rig::new(&source_queue);
    source.control.project.tracks[0].set(GRID.id, 960);
    source.control.project.tracks[0].set(SWING.id, 70);
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(
        rig.control.player.swing(0),
        Swing {
            grid: 960,
            percent: 70
        }
    );
}
