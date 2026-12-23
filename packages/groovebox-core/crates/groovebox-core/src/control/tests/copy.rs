//! COPY copies notes, never sounds: with a tap the selected sound's in the cursor's bar, with pads
//! their sounds' when it is let go and with T1 to T4 a track's, into a clipboard that holds a tree,
//! and deleting a sound empties a clipboard holding its notes. SHIFT + COPY pastes them at the
//! cursor, one sound's notes onto the selected sound. At 120 BPM in 4/4 a beat is 24,000 samples
//! and a bar 96,000.

use super::super::clipboard::{Clip, Clipboard, Clipped, SoundSet, Sounds};
use super::erase::asks;
use super::holds::pads_lit;
use super::pattern::{count, entered, fill_until, put, ready, versions};
use super::sample_sounds::{KICK, library, sample_on};
use super::step_view::on_tracks;
use super::timing::{choose, on_bars, playing_4_bars};
use super::undo::{in_bar, on, put_each, recording, report, shift_cancel, two_synths};
use super::*;
use crate::random::Amounts;
use crate::sequencer::{Event, Sequencer};
use crate::store::note::{Key, Note};
use crate::store::{NoteReader, Tree};
use std::format;

/// The clipboard that holds `tree` copied as `what` of `sounds`.
pub(super) fn holding(tree: Tree, what: Clipped, sounds: Sounds) -> Option<Clipboard> {
    Some(Clipboard::Notes(Clip { tree, what, sounds }))
}

/// The notes the clipboard holds: none while it holds a pattern or nothing.
pub(super) fn clip_notes(rig: &Rig<'_>) -> Option<Clip> {
    match rig.control.clip {
        Some(Clipboard::Notes(clip)) => Some(clip),
        _ => None,
    }
}

/// The tree of track `track` of pattern 1.
pub(super) fn tree(rig: &Rig<'_>, track: usize) -> Tree {
    rig.control.project.patterns[0].tracks[track]
}

/// Holds COPY, hits pad `pad` and lets go of both, from `sample` to 30 samples later, stepped
/// past.
fn copy_and_hit(rig: &mut Rig<'_>, sample: u64, pad: u8) {
    copy_pads(rig, sample, &[pad]);
}

/// Holds COPY, hits and lets go of each of `pads` in turn, 20 samples apart, and lets go of COPY
/// 10 samples after the last, stepped past.
fn copy_pads(rig: &mut Rig<'_>, sample: u64, pads: &[u8]) {
    rig.press(sample, Button::Copy);
    let mut at = sample;
    for &pad in pads {
        rig.hit(at + 10, pad, 100);
        rig.release(at + 20, pad);
        at += 20;
    }
    rig.let_go(at + 10, Button::Copy);
    rig.step(at + 20);
}

/// `two_synths` with Syn 3 on pad 3 and Syn 1 on pad 4 too, a copy pad.
fn three_synths(
    queue: &Queue<Message, MESSAGE_QUEUE>,
) -> (Rig<'_>, SoundNumber, SoundNumber, SoundNumber) {
    let (mut rig, syn_1, syn_2) = two_synths(queue);
    let syn_3 = rig.synth_on(2);
    rig.control.project.put(3, Some(syn_1));
    (rig, syn_1, syn_2, syn_3)
}

/// The set of `sounds` by their places in the pool as it is now.
pub(super) fn set_of(rig: &Rig<'_>, sounds: &[SoundNumber]) -> SoundSet {
    let mut set = SoundSet::new();
    for &sound in sounds {
        set.insert(&rig.control.project.pool, sound);
    }
    set
}

#[test]
fn a_tap_of_copy_copies_the_selected_sounds_bar() {
    // Stopped, with the cursor in bar 2.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let notes = [
        Note {
            bar: 1,
            ..entered(0, syn_1, 60)
        },
        Note {
            bar: 1,
            ..entered(4, syn_1, 64)
        },
        in_bar(1, syn_2),
    ];
    put(&mut rig, 0, 0, &notes);
    rig.control.view.steps.bar = 1;
    let copied = holding(tree(&rig, 0), Clipped::Bar(1), Sounds::One(syn_1, None));
    let holds = |rig: &Rig<'_>| {
        notes.map(|note| {
            clip_notes(rig)
                .unwrap()
                .holds(&note, &rig.control.project.pool)
        })
    };
    rig.tap(100, Button::Copy);
    rig.step(200);
    assert_eq!(rig.control.clip, copied, "stopped");
    assert_eq!(said(&rig), Some(("Syn 1, bar 2 copied", ACCENT)));
    assert_eq!(holds(&rig), [true, true, false]);
    assert_eq!(rig.sent(), []);

    // On ROLL and in KEYS mode it copies every pitch too.
    rig.tap(300, Button::Roll);
    rig.tap(400, Button::Copy);
    rig.step(500);
    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert_eq!(rig.control.clip, copied, "ROLL");
    assert_eq!(said(&rig), Some(("Syn 1, bar 2 copied", ACCENT)), "ROLL");
    assert_eq!(holds(&rig), [true, true, false], "ROLL");
    rig.control.project.tracks[0].mode = PadMode::Keys;
    rig.tap(600, Button::Copy);
    rig.step(700);
    assert_eq!(rig.control.clip, copied, "KEYS");
    assert_eq!(said(&rig), Some(("Syn 1, bar 2 copied", ACCENT)), "KEYS");
    assert_eq!(holds(&rig), [true, true, false], "KEYS");

    // A hold of 400 ms copies nothing, and nothing is said.
    rig.press(1_000, Button::Copy);
    rig.let_go(1_000 + 19_200, Button::Copy);
    rig.step(21_000);
    assert_eq!(said(&rig), None);
    assert_eq!(rig.control.clip, copied, "held");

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
        holding(tree(&rig, 0), Clipped::Bar(0), Sounds::One(syn_1, None)),
        "playing"
    );
    assert_eq!(said(&rig), Some(("Syn 1, bar 1 copied", ACCENT)));
}

#[test]
fn a_tap_with_no_sound_selected_or_none_of_its_notes_copies_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(1, syn_2)]);
    rig.tap(100, Button::Copy);
    rig.step(110);
    let bar = holding(tree(&rig, 0), Clipped::Bar(0), Sounds::One(syn_1, None));
    assert_eq!(rig.control.clip, bar);

    // Pad 3, which is empty, selected.
    rig.control.project.tracks[0].select(2);
    rig.tap(200, Button::Copy);
    rig.step(210);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)), "no sound");
    assert_eq!(rig.control.clip, bar, "no sound");

    // Syn 1 selected, with only Syn 2 in bar 2.
    rig.control.project.tracks[0].select(0);
    rig.control.view.steps.bar = 1;
    rig.tap(300, Button::Copy);
    rig.step(310);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)), "no note");
    assert_eq!(rig.control.clip, bar, "no note");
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
        holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_2, None))
    );
    assert_eq!(said(&rig), Some(("Syn 2 copied", ACCENT)));
    assert_eq!(rig.sent(), []);
    assert_eq!(rig.track().selected_pad, Some(0));

    // In KEYS mode any key copies the selected sound's notes.
    rig.control.project.tracks[0].mode = PadMode::Keys;
    copy_and_hit(&mut rig, 200, 7);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_1, None))
    );
    assert_eq!(said(&rig), Some(("Syn 1 copied", ACCENT)));
    assert_eq!(rig.sent(), []);
}

#[test]
fn copy_and_a_track_button_copies_that_track() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    put(&mut rig, 0, 1, &[entered(0, syn_2, 60)]);

    rig.press(100, Button::Copy);
    rig.tap(110, Button::T2);
    rig.let_go(130, Button::Copy);
    rig.step(140);

    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 1), Clipped::Pattern(2), Sounds::All)
    );
    assert_eq!(said(&rig), Some(("T2 copied", ACCENT)));
    assert_eq!(rig.control.project.track, 0);
    assert_eq!(rig.sent(), []);
}

#[test]
fn copy_and_pads_copy_their_sounds_when_copy_is_let_go() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2, syn_3) = three_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[
            entered(0, syn_1, 60),
            entered(4, syn_2, 60),
            entered(8, syn_3, 60),
        ],
    );

    // Pads 1, 2, 1 and 3: nothing is copied until COPY is let go.
    rig.press(100, Button::Copy);
    for (at, pad) in [(110, 0), (130, 1), (150, 0), (170, 2)] {
        rig.hit(at, pad, 100);
        rig.release(at + 10, pad);
    }
    rig.step(190);
    assert_eq!(rig.control.clip, None);
    assert_eq!(said(&rig), None);
    rig.let_go(200, Button::Copy);
    rig.step(210);
    assert_eq!(
        rig.control.clip,
        holding(
            tree(&rig, 0),
            Clipped::Pattern(1),
            Sounds::Several(set_of(&rig, &[syn_1, syn_2, syn_3]))
        )
    );
    assert_eq!(said(&rig), Some(("3 sounds copied", ACCENT)));
    assert_eq!(rig.sent(), []);

    // Pad 1 and its copy pad 4 are one sound.
    copy_pads(&mut rig, 300, &[0, 3]);
    let syn_1s = holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_1, None));
    assert_eq!(rig.control.clip, syn_1s);
    assert_eq!(said(&rig), Some(("Syn 1 copied", ACCENT)));

    // Empty pad 5, and pad 6's Syn 4 with notes on T2 only.
    let syn_4 = rig.synth_on(5);
    put(&mut rig, 0, 1, &[entered(0, syn_4, 60)]);
    copy_pads(&mut rig, 400, &[4, 5]);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)));
    assert_eq!(rig.control.clip, syn_1s);

    // In KEYS mode two keys point at the selected sound twice.
    rig.control.project.tracks[0].select(1);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    copy_pads(&mut rig, 500, &[2, 7]);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_2, None))
    );
    assert_eq!(said(&rig), Some(("Syn 2 copied", ACCENT)));
}

#[test]
fn a_pad_whose_sound_has_notes_on_another_track_only_adds_nothing() {
    // Pad 1's Syn 1 has notes on T1, and pad 6's sound on T2 only.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    let other = rig.synth_on(5);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    put(&mut rig, 0, 1, &[entered(0, other, 60)]);

    copy_pads(&mut rig, 100, &[0, 5]);

    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_1, None))
    );
    assert_eq!(said(&rig), Some(("Syn 1 copied", ACCENT)));
}

#[test]
fn the_first_of_the_pads_and_a_track_button_decides() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    for track in [1, 2] {
        put(&mut rig, 0, track, &[entered(0, syn_2, 60)]);
    }

    // A pad first: T2 is only taken, and the release copies Syn 1 alone.
    rig.press(100, Button::Copy);
    rig.hit(110, 0, 100);
    rig.release(120, 0);
    rig.tap(130, Button::T2);
    rig.step(140);
    assert_eq!(rig.control.project.track, 0);
    assert_eq!(rig.control.clip, None);
    rig.let_go(150, Button::Copy);
    rig.step(160);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), Clipped::Pattern(1), Sounds::One(syn_1, None))
    );
    assert_eq!(said(&rig), Some(("Syn 1 copied", ACCENT)));

    // T2 first: the pad only points, and the release changes nothing.
    let t2 = holding(tree(&rig, 1), Clipped::Pattern(1), Sounds::All);
    rig.press(200, Button::Copy);
    rig.tap(210, Button::T2);
    rig.hit(220, 0, 100);
    rig.release(230, 0);
    rig.step(240);
    assert_eq!(rig.control.clip, t2);
    assert_eq!(said(&rig), Some(("T2 copied", ACCENT)));
    rig.let_go(250, Button::Copy);
    rig.step(260);
    assert_eq!(rig.control.clip, t2, "released");
    assert_eq!(said(&rig), Some(("T2 copied", ACCENT)), "released");

    // A later T copies its track in place of the first.
    rig.press(300, Button::Copy);
    rig.tap(310, Button::T2);
    rig.tap(320, Button::T3);
    rig.let_go(330, Button::Copy);
    rig.step(340);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 2), Clipped::Pattern(1), Sounds::All)
    );
    assert_eq!(said(&rig), Some(("T3 copied", ACCENT)));
    assert_eq!(rig.control.project.track, 0);
}

#[test]
fn pads_already_hit_stay_lit_under_copy() {
    // Stopped, the pads with notes blink from COPY's press, lit for the first half of each beat.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2, _) = three_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 60)],
    );
    rig.press(0, Button::Copy);
    rig.step(10_000);
    assert_eq!(pads_lit(&rig), [pad(0), pad(1), pad(3)]);
    rig.hit(11_000, 0, 100);
    rig.release(11_100, 0);
    rig.step(22_000);
    assert_eq!(pads_lit(&rig), [pad(0), pad(3)]);
    rig.let_go(23_000, Button::Copy);
    rig.step(24_000);

    // In KEYS mode every key, once a key has put the selected sound in.
    rig.control.project.tracks[0].mode = PadMode::Keys;
    rig.press(48_000, Button::Copy);
    rig.hit(49_000, 7, 100);
    rig.release(49_100, 7);
    rig.step(48_000 + 22_000);
    assert_eq!(pads_lit(&rig), (0..12).map(pad).collect::<Vec<_>>());
    rig.let_go(71_000, Button::Copy);
    rig.step(72_000);

    // With a T deciding no pad blinks.
    rig.control.project.tracks[0].mode = PadMode::Pads;
    let usual = pads_lit(&rig);
    rig.press(96_000, Button::Copy);
    rig.tap(96_100, Button::T2);
    for sample in [96_000 + 10_000, 96_000 + 22_000] {
        rig.step(sample);
        assert_eq!(pads_lit(&rig), usual, "at {sample}");
    }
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
    let bar = holding(tree(&rig, 0), Clipped::Bar(0), Sounds::One(syn_1, None));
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
    rig.control.project.tracks[0].select(1);

    rig.tap(100, Button::Copy);
    rig.step(110);
    // Empty pad 1 selected again: the header names no sound and the strip shows nothing.
    rig.control.project.tracks[0].select(0);

    let message = rig.control.message.unwrap();
    assert_eq!(message.text.as_str(), format!("{name}, bar 1 copied"));
    assert_eq!((message.name, message.color), ((0, 64), ACCENT));
    // Right of STEP's pieces 386 pixels hold 64 characters: 49 of the name, the "…" and the rest.
    let shortened = format!("{}…, bar 1 copied", "x".repeat(49));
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
        clip_notes(&rig).map(|clip| clip.what),
        Some(Clipped::Bar(0))
    );
    let before = ready(&rig);

    rig.press(600, Button::Copy);
    rig.tap(610, Button::T2);
    rig.let_go(630, Button::Copy);
    rig.step(640);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 1), Clipped::Pattern(1), Sounds::All)
    );
    assert_eq!(ready(&rig), before);

    rig.applied(0, 700);
    assert_eq!(ready(&rig), before);
    rig.applied(1, 710);
    assert_eq!(ready(&rig), before + 1);
}

/// Deletes Syn 2 on POOL with Syn 1 selected: its row is the second, and its menu's only line is
/// DELETE. From `sample` to 50 samples later, stepped past.
pub(super) fn delete_syn_2(rig: &mut Rig<'_>, sample: u64) {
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
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::One(syn_2, None))
    );
    delete_syn_2(&mut rig, 200);
    assert_eq!(rig.control.clip, None, "sound");

    // A tapped bar of Syn 1 stays, and one of Syn 2 goes, though both sounds have notes in it.
    for (pad, emptied) in [(0, false), (1, true)] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        put(&mut rig, 0, 0, &[in_bar(0, syn_1), in_bar(0, syn_2)]);
        rig.control.project.tracks[0].select(pad);
        rig.tap(100, Button::Copy);
        rig.step(110);
        assert!(rig.control.clip.is_some());
        rig.control.project.tracks[0].select(0);
        delete_syn_2(&mut rig, 200);
        assert_eq!(rig.control.clip.is_none(), emptied, "pad {pad}");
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
        assert_eq!(clip_notes(&rig).map(|clip| clip.sounds), Some(Sounds::All));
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

#[test]
fn deleting_a_sound_and_a_clip_of_several_sounds() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2, syn_3) = three_synths(&queue);
    let notes = [
        entered(0, syn_1, 60),
        entered(4, syn_2, 60),
        entered(8, syn_3, 60),
    ];
    put(&mut rig, 0, 0, &notes);
    copy_pads(&mut rig, 100, &[0, 2]);

    // Syn 2, between them in the pool: the clip still holds Syn 1 and Syn 3, and pastes both.
    delete_syn_2(&mut rig, 200);
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::Several(set_of(&rig, &[syn_1, syn_3])))
    );
    rig.tap(300, Button::T2);
    shift_copy(&mut rig, 400);
    assert_eq!(on(&rig, 1), [notes[0], notes[2]]);

    // Syn 3, now the second row: the clipboard is empty.
    rig.tap(500, Button::T1);
    delete_syn_2(&mut rig, 600);
    assert!(rig.control.project.pool.get(syn_3).is_none());
    assert_eq!(rig.control.clip, None);
    shift_copy(&mut rig, 700);
    assert_eq!(said(&rig), Some(("Nothing to paste", ACCENT)));
}

/// SHIFT + COPY with COPY down at `sample`, stepped past.
pub(super) fn shift_copy(rig: &mut Rig<'_>, sample: u64) {
    rig.press(sample, Button::Shift);
    rig.tap(sample, Button::Copy);
    rig.let_go(sample + 2, Button::Shift);
    rig.step(sample + 10);
}

/// Holds COPY, taps `track` and lets go of COPY, from `sample` to 20 samples later, stepped past.
fn copy_track(rig: &mut Rig<'_>, sample: u64, track: Button) {
    rig.press(sample, Button::Copy);
    rig.tap(sample + 10, track);
    rig.let_go(sample + 20, Button::Copy);
    rig.step(sample + 30);
}

#[test]
fn a_sounds_bar_lands_in_the_cursors_bar_on_the_selected_sound() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let copied = [
        entered(0, syn_1, 60),
        Note {
            length: 1_440,
            velocity: 90,
            ..entered(4, syn_1, 64)
        },
    ];
    put(
        &mut rig,
        0,
        0,
        &[copied[0], copied[1], entered(8, syn_2, 60)],
    );
    let syn_3 = rig.control.project.pool.new_synth().unwrap();
    let syn_4 = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.tracks[1].put(0, Some(syn_3));
    rig.control.project.tracks[1].put(1, Some(syn_4));
    let kept = [
        entered(2, syn_3, 62),
        Note {
            bar: 1,
            ..entered(2, syn_4, 62)
        },
    ];
    put(
        &mut rig,
        0,
        1,
        &[
            kept[0],
            Note {
                bar: 1,
                ..entered(8, syn_3, 67)
            },
            kept[1],
        ],
    );
    rig.tap(100, Button::Copy);
    rig.tap(200, Button::T2);
    rig.step(210);
    rig.control.view.steps.bar = 1;
    let before = tree(&rig, 1);

    shift_copy(&mut rig, 300);

    assert_eq!(rig.control.view.question, None);
    let pasted = copied.map(|note| Note {
        bar: 1,
        sound: syn_3,
        ..note
    });
    assert_eq!(on(&rig, 1), [kept[0], pasted[0], kept[1], pasted[1]]);
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| (version.track, version.moment))
            .collect::<Vec<_>>(),
        [(1, 300 + budget::EDIT_LEAD as u64)]
    );
    assert_eq!(
        (on_tracks(&rig, syn_3), on_tracks(&rig, syn_4)),
        ([0, 3, 0, 0], [0, 1, 0, 0])
    );
    assert_eq!((count(&rig, syn_3), count(&rig, syn_4)), (3, 1));

    shift_cancel(&mut rig, 400);
    assert_eq!(tree(&rig, 1), before);
    assert_eq!(
        (on_tracks(&rig, syn_3), on_tracks(&rig, syn_4)),
        ([0, 2, 0, 0], [0, 1, 0, 0])
    );
    assert_eq!(count(&rig, syn_3), 2);
}

#[test]
fn pitches_stay_as_they_were() {
    let queue = Queue::new();
    let mut rig = Rig::with_files(&queue, &library());
    rig.open();
    // The root note of kick.wav is C3.
    let kick = sample_on(&mut rig, 0, KICK.file);
    let synth = rig.synth_on(1);
    let notes = [
        entered(0, kick, 48),
        entered(4, kick, 50),
        entered(8, kick, 120),
    ];
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Copy);
    rig.step(110);
    rig.control.project.tracks[0].select(1);

    shift_copy(&mut rig, 200);

    assert_eq!(
        on(&rig, 0)
            .into_iter()
            .filter(|note| note.sound == synth)
            .collect::<Vec<_>>(),
        notes.map(|note| Note {
            sound: synth,
            ..note
        })
    );
    assert_eq!(count(&rig, synth), 3);
}

#[test]
fn a_sounds_pattern_lands_from_bar_1_on_the_bars_it_covers() {
    // Copied from 2 bars and pasted into 4, with the cursor in bar 3.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let copied = [
        entered(0, syn_1, 60),
        Note {
            bar: 1,
            ..entered(4, syn_1, 64)
        },
    ];
    put(&mut rig, 0, 0, &copied);
    copy_and_hit(&mut rig, 100, 0);
    rig.control.project.patterns[0].bars = 4;
    let syn_3 = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.tracks[1].put(0, Some(syn_3));
    let own: Vec<Note> = (0..4)
        .map(|bar| Note {
            bar,
            ..entered(2, syn_3, 62)
        })
        .collect();
    put(&mut rig, 0, 1, &own);
    rig.tap(200, Button::T2);
    rig.step(210);
    rig.control.view.steps.bar = 2;

    shift_copy(&mut rig, 300);

    assert_eq!(
        on(&rig, 1),
        copied
            .map(|note| Note {
                sound: syn_3,
                ..note
            })
            .into_iter()
            .chain(own[2..].iter().copied())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        (count(&rig, syn_3), on_tracks(&rig, syn_3)),
        (4, [0, 4, 0, 0])
    );

    // Copied from 4 bars and pasted into 2.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    put(
        &mut rig,
        0,
        0,
        &(0..4).map(|bar| in_bar(bar, syn_1)).collect::<Vec<_>>(),
    );
    copy_and_hit(&mut rig, 100, 0);
    on_bars(&mut rig, 200);
    // 2 bars, the row above 4 bars, and OK on "Delete 2 notes?".
    choose(&mut rig, 300, 0, &[Button::Up]);
    rig.tap(400, Button::Ok);
    rig.control.project.tracks[1].put(0, Some(syn_2));
    rig.tap(500, Button::T2);
    shift_copy(&mut rig, 600);
    assert_eq!(rig.control.project.patterns[0].bars, 2);
    assert_eq!(on(&rig, 1), [in_bar(0, syn_2), in_bar(1, syn_2)]);
    assert_eq!(count(&rig, syn_2), 2);
}

#[test]
fn a_track_from_a_shorter_pattern_keeps_the_bars_after_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let copied = [in_bar(0, syn_1), in_bar(1, syn_2)];
    put(&mut rig, 0, 0, &copied);
    copy_track(&mut rig, 100, Button::T1);
    rig.control.project.patterns[0].bars = 4;
    let own: Vec<Note> = (0..4)
        .flat_map(|bar| {
            [
                Note {
                    bar,
                    ..entered(2, syn_1, 62)
                },
                Note {
                    bar,
                    ..entered(6, syn_2, 62)
                },
            ]
        })
        .collect();
    put(&mut rig, 0, 1, &own);
    rig.tap(200, Button::T2);

    shift_copy(&mut rig, 300);

    assert_eq!(
        on(&rig, 1),
        copied
            .into_iter()
            .chain(own[4..].iter().copied())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        (on_tracks(&rig, syn_1), on_tracks(&rig, syn_2)),
        ([1, 3, 0, 0], [1, 3, 0, 0])
    );

    // From a pattern as long, T2 takes the clipboard's tree and no block.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 62)],
    );
    put(&mut rig, 0, 1, &[entered(8, syn_2, 60)]);
    rig.tap(10, Button::T2);
    copy_track(&mut rig, 100, Button::T1);
    let before = ready(&rig);

    shift_copy(&mut rig, 200);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(tree(&rig, 1), tree(&rig, 0));
    assert_eq!(ready(&rig), before);
    assert_eq!(on_tracks(&rig, syn_1), [1, 1, 0, 0]);
    assert_eq!(count(&rig, syn_2), 2);
}

#[test]
fn a_track_from_a_longer_pattern_lands_only_on_the_bars_the_pattern_has() {
    // Copied from 4 bars and pasted into 2.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    let in_bar_with_syn_2 = |bar| Note {
        bar,
        ..entered(4, syn_2, 62)
    };
    put(
        &mut rig,
        0,
        0,
        &(0..4)
            .flat_map(|bar| [in_bar(bar, syn_1), in_bar_with_syn_2(bar)])
            .collect::<Vec<_>>(),
    );
    copy_track(&mut rig, 100, Button::T1);
    on_bars(&mut rig, 200);
    // 2 bars, the row above 4 bars, and OK on "Delete 4 notes?".
    choose(&mut rig, 300, 0, &[Button::Up]);
    rig.tap(400, Button::Ok);
    rig.step(410);
    assert_eq!(rig.control.project.patterns[0].bars, 2);
    // T2's own notes in both bars, all replaced.
    put(
        &mut rig,
        0,
        1,
        &[
            Note {
                bar: 1,
                ..entered(2, syn_2, 64)
            },
            entered(2, syn_2, 64),
        ],
    );
    rig.tap(500, Button::T2);

    shift_copy(&mut rig, 600);

    assert_eq!(
        on(&rig, 1),
        [
            in_bar(0, syn_1),
            in_bar_with_syn_2(0),
            in_bar(1, syn_1),
            in_bar_with_syn_2(1)
        ]
    );
    assert_eq!(
        (on_tracks(&rig, syn_1), on_tracks(&rig, syn_2)),
        ([2, 2, 0, 0], [2, 2, 0, 0])
    );
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (4, 4));
}

#[test]
fn several_sounds_keep_their_own_when_pasted() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let copied = [entered(0, syn_1, 60), entered(4, syn_2, 62)];
    put(&mut rig, 0, 0, &copied);
    copy_pads(&mut rig, 100, &[0, 1]);
    // T2 with Syn 3 selected, and notes of Syn 1 and Syn 3.
    let syn_3 = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.tracks[1].put(0, Some(syn_3));
    let kept = entered(2, syn_3, 64);
    put(&mut rig, 0, 1, &[kept, entered(8, syn_1, 65)]);
    rig.tap(200, Button::T2);

    shift_copy(&mut rig, 300);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(on(&rig, 1), [copied[0], kept, copied[1]]);
    assert_eq!(
        [syn_1, syn_2, syn_3].map(|sound| on_tracks(&rig, sound)),
        [[1, 1, 0, 0], [1, 1, 0, 0], [0, 1, 0, 0]]
    );
    assert_eq!(
        (count(&rig, syn_1), count(&rig, syn_2), count(&rig, syn_3)),
        (2, 2, 1)
    );
}

#[test]
fn what_lands_outside_the_landing_time_is_dropped() {
    // A bar copied in 4/4 and pasted in 3/4, with the cursor in bar 1 of 2.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    rig.control.project.tracks[1].put(0, Some(syn_1));
    let notes = [entered(0, syn_1, 60), entered(15, syn_1, 60)];
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Copy);
    on_bars(&mut rig, 200);
    // 3/4, the row above 4/4, and OK on "Delete 1 note?".
    choose(&mut rig, 300, 1, &[Button::Up]);
    rig.tap(400, Button::Ok);
    rig.tap(500, Button::T2);
    shift_copy(&mut rig, 600);
    assert_eq!(rig.control.project.signature.bar_ticks(), 5_760);
    assert_eq!(on(&rig, 1), [notes[0]]);

    // A track of 4 bars copied in 4/4 and pasted in 3/4.
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 4;
    let notes = [
        in_bar(0, syn_1),
        Note {
            bar: 3,
            ..entered(15, syn_1, 60)
        },
    ];
    put(&mut rig, 0, 0, &notes);
    copy_track(&mut rig, 100, Button::T1);
    on_bars(&mut rig, 200);
    choose(&mut rig, 300, 1, &[Button::Up]);
    rig.tap(400, Button::Ok);
    rig.tap(500, Button::T2);
    shift_copy(&mut rig, 600);
    assert_eq!(on(&rig, 1), [notes[0]]);
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn a_paste_never_asks_unless_its_undo_is_too_big() {
    // Onto the selected sound's 3 notes.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.tracks[1].put(0, Some(syn_2));
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    let replaced = [
        entered(2, syn_2, 60),
        entered(6, syn_2, 60),
        entered(10, syn_2, 60),
    ];
    put(&mut rig, 0, 1, &replaced);
    rig.tap(100, Button::Copy);
    rig.tap(200, Button::T2);
    shift_copy(&mut rig, 300);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(on(&rig, 1), [entered(0, syn_2, 60)]);
    assert_eq!(on_tracks(&rig, syn_2), [0, 1, 0, 0]);
    shift_cancel(&mut rig, 400);
    assert_eq!(on(&rig, 1), replaced);
    assert_eq!(on_tracks(&rig, syn_2), [0, 3, 0, 0]);

    // Syn 2 in bar 1 on every tick at pitch 0, then at pitch 1 and so on, until the undo of a
    // paste onto it would be too big.
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    put_each(&mut rig, 0, [in_bar(0, syn_1)]);
    let mut notes = (0..).map(|i: u32| Note {
        place: (i % 7_680) as u16,
        pitch: (i / 7_680) as u8,
        ..in_bar(0, syn_2)
    });
    let mut put_in = 0;
    while {
        // SAFETY: the store lives while no step runs.
        #[allow(unsafe_code)]
        let store = unsafe { rig.notes.store() };
        store.cut_cost(tree(&rig, 0), Key::at(0, 0), Key::at(1, 0), |note| {
            note.sound == syn_2
        }) <= budget::UNDO_BLOCKS
    } {
        put_each(&mut rig, 0, notes.by_ref().take(1_000));
        put_in += 1_000;
    }
    rig.tap(100, Button::Copy);
    rig.step(110);
    rig.control.project.tracks[0].select(1);

    shift_copy(&mut rig, 200);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Paste {
            count: put_in,
            at: StepCursor { bar: 0, place: 0 }
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Paste on T1?", TEXT),
            (&format!("{put_in} notes"), DIM),
            ("OK pastes, Cancel keeps", DIM)
        ]
    ));
    rig.tap(300, Button::Cancel);
    rig.step(310);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(count(&rig, syn_2), put_in);
    assert_eq!(versions(&mut rig), []);

    // Playing and following, SHIFT + COPY in bar 1 and its OK in bar 2 paste into bar 1.
    rig.tap(1_000, Button::Play);
    shift_copy(&mut rig, 50_000);
    rig.tap(100_000, Button::Ok);
    rig.step(100_010);
    assert_eq!(on(&rig, 0), [in_bar(0, syn_1), in_bar(0, syn_2)]);
    assert_eq!(count(&rig, syn_2), 1);
    shift_cancel(&mut rig, 110_000);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn nothing_to_paste_and_no_sound_selected() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    let before = tree(&rig, 0);

    shift_copy(&mut rig, 100);
    assert_eq!(said(&rig), Some(("Nothing to paste", ACCENT)));

    // Syn 1's notes, with pad 3, which is empty, selected.
    copy_and_hit(&mut rig, 200, 0);
    rig.hit(300, 2, 100);
    rig.release(310, 2);
    shift_copy(&mut rig, 400);
    assert_eq!(said(&rig), Some(("No sound selected on T1", ACCENT)));
    rig.tap(500, Button::T4);
    shift_copy(&mut rig, 600);
    assert_eq!(said(&rig), Some(("No sound selected on T4", ACCENT)));

    assert_eq!(tree(&rig, 0), before);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn with_a_step_held_shift_copy_does_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.tap(100, Button::Copy);
    rig.tap(200, Button::T2);
    rig.press(300, Button::Step(4));

    shift_copy(&mut rig, 400);

    assert_eq!(on(&rig, 1), []);
    assert_eq!(said(&rig), None);
    assert!(rig.control.paste.is_none());
}

#[test]
fn a_paste_is_one_action_and_undo_brings_back_what_it_replaced() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    // Syn 3 is on no pad, and its notes on T2 are all that use it.
    let syn_3 = rig.control.project.pool.new_synth().unwrap();
    rig.control.project.tracks[1].put(0, Some(syn_2));
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    put(
        &mut rig,
        0,
        1,
        &[entered(4, syn_3, 60), entered(8, syn_3, 60)],
    );
    copy_track(&mut rig, 100, Button::T1);
    rig.tap(200, Button::T2);
    // A tap enters Syn 2 on step 13 of T2, an action of its own.
    rig.tap(300, Button::Step(12));
    rig.step(310);
    let tapped = tree(&rig, 1);

    shift_copy(&mut rig, 400);
    assert_eq!(tree(&rig, 1), tree(&rig, 0));
    assert_eq!(
        (count(&rig, syn_1), count(&rig, syn_2), count(&rig, syn_3)),
        (2, 0, 0)
    );
    // POOL says "no pad, no notes".
    assert!(!rig.control.project.is_used(syn_3));

    shift_cancel(&mut rig, 600);
    assert_eq!(tree(&rig, 1), tapped);
    assert_eq!(
        (count(&rig, syn_1), count(&rig, syn_2), count(&rig, syn_3)),
        (1, 1, 2)
    );
    assert!(rig.control.project.is_used(syn_3));
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

/// The sixteenths, from 0, of T2's notes that `audio` starts up to `until`.
fn t2_starts(audio: &mut Sequencer, until: u64, reader: &NoteReader<'_>) -> Vec<u16> {
    let mut starts = Vec::new();
    audio.advance(
        until,
        reader,
        |_| Amounts::NONE,
        |event| {
            if let Event::Start { track: 1, note, .. } = event {
                starts.push(note.place / 480);
            }
        },
    );
    starts
}

#[test]
fn a_paste_into_the_bar_playing_plays_from_its_moment() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    let sixteenths: Vec<Note> = (0..16)
        .map(|sixteenth| entered(sixteenth, syn_1, 60))
        .collect();
    put(&mut rig, 0, 0, &sixteenths);
    rig.control.project.tracks[1].put(0, Some(syn_1));
    rig.tap(10, Button::Copy);
    rig.tap(20, Button::T2);
    rig.tap(100, Button::Play);
    rig.step(110);
    let run = rig.control.player.run().unwrap();

    // In beat 2: the version plays from 31,124, between steps 6 and 7 of the pass from 100, which
    // start at 30,100 and 36,100.
    shift_copy(&mut rig, 30_100);
    let [version] = versions(&mut rig)[..] else {
        panic!("one version");
    };
    assert_eq!(version.moment, 30_100 + budget::EDIT_LEAD as u64);

    // The audio part takes the version at its moment.
    // SAFETY: the reader lives while no step runs.
    #[allow(unsafe_code)]
    let reader = unsafe { rig.notes.reader() };
    let mut audio = Sequencer::new();
    audio.play(run, false, 1, &reader);
    assert_eq!(t2_starts(&mut audio, version.moment, &reader), []);
    audio.switch(1, version.tree, &reader);
    assert_eq!(
        t2_starts(&mut audio, run.sample(7_680) - 1, &reader),
        (6..16).collect::<Vec<_>>()
    );
    assert_eq!(
        t2_starts(&mut audio, run.sample(15_360) - 1, &reader),
        (0..16).collect::<Vec<_>>()
    );
}

#[test]
fn a_sound_pasted_onto_itself_changes_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let notes = [
        entered(0, syn_1, 60),
        entered(4, syn_1, 64),
        entered(6, syn_2, 60),
    ];
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Copy);

    shift_copy(&mut rig, 200);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(on(&rig, 0), notes);
    assert_eq!(count(&rig, syn_1), 2);
    assert_eq!(on_tracks(&rig, syn_1), [2, 0, 0, 0]);
}

#[test]
fn a_paste_gives_the_notes_as_they_were_at_the_copy() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let notes = [entered(0, syn_1, 60), entered(4, syn_1, 60)];
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Copy);
    rig.tap(200, Button::Step(4));
    rig.step(210);
    assert_eq!(on(&rig, 0), [notes[0]]);
    rig.control.view.steps.bar = 1;

    shift_copy(&mut rig, 300);

    assert_eq!(
        on(&rig, 0),
        [
            notes[0],
            Note { bar: 1, ..notes[0] },
            Note { bar: 1, ..notes[1] }
        ]
    );
}

#[test]
fn a_paste_waits_for_reports_before_it_builds() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.control.project.tracks[1].put(0, Some(syn_1));
    rig.tap(100, Button::Copy);
    // Three taps, three actions: the third lets go of the first's tree, whose blocks wait for the
    // report of the second's version.
    for (at, step) in [(200, 4), (300, 8), (400, 12)] {
        rig.tap(at, Button::Step(step));
    }
    rig.tap(500, Button::T2);
    rig.step(510);
    // SAFETY: the store lives while no step runs.
    #[allow(unsafe_code)]
    let waiting = unsafe { rig.notes.store() }.waiting();
    assert!(waiting);
    let sent = versions(&mut rig);

    shift_copy(&mut rig, 1_000);
    rig.step(2_000);
    assert_eq!(versions(&mut rig), []);
    assert_eq!(on(&rig, 1), []);

    for version in sent {
        rig.applied(version.number, 2_100);
    }
    rig.step(2_200);
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| (version.track, version.moment))
            .collect::<Vec<_>>(),
        [(1, 1_000 + budget::EDIT_LEAD as u64)]
    );
    assert_eq!(on(&rig, 1), [entered(0, syn_1, 60)]);
}

#[test]
fn a_paste_short_of_room_changes_nothing() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 16;
    for track in [1, 2] {
        rig.control.project.tracks[track].put(0, Some(syn_2));
    }
    // 64 notes of Syn 1 in each bar.
    let notes: Vec<Note> = (0..1_024)
        .map(|i: u16| Note {
            bar: i / 64,
            place: i % 64 * 120,
            ..in_bar(0, syn_1)
        })
        .collect();
    put_each(&mut rig, 0, notes.iter().copied());
    let pasted: Vec<Note> = notes
        .iter()
        .map(|&note| Note {
            sound: syn_2,
            ..note
        })
        .collect();
    copy_and_hit(&mut rig, 100, 0);
    // The paste onto T2 is the action before: its undo keeps T2 empty, which frees nothing.
    rig.tap(200, Button::T2);
    shift_copy(&mut rig, 300);
    assert_eq!(on(&rig, 1), pasted);
    report(&mut rig, 400);
    rig.tap(500, Button::T3);
    rig.step(510);
    fill_until(&rig, RESERVE + 8);
    let before = ready(&rig);

    shift_copy(&mut rig, 600);
    assert_eq!(said(&rig), Some(("Not enough memory", RECORD)));
    assert_eq!(tree(&rig, 2), Tree(None));
    assert_eq!((count(&rig, syn_2), on_tracks(&rig, syn_2)[2]), (1_024, 0));
    assert_eq!(ready(&rig), before);
    assert_eq!(versions(&mut rig), []);
    shift_cancel(&mut rig, 700);
    assert_eq!(tree(&rig, 1), Tree(None));
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));

    // Now the undo's redo, the kept version of an ended action, alone holds the notes it took off
    // T2: it gives way without a word, and the paste goes in once its blocks are reported.
    shift_copy(&mut rig, 800);
    assert_eq!(tree(&rig, 2), Tree(None));
    report(&mut rig, 900);
    rig.step(1_000);
    assert_eq!(on(&rig, 2), pasted);
    assert_eq!(said(&rig), None);
    shift_cancel(&mut rig, 1_100);
    assert_eq!(tree(&rig, 2), Tree(None));
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));

    // The redo gives way again, but its blocks do not make enough room: the refusal says the undo
    // went with it.
    fill_until(&rig, RESERVE - 8);
    shift_copy(&mut rig, 1_200);
    report(&mut rig, 1_300);
    rig.step(1_400);
    assert_eq!(said(&rig), Some(("Not enough memory. Undo lost", RECORD)));
    assert_eq!(tree(&rig, 2), Tree(None));
    shift_cancel(&mut rig, 1_500);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_paste_while_recording_joins_the_pass_and_can_lose_its_undo() {
    for ready in [None, Some(RESERVE), Some(0)] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = recording(&queue);
        let as_syn_2 = |notes: Vec<Note>| {
            notes
                .into_iter()
                .map(|note| Note {
                    sound: syn_2,
                    ..note
                })
                .collect::<Vec<_>>()
        };
        let put_in = entered(12, syn_1, 60);
        put(&mut rig, 0, 0, &[put_in]);
        rig.hit(24_000, 0, 100);
        rig.release(25_000, 0);
        rig.step(26_000);
        report(&mut rig, 27_000);
        rig.tap(30_000, Button::Copy);
        rig.tap(31_000, Button::T2);
        rig.step(31_010);
        if let Some(ready) = ready {
            // Only the pass's undo holds the put note's leaf, which makes the room for the
            // paste's second note, or with none ready not enough for its first.
            fill_until(&rig, ready);
        }

        shift_copy(&mut rig, 40_000);
        rig.step(41_000);

        assert_eq!(on(&rig, 0).len(), 2, "{ready:?}");
        match ready {
            None => {
                assert_eq!(on(&rig, 1), as_syn_2(on(&rig, 0)));
                rig.tap(60_000, Button::Rec);
                shift_cancel(&mut rig, 70_000);
                assert_eq!(
                    (on(&rig, 0), on(&rig, 1)),
                    (Vec::from([put_in]), Vec::new())
                );
            }
            Some(0) => {
                assert_eq!(said(&rig), Some(("Not enough memory. Undo lost", RECORD)));
                assert_eq!(on(&rig, 1), []);
                rig.tap(60_000, Button::Rec);
                shift_cancel(&mut rig, 70_000);
                assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
            }
            Some(_) => {
                assert_eq!(on(&rig, 1), as_syn_2(on(&rig, 0)));
                assert_eq!(said(&rig), Some(("Undo lost", RECORD)));
            }
        }
    }
}
