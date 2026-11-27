//! SHIFT + CANCEL takes back the last action on the notes and a second press puts it back: a step
//! tap, OK or CANCEL on a cell, everything under one hold of the steps, the NOTE panel from open to
//! close and a whole recording pass. At 120 BPM in 4/4 a beat is 24,000 samples and a tick 12.5.

use super::pattern::{count, entered, fill_until, notes_in, put, ready, versions};
use super::sample_sounds::library;
use super::*;
use crate::store::Tree;
use crate::store::note::Note;
use view::StepCursor;

/// A new project on T1, STEP shown, with Syn 1 on pad 1, selected, and Syn 2 on pad 2.
fn two_synths(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber, SoundNumber) {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let syn_2 = rig.synth_on(1);
    (rig, syn_1, syn_2)
}

/// `two_synths` with Syn 2 on T2's pad 1 too, whose REC and PLAY at 0 started a pass without a
/// count-in in one bar, which loops every 96,000 samples.
fn recording(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber, SoundNumber) {
    let (mut rig, syn_1, syn_2) = two_synths(queue);
    rig.control.project.tracks[1].put(0, Some(syn_2));
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.press(0, Button::Rec);
    rig.press(0, Button::Play);
    rig.let_go(1, Button::Rec);
    rig.let_go(1, Button::Play);
    rig.step(2);
    assert_eq!(rig.control.rec, Rec::On);
    (rig, syn_1, syn_2)
}

/// The notes of track `track` of pattern 1.
fn on(rig: &Rig<'_>, track: usize) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[0].tracks[track])
}

/// SHIFT + CANCEL with CANCEL down at `sample`, stepped past.
fn shift_cancel(rig: &mut Rig<'_>, sample: u64) {
    rig.press(sample, Button::Shift);
    rig.tap(sample, Button::Cancel);
    rig.let_go(sample + 2, Button::Shift);
    rig.step(sample + 10);
}

/// A hit of pad 1 at `hit` with velocity 100 and its release at `release`.
fn hit_and_release(rig: &mut Rig<'_>, hit: u64, release: u64) {
    rig.hit(hit, 0, 100);
    rig.release(release, 0);
}

/// A note of Syn 1 at C4 with velocity 100 in bar 1, as a hit records it.
fn played(place: u16, length: u32, sound: SoundNumber) -> Note {
    Note {
        bar: 0,
        place,
        length,
        sound,
        pitch: 60,
        velocity: 100,
        curve: None,
    }
}

#[test]
fn shift_cancel_takes_back_a_tapped_note_and_again_puts_it_back() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    rig.step(200);
    let tapped = rig.control.project.patterns[0].tracks[0];
    assert_eq!(notes_in(&rig, tapped), [entered(4, syn_1, 60)]);
    versions(&mut rig);

    shift_cancel(&mut rig, 1_000);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(
        versions(&mut rig),
        [Version {
            number: 1,
            moment: 1_000 + budget::EDIT_LEAD as u64,
            track: 0,
            tree: Tree(None)
        }]
    );
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
    assert_eq!(count(&rig, syn_1), 0);

    shift_cancel(&mut rig, 2_000);
    assert_eq!(rig.control.project.patterns[0].tracks[0], tapped);
    assert_eq!(said(&rig), Some(("Redo", ACCENT)));
    assert_eq!(count(&rig, syn_1), 1);

    shift_cancel(&mut rig, 3_000);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn a_new_change_after_an_undo_lets_go_of_the_redo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    shift_cancel(&mut rig, 200);
    rig.tap(300, Button::Step(8));
    rig.step(400);
    assert_eq!(on(&rig, 0), [entered(8, syn_1, 60)]);

    shift_cancel(&mut rig, 500);
    assert_eq!(on(&rig, 0), []);
    shift_cancel(&mut rig, 600);
    assert_eq!(on(&rig, 0), [entered(8, syn_1, 60)]);
}

#[test]
fn nothing_to_undo_says_so() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    // Notes put by hand are no action.
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);

    shift_cancel(&mut rig, 100);

    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
    assert_eq!(versions(&mut rig), []);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
}

#[test]
fn ok_and_cancel_on_cells_are_one_action_each() {
    // CANCEL takes the chord's two notes on STEP, and on ROLL only the one of the row's pitch.
    for (screen, removed) in [(0, 2), (1, 1)] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = two_synths(&queue);
        let chord = [entered(3, syn_1, 60), entered(3, syn_1, 64)];
        put(&mut rig, 0, 0, &chord);
        rig.menu(0, screen);
        rig.step(10);
        rig.control.view.roll.pitch = 60;
        let added = entered(0, syn_1, 60);

        rig.tap(100, Button::Ok);
        rig.step(110);
        rig.control.view.steps = StepCursor { bar: 0, step: 3 };
        rig.tap(200, Button::Cancel);
        rig.step(210);
        assert_eq!(on(&rig, 0), [&[added][..], &chord[removed..]].concat());

        shift_cancel(&mut rig, 300);
        assert_eq!(on(&rig, 0), [added, chord[0], chord[1]], "screen {screen}");
    }
}

#[test]
fn undo_acts_on_every_screen_and_moves_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &library());
    rig.open();
    let syn_1 = rig.synth_on(0);
    let syn_2 = rig.synth_on(1);
    put(&mut rig, 0, 0, &[entered(2, syn_1, 60)]);
    rig.control.project.tracks[1].put(0, Some(syn_2));
    rig.control.project.patterns[0].bars = 2;
    // Step 5 of bar 2 on T2, then T1, bar 1 and SOUND.
    rig.tap(100, Button::T2);
    rig.step(110);
    rig.control.view.steps = StepCursor { bar: 1, step: 0 };
    rig.tap(200, Button::Step(4));
    rig.tap(300, Button::T1);
    rig.step(310);
    rig.control.view.steps = StepCursor { bar: 0, step: 0 };
    rig.menu(400, 2);
    rig.step(500);
    let tapped = [Note {
        bar: 1,
        ..entered(4, syn_2, 60)
    }];
    assert_eq!(on(&rig, 1), tapped);
    let on_t2 = |rig: &Rig<'_>| rig.control.project.pool.get(syn_2).unwrap().on_tracks[1];
    assert_eq!(on_t2(&rig), 1);
    versions(&mut rig);
    let (view, lit, pad) = (rig.control.view, rig.lit(), rig.track().selected_pad);

    shift_cancel(&mut rig, 1_000);
    assert_eq!(on(&rig, 1), []);
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| version.track)
            .collect::<Vec<_>>(),
        [1]
    );
    assert_eq!((count(&rig, syn_2), on_t2(&rig)), (0, 0));
    assert_eq!(rig.control.project.track, 0);
    assert_eq!(rig.control.view, view);
    assert_eq!(rig.lit(), lit);
    assert_eq!(rig.track().selected_pad, pad);

    // On SAMPLES inside drums/ it acts too, and the folder stays.
    rig.menu(1_100, 9);
    rig.tap(1_200, Button::Ok);
    rig.step(1_300);
    assert!(rig.control.view.samples.folder.is_some());
    let view = rig.control.view;
    shift_cancel(&mut rig, 1_400);
    assert_eq!(on(&rig, 1), tapped);
    assert_eq!(rig.control.view, view);
}

#[test]
fn shift_cancel_acts_at_its_press_whichever_button_goes_up_first() {
    // On STEP, then on ROLL.
    for screen in [0, 1] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = two_synths(&queue);
        let under = entered(0, syn_1, 60);
        put(&mut rig, 0, 0, &[under]);
        rig.menu(0, screen);
        rig.tap(100, Button::Step(4));
        rig.step(110);
        // The cursor back on the note put by hand, which CANCEL alone would remove.
        rig.control.view.steps = StepCursor { bar: 0, step: 0 };
        rig.control.view.roll.pitch = 60;
        let tapped = on(&rig, 0);

        // SHIFT goes up first: the press undoes and CANCEL's release removes nothing.
        rig.press(200, Button::Shift);
        rig.press(210, Button::Cancel);
        rig.step(215);
        assert_eq!(on(&rig, 0), [under], "screen {screen}");
        rig.let_go(220, Button::Shift);
        rig.let_go(230, Button::Cancel);
        rig.step(300);
        assert_eq!(on(&rig, 0), [under], "screen {screen}");

        // CANCEL goes up first: the press redoes.
        rig.press(400, Button::Shift);
        rig.press(410, Button::Cancel);
        rig.step(415);
        assert_eq!(on(&rig, 0), tapped, "screen {screen}");
        rig.let_go(420, Button::Cancel);
        rig.let_go(430, Button::Shift);
        rig.step(500);
        assert_eq!(on(&rig, 0), tapped, "screen {screen}");
    }
}

#[test]
fn with_a_picker_or_a_question_open_shift_cancel_is_cancel() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    rig.step(110);
    versions(&mut rig);

    // POOL, on Syn 1: its Delete picker and then its question.
    rig.menu(200, 5);
    rig.tap(210, Button::Ok);
    rig.step(220);
    assert!(rig.control.view.picker.is_some());
    shift_cancel(&mut rig, 300);
    assert_eq!(rig.control.view.picker, None);
    rig.tap(400, Button::Ok);
    rig.tap(410, Button::Ok);
    rig.step(420);
    assert!(rig.control.view.question.is_some());
    shift_cancel(&mut rig, 500);
    assert_eq!(rig.control.view.question, None);

    // Under MENU or PAGE it is taken.
    for (sample, overlay) in [(600, Button::Menu), (700, Button::Page)] {
        rig.press(sample, overlay);
        shift_cancel(&mut rig, sample + 10);
        rig.let_go(sample + 50, overlay);
    }
    rig.step(800);

    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
    assert_eq!(versions(&mut rig), []);
    shift_cancel(&mut rig, 900);
    assert_eq!(on(&rig, 0), []);
}

#[test]
fn with_the_panel_open_or_a_step_held_shift_cancel_does_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    // The cursor is on the tapped note, whose panel OK opens.
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert!(rig.control.view.note_panel.is_some());
    versions(&mut rig);
    let view = rig.control.view;

    shift_cancel(&mut rig, 300);
    assert_eq!(rig.control.view, view);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
    assert_eq!(said(&rig), None);
    assert_eq!(versions(&mut rig), []);

    rig.tap(400, Button::Cancel);
    rig.press(500, Button::Step(2));
    shift_cancel(&mut rig, 600);
    assert_eq!(rig.control.encoder_items(), NOTE);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
    assert_eq!(said(&rig), None);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn everything_under_one_hold_of_the_steps_is_one_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);
    rig.press(100, Button::Step(4));
    rig.hit(200, 1, 100);
    rig.release(210, 1);
    rig.turn(300, 1, -10);
    rig.tap(400, Button::Step(8));
    rig.let_go(500, Button::Step(4));
    rig.step(600);
    let held = [
        Note {
            velocity: 117,
            ..entered(4, syn_1, 60)
        },
        entered(4, syn_2, 60),
        entered(8, syn_1, 60),
    ];
    assert_eq!(on(&rig, 0), held);
    versions(&mut rig);

    shift_cancel(&mut rig, 1_000);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
    assert_eq!(versions(&mut rig).len(), 1);
    shift_cancel(&mut rig, 2_000);
    assert_eq!(on(&rig, 0), held);

    // A second hold, whose pad 2 takes Syn 2's note out again, is an action of its own.
    rig.press(3_000, Button::Step(4));
    rig.hit(3_100, 1, 100);
    rig.release(3_110, 1);
    rig.let_go(3_200, Button::Step(4));
    rig.step(3_300);
    assert_eq!(on(&rig, 0), [held[0], held[2]]);
    shift_cancel(&mut rig, 4_000);
    assert_eq!(on(&rig, 0), held);
}

#[test]
fn a_hold_that_changed_nothing_leaves_the_action_before_undoable() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    rig.press(200, Button::Step(8));
    rig.let_go(200 + HOLD, Button::Step(8));
    rig.step(300 + HOLD);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);

    shift_cancel(&mut rig, 400 + HOLD);

    assert_eq!(on(&rig, 0), []);
}

#[test]
fn the_panel_from_open_to_close_is_one_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.tap(100, Button::Ok);
    rig.turn(200, 0, 2);
    rig.turn(300, 1, -5);
    rig.tap(400, Button::Cancel);
    rig.step(500);
    assert_eq!(rig.control.view.note_panel, None);
    assert_eq!(
        on(&rig, 0),
        [Note {
            pitch: 62,
            velocity: 122,
            ..entered(0, syn_1, 60)
        }]
    );
    versions(&mut rig);

    shift_cancel(&mut rig, 1_000);

    assert_eq!(on(&rig, 0), [entered(0, syn_1, 60)]);
    assert_eq!(versions(&mut rig).len(), 1);
}

#[test]
fn a_recording_pass_is_one_action_with_whatever_changed_during_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    rig.tap(30_000, Button::T2);
    hit_and_release(&mut rig, 48_000, 49_000);
    rig.tap(50_000, Button::Step(12));
    rig.tap(60_000, Button::Rec);
    rig.step(61_000);
    let pass = rig.control.project.patterns[0].tracks;
    assert_eq!((on(&rig, 0).len(), on(&rig, 1).len()), (1, 2));
    versions(&mut rig);

    shift_cancel(&mut rig, 70_000);
    assert_eq!((on(&rig, 0), on(&rig, 1)), (Vec::new(), Vec::new()));
    let moment = 70_000 + budget::EDIT_LEAD as u64;
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| (version.track, version.moment))
            .collect::<Vec<_>>(),
        [(0, moment), (1, moment)]
    );
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (0, 0));

    shift_cancel(&mut rig, 80_000);
    assert_eq!(rig.control.project.patterns[0].tracks, pass);
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (1, 2));
}

#[test]
fn a_pass_that_recorded_nothing_leaves_the_action_before_undoable() {
    let queue = Queue::new();
    let (mut rig, _, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    rig.tap(200, Button::Play);
    rig.tap(10_000, Button::Rec);
    rig.tap(20_000, Button::Rec);
    rig.step(30_000);
    assert_eq!(rig.control.rec, Rec::Off);

    shift_cancel(&mut rig, 40_000);

    assert_eq!(on(&rig, 0), []);
}

#[test]
fn undo_while_recording_takes_back_the_pass_so_far_and_recording_goes_on() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    hit_and_release(&mut rig, 48_000, 49_000);
    rig.step(50_000);
    let two = [played(1_920, 80, syn_1), played(3_840, 80, syn_1)];
    assert_eq!(on(&rig, 0), two);

    shift_cancel(&mut rig, 60_000);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(rig.control.rec, Rec::On);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
    shift_cancel(&mut rig, 62_000);
    assert_eq!(on(&rig, 0), two);
    assert_eq!(said(&rig), Some(("Redo", ACCENT)));

    hit_and_release(&mut rig, 72_000, 73_000);
    rig.step(74_000);
    assert_eq!(on(&rig, 0).len(), 3);
    shift_cancel(&mut rig, 80_000);
    assert_eq!(on(&rig, 0), two);
}

#[test]
fn a_pad_held_over_an_undo_while_recording_goes_in_as_the_next_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    rig.hit(48_000, 0, 100);
    shift_cancel(&mut rig, 50_000);
    assert_eq!(on(&rig, 0), []);

    rig.release(60_000, 0);
    rig.step(61_000);
    let held = played(3_840, 960, syn_1);
    assert_eq!(on(&rig, 0), [held]);

    shift_cancel(&mut rig, 70_000);
    assert_eq!(on(&rig, 0), []);
    shift_cancel(&mut rig, 80_000);
    assert_eq!(on(&rig, 0), [held]);
}

#[test]
#[allow(unsafe_code)]
fn an_undo_while_recording_lets_a_full_pass_record_again() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    rig.hit(30_000, 0, 100);
    rig.step(30_128);
    fill_until(&rig, RESERVE);
    // SAFETY: the store lives while no step runs.
    let block = unsafe { rig.notes.store() }.take();
    rig.release(31_000, 0);
    rig.step(31_128);
    assert_eq!(on(&rig, 0), [played(1_920, 80, syn_1)]);
    assert_eq!(said(&rig), Some(("Full", RECORD)));

    // SAFETY: as above. The block goes back, so the note memory has room again.
    let mut store = unsafe { rig.notes.store() };
    store.hold(Tree(Some(block)));
    store.release(Tree(Some(block)), None);
    shift_cancel(&mut rig, 32_000);
    assert_eq!(on(&rig, 0), []);
    hit_and_release(&mut rig, 48_000, 49_000);
    rig.step(50_000);

    assert_eq!(on(&rig, 0), [played(3_840, 80, syn_1)]);
}

#[test]
fn a_kept_version_waits_for_the_latest_report_before_its_blocks_are_reused() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    // A note on every sixteenth of 4 bars, on several leaves.
    let notes: Vec<Note> = (0..4)
        .flat_map(|bar| {
            (0..16).map(move |sixteenth| Note {
                bar,
                ..entered(sixteenth, syn_1, 60)
            })
        })
        .collect();
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Step(0));
    rig.step(200);
    let [removed] = versions(&mut rig)[..] else {
        panic!("one version");
    };

    // A new action lets go of the kept tree, whose own blocks, its root and the leaf the note left,
    // wait for the version that removed the note: nothing else does.
    rig.tap(300, Button::Step(1));
    rig.step(400);
    let before = ready(&rig);
    rig.applied(removed.number, 500);

    assert!(ready(&rig) > before);
}
