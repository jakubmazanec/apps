//! SHIFT + CANCEL takes back the last action on the notes and a second press puts it back: a step
//! tap, OK or CANCEL on a cell, everything under one hold of the steps, the cell's context menu
//! from open to close and a whole recording pass. At 120 BPM in 4/4 a beat is 24,000 samples and a
//! tick 12.5.

use super::library::row;
use super::pattern::{count, entered, fill_until, notes_in, put, ready, versions};
use super::pool::asking;
use super::sample_sounds::library;
use super::timing::{SYN_1, THREE_FOUR, bar_at, bars_page, choose, meter, on_bars, playing_4_bars};
use super::*;
use crate::extras::Extras;
use crate::project::FOUR_FOUR;
use crate::store::Tree;
use crate::store::note::Note;
use view::StepCursor;

/// A new project on T1, STEP shown, with Syn 1 on pad 1, selected, and Syn 2 on pad 2.
pub(super) fn two_synths(
    queue: &Queue<Message, MESSAGE_QUEUE>,
) -> (Rig<'_>, SoundNumber, SoundNumber) {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let syn_2 = rig.synth_on(1);
    (rig, syn_1, syn_2)
}

/// `two_synths` with Syn 2 on T2's pad 1 too, whose REC and PLAY at 0 started a pass without a
/// count-in in one bar, which loops every 96,000 samples.
pub(super) fn recording(
    queue: &Queue<Message, MESSAGE_QUEUE>,
) -> (Rig<'_>, SoundNumber, SoundNumber) {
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
pub(super) fn on(rig: &Rig<'_>, track: usize) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[0].tracks[track])
}

/// SHIFT + CANCEL with CANCEL down at `sample`, stepped past.
pub(super) fn shift_cancel(rig: &mut Rig<'_>, sample: u64) {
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
        extras: Extras::NEW,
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
            tree: Tree(None),
            queued: false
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
fn a_note_put_where_notes_were_just_cleared_undoes_with_the_clearing() {
    for [clear, enter] in [
        [Button::Step(4); 2],
        [Button::Ok; 2],
        [Button::Cancel, Button::Ok],
    ] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = two_synths(&queue);
        let recorded = played(4 * 480, 80, syn_1);
        put(&mut rig, 0, 0, &[recorded]);
        rig.control.view.steps.place = 4 * 480;
        rig.tap(100, clear);
        rig.step(200);
        assert_eq!(on(&rig, 0), [], "{clear:?}");
        rig.tap(300, enter);
        rig.step(400);
        assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)], "{clear:?}");

        shift_cancel(&mut rig, 500);
        assert_eq!(on(&rig, 0), [recorded], "{clear:?}");
        shift_cancel(&mut rig, 600);
        assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)], "{clear:?}");
    }
}

#[test]
fn a_note_put_elsewhere_or_later_is_its_own_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[played(4 * 480, 80, syn_1)]);
    // Step 5 cleared, then a note on step 9: the clearing stays.
    rig.tap(100, Button::Step(4));
    rig.tap(200, Button::Step(8));
    shift_cancel(&mut rig, 300);
    assert_eq!(on(&rig, 0), []);

    // One on step 5 after the one on step 9 is not put there straight away.
    rig.tap(400, Button::Step(8));
    rig.tap(500, Button::Step(4));
    shift_cancel(&mut rig, 600);
    assert_eq!(on(&rig, 0), [entered(8, syn_1, 60)]);

    // On ROLL another pitch is another cell.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.menu(0, 1);
    rig.control.view.roll.pitch = 60;
    rig.tap(100, Button::Ok);
    rig.tap(200, Button::Up);
    rig.tap(300, Button::Ok);
    rig.step(400);
    assert_eq!(on(&rig, 0), [entered(0, syn_1, 61)]);
    shift_cancel(&mut rig, 500);
    assert_eq!(on(&rig, 0), []);
}

#[test]
fn a_note_put_after_the_pass_that_cleared_its_step_leaves_the_pass() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    hit_and_release(&mut rig, 48_000, 49_000);
    rig.tap(60_000, Button::Step(4));
    rig.tap(70_000, Button::Rec);
    rig.tap(80_000, Button::Step(4));
    rig.step(90_000);
    let kept = played(3_840, 80, syn_1);
    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60), kept]);

    shift_cancel(&mut rig, 91_000);

    assert_eq!(on(&rig, 0), [kept]);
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
        rig.control.view.steps = StepCursor {
            bar: 0,
            place: 3 * 480,
        };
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
    rig.control.view.steps = StepCursor { bar: 1, place: 0 };
    rig.tap(200, Button::Step(4));
    rig.tap(300, Button::T1);
    rig.step(310);
    rig.control.view.steps = StepCursor { bar: 0, place: 0 };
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
        rig.control.view.steps = StepCursor { bar: 0, place: 0 };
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

    // SOUND's Pad page: the sound picker. Then POOL, on Syn 1: the question of its menu's Delete.
    rig.menu(200, 2);
    rig.tap(210, Button::Ok);
    rig.step(220);
    assert!(rig.control.view.picker.is_some());
    shift_cancel(&mut rig, 300);
    assert_eq!(rig.control.view.picker, None);
    rig.menu(390, 5);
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
fn with_the_menu_open_or_a_step_held_shift_cancel_does_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(100, Button::Step(4));
    // The cursor is on the tapped note, whose menu OK opens.
    rig.shift_ok(200);
    rig.step(210);
    assert!(rig.control.view.context_menu.is_some());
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
fn the_menu_from_open_to_close_is_one_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.shift_ok(100);
    rig.turn(200, 0, 2);
    rig.turn(300, 1, -5);
    rig.tap(400, Button::Cancel);
    rig.step(500);
    assert_eq!(rig.control.view.context_menu, None);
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

    // A new action lets go of the kept tree. Its root waits for the version that removed the note;
    // the leaf the note left stays held by the trees `put` folded through, so nothing else waits.
    rig.tap(300, Button::Step(1));
    rig.step(400);
    let before = ready(&rig);
    rig.applied(removed.number, 500);

    assert!(ready(&rig) > before);
}

/// A note of `sound` at C4 at the start of bar `bar`, from 0.
pub(super) fn in_bar(bar: u16, sound: SoundNumber) -> Note {
    Note {
        bar,
        ..entered(0, sound, 60)
    }
}

/// Puts `notes` on track 1 of pattern slot `pattern` one at a time by hand and counts them in their
/// sounds, as `put` does, but lets go of each tree it replaces.
#[allow(unsafe_code)]
pub(super) fn put_each(rig: &mut Rig<'_>, pattern: u16, notes: impl IntoIterator<Item = Note>) {
    // SAFETY: the store lives while no step runs.
    let mut store = unsafe { rig.notes.store() };
    for note in notes {
        let tree = &mut rig.control.project.patterns[usize::from(pattern)].tracks[0];
        let (next, _) = store.insert(*tree, note);
        store.hold(next);
        store.release(*tree, None);
        *tree = next;
        rig.control.counted(pattern, 0, note.sound, 1);
    }
}

#[test]
fn undo_brings_back_the_notes_a_shorter_length_cut() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    let notes = [in_bar(0, syn_1), in_bar(2, syn_1), in_bar(3, syn_1)];
    put(&mut rig, 0, 0, &notes);
    put(&mut rig, 0, 1, &[in_bar(3, syn_2)]);
    rig.control.view.steps.bar = 3;
    on_bars(&mut rig, 0);
    // 2 bars, the row above 4 bars.
    choose(&mut rig, 100, 0, &[Button::Up]);
    rig.step(110);
    assert_eq!(
        rig.control.view.question,
        Some(Question::DeleteNotes {
            count: 3,
            change: Change::Length(2),
            undoable: true
        })
    );
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(
        (on(&rig, 0), on(&rig, 1)),
        (Vec::from([notes[0]]), Vec::new())
    );
    assert_eq!(rig.control.view.steps.bar, 1);

    shift_cancel(&mut rig, 300);
    assert_eq!(rig.control.project.patterns[0].bars, 4);
    assert_eq!(
        (on(&rig, 0), on(&rig, 1)),
        (notes.to_vec(), Vec::from([in_bar(3, syn_2)]))
    );
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (3, 1));
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
    assert_eq!(rig.control.view.steps.bar, 1);

    shift_cancel(&mut rig, 400);
    assert_eq!(rig.control.project.patterns[0].bars, 2);
    assert_eq!(
        (on(&rig, 0), on(&rig, 1)),
        (Vec::from([notes[0]]), Vec::new())
    );
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (1, 0));
    assert_eq!(said(&rig), Some(("Redo", ACCENT)));
}

#[test]
fn undo_of_a_length_cut_while_playing_takes_hold_at_the_next_bar_line() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[in_bar(3, synth)]);
    let cut = rig.control.project.patterns[0].tracks[0];
    // In bar 1: 2 bars, the row above 4 bars, and OK on "Delete 1 note?".
    choose(&mut rig, 50_000, 0, &[Button::Up]);
    rig.tap(50_100, Button::Ok);
    rig.step(50_200);
    assert_eq!(on(&rig, 0), []);
    rig.sent();
    versions(&mut rig);
    // The music wraps after bar 2.
    assert_eq!(bar_at(&mut rig, 192_099), Some(1));
    assert_eq!(bar_at(&mut rig, 192_100), Some(0));

    // In bar 2 of the second pass, which ends at 384,100: the version at once and 4 bars from that
    // bar line on.
    shift_cancel(&mut rig, 300_000);
    assert_eq!(
        versions(&mut rig),
        [Version {
            number: 4,
            moment: 300_000 + budget::EDIT_LEAD as u64,
            track: 0,
            tree: cut,
            queued: false
        }]
    );
    assert_eq!(
        rig.sent(),
        [message(5, 300_000, meter(30_720, 2, 4, FOUR_FOUR))]
    );
    assert_eq!(bar_at(&mut rig, 384_100), Some(2));
    assert_eq!(bar_at(&mut rig, 480_100), Some(3));
    rig.step(480_200);
    assert!(
        rig.control
            .player
            .sounding()
            .any(|note| note.sound == synth)
    );
}

#[test]
fn undo_brings_back_every_patterns_notes_a_signature_cut() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    let last = entered(15, syn_1, 60);
    put(&mut rig, 0, 0, &[last]);
    put(&mut rig, 1, 2, &[last]);
    on_bars(&mut rig, 0);
    // 3/4, the row above 4/4, and OK on "Delete 2 notes?".
    choose(&mut rig, 100, 1, &[Button::Up]);
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(rig.control.project.patterns[1].tracks[2], Tree(None));
    rig.sent();
    versions(&mut rig);

    shift_cancel(&mut rig, 300);

    assert_eq!(rig.control.project.signature, FOUR_FOUR);
    assert_eq!(on(&rig, 0), [last]);
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[1].tracks[2]),
        [last]
    );
    assert_eq!(count(&rig, syn_1), 2);
    // Pattern 2's tree is swapped without a version.
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| version.track)
            .collect::<Vec<_>>(),
        [0]
    );
    assert_eq!(rig.sent(), [message(3, 300, meter(0, 0, 1, FOUR_FOUR))]);
}

#[test]
fn undo_of_a_lengthening_shortens_it_again() {
    let queue = Queue::new();
    let (mut rig, _, _) = two_synths(&queue);
    on_bars(&mut rig, 0);
    // 4 bars, two rows below 1 bar.
    choose(&mut rig, 100, 0, &[Button::Down, Button::Down]);
    rig.step(110);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[0].bars, 4);
    rig.sent();

    shift_cancel(&mut rig, 200);

    assert_eq!(rig.control.project.patterns[0].bars, 1);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
    assert_eq!(rig.sent(), [message(1, 200, meter(0, 0, 1, FOUR_FOUR))]);
}

#[test]
fn a_length_change_during_a_pass_undoes_with_the_pass() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.settings.set(COUNT_IN.id, 0);
    on_bars(&mut rig, 0);
    choose(&mut rig, 60, 0, &[Button::Down, Button::Down]);
    rig.step(70);
    put(&mut rig, 0, 0, &[in_bar(3, syn_1)]);
    rig.press(100, Button::Rec);
    rig.press(100, Button::Play);
    rig.let_go(101, Button::Rec);
    rig.let_go(101, Button::Play);
    hit_and_release(&mut rig, 24_100, 25_100);
    // 2 bars and OK on "Delete 1 note?".
    choose(&mut rig, 30_000, 0, &[Button::Up]);
    rig.tap(30_100, Button::Ok);
    hit_and_release(&mut rig, 48_100, 49_100);
    rig.tap(60_000, Button::Rec);
    rig.step(61_000);
    assert_eq!(rig.control.project.patterns[0].bars, 2);
    assert_eq!(on(&rig, 0).len(), 2);

    shift_cancel(&mut rig, 70_000);

    assert_eq!(rig.control.project.patterns[0].bars, 4);
    assert_eq!(on(&rig, 0), [in_bar(3, syn_1)]);
    assert_eq!(count(&rig, syn_1), 1);
}

#[test]
fn a_cut_over_the_undo_budget_asks_cant_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    // Notes in bars 3 and 4 on every tick at pitch 0, then at pitch 1 and so on.
    let mut notes = (0..).map(|i: u32| Note {
        bar: 2 + (i / 7_680 % 2) as u16,
        place: (i % 7_680) as u16,
        pitch: (i / 15_360) as u8,
        ..in_bar(0, syn_1)
    });
    let mut put_in = 0;
    while {
        // SAFETY: the store lives while no step runs.
        #[allow(unsafe_code)]
        let store = unsafe { rig.notes.store() };
        rig.control.undo_cost(Change::Length(2), &store) <= budget::UNDO_BLOCKS
    } {
        put_each(&mut rig, 0, notes.by_ref().take(1_000));
        put_in += 1_000;
    }
    rig.tap(100, Button::Step(4));
    rig.step(110);
    let tapped = rig.control.project.patterns[0].tracks[0];
    on_bars(&mut rig, 200);
    choose(&mut rig, 300, 0, &[Button::Up]);
    rig.step(310);
    assert_eq!(
        rig.control.view.question,
        Some(Question::DeleteNotes {
            count: put_in,
            change: Change::Length(2),
            undoable: false
        })
    );

    rig.tap(400, Button::Cancel);
    rig.step(410);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[0].bars, 4);
    assert_eq!(rig.control.project.patterns[0].tracks[0], tapped);
    shift_cancel(&mut rig, 500);
    assert_eq!(on(&rig, 0).len() as u32, put_in);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));

    choose(&mut rig, 600, 0, &[Button::Up]);
    rig.tap(700, Button::Ok);
    rig.step(710);
    assert_eq!(rig.control.project.patterns[0].bars, 2);
    assert_eq!(on(&rig, 0), []);
    shift_cancel(&mut rig, 800);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
    assert_eq!(rig.control.project.patterns[0].bars, 2);
}

#[test]
fn a_cut_short_of_room_for_its_undo_asks_cant_undo_too() {
    // One leaf with a cut note, whose undo costs 2: with 2 + `RESERVE` blocks free it is kept.
    for (free, undoable) in [(RESERVE + 1, false), (RESERVE + 2, true)] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = two_synths(&queue);
        put(&mut rig, 0, 0, &[entered(15, syn_1, 60)]);
        fill_until(&rig, free);
        on_bars(&mut rig, 0);

        choose(&mut rig, 100, 1, &[Button::Up]);
        rig.step(110);

        assert_eq!(
            rig.control.view.question,
            Some(Question::DeleteNotes {
                count: 1,
                change: Change::Signature(THREE_FOUR),
                undoable
            }),
            "{free}"
        );
    }
}

#[test]
fn the_usual_question_keeps_the_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    let tail = [entered(12, syn_1, 60), entered(14, syn_1, 60)];
    put(&mut rig, 0, 0, &tail);
    on_bars(&mut rig, 0);
    choose(&mut rig, 100, 1, &[Button::Up]);
    rig.step(110);
    assert_eq!(
        rig.control.view.question,
        Some(Question::DeleteNotes {
            count: 2,
            change: Change::Signature(THREE_FOUR),
            undoable: true
        })
    );

    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(on(&rig, 0), []);
    shift_cancel(&mut rig, 300);

    assert_eq!(on(&rig, 0), tail);
    assert_eq!(rig.control.project.signature, FOUR_FOUR);
}

#[test]
fn the_cant_undo_question_draws_its_first_line() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    on_bars(&mut rig, 0);
    rig.step(20);

    rig.control.view.question = Some(Question::DeleteNotes {
        count: 24,
        change: Change::Signature(THREE_FOUR),
        undoable: false,
    });

    assert!(shows(
        &rig.control,
        &bars_page(
            SYN_1,
            "1 bar",
            "4/4",
            0,
            Some("Can't undo. Delete 24 notes?")
        )
    ));
}

/// Hears the report of every version sent, at `sample`.
pub(super) fn report(rig: &mut Rig<'_>, sample: u64) {
    for version in versions(rig) {
        rig.applied(version.number, sample);
    }
}

/// `recording` with a note put on T1 by hand before the pass, whose first hit went in at 25,000
/// with its version reported: only the pass's undo holds the put note's leaf.
fn one_hit_in(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
    let (mut rig, syn_1, _) = recording(queue);
    put(&mut rig, 0, 0, &[entered(12, syn_1, 60)]);
    hit_and_release(&mut rig, 24_000, 25_000);
    rig.step(26_000);
    report(&mut rig, 27_000);
    (rig, syn_1)
}

#[test]
fn a_pass_short_of_room_drops_its_undo_and_says_undo_lost() {
    let queue = Queue::new();
    let (mut rig, syn_1) = one_hit_in(&queue);
    // The put note's leaf brings the note memory to `RESERVE` free.
    fill_until(&rig, RESERVE - 1);

    hit_and_release(&mut rig, 48_000, 49_000);
    rig.step(50_000);

    assert_eq!(
        on(&rig, 0),
        [
            played(1_920, 80, syn_1),
            played(3_840, 80, syn_1),
            entered(12, syn_1, 60)
        ]
    );
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
    report(&mut rig, 51_000);
    rig.tap(60_000, Button::Rec);
    shift_cancel(&mut rig, 70_000);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_pass_still_short_once_its_undo_is_gone_is_full() {
    let queue = Queue::new();
    let (mut rig, syn_1) = one_hit_in(&queue);
    fill_until(&rig, RESERVE - 2);

    hit_and_release(&mut rig, 48_000, 49_000);
    rig.step(50_000);

    assert_eq!(
        on(&rig, 0),
        [played(1_920, 80, syn_1), entered(12, syn_1, 60)]
    );
    assert_eq!(versions(&mut rig), []);
    assert_eq!(said(&rig), Some(("Full", RECORD)));
    rig.tap(60_000, Button::Rec);
    shift_cancel(&mut rig, 70_000);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_take_dropped_short_of_room_costs_the_pass_no_undo() {
    let queue = Queue::new();
    let (mut rig, _) = one_hit_in(&queue);
    rig.hit(72_000, 0, 100);
    on_bars(&mut rig, 73_000);
    // 3/4, the row above 4/4, cuts the put note, and the held take starts past the new bar's end.
    choose(&mut rig, 73_100, 1, &[Button::Up]);
    rig.tap(73_200, Button::Ok);
    rig.step(74_000);
    report(&mut rig, 75_000);
    fill_until(&rig, RESERVE - 1);

    rig.release(76_000, 0);
    rig.step(77_000);

    assert_eq!(said(&rig), None);
    rig.tap(80_000, Button::Rec);
    shift_cancel(&mut rig, 81_000);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn pressure_short_of_room_drops_the_passs_undo_before_its_curve() {
    let queue = Queue::new();
    let (mut rig, _) = one_hit_in(&queue);
    // A curve's first block needs one more than `RESERVE` free, which the put note's leaf brings.
    fill_until(&rig, RESERVE);

    rig.hit(48_000, 0, 100);
    rig.queue(
        48_250,
        Input::PadPressure {
            pad: 0,
            pressure: 40,
        },
    );
    rig.step(48_400);
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
    rig.release(49_000, 0);
    rig.step(50_000);

    assert!(on(&rig, 0)[1].curve.is_some());
}

#[test]
fn pressure_on_a_started_curve_costs_no_undo() {
    let queue = Queue::new();
    let (mut rig, _) = one_hit_in(&queue);
    let pressure = |pressure| Input::PadPressure { pad: 0, pressure };
    rig.hit(48_000, 0, 100);
    rig.queue(48_250, pressure(40));
    rig.step(48_400);
    // A new curve would need one more block than is free, a point of a started one none.
    fill_until(&rig, RESERVE);

    rig.queue(48_500, pressure(60));
    rig.step(48_600);

    assert_eq!(said(&rig), None);
}

/// `two_synths` whose CANCEL on step 4 took out a chord put there by hand, with its version
/// reported: only the CANCEL's undo holds the chord's leaf.
fn cancelled_chord(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
    let (mut rig, syn_1, _) = two_synths(queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(3, syn_1, 60), entered(3, syn_1, 64)],
    );
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 3 * 480,
    };
    rig.tap(100, Button::Cancel);
    rig.step(110);
    assert_eq!(on(&rig, 0), []);
    report(&mut rig, 200);
    (rig, syn_1)
}

#[test]
fn the_kept_version_of_an_ended_action_gives_way_without_a_word() {
    // On another step and on the one CANCEL cleared, whose action the note then cannot join.
    for step in [4, 3] {
        let queue = Queue::new();
        let (mut rig, syn_1) = cancelled_chord(&queue);
        fill_until(&rig, RESERVE - 1);

        rig.tap(300, Button::Step(step));
        rig.step(310);

        assert_eq!(on(&rig, 0), [entered(u16::from(step), syn_1, 60)]);
        assert_eq!(said(&rig), None);
        shift_cancel(&mut rig, 400);
        assert_eq!(on(&rig, 0), []);
        assert_eq!(said(&rig), Some(("Undo", ACCENT)));
    }
}

#[test]
fn the_kept_version_of_an_ended_action_that_would_free_nothing_stays() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    // The tap's undo keeps the empty track, which frees no block when let go of.
    rig.tap(100, Button::Step(4));
    rig.step(110);
    fill_until(&rig, RESERVE - 1);

    rig.tap(200, Button::Step(8));
    rig.step(210);

    assert_eq!(on(&rig, 0), [entered(4, syn_1, 60)]);
    assert_eq!(said(&rig), Some(("Not enough memory", RECORD)));
    shift_cancel(&mut rig, 300);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn a_tap_still_short_is_refused_with_not_enough_memory() {
    let queue = Queue::new();
    let (mut rig, _) = cancelled_chord(&queue);
    fill_until(&rig, RESERVE - 2);

    rig.tap(300, Button::Step(4));
    rig.step(310);

    assert_eq!(on(&rig, 0), []);
    assert_eq!(said(&rig), Some(("Not enough memory", RECORD)));
    shift_cancel(&mut rig, 400);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_strip_turn_short_of_room_drops_the_holds_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);
    rig.press(100, Button::Step(4));
    // VELOCITY is encoder 2.
    rig.turn(200, 1, -1);
    rig.step(300);
    report(&mut rig, 400);
    fill_until(&rig, RESERVE - 1);

    rig.turn(500, 1, -1);
    rig.step(600);

    assert_eq!(
        on(&rig, 0),
        [Note {
            velocity: 125,
            ..entered(4, syn_1, 60)
        }]
    );
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
}

#[test]
fn a_hit_under_a_held_step_short_of_room_drops_the_edits_undo() {
    // The NOTE edit's first tree is undo's, so it gives way with undo.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);
    rig.press(100, Button::Step(4));
    rig.turn(200, 1, -1);
    rig.step(300);
    report(&mut rig, 400);
    fill_until(&rig, RESERVE - 1);

    rig.hit(500, 1, 100);
    rig.release(510, 1);
    rig.step(600);

    assert_eq!(
        on(&rig, 0),
        [
            Note {
                velocity: 126,
                ..entered(4, syn_1, 60)
            },
            entered(4, syn_2, 60)
        ]
    );
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
}

#[test]
fn a_take_under_the_menu_short_of_room_drops_the_edits_undo() {
    // Under a held step a hit goes into its notes and records nothing; under the menu it records.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    put(&mut rig, 0, 0, &[entered(12, syn_1, 60)]);
    rig.control.view.steps.place = 12 * 480;
    rig.shift_ok(100);
    rig.turn(200, 1, -1);
    rig.step(300);
    report(&mut rig, 400);
    fill_until(&rig, RESERVE - 1);

    hit_and_release(&mut rig, 48_000, 49_000);
    rig.step(50_000);

    assert_eq!(
        on(&rig, 0),
        [
            played(3_840, 80, syn_1),
            Note {
                velocity: 126,
                ..entered(12, syn_1, 60)
            }
        ]
    );
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
}

#[test]
fn a_removal_short_of_room_drops_the_length_changes_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(1, syn_1)]);
    on_bars(&mut rig, 0);
    // 1 bar, the row above 2 bars.
    choose(&mut rig, 100, 0, &[Button::Up]);
    rig.step(110);
    assert_eq!(
        rig.control.view.question,
        Some(Question::DeleteNotes {
            count: 1,
            change: Change::Length(1),
            undoable: true
        })
    );
    // The removal's copy of T1's leaf leaves one block short of `RESERVE`, and once T1 has it only
    // the undo holds the old leaf.
    fill_until(&rig, RESERVE);

    rig.tap(200, Button::Ok);
    rig.step(210);
    // The old leaf waits for the removal's version.
    report(&mut rig, 300);
    rig.step(310);

    assert!(rig.control.trim.is_none());
    assert_eq!(on(&rig, 0), [in_bar(0, syn_1)]);
    assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
    shift_cancel(&mut rig, 400);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
    assert_eq!(rig.control.project.patterns[0].bars, 1);
}

#[test]
fn deleting_a_sound_empties_undo_and_redo() {
    // Syn 2's note only in the redo, only in the undo and on T1, which the delete changes as no
    // action.
    for (taps, undone, uses) in [
        (1, true, "On 1 pad"),
        (2, false, "On 1 pad"),
        (1, false, "On 1 pad, 1 note"),
    ] {
        let queue = Queue::new();
        let (mut rig, _, _) = two_synths(&queue);
        rig.hit(10, 1, 100);
        rig.release(20, 1);
        for tap in 0..taps {
            rig.tap(100 + 10 * tap, Button::Step(4));
        }
        if undone {
            shift_cancel(&mut rig, 200);
        }
        // POOL opens on the selected Syn 2, whose DELETE's question OK answers.
        rig.menu(300, 5);
        rig.tap(310, Button::Ok);
        rig.tap(320, Button::Ok);
        rig.step(330);
        assert!(
            shows(
                &rig.control,
                &asking(
                    &rig,
                    ("Syn 2", TEXT),
                    &[
                        row("Syn 1", Some("synth  pad 1")),
                        row("Syn 2", Some("synth  pad 2"))
                    ],
                    &[
                        ("Delete Syn 2?", TEXT),
                        (uses, DIM),
                        ("OK deletes, Cancel keeps", DIM),
                    ]
                )
            ),
            "{taps} {undone}"
        );

        rig.tap(400, Button::Ok);
        rig.step(410);
        shift_cancel(&mut rig, 500);

        assert_eq!(
            said(&rig),
            Some(("Nothing to undo", ACCENT)),
            "{taps} {undone}"
        );
        assert_eq!(on(&rig, 0), [], "{taps} {undone}");
    }
}

#[test]
fn remove_unused_empties_undo_and_redo() {
    // Syn 2's note only in the redo, then only in the undo.
    for undone in [true, false] {
        let queue = Queue::new();
        let (mut rig, _, syn_2) = two_synths(&queue);
        rig.hit(10, 1, 100);
        rig.release(20, 1);
        rig.tap(100, Button::Step(4));
        if undone {
            shift_cancel(&mut rig, 200);
        } else {
            rig.tap(200, Button::Step(4));
        }
        rig.step(210);
        // Pad 2 emptied by hand leaves Syn 2 unused, and POOL opens on Remove unused.
        rig.control.project.put(1, None);
        rig.menu(300, 5);
        rig.tap(310, Button::Ok);
        rig.tap(320, Button::Ok);
        rig.step(330);
        assert!(rig.control.project.pool.get(syn_2).is_none(), "{undone}");

        shift_cancel(&mut rig, 400);

        assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)), "{undone}");
    }
}

#[test]
fn a_sound_deleted_while_recording_leaves_the_pass_without_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = recording(&queue);
    hit_and_release(&mut rig, 24_000, 25_000);
    // POOL opens on the selected Syn 1, and DELETE's question on Syn 2 below it.
    rig.menu(30_000, 5);
    rig.tap(30_100, Button::Down);
    rig.tap(30_200, Button::Ok);
    rig.tap(30_300, Button::Ok);
    rig.tap(30_400, Button::Ok);
    hit_and_release(&mut rig, 48_000, 49_000);
    rig.tap(60_000, Button::Rec);
    rig.step(61_000);
    assert_eq!(
        on(&rig, 0),
        [played(1_920, 80, syn_1), played(3_840, 80, syn_1)]
    );

    shift_cancel(&mut rig, 70_000);

    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}
