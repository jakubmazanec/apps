//! What a pad does under a hold of CANCEL, COPY or steps: the first pressed of them decides, and
//! under CANCEL or COPY a pad only points and the pads it would act on blink. At 120 BPM in 4/4 a
//! beat is 24,000 samples.

use super::keys::a_minor;
use super::pattern::{entered, notes_in, put};
use super::*;
use crate::param::CHORD;
use crate::store::note::Note;
use std::vec;
use view::{Picker, Screen};

/// A new project on T1, STEP shown, with Syn 1 on pads 1 and 3, pad 1 selected and Syn 2 on pad
/// 2.
fn pads(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber, SoundNumber) {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let syn_2 = rig.synth_on(1);
    rig.control.project.put(2, Some(syn_1));
    (rig, syn_1, syn_2)
}

/// The notes of track 1 of pattern 1.
fn on(rig: &Rig<'_>) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[0].tracks[0])
}

/// The pads that are lit.
pub(super) fn pads_lit(rig: &Rig<'_>) -> Vec<u32> {
    rig.lit()
        .into_iter()
        .filter(|&bit| bit < Lights::STEP)
        .collect()
}

/// Holds `holder`, hits pad 2 or MIDI note 61, which is pad 2 too, and lets go of both, from
/// `sample` to 30 samples later.
fn point(rig: &mut Rig<'_>, sample: u64, holder: Button, midi: bool) {
    rig.press(sample, holder);
    if midi {
        rig.note_on(sample + 10, 61, 100);
        rig.note_off(sample + 20, 61);
    } else {
        rig.hit(sample + 10, 1, 100);
        rig.release(sample + 20, 1);
    }
    rig.let_go(sample + 30, holder);
}

#[test]
fn under_cancel_or_copy_a_pad_only_points() {
    for holder in [Button::Cancel, Button::Copy] {
        for midi in [false, true] {
            let queue = Queue::new();
            let (mut rig, syn_1, _) = pads(&queue);
            // CANCEL's release would remove the notes of the cell if it were a tap.
            put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);

            point(&mut rig, 10, holder, midi);
            rig.step(128);

            assert_eq!(rig.sent(), [], "{holder:?} {midi}");
            assert_eq!(rig.track().selected_pad, Some(0));
            assert_eq!(rig.track().selected_sound, Some(syn_1));
            assert_eq!(rig.control.cursor_lane(), 0);
            assert_eq!(on(&rig), [entered(0, syn_1, 60)]);
        }

        // While recording no take goes in at the release.
        let queue = Queue::new();
        let (mut rig, _, _) = pads(&queue);
        rig.control.settings.set(COUNT_IN.id, 0);
        rig.press(0, Button::Rec);
        rig.press(0, Button::Play);
        rig.let_go(1, Button::Rec);
        rig.let_go(1, Button::Play);
        rig.step(2);
        assert_eq!(rig.control.rec, Rec::On);
        rig.sent();

        point(&mut rig, 10, holder, false);
        rig.step(128);

        assert_eq!(rig.sent(), [], "{holder:?}");
        assert_eq!(on(&rig), []);
    }
}

#[test]
fn the_first_of_cancel_copy_and_a_step_decides_a_pad() {
    let queue = Queue::new();
    let (mut rig, _, syn_2) = pads(&queue);

    // Step 5 held, then CANCEL: the pad acts as under a step.
    rig.press(10, Button::Step(4));
    rig.press(20, Button::Cancel);
    rig.hit(30, 1, 100);
    rig.release(40, 1);
    rig.let_go(50, Button::Cancel);
    rig.let_go(60, Button::Step(4));
    rig.step(128);
    assert_eq!(
        rig.sent(),
        [
            message(0, 30, note_on(0, 0, syn_2, 60, 100)),
            // Number 1 is the version of the note that went in.
            message(2, 40, note_off(0))
        ]
    );
    assert_eq!(on(&rig), [entered(4, syn_2, 60)]);

    // CANCEL, then step 5: the pad only points, and the note stays. Pad 3's Syn 1 has no notes,
    // so no clear is asked.
    rig.press(200, Button::Cancel);
    rig.press(210, Button::Step(4));
    rig.hit(220, 2, 100);
    rig.release(230, 2);
    rig.let_go(240, Button::Step(4));
    rig.let_go(250, Button::Cancel);
    rig.step(300);
    assert_eq!(rig.sent(), []);
    assert_eq!(on(&rig), [entered(4, syn_2, 60)]);

    // COPY, then CANCEL: the pad only points.
    rig.press(400, Button::Copy);
    rig.press(410, Button::Cancel);
    rig.hit(420, 1, 100);
    rig.release(430, 1);
    rig.let_go(440, Button::Cancel);
    rig.let_go(450, Button::Copy);
    rig.step(500);
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.track().selected_pad, Some(0));
}

#[test]
fn a_cancel_pressed_under_a_step_never_decides_a_pad() {
    // Step 5 held, then CANCEL, then step 5 let go: pad 2 plays and selects, as without CANCEL.
    let queue = Queue::new();
    let (mut rig, _, syn_2) = pads(&queue);
    rig.press(10, Button::Step(4));
    rig.press(20, Button::Cancel);
    rig.let_go(30, Button::Step(4));
    rig.hit(40, 1, 100);
    rig.release(50, 1);
    rig.let_go(60, Button::Cancel);
    rig.step(128);
    assert_eq!(
        rig.sent(),
        [
            message(0, 40, note_on(0, 0, syn_2, 60, 100)),
            message(1, 50, note_off(0))
        ]
    );
    assert_eq!(rig.track().selected_pad, Some(1));
}

#[test]
fn a_cancel_or_copy_pressed_under_the_other_never_decides_a_pad() {
    // CANCEL then COPY, or COPY then CANCEL, and the first let go: pad 2 plays.
    for (first, second) in [
        (Button::Cancel, Button::Copy),
        (Button::Copy, Button::Cancel),
    ] {
        let queue = Queue::new();
        let (mut rig, _, syn_2) = pads(&queue);
        rig.press(10, first);
        rig.press(20, second);
        rig.let_go(30, first);
        rig.hit(40, 1, 100);
        rig.release(50, 1);
        rig.let_go(60, second);
        rig.step(128);
        assert_eq!(
            rig.sent(),
            [
                message(0, 40, note_on(0, 0, syn_2, 60, 100)),
                message(1, 50, note_off(0))
            ],
            "{first:?} then {second:?}"
        );
        assert_eq!(rig.track().selected_pad, Some(1));
    }
}

#[test]
fn a_step_under_cancel_or_copy_does_nothing() {
    // A step held on its own shows the values of its notes.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = pads(&queue);
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);
    rig.press(10, Button::Step(4));
    rig.step(100);
    assert!(rig.control.held_values.is_some());

    for holder in [Button::Cancel, Button::Copy] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = pads(&queue);
        put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);

        // Step 5 has a note and step 6 has none.
        rig.press(10, holder);
        rig.tap(20, Button::Step(4));
        rig.tap(30, Button::Step(5));
        rig.press(40, Button::Step(4));
        rig.step(40 + REPEAT_DELAY);
        assert!(rig.control.held_values.is_none(), "{holder:?}");
        assert!(rig.control.held_steps().next().is_none());
        rig.let_go(40 + REPEAT_DELAY, Button::Step(4));
        rig.let_go(50 + REPEAT_DELAY, holder);
        rig.step(100 + REPEAT_DELAY);

        assert_eq!(on(&rig), [entered(4, syn_1, 60)]);
        assert_eq!(rig.control.view.steps.place, 0);
        assert_eq!(rig.sent(), []);
    }

    // Under MENU a step still shows its screen.
    let queue = Queue::new();
    let (mut rig, _, _) = pads(&queue);
    rig.press(10, Button::Cancel);
    rig.menu(20, 7);
    rig.step(100);
    assert_eq!(rig.control.view.screen, Screen::Settings);
}

#[test]
fn a_taken_cancel_or_copy_makes_no_pad_point() {
    // CANCEL or COPY pressed under MENU, MENU let go.
    for holder in [Button::Cancel, Button::Copy] {
        let queue = Queue::new();
        let (mut rig, _, syn_2) = pads(&queue);
        rig.press(10, Button::Menu);
        rig.press(20, holder);
        rig.let_go(30, Button::Menu);
        rig.hit(40, 1, 100);
        rig.release(50, 1);
        rig.let_go(60, holder);
        rig.step(128);
        assert_eq!(
            rig.sent(),
            [
                message(0, 40, note_on(0, 0, syn_2, 60, 100)),
                message(1, 50, note_off(0))
            ],
            "{holder:?}"
        );
        assert_eq!(rig.track().selected_pad, Some(1));
    }

    // SHIFT + CANCEL, SHIFT let go, CANCEL held.
    let queue = Queue::new();
    let (mut rig, _, syn_2) = pads(&queue);
    rig.press(10, Button::Shift);
    rig.press(20, Button::Cancel);
    rig.let_go(30, Button::Shift);
    rig.hit(40, 1, 100);
    rig.release(50, 1);
    rig.step(128);
    assert_eq!(
        rig.sent(),
        [
            message(0, 40, note_on(0, 0, syn_2, 60, 100)),
            message(1, 50, note_off(0))
        ]
    );
    assert_eq!(rig.track().selected_pad, Some(1));

    // A picker open and CANCEL held: CANCEL belongs to the picker.
    let queue = Queue::new();
    let (mut rig, _, syn_2) = pads(&queue);
    rig.menu(10, 2);
    rig.tap(20, Button::Ok);
    rig.step(30);
    assert!(matches!(rig.control.view.picker, Some((Picker::Sound, _))));
    let selected = rig.track().selected_pad;
    rig.press(40, Button::Cancel);
    rig.hit(50, 1, 100);
    rig.release(60, 1);
    rig.let_go(70, Button::Cancel);
    rig.step(128);
    assert_eq!(
        rig.sent(),
        [
            message(0, 50, note_on(0, 0, syn_2, 60, 100)),
            message(1, 60, note_off(0))
        ]
    );
    assert_eq!(rig.track().selected_pad, selected);
    assert!(matches!(rig.control.view.picker, Some((Picker::Sound, _))));
}

#[test]
fn the_pads_with_notes_blink_with_the_beat_under_cancel_or_copy() {
    let blinking = |on: bool| if on { vec![pad(0), pad(2)] } else { vec![] };
    // Notes of Syn 1 only: pads 1 and 3 have notes, pad 2 has none.
    for holder in [Button::Cancel, Button::Copy] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = pads(&queue);
        put(
            &mut rig,
            0,
            0,
            &[entered(0, syn_1, 60), entered(8, syn_1, 62)],
        );

        // Stopped: beats from the press, on for the first half.
        rig.press(10_000, holder);
        for (sample, lit) in [
            (10_001, true),
            (21_999, true),
            (22_000, false),
            (33_999, false),
            (34_000, true),
        ] {
            rig.step(sample);
            assert_eq!(pads_lit(&rig), blinking(lit), "{holder:?} at {sample}");
            assert!(rig.lit().contains(&track(0)));
        }

        // CANCEL or COPY let go: pad 1, the selected one, is lit steadily again.
        rig.let_go(40_000, holder);
        rig.step(46_000);
        assert_eq!(pads_lit(&rig), [pad(0)]);

        // Playing: with the music's beat.
        rig.tap(50_000, Button::Play);
        rig.press(50_100, holder);
        let mut seen = [false; 2];
        for sample in (51_000..150_000).step_by(3_000) {
            rig.step(sample);
            let on = rig.control.player.beat_on(sample);
            assert_eq!(pads_lit(&rig), blinking(on), "{holder:?} at {sample}");
            seen[usize::from(on)] = true;
        }
        assert_eq!(seen, [true, true]);
    }
}

#[test]
fn in_keys_mode_the_keys_with_notes_blink() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = pads(&queue);
    rig.tap(0, Button::PadsKeys);
    // Syn 1 at C4 and E4, Syn 2 at D4. C#4 is held as a MIDI note, which lights its key.
    put(
        &mut rig,
        0,
        0,
        &[
            entered(0, syn_1, 60),
            entered(4, syn_1, 64),
            entered(8, syn_2, 62),
        ],
    );
    rig.note_on(500, 61, 100);

    rig.press(1_000, Button::Cancel);
    rig.step(1_001);
    assert_eq!(pads_lit(&rig), [pad(0), pad(1), pad(4)]);
    rig.step(13_001);
    assert_eq!(pads_lit(&rig), [pad(1)]);

    rig.note_off(14_000, 61);
    rig.let_go(14_000, Button::Cancel);
    rig.step(14_100);
    assert_eq!(pads_lit(&rig), [pad(0)]);

    // Under COPY every key blinks.
    rig.press(20_000, Button::Copy);
    rig.step(20_001);
    assert_eq!(pads_lit(&rig), (0..12).map(pad).collect::<Vec<_>>());
    rig.step(32_001);
    assert_eq!(pads_lit(&rig), []);

    // With no note of Syn 1 none blinks.
    for holder in [Button::Cancel, Button::Copy] {
        let queue = Queue::new();
        let (mut rig, _, syn_2) = pads(&queue);
        rig.tap(0, Button::PadsKeys);
        put(&mut rig, 0, 0, &[entered(8, syn_2, 62)]);
        rig.press(1_000, holder);
        for sample in [1_001, 13_001] {
            rig.step(sample);
            assert_eq!(pads_lit(&rig), [pad(0)], "{holder:?} at {sample}");
        }
    }
}

#[test]
fn a_chord_key_under_a_held_step_adds_its_chord_and_takes_it_off() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let sound = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    rig.press(10, Button::Step(0));

    rig.hit(20, 0, 100);
    rig.release(21, 0);
    rig.step(30);
    assert_eq!(on(&rig), [57, 60, 64].map(|pitch| entered(0, sound, pitch)));

    rig.hit(40, 0, 100);
    rig.release(41, 0);
    rig.step(50);
    assert_eq!(on(&rig), []);

    // C4 alone is in the chord, so it goes and nothing is added.
    put(&mut rig, 0, 0, &[entered(0, sound, 60)]);
    rig.hit(60, 0, 100);
    rig.release(61, 0);
    rig.step(70);
    assert_eq!(on(&rig), []);
}
