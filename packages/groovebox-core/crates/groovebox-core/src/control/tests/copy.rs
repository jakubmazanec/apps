//! COPY copies the cursor's bar with a tap, a sound's notes with a pad and a track with T1 to T4
//! into a clipboard that holds a tree, and deleting a sound empties a clipboard holding its notes.
//! At 120 BPM in 4/4 a beat is 24,000 samples and a bar 96,000.

use super::super::clipboard::{Clip, Clipped};
use super::pattern::{entered, put, ready};
use super::timing::playing_4_bars;
use super::undo::{in_bar, two_synths};
use super::*;
use crate::store::Tree;
use std::format;

/// The clipboard that holds `tree` copied as `what`.
fn holding(tree: Tree, what: Clipped) -> Option<Clip> {
    Some(Clip { tree, what })
}

/// The tree of track `track` of pattern 1.
fn tree(rig: &Rig<'_>, track: usize) -> Tree {
    rig.control.project.patterns[0].tracks[track]
}

/// Holds COPY, hits pad `pad` and lets go of both, from `sample` to 30 samples later, stepped
/// past.
fn copy_and_hit(rig: &mut Rig<'_>, sample: u64, pad: u8) {
    rig.press(sample, Button::Copy);
    rig.hit(sample + 10, pad, 100);
    rig.release(sample + 20, pad);
    rig.let_go(sample + 30, Button::Copy);
    rig.step(sample + 40);
}

#[test]
fn a_tap_of_copy_copies_the_bar_the_cursor_showed_at_its_press() {
    // Stopped, with the cursor in bar 2.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(1, syn_1)]);
    rig.control.view.steps.bar = 1;
    rig.tap(100, Button::Copy);
    rig.step(200);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Bar(1)),
        "stopped"
    );
    assert_eq!(said(&rig), Some(("Bar 2 copied", ACCENT)));
    assert_eq!(rig.sent(), []);

    // Playing and following, COPY pressed in bar 1 and let go in bar 2 copies bar 1.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let syn_1 = rig.synth_on(0);
    put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(1, syn_1)]);
    rig.press(90_000, Button::Copy);
    rig.let_go(98_000, Button::Copy);
    rig.step(98_100);
    assert_eq!(rig.control.shown_bar(98_000), 1);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Bar(0)),
        "playing"
    );
    assert_eq!(said(&rig), Some(("Bar 1 copied", ACCENT)));

    // A hold of 400 ms copies nothing, and nothing is said.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[in_bar(0, syn_1)]);
    rig.press(100, Button::Copy);
    rig.let_go(100 + 19_200, Button::Copy);
    rig.step(20_000);
    assert_eq!(rig.control.clip, None, "held");
    assert_eq!(said(&rig), None);

    // On SOUND too.
    rig.menu(30_000, 2);
    rig.tap(30_100, Button::Copy);
    rig.step(30_200);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Bar(0)),
        "SOUND"
    );
    assert_eq!(said(&rig), Some(("Bar 1 copied", ACCENT)));
}

#[test]
fn copy_and_a_pad_copies_its_sounds_notes() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 60)],
    );
    assert_eq!(rig.track().selected_pad, Some(0));

    copy_and_hit(&mut rig, 100, 1);

    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Sound(syn_2))
    );
    assert_eq!(said(&rig), Some(("Syn 2 copied", ACCENT)));
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.track().selected_pad, Some(0));

    // In KEYS mode any key copies the selected sound's notes.
    rig.control.project.tracks[0].mode = PadMode::Keys;
    copy_and_hit(&mut rig, 200, 7);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Sound(syn_1))
    );
    assert_eq!(said(&rig), Some(("Syn 1 copied", ACCENT)));
    assert_eq!(rig.sent(), []);
}

#[test]
fn copy_and_a_track_button_copies_that_track() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    put(&mut rig, 0, 1, &[entered(0, syn_2, 60)]);

    rig.press(100, Button::Copy);
    rig.tap(110, Button::T2);
    rig.let_go(130, Button::Copy);
    rig.step(140);

    assert_eq!(rig.control.clip, holding(tree(&rig, 1), Clipped::Track));
    assert_eq!(said(&rig), Some(("T2 copied", ACCENT)));
    assert_eq!(rig.control.project.track, 0);
    assert_eq!(rig.sent(), []);
}

#[test]
fn copying_nothing_keeps_the_clipboard() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put(&mut rig, 0, 0, &[in_bar(0, syn_1)]);
    put(&mut rig, 0, 1, &[in_bar(0, syn_2)]);
    rig.tap(100, Button::Copy);
    rig.step(110);
    let bar = holding(tree(&rig, 0), Clipped::Bar(0));
    assert_eq!(rig.control.clip, bar);

    // An empty bar.
    rig.control.view.steps.bar = 1;
    rig.tap(200, Button::Copy);
    rig.step(210);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)), "bar");
    assert_eq!(rig.control.clip, bar);

    // An empty pad, and Syn 2 with notes on T2 only.
    for (at, pad) in [(300, 2), (400, 1)] {
        copy_and_hit(&mut rig, at, pad);
        assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)), "pad {pad}");
        assert_eq!(rig.control.clip, bar, "pad {pad}");
    }

    // An empty track.
    rig.press(500, Button::Copy);
    rig.tap(510, Button::T3);
    rig.let_go(530, Button::Copy);
    rig.step(540);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)), "track");
    assert_eq!(rig.control.clip, bar);
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_long_name_shortens_in_its_notice() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let long = rig.synth_on(1);
    let name = "x".repeat(64);
    let label = &mut rig.control.project.pool.get_mut(long).unwrap().name;
    *label = Label::new();
    label.push_str(&name);
    put(&mut rig, 0, 0, &[entered(0, long, 60)]);

    copy_and_hit(&mut rig, 100, 1);

    let message = rig.control.message.unwrap();
    assert_eq!(message.text.as_str(), format!("{name} copied"));
    assert_eq!((message.name, message.color), ((0, 64), ACCENT));
    // Right of STEP's pieces 386 pixels hold 64 characters: 56 of the name, the "…" and the rest.
    let shortened = format!("{}… copied", "x".repeat(56));
    assert!(shows_frame(
        &rig.control,
        &drawn(&STEP_HEADER, Some((&shortened, ACCENT)), |_| {}, &[None; 4])
    ));
}

#[test]
fn a_new_copy_lets_go_of_the_old_tree_after_the_latest_report() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    put(&mut rig, 0, 1, &[entered(0, syn_2, 60)]);
    rig.tap(100, Button::Copy);
    // The notes of the copied bar go, and then another change lets go of the undo that held them:
    // only the clipboard holds the old tree. The second change is version 1, not reported.
    rig.tap(200, Button::Step(0));
    rig.step(300);
    rig.tap(400, Button::Step(1));
    rig.step(500);
    assert_eq!(rig.control.unreported, Some(1));
    assert_eq!(
        rig.control.clip.map(|clip| clip.what),
        Some(Clipped::Bar(0))
    );
    let before = ready(&rig);

    rig.press(600, Button::Copy);
    rig.tap(610, Button::T2);
    rig.let_go(630, Button::Copy);
    rig.step(640);
    assert_eq!(rig.control.clip, holding(tree(&rig, 1), Clipped::Track));
    assert_eq!(ready(&rig), before);

    rig.applied(0, 700);
    assert_eq!(ready(&rig), before);
    rig.applied(1, 710);
    assert_eq!(ready(&rig), before + 1);
}

/// Deletes Syn 2 on POOL with Syn 1 selected: its row is the second, and the picker's first row is
/// DELETE. From `sample` to 50 samples later, stepped past.
fn delete_syn_2(rig: &mut Rig<'_>, sample: u64) {
    rig.menu(sample, 5);
    rig.tap(sample + 10, Button::Down);
    rig.tap(sample + 20, Button::Ok);
    rig.tap(sample + 30, Button::Ok);
    rig.tap(sample + 40, Button::Ok);
    rig.step(sample + 50);
}

#[test]
fn deleting_a_sound_empties_a_clipboard_holding_its_notes() {
    // A sound's notes.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 60)],
    );
    copy_and_hit(&mut rig, 100, 1);
    assert_eq!(
        rig.control.clip.map(|clip| clip.what),
        Some(Clipped::Sound(syn_2))
    );
    delete_syn_2(&mut rig, 200);
    assert_eq!(rig.control.clip, None, "sound");

    // A bar holding a note of Syn 2 and one that holds none: Syn 2's note is in bar 2 only.
    for (bar, emptied) in [(0, false), (1, true)] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        rig.control.project.patterns[0].bars = 2;
        put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(1, syn_2)]);
        rig.control.view.steps.bar = bar;
        rig.tap(100, Button::Copy);
        rig.step(110);
        assert!(rig.control.clip.is_some());
        delete_syn_2(&mut rig, 200);
        assert_eq!(rig.control.clip.is_none(), emptied, "bar {bar}");
    }

    // A track without Syn 2 stays, and one with it goes.
    for (track, emptied) in [(Button::T1, false), (Button::T2, true)] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
        put(&mut rig, 0, 1, &[entered(0, syn_2, 60)]);
        rig.press(100, Button::Copy);
        rig.tap(110, track);
        rig.let_go(130, Button::Copy);
        rig.step(140);
        assert_eq!(rig.control.clip.map(|clip| clip.what), Some(Clipped::Track));
        delete_syn_2(&mut rig, 200);
        assert_eq!(rig.control.clip.is_none(), emptied);
    }

    // A sound copied and its notes then cleared, which REMOVE UNUSED removes.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 60)],
    );
    copy_and_hit(&mut rig, 100, 1);
    rig.press(200, Button::Cancel);
    rig.hit(210, 1, 100);
    rig.release(220, 1);
    rig.let_go(230, Button::Cancel);
    rig.tap(240, Button::Ok);
    rig.step(250);
    rig.control.project.tracks[0].put(1, None);
    assert!(rig.control.project.unused().eq([syn_2]));
    assert!(rig.control.clip.is_some());
    rig.menu(300, 5);
    for (at, button) in [(310, Button::Left), (320, Button::Ok), (330, Button::Ok)] {
        rig.tap(at, button);
    }
    rig.step(400);
    assert!(rig.control.project.unused().next().is_none());
    assert_eq!(rig.control.clip, None, "REMOVE UNUSED");
}
