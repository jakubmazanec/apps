//! In KEYS mode the pads play the project's key and scale from pad 1 up (S4). At 120 BPM in 4/4 a
//! beat is 24,000 samples.

use super::holds::pads_lit;
use super::pattern::{count, entered, notes_in, put};
use super::timing::timing_cells;
use super::*;
use crate::param::{CHORD, KEY, OWN_SHAPE, SCALE};
use std::format;

/// Sets the key to A, the scale to Minor and the current track's octave to 3, which makes pad 1
/// play A3 (57), puts a synth on pad 1 and switches to KEYS mode.
pub(super) fn a_minor(rig: &mut Rig<'_>) -> SoundNumber {
    rig.control.project.key = 9;
    rig.control.project.scale = 2;
    rig.control.project.tracks[0].octave = 3;
    let sound = rig.synth_on(0);
    rig.tap(0, Button::PadsKeys);
    sound
}

#[test]
fn keys_play_the_scale_from_the_keys_root() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = a_minor(&mut rig);
    rig.hit(10, 2, 100);
    rig.release(20, 2);
    rig.hit(30, 11, 100);
    rig.release(40, 11);

    rig.step(128);

    assert_eq!(
        rig.sent(),
        [
            message(0, 10, note_on(0, 0, synth, 60, 100)),
            message(1, 20, note_off(0)),
            message(2, 30, note_on(1, 0, synth, 76, 100)),
            message(3, 40, note_off(1)),
        ]
    );
    assert!(shows_frame(
        &rig.control,
        &drawn(
            &[
                ("Step", ACCENT),
                ("T1", TEXT),
                ("Syn 1", TEXT),
                ("Keys A3", DIM)
            ],
            None,
            |_| {},
            &[
                Some(sound("Syn 1")),
                Some(copy("on 1 pad")),
                Some(engine("Synth")),
                None
            ],
        )
    ));
}

#[test]
fn a_pad_past_b8_does_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.key = 11;
    rig.control.project.scale = 0;
    rig.control.project.tracks[0].octave = 8;
    // Pointing at no pitch would mean every pitch of the sound.
    put(&mut rig, 0, 0, &[entered(0, sound, 119)]);

    rig.hit(10, 1, 100);
    rig.step(15);

    assert_eq!(rig.sent(), []);
    assert_eq!(pads_lit(&rig), [pad(0)]);
    assert_eq!(rig.track().last_key, None);

    rig.release(20, 1);
    rig.press(30, Button::Cancel);
    rig.hit(40, 1, 100);
    rig.release(50, 1);
    rig.let_go(60, Button::Cancel);
    rig.step(70);

    assert!(rig.control.view.question.is_none());
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]).len(),
        1
    );

    rig.hit(80, 0, 100);
    rig.release(90, 0);
    rig.step(128);

    assert_eq!(
        rig.sent(),
        [
            message(0, 80, note_on(0, 0, sound, 119, 100)),
            message(1, 90, note_off(0))
        ]
    );
    assert_eq!(rig.track().last_key, Some(Chord::note(119)));
}

#[test]
fn the_lights_show_the_pads_of_the_scale() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    a_minor(&mut rig);

    rig.note_on(10, 64, 100);
    rig.step(15);

    assert_eq!(rig.lit(), [pad(0), pad(4), track(0), Lights::PADS_KEYS]);

    rig.note_off(20, 64);
    rig.note_on(30, 61, 100);
    rig.step(35);

    assert_eq!(rig.lit(), [pad(0), track(0), Lights::PADS_KEYS]);
}

#[test]
fn under_cancel_the_keys_of_the_scale_with_notes_blink() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, sound, 60), entered(1, sound, 61)],
    );

    rig.press(10, Button::Cancel);
    rig.step(20);

    assert_eq!(rig.control.key_notes, 1 << 2);
}

#[test]
fn under_cancel_a_chord_key_blinks_while_any_of_its_notes_has_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    put(&mut rig, 0, 0, &[entered(0, sound, 64)]);

    rig.press(10, Button::Cancel);
    rig.step(20);

    // E4 is in the chords of A3, C4 and E4.
    assert_eq!(rig.control.key_notes, 0b1_0101);
}

#[test]
fn a_step_tap_enters_pad_1s_note_before_any_key() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);

    rig.tap(100, Button::Step(0));
    rig.step(200);

    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [entered(0, sound, 57)]
    );
}

#[test]
fn a_midi_note_plays_its_own_pitch_whatever_the_scale() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.note_on(10, 61, 100);

    rig.step(128);

    assert_eq!(rig.sent(), [message(0, 10, note_on(0, 0, sound, 61, 100))]);
}

#[test]
fn a_chord_key_plays_and_ends_each_of_its_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.hit(10, 0, 100);
    rig.release(20, 0);

    rig.step(128);

    assert_eq!(
        rig.sent(),
        [
            message(0, 10, note_on(0, 0, sound, 57, 100)),
            message(1, 10, note_on(1, 0, sound, 60, 100)),
            message(2, 10, note_on(2, 0, sound, 64, 100)),
            message(3, 20, note_off(0)),
            message(4, 20, note_off(1)),
            message(5, 20, note_off(2)),
        ]
    );
}

#[test]
fn an_own_shape_plays_on_each_pad() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 3);
    rig.control.project.tracks[0].set(OWN_SHAPE.id, 137);
    rig.hit(10, 1, 100);

    rig.step(128);

    assert_eq!(
        rig.sent(),
        [
            message(0, 10, note_on(0, 0, sound, 59, 100)),
            message(1, 10, note_on(1, 0, sound, 62, 100)),
            message(2, 10, note_on(2, 0, sound, 66, 100)),
        ]
    );
}

#[test]
fn a_midi_note_plays_alone_whatever_chord() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.note_on(10, 62, 100);

    rig.step(128);

    assert_eq!(rig.sent(), [message(0, 10, note_on(0, 0, sound, 62, 100))]);
    assert_eq!(rig.track().last_key, Some(Chord::note(62)));
}

#[test]
fn a_chord_key_is_the_last_chord_played() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.hit(10, 0, 100);

    rig.step(128);

    assert_eq!(
        rig.track().last_key,
        Some(Chord {
            pitch: 57,
            shape: 137
        })
    );
}

#[test]
fn a_change_while_a_chord_key_is_held_ends_its_own_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.hit(10, 0, 100);
    rig.step(15);
    rig.sent();

    rig.control.project.key = 0;
    rig.control.project.tracks[0].set(CHORD.id, 0);
    rig.release(20, 0);
    rig.hit(30, 0, 100);
    rig.step(128);

    assert_eq!(
        rig.sent(),
        [
            message(3, 20, note_off(0)),
            message(4, 20, note_off(1)),
            message(5, 20, note_off(2)),
            message(6, 30, note_on(3, 0, sound, 48, 100)),
        ]
    );
}

#[test]
fn a_12_note_chord_waits_for_room_and_goes_out_whole() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 3);
    rig.control.project.tracks[0].set(OWN_SHAPE.id, 4_095);
    rig.fill_the_message_queue();
    rig.hit(10, 0, 100);

    rig.step(128);
    assert!(rig.sent().iter().all(|message| message.number == u32::MAX));
    rig.step(128);

    assert_eq!(
        rig.sent(),
        (0..12)
            .map(|note| message(note, 10, note_on(note, 0, sound, 57 + note as u8, 100)))
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_chord_release_with_an_erase_fits_the_room_for_one_event() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 3);
    rig.control.project.tracks[0].set(OWN_SHAPE.id, 4_095);
    put(&mut rig, 0, 0, &[entered(0, sound, 57)]);
    rig.tap(10, Button::Play);
    // A second hit with no release between, as the input layer may give, erases under CANCEL.
    rig.hit(20, 0, 100);
    rig.press(30, Button::Cancel);
    rig.hit(40, 0, 100);
    rig.step(128);
    rig.sent();
    rig.fill_the_message_queue();
    // Room for exactly one event.
    rig.consumer.pop();
    rig.release(200, 0);

    rig.step(256);

    let kinds: Vec<_> = rig
        .sent()
        .into_iter()
        .filter(|message| message.number != u32::MAX)
        .map(|message| message.kind)
        .collect();
    assert_eq!(kinds[..12], (0..12).map(note_off).collect::<Vec<_>>());
    assert!(matches!(kinds[12..], [MessageKind::EndErase { .. }]));
}

#[test]
fn a_step_tap_enters_the_last_chord_played() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.hit(10, 2, 100);
    rig.release(20, 2);
    rig.tap(100, Button::Step(0));

    rig.step(200);

    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [60, 64, 67].map(|pitch| entered(0, sound, pitch))
    );
    assert_eq!(count(&rig, sound), 3);

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.tap(100, Button::Step(0));

    rig.step(200);

    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [57, 60, 64].map(|pitch| entered(0, sound, pitch))
    );
}

/// The values and bars of the Keys page's four strip items on a new project: Key C, Scale
/// Chromatic, Chord Off and Octave 4.
pub(super) const NEW_KEYS: [(&str, Bar); 4] = [
    ("C", Bar::Track),
    ("Chromatic", Bar::Track),
    ("Off", Bar::Track),
    ("4", Bar::Fill(4, 8)),
];

/// The Keys page's four strip items with these values and bars.
pub(super) fn keys_cells(values: [(&'static str, Bar); 4]) -> [Option<ItemView<'static>>; 4] {
    let names = ["Key", "Scale", "Chord", "Octave"];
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

/// PATTERN's Keys page of a new project, the header ending in the selection and the mode `tail`,
/// Chord showing `chord`, its cursor on item `item` and Shape showing `shape`.
fn keys_page(tail: [(&str, Color); 2], chord: &'static str, item: i32, shape: &str) -> Screen {
    keys_page_of(
        tail,
        keys_cells([NEW_KEYS[0], NEW_KEYS[1], (chord, Bar::Track), NEW_KEYS[3]]),
        item,
        shape,
    )
}

/// `keys_page` with the strip's four items `cells`.
fn keys_page_of(
    tail: [(&str, Color); 2],
    cells: [Option<ItemView<'static>>; 4],
    item: i32,
    shape: &str,
) -> Screen {
    let shape = ItemView {
        encoder: None,
        name: "Shape",
        value: shape,
        bar: Bar::Track,
        alert: false,
    };
    drawn(
        &[
            ("Pattern", ACCENT),
            ("Keys", TEXT),
            ("T1", TEXT),
            tail[0],
            tail[1],
        ],
        None,
        |screen| {
            for (y, item) in (17..)
                .step_by(18)
                .zip(cells.iter().flatten().chain([&shape]))
            {
                draw_item(screen, 2, y, 160, item, true, None);
            }
            draw_cursor(screen, 2, 17 + 18 * item, 160, 17);
        },
        &cells,
    )
}

/// The end of the header of a new project.
const NEW_TAIL: [(&str, Color); 2] = [("1", DIM), ("Pads", DIM)];

/// STEP's frame of a new project in KEYS mode with pad 1 playing `root`, under this strip.
fn keys_step(root: &str, strip: &[Option<ItemView>; 4]) -> Screen {
    drawn(
        &[
            ("Step", ACCENT),
            ("T1", TEXT),
            ("1", DIM),
            (&format!("Keys {root}"), DIM),
        ],
        None,
        |_| {},
        strip,
    )
}

#[test]
fn the_keys_page_holds_key_scale_chord_and_octave_then_the_shape() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 8);
    rig.page(10, 3);
    rig.step(20);

    assert!(shows(&rig.control, &keys_page(NEW_TAIL, "Off", 0, "C E G")));
}

#[test]
fn holding_pads_keys_shows_the_keys_strip_on_every_screen() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.tap(0, Button::PadsKeys);
    rig.press(100, Button::PadsKeys);
    rig.step(110);

    assert!(shows_frame(
        &rig.control,
        &keys_step("C4", &keys_cells(NEW_KEYS))
    ));

    rig.turn(120, 0, 9);
    rig.step(125);

    assert_eq!(rig.control.project.key, 9);
    assert!(shows_frame(
        &rig.control,
        &keys_step(
            "A4",
            &keys_cells([("A", Bar::Track), NEW_KEYS[1], NEW_KEYS[2], NEW_KEYS[3]])
        )
    ));

    rig.turn(130, 1, 2);
    rig.turn(140, 2, 1);
    rig.turn(150, 3, -1);
    rig.step(160);

    assert_eq!(rig.control.project.scale, 2);
    assert_eq!(rig.control.project.tracks[0].value(CHORD.id), 1);
    assert_eq!(rig.track().octave, 3);
    assert_eq!(
        rig.sent(),
        [
            (0, 120, Target::Project, KEY.id, 9),
            (1, 130, Target::Project, SCALE.id, 2),
            (2, 140, Target::Track(0), CHORD.id, 1),
        ]
        .map(|(number, at, target, id, value)| message(
            number,
            at,
            MessageKind::SetParam { target, id, value }
        ))
    );
    let cells = keys_cells([
        ("A", Bar::Track),
        ("Minor", Bar::Track),
        ("Triads", Bar::Track),
        ("3", Bar::Fill(3, 8)),
    ]);
    assert!(shows_frame(&rig.control, &keys_step("A3", &cells)));

    rig.let_go(200, Button::PadsKeys);
    rig.step(210);

    assert_eq!(rig.track().mode, PadMode::Keys);
    assert!(shows_frame(&rig.control, &keys_step("A3", &[None; 4])));

    rig.menu(300, 5);
    rig.press(400, Button::PadsKeys);
    rig.step(410);

    assert!(shows_frame(
        &rig.control,
        &drawn(
            &[("Pool", ACCENT), ("T1", TEXT), ("1", DIM), ("Keys A3", DIM)],
            None,
            |_| {},
            &cells
        )
    ));
}

#[test]
fn octave_stops_at_0_and_8_in_either_mode() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);

    for (round, mode) in (0..).zip([PadMode::Pads, PadMode::Keys]) {
        let at = 1_000 * round;
        assert_eq!(rig.track().mode, mode);
        rig.press(at + 10, Button::PadsKeys);
        rig.turn(at + 20, 3, 10);
        rig.step(at + 30);

        assert_eq!(rig.track().octave, 8);

        rig.turn(at + 40, 3, -20);
        rig.step(at + 50);

        assert_eq!(rig.track().octave, 0);

        rig.let_go(at + 60, Button::PadsKeys);
        rig.step(at + 65);

        assert_eq!(rig.track().mode, mode);

        rig.tap(at + 70, Button::PadsKeys);
        rig.step(at + 80);
    }
}

#[test]
fn the_first_of_tempo_pads_keys_and_the_steps_pressed_counts() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.press(10, Button::Tempo);
    rig.press(20, Button::PadsKeys);
    rig.step(30);

    assert!(shows_frame(
        &rig.control,
        &drawn(&STEP_HEADER, None, |_| {}, &timing_cells("120.0", 9_000))
    ));

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.press(10, Button::PadsKeys);
    rig.press(20, Button::Tempo);
    rig.step(30);

    assert!(shows_frame(
        &rig.control,
        &drawn(&STEP_HEADER, None, |_| {}, &keys_cells(NEW_KEYS))
    ));
}

#[test]
fn a_turn_under_pads_keys_moves_the_cursor_on_the_keys_page_only() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 8);
    rig.page(10, 3);
    rig.press(100, Button::PadsKeys);
    rig.turn(110, 2, 1);
    rig.step(120);

    assert_eq!(rig.control.cursor(view::Screen::Pattern).item, 2);

    rig.let_go(200, Button::PadsKeys);
    rig.page(300, 0);
    rig.tap(310, Button::Down);
    rig.press(400, Button::PadsKeys);
    rig.turn(410, 2, 1);
    rig.step(420);

    assert_eq!(rig.control.project.tracks[0].value(CHORD.id), 2);
    assert_eq!(rig.control.cursor(view::Screen::Pattern).item, 1);
}

#[test]
fn the_shape_reads_as_its_notes_from_c() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 8);
    rig.page(10, 3);
    rig.step(20);

    for (shape, notes) in [
        (137, "C D# G"),
        (4_095, "C C# D D# E F F# G G# A A# B"),
        (0b1_0000_0000_0001, "C C"),
    ] {
        rig.control.project.tracks[0].set(OWN_SHAPE.id, shape);

        assert!(
            shows(&rig.control, &keys_page(NEW_TAIL, "Off", 0, notes)),
            "{shape}"
        );
    }
}

/// Puts a synth on pad 1 and switches to KEYS mode, where pad 1 plays C4.
fn c_keys(rig: &mut Rig<'_>) -> SoundNumber {
    let sound = rig.synth_on(0);
    rig.tap(0, Button::PadsKeys);
    sound
}

/// The end of the header after `c_keys`, or after `synth_on(0)` and `ask_for_a_shape`.
const KEYS_TAIL: [(&str, Color); 2] = [("Syn 1", TEXT), ("Keys C4", DIM)];

/// KEYS mode, then OK on the Shape of PATTERN's Keys page, by sample 100.
fn ask_for_a_shape(rig: &mut Rig<'_>) {
    rig.tap(0, Button::PadsKeys);
    rig.menu(10, 8);
    rig.page(20, 3);
    for at in [30, 40, 50, 60] {
        rig.tap(at, Button::Down);
    }
    rig.tap(70, Button::Ok);
}

/// A `SetParam` of the entry `id` of T1 at `at`.
fn set_on_t1(number: u32, at: u64, id: ParamId, value: i32) -> Message {
    message(
        number,
        at,
        MessageKind::SetParam {
            target: Target::Track(0),
            id,
            value,
        },
    )
}

#[test]
fn keys_played_under_pads_keys_become_the_shape() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = c_keys(&mut rig);
    rig.press(100, Button::PadsKeys);
    for (at, pad) in [(110, 7), (120, 0), (130, 3)] {
        rig.hit(at, pad, 100);
    }
    for pad in [7, 0, 3] {
        rig.release(140, pad);
    }
    rig.step(150);

    assert_eq!(
        rig.sent(),
        [
            set_on_t1(0, 110, OWN_SHAPE.id, 1),
            set_on_t1(1, 110, CHORD.id, 3),
            message(2, 110, note_on(0, 0, sound, 67, 100)),
            set_on_t1(3, 120, OWN_SHAPE.id, 129),
            message(4, 120, note_on(1, 0, sound, 60, 100)),
            set_on_t1(5, 130, OWN_SHAPE.id, 137),
            message(6, 130, note_on(2, 0, sound, 63, 100)),
            message(7, 140, note_off(0)),
            message(8, 140, note_off(1)),
            message(9, 140, note_off(2)),
        ]
    );
    assert_eq!(rig.track().value(OWN_SHAPE.id), 137);
    assert_eq!(rig.track().value(CHORD.id), 3);

    rig.let_go(200, Button::PadsKeys);
    rig.hit(210, 0, 100);
    rig.step(220);

    assert_eq!(rig.track().mode, PadMode::Keys);
    assert_eq!(
        rig.sent(),
        [
            message(10, 210, note_on(3, 0, sound, 60, 100)),
            message(11, 210, note_on(4, 0, sound, 63, 100)),
            message(12, 210, note_on(5, 0, sound, 67, 100)),
        ]
    );
}

#[test]
fn pads_under_pads_keys_store_nothing_in_pads_mode() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.press(100, Button::PadsKeys);
    for (at, pad) in [(110, 7), (120, 0), (130, 3)] {
        rig.hit(at, pad, 100);
    }
    for pad in [7, 0, 3] {
        rig.release(140, pad);
    }
    rig.let_go(150, Button::PadsKeys);
    rig.step(160);

    assert_eq!(rig.track().value(OWN_SHAPE.id), 145);
    assert_eq!(rig.track().value(CHORD.id), 0);
}

#[test]
fn a_key_past_30_semitones_or_12_notes_sounds_but_does_not_join() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = c_keys(&mut rig);
    rig.control.project.tracks[0].octave = 0;
    rig.press(100, Button::PadsKeys);
    rig.hit(110, 0, 100);
    rig.release(120, 0);
    for at in [130, 140, 150] {
        rig.tap(at, Button::Up);
    }
    rig.hit(200, 0, 100);
    rig.step(210);

    assert_eq!(
        rig.sent(),
        [
            set_on_t1(0, 110, OWN_SHAPE.id, 1),
            set_on_t1(1, 110, CHORD.id, 3),
            message(2, 110, note_on(0, 0, sound, 12, 100)),
            message(3, 120, note_off(0)),
            message(4, 200, note_on(1, 0, sound, 48, 100)),
        ]
    );
    assert_eq!(rig.track().value(OWN_SHAPE.id), 1);
}

#[test]
fn midi_notes_never_join_a_shape() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    c_keys(&mut rig);
    rig.press(100, Button::PadsKeys);
    rig.note_on(110, 64, 100);
    rig.note_off(120, 64);
    rig.let_go(130, Button::PadsKeys);
    rig.step(140);

    assert_eq!(rig.track().value(OWN_SHAPE.id), 145);
    assert_eq!(rig.track().value(CHORD.id), 0);
    assert_eq!(rig.track().mode, PadMode::Pads);
}

#[test]
fn ok_on_the_shape_stores_the_next_chord_played() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = rig.synth_on(0);
    ask_for_a_shape(&mut rig);
    rig.step(100);

    assert!(shows(
        &rig.control,
        &keys_page(KEYS_TAIL, "Off", 4, "Play a chord")
    ));

    rig.hit(110, 0, 100);
    rig.hit(120, 3, 100);
    rig.release(130, 0);
    rig.step(140);

    assert!(shows(&rig.control, &keys_page(KEYS_TAIL, "Off", 4, "C D#")));
    assert_eq!(rig.track().value(OWN_SHAPE.id), 145);
    assert_eq!(rig.track().value(CHORD.id), 0);

    rig.hit(150, 7, 100);
    rig.release(160, 3);
    rig.release(170, 7);
    rig.step(180);

    assert_eq!(rig.track().value(OWN_SHAPE.id), 137);
    assert_eq!(rig.track().value(CHORD.id), 3);
    assert!(shows(
        &rig.control,
        &keys_page(KEYS_TAIL, "Own shape", 4, "C D# G")
    ));

    rig.sent();
    rig.hit(200, 2, 100);
    rig.step(210);

    assert_eq!(
        rig.sent(),
        [
            message(8, 200, note_on(3, 0, sound, 62, 100)),
            message(9, 200, note_on(4, 0, sound, 65, 100)),
            message(10, 200, note_on(5, 0, sound, 69, 100)),
        ]
    );
}

#[test]
fn while_asked_the_shape_names_the_keys_joined_and_afterwards_reads_from_c() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.control.project.key = 9;
    rig.control.project.scale = 2;
    rig.control.project.tracks[0].octave = 3;
    rig.synth_on(0);
    ask_for_a_shape(&mut rig);
    for (at, pad) in [(110, 0), (120, 2), (130, 4)] {
        rig.hit(at, pad, 100);
    }
    rig.step(140);

    let tail = [("Syn 1", TEXT), ("Keys A3", DIM)];
    let cells = |chord| {
        keys_cells([
            ("A", Bar::Track),
            ("Minor", Bar::Track),
            (chord, Bar::Track),
            ("3", Bar::Fill(3, 8)),
        ])
    };
    assert!(shows(
        &rig.control,
        &keys_page_of(tail, cells("Off"), 4, "A C E")
    ));

    for (at, pad) in [(150, 0), (160, 2), (170, 4)] {
        rig.release(at, pad);
    }
    rig.step(180);

    assert_eq!(rig.track().value(OWN_SHAPE.id), 137);
    assert!(shows(
        &rig.control,
        &keys_page_of(tail, cells("Own shape"), 4, "C D# G")
    ));
}

#[test]
fn with_no_sound_the_wait_still_ends_when_the_last_pad_comes_up() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    ask_for_a_shape(&mut rig);
    rig.hit(110, 0, 100);
    rig.hit(120, 3, 100);
    rig.release(130, 0);
    rig.step(140);

    assert!(shows(
        &rig.control,
        &keys_page([("1", DIM), ("Keys C4", DIM)], "Off", 4, "C D#")
    ));
    assert_eq!(rig.track().value(OWN_SHAPE.id), 145);
    assert_eq!(rig.track().value(CHORD.id), 0);

    rig.release(150, 3);
    rig.step(160);

    assert_eq!(rig.track().value(OWN_SHAPE.id), 9);
    assert_eq!(rig.track().value(CHORD.id), 3);
}

#[test]
fn the_wait_ends_without_storing() {
    let ends: [fn(&mut Rig<'_>); 5] = [
        |rig| rig.tap(100, Button::Ok),
        |rig| rig.tap(100, Button::Cancel),
        |rig| rig.tap(100, Button::T2),
        |rig| {
            rig.press(100, Button::PadsKeys);
            rig.let_go(100 + HOLD, Button::PadsKeys);
        },
        |rig| rig.page(100, 1),
    ];
    for (name, end) in ["OK", "CANCEL", "T2", "PADS/KEYS", "PAGE + 1"]
        .into_iter()
        .zip(ends)
    {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        rig.synth_on(0);
        ask_for_a_shape(&mut rig);
        rig.control.project.tracks[1].mode = PadMode::Keys;
        end(&mut rig);
        // The keys come before T1 and PAGE + 4, which would end a wait too.
        let at = 100 + HOLD + 10;
        rig.hit(at, 0, 100);
        rig.hit(at + 10, 4, 100);
        rig.release(at + 20, 0);
        rig.release(at + 30, 4);
        rig.tap(at + 40, Button::T1);
        rig.page(at + 50, 3);
        rig.step(at + 60);

        assert!(
            shows(&rig.control, &keys_page(KEYS_TAIL, "Off", 4, "C E G")),
            "{name}"
        );
        for track in &rig.control.project.tracks {
            assert_eq!(track.value(OWN_SHAPE.id), 145, "{name}");
            assert_eq!(track.value(CHORD.id), 0, "{name}");
        }
    }
}

#[test]
fn a_release_that_stores_an_asked_shape_fits_the_room_for_one_event() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    c_keys(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 3);
    rig.control.project.tracks[0].set(OWN_SHAPE.id, 4_095);
    rig.hit(10, 0, 100);
    rig.step(20);
    // As a turn of CHORD while the 12-note chord is held would.
    rig.control.project.tracks[0].set(CHORD.id, 0);
    rig.menu(30, 8);
    rig.page(40, 3);
    for at in [50, 60, 70, 80] {
        rig.tap(at, Button::Down);
    }
    rig.tap(90, Button::Ok);
    rig.hit(100, 4, 100);
    rig.release(110, 4);
    rig.step(128);
    rig.sent();
    rig.fill_the_message_queue();
    // Room for exactly one event.
    rig.consumer.pop();
    rig.release(200, 0);

    rig.step(256);

    let kinds: Vec<_> = rig
        .sent()
        .into_iter()
        .filter(|message| message.number != u32::MAX)
        .map(|message| message.kind)
        .collect();
    assert_eq!(kinds[..12], (0..12).map(note_off).collect::<Vec<_>>());
    assert_eq!(
        kinds[12..],
        [(OWN_SHAPE.id, 1), (CHORD.id, 3)].map(|(id, value)| MessageKind::SetParam {
            target: Target::Track(0),
            id,
            value
        })
    );
}
