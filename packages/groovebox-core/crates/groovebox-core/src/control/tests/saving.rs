//! Autosave: the changed pattern files, the project file and the sweep 2 s after the last change,
//! the view and the settings 10 s after the first, never losing an edit and never leaving storage
//! unopenable (S4 to S9, S12, S17). At 120 BPM in 4/4 2 s are 96,000 samples and 10 s 480,000.

use super::pattern::{entered, notes_in, put, ready, versions};
use super::patterns::{CLEAR_ROW, DELETE_ROW, on_patterns, pick};
use super::record::counting_in_on_t4;
use super::undo::shift_cancel;
use super::*;
use crate::library::wav::{self, Encoding};
use crate::project::file::{read_settings, write_project};
use crate::store::file::PatternReader;
use crate::store::note::Note;
use crate::ui::layout::HEADER_LINE;
use std::format;
use std::string::String;
use view::Screen;

/// Each request in short: what it does and the paths it names.
pub(super) fn names(requests: &[Request]) -> Vec<String> {
    requests
        .iter()
        .map(|request| match request {
            Request::Begin { file } => format!("Begin {}", file.as_str()),
            Request::Append { .. } => String::from("Append"),
            Request::Commit => String::from("Commit"),
            Request::Rename { from, to } => format!("Rename {} {}", from.as_str(), to.as_str()),
            Request::List { folder, .. } => format!("List {}", folder.as_str()),
            Request::Delete { path } => format!("Delete {}", path.as_str()),
            other => format!("{other:?}"),
        })
        .collect()
}

/// The requests of a save of pattern 1 and the project file of project 1 (S4, S7).
const PATTERN_1_AND_PROJECT: [&str; 8] = [
    "Begin projects/1/pattern-1",
    "Append",
    "Commit",
    "Begin projects/1/project",
    "Append",
    "Rename projects/1/project projects/1/project.prev",
    "Commit",
    "List projects/1",
];

/// A rig on a copy of `rig`'s storage, opened.
fn reopened<'a>(queue: &'a Queue<Message, MESSAGE_QUEUE>, rig: &Rig<'_>) -> Rig<'a> {
    let files: Vec<_> = rig
        .storage
        .files()
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.clone()))
        .collect();
    let mut reopened = Rig::unseeded(queue, &files);
    reopened.open();
    reopened
}

/// The notes of track `track` of the pattern in `slot`.
fn notes_of(rig: &Rig<'_>, slot: usize, track: usize) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[slot].tracks[track])
}

/// The notes a pattern file holds.
fn in_file(file: &[u8]) -> Vec<Note> {
    let mut notes = Vec::new();
    PatternReader::new()
        .take(file, |_, note, _| notes.push(note))
        .unwrap();
    notes
}

/// The file at `path`.
fn stored_at<'a>(rig: &'a Rig<'_>, path: &str) -> Option<&'a Vec<u8>> {
    rig.storage.files().get(path)
}

/// A new project with Syn 1 on T1's pad 1, selected.
fn with_a_synth(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
    let mut rig = Rig::new(queue);
    let synth = rig.synth_on(0);
    (rig, synth)
}

#[test]
fn a_change_saves_two_seconds_after_the_last_one() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.tap(50_000, Button::Step(4));

    // The tap's release at 50,001 is the last change.
    assert_eq!(names(&rig.settle(146_000)), Vec::<String>::new());
    assert_eq!(names(&rig.settle(146_001)), PATTERN_1_AND_PROJECT);

    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(said(&reopened), None);
    assert_eq!(notes_of(&reopened, 0, 0), notes_of(&rig, 0, 0));
    assert_eq!(notes_of(&rig, 0, 0).len(), 2);
}

#[test]
fn a_take_of_the_count_in_saves_two_seconds_after_it_goes_in() {
    let queue = Queue::new();
    let (mut rig, _) = counting_in_on_t4(&queue);
    // Tick 7,600 snaps onto the first beat, where the take goes in with no input.
    rig.hit(95_000, 0, 100);
    rig.release(95_500, 0);
    rig.step(96_000);

    assert_eq!(names(&rig.settle(191_999)), Vec::<String>::new());
    assert_eq!(names(&rig.settle(192_000)), PATTERN_1_AND_PROJECT);
    assert_eq!(
        in_file(stored_at(&rig, "projects/1/pattern-1").unwrap()),
        notes_of(&rig, 0, 3)
    );
}

#[test]
fn changes_that_go_on_save_every_ten_seconds() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);

    for second in 0..10 {
        rig.tap(second * 48_000, Button::Step(second as u8));
        assert_eq!(
            names(&rig.settle(second * 48_000 + 47_999)),
            Vec::<String>::new(),
            "{second}"
        );
    }

    // The first change was at 0, so the view is due too.
    let view = ["Begin projects/1/view", "Append", "Commit"];
    assert_eq!(
        names(&rig.settle(480_000)),
        [&PATTERN_1_AND_PROJECT[..], &view].concat()
    );
}

#[test]
fn a_press_that_changes_nothing_writes_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(1_000, 1);
    rig.menu(2_000, 0);

    assert_eq!(names(&rig.settle(200_000)), Vec::<String>::new());
    assert_eq!(names(&rig.settle(480_999)), Vec::<String>::new());
    // The rig's storage holds no view file yet (S19).
    assert_eq!(
        names(&rig.settle(481_000)),
        ["Begin projects/1/view", "Append", "Commit"]
    );
    assert_eq!(names(&rig.settle(2_000_000)), Vec::<String>::new());
}

#[test]
fn the_view_and_settings_save_ten_seconds_after_the_first_change() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.turn(1_000, VOLUME, -3);
    rig.tap(2_000, Button::Roll);

    assert_eq!(names(&rig.settle(480_999)), Vec::<String>::new());
    assert_eq!(
        names(&rig.settle(481_000)),
        [
            "Begin projects/1/view",
            "Append",
            "Commit",
            "Begin settings",
            "Append",
            "Rename settings settings.prev",
            "Commit",
        ]
    );

    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(reopened.control.view.screen, Screen::Roll);
    assert_eq!(
        reopened.control.settings.get(OUTPUT_VOLUME.id),
        rig.control.settings.get(OUTPUT_VOLUME.id)
    );
    assert_ne!(
        rig.control.settings.get(OUTPUT_VOLUME.id),
        DeviceSettings::new().get(OUTPUT_VOLUME.id)
    );
}

#[test]
fn a_change_a_crc_of_the_whole_file_misses_is_saved() {
    // PROJ (36 bytes) and SETS (48) end with their own CRC-32 right after their content, which
    // cancels them out of a CRC-32 over the whole file.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.control.project.tempo += 100;
    rig.turn(1_000, VOLUME, -3);

    assert_eq!(
        names(&rig.settle(97_000)),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
        ]
    );
    assert_eq!(
        names(&rig.settle(481_000)),
        [
            "Begin projects/1/view",
            "Append",
            "Commit",
            "Begin settings",
            "Append",
            "Rename settings settings.prev",
            "Commit",
        ]
    );
    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(reopened.control.project.tempo, rig.control.project.tempo);
    assert_eq!(
        reopened.control.settings.get(OUTPUT_VOLUME.id),
        rig.control.settings.get(OUTPUT_VOLUME.id)
    );
}

#[test]
fn only_changed_patterns_are_written() {
    let queue = Queue::new();
    let (mut rig, synth) = with_a_synth(&queue);
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    rig.tap(1_000, Button::Step(0));
    assert_eq!(
        names(&rig.settle(100_000))[..4],
        [
            "Begin projects/1/pattern-1",
            "Append",
            "Commit",
            "Begin projects/1/pattern-2"
        ]
    );

    rig.tap(200_000, Button::Step(4));

    assert_eq!(names(&rig.settle(300_000)), PATTERN_1_AND_PROJECT);
}

#[test]
fn a_cleared_pattern_loses_its_file_in_the_sweep() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.settle(100_000);
    assert!(stored_at(&rig, "projects/1/pattern-1").is_some());

    on_patterns(&mut rig, 200_000);
    pick(&mut rig, 200_100, 1, CLEAR_ROW);
    rig.tap(200_200, Button::Ok);

    assert_eq!(
        names(&rig.settle(400_000)),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
            "Delete projects/1/pattern-1",
            "List projects/1",
        ]
    );
    assert_eq!(stored_at(&rig, "projects/1/pattern-1"), None);
}

#[test]
fn an_undone_delete_writes_its_pattern_again() {
    let queue = Queue::new();
    let (mut rig, synth) = with_a_synth(&queue);
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    on_patterns(&mut rig, 1_000);
    rig.settle(200_000);
    assert!(stored_at(&rig, "projects/1/pattern-2").is_some());
    pick(&mut rig, 300_000, 2, DELETE_ROW);
    rig.tap(300_100, Button::Ok);
    let requests = names(&rig.settle(500_000));
    assert!(
        requests.contains(&String::from("Delete projects/1/pattern-2")),
        "{requests:?}"
    );

    shift_cancel(&mut rig, 600_000);

    assert_eq!(names(&rig.settle(800_000))[0], "Begin projects/1/pattern-2");
    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(said(&reopened), None);
    assert_eq!(notes_of(&reopened, 1, 0), [entered(0, synth, 60)]);
}

#[test]
fn edits_during_a_save_go_in_the_next() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.step(97_002);
    let earlier = notes_of(&rig, 0, 0);
    assert_eq!(names(&[rig.serve(97_002)]), ["Begin projects/1/pattern-1"]);
    rig.step(97_003);

    // Two actions, so that the kept version lets go of the tree the save took.
    rig.tap(97_010, Button::Step(4));
    rig.tap(97_020, Button::Step(8));
    rig.step(97_030);
    for version in versions(&mut rig) {
        rig.applied(version.number, 97_030);
    }
    let held = ready(&rig);
    assert_eq!(names(&[rig.serve(97_030)]), ["Append"]);
    rig.step(97_031);
    assert_eq!(ready(&rig), held);
    assert_eq!(names(&[rig.serve(97_031)]), ["Commit"]);
    rig.step(97_032);

    assert!(ready(&rig) > held);
    assert_eq!(
        in_file(stored_at(&rig, "projects/1/pattern-1").unwrap()),
        earlier
    );
    rig.settle(97_040);
    // The project file the save wrote holds the three notes' count already.
    assert_eq!(names(&rig.settle(193_020)), Vec::<String>::new());
    assert_eq!(names(&rig.settle(193_021)), PATTERN_1_AND_PROJECT[..3]);
    assert_eq!(
        in_file(stored_at(&rig, "projects/1/pattern-1").unwrap()),
        notes_of(&rig, 0, 0)
    );
    assert_eq!(notes_of(&rig, 0, 0).len(), 3);
}

/// Changes the project with `change` once the first page of its project file went out, 4 synths
/// filling several pages of an I/O buffer cut to 1,024 bytes, on the Patterns page: the file is
/// dropped without its `Rename` or `Commit`, and the next save writes it whole. Gives the rig
/// reopened on its storage after that save, which holds what `rig` holds.
fn changed_between_pages<'a>(
    rig: &mut Rig<'_>,
    queue: &'a Queue<Message, MESSAGE_QUEUE>,
    change: impl FnOnce(&mut Rig<'_>),
) -> Rig<'a> {
    for _ in 0..4 {
        rig.control.project.pool.new_synth().unwrap();
    }
    rig.io.truncate(1_024);
    on_patterns(rig, 1_000);
    rig.step(97_014);
    assert_eq!(names(&[rig.serve(97_014)]), ["Begin projects/1/project"]);
    rig.step(97_015);
    assert_eq!(names(&[rig.serve(97_015)]), ["Append"]);

    change(rig);

    let rest = names(&rig.settle(97_100));
    assert!(rest.iter().all(|name| name == "Append"), "{rest:?}");
    assert_eq!(stored_at(rig, "projects/1/project.prev"), None);
    let requests = names(&rig.settle(300_000));
    assert_eq!(requests[0], "Begin projects/1/project");
    assert_eq!(
        requests[requests.len() - 3..],
        [
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1"
        ]
    );
    let reopened = reopened(queue, rig);
    assert_eq!(said(&reopened), None);
    assert!(reopened.control.project.pool == rig.control.project.pool);
    assert_eq!(
        reopened.control.project.next_number,
        rig.control.project.next_number
    );
    assert_eq!(reopened.control.project.list, rig.control.project.list);
    reopened
}

#[test]
fn a_project_file_whose_pool_changes_between_pages_waits_for_the_next_save() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let reopened_queue = Queue::new();

    let reopened = changed_between_pages(&mut rig, &reopened_queue, |rig| {
        rig.control.project.pool.new_synth().unwrap();
        rig.menu(97_020, 8);
    });

    assert_eq!(reopened.control.project.pool.sounds().len(), 5);
}

#[test]
fn a_sound_deleted_and_another_added_between_pages_wait_for_the_next_save() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let reopened_queue = Queue::new();

    let reopened = changed_between_pages(&mut rig, &reopened_queue, |rig| {
        let pool = &mut rig.control.project.pool;
        pool.delete(pool.sounds()[0].number);
        pool.new_synth().unwrap();
        rig.menu(97_020, 8);
    });

    assert_eq!(reopened.control.project.pool.next(), 6);
}

#[test]
fn a_pattern_new_between_pages_waits_for_the_next_save() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let reopened_queue = Queue::new();

    // OK on New, the Patterns page's first row.
    let reopened = changed_between_pages(&mut rig, &reopened_queue, |rig| {
        rig.tap(97_020, Button::Ok);
    });

    assert_eq!(reopened.control.project.list.len(), 17);
    assert_eq!(reopened.control.project.next_number, 18);
}

#[test]
fn a_pattern_swept_during_a_save_and_brought_back_is_written_again() {
    let queue = Queue::new();
    let (mut rig, synth) = with_a_synth(&queue);
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    rig.tap(1_000, Button::Play);
    on_patterns(&mut rig, 2_000);
    rig.step(98_014);
    while !matches!(rig.control.request, Some(Request::List { .. })) {
        rig.serve(98_014);
        rig.step(98_015);
    }
    assert!(stored_at(&rig, "projects/1/pattern-1").is_some());

    // The playing pattern plays out, so it keeps its trees.
    pick(&mut rig, 98_100, 1, DELETE_ROW);
    rig.tap(98_200, Button::Ok);
    let requests = names(&rig.settle(98_300));
    assert!(
        requests.contains(&String::from("Delete projects/1/pattern-1")),
        "{requests:?}"
    );
    shift_cancel(&mut rig, 99_000);

    assert_eq!(names(&rig.settle(200_000))[0], "Begin projects/1/pattern-1");
    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(said(&reopened), None);
    assert_eq!(notes_of(&reopened, 0, 0), [entered(0, synth, 60)]);
}

#[test]
fn a_full_storage_keeps_the_old_files_and_says_so() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    let old = stored_at(&rig, "projects/1/project").unwrap().clone();
    let files = rig.storage.files().clone();
    let (_, new) = write_project(
        &rig.control.project,
        1,
        &rig.control.library,
        0,
        &mut rig.io,
    );
    let used: usize = files.values().map(Vec::len).sum();
    rig.storage = MemoryStorage::new((used + new - 1) as u64);
    for (path, bytes) in files {
        rig.storage.put(&path, bytes);
    }
    rig.menu(1_000, 0);

    assert_eq!(
        names(&rig.settle(100_000)),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "Rename projects/1/project.prev projects/1/project",
        ]
    );
    assert_eq!(said(&rig), Some(("Storage full. Not saved", RECORD)));
    assert_eq!(stored_at(&rig, "projects/1/project"), Some(&old));
    assert_eq!(stored_at(&rig, "projects/1/project.prev"), None);
    assert_eq!(names(&rig.settle(300_000)), Vec::<String>::new());

    rig.menu(400_000, 0);

    assert_eq!(names(&rig.settle(500_000))[0], "Begin projects/1/project");
}

#[test]
fn a_failed_save_says_not_saved() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.step(97_002);

    assert_eq!(names(&[rig.fail(97_002)]), ["Begin projects/1/pattern-1"]);
    rig.step(97_003);

    assert_eq!(said(&rig), Some(("Not saved", RECORD)));
    assert_eq!(names(&rig.settle(200_000)), Vec::<String>::new());

    rig.tap(300_000, Button::Step(4));

    assert_eq!(names(&rig.settle(396_001)), PATTERN_1_AND_PROJECT);
}

#[test]
fn a_save_waits_for_the_imports_file() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    let file = wav::sine(440.0, 0.01, 48_000, Encoding::Int16, 1);
    rig.drop_files(1_000, &[("tmp/1/kick.wav", file)]);
    rig.step(1_001);
    while !matches!(rig.serve(1_001), Request::Begin { .. }) {
        rig.step(1_002);
    }
    rig.step(1_002);

    let requests = names(&rig.settle(100_000));

    let commit = requests.iter().position(|name| name == "Commit").unwrap();
    assert!(
        requests[..commit].iter().all(|name| name == "Append"),
        "{requests:?}"
    );
    assert_eq!(
        requests[commit + 1..],
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
            "Delete tmp/1",
        ]
    );
}

#[test]
fn a_cut_save_always_opens() {
    let queue = Queue::new();
    let (mut rig, synth) = with_a_synth(&queue);
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    rig.tap(1_000, Button::Step(0));
    rig.step(97_002);
    let mut cuts = std::vec![rig.storage.files().clone()];
    while rig.control.request.is_some() {
        rig.serve(97_002);
        rig.step(97_003);
        cuts.push(rig.storage.files().clone());
    }
    assert_eq!(cuts.len(), 12);

    for (cut, files) in cuts.iter().enumerate() {
        let files: Vec<_> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect();
        let queue = Queue::new();
        let mut opened = Rig::unseeded(&queue, &files);
        opened.open();

        assert!(
            matches!(
                said(&opened),
                None | Some(("Restored from last save", RECORD))
            ),
            "{cut}: {:?}",
            said(&opened)
        );
        assert_eq!(opened.control.project_number, 1, "{cut}");
        let notes = |rig: &Rig<'_>| [notes_of(rig, 0, 0), notes_of(rig, 1, 0)];
        let before = opened.control.project.pool.sounds().is_empty()
            && notes(&opened).iter().all(Vec::is_empty);
        let after = opened.control.project.pool == rig.control.project.pool
            && notes(&opened) == notes(&rig);
        assert!(before || after, "{cut}");
    }
}

#[test]
fn the_first_start_saves_project_1_at_once() {
    let queue = Queue::new();
    let mut rig = Rig::unseeded(&queue, &[]);
    rig.open();

    assert_eq!(
        names(&rig.settle(2)),
        [
            "Begin projects/1/project",
            "Append",
            "Commit",
            "List projects/1",
            "Begin settings",
            "Append",
            "Commit",
        ]
    );
    let settings = read_settings(stored_at(&rig, "settings").unwrap()).unwrap();
    assert_eq!((settings.last_project, settings.next_project), (1, 2));
    let queue = Queue::new();
    let reopened = reopened(&queue, &rig);
    assert_eq!(said(&reopened), None);
    assert_eq!(reopened.control.project_number, 1);
    assert_eq!(reopened.control.project.pool.sounds().len(), 13);
    assert_eq!(names(&rig.settle(1_000_000)), Vec::<String>::new());
}

#[test]
fn a_restored_project_saves_at_once_and_keeps_its_prev() {
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &[]);
    let good = stored_at(&rig, "projects/1/project").unwrap().clone();
    let mut damaged = good.clone();
    *damaged.last_mut().unwrap() ^= 1;
    rig.storage.put("projects/1/project", damaged);
    rig.storage.put("projects/1/project.prev", good.clone());
    rig.open();
    assert_eq!(said(&rig), Some(("Restored from last save", RECORD)));

    assert_eq!(
        names(&rig.settle(2)),
        [
            "Begin projects/1/project",
            "Append",
            "Commit",
            "List projects/1"
        ]
    );
    assert_eq!(stored_at(&rig, "projects/1/project"), Some(&good));
    assert_eq!(stored_at(&rig, "projects/1/project.prev"), Some(&good));
}

/// Whether the header shows the floppy, a dim picture 7 pixels wide that ends at x 475.
fn shows_floppy(rig: &Rig<'_>) -> bool {
    span(&picture(&rig.control), 463..=479, 4..=10, DIM) == Some((469, 475))
}

#[test]
fn the_floppy_shows_from_the_first_request_until_the_save_ends() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.step(97_000);
    assert!(!shows_floppy(&rig));

    rig.step(97_001);
    assert_eq!(names(&[rig.serve(97_001)]), ["Begin projects/1/pattern-1"]);
    assert!(shows_floppy(&rig));

    // The save waits for its reply a second and a half.
    rig.step(170_000);
    assert!(shows_floppy(&rig));
    rig.settle(170_000);
    assert!(rig.control.save.is_none());
    assert!(!shows_floppy(&rig));
}

#[test]
fn the_floppy_shows_half_a_second_after_the_first_request_of_a_quick_save() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));

    assert_eq!(names(&rig.settle(97_001)), PATTERN_1_AND_PROJECT);
    assert!(rig.control.save.is_none());
    assert!(shows_floppy(&rig));
    rig.step(97_001 + 23_999);
    assert!(shows_floppy(&rig));
    rig.step(97_001 + 24_000);
    assert!(!shows_floppy(&rig));
}

#[test]
fn the_floppy_never_shows_for_a_save_that_writes_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(1_000, 1);
    rig.menu(2_000, 0);

    assert_eq!(names(&rig.settle(98_100)), Vec::<String>::new());
    assert!(!shows_floppy(&rig));

    // The view file is the first to change: the rig's storage holds none yet.
    assert_eq!(names(&rig.settle(481_000)).len(), 3);
    assert!(shows_floppy(&rig));
}

#[test]
fn a_message_hides_the_floppy() {
    let queue = Queue::new();
    let (mut rig, _) = with_a_synth(&queue);
    rig.tap(1_000, Button::Step(0));
    rig.step(97_002);
    assert_eq!(names(&[rig.fail(97_002)]), ["Begin projects/1/pattern-1"]);
    rig.step(97_003);

    assert_eq!(said(&rig), Some(("Not saved", RECORD)));
    assert!(!shows_floppy(&rig));
    rig.control.message = None;
    assert!(shows_floppy(&rig));
}

#[test]
fn a_long_sound_name_stops_short_of_the_floppy() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.synth_on(0);
    let long: String = ('a'..='z').cycle().take(40).collect();
    let name = &mut rig.control.project.pool.get_mut(synth).unwrap().name;
    *name = Label::new();
    name.push_str(&long);
    rig.control.floppy_until = 1_000;
    // SOUND's Volume envelope page, whose name is among the longest.
    rig.menu(10, 2);
    rig.page(20, 4);

    rig.step(30);

    // The floppy and its gap take 13 pixels, as the metronome's icon does.
    let cut = format!("{}…", &long[..33]);
    let mut expected = crate::screen::Screen::new();
    draw_header(
        &mut expected,
        &[
            ("Sound", ACCENT),
            ("Volume envelope", TEXT),
            ("T1", TEXT),
            (&cut, TEXT),
            ("Pads", DIM),
        ]
        .map(|(text, color)| Piece { text, color }),
        &["P1", "1/1", "120.0"].map(|text| Piece { text, color: TEXT }),
        None,
        false,
        true,
        "",
    );
    let rows = WIDTH * (HEADER_LINE as usize + 1);
    assert!(picture(&rig.control).pixels()[..rows] == expected.pixels()[..rows]);
}
