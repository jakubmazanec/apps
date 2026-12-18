//! The REPEAT button, PATTERN's Repeat page and the repeat strip.

use super::keys::{NEW_KEYS, keys_cells};
use super::timing::{strip_shows, timing_cells};
use super::*;
use crate::param::{ARP_MODE, RANGE, REPEAT, REPEAT_LENGTH};

/// The values and bars of the repeat strip on a new project: Grid 1/16, Mode As played, Range 1 and
/// Length 50%.
const NEW_REPEAT: [(&str, Bar); 4] = [
    ("1/16", Bar::Track),
    ("As played", Bar::Track),
    ("1", Bar::Fill(0, 3)),
    ("50%", Bar::Fill(40, 90)),
];

/// The strip's four items, Grid, Mode, Range and Length, with these values and bars.
fn repeat_cells(values: [(&'static str, Bar); 4]) -> [Option<ItemView<'static>>; 4] {
    let names = ["Grid", "Mode", "Range", "Length"];
    core::array::from_fn(|index| {
        let (value, bar) = values[index];
        Some(ItemView {
            encoder: Some(index as u8 + 1),
            name: names[index],
            value,
            bar,
            alert: false,
        })
    })
}

/// PATTERN's Repeat page of a new project with Repeat showing `repeat` and the cursor on item
/// `cursor`.
fn repeat_page(repeat: &'static str, cursor: i32) -> Screen {
    let cells = repeat_cells(NEW_REPEAT);
    let repeat = ItemView {
        encoder: None,
        name: "Repeat",
        value: repeat,
        bar: Bar::Track,
        alert: false,
    };
    drawn(
        &[
            ("Pattern", ACCENT),
            ("Repeat", TEXT),
            ("T1", TEXT),
            ("1", DIM),
            ("Pads", DIM),
        ],
        None,
        |screen| {
            for (y, item) in (17..)
                .step_by(18)
                .zip([&repeat].into_iter().chain(cells.iter().flatten()))
            {
                draw_item(screen, 2, y, 160, item, true, None);
            }
            draw_cursor(screen, 2, 17 + 18 * cursor, 160, 17);
        },
        &cells,
    )
}

/// The current track's value `id` set to `value`.
fn set_value(track: u8, id: ParamId, value: i32) -> MessageKind {
    MessageKind::SetParam {
        target: Target::Track(track),
        id,
        value,
    }
}

#[test]
fn a_tap_of_repeat_switches_the_tracks_repeat_and_lights_it() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    rig.tap(100, Button::Repeat);
    rig.step(110);
    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 1);
    assert_eq!(rig.sent(), [message(0, 101, set_value(0, REPEAT.id, 1))]);
    assert!(rig.lit().contains(&Lights::REPEAT));

    rig.tap(200, Button::T2);
    rig.step(210);
    assert!(!rig.lit().contains(&Lights::REPEAT));

    rig.tap(300, Button::Repeat);
    rig.step(310);
    assert_eq!(rig.control.project.tracks[1].value(REPEAT.id), 1);
    assert_eq!(rig.sent(), [message(1, 301, set_value(1, REPEAT.id, 1))]);
    assert!(rig.lit().contains(&Lights::REPEAT));

    rig.tap(400, Button::T1);
    rig.step(410);
    assert!(rig.lit().contains(&Lights::REPEAT));
}

#[test]
fn a_hit_or_a_turn_under_repeat_is_no_tap_and_shift_repeat_does_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);

    rig.press(100, Button::Repeat);
    rig.hit(110, 0, 100);
    rig.release(120, 0);
    rig.let_go(130, Button::Repeat);
    rig.press(200, Button::Repeat);
    rig.turn(210, 0, 1);
    rig.let_go(220, Button::Repeat);
    rig.press(300, Button::Shift);
    rig.tap(310, Button::Repeat);
    rig.let_go(320, Button::Shift);
    rig.step(330);

    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 0);
    assert!(
        !rig.sent()
            .iter()
            .any(|sent| matches!(sent.kind, MessageKind::SetParam { id, .. } if id == REPEAT.id))
    );
    assert!(!rig.lit().contains(&Lights::REPEAT));
}

#[test]
fn holding_repeat_shows_the_repeat_strip_on_every_screen() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);

    rig.press(100, Button::Repeat);
    rig.step(110);
    assert!(shows_frame(
        &rig.control,
        &drawn(
            &step_header("Syn 1"),
            None,
            |_| {},
            &repeat_cells(NEW_REPEAT)
        )
    ));

    rig.turn(120, 0, 1);
    rig.turn(130, 1, 1);
    rig.turn(140, 2, 1);
    rig.turn(150, 3, -10);
    rig.step(160);
    let track = &rig.control.project.tracks[0];
    assert_eq!(
        [GRID, ARP_MODE, RANGE, REPEAT_LENGTH].map(|entry| track.value(entry.id)),
        [640, 1, 2, 40]
    );
    assert_eq!(
        rig.sent(),
        [
            message(0, 120, set_value(0, GRID.id, 640)),
            message(1, 130, set_value(0, ARP_MODE.id, 1)),
            message(2, 140, set_value(0, RANGE.id, 2)),
            message(3, 150, set_value(0, REPEAT_LENGTH.id, 40)),
        ]
    );

    // The turns used REPEAT, so letting go is no tap.
    rig.let_go(200, Button::Repeat);
    rig.step(210);
    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 0);
    assert!(!shows_frame(
        &rig.control,
        &drawn(
            &step_header("Syn 1"),
            None,
            |_| {},
            &repeat_cells(NEW_REPEAT)
        )
    ));
    assert_eq!(rig.sent(), []);

    // POOL and SAMPLES.
    for step in [5, 9] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        rig.menu(0, step);

        rig.press(100, Button::Repeat);
        rig.step(110);

        assert!(
            strip_shows(&rig.control, &repeat_cells(NEW_REPEAT)),
            "MENU + {}",
            step + 1
        );
    }
}

#[test]
fn the_first_of_tempo_pads_keys_repeat_and_the_steps_pressed_counts() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    rig.press(100, Button::Tempo);
    rig.press(110, Button::Repeat);
    rig.step(120);
    assert!(strip_shows(&rig.control, &timing_cells("120.0", 9_000)));
    rig.let_go(130, Button::Repeat);
    rig.let_go(140, Button::Tempo);

    rig.press(200, Button::Repeat);
    rig.press(210, Button::PadsKeys);
    rig.step(220);
    assert!(strip_shows(&rig.control, &repeat_cells(NEW_REPEAT)));
    rig.let_go(230, Button::PadsKeys);
    rig.let_go(240, Button::Repeat);

    rig.press(300, Button::PadsKeys);
    rig.press(310, Button::Repeat);
    rig.step(320);
    assert!(strip_shows(&rig.control, &keys_cells(NEW_KEYS)));
    rig.let_go(330, Button::Repeat);
    rig.let_go(340, Button::PadsKeys);

    // A step pressed after REPEAT does not count.
    rig.press(400, Button::Repeat);
    rig.press(410, Button::Step(0));
    rig.step(420);
    assert!(strip_shows(&rig.control, &repeat_cells(NEW_REPEAT)));
}

#[test]
fn the_repeat_page_holds_repeat_grid_mode_range_and_length() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 8);
    rig.page(10, 3);
    rig.step(20);
    assert!(shows(&rig.control, &repeat_page("Off", 0)));
    assert!(!rig.lit().contains(&Lights::REPEAT));

    // OK on Repeat, which no encoder holds, flips it as a tap does.
    rig.tap(100, Button::Ok);
    rig.step(110);
    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 1);
    assert_eq!(rig.sent(), [message(0, 100, set_value(0, REPEAT.id, 1))]);
    assert!(shows(&rig.control, &repeat_page("On", 0)));
    assert!(rig.lit().contains(&Lights::REPEAT));

    // Keys moved to PAGE + 5.
    rig.page(200, 4);
    rig.step(210);
    assert!(shows_frame(
        &rig.control,
        &drawn(
            &[
                ("Pattern", ACCENT),
                ("Keys", TEXT),
                ("T1", TEXT),
                ("1", DIM),
                ("Pads", DIM)
            ],
            None,
            |_| {},
            &keys_cells(NEW_KEYS)
        )
    ));
}

#[test]
fn a_turn_under_repeat_moves_the_cursor_on_the_repeat_page_only() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 8);
    rig.page(10, 3);

    // Encoder 3 holds Range, the page's fourth item.
    rig.press(100, Button::Repeat);
    rig.turn(110, 2, 1);
    rig.step(120);
    assert_eq!(rig.control.cursor(view::Screen::Pattern).item, 3);

    // The Timing page's cursor stays on Tempo.
    rig.let_go(200, Button::Repeat);
    rig.page(210, 0);
    rig.press(300, Button::Repeat);
    rig.turn(310, 2, 1);
    rig.step(320);
    assert_eq!(rig.control.cursor(view::Screen::Pattern).item, 0);
    assert_eq!(rig.control.project.tracks[0].value(RANGE.id), 3);
}

#[test]
fn repeat_does_nothing_with_a_picker_or_a_question_open() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.menu(0, 2);
    // The push of encoder 1 opens the sound picker.
    rig.tap(10, Button::Push(0));

    rig.tap(100, Button::Repeat);
    rig.step(110);
    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 0);
    assert!(rig.control.view.picker.is_some());

    // CANCEL closes the picker while REPEAT is still held, whose press stays dropped.
    rig.press(200, Button::Repeat);
    rig.tap(210, Button::Cancel);
    rig.step(220);
    assert_eq!(rig.control.view.picker, None);
    assert!(strip_shows(
        &rig.control,
        &[
            Some(sound("Syn 1")),
            Some(copy("on 1 pad")),
            Some(engine("Synth")),
            None
        ]
    ));
    rig.let_go(230, Button::Repeat);

    // POOL's Remove unused asks about the synth no pad holds.
    rig.control.project.pool.new_synth().unwrap();
    rig.menu(300, 5);
    rig.tap(310, Button::Left);
    rig.tap(320, Button::Ok);
    rig.tap(400, Button::Repeat);
    rig.step(410);
    assert_eq!(rig.control.view.question, Some(Question::RemoveUnused));
    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 0);
    assert!(
        !rig.sent()
            .iter()
            .any(|sent| matches!(sent.kind, MessageKind::SetParam { id, .. } if id == REPEAT.id))
    );
}

#[test]
fn under_menu_or_page_a_tap_of_repeat_switches_it_and_the_strip_stays_empty() {
    for overlay in [Button::Menu, Button::Page] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        rig.press(100, overlay);

        rig.press(110, Button::Repeat);
        rig.step(120);
        assert!(strip_shows(&rig.control, &[None; 4]), "{overlay:?}");

        rig.let_go(130, Button::Repeat);
        rig.step(140);
        assert_eq!(
            rig.sent(),
            [message(0, 130, set_value(0, REPEAT.id, 1))],
            "{overlay:?}"
        );
        assert!(rig.lit().contains(&Lights::REPEAT), "{overlay:?}");
    }
}
