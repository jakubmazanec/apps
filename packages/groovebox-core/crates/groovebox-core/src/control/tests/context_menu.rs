//! The context menus. The cell's: OK or SHIFT + OK on a cell with notes opens it over STEP or ROLL,
//! and its eight lines edit the cell's notes, the first four as the NOTE strip edits a held step's
//! (Workflow B, Look). And what the menus of the list rows share, whose lines are actions.

use super::extras::{cell_lines, extras_lines};
use super::library::{on_samples, three_files};
use super::pattern::{count, entered, fill_until, notes_in, put, versions};
use super::patterns::on_patterns;
use super::projects::two_projects;
use super::roll::{at_cell, on_t2, row, taps};
use super::step_view::note_strip;
use super::timing::{playing_4_bars, strip_shows};
use super::*;
use crate::control::context_menu::ContextMenu;
use crate::control::step_view::place_of;
use crate::library::FileId;
use crate::project::{FOUR_FOUR, Signature};
use crate::store::note::Note;
use crate::ui::layout::rect;
use crate::ui::test_pixels::MOVED;
use view::{Cursor, PatternAction, Question, StepCursor};

/// A note of `sound` at `pitch` and velocity 100 in sixteenth `step` of bar `bar` (from 0).
fn soft(bar: u16, step: u16, sound: SoundNumber, pitch: u8) -> Note {
    Note {
        bar,
        velocity: 100,
        ..entered(step, sound, pitch)
    }
}

/// A rig on T2's STEP, as `on_t2` makes it, with a chord of Bass at C3 and E3 at velocity 100 in
/// sixteenth 3 of bar 1 and the cursor on it, in Bass's lane.
fn chord(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [SoundNumber; 3]) {
    let (mut rig, sounds) = on_t2(queue);
    put(
        &mut rig,
        0,
        1,
        &[soft(0, 3, sounds[0], 48), soft(0, 3, sounds[0], 52)],
    );
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 3 * 480,
    };
    (rig, sounds)
}

/// Whether the control part draws the strip as the first four of `lines` and the cell's menu as
/// `lines`, a page's items in a box over whatever lies under it, with the cursor on line `cursor`.
pub(super) fn menu_shows(rig: &Rig<'_>, lines: &[ItemView; 8], cursor: i32) -> bool {
    let mut expected = Screen::new();
    expected.outline_rect(rect(157, 60, 166, 149), LINE);
    for (y, line) in (63..).step_by(18).zip(lines) {
        draw_item(&mut expected, 160, y, 160, line, true, None);
    }
    draw_cursor(&mut expected, 160, 63 + 18 * cursor, 160, 17);
    draw_strip(&mut expected, &[0, 1, 2, 3].map(|line| Some(lines[line])));
    let actual = picture(&rig.control);
    let shows = |x, y| actual.pixel(x, y) == expected.pixel(x, y);
    (157..323).all(|x| (60..209).all(|y| shows(x, y)))
        && (0..WIDTH).all(|x| (STRIP_LINE as usize..HEIGHT).all(|y| shows(x, y)))
}

/// The lines of notes a sixteenth long and with no extras: Pitch and Velocity as given, `position`
/// from their cell.
fn lines<'a>(
    pitch: (&'a str, Bar),
    velocity: (&'a str, Bar),
    position: &'a str,
) -> [ItemView<'a>; 8] {
    cell_lines(
        note_strip(pitch, velocity, "1/16", position),
        extras_lines("Always", ("1", Bar::Fill(1, 8)), "–", "+0"),
    )
}

/// The chord's lines: C3 to E3 at velocity 100, `position` from its cell.
fn chord_lines(position: &str) -> [ItemView<'_>; 8] {
    lines(
        ("C3–E3", Bar::Track),
        ("100", Bar::Fill(100, 127)),
        position,
    )
}

/// The line the open menu's cursor is on.
fn line(rig: &Rig<'_>) -> usize {
    rig.control.view.menu_cursor().unwrap().item
}

/// The velocity and length of each note of the current track.
fn values(rig: &Rig<'_>) -> Vec<(u8, u32)> {
    notes(rig)
        .iter()
        .map(|note| (note.velocity, note.length))
        .collect()
}

#[test]
fn ok_on_a_cell_with_notes_opens_its_menu_on_pitch() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    let before = rig.control.track_tree();

    // - is held from before OK: it stops repeating once the menu opens, where it would lower the
    // pitch.
    rig.press(100, Button::Minus);
    rig.tap(200, Button::Ok);
    rig.let_go(200 + REPEAT_DELAY + 5 * REPEAT_EVERY, Button::Minus);
    rig.step(200 + REPEAT_DELAY + 10 * REPEAT_EVERY);

    assert_eq!(
        rig.control.view.context_menu,
        Some(ContextMenu::Cell {
            from: StepCursor {
                bar: 0,
                place: 3 * 480
            },
            nudge: 0
        })
    );
    assert_eq!(
        rig.control.view.menu_cursor(),
        Some(Cursor { item: 0, scroll: 0 })
    );
    assert_eq!(rig.control.track_tree(), before);
    assert_eq!(
        notes_in(&rig, before),
        [soft(0, 3, bass, 48), soft(0, 3, bass, 52)]
    );
    assert_eq!(count(&rig, bass), 2);
    assert_eq!(versions(&mut rig), []);

    // ROLL at E3: OK opens it on that cell, which holds E3 alone.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    at_cell(&mut rig, 52, 3);
    let before = rig.control.track_tree();

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(
        rig.control.view.context_menu,
        Some(ContextMenu::Cell {
            from: StepCursor {
                bar: 0,
                place: 3 * 480
            },
            nudge: 0
        })
    );
    assert_eq!(
        rig.control.view.menu_cursor(),
        Some(Cursor { item: 0, scroll: 0 })
    );
    assert_eq!(
        rig.control.held_values.map(|held| held.pitch),
        Some((52, 52))
    );
    assert_eq!(rig.control.track_tree(), before);
    assert_eq!(count(&rig, bass), 2);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn the_menu_shows_its_cells_notes() {
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert!(menu_shows(&rig, &chord_lines("+0"), 0));

    // ROLL at E3.
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);
    at_cell(&mut rig, 52, 3);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert!(menu_shows(
        &rig,
        &lines(
            ("E3", Bar::Fill(52, 127)),
            ("100", Bar::Fill(100, 127)),
            "+0"
        ),
        0
    ));
}

#[test]
fn the_arrows_minus_plus_and_the_encoders_edit_it() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    rig.tap(100, Button::Ok);
    rig.step(110);

    // Down twice: Length, where + adds a sixteenth and SHIFT + - takes a fine click off.
    let at = taps(&mut rig, 200, Button::Down, false, 2);
    assert_eq!(line(&rig), 2);
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(values(&rig), [(100, 960), (100, 960)]);
    let at = taps(&mut rig, at, Button::Minus, true, 1);
    assert_eq!(values(&rig), [(100, 930), (100, 930)]);
    assert_eq!(versions(&mut rig).len(), 2);

    // Down past Nudge stays on Nudge, and up past Pitch on Pitch.
    let at = taps(&mut rig, at, Button::Down, false, 6);
    assert_eq!(line(&rig), 7);
    let at = taps(&mut rig, at, Button::Up, false, 8);
    assert_eq!(line(&rig), 0);

    // Left, right and SHIFT + down do nothing.
    let view = rig.control.view;
    let tree = rig.control.track_tree();
    let at = taps(&mut rig, at, Button::Left, false, 1);
    let at = taps(&mut rig, at, Button::Right, false, 1);
    let at = taps(&mut rig, at, Button::Down, true, 1);
    assert_eq!(rig.control.view, view);
    assert_eq!(rig.control.track_tree(), tree);

    // Encoder 2 changes Velocity and puts the menu's cursor on it.
    rig.turn(at, 1, 5);
    rig.step(at + 10);
    assert_eq!(values(&rig), [(105, 930), (105, 930)]);
    assert_eq!(line(&rig), 1);
    versions(&mut rig);

    // - held: a click at its press, after 400 ms another and then one every 50 ms.
    let at = at + 100;
    rig.press(at, Button::Minus);
    rig.step(at + REPEAT_DELAY);
    assert_eq!(values(&rig), [(104, 930), (104, 930)]);
    rig.step(at + REPEAT_DELAY + 1);
    assert_eq!(values(&rig), [(103, 930), (103, 930)]);
    rig.step(at + REPEAT_DELAY + REPEAT_EVERY + 1);
    assert_eq!(values(&rig), [(102, 930), (102, 930)]);
    rig.let_go(at + REPEAT_DELAY + REPEAT_EVERY + 2, Button::Minus);
    rig.step(at + REPEAT_DELAY + 3 * REPEAT_EVERY);
    assert_eq!(values(&rig), [(102, 930), (102, 930)]);
    assert_eq!(versions(&mut rig).len(), 3);
    assert_eq!(count(&rig, bass), 2);
}

#[test]
fn the_name_under_the_menus_cursor_scrolls_from_where_it_landed() {
    // Lengths a tick short of a whole note and a tick past it leave Length no room for its name.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let long = |pitch, length| Note {
        length,
        ..soft(0, 3, bass, pitch)
    };
    put(&mut rig, 0, 1, &[long(48, 7_679), long(52, 7_681)]);
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 3 * 480,
    };
    rig.tap(100, Button::Ok);
    // The Length line in the menu, `scroll` samples after the cursor landed on it or shortened
    // with "…" without.
    let length = |rig: &Rig<'_>, scroll: Option<u64>| {
        let mut expected = Screen::new();
        draw_item(
            &mut expected,
            160,
            99,
            160,
            &ItemView {
                encoder: Some(3),
                name: "Length",
                value: "7679/7680–7681/7680",
                bar: Bar::Track,
                alert: false,
            },
            true,
            scroll,
        );
        let actual = picture(&rig.control);
        (160..320).all(|x| (99..116).all(|y| actual.pixel(x, y) == expected.pixel(x, y)))
    };

    // Down twice lands on Length at sample 211.
    taps(&mut rig, 200, Button::Down, false, 2);
    rig.step(211 + MOVED);
    assert!(length(&rig, Some(MOVED)));
    assert!(!length(&rig, None));
    assert!(rig.step(211 + MOVED + SCROLL_PIXEL));

    // Up leaves it shortened, and Down lands on it again from its start.
    taps(&mut rig, 100_000, Button::Up, false, 1);
    assert!(length(&rig, None));
    taps(&mut rig, 200_000, Button::Down, false, 1);
    rig.step(201_000);
    assert!(length(&rig, Some(201_000 - 200_001)));
}

#[test]
fn position_carries_the_cell_and_the_view_with_the_notes() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let notes = |bar, step| [soft(bar, step, bass, 48), soft(bar, step, bass, 52)];
    put(&mut rig, 0, 1, &notes(0, 15));
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 15 * 480,
    };
    rig.tap(100, Button::Ok);
    let at = taps(&mut rig, 200, Button::Down, false, 3);

    // From bar 1's last sixteenth into bar 2's first, the cursor with them.
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(notes_in(&rig, rig.control.track_tree()), notes(1, 0));
    assert_eq!(rig.control.view.steps, StepCursor { bar: 1, place: 0 });
    assert!(menu_shows(&rig, &chord_lines("+1"), 3));

    // Back twice: the same notes, one before the cell the menu opened on.
    taps(&mut rig, at, Button::Minus, false, 2);
    assert_eq!(notes_in(&rig, rig.control.track_tree()), notes(0, 14));
    assert_eq!(
        rig.control.view.steps,
        StepCursor {
            bar: 0,
            place: 14 * 480
        }
    );
    assert!(menu_shows(&rig, &chord_lines("\u{2212}1"), 3));
    assert_eq!(count(&rig, bass), 2);

    // Onto the view's last column: the view moves a beat.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let last = rig.control.step_columns().1 - 1;
    let before = place_of(last - 1, FOUR_FOUR, 480).unwrap();
    let notes = |at: StepCursor| {
        [
            soft(at.bar, at.place / 480, bass, 48),
            soft(at.bar, at.place / 480, bass, 52),
        ]
    };
    put(&mut rig, 0, 1, &notes(before));
    rig.control.view.steps = before;
    rig.tap(100, Button::Ok);
    rig.turn(200, 3, 1);
    rig.step(210);
    let on_last = place_of(last, FOUR_FOUR, 480).unwrap();
    assert_eq!(notes_in(&rig, rig.control.track_tree()), notes(on_last));
    assert_eq!(rig.control.view.steps, on_last);
    assert_eq!(rig.control.view.step_view.first_tick, 4 * 480);

    // A turn past the pattern's last sixteenth stops there.
    rig.turn(300, 3, 20);
    rig.step(310);
    let end = StepCursor {
        bar: 3,
        place: 15 * 480,
    };
    assert_eq!(notes_in(&rig, rig.control.track_tree()), notes(end));
    assert_eq!(rig.control.view.steps, end);
    assert_eq!(
        rig.control.held_values.map(|held| held.position),
        Some((10, 10))
    );
    assert_eq!(count(&rig, bass), 2);
}

#[test]
fn pitch_on_roll_carries_the_row_and_stops_at_the_ends() {
    // E3 under a top row of F#3: 3 up is G3, and the top row moves up to keep it on screen with a
    // row above it, as an arrow up there would.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(&mut rig, 0, 1, &[entered(3, bass, 52)]);
    at_cell(&mut rig, 52, 3);
    rig.control.view.roll.top = 54;
    rig.tap(100, Button::Ok);
    rig.turn(200, 0, 3);
    rig.step(210);
    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(3, bass, 55)]
    );
    assert_eq!(row(&rig), (55, 56));
    assert_eq!(line(&rig), 0);

    // F#9 up 5 stops at G9, and C#-1 down 5 at C-1, the row with it.
    for (pitch, clicks, to, top) in [(126, 5, 127, 127), (1, -5, 0, 15)] {
        let queue = Queue::new();
        let (mut rig, [bass, ..]) = on_t2(&queue);
        put(&mut rig, 0, 1, &[entered(3, bass, pitch)]);
        at_cell(&mut rig, pitch, 3);
        rig.tap(100, Button::Ok);
        rig.turn(200, 0, clicks);
        rig.step(210);
        assert_eq!(
            notes_in(&rig, rig.control.track_tree()),
            [entered(3, bass, to)],
            "from {pitch}"
        );
        assert_eq!(row(&rig), (to, top), "from {pitch}");
    }
}

#[test]
fn on_roll_the_menu_edits_only_its_rows_note_of_a_chord() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    at_cell(&mut rig, 52, 3);
    rig.tap(100, Button::Ok);

    rig.turn(200, 1, 1);
    rig.step(210);
    rig.turn(300, 3, 1);
    rig.step(310);

    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [
            soft(0, 3, bass, 48),
            Note {
                velocity: 101,
                ..soft(0, 4, bass, 52)
            }
        ]
    );
    assert_eq!(count(&rig, bass), 2);
}

#[test]
fn a_moved_note_hops_over_the_one_it_would_land_on() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let moved = soft(0, 3, bass, 52);
    put(&mut rig, 0, 1, &[moved, entered(3, bass, 53)]);
    at_cell(&mut rig, 52, 3);
    rig.tap(100, Button::Ok);

    taps(&mut rig, 200, Button::Plus, false, 1);

    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(3, bass, 53), Note { pitch: 54, ..moved }]
    );
    assert_eq!(count(&rig, bass), 2);
    assert_eq!(row(&rig).0, 54);
}

#[test]
fn pitch_hops_over_a_taken_pitch() {
    // ROLL's menu on C4 of a chord of C4 and E4: four clicks up pass E4 and land on F4.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(
        &mut rig,
        0,
        1,
        &[soft(0, 3, bass, 60), soft(0, 3, bass, 64)],
    );
    at_cell(&mut rig, 60, 3);
    rig.tap(100, Button::Ok);

    rig.turn(200, 0, 4);
    rig.step(210);

    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [soft(0, 3, bass, 64), soft(0, 3, bass, 65)]
    );
    assert_eq!(
        rig.control.held_values.map(|held| held.pitch),
        Some((65, 65))
    );
    assert_eq!(row(&rig).0, 65);
    assert_eq!(count(&rig, bass), 2);
}

#[test]
fn cancel_closes_the_menu_on_its_cell() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    rig.tap(100, Button::Ok);
    rig.turn(200, 3, 2);
    rig.step(210);
    let moved = [soft(0, 5, bass, 48), soft(0, 5, bass, 52)];
    assert_eq!(notes_in(&rig, rig.control.track_tree()), moved);
    versions(&mut rig);
    let view = rig.control.view;

    // SHIFT + CANCEL is taken: nothing changes and the menu stays.
    rig.press(300, Button::Shift);
    rig.tap(310, Button::Cancel);
    rig.let_go(320, Button::Shift);
    rig.step(330);
    assert_eq!(rig.control.view, view);
    assert_eq!(notes_in(&rig, rig.control.track_tree()), moved);

    // A tap closes it with the cursor on the cell the notes moved to, and removes none.
    rig.tap(400, Button::Cancel);
    rig.step(410);
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(
        rig.control.view.steps,
        StepCursor {
            bar: 0,
            place: 5 * 480
        }
    );
    assert_eq!(notes_in(&rig, rig.control.track_tree()), moved);
    assert_eq!(count(&rig, bass), 2);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn closing_the_menu_ends_held_repeats() {
    // Down held through the CANCEL that closes the menu would repeat on STEP into Sub's lane.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = chord(&queue);
    rig.tap(100, Button::Ok);
    rig.press(200, Button::Down);
    rig.tap(300, Button::Cancel);
    rig.step(200 + REPEAT_DELAY + 5 * REPEAT_EVERY);

    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.track().selected_sound, Some(bass));
    assert_eq!(rig.control.cursor_lane(), 0);
}

#[test]
fn the_menu_stops_following_and_play_follows_once_it_closes() {
    // Bar 2 starts at sample 96,100 and bar 4 at 288,100. STEP's 55 columns show bar 4's eighth
    // sixteenth, cell 55, only once the view moves a beat.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let syn_1 = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(7, syn_1, 60)]);
    rig.menu(120, 0);
    rig.step(130);
    rig.control.view.steps.place = 7 * 480;
    assert!(rig.control.view.following);

    rig.tap(1_000, Button::Ok);
    rig.step(1_010);
    assert!(!rig.control.view.following);
    assert!(rig.control.view.context_menu.is_some());

    // The music in bar 2: the cursor and the step buttons stay on bar 1, and the menu edits it.
    let at_1 = StepCursor {
        bar: 0,
        place: 7 * 480,
    };
    rig.step(100_000);
    assert_eq!(rig.control.cursor_at(100_000), at_1);
    assert!(rig.lit().contains(&step(7)));
    rig.turn(100_100, 1, -10);
    rig.step(100_110);
    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [Note {
            velocity: 117,
            ..entered(7, syn_1, 60)
        }]
    );

    // PLAY follows again, and bar 1 stays while the menu is open, the view too as bar 4 plays.
    rig.tap(100_200, Button::Play);
    rig.step(100_210);
    assert!(rig.control.view.following);
    assert_eq!(rig.control.cursor_at(100_210), at_1);
    rig.step(288_200);
    assert_eq!(rig.control.cursor_at(288_200), at_1);
    assert_eq!(rig.control.view.step_view.first_tick, 0);
    assert!(rig.control.view.context_menu.is_some());

    // CANCEL: the cursor is in the bar playing, and the view moves to show it.
    rig.tap(288_300, Button::Cancel);
    rig.step(288_310);
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(
        rig.control.cursor_at(288_310),
        StepCursor {
            bar: 3,
            place: 7 * 480
        }
    );
    assert_eq!(rig.control.view.step_view.first_tick, 4 * 480);
}

#[test]
fn the_menu_takes_the_controls_a_picker_takes() {
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);
    rig.tap(100, Button::Ok);
    // The notes a grid step from the cell it opened on, which OK would lose by opening it again.
    let at = taps(&mut rig, 200, Button::Down, false, 3);
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    versions(&mut rig);
    let menu = |rig: &Rig<'_>| {
        (
            rig.control.view.context_menu,
            rig.control.view.menu_cursor(),
        )
    };
    let open = menu(&rig);
    let view = rig.control.view;
    let tree = rig.control.track_tree();
    rig.sent();

    for (sample, button) in (at..).step_by(100).zip([
        Button::T3,
        Button::Menu,
        Button::Page,
        Button::Roll,
        Button::PadsKeys,
        Button::Tempo,
        Button::Copy,
        Button::Step(0),
        Button::Push(0),
        Button::Ok,
    ]) {
        rig.tap(sample, button);
    }
    rig.step(at + 2_000);

    assert_eq!(rig.control.view, view);
    assert_eq!(rig.control.project.track, 1);
    assert_eq!(rig.track().mode, PadMode::Pads);
    assert_eq!(rig.control.settings.get(METRONOME.id), 0);
    assert_eq!(rig.control.track_tree(), tree);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);

    // PLAY, STOP and REC act, and SHIFT + T1 mutes T1, the menu staying open.
    rig.tap(10_000, Button::Play);
    rig.step(10_010);
    assert!(rig.control.player.run().is_some());
    rig.tap(20_000, Button::Stop);
    rig.step(20_010);
    assert!(rig.control.player.run().is_none());
    // SHIFT + PLAY too, which a list row's menu takes.
    taps(&mut rig, 21_000, Button::Play, true, 1);
    assert!(rig.control.player.run().is_some());
    rig.tap(22_000, Button::Stop);
    rig.step(22_010);
    rig.tap(30_000, Button::Rec);
    rig.step(30_010);
    assert!(matches!(rig.control.rec, Rec::Armed(_)));
    rig.press(40_000, Button::Shift);
    rig.tap(40_010, Button::T1);
    rig.let_go(40_020, Button::Shift);
    rig.step(40_030);
    assert!(rig.control.project.tracks[0].muted());
    assert_eq!(menu(&rig), open);

    // Under PADS/KEYS, which the menu takes, an arrow, - or + is taken and does not repeat.
    rig.press(50_000, Button::PadsKeys);
    rig.press(50_010, Button::Up);
    rig.tap(50_020, Button::Plus);
    rig.step(50_010 + REPEAT_DELAY + 5 * REPEAT_EVERY);
    rig.let_go(81_220, Button::Up);
    rig.let_go(81_230, Button::PadsKeys);
    rig.step(70_000 + REPEAT_DELAY);
    assert_eq!(menu(&rig), open);
    assert_eq!(rig.control.track_tree(), tree);
    assert_eq!(rig.track().mode, PadMode::Pads);
}

#[test]
fn a_pad_sounds_but_selects_and_edits_nothing_while_the_menu_is_open() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    // The chord, with step 1 held on Bass's C4 in sixteenth 0 before OK.
    let notes = [
        entered(0, bass, 60),
        soft(0, 3, bass, 48),
        soft(0, 3, bass, 52),
    ];
    put(&mut rig, 0, 1, &notes);
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 3 * 480,
    };
    rig.press(50, Button::Step(0));
    rig.tap(100, Button::Ok);
    rig.step(110);
    rig.sent();
    let view = rig.control.view;

    // Pad 2 sounds Sub, which it neither selects nor adds under the held step.
    rig.hit(200, 1, 100);
    rig.release(205, 1);
    rig.step(210);
    let sent = rig.sent();
    assert!(matches!(
        sent[0].kind,
        MessageKind::NoteOn { sound, .. } if sound == sub
    ));
    assert_eq!(rig.track().selected_sound, Some(bass));
    assert_eq!(rig.control.view, view);
    assert_eq!(notes_in(&rig, rig.control.track_tree()), notes);
    assert_eq!(versions(&mut rig), []);

    // The menu's values are its cell's, not the held step's.
    assert!(menu_shows(&rig, &chord_lines("+0"), 0));

    // While recording the hit is recorded.
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.press(1_000, Button::Rec);
    rig.press(1_000, Button::Play);
    rig.let_go(1_001, Button::Rec);
    rig.let_go(1_001, Button::Play);
    rig.step(1_002);
    assert_eq!(rig.control.rec, Rec::On);
    rig.hit(6_000, 1, 100);
    rig.release(7_000, 1);
    rig.step(7_128);
    assert!(
        notes_in(&rig, rig.control.track_tree())
            .iter()
            .any(|note| note.sound == sub)
    );
    assert_eq!(rig.track().selected_sound, Some(bass));
}

#[test]
fn a_turn_in_the_menu_under_the_reserve_changes_nothing() {
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);
    rig.tap(100, Button::Ok);
    let at = taps(&mut rig, 200, Button::Down, false, 1);
    fill_until(&rig, RESERVE - 1);
    let before = rig.control.track_tree();

    taps(&mut rig, at, Button::Plus, false, 1);

    assert_eq!(rig.control.track_tree(), before);
    assert_eq!(versions(&mut rig), []);
    let message = rig.control.message.unwrap();
    assert_eq!(message.text.as_str(), "Not enough memory");
    assert_eq!(message.color, RECORD);
}

#[test]
fn the_cells_menu_draws_eight_lines_as_a_pages_items() {
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);

    rig.tap(100, Button::Ok);
    rig.step(110);

    let screen = picture(&rig.control);
    assert!(outlined(&screen, 157, 60, 166, 149, LINE));
    assert!(outlined(&screen, 159, 62, 162, 19, ACCENT));
    // Black inside, over STEP's lane lines, which show outside it.
    assert!(filled(&screen, 158..=158, 61..=207, BACKGROUND));
    assert_eq!(screen.pixel(156, 100), FAINT);
    // The lines numbered as a page's items from (160, 63) 18 px apart; the strip shows the first
    // four.
    assert!(menu_shows(&rig, &chord_lines("+0"), 0));
}

#[test]
fn shift_ok_opens_the_menu_ok_opens() {
    for shift in [false, true] {
        let queue = Queue::new();
        let (mut rig, _) = chord(&queue);
        let before = rig.control.track_tree();
        if shift {
            rig.press(100, Button::Shift);
        }

        rig.tap(200, Button::Ok);
        rig.step(210);

        let opened = Some(ContextMenu::Cell {
            from: StepCursor {
                bar: 0,
                place: 1_440,
            },
            nudge: 0,
        });
        assert_eq!(rig.control.view.context_menu, opened, "{shift}");
        assert_eq!(rig.control.track_tree(), before, "{shift}");
        assert_eq!(versions(&mut rig), [], "{shift}");
        if !shift {
            continue;
        }

        // SHIFT is still held: an arrow does nothing and + is a fine click.
        rig.tap(300, Button::Down);
        rig.step(310);
        assert_eq!(line(&rig), 0);
        rig.control.view.move_in_menu(2);
        rig.tap(400, Button::Plus);
        rig.step(410);
        assert_eq!(values(&rig), [(100, 510), (100, 510)]);
        assert_eq!(rig.control.view.context_menu, opened);
    }
}

#[test]
fn shift_ok_does_nothing_without_a_target() {
    // An empty cell, where OK alone adds a note.
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    taps(&mut rig, 100, Button::Ok, true, 1);
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(notes(&rig), []);
    assert_eq!(versions(&mut rig), []);

    // The menu open on Length, its notes a grid step from the cell it opened on, which opening it
    // again would lose.
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);
    rig.tap(100, Button::Ok);
    rig.turn(200, 3, 1);
    rig.step(210);
    rig.control.view.move_in_menu(2);
    let view = rig.control.view;
    taps(&mut rig, 300, Button::Ok, true, 1);
    assert_eq!(rig.control.view, view);

    // A picker or a question over the chord's cell.
    for (picker, question) in [
        (Some((Picker::Sound, Cursor { item: 0, scroll: 0 })), None),
        (None, Some(Question::RemoveUnused)),
    ] {
        let queue = Queue::new();
        let (mut rig, _) = chord(&queue);
        rig.control.view.picker = picker;
        rig.control.view.question = question;
        rig.step(10);
        let view = rig.control.view;
        taps(&mut rig, 100, Button::Ok, true, 1);
        assert_eq!(rig.control.view, view);
    }

    for held in [Button::Menu, Button::Page, Button::Tempo] {
        let queue = Queue::new();
        let (mut rig, _) = chord(&queue);
        rig.press(50, held);
        taps(&mut rig, 100, Button::Ok, true, 1);
        assert_eq!(rig.control.view.context_menu, None, "{held:?}");
        assert_eq!(rig.control.tapped, 0, "{held:?}");
    }
}

#[test]
fn the_menu_opens_on_the_line_used_last() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(
        &mut rig,
        0,
        1,
        &[soft(0, 0, bass, 48), soft(0, 1, bass, 48)],
    );
    rig.tap(100, Button::Ok);
    let at = taps(&mut rig, 200, Button::Down, false, 5);
    let at = taps(&mut rig, at, Button::Cancel, false, 1);

    // The next cell.
    let at = taps(&mut rig, at, Button::Right, false, 1);
    let at = taps(&mut rig, at, Button::Ok, false, 1);
    assert_eq!(line(&rig), 5);

    rig.turn(at, 1, 1);
    rig.step(at + 5);
    assert_eq!(line(&rig), 1);
    let at = taps(&mut rig, at + 10, Button::Cancel, false, 1);

    // It opens on Velocity while + is held from before, which stops repeating.
    rig.press(at, Button::Plus);
    rig.tap(at + 10, Button::Ok);
    rig.step(at + REPEAT_DELAY + 5 * REPEAT_EVERY);
    assert_eq!(line(&rig), 1);
    assert_eq!(values(&rig), [(100, 480), (101, 480)]);
}

#[test]
fn page_does_nothing_in_the_menu_or_under_a_held_step() {
    let queue = Queue::new();
    let (mut rig, _) = chord(&queue);
    rig.tap(100, Button::Ok);
    rig.step(110);
    let view = rig.control.view;
    rig.press(200, Button::Page);
    rig.step(210);
    assert!(rig.control.tiles().is_none());
    rig.let_go(220, Button::Page);
    rig.step(230);
    assert_eq!(rig.control.view, view);

    // On STEP and on SOUND, where PAGE alone shows the pages' tiles.
    for screen in [0, 2] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        rig.synth_on(0);
        rig.tap(10, Button::Step(0));
        rig.menu(50, screen);
        rig.press(100, Button::Step(0));

        rig.press(200, Button::Page);
        rig.step(210);
        assert!(
            strip_shows(
                &rig.control,
                &note_strip(
                    ("C4", Bar::Fill(60, 127)),
                    ("127", Bar::Fill(127, 127)),
                    "1/16",
                    "+0"
                )
            ),
            "{screen}"
        );
        assert!(rig.control.tiles().is_none(), "{screen}");

        // A step pressed meanwhile joins the held ones.
        rig.press(220, Button::Step(4));
        rig.step(230);
        assert_eq!(
            rig.control
                .held_steps()
                .map(|(step, _)| step)
                .collect::<Vec<_>>(),
            [0, 4],
            "{screen}"
        );
    }
}

#[test]
fn a_held_step_does_not_count_in_the_menu() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    put(&mut rig, 0, 0, &[at(0, 0)]);
    rig.press(50, Button::Step(0));
    rig.tap(100, Button::Ok);
    let at_velocity = taps(&mut rig, 200, Button::Down, false, 1);

    // Outside the menu - would nudge the held note.
    taps(&mut rig, at_velocity, Button::Minus, false, 1);

    assert_eq!(
        notes(&rig),
        [Note {
            velocity: 126,
            ..at(0, 0)
        }]
    );
}

#[test]
fn shift_ok_on_a_row_opens_its_menu() {
    let queue = Queue::new();
    let mut files = three_files().to_vec();
    files.push(("projects/2/project", std::vec![1, 2, 3]));
    let mut rig = on_samples(&queue, &files);
    let syn_1 = rig.synth_on(0);
    // Syn 2 on no pad, which Remove unused asks about.
    rig.control.project.pool.new_synth().unwrap();
    on_patterns(&mut rig, 100);

    // Each screen's step under MENU, and down from the row it lands on: PATTERN on New, PROJECT on
    // the open Project 1, POOL on the selected Syn 1 and SAMPLES on drums/.
    for (at, screen, down, opened) in [
        (1_000, 8, 2, ContextMenu::Pattern(1)),
        (2_000, 6, 1, ContextMenu::Project(2)),
        (3_000, 5, 0, ContextMenu::Sound(syn_1)),
        (4_000, 9, 1, ContextMenu::File(FileId(0))),
    ] {
        rig.menu(at, screen);
        taps(&mut rig, at + 10, Button::Down, false, down);
        rig.sent();
        taps(&mut rig, at + 100, Button::Ok, true, 1);
        assert_eq!(rig.control.view.context_menu, Some(opened));
        // Bass.wav's preview stops.
        assert_eq!(
            rig.sent()
                .iter()
                .map(|message| message.kind)
                .collect::<Vec<_>>(),
            if screen == 9 {
                std::vec![MessageKind::StopPreview]
            } else {
                Vec::new()
            }
        );
        taps(&mut rig, at + 200, Button::Cancel, false, 1);
        assert_eq!(rig.control.view.context_menu, None);
    }

    // Up from there: New, New, Remove unused, drums/ and, once OK went into it, "..".
    for (at, screen, up) in [
        (5_000, 8, 2),
        (6_000, 6, 1),
        (7_000, 5, 1),
        (8_000, 9, 1),
        (9_000, 9, 0),
    ] {
        rig.menu(at, screen);
        taps(&mut rig, at + 10, Button::Up, false, up);
        if at == 9_000 {
            taps(&mut rig, at + 50, Button::Ok, false, 1);
            assert_eq!(rig.control.view.samples.on, Some(samples::Row::Up));
        }
        let view = rig.control.view;
        taps(&mut rig, at + 100, Button::Ok, true, 1);
        assert_eq!(rig.control.view, view);
    }
    assert_eq!(rig.control.project.list.len(), 16);
    assert!(rig.control.switch.is_none());
}

#[test]
fn a_row_menu_ignores_the_other_controls() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    // A note that SHIFT + CANCEL would take back.
    rig.tap(10, Button::Step(4));
    on_patterns(&mut rig, 100);
    let at = taps(&mut rig, 200, Button::Down, false, 2);
    let at = taps(&mut rig, at, Button::Ok, false, 1);
    let mut at = taps(&mut rig, at, Button::Down, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(1)));
    assert_eq!(line(&rig), 1);
    let view = rig.control.view;
    rig.sent();
    versions(&mut rig);

    for (button, shift) in [
        (Button::Minus, false),
        (Button::Plus, false),
        (Button::Left, false),
        (Button::Right, false),
        (Button::Down, true),
        (Button::Push(0), false),
        (Button::Push(1), false),
        (Button::Push(2), false),
        (Button::Push(3), false),
        (Button::Page, false),
        (Button::Cancel, true),
        (Button::Play, true),
        (Button::Ok, true),
    ] {
        at = taps(&mut rig, at, button, shift, 1);
        assert_eq!(rig.control.view, view, "{button:?}");
    }
    for encoder in 0..4 {
        rig.turn(at, encoder, 1);
        at += 10;
    }
    rig.press(at, Button::Page);
    rig.step(at + 1);

    assert_eq!(rig.control.view, view);
    assert!(rig.control.tiles().is_none());
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn each_kind_of_menu_keeps_its_own_line() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    on_patterns(&mut rig, 100);
    let at = taps(&mut rig, 200, Button::Down, false, 1);
    let at = taps(&mut rig, at, Button::Ok, false, 1);
    let at = taps(&mut rig, at, Button::Down, false, 1);
    taps(&mut rig, at, Button::Cancel, false, 1);

    // PROJECT opens on Project 1, whose menu is left on Delete.
    rig.menu(1_000, 6);
    let at = taps(&mut rig, 1_010, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Project(1)));
    assert_eq!(line(&rig), 0);
    let at = taps(&mut rig, at, Button::Down, false, 2);
    taps(&mut rig, at, Button::Cancel, false, 1);

    rig.menu(2_000, 8);
    let at = taps(&mut rig, 2_010, Button::Down, false, 1);
    let at = taps(&mut rig, at, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(1)));
    assert_eq!(line(&rig), 1);
    taps(&mut rig, at, Button::Cancel, false, 1);

    // New opens Project 5.
    rig.menu(3_000, 6);
    let at = taps(&mut rig, 3_010, Button::Up, false, 1);
    taps(&mut rig, at, Button::Ok, false, 1);
    rig.finish(4_000);
    assert_eq!(rig.control.project_number, 5);
    rig.menu(5_000, 6);
    let at = taps(&mut rig, 5_010, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Project(5)));
    assert_eq!(line(&rig), 0);
    taps(&mut rig, at, Button::Cancel, false, 1);
    on_patterns(&mut rig, 6_000);
    let at = taps(&mut rig, 6_100, Button::Down, false, 1);
    taps(&mut rig, at, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(0)));
    assert_eq!(line(&rig), 0);
}

#[test]
fn a_menu_left_on_delete_asks_first() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    // A 17th pattern, as a delete of one of 16 keeps the list's length.
    let at = taps(&mut rig, 100, Button::Ok, false, 1);
    let at = taps(&mut rig, at, Button::Down, false, 3);
    let at = taps(&mut rig, at, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(2)));
    let at = taps(&mut rig, at, Button::Down, false, 4);
    let at = taps(&mut rig, at, Button::Cancel, false, 1);

    let at = taps(&mut rig, at, Button::Up, false, 1);
    taps(&mut rig, at, Button::Ok, false, 2);

    assert_eq!(
        rig.control.view.question,
        Some(Question::Pattern {
            action: PatternAction::Delete,
            slot: 1,
            count: 0,
            undoable: true
        })
    );
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.control.project.list.len(), 17);
}

#[test]
fn a_row_menus_action_ends_held_repeats() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_patterns(&mut rig, 0);
    let at = taps(&mut rig, 100, Button::Down, false, 1);
    let at = taps(&mut rig, at, Button::Ok, false, 1);

    // Down onto Copy stays held: the list's cursor does not move once OK there closes the menu.
    rig.press(at, Button::Down);
    rig.tap(at + 10, Button::Ok);
    rig.step(at + REPEAT_DELAY + 5 * REPEAT_EVERY);

    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)));
    assert_eq!(rig.control.view.patterns.item, 1);
}

#[test]
fn a_row_menu_lets_the_bar_follow_and_ends_the_action() {
    // Bar 2 starts at sample 96,100.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.menu(1_000, 6);
    taps(&mut rig, 1_010, Button::Ok, false, 1);
    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Project(1)));
    assert_eq!(rig.control.shown_bar(1_020), 0);

    rig.step(100_000);

    assert_eq!(rig.control.shown_bar(100_000), 1);
    assert!(!rig.control.going());
}

/// A rig on T1's STEP at grid `grid` with Syn 1 on pad 1 and selected, and Syn 1's note at C4 as a
/// tap enters it, put at a bar and a place.
fn on_t1(
    queue: &Queue<Message, MESSAGE_QUEUE>,
    grid: i32,
) -> (Rig<'_>, SoundNumber, impl Fn(u16, u16) -> Note) {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    rig.control.project.tracks[0].set(GRID.id, grid);
    (rig, syn_1, move |bar, place| Note {
        bar,
        place,
        ..entered(0, syn_1, 60)
    })
}

/// The notes of the current track.
fn notes(rig: &Rig<'_>) -> Vec<Note> {
    notes_in(rig, rig.control.track_tree())
}

#[test]
fn position_moves_held_notes_a_grid_step_a_click() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 120);
    put(&mut rig, 0, 0, &[at(0, 480), at(0, 600)]);
    rig.press(10, Button::Step(1));
    let position = |rig: &Rig<'_>| rig.control.held_values.map(|held| held.position);

    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [at(0, 600), at(0, 720)]);
    assert_eq!(position(&rig), Some((1, 1)));

    rig.turn(40, 3, 3);
    rig.step(50);
    assert_eq!(notes(&rig), [at(0, 960), at(0, 1_080)]);
    assert_eq!(position(&rig), Some((4, 4)));

    // The held step still stands for both.
    rig.turn(60, 1, -10);
    rig.step(70);
    assert_eq!(
        notes(&rig)
            .iter()
            .map(|note| note.velocity)
            .collect::<Vec<_>>(),
        [117, 117]
    );
}

#[test]
fn position_follows_its_notes_across_a_bar_line() {
    // 7/8 at 1/8T: 11 grid positions a bar, the last at 6,400 and 320 ticks long.
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 640);
    rig.control.project.patterns[0].bars = 2;
    rig.control.project.signature = Signature { beats: 7, unit: 8 };
    put(&mut rig, 0, 0, &[at(0, 6_400)]);
    // Step 14 stands for 6,240 to 6,720.
    rig.press(10, Button::Step(13));

    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [at(1, 0)]);

    rig.turn(40, 3, 1);
    rig.step(50);
    assert_eq!(notes(&rig), [at(1, 640)]);
    assert_eq!(
        rig.control.held_values.map(|held| held.position),
        Some((2, 2))
    );
    rig.turn(60, 1, -10);
    rig.step(70);
    assert_eq!(
        notes(&rig),
        [Note {
            velocity: 117,
            ..at(1, 640)
        }]
    );
}

#[test]
fn position_stops_where_a_held_step_reaches_the_patterns_end() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 120);
    put(&mut rig, 0, 0, &[at(0, 7_560)]);
    // Step 16 stands for the bar's last 480 ticks.
    rig.press(10, Button::Step(15));

    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [at(0, 7_560)]);
    assert_eq!(versions(&mut rig), []);

    rig.turn(40, 3, -1);
    rig.step(50);
    assert_eq!(notes(&rig), [at(0, 7_440)]);
}

#[test]
fn length_moves_a_grid_step_a_click_and_a_sixteenth_of_it_with_shift() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 120);
    put(
        &mut rig,
        0,
        0,
        &[Note {
            length: 120,
            ..at(0, 0)
        }],
    );
    rig.press(10, Button::Step(0));
    let length = |rig: &Rig<'_>| notes(rig)[0].length;
    let shifted = |rig: &mut Rig<'_>, sample| {
        rig.press(sample, Button::Shift);
        rig.turn(sample + 1, 2, 1);
        rig.let_go(sample + 2, Button::Shift);
        rig.step(sample + 10);
    };

    rig.turn(20, 2, 1);
    rig.step(30);
    assert_eq!(length(&rig), 240);
    // A sixteenth of 120 is 7.5, rounded up.
    shifted(&mut rig, 40);
    assert_eq!(length(&rig), 248);

    rig.control.project.tracks[0].set(GRID.id, 640);
    rig.turn(60, 2, 1);
    rig.step(70);
    assert_eq!(length(&rig), 888);
    shifted(&mut rig, 80);
    assert_eq!(length(&rig), 928);
}

#[test]
fn the_menu_moves_its_cell_a_grid_step() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 240);
    put(&mut rig, 0, 0, &[at(0, 240)]);
    rig.control.view.steps = StepCursor { bar: 0, place: 240 };
    rig.tap(100, Button::Ok);
    let at_position = taps(&mut rig, 200, Button::Down, false, 3);

    taps(&mut rig, at_position, Button::Plus, false, 1);

    assert_eq!(notes(&rig), [at(0, 480)]);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, place: 480 });
    assert!(menu_shows(
        &rig,
        &lines(
            ("C4", Bar::Fill(60, 127)),
            ("127", Bar::Fill(127, 127)),
            "+1"
        ),
        3
    ));
}

#[test]
fn held_steps_that_share_notes_edit_them_once() {
    let queue = Queue::new();
    let (mut rig, syn_1, at) = on_t1(&queue, 120);
    put(&mut rig, 0, 0, &[at(0, 480), at(0, 1_000)]);
    // Step 2 and its note move to 840, where its 480 ticks reach the note at 1,000.
    rig.press(10, Button::Step(1));
    rig.turn(20, 3, 3);
    rig.step(30);
    assert_eq!(notes(&rig), [at(0, 840), at(0, 1_000)]);
    assert_eq!(rig.control.held[1], StepCursor { bar: 0, place: 840 });

    // Step 3's sixteenth holds the note at 1,000 as well.
    rig.press(40, Button::Step(2));
    rig.turn(50, 1, -10);
    rig.step(60);

    let soft = |place| Note {
        velocity: 117,
        ..at(0, place)
    };
    assert_eq!(notes(&rig), [soft(840), soft(1_000)]);
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn position_moves_only_the_grabbed_notes() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    let d4 = |place| Note {
        pitch: 62,
        ..at(0, place)
    };
    put(&mut rig, 0, 0, &[at(0, 0), d4(480)]);
    rig.press(10, Button::Step(0));

    // D4, which C4 passes, stays where it is.
    rig.turn(20, 3, 1);
    rig.step(30);
    rig.turn(40, 3, 1);
    rig.step(50);
    assert_eq!(notes(&rig), [d4(480), at(0, 960)]);

    rig.turn(60, 1, -10);
    rig.step(70);
    assert_eq!(
        notes(&rig),
        [
            d4(480),
            Note {
                velocity: 117,
                ..at(0, 960)
            }
        ]
    );
}

#[test]
fn the_menu_moves_only_its_notes() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    let d4 = |place| Note {
        pitch: 62,
        ..at(0, place)
    };
    put(&mut rig, 0, 0, &[at(0, 0), d4(480)]);
    rig.tap(100, Button::Ok);
    let at_position = taps(&mut rig, 200, Button::Down, false, 3);

    taps(&mut rig, at_position, Button::Plus, false, 2);

    assert_eq!(notes(&rig), [d4(480), at(0, 960)]);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, place: 960 });
    assert!(menu_shows(
        &rig,
        &lines(
            ("C4", Bar::Fill(60, 127)),
            ("127", Bar::Fill(127, 127)),
            "+2"
        ),
        3
    ));
}

#[test]
fn a_note_passed_over_stays() {
    let queue = Queue::new();
    let (mut rig, syn_1, at) = on_t1(&queue, 480);
    let soft = |place, velocity| Note {
        velocity,
        ..at(0, place)
    };
    put(&mut rig, 0, 0, &[soft(0, 100), soft(480, 50)]);
    rig.press(10, Button::Step(0));

    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [soft(480, 50), soft(960, 100)]);
    assert_eq!(count(&rig, syn_1), 2);

    rig.turn(40, 3, 1);
    rig.step(50);
    assert_eq!(notes(&rig), [soft(480, 50), soft(1_440, 100)]);
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn a_later_edit_hops_over_an_earlier_ones_note() {
    let queue = Queue::new();
    let (mut rig, syn_1, at) = on_t1(&queue, 480);
    let soft = |place, velocity| Note {
        velocity,
        ..at(0, place)
    };
    put(&mut rig, 0, 0, &[soft(0, 100), soft(480, 50)]);
    rig.press(10, Button::Step(0));
    rig.turn(20, 3, 1);
    rig.step(30);

    // Step 2 grabs the note step 1's passed over, which passes it in turn.
    rig.let_go(40, Button::Step(0));
    rig.press(50, Button::Step(1));
    rig.turn(60, 3, 1);
    rig.step(70);

    assert_eq!(notes(&rig), [soft(960, 100), soft(1_440, 50)]);
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn position_hops_over_a_taken_spot() {
    // Kicks on every beat at 1/16: step 1's kick goes to steps 2, 3, 4, then 6.
    let queue = Queue::new();
    let (mut rig, syn_1, at) = on_t1(&queue, 480);
    put(
        &mut rig,
        0,
        0,
        &[at(0, 0), at(0, 1_920), at(0, 3_840), at(0, 5_760)],
    );
    rig.press(10, Button::Step(0));

    for (sample, place) in (20..).step_by(20).zip([480, 960, 1_440, 2_400]) {
        rig.turn(sample, 3, 1);
        rig.step(sample + 10);
        assert!(notes(&rig).contains(&at(0, place)), "{place}");
    }

    assert_eq!(
        notes(&rig),
        [at(0, 1_920), at(0, 2_400), at(0, 3_840), at(0, 5_760)]
    );
    assert_eq!(
        rig.control.held_values.map(|held| held.position),
        Some((5, 5))
    );
    assert_eq!(count(&rig, syn_1), 4);
}

#[test]
fn a_turn_of_several_clicks_hops_in_one_go() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    put(&mut rig, 0, 0, &[at(0, 0), at(0, 1_920)]);
    rig.press(10, Button::Step(0));
    let position = |rig: &Rig<'_>| rig.control.held_values.map(|held| held.position);

    rig.turn(20, 3, 4);
    rig.step(30);
    assert_eq!(notes(&rig), [at(0, 1_920), at(0, 2_400)]);
    assert_eq!(position(&rig), Some((5, 5)));
    assert_eq!(versions(&mut rig).len(), 1);

    rig.turn(40, 3, -4);
    rig.step(50);
    assert_eq!(notes(&rig), [at(0, 0), at(0, 1_920)]);
    assert_eq!(position(&rig), Some((0, 0)));
}

#[test]
fn position_stops_when_no_free_spot_is_left() {
    // Step 13's kick in a bar with kicks on steps 14 to 16.
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    let kicks = [at(0, 5_760), at(0, 6_240), at(0, 6_720), at(0, 7_200)];
    put(&mut rig, 0, 0, &kicks);
    rig.press(10, Button::Step(12));

    rig.turn(20, 3, 1);
    rig.step(30);

    assert_eq!(notes(&rig), kicks);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn a_held_step_at_a_fine_grid_does_not_sweep() {
    // At 1/64 the held step's 480 ticks reach the note at 600 once they moved 360 on.
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 120);
    put(&mut rig, 0, 0, &[at(0, 0), at(0, 600)]);
    rig.press(10, Button::Step(0));

    rig.turn(20, 3, 3);
    rig.step(30);
    rig.turn(40, 3, 1);
    rig.step(50);

    assert_eq!(notes(&rig), [at(0, 480), at(0, 600)]);
}

/// 7/8 at 1/8T in `bars` bars: the bar's last cell, at 6,400, is 320 ticks long.
fn on_7_8(rig: &mut Rig<'_>, bars: u16) {
    rig.control.project.patterns[0].bars = bars;
    rig.control.project.signature = Signature { beats: 7, unit: 8 };
}

#[test]
fn notes_hop_over_a_short_last_cell_they_would_meet_in() {
    // The menu on the cell at 5,760 with notes at 6,160 and 6,260: one click would stop both at
    // the bar's last tick, one on the other. In two bars they hop on into bar 2, and in one bar
    // nothing is left past that cell.
    for (bars, moved) in [(2, [(1, 400), (1, 500)]), (1, [(0, 6_160), (0, 6_260)])] {
        let queue = Queue::new();
        let (mut rig, syn_1, at) = on_t1(&queue, 640);
        on_7_8(&mut rig, bars);
        let cell = [at(0, 6_160), at(0, 6_260)];
        put(&mut rig, 0, 0, &cell);
        rig.control.view.steps = StepCursor {
            bar: 0,
            place: 5_760,
        };
        rig.tap(100, Button::Ok);
        let at_position = taps(&mut rig, 200, Button::Down, false, 3);
        versions(&mut rig);

        let at_minus = taps(&mut rig, at_position, Button::Plus, false, 1);
        assert_eq!(
            notes(&rig),
            moved.map(|(bar, place)| at(bar, place)),
            "{bars}"
        );
        if bars == 1 {
            assert_eq!(versions(&mut rig), []);
            continue;
        }
        assert_eq!(
            rig.control.held_values.map(|held| held.position),
            Some((2, 2))
        );
        taps(&mut rig, at_minus, Button::Minus, false, 1);
        assert_eq!(notes(&rig), cell);
        assert_eq!(count(&rig, syn_1), 2);
    }
}

#[test]
fn a_short_last_cell_gives_its_notes_back() {
    // Step 14 stands for 6,240 to 6,720, and again once it moved into the short cell and back.
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 640);
    on_7_8(&mut rig, 2);
    put(&mut rig, 0, 0, &[at(0, 6_400), at(0, 6_600)]);
    rig.press(10, Button::Step(13));
    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [at(1, 0), at(1, 200)]);
    rig.turn(40, 3, -1);
    rig.step(50);
    assert_eq!(notes(&rig), [at(0, 6_400), at(0, 6_600)]);

    rig.turn(60, 1, -10);
    rig.step(70);
    let soft = |place| Note {
        velocity: 117,
        ..at(0, place)
    };
    assert_eq!(notes(&rig), [soft(6_400), soft(6_600)]);
}

#[test]
fn an_edit_starts_again_after_another_change() {
    let queue = Queue::new();
    let (mut rig, _, at) = on_t1(&queue, 480);
    let syn_2 = rig.synth_on(1);
    let d4 = |place| Note {
        pitch: 62,
        ..at(0, place)
    };
    put(&mut rig, 0, 0, &[at(0, 0), d4(480)]);
    rig.press(10, Button::Step(0));
    rig.turn(20, 3, 1);
    rig.step(30);
    assert_eq!(notes(&rig), [at(0, 480), d4(480)]);

    // Pad 2 adds Syn 2 under the held step: the next turn grabs what the step holds then, C4 and
    // D4.
    rig.hit(40, 1, 100);
    rig.release(50, 1);
    rig.turn(60, 3, 1);
    rig.step(70);

    assert_eq!(
        notes(&rig),
        [
            Note {
                sound: syn_2,
                ..at(0, 480)
            },
            at(0, 960),
            d4(960)
        ]
    );
}

#[test]
fn position_keeps_a_nudged_note_in_the_menu_after_a_take() {
    // Bars whose last cell is short: nudged off bar 2's first tick, the note lies in that cell, and
    // the menu's cell does not.
    for (beats, unit, grid) in [(7, 8, 640), (7, 8, 1_920), (3, 4, 1_280), (3, 4, 3_840)] {
        let queue = Queue::new();
        let (mut rig, syn_1, at) = on_t1(&queue, grid);
        rig.synth_on(1);
        rig.control.settings.set(COUNT_IN.id, 0);
        rig.control.project.patterns[0].bars = 2;
        rig.control.project.signature = Signature { beats, unit };
        put(&mut rig, 0, 0, &[at(1, 0)]);
        rig.control.view.steps = StepCursor { bar: 1, place: 0 };
        rig.tap(0, Button::Ok);
        let on_nudge = taps(&mut rig, 10, Button::Down, false, 7);
        taps(&mut rig, on_nudge, Button::Minus, false, 1);
        rig.tap(100, Button::Rec);
        rig.tap(110, Button::Play);
        // Pad 2's takes change the track's notes, so the next turn starts a new edit.
        let take = |rig: &mut Rig<'_>, sample| {
            let before = notes(rig).len();
            rig.hit(sample, 1, 100);
            rig.release(sample + 10, 1);
            rig.step(sample + 20);
            assert_eq!(notes(rig).len(), before + 1);
        };

        take(&mut rig, 10_000);
        rig.turn(20_000, 3, 1);
        rig.step(20_010);
        take(&mut rig, 60_000);

        picture(&rig.control);
        let nudged = Note {
            place: grid as u16 - 10,
            ..at(1, 0)
        };
        assert!(notes(&rig).contains(&nudged), "{beats}/{unit} at {grid}");
        assert!(rig.control.in_cell_menu());
        assert_eq!(
            rig.control
                .held_values
                .map(|held| (held.position, held.nudge)),
            Some(((1, 1), (-10, -10)))
        );
        assert_eq!(count(&rig, syn_1), 1);
    }
}

#[test]
fn an_ended_edit_holds_no_tree() {
    // The edit's notes, the moved one hopping over the one at 480, or the same notes put by hand,
    // then two taps of step 9: two actions, so undo holds neither the edit's first tree nor its
    // last.
    let used = |turns: &[i8]| {
        let queue = Queue::new();
        let (mut rig, _, at) = on_t1(&queue, 480);
        if turns.is_empty() {
            put(&mut rig, 0, 0, &[at(0, 480), at(0, 1_440)]);
        } else {
            put(&mut rig, 0, 0, &[at(0, 0), at(0, 480)]);
            rig.press(10, Button::Step(0));
            for (sample, &clicks) in (20..).step_by(20).zip(turns) {
                rig.turn(sample, 3, clicks);
                rig.step(sample + 10);
            }
            rig.let_go(100, Button::Step(0));
        }
        rig.tap(200, Button::Step(8));
        rig.tap(300, Button::Step(8));
        rig.step(400);
        assert_eq!(notes(&rig), [at(0, 480), at(0, 1_440)], "{turns:?}");
        rig.control.note_memory
    };

    assert_eq!(used(&[1, 1]), used(&[]));
    assert_eq!(used(&[2]), used(&[]));
}
