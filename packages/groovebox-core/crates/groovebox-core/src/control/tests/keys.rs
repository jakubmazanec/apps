//! In KEYS mode the pads play the project's key and scale from pad 1 up (S4). At 120 BPM in 4/4 a
//! beat is 24,000 samples.

use super::holds::pads_lit;
use super::pattern::{count, entered, notes_in, put};
use super::*;
use crate::param::{CHORD, OWN_SHAPE};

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
