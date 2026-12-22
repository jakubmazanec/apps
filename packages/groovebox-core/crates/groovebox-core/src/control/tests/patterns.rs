//! The PATTERN screen's Patterns page: NEW, SWITCH, COPY, PASTE, CLEAR and DELETE of whole
//! patterns. At 120 BPM in 4/4 a bar is 96,000 samples.

use super::super::clipboard::{Clipboard, Paste};
use super::copy::{delete_syn_2, shift_copy};
use super::erase::asks;
use super::library::row;
use super::pattern::{count, entered, fill_until, notes_in, put, ready, versions};
use super::record::shows_header;
use super::switch::{four, shift_step, waiting, waiting_at_200_000};
use super::timing::{THREE_FOUR, meter, playing_4_bars};
use super::undo::{on, put_each, recording, report, shift_cancel, two_synths};
use super::*;
use crate::budget;
use crate::message::NoteId;
use crate::project::FOUR_FOUR;
use crate::store::Tree;
use crate::store::note::{Key, Note};
use crate::ui::layout::HEADER_LINE;
use crate::ui::list::{Row, draw_rows};
use std::format;
use std::string::String;
use view::{Cursor, PatternAction};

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

#[test]
fn shift_and_a_step_past_the_end_of_the_list_does_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.control.project.list.remove(15);

    shift_step(&mut rig, 100, 15);

    assert_eq!(rig.control.project.pattern, 0);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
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
        false,
        "",
    );
    let rows = WIDTH * (HEADER_LINE as usize + 1);
    picture(&rig.control).pixels()[..rows] == expected.pixels()[..rows]
}

/// The Patterns page without its header: New and then the rows "Pattern 1" and on with these right
/// texts and dims, from the row the view scrolled to and with the cursor where the view has it,
/// over an empty strip.
fn listing(rig: &Rig<'_>, rights: &[(&str, bool)]) -> Screen {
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
    expected
}

/// Whether the control part draws everything under the header as `expected` has it.
fn shows_under_header(rig: &Rig<'_>, expected: &Screen) -> bool {
    let from = MAIN_TOP as usize * WIDTH;
    picture(&rig.control).pixels()[from..] == expected.pixels()[from..]
}

/// Whether the control part draws the Patterns page's `listing`.
fn rows_show(rig: &Rig<'_>, rights: &[(&str, bool)]) -> bool {
    shows_under_header(rig, &listing(rig, rights))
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
fn ok_on_a_pattern_opens_its_menu() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    rig.tap(20, Button::Down);
    rig.tap(30, Button::Down);
    rig.tap(40, Button::Ok);
    rig.step(50);

    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(1)));
    assert_eq!(rig.control.view.picker, None);
    let mut rights = [("empty", true); 16];
    rights[0] = ("empty  current", true);
    assert!(header_shows(&rig, ["P1", "1/1", "120.0"]));
    assert!(shows_under_header(
        &rig,
        &with_menu(
            listing(&rig, &rights),
            &["Switch", "Copy", "Paste", "Clear", "Delete"],
            0
        )
    ));

    rig.tap(60, Button::Cancel);
    rig.step(70);

    assert_eq!(rig.control.view.context_menu, None);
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
#[allow(unsafe_code)]
fn new_with_every_free_slot_kept_for_undo_says_999_patterns_at_most() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // SAFETY: the store lives while no step runs.
    let mut store = unsafe { rig.notes.store() };
    while usize::from(rig.control.project.list.len()) < budget::PATTERNS {
        let slot = rig.control.fresh_slot(&mut store).unwrap();
        rig.control.project.list.push(slot);
    }
    rig.control.changes(&mut store);
    rig.control.project.list.remove(998);
    on_patterns(&mut rig, 0);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(rig.control.project.list.len(), 998);
    assert_eq!(said(&rig), Some(("999 patterns at most", RECORD)));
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
    // Pattern 2's menu opens, and its Switch changes nothing.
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
        chord: Chord::note(60),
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
        plays: notes::Plays::Notes,
    }
}

#[test]
#[allow(unsafe_code)]
fn a_fresh_slot_skips_what_names_it_and_what_a_list_has() {
    let namers: [fn(&mut Control); 11] = [
        |control| control.project.pattern = 3,
        |control| control.playing = 3,
        |control| control.queued = Some(3),
        |control| control.ended = Some((3, 0)),
        |control| {
            control.buttons.press(Button::Cancel, 0);
            control.cancel_at.0 = 3;
        },
        |control| {
            control.buttons.press(Button::Copy, 0);
            control.copy_at.0 = 3;
        },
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
            control.notes.start(
                Source::Pad(0),
                0,
                Some(0),
                Chord::note(60),
                take_into_3().take,
                notes::Plays::Notes,
            );
        },
        |control| {
            control.notes.wait(Source::Pad(1), take_into_3(), 0);
        },
        |control| {
            control.paste = Some(Paste {
                sample: 0,
                at: StepCursor { bar: 0, place: 0 },
                keep: true,
                lost: false,
                into: Some(3),
            });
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

/// Copy's line of a pattern's menu.
const COPY_ROW: u64 = 1;
/// Paste's line of a pattern's menu.
const PASTE_ROW: u64 = 2;

/// On the Patterns page from `sample` on, 10 samples apart: OK on Pattern `number`'s row, the
/// arrow down to line `row` of its menu, which opens on its first, and OK there, stepped past.
pub(super) fn pick(rig: &mut Rig<'_>, sample: u64, number: usize, row: u64) {
    rig.menus_on_first_lines();
    rig.control.view.patterns.item = number;
    rig.tap(sample, Button::Ok);
    for at in 1..=row {
        rig.tap(sample + 10 * at, Button::Down);
    }
    rig.tap(sample + 10 * (row + 1), Button::Ok);
    rig.step(sample + 10 * (row + 2));
}

/// A new project on the Patterns page whose Pattern 1 is 2 bars of Syn 1's two notes on T1 and
/// Syn 2's note in bar 2 on T2, copied at 100.
fn pattern_1_copied(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [SoundNumber; 2]) {
    let mut rig = Rig::new(queue);
    let sounds @ [syn_1, syn_2] = [(); 2].map(|()| rig.control.project.pool.new_synth().unwrap());
    rig.control.project.patterns[0].bars = 2;
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_1, 60)],
    );
    put(
        &mut rig,
        0,
        1,
        &[Note {
            bar: 1,
            ..entered(0, syn_2, 60)
        }],
    );
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 1, COPY_ROW);
    (rig, sounds)
}

#[test]
fn copy_holds_the_whole_pattern() {
    let queue = Queue::new();
    let (mut rig, _) = pattern_1_copied(&queue);

    assert_eq!(said(&rig), Some(("Pattern 1 copied", ACCENT)));
    let copied = Some(Clipboard::Pattern {
        tracks: rig.control.project.patterns[0].tracks,
        bars: 2,
    });
    assert_eq!(rig.control.clip, copied);

    pick(&mut rig, 200, 2, COPY_ROW);

    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)));
    assert_eq!(rig.control.clip, copied);
}

#[test]
fn deleting_a_sound_empties_a_copied_pattern_holding_its_notes() {
    for emptied in [false, true] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
        if emptied {
            put(&mut rig, 0, 1, &[entered(4, syn_2, 60)]);
        }
        on_patterns(&mut rig, 0);
        pick(&mut rig, 100, 1, COPY_ROW);

        delete_syn_2(&mut rig, 200);

        assert!(rig.control.project.pool.get(syn_2).is_none());
        assert_eq!(rig.control.clip.is_none(), emptied);
    }
}

#[test]
fn paste_onto_an_empty_pattern_takes_its_length_and_notes() {
    let queue = Queue::new();
    let (mut rig, sounds) = pattern_1_copied(&queue);
    let before = ready(&rig);

    pick(&mut rig, 200, 4, PASTE_ROW);

    assert_eq!(rig.control.view.question, None);
    let [copied, pasted] = [0, 3].map(|slot| rig.control.project.patterns[slot]);
    assert_eq!(pasted.bars, 2);
    assert_eq!(pasted.tracks, copied.tracks);
    assert_eq!(ready(&rig), before);
    assert_eq!(pasted.notes, copied.notes);
    assert_eq!(sounds.map(|sound| count(&rig, sound)), [4, 2]);
    assert!(pasted.changed);

    shift_cancel(&mut rig, 300);

    let pattern = rig.control.project.patterns[3];
    assert_eq!(
        (pattern.bars, pattern.tracks, pattern.notes),
        (1, [Tree(None); 4], 0)
    );
    assert_eq!(sounds.map(|sound| count(&rig, sound)), [2, 1]);
}

#[test]
fn paste_onto_notes_asks_first() {
    let queue = Queue::new();
    let (mut rig, [syn_1, _]) = pattern_1_copied(&queue);
    let kept = [0, 4, 8].map(|sixteenth| entered(sixteenth, syn_1, 64));
    put(&mut rig, 3, 0, &kept);

    pick(&mut rig, 200, 4, PASTE_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Paste,
            slot: 3,
            count: 3,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Paste on pattern 4?", TEXT),
            ("3 notes", DIM),
            ("OK pastes, Cancel keeps", DIM)
        ]
    ));
    rig.tap(300, Button::Cancel);
    rig.step(310);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[3].tracks[0]),
        kept
    );

    pick(&mut rig, 400, 4, PASTE_ROW);
    rig.tap(500, Button::Ok);
    rig.step(510);

    let [copied, pasted] = [0, 3].map(|slot| rig.control.project.patterns[slot]);
    assert_eq!(pasted.tracks, copied.tracks);
    assert_eq!(pasted.notes, 3);
    shift_cancel(&mut rig, 600);
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[3].tracks[0]),
        kept
    );
}

#[test]
fn paste_without_a_pattern_copied_says_nothing_to_paste() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    rig.tap(100, Button::Copy);
    rig.step(110);
    assert!(matches!(rig.control.clip, Some(Clipboard::Notes(_))));
    on_patterns(&mut rig, 200);

    pick(&mut rig, 300, 4, PASTE_ROW);

    assert_eq!(said(&rig), Some(("Nothing to paste", ACCENT)));
    assert_eq!(rig.control.view.question, None);
    assert!(rig.control.paste.is_none());
    assert_eq!(rig.control.project.patterns[3].tracks, [Tree(None); 4]);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn shift_copy_pastes_a_copied_pattern_into_the_current_one() {
    let queue = Queue::new();
    let (mut rig, _) = pattern_1_copied(&queue);
    shift_step(&mut rig, 200, 2);
    rig.menu(300, 0);

    shift_copy(&mut rig, 400);

    let [copied, pasted] = [0, 2].map(|slot| rig.control.project.patterns[slot]);
    assert_eq!((pasted.tracks, pasted.bars), (copied.tracks, 2));
}

#[test]
fn a_paste_into_the_playing_or_waiting_pattern_moves_the_meter() {
    // Pattern 3, of 2 bars, copied; PLAY at 1,000 puts the bar lines at 97,000 and every 96,000
    // samples on.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.patterns[2].bars = 2;
    put(&mut rig, 2, 0, &[entered(0, synth, 60)]);
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 3, COPY_ROW);
    rig.tap(1_000, Button::Play);
    rig.step(1_010);
    rig.sent();

    pick(&mut rig, 50_000, 1, PASTE_ROW);

    assert_eq!(
        rig.sent(),
        [message(5, 50_030, meter(7_680, 1, 2, FOUR_FOUR))]
    );
    let trees = rig.control.project.patterns[2].tracks;
    assert_eq!(versions(&mut rig), four(1, 50_030 + 1_024, trees, false));

    // Pattern 2 waits for tick 30,720, after Pattern 1's 4 bars.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.patterns[2].bars = 2;
    put(&mut rig, 2, 0, &[entered(0, synth, 60)]);
    on_patterns(&mut rig, 250_000);
    pick(&mut rig, 250_100, 3, COPY_ROW);

    pick(&mut rig, 260_000, 2, PASTE_ROW);

    assert_eq!(rig.sent(), [message(11, 260_030, waiting(30_720, 2))]);
    let trees = rig.control.project.patterns[2].tracks;
    assert_eq!(versions(&mut rig), four(7, 260_030 + 1_024, trees, true));
}

#[test]
fn a_paste_after_a_signature_change_drops_what_no_longer_fits() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    // Beats 1 and 4.
    put(
        &mut rig,
        0,
        0,
        &[entered(0, synth, 60), entered(12, synth, 60)],
    );
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 1, COPY_ROW);
    rig.control.project.signature = THREE_FOUR;

    pick(&mut rig, 200, 2, PASTE_ROW);

    let pasted = rig.control.project.patterns[1];
    assert_eq!(notes_in(&rig, pasted.tracks[0]), [entered(0, synth, 60)]);
    assert_eq!(pasted.notes, 1);
}

/// Puts notes of `synth` on T1 of the pattern in `slot`: on every tick of bar 1 at pitch 0, then at
/// pitch 1 and so on, until the undo of a change to it would be too big. Returns how many.
fn fill_too_big_for_undo(rig: &mut Rig<'_>, slot: u16, synth: SoundNumber) -> u32 {
    let mut notes = (0..).map(|i: u32| Note {
        place: (i % 7_680) as u16,
        pitch: (i / 7_680) as u8,
        ..entered(0, synth, 60)
    });
    let mut put_in = 0;
    while {
        // SAFETY: the store lives while no step runs.
        #[allow(unsafe_code)]
        let store = unsafe { rig.notes.store() };
        store.cut_cost(
            rig.control.project.patterns[usize::from(slot)].tracks[0],
            Key::at(0, 0),
            Key::MAX,
            |_| true,
        ) <= budget::UNDO_BLOCKS
    } {
        put_each(rig, slot, notes.by_ref().take(1_000));
        put_in += 1_000;
    }
    put_in
}

#[test]
fn a_paste_too_big_for_undo_asks_cant_undo() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    let put_in = fill_too_big_for_undo(&mut rig, 3, synth);
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 1, COPY_ROW);

    pick(&mut rig, 200, 4, PASTE_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Paste,
            slot: 3,
            count: put_in,
            undoable: false
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Paste on pattern 4?", TEXT),
            (&format!("{put_in} notes"), DIM),
            ("OK pastes, Cancel keeps", DIM)
        ]
    ));
    rig.tap(300, Button::Ok);
    rig.step(310);
    assert_eq!(
        rig.control.project.patterns[3].tracks,
        rig.control.project.patterns[0].tracks
    );
    shift_cancel(&mut rig, 400);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
#[allow(unsafe_code)]
fn a_pattern_paste_short_of_room_changes_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    // Beats 1 and 4 on each track of Pattern 2, copied; in 3/4 each track's paste drops beat 4.
    let beats = [entered(0, synth, 60), entered(12, synth, 60)];
    for track in 0..4 {
        put(&mut rig, 1, track, &beats);
    }
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 2, COPY_ROW);
    rig.control.project.signature = THREE_FOUR;
    // The paste onto Pattern 3 is the action before: its undo keeps Pattern 3 empty, which frees
    // nothing.
    pick(&mut rig, 200, 3, PASTE_ROW);
    assert_ne!(rig.control.project.patterns[2].tracks, [Tree(None); 4]);
    // Room for one track's paste, not for four.
    fill_until(&rig, {
        // SAFETY: the store lives while no step runs.
        let store = unsafe { rig.notes.store() };
        store.cut_cost(
            rig.control.project.patterns[1].tracks[0],
            Key::at(0, 0),
            Key::MAX,
            |note| note.place >= 5_760,
        )
    });
    let before = ready(&rig);

    // Pattern 1 plays while stopped, so its paste would send versions.
    pick(&mut rig, 300, 1, PASTE_ROW);

    assert_eq!(said(&rig), Some(("Not enough memory", RECORD)));
    assert_eq!(rig.control.project.patterns[0].tracks, [Tree(None); 4]);
    assert_eq!(ready(&rig), before);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    shift_cancel(&mut rig, 400);
    assert_eq!(rig.control.project.patterns[2].tracks, [Tree(None); 4]);

    // Now the undo's redo alone holds Pattern 3's pasted notes: it gives way without a word, and
    // the paste goes in at the next step.
    pick(&mut rig, 500, 1, PASTE_ROW);
    assert_eq!(rig.control.project.patterns[0].tracks, [Tree(None); 4]);
    rig.step(600);
    assert_eq!(said(&rig), None);
    for tree in rig.control.project.patterns[0].tracks {
        assert_eq!(notes_in(&rig, tree), [entered(0, synth, 60)]);
    }
}

/// Clear's line of a pattern's menu.
pub(super) const CLEAR_ROW: u64 = 3;

#[test]
fn clear_asks_and_empties_the_pattern() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[1].bars = 2;
    put(
        &mut rig,
        1,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_1, 60)],
    );
    put(&mut rig, 1, 1, &[entered(0, syn_2, 60)]);
    rig.control.project.patterns[1].changed = false;
    let before = rig.control.project.patterns[1].tracks;
    versions(&mut rig);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 2, CLEAR_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Clear,
            slot: 1,
            count: 3,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Clear pattern 2?", TEXT),
            ("3 notes", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(200, Button::Cancel);
    rig.step(210);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[1].tracks, before);

    pick(&mut rig, 300, 2, CLEAR_ROW);
    rig.tap(400, Button::Ok);
    rig.step(410);

    let cleared = rig.control.project.patterns[1];
    assert_eq!(
        (cleared.tracks, cleared.bars, cleared.changed, cleared.notes),
        ([Tree(None); 4], 2, false, 0)
    );
    assert_eq!([syn_1, syn_2].map(|sound| count(&rig, sound)), [0, 0]);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);

    shift_cancel(&mut rig, 500);

    let back = rig.control.project.patterns[1];
    assert_eq!((back.tracks, back.bars, back.notes), (before, 2, 3));
    assert_eq!([syn_1, syn_2].map(|sound| count(&rig, sound)), [2, 1]);
}

#[test]
fn clear_of_an_empty_pattern_asks_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 5, CLEAR_ROW);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(said(&rig), None);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    shift_cancel(&mut rig, 200);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn clear_of_the_playing_pattern_sends_empty_versions() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 0, 0, &[entered(0, synth, 60)]);
    put(&mut rig, 0, 3, &[entered(4, synth, 60)]);
    on_patterns(&mut rig, 0);
    rig.tap(1_000, Button::Play);
    rig.step(1_010);
    rig.sent();
    versions(&mut rig);

    pick(&mut rig, 50_000, 1, CLEAR_ROW);
    assert_eq!(versions(&mut rig), []);
    rig.tap(60_000, Button::Ok);
    rig.step(60_010);

    assert_eq!(rig.control.project.patterns[0].tracks, [Tree(None); 4]);
    assert_eq!(count(&rig, synth), 0);
    assert_eq!(rig.sent(), []);
    assert_eq!(
        versions(&mut rig),
        four(1, 60_000 + 1_024, [Tree(None); 4], false)
    );
}

#[test]
fn clear_does_nothing_while_a_step_is_held() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    on_patterns(&mut rig, 0);
    rig.press(50, Button::Step(4));

    pick(&mut rig, 100, 2, CLEAR_ROW);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[1].notes, 1);
}

#[test]
fn a_clear_too_big_for_undo_asks_cant_undo() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    let put_in = fill_too_big_for_undo(&mut rig, 3, synth);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 4, CLEAR_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Clear,
            slot: 3,
            count: put_in,
            undoable: false
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Clear pattern 4?", TEXT),
            (&format!("{put_in} notes"), DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(300, Button::Ok);
    rig.step(310);
    assert_eq!(rig.control.project.patterns[3].tracks, [Tree(None); 4]);
    shift_cancel(&mut rig, 400);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_clear_while_recording_joins_the_pass() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    put(&mut rig, 1, 0, &[entered(0, syn_1, 60)]);
    let cleared = rig.control.project.patterns[1].tracks;
    rig.hit(24_000, 0, 100);
    rig.release(25_000, 0);
    on_patterns(&mut rig, 30_000);

    pick(&mut rig, 40_000, 2, CLEAR_ROW);
    rig.tap(50_000, Button::Ok);
    rig.step(50_010);
    assert_eq!(rig.control.project.patterns[1].tracks, [Tree(None); 4]);
    assert_eq!(on(&rig, 0).len(), 1);

    shift_cancel(&mut rig, 60_000);

    assert_eq!(on(&rig, 0), []);
    assert_eq!(rig.control.project.patterns[1].tracks, cleared);
}

/// Delete's line of a pattern's menu.
pub(super) const DELETE_ROW: u64 = 4;

#[test]
fn delete_asks_and_the_ones_after_move_up() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(
        &mut rig,
        1,
        0,
        &[0, 4, 8].map(|sixteenth| entered(sixteenth, synth, 60)),
    );
    on_patterns(&mut rig, 0);
    rig.tap(100, Button::Ok);
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(rig.control.project.list.len(), 18);

    pick(&mut rig, 300, 2, DELETE_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Delete,
            slot: 1,
            count: 3,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Delete pattern 2?", TEXT),
            ("3 notes", DIM),
            ("OK deletes, Cancel keeps", DIM)
        ]
    ));
    rig.tap(400, Button::Ok);
    rig.step(410);

    let project = &rig.control.project;
    assert_eq!(project.list.len(), 17);
    assert_eq!(project.list.slot(1), 2);
    assert_eq!(project.patterns[2].number, 3);
    assert_eq!(project.list.slot(16), 17);
    assert_eq!(rig.control.view.patterns.item, 1);

    // The undo lists 18 again; with the cursor on the 18th, the redo leaves it on the last row.
    shift_cancel(&mut rig, 500);
    rig.control.view.patterns.item = 18;
    shift_cancel(&mut rig, 600);
    assert_eq!(rig.control.view.patterns.item, 17);
}

#[test]
fn deleting_one_of_16_adds_an_empty_pattern_at_the_end() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 5, DELETE_ROW);
    rig.tap(200, Button::Ok);
    rig.step(210);

    let project = &rig.control.project;
    assert_eq!(project.list.len(), 16);
    assert_eq!(project.list.position(4), None);
    assert_eq!(project.list.slot(15), 16);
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
}

#[test]
fn deleting_an_empty_pattern_asks_without_a_count() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 6, DELETE_ROW);

    assert!(asks(
        &mut rig,
        &[
            ("Delete pattern 6?", TEXT),
            ("OK deletes, Cancel keeps", DIM)
        ]
    ));
}

#[test]
fn delete_does_nothing_while_a_step_is_held() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    rig.press(50, Button::Step(4));

    pick(&mut rig, 100, 2, DELETE_ROW);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.list.slot(1), 1);
}

#[test]
fn ok_on_delete_does_nothing_once_the_waiting_switch_is_set() {
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);
    on_patterns(&mut rig, 250_000);
    pick(&mut rig, 260_000, 2, DELETE_ROW);
    rig.sent();
    versions(&mut rig);

    // The switch at 384,100 is set from 383,045 on.
    rig.tap(383_100, Button::Ok);
    rig.step(383_110);

    assert_eq!(rig.control.project.list.position(1), Some(1));
    assert!(rig.control.view.question.is_some());
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn stopped_deleting_the_current_pattern_makes_the_one_at_its_number_current() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let third = &mut rig.control.project.patterns[2];
    (third.bars, third.changed) = (2, true);
    shift_step(&mut rig, 100, 2);
    rig.sent();
    versions(&mut rig);
    on_patterns(&mut rig, 200);

    pick(&mut rig, 300, 3, DELETE_ROW);
    rig.tap(400, Button::Ok);
    rig.step(410);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (3, 3));
    assert!(header_shows(&rig, ["P3", "1/2", "120.0"]));
    assert_eq!(rig.sent(), [message(5, 400, meter(0, 0, 2, FOUR_FOUR))]);
    assert_eq!(
        versions(&mut rig),
        four(6, 400 + 1_024, [Tree(None); 4], false)
    );
    assert_eq!(rig.control.project.patterns[3].bars, 2);

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    shift_step(&mut rig, 100, 15);
    on_patterns(&mut rig, 200);

    pick(&mut rig, 300, 16, DELETE_ROW);
    rig.tap(400, Button::Ok);
    rig.step(410);

    assert_eq!(rig.control.project.list.slot(15), 16);
    assert_eq!(rig.control.project.pattern, 16);
}

#[test]
fn deleting_a_pattern_before_the_playing_one_keeps_the_music() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    shift_step(&mut rig, 100, 4);
    rig.tap(1_000, Button::Play);
    rig.step(1_010);
    rig.sent();
    versions(&mut rig);
    on_patterns(&mut rig, 2_000);

    pick(&mut rig, 3_000, 2, DELETE_ROW);
    rig.tap(4_000, Button::Ok);
    rig.step(4_010);

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    assert_eq!(rig.control.playing, 4);
    assert!(header_shows(&rig, ["P4", "1/1 ▶1", "120.0"]));

    shift_step(&mut rig, 5_000, 3);

    assert_eq!(rig.sent(), []);
    assert_eq!(rig.control.queued, None);
}

#[test]
fn deleting_the_waiting_pattern_cancels_its_switch() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    shift_step(&mut rig, 200_000, 2);
    rig.sent();
    versions(&mut rig);
    on_patterns(&mut rig, 250_000);

    pick(&mut rig, 260_000, 3, DELETE_ROW);
    rig.tap(270_000, Button::Ok);
    rig.step(270_010);

    assert_eq!(
        rig.sent(),
        [message(11, 270_000, MessageKind::Queue { meter: None })]
    );
    assert_eq!(rig.control.queued, None);
    assert!(header_shows(&rig, ["P1", "3/4 ▶3", "120.0"]));
}

#[test]
fn undo_puts_a_deleted_pattern_back_and_takes_the_refill_away() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let kick = rig.control.project.pool.new_synth().unwrap();
    let kept = [0, 4, 8].map(|sixteenth| entered(sixteenth, kick, 60));
    put(&mut rig, 1, 0, &kept);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 2, DELETE_ROW);
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(count(&rig, kick), 0);
    rig.control.view.patterns.item = 0;
    rig.tap(300, Button::Ok);
    rig.step(310);
    let project = &rig.control.project;
    assert_eq!(
        (
            project.list.len(),
            project.list.slot(16),
            project.patterns[17].number
        ),
        (17, 17, 18)
    );

    shift_cancel(&mut rig, 400);

    let project = &rig.control.project;
    let back = project.patterns[1];
    assert_eq!((project.list.slot(1), back.number, back.notes), (1, 2, 3));
    assert_eq!(notes_in(&rig, back.tracks[0]), kept);
    assert_eq!(count(&rig, kick), 3);
    assert_eq!(project.list.position(16), None);
    assert_eq!((project.list.len(), project.list.slot(16)), (17, 17));

    shift_cancel(&mut rig, 500);

    let project = &rig.control.project;
    assert_eq!(project.list.position(1), None);
    assert_eq!((project.list.slot(15), project.list.slot(16)), (16, 17));
    assert_eq!(count(&rig, kick), 0);
}

#[test]
fn a_slot_is_not_handed_out_while_undo_can_bring_it_back() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 2, DELETE_ROW);
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(rig.control.project.list.slot(15), 16);

    rig.control.view.patterns.item = 0;
    rig.tap(300, Button::Ok);
    rig.step(310);

    assert_eq!(rig.control.project.pattern, 17);

    // A tap of step 1 enters a note, a new action, which lets go of the undo.
    rig.tap(400, Button::Step(0));
    rig.tap(500, Button::Ok);
    rig.step(510);

    assert_eq!(rig.control.project.pattern, 1);
    assert_eq!(rig.control.project.patterns[1].number, 19);
}

#[test]
fn a_deleted_patterns_blocks_come_free_once_the_undo_lets_go() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.synth_on(0);
    for track in 0..4 {
        put(&mut rig, 1, track, &[entered(0, synth, 60)]);
    }
    let before = ready(&rig);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 2, DELETE_ROW);
    rig.tap(200, Button::Ok);
    rig.step(210);

    assert_eq!(ready(&rig), before);

    rig.tap(300, Button::Step(0));
    rig.step(310);
    let tapped = versions(&mut rig);
    assert_eq!(tapped.len(), 1);
    rig.applied(tapped[0].number, 320);

    assert_eq!(ready(&rig), before + 3);
}

#[test]
fn a_delete_too_big_for_undo_asks_cant_undo() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    let put_in = fill_too_big_for_undo(&mut rig, 1, synth);
    on_patterns(&mut rig, 0);

    pick(&mut rig, 100, 2, DELETE_ROW);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Delete,
            slot: 1,
            count: put_in,
            undoable: false
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Delete pattern 2?", TEXT),
            (&format!("{put_in} notes"), DIM),
            ("OK deletes, Cancel keeps", DIM)
        ]
    ));
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(rig.control.project.list.slot(1), 2);
    shift_cancel(&mut rig, 300);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn deleting_pattern_1_frees_its_blocks_once_the_undo_lets_go() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.synth_on(0);
    for track in 0..4 {
        put(&mut rig, 0, track, &[entered(0, synth, 60)]);
    }
    let before = ready(&rig);
    on_patterns(&mut rig, 0);

    // CANCEL and COPY last went down on Pattern 1 as far as the project knows, but neither is held.
    pick(&mut rig, 100, 1, DELETE_ROW);
    rig.tap(200, Button::Ok);
    rig.step(210);
    rig.tap(300, Button::Step(0));
    rig.step(310);
    for version in versions(&mut rig) {
        rig.applied(version.number, 320);
    }

    assert_eq!(ready(&rig), before + 3);
}

/// A new project whose Pattern 3 (slot 2) has Kick on steps 1, 5, 9 and 13 of all four tracks,
/// switched to and playing from 1,000, on the Patterns page with its messages and versions taken,
/// and the trees it plays. Its end, at tick 7,680, is at 97,000.
fn playing_3(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [Tree; 4]) {
    let mut rig = Rig::new(queue);
    let kick = rig.control.project.pool.new_synth().unwrap();
    for track in 0..4 {
        put(
            &mut rig,
            2,
            track,
            &[0, 4, 8, 12].map(|sixteenth| entered(sixteenth, kick, 60)),
        );
    }
    shift_step(&mut rig, 100, 2);
    rig.tap(1_000, Button::Play);
    on_patterns(&mut rig, 2_000);
    rig.step(2_020);
    rig.sent();
    versions(&mut rig);
    let played = rig.control.project.patterns[2].tracks;
    (rig, played)
}

/// Pattern 3's Delete on the Patterns page, its question answered with OK at `sample`, stepped
/// past.
fn delete_3(rig: &mut Rig<'_>, sample: u64) {
    pick(rig, sample - 1_000, 3, DELETE_ROW);
    rig.tap(sample, Button::Ok);
    rig.step(sample + 10);
}

#[test]
fn deleting_the_playing_pattern_plays_it_out_then_the_next() {
    let queue = Queue::new();
    let (mut rig, played) = playing_3(&queue);
    let before = ready(&rig);

    delete_3(&mut rig, 20_000);

    assert_eq!(rig.sent(), [message(10, 20_000, waiting(7_680, 1))]);
    assert_eq!(
        versions(&mut rig),
        four(6, 20_000 + 1_024, [Tree(None); 4], true)
    );
    assert_eq!((rig.control.playing, rig.control.queued), (2, Some(3)));
    assert!(header_shows(&rig, ["P3", "1/1 ▶1", "120.0"]));
    let mut rights = [("empty", true); 16];
    rights[2] = ("empty  queued", true);
    assert!(rows_show(&rig, &rights));
    rig.step(96_900);
    assert_eq!(rig.control.player.tree(0), played[0]);

    rig.step(97_100);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (3, 3));
    report(&mut rig, 97_200);
    assert_eq!(ready(&rig), before);
    // The ended pattern names slot 2 for late takes (S1) until SHIFT + PLAY forgets it.
    rig.press(100_000, Button::Shift);
    rig.tap(100_000, Button::Play);
    rig.let_go(100_002, Button::Shift);
    // A tap's change lets go of the undo: the four blocks come free, the tap takes one.
    rig.synth_on(0);
    rig.tap(110_000, Button::Step(0));
    rig.step(110_010);
    report(&mut rig, 110_100);
    assert_eq!(ready(&rig), before + 3);
}

#[test]
fn a_pattern_already_waiting_takes_over_from_the_deleted_one() {
    let queue = Queue::new();
    let (mut rig, _) = playing_3(&queue);
    shift_step(&mut rig, 10_000, 5);
    rig.sent();
    versions(&mut rig);

    delete_3(&mut rig, 20_000);

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    assert_eq!(
        (rig.control.project.pattern, rig.control.queued),
        (5, Some(5))
    );
    assert!(header_shows(&rig, ["P5", "1/1 ▶1", "120.0"]));
}

#[test]
fn hits_into_the_deleted_pattern_go_with_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    shift_step(&mut rig, 100, 2);
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.press(1_000, Button::Rec);
    rig.press(1_000, Button::Play);
    rig.let_go(1_001, Button::Rec);
    rig.let_go(1_001, Button::Play);
    on_patterns(&mut rig, 2_000);

    delete_3(&mut rig, 20_000);
    // One hit before Pattern 3's end at 97,000 and one held across it.
    rig.hit(30_000, 0, 100);
    rig.release(31_000, 0);
    rig.hit(90_000, 0, 100);
    rig.step(95_000);
    picture(&rig.control);
    rig.release(100_000, 0);
    rig.hit(120_000, 0, 100);
    rig.release(121_000, 0);
    rig.step(130_000);
    picture(&rig.control);

    let project = &rig.control.project;
    assert_eq!(project.list.position(2), None);
    assert_eq!(notes_in(&rig, project.patterns[2].tracks[0]).len(), 2);
    assert_eq!(notes_in(&rig, project.patterns[3].tracks[0]).len(), 1);
    assert_eq!(count(&rig, syn_1), 1);
}

#[test]
fn undo_before_the_end_keeps_the_deleted_pattern_playing() {
    let queue = Queue::new();
    let (mut rig, played) = playing_3(&queue);
    delete_3(&mut rig, 20_000);
    rig.sent();
    versions(&mut rig);

    shift_cancel(&mut rig, 30_000);

    assert_eq!(
        rig.sent(),
        [message(15, 30_000, MessageKind::Queue { meter: None })]
    );
    // A press clears "Undo" from the header.
    rig.tap(40_000, Button::Shift);
    rig.step(40_010);
    assert!(header_shows(&rig, ["P3", "1/1 ▶1", "120.0"]));
    let mut rights = [("empty", true); 16];
    rights[2] = ("1 bar  16 notes  playing", false);
    assert!(rows_show(&rig, &rights));
    rig.step(97_100);
    assert_eq!(
        (rig.control.playing, rig.control.player.tree(0)),
        (2, played[0])
    );
}

#[test]
fn undo_after_the_end_only_brings_the_pattern_back() {
    let queue = Queue::new();
    let (mut rig, _) = playing_3(&queue);
    delete_3(&mut rig, 20_000);
    rig.step(97_100);
    rig.sent();
    versions(&mut rig);

    shift_cancel(&mut rig, 100_000);

    assert_eq!(rig.control.project.list.slot(2), 2);
    assert_eq!(rig.sent(), []);
    assert_eq!((rig.control.playing, rig.control.queued), (3, None));
    rig.tap(110_000, Button::Shift);
    rig.step(110_010);
    assert!(header_shows(&rig, ["P4", "1/1 ▶1", "120.0"]));
}

#[test]
fn deleting_the_waiting_one_while_the_deleted_one_plays_out_waits_on_the_next() {
    let queue = Queue::new();
    let (mut rig, _) = playing_3(&queue);
    delete_3(&mut rig, 20_000);
    rig.sent();
    versions(&mut rig);

    delete_3(&mut rig, 40_000);

    assert_eq!(rig.sent(), [message(15, 40_000, waiting(7_680, 1))]);
    assert_eq!(rig.control.queued, Some(4));
    assert!(header_shows(&rig, ["P3", "1/1 ▶1", "120.0"]));
}

#[test]
fn deleting_a_sound_while_a_deleted_pattern_plays_out_counts_only_listed_patterns() {
    let queue = Queue::new();
    let (mut rig, _) = playing_3(&queue);
    let kick = rig.control.project.pool.sounds()[0].number;
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(
        &mut rig,
        4,
        0,
        &[entered(0, kick, 60), entered(4, synth, 60)],
    );
    delete_3(&mut rig, 20_000);
    rig.control.view.question = Some(Question::DeleteSound(kick));

    rig.tap(30_000, Button::Ok);
    rig.step(30_010);

    assert!(rig.control.project.pool.get(kick).is_none());
    // The pattern playing out loses Kick's notes too, but its count left with it.
    let played_out = rig.control.project.patterns[2];
    assert_eq!((played_out.tracks, played_out.notes), ([Tree(None); 4], 0));
    assert_eq!(rig.control.project.patterns[4].notes, 1);
    assert_eq!(count(&rig, synth), 1);
}

#[test]
fn a_redo_that_takes_out_the_waiting_pattern_once_its_switch_is_set_plays_on() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    on_patterns(&mut rig, 150_000);
    pick(&mut rig, 160_000, 2, DELETE_ROW);
    rig.tap(170_000, Button::Ok);
    rig.step(170_010);
    shift_cancel(&mut rig, 180_000);
    shift_step(&mut rig, 200_000, 1);
    assert_eq!(rig.control.queued, Some(1));

    // The switch at 384,100 is set from 383,045 on.
    shift_cancel(&mut rig, 383_100);

    assert_eq!(rig.control.project.list.position(1), None);
    assert_eq!(rig.control.queued, Some(1));
    rig.tap(383_200, Button::Shift);
    rig.step(383_210);
    assert!(header_shows(&rig, ["P1", "4/4 ▶4", "120.0"]));
    rig.step(384_200);
    assert_eq!((rig.control.playing, rig.control.project.pattern), (1, 0));
    assert!(header_shows(&rig, ["P1", "1/4 ▶1", "120.0"]));
}

/// A pass recording from 0 on the Patterns page whose redo took the current pattern out of the
/// list, stepped to 95,610: slot 5 waits for the end at 96,000, no listed pattern plays or waits.
fn current_out_of_the_list(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.press(0, Button::Rec);
    rig.press(0, Button::Play);
    rig.let_go(1, Button::Rec);
    rig.let_go(1, Button::Play);
    on_patterns(&mut rig, 1_000);
    // In the pass's one action Pattern 1, which plays, and slot 5 leave the list; the undo brings
    // both back and slot 5 then waits for the end at 96,000.
    pick(&mut rig, 2_000, 1, DELETE_ROW);
    rig.tap(3_000, Button::Ok);
    rig.step(3_010);
    pick(&mut rig, 4_000, 5, DELETE_ROW);
    rig.tap(5_000, Button::Ok);
    shift_cancel(&mut rig, 10_000);
    shift_step(&mut rig, 20_000, 5);
    assert_eq!(rig.control.queued, Some(5));

    // Once the switch is set the redo takes both out again, the current pattern with them.
    shift_cancel(&mut rig, 95_500);
    // REC off, so the header shows no record dot.
    rig.tap(95_600, Button::Rec);
    rig.step(95_610);
    rig
}

#[test]
fn a_current_pattern_out_of_the_list_shows_p_alone() {
    let queue = Queue::new();
    let mut rig = current_out_of_the_list(&queue);

    let control = &rig.control;
    assert_eq!(control.project.list.position(control.project.pattern), None);
    assert!(header_shows(&rig, ["P", "1/1 ▶1", "120.0"]));
    rig.step(96_100);
    assert_eq!(rig.control.playing, 5);
    assert!(header_shows(&rig, ["P", "1/1 ▶1", "120.0"]));
    // A switch makes a listed pattern current again.
    shift_step(&mut rig, 100_000, 0);
    assert!(header_shows(&rig, ["P1", "1/1 ▶1", "120.0"]));
}

#[test]
fn stopped_a_delete_leaves_a_current_pattern_already_out_of_the_list_alone() {
    let queue = Queue::new();
    let mut rig = current_out_of_the_list(&queue);
    rig.step(96_100);
    // STOP has nothing to take over, so slot 0 stays current.
    rig.tap(100_000, Button::Stop);
    rig.step(100_010);

    pick(&mut rig, 110_000, 1, DELETE_ROW);
    rig.tap(111_000, Button::Ok);
    rig.step(111_010);

    assert_eq!(rig.control.project.list.position(1), None);
    assert_eq!(rig.control.project.pattern, 0);
    assert!(header_shows(&rig, ["P", "1/1", "120.0"]));
}

#[test]
fn a_stand_in_for_a_deleted_waiting_pattern_goes_when_the_playing_one_comes_back() {
    let queue = Queue::new();
    let (mut rig, _, _) = recording(&queue);
    on_patterns(&mut rig, 1_000);
    shift_step(&mut rig, 2_000, 3);
    // In the pass's one action Pattern 1, which plays, leaves the list with slot 3 waiting, then
    // slot 3, now Pattern 3, leaves it too: slot 4, at its number, waits for Pattern 1's end.
    pick(&mut rig, 3_000, 1, DELETE_ROW);
    rig.tap(4_000, Button::Ok);
    rig.step(4_010);
    assert_eq!(rig.control.queued, Some(3));
    pick(&mut rig, 5_000, 3, DELETE_ROW);
    rig.tap(6_000, Button::Ok);
    rig.step(6_010);
    assert_eq!(rig.control.queued, Some(4));

    shift_cancel(&mut rig, 10_000);

    assert_eq!((rig.control.playing, rig.control.queued), (0, None));
    rig.step(96_100);
    assert_eq!(rig.control.playing, 0);
}

#[test]
#[allow(unsafe_code)]
fn an_undo_that_drops_a_stand_in_fits_in_the_room_an_event_keeps() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    for slot in 0..2 {
        for track in 0..4 {
            put(&mut rig, slot, track, &[entered(0, syn_1, 60)]);
        }
    }
    on_patterns(&mut rig, 10_000);
    // In the pass's one action Pattern 2 and Pattern 1, which plays, are cleared, then Pattern 1
    // is deleted: slot 1 waits as its stand-in.
    pick(&mut rig, 20_000, 2, CLEAR_ROW);
    rig.tap(21_000, Button::Ok);
    rig.step(21_010);
    pick(&mut rig, 30_000, 1, CLEAR_ROW);
    rig.tap(31_000, Button::Ok);
    rig.step(31_010);
    pick(&mut rig, 40_000, 1, DELETE_ROW);
    rig.tap(41_000, Button::Ok);
    rig.step(41_010);
    assert_eq!(
        (
            rig.control.playing,
            rig.control.queued,
            rig.control.stand_in
        ),
        (0, Some(1), true)
    );
    versions(&mut rig);
    // SAFETY: the producer lives while no step runs, and the rig takes its own only for a step.
    let mut producer = unsafe { rig.versions.producer() };
    while producer.free() > MAX_VERSIONS_PER_EVENT {
        producer
            .push(Version {
                number: u32::MAX,
                moment: 0,
                track: 0,
                tree: Tree(None),
                queued: false,
            })
            .unwrap();
    }

    shift_cancel(&mut rig, 50_000);

    // Both patterns' four tracks take their notes back, and four empty trees drop the stand-in.
    let sent = versions(&mut rig);
    assert_eq!(
        sent.iter()
            .filter(|version| version.number != u32::MAX)
            .count(),
        12
    );
    assert_eq!((rig.control.playing, rig.control.queued), (0, None));
}

/// A playing project whose Pattern 1 was deleted at 11,000, so slot 1 waits as its stand-in and is
/// the current pattern, with Pattern 3 (slot 2) of `bars_3` bars copied at 100. Slots 1 and 2 have
/// a note, slot 1 in `bars_2` bars.
fn current_stand_in(queue: &Queue<Message, MESSAGE_QUEUE>, bars_2: u16, bars_3: u16) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    for (slot, bars) in [(1, bars_2), (2, bars_3)] {
        rig.control.project.patterns[slot].bars = bars;
        put(&mut rig, slot, 0, &[entered(0, synth, 60)]);
    }
    on_patterns(&mut rig, 0);
    pick(&mut rig, 100, 3, COPY_ROW);
    rig.tap(1_000, Button::Play);
    rig.step(1_010);
    pick(&mut rig, 10_000, 1, DELETE_ROW);
    rig.tap(11_000, Button::Ok);
    rig.step(11_010);
    assert_eq!(
        (rig.control.project.pattern, rig.control.queued),
        (1, Some(1))
    );
    rig
}

#[test]
fn a_paste_that_shortens_the_current_pattern_keeps_the_cursor_inside_it() {
    let queue = Queue::new();
    let mut rig = current_stand_in(&queue, 4, 1);
    rig.control.view.following = false;
    rig.control.view.steps.bar = 3;

    pick(&mut rig, 20_000, 1, PASTE_ROW);
    rig.tap(21_000, Button::Ok);
    rig.step(21_010);

    assert_eq!(rig.control.project.patterns[1].bars, 1);
    assert_eq!(rig.control.view.steps.bar, 0);
}

#[test]
fn an_undo_that_shortens_the_current_pattern_keeps_the_cursor_inside_it() {
    let queue = Queue::new();
    let mut rig = current_stand_in(&queue, 1, 4);
    pick(&mut rig, 20_000, 1, PASTE_ROW);
    rig.tap(21_000, Button::Ok);
    rig.step(21_010);
    assert_eq!(rig.control.project.patterns[1].bars, 4);
    rig.control.view.following = false;
    rig.control.view.steps.bar = 3;

    shift_cancel(&mut rig, 30_000);

    assert_eq!(rig.control.project.patterns[1].bars, 1);
    assert_eq!(rig.control.view.steps.bar, 0);
}

#[test]
fn delete_does_nothing_while_one_pattern_is_listed() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // With every internal number used no empty pattern refills the list.
    rig.control.project.next_number = u16::MAX;
    on_patterns(&mut rig, 0);
    for at in (1..=15).map(|n| n * 1_000) {
        pick(&mut rig, at, 1, DELETE_ROW);
        rig.tap(at + 500, Button::Ok);
        rig.step(at + 510);
        versions(&mut rig);
    }
    assert_eq!(rig.control.project.list.len(), 1);
    let question = Some(Question::Pattern {
        action: PatternAction::Delete,
        slot: 15,
        count: 0,
        undoable: true,
    });
    rig.control.view.question = question;

    rig.tap(20_000, Button::Ok);
    rig.step(20_010);

    assert_eq!(rig.control.project.list.len(), 1);
    assert_eq!(rig.control.view.question, question);
    rig.tap(20_100, Button::Cancel);
    pick(&mut rig, 21_000, 1, DELETE_ROW);
    assert_eq!(rig.control.view.question, None);
}

#[test]
fn a_delete_drops_a_waiting_pattern_already_out_of_the_list() {
    let queue = Queue::new();
    let (mut rig, _) = playing_3(&queue);
    delete_3(&mut rig, 20_000);
    assert_eq!(rig.control.queued, Some(3));
    // No event leaves the waiting pattern out of the list while its switch can change: by hand.
    rig.control.project.list.remove(2);

    pick(&mut rig, 30_000, 5, DELETE_ROW);
    rig.tap(31_000, Button::Ok);
    rig.step(31_010);

    assert_eq!((rig.control.playing, rig.control.queued), (2, None));
}
