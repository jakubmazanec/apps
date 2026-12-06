//! The PROJECT screen: New and the listed projects, and the picker of a project.

use super::library::row;
use super::opening::{holding, saved, settings_at};
use super::*;
use crate::format::{HEADER, write_header};
use crate::ui::list::{Row, draw_rows};
use std::format;
use std::string::String;
use view::{Cursor, Picker};

/// The header of PROJECT on T1 in PADS mode with pad 1 empty.
const PROJECT_HEADER: [(&str, Color); 4] =
    [("Project", ACCENT), ("T1", TEXT), ("1", DIM), ("Pads", DIM)];

/// A rig whose storage holds projects 1, which opens, 2 and 4, which is in the old format. The
/// settings name 5 as the next project, so that no save of them shows the floppy.
fn three_projects(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut old = [0; HEADER];
    write_header(&mut old, 0);
    old[4] = 2;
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

/// Whether the control part draws PROJECT as `rows`, from the row the view scrolled to and with
/// the cursor where the view has it, over an empty strip.
fn shows_rows(rig: &Rig<'_>, rows: &[Row]) -> bool {
    let cursor = rig.control.view.projects;
    shows(
        &rig.control,
        &drawn(
            &PROJECT_HEADER,
            None,
            |screen| {
                draw_rows(screen, 17, 16, rows, cursor.scroll, Some(cursor.item), 0);
            },
            &[None; 4],
        ),
    )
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

    assert!(shows_rows(
        &rig,
        &[
            row("New", None),
            row("Project 1", Some("open")),
            row("Project 2", None),
            Row {
                alert: true,
                dim: true,
                ..row("Project 4", Some("old format"))
            },
        ]
    ));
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
fn ok_on_a_project_opens_its_picker() {
    let queue = Queue::new();
    let mut rig = three_projects(&queue);
    rig.menu(0, 6);

    rig.tap(20, Button::Down);
    rig.tap(30, Button::Ok);
    rig.step(40);

    assert_eq!(
        rig.control.view.picker,
        Some((Picker::Project(2), Cursor { item: 0, scroll: 0 }))
    );
    let rows: Vec<Row> = ["Open", "Copy", "Delete"]
        .map(|left| row(left, None))
        .to_vec();
    assert!(shows(
        &rig.control,
        &drawn(
            &PROJECT_HEADER,
            None,
            |screen| {
                draw_rows(screen, 17, 16, &rows, 0, Some(0), 0);
            },
            &[None; 4]
        )
    ));

    rig.tap(50, Button::Cancel);
    rig.step(60);

    assert_eq!(rig.control.view.picker, None);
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
