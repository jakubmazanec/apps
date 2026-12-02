//! The PATTERN screen's Patterns page: NEW, SWITCH, COPY, PASTE, CLEAR and DELETE of whole
//! patterns. At 120 BPM in 4/4 a bar is 96,000 samples.

use super::library::row;
use super::pattern::{entered, put, ready, versions};
use super::record::shows_header;
use super::switch::{four, shift_step, waiting, waiting_at_200_000};
use super::timing::{meter, playing_4_bars};
use super::undo::shift_cancel;
use super::*;
use crate::budget;
use crate::message::NoteId;
use crate::project::FOUR_FOUR;
use crate::store::Tree;
use crate::ui::layout::HEADER_LINE;
use crate::ui::list::{Row, draw_rows};
use std::format;
use std::string::String;
use view::{Cursor, Picker};

#[test]
fn each_pattern_counts_its_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let kick = rig.synth_on(0);
    rig.control.project.track = 1;
    rig.synth_on(0);
    rig.control.project.track = 0;
    for (sample, step) in [(100, 0), (110, 1), (120, 2)] {
        rig.tap(sample, Button::Step(step));
    }
    rig.tap(130, Button::T2);
    rig.tap(140, Button::Step(0));
    rig.tap(150, Button::Step(1));
    rig.step(160);
    assert_eq!(rig.control.project.patterns[0].notes, 5);

    rig.tap(170, Button::T1);
    rig.tap(180, Button::Step(2));
    rig.step(190);
    assert_eq!(rig.control.project.patterns[0].notes, 4);

    shift_step(&mut rig, 200, 1);
    rig.tap(210, Button::Step(0));
    rig.step(220);
    assert_eq!(rig.control.project.patterns[1].notes, 1);

    // Pattern 2's tap went to T1's selected sound, Kick.
    rig.menu(300, 5);
    rig.tap(310, Button::Ok);
    rig.tap(320, Button::Ok);
    rig.tap(330, Button::Ok);
    rig.step(340);

    assert!(rig.control.project.pool.get(kick).is_none());
    assert_eq!(rig.control.project.patterns[0].notes, 2);
    assert_eq!(rig.control.project.patterns[1].notes, 0);
}

#[test]
fn shift_and_a_step_reach_the_pattern_at_that_place_in_the_list() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(4, synth, 60)]);
    rig.control.project.list.remove(1);
    rig.control.project.list.push(1);

    shift_step(&mut rig, 100, 1);

    assert_eq!(rig.control.project.pattern, 2);
    assert!(shows_header(&rig.control, ["P2", "1/1", "120.0"], None));
    rig.press(200, Button::Shift);
    rig.step(210);
    assert_eq!(rig.lit(), [pad(0), step(1), step(15), track(0)]);
}

/// MENU + 9, then PAGE + 3: the Patterns page, from `sample` to 13 samples later.
pub(super) fn on_patterns(rig: &mut Rig<'_>, sample: u64) {
    rig.menu(sample, 8);
    rig.page(sample + 10, 2);
}

/// The header of the Patterns page on T1 in PADS mode with pad 1 empty.
const PATTERNS_HEADER: [(&str, Color); 5] = [
    ("Pattern", ACCENT),
    ("Patterns", TEXT),
    ("T1", TEXT),
    ("1", DIM),
    ("Pads", DIM),
];

/// Whether the control part draws the header of the Patterns page with `transport` on the right.
fn header_shows(rig: &Rig<'_>, transport: [&str; 3]) -> bool {
    let mut expected = Screen::new();
    draw_header(
        &mut expected,
        &PATTERNS_HEADER.map(|(text, color)| Piece { text, color }),
        &transport.map(|text| Piece { text, color: TEXT }),
        None,
        false,
        "",
    );
    let rows = WIDTH * (HEADER_LINE as usize + 1);
    picture(&rig.control).pixels()[..rows] == expected.pixels()[..rows]
}

/// Whether the control part draws everything under the header of the Patterns page as New and then
/// the rows "Pattern 1" and on with these right texts and dims, from the row the view scrolled to
/// and with the cursor where the view has it, over an empty strip.
fn rows_show(rig: &Rig<'_>, rights: &[(&str, bool)]) -> bool {
    let names: Vec<String> = (1..=rights.len()).map(|n| format!("Pattern {n}")).collect();
    let rows: Vec<Row> = [row("New", None)]
        .into_iter()
        .chain(names.iter().zip(rights).map(|(left, &(right, dim))| Row {
            right: Some(right),
            dim,
            ..row(left, None)
        }))
        .collect();
    let cursor = rig.control.view.patterns;
    let mut expected = Screen::new();
    draw_rows(
        &mut expected,
        17,
        16,
        &rows,
        cursor.scroll,
        Some(cursor.item),
        0,
    );
    draw_strip(&mut expected, &[None; 4]);
    let from = MAIN_TOP as usize * WIDTH;
    picture(&rig.control).pixels()[from..] == expected.pixels()[from..]
}

#[test]
fn the_page_lists_new_then_every_pattern() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(
        &mut rig,
        0,
        0,
        &[
            entered(0, synth, 60),
            entered(4, synth, 60),
            entered(8, synth, 60),
        ],
    );
    put(&mut rig, 2, 0, &[entered(0, synth, 60)]);
    rig.control.project.patterns[2].bars = 2;

    on_patterns(&mut rig, 10);
    rig.step(30);

    assert!(header_shows(&rig, ["P1", "1/1", "120.0"]));
    let mut rights = [("empty", true); 16];
    rights[0] = ("1 bar  3 notes  current", false);
    rights[2] = ("2 bars  1 note", false);
    assert!(rows_show(&rig, &rights));

    rig.tap(100, Button::Play);
    shift_step(&mut rig, 200, 2);

    rights[0] = ("1 bar  3 notes  playing", false);
    rights[2] = ("2 bars  1 note  queued", false);
    assert!(rows_show(&rig, &rights));
    assert!(header_shows(&rig, ["P1→3", "1/1 ▶1", "120.0"]));
}

#[test]
fn an_empty_patterns_row_is_dim_with_its_mark() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    on_patterns(&mut rig, 10);
    rig.step(30);

    let mut rights = [("empty", true); 16];
    rights[0] = ("empty  current", true);
    assert!(rows_show(&rig, &rights));
}

#[test]
fn the_cursor_moves_over_new_and_the_patterns_and_scrolls_as_pool_does() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    rig.tap(20, Button::Ok);
    rig.step(30);
    assert_eq!(rig.control.project.list.len(), 17);
    let at = |rig: &Rig<'_>| rig.control.view.patterns;

    rig.tap(40, Button::Up);
    rig.step(50);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });
    rig.tap(60, Button::Down);
    rig.tap(70, Button::Plus);
    rig.step(80);
    assert_eq!(at(&rig), Cursor { item: 2, scroll: 0 });

    // A page of 16 rows to the right, the last row (17 patterns, so row 17) one further.
    rig.tap(90, Button::Right);
    rig.step(100);
    assert_eq!(
        at(&rig),
        Cursor {
            item: 17,
            scroll: 2
        }
    );
    let mut rights = [("empty", true); 17];
    rights[16] = ("empty  current", true);
    assert!(rows_show(&rig, &rights));
    rig.tap(110, Button::Minus);
    rig.tap(120, Button::Left);
    rig.step(130);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });

    // SHIFT with an arrow does nothing.
    rig.press(140, Button::Shift);
    rig.tap(150, Button::Down);
    rig.let_go(160, Button::Shift);
    rig.step(170);
    assert_eq!(at(&rig), Cursor { item: 0, scroll: 0 });
}

#[test]
fn ok_on_a_pattern_opens_its_picker() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    rig.tap(20, Button::Down);
    rig.tap(30, Button::Down);
    rig.tap(40, Button::Ok);
    rig.step(50);

    assert_eq!(
        rig.control.view.picker,
        Some((Picker::Pattern(1), Cursor { item: 0, scroll: 0 }))
    );
    let rows: Vec<Row> = ["Switch", "Copy", "Paste", "Clear", "Delete"]
        .map(|left| row(left, None))
        .to_vec();
    assert!(shows(
        &rig.control,
        &drawn(
            &PATTERNS_HEADER,
            None,
            |screen| {
                draw_rows(screen, 17, 16, &rows, 0, Some(0), 0);
            },
            &[None; 4]
        )
    ));

    rig.tap(60, Button::Cancel);
    rig.step(70);

    assert_eq!(rig.control.view.picker, None);
    assert_eq!(rig.control.view.patterns.item, 2);
}

#[test]
fn switch_acts_as_shift_and_a_step() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    for at in [20, 30, 40] {
        rig.tap(at, Button::Down);
    }
    rig.tap(50, Button::Ok);
    rig.tap(60, Button::Ok);
    rig.step(70);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (2, 2));
    assert_eq!(rig.sent(), [message(0, 60, meter(0, 0, 1, FOUR_FOUR))]);
    let trees = rig.control.project.patterns[2].tracks;
    assert_eq!(versions(&mut rig), four(1, 60 + 1_024, trees, false));
    assert!(header_shows(&rig, ["P3", "1/1", "120.0"]));

    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    on_patterns(&mut rig, 150_000);
    rig.tap(160_000, Button::Down);
    rig.tap(170_000, Button::Down);
    rig.tap(190_000, Button::Ok);
    rig.tap(200_000, Button::Ok);
    rig.step(200_010);

    assert_eq!(rig.sent(), [message(6, 200_000, waiting(30_720, 4))]);
    assert_eq!(rig.control.queued, Some(1));
    assert!(header_shows(&rig, ["P1→2", "3/4 ▶3", "120.0"]));
    versions(&mut rig);

    rig.tap(210_000, Button::Ok);
    rig.tap(210_010, Button::Ok);
    rig.step(210_020);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);

    rig.tap(220_000, Button::Up);
    rig.tap(220_010, Button::Ok);
    rig.tap(220_020, Button::Ok);
    rig.step(220_030);
    assert_eq!(
        rig.sent(),
        [message(11, 220_020, MessageKind::Queue { meter: None })]
    );
    assert_eq!(rig.control.queued, None);
    assert!(header_shows(&rig, ["P1", "3/4 ▶3", "120.0"]));
}

#[test]
fn new_adds_a_pattern_and_switches_to_it() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    rig.tap(100, Button::Ok);
    rig.step(110);

    let project = &rig.control.project;
    assert_eq!(project.list.len(), 17);
    assert_eq!(project.list.slot(16), 16);
    assert_eq!(project.patterns[16].number, 17);
    assert_eq!((project.pattern, rig.control.playing), (16, 16));
    assert_eq!(
        project.patterns[16],
        crate::project::Pattern {
            bars: 1,
            tracks: [Tree(None); 4],
            changed: false,
            number: 17,
            notes: 0,
        }
    );
    assert!(header_shows(&rig, ["P17", "1/1", "120.0"]));
    assert_eq!(rig.control.view.patterns.item, 0);
    assert_eq!(rig.sent(), [message(0, 100, meter(0, 0, 1, FOUR_FOUR))]);

    rig.tap(200, Button::Ok);
    rig.step(210);

    let project = &rig.control.project;
    assert_eq!(project.list.len(), 18);
    assert_eq!(project.list.slot(17), 17);
    assert_eq!(project.patterns[17].number, 18);
    assert_eq!(project.pattern, 17);
    assert!(header_shows(&rig, ["P18", "1/1", "120.0"]));

    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    on_patterns(&mut rig, 150_000);
    rig.tap(200_000, Button::Ok);
    rig.step(200_010);

    assert_eq!(rig.control.project.list.len(), 17);
    assert_eq!(
        (rig.control.project.pattern, rig.control.queued),
        (0, Some(16))
    );
    assert_eq!(rig.sent(), [message(6, 200_000, waiting(30_720, 4))]);
    assert_eq!(rig.control.project.patterns[16].bars, 4);
    assert!(header_shows(&rig, ["P1→17", "3/4 ▶3", "120.0"]));
}

#[test]
fn undo_keeps_a_pattern_new_added() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.tap(100, Button::Step(0));
    rig.step(110);
    assert_eq!(rig.control.project.patterns[0].notes, 1);
    on_patterns(&mut rig, 200);
    rig.tap(300, Button::Ok);
    rig.step(310);

    shift_cancel(&mut rig, 400);

    assert_eq!(rig.control.project.patterns[0].notes, 0);
    assert_eq!(rig.control.project.list.len(), 17);
    assert_eq!(rig.control.project.pattern, 16);

    shift_cancel(&mut rig, 500);

    assert_eq!(rig.control.project.patterns[0].notes, 1);
    assert_eq!(rig.control.project.list.len(), 17);
}

#[test]
#[allow(unsafe_code)]
fn new_lets_go_of_the_trees_a_kept_copy_of_its_slot_holds() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    let before = ready(&rig);
    // A slot that is no longer listed, whose tree only the kept version holds.
    put(&mut rig, 16, 0, &[entered(0, synth, 60)]);
    // SAFETY: the store lives while no step runs.
    let mut store = unsafe { rig.notes.store() };
    rig.control.changes(&mut store);
    store.release(rig.control.project.patterns[16].tracks[0], None);
    rig.control.project.patterns[16].tracks[0] = Tree(None);
    assert_eq!(store.ready(), before - 1);
    on_patterns(&mut rig, 0);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(rig.control.project.pattern, 16);
    assert_eq!(ready(&rig), before);
}

#[test]
#[allow(unsafe_code)]
fn new_with_999_patterns_says_so() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // SAFETY: the store lives while no step runs.
    let mut store = unsafe { rig.notes.store() };
    while usize::from(rig.control.project.list.len()) < budget::PATTERNS {
        let slot = rig.control.fresh_slot(&mut store).unwrap();
        rig.control.project.list.push(slot);
    }
    assert_eq!(rig.control.fresh_slot(&mut store), None);
    on_patterns(&mut rig, 0);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(
        usize::from(rig.control.project.list.len()),
        budget::PATTERNS
    );
    assert_eq!(said(&rig), Some(("999 patterns at most", RECORD)));
    assert_eq!(rig.control.project.pattern, 0);
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_list_does_nothing_while_a_step_is_held() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    rig.press(100, Button::Step(4));

    rig.tap(110, Button::Ok);
    rig.step(120);

    assert_eq!(rig.control.project.list.len(), 16);
    assert_eq!(rig.control.project.pattern, 0);
    // Pattern 2's picker opens, and its Switch changes nothing.
    rig.tap(130, Button::Down);
    rig.tap(140, Button::Down);
    rig.tap(150, Button::Ok);
    rig.tap(160, Button::Ok);
    rig.step(170);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 0));
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn the_list_does_nothing_once_the_waiting_switch_is_set() {
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);
    on_patterns(&mut rig, 250_000);

    // The switch at 384,100 is set from 383,045 on: NEW, then Pattern 3's Switch.
    rig.tap(383_100, Button::Ok);
    for at in [383_110, 383_120, 383_130] {
        rig.tap(at, Button::Down);
    }
    rig.tap(383_140, Button::Ok);
    rig.tap(383_150, Button::Ok);
    rig.step(383_160);

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    assert_eq!(rig.control.project.list.len(), 16);
    assert_eq!(rig.control.queued, Some(1));
}

/// A take into pattern slot 3 of a note of pad 1.
fn take_into_3() -> notes::Note {
    notes::Note {
        id: NoteId(0),
        track: 0,
        pad: Some(0),
        pitch: 60,
        take: Some(notes::Take {
            pattern: 3,
            sound: SoundNumber(1),
            velocity: 100,
            tick: 0,
            bar: 0,
            place: 0,
            due: 0,
            pressed: false,
            curve: None,
        }),
    }
}

#[test]
#[allow(unsafe_code)]
fn a_fresh_slot_skips_what_names_it_and_what_a_list_has() {
    let namers: [fn(&mut Control); 10] = [
        |control| control.project.pattern = 3,
        |control| control.playing = 3,
        |control| control.queued = Some(3),
        |control| control.ended = Some((3, 0)),
        |control| control.cancel_at.0 = 3,
        |control| control.copy_at.0 = 3,
        |control| {
            control.trim = Some(Trim::new(Cut::Change(Change::Length(1)), 0, 3));
        },
        |control| {
            control
                .removals
                .push((Cut::Change(Change::Length(1)), 0, 3))
                .unwrap();
        },
        |control| {
            control
                .notes
                .start(Source::Pad(0), 0, Some(0), 60, take_into_3().take);
        },
        |control| {
            control.notes.wait(Source::Pad(1), take_into_3(), 0);
        },
    ];
    for (index, name) in namers.iter().enumerate() {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        assert!(!rig.control.names(3));
        name(&mut rig.control);
        assert!(rig.control.names(3), "namer {index}");
    }

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // SAFETY: the store lives while no step runs.
    let mut store = unsafe { rig.notes.store() };
    let control = &mut rig.control;
    // Slot 3 left the list and nothing names it: it is free.
    control.project.list.remove(3);
    assert_eq!(control.fresh_slot(&mut store), Some(3));
    // A kept version that lists it keeps it from NEW (S2), until that version is let go of.
    control.project.list.push(3);
    control.changes(&mut store);
    control.project.list.remove(15);
    assert_eq!(control.fresh_slot(&mut store), Some(16));
    control.forget(&mut store);
    assert_eq!(control.fresh_slot(&mut store), Some(3));
    // Slot 0 is the current and the playing pattern, so it is not free once it left the list.
    control.project.list.push(3);
    control.project.list.remove(0);
    assert_eq!(control.fresh_slot(&mut store), Some(16));
}

#[test]
#[allow(unsafe_code)]
fn new_does_nothing_once_no_number_is_left() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.control.project.next_number = u16::MAX;
    on_patterns(&mut rig, 0);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(rig.control.project.list.len(), 16);
    assert_eq!(rig.control.project.pattern, 0);
    assert_eq!(said(&rig), None);
    assert_eq!(rig.sent(), []);
}
