//! The REPEAT button, PATTERN's Repeat page and the repeat strip.

use super::keys::{NEW_KEYS, ask_for_a_shape, keys_cells};
use super::opening::{holding, saved, settings_at};
use super::pattern::{count, fill_until, notes_in, put, versions};
use super::projects::{pick_open, two_projects};
use super::record::moments;
use super::timing::{strip_shows, timing_cells};
use super::*;
use crate::extras::Extras;
use crate::param::{ARP_MODE, RANGE, REPEAT, REPEAT_LENGTH};
use crate::repeat::{REPEATS, RepeatChange, RepeatId};
use crate::store::note::Note;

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

/// PATTERN's Repeat page of a new project with Repeat showing `repeat`, Keep "None" and the cursor
/// on item `cursor`.
fn repeat_page(repeat: &'static str, cursor: i32) -> Screen {
    repeat_page_of([("1", DIM), ("Pads", DIM)], repeat, "None", cursor)
}

/// `repeat_page` with the header ending in `tail` and Keep showing `keep`.
fn repeat_page_of(
    tail: [(&str, Color); 2],
    repeat: &'static str,
    keep: &str,
    cursor: i32,
) -> Screen {
    let cells = repeat_cells(NEW_REPEAT);
    let [repeat, keep] = [("Repeat", repeat), ("Keep", keep)].map(|(name, value)| ItemView {
        encoder: None,
        name,
        value,
        bar: Bar::Track,
        alert: false,
    });
    drawn(
        &[
            ("Pattern", ACCENT),
            ("Repeat", TEXT),
            ("T1", TEXT),
            tail[0],
            tail[1],
        ],
        None,
        |screen| {
            for (y, item) in (17..).step_by(18).zip(
                [&repeat]
                    .into_iter()
                    .chain(cells.iter().flatten())
                    .chain([&keep]),
            ) {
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

/// Pad 1's repeat on T1, and T1's held arpeggio.
const PAD_1: RepeatId = RepeatId::Pad { track: 0, pad: 0 };
const HELD_ARP: RepeatId = RepeatId::Arp {
    track: 0,
    kept: false,
};

/// The `Repeat` messages of `sent`, each with its sample.
fn repeats(sent: &[Message]) -> Vec<(u64, RepeatId, RepeatChange)> {
    sent.iter()
        .filter_map(|sent| match sent.kind {
            MessageKind::Repeat {
                repeat,
                change,
                sample,
            } => Some((sample, repeat, change)),
            _ => None,
        })
        .collect()
}

/// The start of a held repeat of `sound` playing `key` at `velocity`, heard at `heard`.
fn start(sound: SoundNumber, key: Chord, velocity: u8, heard: u64) -> RepeatChange {
    RepeatChange::Start {
        sound,
        key,
        velocity,
        kept: false,
        heard,
    }
}

/// Puts a synth on pad 1 and presses PLAY at 0: at 120 BPM a sixteenth is 6,000 samples.
fn synth_playing(rig: &mut Rig<'_>) -> SoundNumber {
    let sound = rig.synth_on(0);
    rig.tap(0, Button::Play);
    sound
}

/// The samples at which the player's sounding notes end.
fn sounding_ends(rig: &Rig<'_>) -> Vec<u64> {
    rig.control.player.sounding().map(|note| note.end).collect()
}

#[test]
fn a_pad_held_under_repeat_repeats_until_its_release() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.step(19_000);
    assert!(rig.control.player.repeating(PAD_1).is_some());
    rig.release(20_000, 0);
    rig.step(30_000);

    let sent = rig.sent();
    assert_eq!(
        repeats(&sent),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (20_000, PAD_1, RepeatChange::End),
        ]
    );
    assert!(
        !sent
            .iter()
            .any(|sent| matches!(sent.kind, MessageKind::NoteOn { .. }))
    );
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn the_repeat_switch_makes_hits_repeat_and_off_they_play_plain() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.tap(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    rig.tap(10_000, Button::Repeat);
    rig.hit(12_500, 0, 100);
    rig.release(13_000, 0);
    rig.step(14_000);

    // A repeat takes no note ID.
    assert_eq!(
        rig.sent()[1..],
        [
            message(1, 101, set_value(0, REPEAT.id, 1)),
            message(
                2,
                6_500,
                MessageKind::Repeat {
                    repeat: PAD_1,
                    change: start(sound, Chord::note(60), 100, 6_500),
                    sample: 6_500
                }
            ),
            message(
                3,
                7_000,
                MessageKind::Repeat {
                    repeat: PAD_1,
                    change: RepeatChange::End,
                    sample: 7_000
                }
            ),
            message(4, 10_001, set_value(0, REPEAT.id, 0)),
            message(5, 12_500, note_on(0, 0, sound, 60, 100)),
            message(6, 13_000, note_off(0)),
        ]
    );
}

#[test]
fn letting_go_of_repeat_ends_the_held_repeats() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.let_go(15_000, Button::Repeat);
    rig.step(29_000);
    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (15_000, PAD_1, RepeatChange::End),
        ]
    );
    // The pad stays held, sounding nothing.
    assert_eq!(rig.control.notes.held_pads().collect::<Vec<_>>(), [0]);

    rig.release(30_000, 0);
    rig.step(31_000);
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_pad_held_before_repeat_keeps_its_plain_note() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.hit(6_500, 0, 100);
    rig.press(7_000, Button::Repeat);
    rig.release(8_000, 0);
    rig.step(9_000);

    assert_eq!(
        rig.sent()[1..],
        [
            message(1, 6_500, note_on(0, 0, sound, 60, 100)),
            message(2, 8_000, note_off(0)),
        ]
    );
}

#[test]
fn a_release_at_a_steps_sample_comes_after_it() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(12_000, 0);
    rig.step(12_001);
    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (12_000, PAD_1, RepeatChange::End),
        ]
    );
    // The step at 12,000 sounds to its end, 240 ticks on.
    assert_eq!(sounding_ends(&rig), [15_000]);

    // A step at 18,000 would sound until 21,000.
    rig.step(19_000);
    assert_eq!(sounding_ends(&rig), []);
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn pressure_sets_the_velocity_of_the_next_steps() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.queue(
        8_000,
        Input::PadPressure {
            pad: 0,
            pressure: 40,
        },
    );
    rig.queue(
        9_000,
        Input::PadPressure {
            pad: 0,
            pressure: 0,
        },
    );
    rig.step(10_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (8_000, PAD_1, RepeatChange::Velocity(40)),
            (9_000, PAD_1, RepeatChange::Velocity(1)),
        ]
    );
    assert_eq!(
        rig.control
            .player
            .repeating(PAD_1)
            .map(|repeat| repeat.velocity),
        Some(1)
    );

    // With VELOCITY off every step plays at 127.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);
    rig.control.settings.set(VELOCITY.id, 0);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.queue(
        8_000,
        Input::PadPressure {
            pad: 0,
            pressure: 40,
        },
    );
    rig.step(10_000);

    assert_eq!(
        repeats(&rig.sent()),
        [(6_500, PAD_1, start(sound, Chord::note(60), 127, 6_500))]
    );
}

#[test]
fn a_midi_note_repeats_the_pad_it_plays() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = rig.synth_on(2);
    rig.tap(0, Button::Play);
    let pad_3 = RepeatId::Pad { track: 0, pad: 2 };

    rig.press(100, Button::Repeat);
    rig.note_on(6_500, 62, 100);
    rig.queue(
        8_000,
        Input::NotePressure {
            note: 62,
            pressure: 50,
        },
    );
    rig.queue(9_000, Input::ChannelPressure { pressure: 30 });
    rig.note_off(10_000, 62);
    rig.step(11_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, pad_3, start(sound, Chord::note(60), 100, 6_500)),
            (8_000, pad_3, RepeatChange::Velocity(50)),
            (9_000, pad_3, RepeatChange::Velocity(30)),
            (10_000, pad_3, RepeatChange::End),
        ]
    );
}

#[test]
fn channel_pressure_changes_every_repeat_in_one_event() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = rig.synth_on(0);
    for track in &mut rig.control.project.tracks {
        track.pads = [Some(sound); 12];
    }
    // On each track MIDI notes hold every pad's repeat, the held arpeggio and the kept one formed.
    for (track, button) in (0..4).zip([Button::T1, Button::T2, Button::T3, Button::T4]) {
        let at = 1_000 * u64::from(track);
        rig.tap(at, button);
        rig.tap(at + 10, Button::Repeat);
        for pad in 0..12 {
            rig.note_on(at + 20 + u64::from(pad), 12 * track + pad, 100);
        }
        rig.tap(at + 40, Button::PadsKeys);
        rig.note_on(at + 50, 100 + 2 * track, 100);
        keep(&mut rig, at + 60);
        rig.note_on(at + 70, 101 + 2 * track, 100);
        stop_keeping(&mut rig, at + 80);
        rig.step(at + 100);
    }
    rig.sent();
    while rig.producer.free() > MAX_MESSAGES_PER_EVENT {
        rig.producer
            .push(message(u32::MAX, 0, MessageKind::StopPreview))
            .unwrap();
    }

    rig.queue(5_000, Input::ChannelPressure { pressure: 30 });
    rig.step(5_100);

    assert_eq!(
        repeats(&rig.sent())
            .into_iter()
            .map(|(_, _, change)| change)
            .collect::<Vec<_>>(),
        [RepeatChange::Velocity(30); REPEATS]
    );
}

#[test]
fn a_midi_note_repeating_under_repeat_spoils_its_tap() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);

    rig.press(100, Button::Repeat);
    rig.note_on(110, 60, 100);
    rig.note_off(120, 60);
    rig.let_go(130, Button::Repeat);
    rig.step(140);

    assert_eq!(rig.control.project.tracks[0].value(REPEAT.id), 0);
}

#[test]
fn a_hit_on_a_repeating_pad_holds_its_repeat() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    // MIDI note 60 plays pad 1 too.
    rig.note_on(7_000, 60, 90);
    rig.release(8_000, 0);
    rig.step(9_000);
    assert!(rig.control.player.repeating(PAD_1).is_some());
    rig.note_off(10_000, 60);
    rig.step(11_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (7_000, PAD_1, RepeatChange::Velocity(90)),
            (10_000, PAD_1, RepeatChange::End),
        ]
    );
}

#[test]
fn in_keys_mode_held_keys_join_one_arpeggio() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    let key = |pitch, down| RepeatChange::Key {
        key: Chord::note(pitch),
        down,
    };

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    // A key joining takes its hit's velocity, as a hit on a pad's repeat does.
    rig.hit(7_000, 4, 80);
    rig.note_on(7_500, 67, 80);
    rig.release(8_000, 0);
    rig.release(8_500, 4);
    rig.step(9_000);
    assert!(rig.control.player.repeating(HELD_ARP).is_some());
    rig.note_off(10_000, 67);
    rig.step(11_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, HELD_ARP, start(sound, Chord::note(60), 100, 6_500)),
            (7_000, HELD_ARP, key(64, true)),
            (7_000, HELD_ARP, RepeatChange::Velocity(80)),
            (7_500, HELD_ARP, key(67, true)),
            (8_000, HELD_ARP, key(60, false)),
            (8_500, HELD_ARP, key(64, false)),
            (10_000, HELD_ARP, key(67, false)),
        ]
    );
    assert_eq!(rig.control.player.repeating(HELD_ARP), None);
}

#[test]
fn letting_go_of_repeat_ends_an_arpeggio_of_many_keys_in_one_message() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;

    // 53 keys: the 12 pads and 41 MIDI notes.
    rig.press(100, Button::Repeat);
    for pad in 0..12 {
        rig.hit(200 + u64::from(pad), pad, 100);
    }
    for note in 12..53 {
        rig.note_on(300 + u64::from(note), note, 100);
    }
    rig.step(1_000);
    rig.sent();
    // Room for exactly one event's messages.
    rig.fill_the_message_queue();
    rig.consumer.pop();
    rig.let_go(2_000, Button::Repeat);
    rig.step(2_001);

    assert_eq!(repeats(&rig.sent()), [(2_000, HELD_ARP, RepeatChange::End)]);
}

#[test]
fn a_chord_key_joins_as_its_chord() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    // Triads.
    rig.control.project.tracks[0].set(CHORD.id, 1);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    rig.step(8_000);

    let triad = Chord {
        pitch: 60,
        shape: 145,
    };
    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, HELD_ARP, start(sound, triad, 100, 6_500)),
            (
                7_000,
                HELD_ARP,
                RepeatChange::Key {
                    key: triad,
                    down: false
                }
            ),
        ]
    );
}

#[test]
fn no_repeat_under_cancel_a_held_step_or_the_shape_wait() {
    for (name, hold) in [("CANCEL", Button::Cancel), ("a held step", Button::Step(0))] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        rig.synth_on(0);

        rig.press(100, Button::Repeat);
        rig.press(110, hold);
        rig.hit(120, 0, 100);
        rig.release(130, 0);
        rig.step(140);

        assert_eq!(repeats(&rig.sent()), [], "{name}");
    }

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = rig.synth_on(0);
    ask_for_a_shape(&mut rig);
    rig.press(100, Button::Repeat);
    rig.hit(110, 0, 100);
    rig.release(120, 0);
    rig.step(130);

    let sent = rig.sent();
    assert_eq!(repeats(&sent), []);
    assert!(sent.contains(&message(0, 110, note_on(0, 0, sound, 60, 100))));
}

#[test]
fn a_length_turn_reaches_the_player() {
    let first_step_ends = |rig: &mut Rig<'_>, turn: bool| {
        rig.tap(10, Button::Play);
        rig.press(11, Button::Repeat);
        if turn {
            // Length 100%.
            rig.turn(11, 3, 50);
        }
        rig.hit(11, 0, 100);
        rig.step(12);
        sounding_ends(rig)
    };

    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    // A grid step, 480 ticks, from tick 0.
    assert_eq!(first_step_ends(&mut rig, true), [6_010]);

    let source_queue = Queue::new();
    let mut source = Rig::new(&source_queue);
    source.synth_on(0);
    source.control.project.tracks[0].set(REPEAT_LENGTH.id, 100);
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);
    rig.open();
    assert_eq!(first_step_ends(&mut rig, false), [6_010]);
}

/// A rig playing from 0 with a synth on pad 1 of T1 and REC on.
fn recording(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
    let mut rig = Rig::new(queue);
    let sound = synth_playing(&mut rig);
    rig.tap(10, Button::Rec);
    (rig, sound)
}

/// The notes of T1.
fn on_t1(rig: &Rig<'_>) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[0].tracks[0])
}

/// A note of `sound` at C4 that a step at velocity 100 puts at `place` of bar 1, 50% of a
/// sixteenth long.
fn stepped(place: u16, sound: SoundNumber) -> Note {
    Note {
        bar: 0,
        place,
        length: 240,
        sound,
        pitch: 60,
        velocity: 100,
        curve: None,
        extras: Extras::NEW,
    }
}

#[test]
fn each_step_records_a_note_at_its_grid_position_length_long() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(19_000, 0);
    rig.step(20_000);

    assert_eq!(
        on_t1(&rig),
        [480, 960, 1_440].map(|place| stepped(place, sound))
    );
    assert_eq!(count(&rig, sound), 3);
}

#[test]
fn a_step_records_the_velocity_it_played_at() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.queue(
        8_000,
        Input::PadPressure {
            pad: 0,
            pressure: 40,
        },
    );
    rig.release(19_000, 0);
    rig.step(20_000);

    assert_eq!(
        on_t1(&rig),
        [
            stepped(480, sound),
            Note {
                velocity: 40,
                ..stepped(960, sound)
            },
            Note {
                velocity: 40,
                ..stepped(1_440, sound)
            },
        ]
    );
}

#[test]
fn steps_record_with_the_swing_taken_out() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    // Swing 75%.
    rig.press(20, Button::Tempo);
    rig.turn(21, 2, 25);
    rig.let_go(22, Button::Tempo);

    // Tick 720 is where a pair's second step is heard, which stands for tick 480.
    rig.press(100, Button::Repeat);
    rig.hit(9_000, 0, 100);
    rig.release(9_500, 0);
    rig.step(10_000);

    assert_eq!(on_t1(&rig), [stepped(480, sound)]);
}

#[test]
fn an_arpeggio_records_what_it_plays() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    rig.control.project.tracks[0].mode = PadMode::Keys;

    rig.press(100, Button::Repeat);
    // Chord.
    rig.turn(110, 1, 5);
    rig.hit(6_500, 0, 100);
    // A second key joins from the next step.
    rig.hit(6_600, 4, 100);
    rig.release(29_000, 0);
    rig.release(29_000, 4);
    rig.step(30_000);

    let key = |place, pitch| Note {
        pitch,
        ..stepped(place, sound)
    };
    assert_eq!(
        on_t1(&rig),
        [
            key(480, 60),
            key(960, 60),
            key(960, 64),
            key(1_440, 60),
            key(1_440, 64),
            key(1_920, 60),
            key(1_920, 64),
        ]
    );
    assert_eq!(count(&rig, sound), 7);
}

#[test]
fn a_step_replaces_a_note_at_its_start() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    let old = Note {
        length: 100,
        velocity: 50,
        ..stepped(960, sound)
    };
    put(&mut rig, 0, 0, &[old]);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(13_000, 0);
    rig.step(14_000);

    assert_eq!(on_t1(&rig), [480, 960].map(|place| stepped(place, sound)));
    // The second step took the old note's place, so it counts one more only.
    assert_eq!(count(&rig, sound), 2);
}

#[test]
fn an_early_first_step_is_recorded_for_after_its_grid_position() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);

    // Tick 320 is nearest tick 480, at sample 6,000.
    rig.press(100, Button::Repeat);
    rig.hit(4_000, 0, 100);
    rig.release(4_500, 0);
    rig.step(5_000);

    assert_eq!(on_t1(&rig), [stepped(480, sound)]);
    // The pattern would play the note at 6,000, though the step sounded already.
    assert_eq!(moments(&mut rig), [(0, 6_001)]);
}

#[test]
fn a_step_before_the_patterns_start_is_dropped_and_one_on_its_first_tick_goes_in_at_the_beat() {
    /// A rig whose count-in has four beats from 1,000, so the pattern starts at 97,000, with steps
    /// in it that count for ticks before the pattern's start.
    fn count_in(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
        let mut rig = Rig::new(queue);
        let sound = rig.synth_on(0);
        rig.tap(0, Button::Rec);
        rig.tap(1_000, Button::Play);
        rig.press(2_000, Button::Repeat);
        rig.hit(3_000, 0, 100);
        rig.release(30_000, 0);
        (rig, sound)
    }

    let queue = Queue::new();
    let (mut rig, sound) = count_in(&queue);
    rig.step(110_000);
    assert_eq!(on_t1(&rig), []);
    assert_eq!(count(&rig, sound), 0);

    let queue = Queue::new();
    let (mut rig, sound) = count_in(&queue);
    // Tick 7,640 of the run is nearest the pattern's first, 7,680.
    rig.hit(96_500, 0, 100);
    rig.release(97_500, 0);
    rig.step(96_900);
    assert_eq!(on_t1(&rig), []);

    rig.step(110_000);
    assert_eq!(on_t1(&rig), [stepped(0, sound)]);
    assert_eq!(count(&rig, sound), 1);
}

#[test]
fn a_step_snapped_back_before_a_tempo_change_records_after_it() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    // One click, which starts a new run at tick 969.
    rig.press(12_000, Button::Tempo);
    rig.turn(12_100, 0, 1);
    rig.let_go(12_200, Button::Tempo);

    // Tick 1,000 is nearest tick 960, which lies before the run's first tick.
    rig.press(12_300, Button::Repeat);
    rig.hit(12_500, 0, 100);
    rig.release(12_600, 0);
    rig.step(13_000);

    assert_eq!(on_t1(&rig), [stepped(960, sound)]);
    assert_eq!(moments(&mut rig), [(0, 12_500 + 1_024)]);
}

#[test]
#[allow(unsafe_code)]
fn the_event_after_a_recorded_step_waits_for_room_for_its_versions() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.release(12_000, 0);
    rig.step(7_000);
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

    // The step at the release's sample comes first, and its version leaves too little room for
    // the release.
    rig.step(12_100);
    assert_eq!(on_t1(&rig), [480, 960].map(|place| stepped(place, sound)));
    assert!(rig.control.player.repeating(PAD_1).is_some());

    versions(&mut rig);
    rig.step(12_200);
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
#[allow(unsafe_code)]
fn steps_stop_recording_once_full() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);
    fill_until(&rig, RESERVE);
    // SAFETY: the store lives while no step runs.
    let block = unsafe { rig.notes.store() }.take();

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.step(7_000);
    assert_eq!(said(&rig), Some(("Full", RECORD)));
    assert_eq!(on_t1(&rig), []);

    // With room again the pass stays full.
    // SAFETY: as above.
    unsafe { rig.notes.store() }.give_back(block);
    rig.step(13_000);
    assert_eq!(said(&rig), Some(("Full", RECORD)));
    assert_eq!(on_t1(&rig), []);
    assert_eq!(count(&rig, sound), 0);
}

#[test]
fn stopped_repeats_record_nothing() {
    let queue = Queue::new();
    let (mut rig, sound) = recording(&queue);

    rig.press(100, Button::Repeat);
    rig.hit(6_500, 0, 100);
    rig.tap(13_000, Button::Stop);
    rig.step(14_000);
    assert_eq!(on_t1(&rig), [480, 960].map(|place| stepped(place, sound)));

    // The held repeat runs on while stopped, with REC armed too.
    rig.tap(15_000, Button::Rec);
    rig.step(50_000);
    assert!(rig.control.player.repeating(PAD_1).is_some());
    assert!(matches!(rig.control.rec, Rec::Armed(_)));

    // REC turns on with PLAY, which records none of the steps heard before.
    rig.release(55_000, 0);
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.tap(60_000, Button::Play);
    rig.step(61_000);
    assert_eq!(rig.control.rec, Rec::On);
    assert_eq!(on_t1(&rig), [480, 960].map(|place| stepped(place, sound)));
    assert_eq!(count(&rig, sound), 2);
}

/// T1's kept arpeggio.
const KEPT_ARP: RepeatId = RepeatId::Arp {
    track: 0,
    kept: true,
};

/// The start of a kept repeat, as `start` gives a held one.
fn kept(sound: SoundNumber, key: Chord, velocity: u8, heard: u64) -> RepeatChange {
    RepeatChange::Start {
        sound,
        key,
        velocity,
        kept: true,
        heard,
    }
}

/// SHIFT at `sample` and REPEAT under it a sample later.
fn keep(rig: &mut Rig<'_>, sample: u64) {
    rig.press(sample, Button::Shift);
    rig.press(sample + 1, Button::Repeat);
}

/// REPEAT and SHIFT let go of at `sample` and a sample later.
fn stop_keeping(rig: &mut Rig<'_>, sample: u64) {
    rig.let_go(sample, Button::Repeat);
    rig.let_go(sample + 1, Button::Shift);
}

/// Whether the player runs `id`, kept.
fn runs_kept(rig: &Rig<'_>, id: RepeatId) -> bool {
    rig.control
        .player
        .repeating(id)
        .is_some_and(|running| running.kept)
}

#[test]
fn shift_repeat_and_a_pad_keep_it_running_after_its_release() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    stop_keeping(&mut rig, 8_000);
    rig.step(40_000);
    assert_eq!(
        repeats(&rig.sent()),
        [(6_500, PAD_1, kept(sound, Chord::note(60), 100, 6_500))]
    );
    assert!(runs_kept(&rig, PAD_1));

    // The same again stops it, and its hit sounds nothing.
    keep(&mut rig, 40_100);
    rig.hit(40_500, 0, 100);
    rig.release(41_000, 0);
    rig.step(42_000);
    let sent = rig.sent();
    assert_eq!(repeats(&sent), [(40_500, PAD_1, RepeatChange::End)]);
    assert!(
        !sent
            .iter()
            .any(|sent| matches!(sent.kind, MessageKind::NoteOn { .. }))
    );
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn repeat_first_then_shift_does_not_keep() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    rig.press(100, Button::Repeat);
    rig.press(110, Button::Shift);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    rig.step(8_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, start(sound, Chord::note(60), 100, 6_500)),
            (7_000, PAD_1, RepeatChange::End),
        ]
    );
}

#[test]
fn stop_ends_every_kept_repeat() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    synth_playing(&mut rig);
    rig.synth_on(1);
    let pad_2 = RepeatId::Pad { track: 0, pad: 1 };

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.hit(6_600, 1, 100);
    rig.release(7_000, 0);
    rig.release(7_100, 1);
    stop_keeping(&mut rig, 8_000);
    rig.tap(13_000, Button::Stop);
    rig.step(14_000);
    assert!(
        rig.sent()
            .iter()
            .any(|sent| (sent.at, sent.kind) == (13_000, MessageKind::Stop))
    );
    assert_eq!(rig.control.player.repeating(PAD_1), None);
    assert_eq!(rig.control.player.repeating(pad_2), None);

    // Stopped too.
    keep(&mut rig, 20_000);
    rig.hit(20_500, 0, 100);
    rig.release(21_000, 0);
    stop_keeping(&mut rig, 22_000);
    rig.step(30_000);
    assert!(runs_kept(&rig, PAD_1));
    rig.tap(40_000, Button::Stop);
    rig.step(41_000);
    assert!(
        rig.sent()
            .iter()
            .any(|sent| (sent.at, sent.kind) == (40_000, MessageKind::Silence))
    );
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn a_source_whose_repeat_stop_ended_holds_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    // Pad 1 kept and still held at STOP.
    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    stop_keeping(&mut rig, 7_000);
    rig.tap(13_000, Button::Stop);
    // MIDI note 60 plays pad 1 too: its repeat ends at its release, though pad 1 is still held.
    rig.press(20_000, Button::Repeat);
    rig.note_on(20_500, 60, 100);
    rig.note_off(21_000, 60);
    rig.release(22_000, 0);
    rig.step(23_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, kept(sound, Chord::note(60), 100, 6_500)),
            (20_500, PAD_1, start(sound, Chord::note(60), 100, 20_500)),
            (21_000, PAD_1, RepeatChange::End),
        ]
    );
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn letting_go_of_repeat_leaves_kept_repeats_running() {
    // Pad 1 kept at velocity 90 and still held, then pad 2 held under REPEAT or T1's REPEAT, which
    // goes off at 15,000.
    let ends: [fn(&mut Rig<'_>); 2] = [
        |rig| {
            rig.press(7_000, Button::Repeat);
            rig.hit(7_500, 1, 100);
            rig.let_go(15_000, Button::Repeat);
        },
        |rig| {
            rig.menu(7_000, 8);
            rig.page(7_010, 3);
            rig.tap(7_020, Button::Ok);
            rig.hit(7_500, 1, 100);
            rig.tap(15_000, Button::Ok);
        },
    ];
    for (name, end) in ["REPEAT", "the Repeat page"].into_iter().zip(ends) {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        let sound = synth_playing(&mut rig);
        let other = rig.synth_on(1);
        let pad_2 = RepeatId::Pad { track: 0, pad: 1 };

        keep(&mut rig, 100);
        rig.hit(6_500, 0, 90);
        stop_keeping(&mut rig, 6_600);
        end(&mut rig);
        rig.step(16_000);

        assert_eq!(
            repeats(&rig.sent()),
            [
                (6_500, PAD_1, kept(sound, Chord::note(60), 90, 6_500)),
                (7_500, pad_2, start(other, Chord::note(60), 100, 7_500)),
                (15_000, pad_2, RepeatChange::End),
            ],
            "{name}"
        );
        assert_eq!(
            rig.control
                .player
                .repeating(PAD_1)
                .map(|running| (running.kept, running.velocity)),
            Some((true, 90)),
            "{name}"
        );
    }
}

#[test]
fn a_kept_pad_blinks_with_the_beat() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    synth_playing(&mut rig);

    // Pad 1 is selected, and its steps sound at 24,000 and 36,000.
    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    stop_keeping(&mut rig, 8_000);
    rig.step(24_000);
    assert!(rig.lit().contains(&pad(0)));
    rig.step(36_000);
    assert!(!rig.lit().contains(&pad(0)));

    // Stopped, from its first step at 10,000.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    keep(&mut rig, 100);
    rig.hit(10_000, 0, 100);
    rig.release(10_500, 0);
    stop_keeping(&mut rig, 11_000);
    rig.step(20_000);
    assert!(rig.lit().contains(&pad(0)));
    rig.step(30_000);
    assert!(!rig.lit().contains(&pad(0)));

    // In KEYS mode the pads of its keys, the root's too.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.hit(6_600, 4, 100);
    rig.release(7_000, 0);
    rig.release(7_100, 4);
    stop_keeping(&mut rig, 8_000);
    rig.step(24_000);
    assert!(rig.lit().contains(&pad(0)) && rig.lit().contains(&pad(4)));
    rig.step(36_000);
    assert!(!rig.lit().contains(&pad(0)) && !rig.lit().contains(&pad(4)));
}

#[test]
fn keys_under_shift_repeat_become_a_kept_arpeggio_and_any_key_stops_it() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.hit(7_000, 4, 100);
    rig.release(8_000, 0);
    rig.release(8_500, 4);
    rig.step(9_000);
    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, KEPT_ARP, kept(sound, Chord::note(60), 100, 6_500)),
            (
                7_000,
                KEPT_ARP,
                RepeatChange::Key {
                    key: Chord::note(64),
                    down: true
                }
            ),
        ]
    );
    assert_eq!(
        rig.control.player.repeat_keys(KEPT_ARP),
        [Chord::note(60), Chord::note(64)]
    );

    // Two keys together: the first stops it, and the second starts nothing while the first is
    // held.
    rig.hit(10_000, 2, 100);
    rig.hit(10_000, 7, 100);
    rig.step(11_000);
    assert_eq!(
        repeats(&rig.sent()),
        [(10_000, KEPT_ARP, RepeatChange::End)]
    );
    assert_eq!(rig.control.player.repeating(KEPT_ARP), None);

    rig.release(12_000, 2);
    rig.release(12_000, 7);
    rig.hit(13_000, 7, 100);
    rig.step(14_000);
    assert_eq!(
        repeats(&rig.sent()),
        [(13_000, KEPT_ARP, kept(sound, Chord::note(67), 100, 13_000))]
    );
}

#[test]
fn keys_played_with_repeat_beside_a_kept_arpeggio_run_their_own() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);
    rig.control.project.tracks[0].mode = PadMode::Keys;

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    stop_keeping(&mut rig, 7_100);
    rig.press(8_000, Button::Repeat);
    rig.hit(8_500, 2, 100);
    rig.step(9_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, KEPT_ARP, kept(sound, Chord::note(60), 100, 6_500)),
            (8_500, HELD_ARP, start(sound, Chord::note(62), 100, 8_500)),
        ]
    );
    assert!(runs_kept(&rig, KEPT_ARP));
}

#[test]
fn a_midi_key_under_shift_repeat_keeps_running() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    keep(&mut rig, 100);
    rig.note_on(6_500, 60, 100);
    rig.note_off(7_000, 60);
    rig.step(8_000);

    assert_eq!(
        repeats(&rig.sent()),
        [(6_500, PAD_1, kept(sound, Chord::note(60), 100, 6_500))]
    );
    assert!(runs_kept(&rig, PAD_1));
}

/// The header's end with Syn 1 selected in PADS mode.
const SYN_1_TAIL: [(&str, Color); 2] = [("Syn 1", TEXT), ("Pads", DIM)];

/// Shows PATTERN's Repeat page and OK on its Keep, by sample 100.
fn ask_to_keep(rig: &mut Rig<'_>) {
    rig.menu(0, 8);
    rig.page(10, 3);
    for at in [20, 30, 40, 50, 60] {
        rig.tap(at, Button::Down);
    }
    rig.tap(70, Button::Ok);
}

#[test]
fn the_keep_line_waits_and_keeps_what_is_played() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.menu(0, 8);
    rig.page(10, 3);
    rig.step(20);
    assert!(shows(
        &rig.control,
        &repeat_page_of(SYN_1_TAIL, "Off", "None", 0)
    ));

    ask_to_keep(&mut rig);
    rig.step(100);
    assert!(shows(
        &rig.control,
        &repeat_page_of(SYN_1_TAIL, "Off", "Play to keep", 5)
    ));

    rig.hit(200, 0, 100);
    rig.release(300, 0);
    rig.step(400);
    assert!(runs_kept(&rig, PAD_1));

    rig.tap(500, Button::Ok);
    rig.step(600);
    assert!(shows(
        &rig.control,
        &repeat_page_of(SYN_1_TAIL, "Off", "1 running", 5)
    ));

    // A kept arpeggio counts one.
    rig.control.project.tracks[0].mode = PadMode::Keys;
    rig.tap(700, Button::Ok);
    rig.hit(800, 4, 100);
    rig.release(900, 4);
    rig.tap(1_000, Button::Ok);
    rig.step(1_100);
    assert!(runs_kept(&rig, KEPT_ARP));
    rig.control.project.tracks[0].mode = PadMode::Pads;
    assert!(shows(
        &rig.control,
        &repeat_page_of(SYN_1_TAIL, "Off", "2 running", 5)
    ));
}

#[test]
fn the_keep_wait_ends_without_keeping() {
    let ends: [fn(&mut Rig<'_>); 5] = [
        |rig| rig.tap(100, Button::Ok),
        |rig| rig.tap(100, Button::Cancel),
        |rig| rig.tap(100, Button::T2),
        |rig| {
            rig.press(100, Button::PadsKeys);
            rig.let_go(100 + HOLD, Button::PadsKeys);
        },
        |rig| rig.page(100, 0),
    ];
    for (name, end) in ["OK", "CANCEL", "T2", "PADS/KEYS", "PAGE + 1"]
        .into_iter()
        .zip(ends)
    {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        let sound = rig.synth_on(0);
        rig.control.project.tracks[1].put(0, Some(sound));
        ask_to_keep(&mut rig);
        end(&mut rig);
        let at = 100 + HOLD + 10;
        rig.hit(at, 0, 100);
        rig.release(at + 10, 0);
        rig.step(at + 20);

        assert_eq!(repeats(&rig.sent()), [], "{name}");
    }
}

#[test]
fn a_hit_with_repeat_on_a_kept_pad_holds_it_and_it_stays_kept() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = synth_playing(&mut rig);

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    stop_keeping(&mut rig, 7_100);
    rig.press(8_000, Button::Repeat);
    rig.hit(8_500, 0, 60);
    rig.release(9_000, 0);
    rig.let_go(9_500, Button::Repeat);
    rig.step(10_000);

    assert_eq!(
        repeats(&rig.sent()),
        [
            (6_500, PAD_1, kept(sound, Chord::note(60), 100, 6_500)),
            (8_500, PAD_1, RepeatChange::Velocity(60)),
        ]
    );
    assert!(runs_kept(&rig, PAD_1));
}

#[test]
fn deleting_a_kept_sound_ends_its_repeat() {
    let queue = Queue::new();
    let (mut rig, _) = recording(&queue);

    keep(&mut rig, 100);
    rig.hit(6_500, 0, 100);
    rig.release(7_000, 0);
    stop_keeping(&mut rig, 7_100);
    // POOL lands on Syn 1, and OK opens its Delete picker, its question and deletes it.
    rig.menu(8_000, 5);
    rig.tap(8_100, Button::Ok);
    rig.tap(8_200, Button::Ok);
    rig.tap(8_300, Button::Ok);
    rig.step(9_000);
    assert_eq!(rig.control.player.repeating(PAD_1), None);

    rig.step(30_000);
    assert_eq!(on_t1(&rig), []);
}

#[test]
fn opening_a_project_ends_every_repeat() {
    let queue = Queue::new();
    let mut rig = two_projects(&queue);
    // T1's REPEAT on, so pad 1 holds its repeat through the switch's STOP.
    rig.control.project.tracks[0].set(REPEAT.id, 1);
    rig.hit(500, 0, 100);
    rig.step(600);
    assert!(rig.control.player.repeating(PAD_1).is_some());

    pick_open(&mut rig, 1_000, &[Button::Down]);
    rig.finish(2_000);
    assert_eq!(rig.control.project_number, 2);
    assert_eq!(rig.control.player.repeating(PAD_1), None);

    // Its release sends nothing.
    rig.sent();
    rig.release(3_000, 0);
    rig.step(3_100);
    assert_eq!(repeats(&rig.sent()), []);
}

#[test]
fn shift_repeat_keeps_nothing_under_a_picker() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.menu(0, 2);
    // The push of encoder 1 opens the sound picker.
    rig.tap(10, Button::Push(0));

    keep(&mut rig, 100);
    rig.hit(200, 0, 100);
    rig.release(300, 0);
    stop_keeping(&mut rig, 400);
    rig.step(500);

    assert!(rig.control.view.picker.is_some());
    assert_eq!(repeats(&rig.sent()), []);
    assert_eq!(rig.control.player.repeating(PAD_1), None);
}

#[test]
fn keeping_stops_a_kept_repeat_from_an_empty_pad_or_with_no_sound() {
    for mode in [PadMode::Pads, PadMode::Keys] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        let sound = synth_playing(&mut rig);
        rig.control.project.tracks[0].mode = mode;
        let id = if mode == PadMode::Pads {
            PAD_1
        } else {
            KEPT_ARP
        };

        keep(&mut rig, 100);
        rig.hit(6_500, 0, 100);
        rig.release(7_000, 0);
        rig.step(8_000);
        assert!(runs_kept(&rig, id), "{mode:?}");
        // Pad 1 empty, so no sound is selected either.
        rig.control.project.put(0, None);
        rig.hit(9_000, 0, 100);
        rig.release(9_500, 0);
        rig.step(10_000);

        let sent = rig.sent();
        assert_eq!(
            repeats(&sent),
            [
                (6_500, id, kept(sound, Chord::note(60), 100, 6_500)),
                (9_000, id, RepeatChange::End),
            ],
            "{mode:?}"
        );
        assert!(
            !sent
                .iter()
                .any(|sent| matches!(sent.kind, MessageKind::NoteOn { .. })),
            "{mode:?}"
        );
        assert_eq!(rig.control.player.repeating(id), None, "{mode:?}");
    }
}
