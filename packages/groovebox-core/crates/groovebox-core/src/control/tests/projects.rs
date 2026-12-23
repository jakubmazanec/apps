//! The PROJECT screen: New and the listed projects, and the context menu of a project.

use super::copy::shift_copy;
use super::erase::asks;
use super::library::{converted_with, row};
use super::opening::{holding, saved, set, settings_at};
use super::pattern::{entered, notes_in, put, ready, versions};
use super::roll::taps;
use super::sample_sounds::sample_on;
use super::saving::names;
use super::undo::{put_each, report, shift_cancel};
use super::*;
use crate::format::{CHUNK_HEAD, HEADER, read_chunks, write_header};
use crate::library::FileId;
use crate::library::wav::{self, Encoding};
use crate::message::SampleFile;
use crate::param::{
    ARP_MODE, CHORD, DELAY_TIME, MASTER_LEVEL, OWN_SHAPE, RANGE, REPEAT, REPEAT_LENGTH, SWING,
};
use crate::project::file::read_settings;
use crate::project::{FOUR_FOUR, Project};
use crate::sequencer::Meter;
use crate::storage::{Memory, Path};
use crate::store::curve::Curve;
use crate::store::note::Note;
use crate::store::{NOTE_BLOCKS, Tree};
use crate::ui::list::{Row, draw_rows};
use std::format;
use std::string::String;
use view::{Cursor, Question, Screen, StepCursor};

/// The header of PROJECT on T1 in PADS mode with pad 1 empty.
const PROJECT_HEADER: [(&str, Color); 4] =
    [("Project", ACCENT), ("T1", TEXT), ("1", DIM), ("Pads", DIM)];

/// A rig whose storage holds projects 1, which opens, 2 and 4, which is in the old format. The
/// settings name 5 as the next project, so that no save of them shows the floppy.
fn three_projects(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut old = [0; HEADER];
    write_header(&mut old, 0);
    old[4] = 3;
    let (settings, bytes) = settings_at("settings", 1, 5);
    let mut rig = Rig::with_files(
        queue,
        &[
            (settings.as_str(), bytes),
            ("projects/2/project", std::vec![1, 2, 3]),
            ("projects/4/project", old.to_vec()),
        ],
    );
    rig.open();
    rig
}

/// PROJECT as `rows`, from the row the view scrolled to and with the cursor where the view has it,
/// over an empty strip.
fn listing(rig: &Rig<'_>, rows: &[Row]) -> crate::screen::Screen {
    let cursor = rig.control.view.projects;
    drawn(
        &PROJECT_HEADER,
        None,
        |screen| {
            draw_rows(screen, 17, 16, rows, cursor.scroll, Some(cursor.item), 0);
        },
        &[None; 4],
    )
}

/// Whether the control part draws PROJECT's `listing` of `rows`.
fn shows_rows(rig: &Rig<'_>, rows: &[Row]) -> bool {
    shows(&rig.control, &listing(rig, rows))
}

/// PROJECT's rows of `three_projects`.
fn three_rows() -> [Row<'static>; 4] {
    [
        row("New", None),
        row("Project 1", Some("open")),
        row("Project 2", None),
        Row {
            alert: true,
            dim: true,
            ..row("Project 4", Some("old format"))
        },
    ]
}

/// New, then a row for each of `names`, the first project open.
fn rows_of(names: &[String]) -> Vec<Row<'_>> {
    [row("New", None)]
        .into_iter()
        .chain(
            names
                .iter()
                .enumerate()
                .map(|(at, name)| row(name, (at == 0).then_some("open"))),
        )
        .collect()
}

#[test]
fn menu_and_step_7_show_project() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    rig.menu(10, 6);
    rig.step(30);

    assert_eq!(rig.control.view.screen, view::Screen::Project);
    assert!(shows_frame(
        &rig.control,
        &drawn(&PROJECT_HEADER, None, |_| {}, &[None; 4])
    ));
    assert!(rig.control.encoder_items().is_empty());
}

#[test]
fn the_list_draws_new_and_the_projects() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);

    rig.menu(10, 6);
    rig.step(30);

    assert!(shows_rows(&rig, &three_rows()));
    // Project 4's row, the fourth: its text dim from x 5 and its label red up to x 474.
    let screen = picture(&rig.control);
    assert_eq!(span(&screen, 2..=300, 62..=68, DIM), Some((5, 57)));
    assert_eq!(span(&screen, 2..=300, 62..=68, TEXT), None);
    assert_eq!(span(&screen, 300..=477, 62..=68, RECORD), Some((416, 474)));
    assert_eq!(span(&screen, 300..=477, 62..=68, DIM), None);
}

#[test]
fn showing_project_lands_on_the_open_project() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    // The opening landed it on the open project already, so it starts elsewhere.
    rig.control.view.projects = Cursor { item: 3, scroll: 0 };

    rig.menu(10, 6);
    rig.step(30);

    assert_eq!(rig.control.view.projects, Cursor { item: 1, scroll: 0 });
}

#[test]
fn arrows_move_over_the_list() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    rig.menu(0, 6);
    let at = |rig: &Rig<'_>| rig.control.view.projects;

    rig.tap(20, Button::Up);
    rig.step(30);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });
    rig.tap(40, Button::Down);
    rig.tap(50, Button::Plus);
    rig.step(60);
    assert_eq!(at(&rig), Cursor { item: 2, scroll: 0 });

    // A page of 16 rows to the right stops at the last row, Project 4's.
    rig.tap(70, Button::Right);
    rig.step(80);
    assert_eq!(at(&rig), Cursor { item: 3, scroll: 0 });
    rig.tap(90, Button::Minus);
    rig.tap(100, Button::Left);
    rig.step(110);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });

    // SHIFT with an arrow does nothing.
    rig.press(120, Button::Shift);
    rig.tap(130, Button::Down);
    rig.let_go(140, Button::Shift);
    rig.step(150);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });
}

#[test]
fn seventeen_projects_scroll() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    for number in 2..=17 {
        assert!(rig.control.projects.add(number));
    }
    let names: Vec<String> = (1..=17).map(|number| format!("Project {number}")).collect();
    let rows = rows_of(&names);
    let at = |rig: &Rig<'_>| rig.control.view.projects;
    rig.menu(0, 6);
    rig.step(20);
    assert_eq!(at(&rig), Cursor { item: 1, scroll: 0 });
    assert!(shows_rows(&rig, &rows));

    // A page of 16 rows to the right, the last row (17 projects, so row 17) one further.
    rig.tap(30, Button::Right);
    rig.step(40);
    assert_eq!(
        at(&rig),
        Cursor {
            item: 17,
            scroll: 2
        }
    );
    assert!(shows_rows(&rig, &rows));
    rig.tap(50, Button::Left);
    rig.step(60);
    assert_eq!(at(&rig), Cursor { item: 1, scroll: 1 });
    assert!(shows_rows(&rig, &rows));
}

#[test]
fn ok_on_a_project_opens_its_menu() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    rig.menu(0, 6);

    rig.tap(20, Button::Down);
    rig.tap(30, Button::Ok);
    rig.step(40);

    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Project(2)));
    assert_eq!(rig.control.view.picker, None);
    assert!(shows(
        &rig.control,
        &with_menu(listing(&rig, &three_rows()), &["Open", "Copy", "Delete"], 0)
    ));

    rig.tap(50, Button::Cancel);
    rig.step(60);

    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.control.view.projects.item, 2);
}

#[test]
fn a_start_on_project_lands_on_the_open_project() {
    let source_queue = Queue::new();
    let mut source = Rig::new(&source_queue);
    source.control.view.screen = view::Screen::Project;
    let mut files = saved(&source, 2);
    files.push(settings_at("settings", 2, 5));
    files.extend([1, 4].map(|number| (format!("projects/{number}/project"), std::vec![1, 2, 3])));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);

    rig.open();

    assert_eq!(rig.control.project_number, 2);
    assert_eq!(rig.control.view.screen, view::Screen::Project);
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
}

/// Shows PROJECT, moves down `rows` rows from the open project's row and picks Delete in that
/// project's menu, from `sample` to 100 samples later.
fn pick_delete(rig: &mut Rig<'_>, sample: u64, rows: u64) {
    pick(rig, sample, rows, 2);
}

/// Shows PROJECT, moves down `rows` rows from the open project's row and picks Copy in that
/// project's menu, from `sample` to 100 samples later.
fn pick_copy(rig: &mut Rig<'_>, sample: u64, rows: u64) {
    pick(rig, sample, rows, 1);
}

/// Shows PROJECT, moves down `rows` rows from the open project's row and picks line `entry` of that
/// project's menu, which opens on its first, from `sample` to 100 samples later.
fn pick(rig: &mut Rig<'_>, sample: u64, rows: u64, entry: usize) {
    rig.menus_on_first_lines();
    rig.menu(sample, 6);
    let buttons = std::iter::repeat_n(Button::Down, rows as usize)
        .chain([Button::Ok])
        .chain(std::iter::repeat_n(Button::Down, entry))
        .chain([Button::Ok]);
    for (at, button) in buttons.enumerate() {
        rig.tap(sample + 10 * (at as u64 + 1), button);
    }
    rig.step(sample + 100);
}

/// The numbers of the listed projects.
fn listed(rig: &Rig<'_>) -> Vec<u32> {
    (0..rig.control.projects.len())
        .map(|position| rig.control.projects.get(position).0)
        .collect()
}

fn delete_request(number: u32) -> Request {
    Request::Delete {
        path: crate::storage::Path::of(&format!("projects/{number}")),
    }
}

#[test]
fn delete_asks_first() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);

    pick_delete(&mut rig, 10, 1);

    assert_eq!(rig.control.view.question, Some(Question::DeleteProject(2)));
    assert!(asks(
        &mut rig,
        &[
            ("Delete Project 2?", TEXT),
            ("OK deletes, Cancel keeps", DIM)
        ]
    ));

    rig.tap(200, Button::Cancel);
    rig.step(210);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.take_request(), None);
    assert_eq!(listed(&rig), [1, 2, 4]);
}

#[test]
fn ok_deletes_the_folder() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 1);

    rig.tap(200, Button::Ok);
    let requests = rig.settle(210);

    assert_eq!(requests, [delete_request(2)]);
    assert_eq!(listed(&rig), [1, 4]);
    assert!(
        rig.storage
            .files()
            .keys()
            .all(|path| !path.starts_with("projects/2/"))
    );
    // Project 4's row took the place of Project 2's.
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
}

#[test]
fn a_refused_delete_still_takes_the_row() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 1);
    rig.tap(200, Button::Ok);
    rig.step(210);

    assert_eq!(rig.fail(210), delete_request(2));
    rig.step(211);

    assert_eq!(listed(&rig), [1, 4]);
    assert!(rig.storage.files().contains_key("projects/2/project"));
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
}

#[test]
fn the_open_project_is_not_deleted() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);

    pick_delete(&mut rig, 10, 0);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.control.take_request(), None);
    assert_eq!(listed(&rig), [1, 2, 4]);
}

#[test]
fn deleting_the_highest_keeps_its_number() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 2);
    rig.tap(200, Button::Ok);
    rig.settle(210);
    assert_eq!(listed(&rig), [1, 2]);
    // The cursor, on the deleted last row, goes to the new last row.
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
    let files: Vec<_> = rig
        .storage
        .files()
        .iter()
        .map(|(path, bytes)| (path.as_str(), bytes.clone()))
        .collect();
    assert!(
        files
            .iter()
            .all(|(path, _)| !path.starts_with("projects/4/"))
    );

    let restarted_queue = Queue::new();
    let mut restarted = Rig::with_files(&restarted_queue, &files);
    restarted.open();

    assert_eq!(listed(&restarted), [1, 2]);
    assert_eq!(restarted.control.settings.next_project, 5);
}

#[test]
fn nothing_happens_while_a_delete_runs() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 1);
    rig.tap(200, Button::Ok);
    rig.step(210);

    pick_delete(&mut rig, 300, 2);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.settle(500), [delete_request(2)]);
    assert_eq!(listed(&rig), [1, 4]);
}

#[test]
fn the_cursor_stays_on_the_deleted_row_when_it_moved_meanwhile() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    assert!(rig.control.projects.add(5));
    pick_delete(&mut rig, 10, 1);
    rig.tap(200, Button::Ok);
    rig.step(210);

    // The Delete is not taken yet, and the cursor goes down from Project 2's row to Project 4's.
    rig.tap(220, Button::Down);
    rig.settle(300);

    assert_eq!(listed(&rig), [1, 4, 5]);
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
}

#[test]
fn the_cursor_stays_on_the_project_whose_menu_is_open_when_a_delete_ends() {
    // Down twice to Project 5's row, or not at all: the menu of Project 2, which goes.
    for (downs, number, item) in [(2, 5, 3), (0, 2, 2)] {
        let queue = Queue::new();
        let mut rig = three_projects(&queue);
        assert!(rig.control.projects.add(5));
        pick_delete(&mut rig, 10, 1);
        rig.tap(200, Button::Ok);
        rig.step(210);

        // The Delete is not taken yet.
        let at = taps(&mut rig, 220, Button::Down, false, downs);
        rig.tap(at, Button::Ok);
        rig.settle(300);

        assert_eq!(listed(&rig), [1, 4, 5]);
        assert_eq!(
            rig.control.view.context_menu,
            Some(ContextMenu::Project(number))
        );
        assert_eq!(rig.control.view.projects, Cursor { item, scroll: 0 });
    }
}

#[test]
fn a_save_that_falls_due_does_not_replace_the_delete() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 1);
    rig.tap(200, Button::Ok);

    // The view's save falls due 10 s after the first change, before the Delete is taken.
    rig.step(1_000_000);

    assert_eq!(
        rig.control.take_request().map(|(_, request)| request),
        Some(delete_request(2))
    );
}

#[test]
fn nothing_happens_without_a_project_number() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    rig.control.project_number = 0;

    pick_delete(&mut rig, 10, 1);

    assert_eq!(rig.control.view.question, None);
}

/// Project 1: a synth on T1's pad 1 with a note in pattern 1, T2 muted and the delay in T1's slot 1
/// at another time, at 100 BPM in 3/4.
fn project_1(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    let project = &mut rig.control.project;
    project.tracks[1].set(MUTE.id, 1);
    project.tracks[0].slots[0].set(DELAY_TIME.id, 1_920);
    project.tempo = 10_000;
    project.signature = Signature { beats: 3, unit: 4 };
    rig
}

/// Project 2: a synth of its own with a lower cutoff on T1's pad 1, two notes in pattern 2 and
/// nothing in T1's slot 1, left on ROLL with pattern 2 and T3 current.
fn project_2(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let synth = rig.synth_on(0);
    rig.control
        .project
        .pool
        .get_mut(synth)
        .unwrap()
        .set(CUTOFF.id, 5_000);
    put(
        &mut rig,
        1,
        0,
        &[entered(4, synth, 62), entered(8, synth, 64)],
    );
    let project = &mut rig.control.project;
    project.tracks[0].slots[0] = Slot::new(Effect::Empty);
    (project.pattern, project.track) = (1, 2);
    rig.control.view.screen = Screen::Roll;
    rig
}

/// The files of `project_1` and `project_2` as projects 1 and 2, with settings naming 1 last and
/// 5 next.
fn two_projects_files() -> Vec<(String, Vec<u8>)> {
    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let mut files = saved(&project_1(&queue_1), 1);
    files.extend(saved(&project_2(&queue_2), 2));
    files.push(settings_at("settings", 1, 5));
    files
}

/// A rig on `files` with its project open, the opening's messages taken and its versions heard.
fn opened_on<'a>(queue: &'a Queue<Message, MESSAGE_QUEUE>, files: &[(String, Vec<u8>)]) -> Rig<'a> {
    let mut rig = holding(queue, files);
    rig.open();
    rig.sent();
    report(&mut rig, 0);
    rig
}

/// A rig with project 1 open, whose storage holds project 2 too (`two_projects_files`).
pub(super) fn two_projects(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    opened_on(queue, &two_projects_files())
}

/// Shows PROJECT, taps `moves` from the open project's row and picks Open in that row's menu, which
/// opens on it, from `sample` to 100 samples later.
pub(super) fn pick_open(rig: &mut Rig<'_>, sample: u64, moves: &[Button]) {
    rig.menus_on_first_lines();
    rig.menu(sample, 6);
    for (at, &button) in (1..).zip(moves.iter().chain(&[Button::Ok, Button::Ok])) {
        rig.tap(sample + 10 * at, button);
    }
    rig.step(sample + 100);
}

/// The notes of T1 of the pattern in `slot`.
fn t1_of(rig: &Rig<'_>, slot: usize) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[slot].tracks[0])
}

/// Each sound of the pool with its values.
fn sounds(rig: &Rig<'_>) -> Vec<(SoundNumber, Vec<i32>)> {
    rig.control
        .project
        .pool
        .sounds()
        .iter()
        .map(|sound| (sound.number, sound.values.to_vec()))
        .collect()
}

#[test]
fn open_shows_the_other_project_on_project() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);

    pick_open(&mut rig, 1_000, &[Button::Down]);
    rig.finish(2_000);

    let source_queue = Queue::new();
    let source = project_2(&source_queue);
    let project = &rig.control.project;
    assert_eq!(rig.control.project_number, 2);
    assert_eq!(sounds(&rig), sounds(&source));
    assert_eq!(t1_of(&rig, 1), t1_of(&source, 1));
    assert_eq!(project.tempo, 12_000);
    assert_eq!((project.pattern, project.track), (1, 2));
    assert_eq!(rig.control.view.screen, Screen::Project);
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
    // Once the floppy of the save that follows is gone.
    rig.step(100_000);
    let pieces = |pieces: &[&'static str], colors: &[Color]| -> Vec<Piece<'static>> {
        pieces
            .iter()
            .zip(colors)
            .map(|(&text, &color)| Piece { text, color })
            .collect()
    };
    let mut expected = crate::screen::Screen::new();
    draw_header(
        &mut expected,
        &pieces(&["Project", "T3", "1", "Pads"], &[ACCENT, TEXT, DIM, DIM]),
        &pieces(&["P2", "1/1", "120.0"], &[TEXT; 3]),
        None,
        false,
        false,
        "",
    );
    let rows = [
        row("New", None),
        row("Project 1", None),
        row("Project 2", Some("open")),
    ];
    draw_rows(&mut expected, 17, 16, &rows, 0, Some(2), 0);
    draw_strip(&mut expected, &[None; 4]);
    assert!(shows(&rig.control, &expected));
    assert_eq!(rig.control.settings.last_project, 2);
    let stored = read_settings(&rig.storage.files()["settings"]).unwrap();
    assert_eq!(stored.last_project, 2);
}

#[test]
fn open_saves_the_project_left_first() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    let settings = rig.storage.files()["settings"].clone();
    // T1's level on MIX.
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);

    pick_open(&mut rig, 1_100, &[Button::Down]);
    let requests = rig.finish(2_000);

    let read = requests
        .iter()
        .position(|request| {
            matches!(request, Request::Read { file, .. } if file.as_str().starts_with("projects/2/"))
        })
        .unwrap();
    // The settings, which still name project 1, are as they were.
    assert_eq!(
        names(&requests[..read]),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
            "Begin projects/1/view",
            "Append",
            "Commit",
        ]
    );
    // A start on project 1 shows PROJECT, as its view file says.
    let mut files: Vec<_> = rig
        .storage
        .files()
        .iter()
        .filter(|(path, _)| *path != "settings")
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    files.push((String::from("settings"), settings));
    let queue = Queue::new();
    let restarted = opened_on(&queue, &files);
    assert_eq!(restarted.control.project_number, 1);
    assert_eq!(restarted.control.view.screen, Screen::Project);
}

#[test]
fn a_failed_save_keeps_you_where_you_were() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);
    pick_open(&mut rig, 1_100, &[Button::Down]);
    while rig.control.request != Some(Request::Commit) {
        rig.serve(2_000);
        rig.step(2_001);
    }

    let (number, _) = rig.control.take_request().unwrap();
    let full = Reply {
        number,
        status: Status::Full,
        value: 0,
    };
    assert_eq!(rig.control.queue_reply(2_000, full), Ok(()));
    // The reply that ends the switch redraws at once.
    assert!(rig.step(2_001));
    assert!(rig.control.switch.is_none());
    assert!(!shows(
        &rig.control,
        &drawn(&[], Some(("Opening Project 2", ACCENT)), |_| {}, &[None; 4])
    ));
    rig.finish(2_000);

    assert_eq!(said(&rig), Some(("Storage full. Not saved", RECORD)));
    assert_eq!(rig.control.project_number, 1);
    assert_eq!(rig.control.project.pool.sounds().len(), 1);
    assert_eq!(rig.control.view.screen, Screen::Project);
    // The inputs are taken again, the first press of OK too.
    rig.tap(3_000, Button::Ok);
    rig.step(3_010);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Project(2)));
}

#[test]
fn open_stops_and_disarms() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.tap(1_000, Button::Rec);
    rig.tap(1_010, Button::Play);
    rig.step(1_020);
    assert_eq!(rig.control.rec, Rec::On);
    rig.sent();

    pick_open(&mut rig, 2_000, &[Button::Down]);

    assert!(
        rig.sent()
            .iter()
            .any(|message| message.kind == MessageKind::Stop)
    );
    assert_eq!(rig.control.rec, Rec::Off);
    assert_eq!(rig.control.player.run(), None);
    rig.finish(3_000);
    assert_eq!(rig.control.project_number, 2);
}

#[test]
fn a_switch_in_the_count_in_with_a_step_held() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    let synth = rig.track().selected_sound.unwrap();
    // Two notes tapped in on T1: the second action lets go of the first one's undo, whose blocks
    // wait for a report that does not come, so the paste of T1, copied, onto T2 waits.
    rig.tap(1_000, Button::Step(4));
    rig.tap(1_050, Button::Step(5));
    rig.press(1_100, Button::Copy);
    rig.tap(1_110, Button::T1);
    rig.let_go(1_120, Button::Copy);
    rig.tap(1_200, Button::T2);
    shift_copy(&mut rig, 1_300);
    assert!(rig.control.paste.is_some());
    // Armed, PLAY counts in a bar, to 96,400, and a hit on T1 just before its end waits to go in.
    rig.tap(9_000, Button::Rec);
    rig.tap(10_000, Button::Play);
    rig.tap(10_100, Button::T1);
    rig.hit(95_400, 0, 100);
    rig.menu(95_500, 6);
    rig.press(95_510, Button::Step(2));
    rig.tap(95_520, Button::Down);
    rig.tap(95_530, Button::Ok);
    rig.tap(95_540, Button::Ok);
    rig.let_go(95_550, Button::Step(2));
    rig.release(95_560, 0);
    report(&mut rig, 1_400);
    rig.step(95_535);
    // As OK on Open comes the paste ran, PLAY counts in and step 3 is held.
    assert!(rig.control.paste.is_none() && rig.control.player.counting_in(95_535));
    assert_eq!(
        rig.control
            .held_steps()
            .map(|(step, _)| step)
            .collect::<Vec<_>>(),
        [2]
    );

    rig.finish(96_000);

    let source_queue = Queue::new();
    let source = project_2(&source_queue);
    assert_eq!(rig.control.project_number, 2);
    assert_eq!(t1_of(&rig, 1), t1_of(&source, 1));
    assert!(
        rig.control
            .project
            .patterns
            .iter()
            .all(|pattern| pattern.tracks[1] == Tree(None))
    );
    assert_eq!(rig.control.held_steps().next(), None);
    assert_eq!(rig.control.notes.held_pads().next(), None);
    // Project 1's file holds the whole paste, which ran before OK, and no take.
    let mut saved = Vec::new();
    crate::store::file::PatternReader::new()
        .take(
            &rig.storage.files()["projects/1/pattern-1"],
            |track, note, _| saved.push((track, note)),
        )
        .unwrap();
    assert_eq!(
        saved,
        [
            (0, entered(0, synth, 60)),
            (0, entered(4, synth, 60)),
            (0, entered(5, synth, 60)),
            (1, entered(0, synth, 60)),
            (1, entered(4, synth, 60)),
            (1, entered(5, synth, 60))
        ]
    );
}

#[test]
fn inputs_wait_for_the_switch() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    // A change, so that the switch's save writes project 1's file, at its `Begin`'s reply.
    rig.menu(500, 4);
    rig.turn(510, 0, -1);
    pick_open(&mut rig, 1_000, &[Button::Down]);

    rig.turn(1_200, 0, 3);
    rig.press(1_210, Button::Shift);
    rig.tap(1_211, Button::T2);
    rig.let_go(1_213, Button::Shift);
    rig.turn(1_220, VOLUME, 2);
    rig.step(1_300);

    assert!(rig.control.switch.is_some());
    assert!(shows(
        &rig.control,
        &drawn(&[], Some(("Opening Project 2", ACCENT)), |_| {}, &[None; 4])
    ));
    rig.finish(2_000);
    assert_eq!(rig.control.project_number, 2);
    assert!(!rig.control.project.tracks[1].muted());
    assert_eq!(
        rig.control.settings.get(OUTPUT_VOLUME.id),
        OUTPUT_VOLUME.default + 2 * 512
    );
    // Project 1 was saved as it was at OK, T2 muted.
    pick_open(&mut rig, 3_000, &[Button::Up]);
    rig.finish(4_000);
    assert_eq!(rig.control.project_number, 1);
    assert!(rig.control.project.tracks[1].muted());
}

/// What the sending sends of `project` once its sounds are sent (S11): every track's level, mute,
/// grid, swing, chord, shape, repeat, mode, range and length, every slot's effect, the master
/// level, the tempo, the key, the scale and the meter, the last five as a new project has them: 120
/// BPM in C Chromatic and in 4/4 with 1 bar.
fn every_value_of(project: &Project) -> Vec<MessageKind> {
    let mut sent = Vec::new();
    for track in 0..4 {
        sent.extend([
            set(Target::Track(track), TRACK_LEVEL.id, TRACK_LEVEL.default),
            set(Target::Track(track), MUTE.id, 0),
            set(Target::Track(track), GRID.id, GRID.default),
            set(Target::Track(track), SWING.id, SWING.default),
            set(Target::Track(track), CHORD.id, CHORD.default),
            set(Target::Track(track), OWN_SHAPE.id, OWN_SHAPE.default),
            set(Target::Track(track), REPEAT.id, REPEAT.default),
            set(Target::Track(track), ARP_MODE.id, ARP_MODE.default),
            set(Target::Track(track), RANGE.id, RANGE.default),
            set(
                Target::Track(track),
                REPEAT_LENGTH.id,
                REPEAT_LENGTH.default,
            ),
        ]);
        for slot in 0..6 {
            sent.push(MessageKind::SlotEffect {
                track,
                slot,
                effect: project.tracks[usize::from(track)].slots[usize::from(slot)].effect,
            });
        }
    }
    sent.extend([
        set(Target::Project, MASTER_LEVEL.id, MASTER_LEVEL.default),
        set(Target::Project, TEMPO.id, 12_000),
        set(Target::Project, KEY.id, KEY.default),
        set(Target::Project, SCALE.id, SCALE.default),
        MessageKind::Meter {
            meter: Meter {
                tick: 0,
                bar: 0,
                bars: 1,
                signature: FOUR_FOUR,
            },
        },
    ]);
    sent
}

#[test]
fn the_audio_part_hears_only_the_new_project() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    let source_queue = Queue::new();
    let source = project_2(&source_queue);
    let synth = source.control.project.tracks[0].selected_sound.unwrap();

    pick_open(&mut rig, 1_000, &[Button::Down]);
    rig.finish(2_000);

    let sent = rig.sent();
    let mut expected = std::vec![
        MessageKind::Silence,
        MessageKind::ClearSounds,
        MessageKind::NewSound { sound: synth },
        set(Target::Sound(synth), CUTOFF.id, 5_000),
    ];
    expected.extend(every_value_of(&source.control.project));
    assert_eq!(
        sent.iter().map(|message| message.kind).collect::<Vec<_>>(),
        expected
    );
    assert_eq!(
        expected[14],
        MessageKind::SlotEffect {
            track: 0,
            slot: 0,
            effect: Effect::Empty
        }
    );
    // An empty version of T1's tree before them, and pattern 2's tree after them.
    let versions = versions(&mut rig);
    assert_eq!(
        versions
            .iter()
            .map(|version| (version.track, version.tree))
            .collect::<Vec<_>>(),
        [
            (0, Tree(None)),
            (0, rig.control.project.patterns[1].tracks[0])
        ]
    );
    assert!(versions[0].number < sent[1].number);
    assert!(versions[1].number > sent[sent.len() - 1].number);
}

#[test]
fn the_old_project_lets_go() {
    // Project 2 without its view file, so that nothing names its current pattern.
    let mut files = two_projects_files();
    files.retain(|(path, _)| path != "projects/2/view");
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);
    rig.tap(1_000, Button::Step(4));
    rig.tap(1_100, Button::Copy);
    // Pattern 2 plays.
    rig.press(1_200, Button::Shift);
    rig.tap(1_210, Button::Step(1));
    rig.let_go(1_220, Button::Shift);
    rig.step(1_300);
    assert!(rig.control.kept.is_some() && rig.control.clip.is_some());
    assert_eq!(rig.control.playing, 1);

    pick_open(&mut rig, 2_000, &[Button::Down]);
    rig.finish(3_000);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 0));
    shift_cancel(&mut rig, 4_000);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
    shift_copy(&mut rig, 5_000);
    assert_eq!(said(&rig), Some(("Nothing to paste", ACCENT)));
    let queue_2 = Queue::new();
    let mut files = saved(&project_2(&queue_2), 2);
    files.push(settings_at("settings", 2, 3));
    let queue = Queue::new();
    let alone = opened_on(&queue, &files);
    assert!(ready(&alone) < NOTE_BLOCKS);
    assert_eq!(ready(&rig), ready(&alone));
}

#[test]
fn no_other_save_starts_while_a_switch_runs() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    let stored = rig.storage.files().clone();
    pick_open(&mut rig, 1_000, &[Button::Down]);
    while !rig.control.switch.is_some_and(|switch| switch.closed) {
        if rig.control.request.is_some() {
            rig.serve(1_100);
        }
        rig.step(1_101);
    }

    // The opening waits for the report of T1's empty version. A change meanwhile, as a relink of a
    // file the import lists makes, saves nothing of the project left, whose trees are let go of.
    rig.control.unsaved = Some((1_101, 1_101));
    rig.step(1_102);

    assert_eq!(rig.control.request, None);
    rig.finish(2_000);
    assert_eq!(
        rig.storage.files()["projects/1/pattern-1"],
        stored["projects/1/pattern-1"]
    );
}

#[test]
fn a_project_that_cant_open_leaves_you_where_you_were() {
    let mut files = two_projects_files();
    files.push((String::from("projects/3/project"), std::vec![1, 2, 3]));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);

    pick_open(&mut rig, 1_000, &[Button::Down, Button::Down]);
    rig.finish(2_000);

    let source_queue = Queue::new();
    let source = project_1(&source_queue);
    assert_eq!(rig.control.project_number, 1);
    assert_eq!(sounds(&rig), sounds(&source));
    assert_eq!(t1_of(&rig, 0), t1_of(&source, 0));
    assert_eq!(rig.control.view.screen, Screen::Project);
    assert_eq!(rig.control.view.projects, Cursor { item: 3, scroll: 0 });
    assert_eq!(said(&rig), Some(("Project 3 can't be opened", RECORD)));
    let in_3: Vec<_> = rig
        .storage
        .files()
        .iter()
        .filter(|(path, _)| path.starts_with("projects/3/"))
        .collect();
    assert_eq!(
        in_3,
        [(&String::from("projects/3/project"), &std::vec![1, 2, 3])]
    );
}

#[test]
fn a_switch_that_can_open_neither_project_opens_a_fresh_one() {
    let mut files = two_projects_files();
    files.push((String::from("projects/3/project"), std::vec![1, 2, 3]));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);
    // Project 1's file goes bad after the opening read it, and its save leaves the file alone.
    rig.storage.put("projects/1/project", std::vec![1, 2, 3]);

    pick_open(&mut rig, 1_000, &[Button::Down, Button::Down]);
    rig.finish(2_000);

    // A fresh factory project, sent whole, as the audio part holds project 1's values.
    assert_eq!(rig.control.project_number, 5);
    assert_eq!(said(&rig), Some(("Project 1 can't be opened", RECORD)));
    let sent: Vec<_> = rig.sent().into_iter().map(|message| message.kind).collect();
    assert_eq!(sent[1], MessageKind::ClearSounds);
    let new_sounds = sent
        .iter()
        .filter(|kind| matches!(kind, MessageKind::NewSound { .. }))
        .count();
    assert_eq!(new_sounds, 13);
    assert!(sent.contains(&set(Target::Project, TEMPO.id, 12_000)));

    // So does a request of the switch's opening that fails, under no number.
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    pick_open(&mut rig, 1_000, &[Button::Down]);
    while !matches!(&rig.control.request, Some(Request::Read { file, .. }) if file.as_str() == "projects/2/project")
    {
        if rig.control.request.is_some() {
            rig.serve(2_000);
        }
        report(&mut rig, 2_000);
        rig.step(2_001);
    }
    rig.fail(2_000);
    rig.finish(2_000);

    assert_eq!(rig.control.project_number, 0);
    assert_eq!(
        said(&rig),
        Some(("Storage can't be read. Not saved", RECORD))
    );
    let sent: Vec<_> = rig.sent().into_iter().map(|message| message.kind).collect();
    assert_eq!(sent[1], MessageKind::ClearSounds);
    assert!(sent.contains(&set(Target::Project, TEMPO.id, 12_000)));
}

#[test]
fn open_does_nothing_on_the_open_or_an_old_project() {
    let mut old = [0; HEADER];
    write_header(&mut old, 0);
    old[4] = 3;
    let mut files = two_projects_files();
    files.push((String::from("projects/4/project"), old.to_vec()));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);

    // Project 1, the open one, then Project 4, OLD.
    pick_open(&mut rig, 1_000, &[]);
    pick_open(&mut rig, 2_000, &[Button::Down, Button::Down]);
    // A menu left open on a project deleted meanwhile.
    rig.menu(3_000, 6);
    rig.tap(3_010, Button::Down);
    rig.tap(3_020, Button::Ok);
    rig.step(3_030);
    rig.control.projects.remove(2);
    rig.tap(3_040, Button::Ok);
    rig.step(3_050);

    assert!(rig.control.switch.is_none());
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.control.project_number, 1);
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.control.take_request(), None);
}

/// A project with a synth on T1's pad 1 and notes of `velocity` on T1 of pattern 1, four pitches on
/// each tick of its bar, until they take 90% of the note memory. Each has a pressure curve, which
/// takes a block of its own, and they go in in key order, as the opening reads them, so that they
/// take as many blocks once read.
#[allow(unsafe_code)]
fn full(queue: &Queue<Message, MESSAGE_QUEUE>, velocity: u8) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let synth = rig.synth_on(0);
    for i in 0.. {
        if ready(&rig) <= NOTE_BLOCKS / 10 {
            break;
        }
        // SAFETY: the store lives while no step runs.
        let curve = Curve::start(&mut unsafe { rig.notes.store() }, 60, 90).unwrap();
        let note = Note {
            place: i / 4,
            pitch: (i % 4) as u8,
            velocity,
            curve: Some(curve.block()),
            ..entered(0, synth, 60)
        };
        put_each(&mut rig, 0, [note]);
    }
    rig
}

/// Serves the switch's requests at `sample` without a report, until it waits for the report of an
/// empty version, then hears every report and finishes the switch.
fn finish_reported_late(rig: &mut Rig<'_>, sample: u64) {
    while rig.control.request.is_some() {
        rig.serve(sample);
        rig.step(sample + 1);
    }
    assert!(rig.control.switch.is_some());
    report(rig, sample);
    rig.finish(sample);
}

#[test]
fn two_full_projects_switch() {
    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let sources = [full(&queue_1, 100), full(&queue_2, 50)];
    let mut files = saved(&sources[0], 1);
    files.extend(saved(&sources[1], 2));
    files.push(settings_at("settings", 1, 3));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);

    pick_open(&mut rig, 1_000, &[Button::Down]);
    finish_reported_late(&mut rig, 2_000);

    // Each curve is in a block of its own, numbered as it came.
    let plain = |rig: &Rig<'_>| -> Vec<Note> {
        t1_of(rig, 0)
            .into_iter()
            .map(|note| {
                assert!(note.curve.is_some());
                Note {
                    curve: None,
                    ..note
                }
            })
            .collect()
    };
    assert_eq!(rig.control.project_number, 2);
    assert_eq!(plain(&rig), plain(&sources[1]));
    pick_open(&mut rig, 3_000, &[Button::Up]);
    finish_reported_late(&mut rig, 4_000);
    assert_eq!(rig.control.project_number, 1);
    assert_eq!(plain(&rig), plain(&sources[0]));
}

#[test]
fn a_switch_cut_after_each_request_opens_a_good_project() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);
    pick_open(&mut rig, 1_100, &[Button::Down]);
    let mut cuts = std::vec![rig.storage.files().clone()];
    for _ in 0..10_000 {
        if rig.control.switch.is_none() && rig.control.request.is_none() {
            break;
        }
        if rig.control.request.is_some() {
            rig.serve(2_000);
            cuts.push(rig.storage.files().clone());
        }
        report(&mut rig, 2_000);
        rig.step(2_001);
    }
    assert!(rig.control.switch.is_none() && cuts.len() > 10);

    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let sources = [project_1(&queue_1), project_2(&queue_2)];
    for (cut, files) in cuts.iter().enumerate() {
        let files: Vec<_> = files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.clone()))
            .collect();
        let queue = Queue::new();
        let mut opened = Rig::unseeded(&queue, &files);
        opened.open();

        let number = opened.control.project_number;
        assert!(matches!(number, 1 | 2), "{cut}: {number}");
        // Project 1's notes are in pattern 1 and project 2's in pattern 2.
        let (source, slot) = (&sources[number as usize - 1], number as usize - 1);
        assert_eq!(t1_of(&opened, slot), t1_of(source, slot), "{cut}");
        assert_eq!(sounds(&opened).len(), 1, "{cut}");
        assert_eq!(sounds(&opened)[0].0, sounds(source)[0].0, "{cut}");
        assert!(
            matches!(
                said(&opened),
                None | Some((
                    "Restored from last save" | "Settings restored from last save",
                    RECORD
                ))
            ),
            "{cut}: {:?}",
            said(&opened)
        );
    }
}

/// Finishes the switch to project 2 at `sample`, and the import of a dropped kick.wav after it.
fn imports_after_the_switch(rig: &mut Rig<'_>, sample: u64) {
    let requests = rig.finish(sample);

    assert_eq!(rig.control.project_number, 2);
    let at = |wanted: &dyn Fn(&Request) -> bool| requests.iter().position(wanted).unwrap();
    assert!(
        at(&|request| matches!(request, Request::Delete { path } if path.as_str() == "tmp/1"))
            > at(&|request| {
                matches!(request, Request::Read { file, .. } if file.as_str() == "projects/2/project")
            })
    );
    assert!(rig.control.library.find("samples/kick.wav").is_some());
    assert!(rig.storage.files().contains_key("samples/kick.wav"));
}

#[test]
fn a_file_importing_when_open_comes_imports_after_the_switch() {
    let kick = wav::sine(440.0, 0.01, 48_000, Encoding::Int16, 1);
    // Writing its file as OK comes, which the switch's save waits for.
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.drop_files(500, &[("tmp/1/kick.wav", kick.clone())]);
    rig.step(501);
    while !matches!(rig.serve(600), Request::Begin { .. }) {
        rig.step(601);
    }
    pick_open(&mut rig, 1_000, &[Button::Down]);
    imports_after_the_switch(&mut rig, 2_000);

    // Its request waiting as OK comes, with nothing for the save to write, as PROJECT shows in the
    // saved view: the opening's first request waits for that request's reply.
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.menu(500, 6);
    rig.settle(500_000);
    rig.drop_files(600_000, &[("tmp/1/kick.wav", kick)]);
    rig.step(600_001);
    pick_open(&mut rig, 600_100, &[Button::Down]);
    assert!(rig.control.save.is_none() && !rig.control.save_now);
    assert!(matches!(rig.control.request, Some(Request::List { .. })));
    imports_after_the_switch(&mut rig, 700_000);
}

/// The files of `two_projects_files`, but project 2 has kick.wav as its second sound; kick.wav is one.
fn kick_files() -> Vec<(String, Vec<u8>)> {
    let kick = converted_with(4_800, 1, 48, None);
    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let mut source = Rig::with_files(&queue_2, &[("samples/kick.wav", kick.clone())]);
    source.open();
    source.synth_on(0);
    sample_on(&mut source, 1, FileId(0));
    let mut files = saved(&project_1(&queue_1), 1);
    files.extend(saved(&source, 2));
    files.push(settings_at("settings", 1, 5));
    files.push((String::from("samples/kick.wav"), kick));
    files
}

#[test]
fn a_relink_waits_until_the_opened_project_is_sent() {
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &kick_files());
    // Replacing kick.wav, which project 2's sound 2 plays, waits for the audio part to let go of it.
    rig.drop_files(
        500,
        &[(
            "tmp/1/kick.wav",
            wav::sine(440.0, 0.01, 48_000, Encoding::Int16, 1),
        )],
    );
    rig.settle(600);
    let forget = rig.sent().pop().unwrap();
    assert!(matches!(forget.kind, MessageKind::ForgetSample { .. }));
    let mut held: Vec<_> = sounds(&rig).iter().map(|&(number, _)| number).collect();

    pick_open(&mut rig, 1_000, &[Button::Down]);
    while !matches!(rig.control.opening, Some(Opening::View)) {
        if rig.control.request.is_some() {
            rig.serve(1_100);
        }
        report(&mut rig, 1_100);
        rig.step(1_101);
    }
    // The import lists the new file, and the sounds of the old one take it, in the opened project.
    rig.applied(forget.number, 1_100);
    rig.step(1_101);
    rig.finish(2_000);

    let sent = rig.sent();
    for message in &sent {
        match message.kind {
            MessageKind::ClearSounds => held.clear(),
            MessageKind::NewSound { sound } => held.push(sound),
            MessageKind::SoundEngine { sound, .. }
            | MessageKind::SetParam {
                target: Target::Sound(sound),
                ..
            } => assert!(
                held.contains(&sound),
                "{:?} names a sound not held",
                message.kind
            ),
            _ => {}
        }
    }
    let new = rig.control.library.find("samples/kick.wav").unwrap();
    let kick = rig.control.project.pool.sounds()[1].number;
    assert_eq!(
        rig.control.project.pool.get(kick).unwrap().engine,
        Engine::Sample(Sample::File(new))
    );
    let file = rig.control.library.file(new);
    assert_eq!(
        sent.iter().rev().find_map(|message| match message.kind {
            MessageKind::SoundEngine { sound, engine } if sound == kick => Some(engine),
            _ => None,
        }),
        Some(NoteEngine::Sample(Some(SampleFile {
            file: new,
            frames: file.frames,
            stereo: false
        })))
    );
    assert_eq!(rig.control.relinking, None);
}

#[test]
fn a_held_minus_does_nothing_while_a_project_opens() {
    // Project 2 left on MIX, where - lowers T1's level.
    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let mut source = project_2(&queue_2);
    source.control.view.screen = Screen::Mix;
    let mut files = saved(&project_1(&queue_1), 1);
    files.extend(saved(&source, 2));
    files.push(settings_at("settings", 1, 5));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);
    rig.menu(1_000, 6);
    rig.tap(1_010, Button::Down);
    rig.tap(1_020, Button::Ok);
    // - held on Open, whose highlight it cannot move, from before OK until long after the switch.
    rig.press(1_030, Button::Minus);
    rig.tap(1_040, Button::Ok);
    rig.let_go(1_000_000, Button::Minus);
    rig.step(1_100);
    assert!(rig.control.switch.is_some());

    // Each request is served 3,000 samples after the one before, so - would repeat throughout.
    let mut sample = 2_000;
    while rig.control.switch.is_some() {
        if rig.control.request.is_some() {
            rig.serve(sample);
        }
        report(&mut rig, sample);
        sample += 3_000;
        rig.step(sample);
    }

    assert_eq!(rig.control.project_number, 2);
    assert_eq!(rig.control.view.screen, Screen::Project);
    assert_eq!(
        rig.control.project.tracks[0].value(TRACK_LEVEL.id),
        TRACK_LEVEL.default
    );
    let levels = rig
        .sent()
        .into_iter()
        .filter(|message| {
            matches!(message.kind, MessageKind::SetParam { id, .. } if id == TRACK_LEVEL.id)
        })
        .count();
    // The sending's own, one for each track.
    assert_eq!(levels, 4);
}

/// What NEW makes the audio part hear: the stop, a new project's sounds, none and every value.
fn sent_by_new() -> Vec<MessageKind> {
    let mut sent = std::vec![MessageKind::Silence, MessageKind::ClearSounds];
    sent.extend(every_value_of(&const { Project::new() }));
    sent
}

/// Shows PROJECT, moves up from the open project's row, the first, to New and presses OK there,
/// from `sample` to 100 samples later.
fn pick_new(rig: &mut Rig<'_>, sample: u64) {
    rig.menu(sample, 6);
    rig.tap(sample + 10, Button::Up);
    rig.tap(sample + 20, Button::Ok);
    rig.step(sample + 100);
}

#[test]
fn new_opens_an_empty_project_on_step() {
    let mut files = two_projects_files();
    files.retain(|(path, _)| !path.starts_with("projects/2/"));
    files.push((String::from("projects/4/project"), std::vec![1, 2, 3]));
    let queue = Queue::new();
    let mut rig = opened_on(&queue, &files);

    pick_new(&mut rig, 1_000);
    rig.finish(2_000);

    let project = &rig.control.project;
    assert_eq!(rig.control.project_number, 5);
    assert!(project.pool.sounds().is_empty());
    assert_eq!((project.signature, project.tempo), (FOUR_FOUR, 12_000));
    assert_eq!(project.track, 0);
    assert_eq!(rig.control.view.screen, Screen::Step);
    assert_eq!(listed(&rig), [1, 4, 5]);
    let stored = rig.storage.files();
    assert!(stored.contains_key("projects/5/project"));
    let settings = read_settings(&stored["settings"]).unwrap();
    assert_eq!((settings.last_project, settings.next_project), (5, 6));
    assert_eq!(rig.control.settings.next_project, 6);
}

#[test]
fn new_saves_the_project_left_first() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    let settings = rig.storage.files()["settings"].clone();
    // T1's level on MIX.
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);
    rig.step(1_020);
    let level = rig.control.project.tracks[0].value(TRACK_LEVEL.id);
    assert_ne!(level, TRACK_LEVEL.default);

    pick_new(&mut rig, 1_100);
    let requests = rig.finish(2_000);

    let made = requests
        .iter()
        .position(|request| {
            matches!(request, Request::Begin { file } if file.as_str().starts_with("projects/5/"))
        })
        .unwrap();
    // The settings, which still name project 1, are as they were.
    assert_eq!(
        names(&requests[..made]),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
            "Begin projects/1/view",
            "Append",
            "Commit",
        ]
    );
    // A start on project 1 finds the level.
    let mut files: Vec<_> = rig
        .storage
        .files()
        .iter()
        .filter(|(path, _)| *path != "settings")
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    files.push((String::from("settings"), settings));
    let queue = Queue::new();
    let restarted = opened_on(&queue, &files);
    assert_eq!(restarted.control.project_number, 1);
    assert_eq!(
        restarted.control.project.tracks[0].value(TRACK_LEVEL.id),
        level
    );
}

#[test]
fn new_resets_the_audio_part() {
    // Project 1 has a synth, a muted T2, another delay time, 100 BPM and 3/4.
    let queue = Queue::new();
    let mut rig = two_projects(&queue);

    pick_new(&mut rig, 1_000);
    rig.finish(2_000);

    let sent: Vec<_> = rig.sent().into_iter().map(|message| message.kind).collect();
    assert_eq!(sent, sent_by_new());
    // Only T1's empty version of the project left, and no tree of the new one.
    let versions = versions(&mut rig);
    assert_eq!(
        versions
            .iter()
            .map(|version| (version.track, version.tree))
            .collect::<Vec<_>>(),
        [(0, Tree(None))]
    );
}

#[test]
fn with_999_projects_new_says_so() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    for number in 1..=999 {
        rig.control.projects.add(number);
    }
    assert_eq!(rig.control.projects.len(), 999);
    rig.sent();

    pick_new(&mut rig, 1_000);

    assert_eq!(said(&rig), Some(("999 projects at most", RECORD)));
    assert!(rig.control.switch.is_none());
    assert_eq!(rig.control.project_number, 1);
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.control.take_request(), None);
    assert_eq!(rig.control.projects.len(), 999);
}

#[test]
fn new_after_deleting_the_highest_skips_its_number() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 2);
    rig.tap(200, Button::Ok);
    rig.settle(210);
    assert_eq!(listed(&rig), [1, 2]);

    pick_new(&mut rig, 1_000);
    rig.finish(2_000);

    assert_eq!(rig.control.project_number, 5);
    assert_eq!(listed(&rig), [1, 2, 5]);
    assert!(rig.storage.files().contains_key("projects/5/project"));
}

#[test]
fn new_does_nothing_while_a_delete_runs() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    pick_delete(&mut rig, 10, 1);
    rig.tap(200, Button::Ok);
    rig.step(210);

    pick_new(&mut rig, 300);

    assert!(rig.control.switch.is_none());
    assert_eq!(rig.settle(500), [delete_request(2)]);
    assert_eq!(rig.control.project_number, 1);
}

#[test]
fn an_arrow_held_from_the_new_row_does_nothing_while_a_project_is_made() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    rig.menu(1_000, 6);
    rig.tap(1_010, Button::Up);
    // Right goes to the last row, and Left brings the cursor back to New for OK. Right stays held.
    rig.press(1_020, Button::Right);
    rig.tap(1_030, Button::Left);
    rig.tap(1_040, Button::Ok);
    rig.let_go(1_000_000, Button::Right);
    rig.step(1_100);
    assert!(rig.control.switch.is_some());

    // The opening waits for the report of T1's empty version after the close, with STEP showing,
    // so Right would repeat on STEP there.
    let mut sample = 2_000;
    while !rig.control.switch.is_some_and(|switch| switch.closed) {
        if rig.control.request.is_some() {
            rig.serve(sample);
        }
        sample += 3_000;
        rig.step(sample);
    }
    for _ in 0..10 {
        sample += 3_000;
        rig.step(sample);
    }
    rig.finish(sample);

    assert_eq!(rig.control.project_number, 5);
    assert_eq!(rig.control.view.screen, Screen::Step);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, place: 0 });
    let sent: Vec<_> = rig.sent().into_iter().map(|message| message.kind).collect();
    assert_eq!(sent, sent_by_new());
}

/// Project 2's files under `number`, as COPY finds them (S12): the files of patterns 1 and 3, a
/// damaged pattern 5, a view and the project file of `project_2` with a new project's as its
/// `.prev`.
fn project_2_files(number: u32) -> Vec<(String, Vec<u8>)> {
    let (queue_1, queue_2) = (Queue::new(), Queue::new());
    let project = |rig: &Rig<'_>| saved(rig, number).swap_remove(0).1;
    [
        ("pattern-1", std::vec![1; 1_000]),
        ("pattern-3", std::vec![3; 2_000]),
        ("pattern-5.damaged", std::vec![5; 10]),
        ("project", project(&project_2(&queue_1))),
        ("project.prev", project(&Rig::new(&queue_2))),
        ("view", std::vec![7; 30]),
    ]
    .map(|(name, bytes)| (format!("projects/{number}/{name}"), bytes))
    .to_vec()
}

/// A rig with project 1 open whose storage holds `files` too, with settings naming 5 next.
fn copying<'a>(
    queue: &'a Queue<Message, MESSAGE_QUEUE>,
    mut files: Vec<(String, Vec<u8>)>,
) -> Rig<'a> {
    files.push(settings_at("settings", 1, 5));
    opened_on(queue, &files)
}

#[test]
fn copy_writes_every_file_under_the_next_number() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));

    pick_copy(&mut rig, 1_000, 1);
    rig.finish(2_000);

    let stored = rig.storage.files();
    let copied: Vec<_> = stored
        .iter()
        .filter(|(path, _)| path.starts_with("projects/5/"))
        .map(|(path, bytes)| (path.clone(), bytes.clone()))
        .collect();
    assert_eq!(copied, project_2_files(5));
    assert_eq!(said(&rig), Some(("Copied to Project 5", ACCENT)));
    assert_eq!(listed(&rig), [1, 2, 5]);
    assert_eq!(rig.control.view.projects, Cursor { item: 2, scroll: 0 });
    assert_eq!(rig.control.settings.next_project, 6);
    assert_eq!(read_settings(&stored["settings"]).unwrap().next_project, 6);
}

#[test]
fn the_requests_of_a_copy() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));

    pick_copy(&mut rig, 1_000, 1);
    let requests = rig.finish(2_000);

    let list = |from| Request::List {
        folder: Path::of("projects/2"),
        from,
    };
    let mut expected = std::vec![list(0), Request::Free];
    for (entry, (path, bytes)) in (0..).zip(project_2_files(2)) {
        expected.extend([
            list(entry),
            Request::Begin {
                file: Path::of(&path.replace("/2/", "/5/")),
            },
            Request::Read {
                file: Path::of(&path),
                at: 0,
                length: budget::IO_BUFFER as u32,
            },
            Request::Append {
                from: Memory::Io,
                offset: 0,
                length: bytes.len() as u32,
            },
            Request::Commit,
        ]);
    }
    assert_eq!(requests[..expected.len()], expected);
}

#[test]
fn a_copied_project_names_its_number() {
    let mut files = project_2_files(2);
    // The first byte of the number in project.prev's `PROJ` chunk, which then fails its CRC.
    files[4].1[HEADER + CHUNK_HEAD] ^= 1;
    let prev = files[4].1.clone();
    let queue = Queue::new();
    let mut rig = copying(&queue, files);

    pick_copy(&mut rig, 1_000, 1);
    rig.finish(2_000);

    let stored = rig.storage.files();
    let mut number = None;
    let read = read_chunks(&stored["projects/5/project"], |tag, content| {
        if tag == *b"PROJ" {
            number = Some(u32::from_le_bytes(content[..4].try_into().unwrap()));
        }
        Ok(())
    });
    assert_eq!(read, Ok(()));
    assert_eq!(number, Some(5));
    assert_eq!(stored["projects/5/project.prev"], prev);
}

#[test]
fn a_big_pattern_file_is_copied_in_pages() {
    let mut files = project_2_files(2);
    // 251 is prime, so no page starts as another does.
    let big: Vec<u8> = (0..200_000).map(|at| (at % 251) as u8).collect();
    files[0].1 = big.clone();
    let queue = Queue::new();
    let mut rig = copying(&queue, files);

    pick_copy(&mut rig, 1_000, 1);
    let requests = rig.finish(2_000);

    assert_eq!(rig.storage.files()["projects/5/pattern-1"], big);
    let reads: Vec<u64> = requests
        .iter()
        .filter_map(|request| match request {
            Request::Read { file, at, .. } if file.as_str() == "projects/2/pattern-1" => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(reads, [0, 65_536, 131_072, 196_608]);
}

#[test]
fn copying_the_open_project_saves_it_first() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    // T1's level on MIX.
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);

    pick_copy(&mut rig, 1_100, 0);
    let requests = rig.finish(2_000);

    let free = requests
        .iter()
        .position(|request| *request == Request::Free)
        .unwrap();
    // The copy's `List` comes right before its `Free`.
    assert_eq!(
        names(&requests[..free - 1]),
        [
            "Begin projects/1/project",
            "Append",
            "Rename projects/1/project projects/1/project.prev",
            "Commit",
            "List projects/1",
            "Begin projects/1/view",
            "Append",
            "Commit",
        ]
    );
    assert_ne!(
        rig.control.project.tracks[0].value(TRACK_LEVEL.id),
        TRACK_LEVEL.default
    );
    assert_eq!(
        rig.storage.files()["projects/5/project"],
        saved(&rig, 5)[0].1
    );
}

#[test]
fn a_failed_save_ends_the_copy() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    rig.menu(1_000, 4);
    rig.turn(1_010, 0, -1);
    pick_copy(&mut rig, 1_100, 0);

    assert!(matches!(rig.fail(1_200), Request::Begin { .. }));
    let requests = rig.finish(1_200);

    assert_eq!(said(&rig), Some(("Not saved", RECORD)));
    assert_eq!(requests, []);
    assert_eq!(rig.control.settings.next_project, 5);
    assert_eq!(listed(&rig), [1, 2]);
}

#[test]
fn editing_during_a_copy_lands_after_it() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    pick_copy(&mut rig, 1_000, 0);
    while !matches!(&rig.control.request, Some(Request::Begin { file }) if file.as_str().starts_with("projects/5/"))
    {
        rig.serve(1_100);
        rig.step(1_101);
    }
    let unturned = saved(&rig, 5).swap_remove(0).1;

    // Playing, T1's level on MIX, whose save falls due 2 s later while the copy runs.
    rig.tap(1_150, Button::Play);
    rig.menu(1_200, 4);
    rig.turn(1_210, 0, -1);
    rig.step(200_000);
    let requests = rig.finish(200_000);

    assert!(rig.control.player.run().is_some());
    let last = requests
        .iter()
        .position(|request| {
            matches!(request, Request::Begin { file } if file.as_str() == "projects/5/view")
        })
        .unwrap()
        + 3;
    assert_eq!(requests[last], Request::Commit);
    assert!(
        names(&requests[..=last])
            .iter()
            .all(|name| !name.starts_with("Begin projects/1/") && name != "Begin settings")
    );
    assert_eq!(names(&requests[last + 1..])[0], "Begin projects/1/project");
    let stored = rig.storage.files();
    assert_eq!(stored["projects/5/project"], unturned);
    assert_ne!(saved(&rig, 5)[0].1, unturned);
    assert_eq!(stored["projects/1/project"], saved(&rig, 1)[0].1);
}

#[test]
fn storage_too_full_for_a_copy() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    let sizes: u64 = project_2_files(2)
        .iter()
        .map(|(_, bytes)| bytes.len() as u64)
        .sum();
    pick_copy(&mut rig, 1_000, 1);
    assert!(matches!(rig.serve(1_100), Request::List { .. }));
    rig.step(1_101);

    assert_eq!(
        rig.serve_claiming(1_100, sizes + 9_000_000 - 1),
        Request::Free
    );
    let requests = rig.finish(1_100);

    assert_eq!(said(&rig), Some(("Storage full. Not copied", RECORD)));
    assert!(
        names(&requests)
            .iter()
            .all(|name| !name.starts_with("Begin projects/5/"))
    );
    assert_eq!(listed(&rig), [1, 2]);
    assert_eq!(rig.control.settings.next_project, 6);
    let settings = read_settings(&rig.storage.files()["settings"]).unwrap();
    assert_eq!(settings.next_project, 6);
}

#[test]
fn a_failed_copy_deletes_its_folder() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    pick_copy(&mut rig, 1_000, 1);
    let mut appends = 0;
    loop {
        appends += usize::from(matches!(rig.control.request, Some(Request::Append { .. })));
        if appends == 2 {
            break;
        }
        rig.serve(1_100);
        rig.step(1_101);
    }
    assert!(rig.storage.files().contains_key("projects/5/pattern-1"));

    rig.fail(1_100);
    rig.step(1_101);

    assert_eq!(said(&rig), Some(("Not copied", RECORD)));
    let requests = rig.finish(1_100);
    assert_eq!(requests[0], delete_request(5));
    assert!(
        rig.storage
            .files()
            .keys()
            .all(|path| !path.starts_with("projects/5/"))
    );
    assert_eq!(listed(&rig), [1, 2]);
    pick_new(&mut rig, 2_000);
    rig.finish(3_000);
    assert_eq!(rig.control.project_number, 6);
}

#[test]
fn a_copy_cut_short_lists_without_opening() {
    let queue = Queue::new();
    let mut rig = copying(&queue, project_2_files(2));
    pick_copy(&mut rig, 1_000, 1);
    let (mut cuts, mut begun, mut after_pattern_3) = (Vec::new(), Path::new(), 0);
    while rig.control.copy.is_some() {
        let request = rig.serve(1_100);
        rig.step(1_101);
        let files: Vec<_> = rig
            .storage
            .files()
            .iter()
            .map(|(path, bytes)| (path.clone(), bytes.clone()))
            .collect();
        cuts.push(files);
        match request {
            Request::Begin { file } => begun = file,
            Request::Commit if begun.as_str() == "projects/5/pattern-3" => {
                after_pattern_3 = cuts.len() - 1;
            }
            _ => {}
        }
    }

    // A start after any request opens project 1, and lists 5 once a file is in its folder, with
    // the next number past it.
    for (cut, files) in cuts.iter().enumerate() {
        let made = files
            .iter()
            .any(|(path, _)| path.starts_with("projects/5/"));
        let queue = Queue::new();
        let restarted = opened_on(&queue, files);
        assert_eq!(restarted.control.project_number, 1, "{cut}");
        assert_eq!(listed(&restarted).contains(&5), made, "{cut}");
        assert!(
            restarted.control.settings.next_project >= if made { 6 } else { 5 },
            "{cut}"
        );
    }
    let restarted_queue = Queue::new();
    let mut restarted = opened_on(&restarted_queue, &cuts[after_pattern_3]);

    assert_eq!(listed(&restarted), [1, 2, 5]);
    assert_eq!(restarted.control.projects.get(2), (5, false));
    assert_eq!(restarted.control.settings.next_project, 6);
    pick_open(&mut restarted, 1_000, &[Button::Down, Button::Down]);
    restarted.finish(2_000);
    assert_eq!(restarted.control.project_number, 1);
    assert_eq!(
        said(&restarted),
        Some(("Project 5 can't be opened", RECORD))
    );
}

#[test]
fn copy_does_nothing_on_an_old_project() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);

    // Project 4, OLD.
    pick_copy(&mut rig, 10, 2);
    // A menu left open on a project deleted meanwhile.
    rig.menus_on_first_lines();
    rig.menu(300, 6);
    rig.tap(310, Button::Down);
    rig.tap(320, Button::Ok);
    rig.step(330);
    rig.control.projects.remove(2);
    rig.tap(340, Button::Down);
    rig.tap(350, Button::Ok);
    rig.step(360);

    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(said(&rig), None);
    assert_eq!(rig.control.take_request(), None);
    assert_eq!(rig.control.settings.next_project, 5);
    assert_eq!(listed(&rig), [1, 4]);
}

#[test]
fn with_999_projects_copy_says_so() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    for number in 1..=999 {
        rig.control.projects.add(number);
    }

    pick_copy(&mut rig, 1_000, 1);

    assert_eq!(said(&rig), Some(("999 projects at most", RECORD)));
    assert_eq!(rig.control.take_request(), None);
    assert_eq!(rig.control.settings.next_project, 5);
    assert_eq!(rig.control.projects.len(), 999);
}
