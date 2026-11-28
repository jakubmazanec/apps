//! CANCEL held with a pad while stopped, or with T1 to T4, clears a sound's or a track's notes
//! after a question. At 120 BPM in 4/4 a beat is 24,000 samples and a bar 96,000.

use super::super::bars::{Cut, Trim};
use super::pattern::{count, entered, fill_until, put, versions};
use super::undo::{in_bar, on, put_each, shift_cancel, two_synths};
use super::*;
use crate::store::Tree;
use crate::store::note::{Key, Note};
use crate::ui::layout::rect;
use crate::ui::question::draw_question;
use std::format;

/// Holds CANCEL, hits pad `pad` and lets go of both, from `sample` to 30 samples later, stepped
/// past.
fn cancel_and_hit(rig: &mut Rig<'_>, sample: u64, pad: u8) {
    rig.press(sample, Button::Cancel);
    rig.hit(sample + 10, pad, 100);
    rig.release(sample + 20, pad);
    rig.let_go(sample + 30, Button::Cancel);
    rig.step(sample + 40);
}

/// Holds CANCEL, taps `track` and lets go of CANCEL, from `sample` to 20 samples later, stepped
/// past.
fn cancel_and_track(rig: &mut Rig<'_>, sample: u64, track: Button) {
    rig.press(sample, Button::Cancel);
    rig.tap(sample + 10, track);
    rig.let_go(sample + 20, Button::Cancel);
    rig.step(sample + 30);
}

/// Whether the control part draws its picture without the question under one of these `lines`,
/// over an empty strip.
fn asks(rig: &mut Rig<'_>, lines: &[(&str, Color)]) -> bool {
    let question = rig.control.view.question.take();
    let mut screen = picture(&rig.control);
    rig.control.view.question = question;
    let below = STRIP_LINE + 1;
    screen.fill_rect(
        rect(0, below, WIDTH as i32, HEIGHT as i32 - below),
        BACKGROUND,
    );
    draw_question(&mut screen, lines);
    shows(&rig.control, &screen)
}

#[test]
fn cancel_and_a_pad_while_stopped_asks_to_clear_its_sound() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let kept = entered(8, syn_2, 60);
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_1, 60), kept],
    );
    let before = rig.control.project.patterns[0].tracks[0];

    rig.press(10, Button::Cancel);
    rig.hit(20, 0, 100);
    rig.release(30, 0);
    rig.step(40);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((syn_1, None)),
            count: 2,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Clear Syn 1 on T1?", TEXT),
            ("2 notes", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.let_go(50, Button::Cancel);
    rig.step(60);
    assert!(rig.control.view.question.is_some());
    assert_eq!(rig.sent(), []);

    rig.tap(100, Button::Ok);
    rig.step(110);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(on(&rig, 0), [kept]);
    assert_eq!(count(&rig, syn_1), 0);
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| version.track)
            .collect::<Vec<_>>(),
        [0]
    );

    shift_cancel(&mut rig, 200);
    assert_eq!(rig.control.project.patterns[0].tracks[0], before);
    assert_eq!(count(&rig, syn_1), 2);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn a_new_tap_of_cancel_keeps_the_notes() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    rig.tap(10, Button::Step(4));
    rig.step(20);
    let both = rig.control.project.patterns[0].tracks[0];
    cancel_and_hit(&mut rig, 100, 0);
    assert!(matches!(
        rig.control.view.question,
        Some(Question::Clear { count: 2, .. })
    ));

    rig.tap(200, Button::Cancel);
    rig.step(210);

    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[0].tracks[0], both);
    shift_cancel(&mut rig, 300);
    assert_eq!(on(&rig, 0), [entered(0, syn_1, 60)]);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn nothing_to_clear_asks_nothing() {
    let queue = Queue::new();
    let (mut rig, _, syn_2) = two_synths(&queue);
    put(&mut rig, 0, 1, &[entered(0, syn_2, 60)]);

    // Pad 2's Syn 2 has notes on T2 only, and pad 3 is empty.
    for pad in [1, 2] {
        cancel_and_hit(&mut rig, 100 * u64::from(pad), pad);
        assert_eq!(rig.control.view.question, None, "pad {}", pad + 1);
    }
    cancel_and_track(&mut rig, 300, Button::T3);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.track, 0);
}

#[test]
fn in_keys_mode_cancel_and_a_key_clears_that_pitch() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.tap(0, Button::PadsKeys);
    let c4 = [entered(0, syn_1, 60), entered(4, syn_1, 60)];
    put(&mut rig, 0, 0, &[c4[0], c4[1], entered(8, syn_1, 64)]);

    // Key 5 is E4.
    cancel_and_hit(&mut rig, 100, 4);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((syn_1, Some(64))),
            count: 1,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Clear Syn 1 E4 on T1?", TEXT),
            ("1 note", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(200, Button::Ok);
    rig.step(210);

    assert_eq!(on(&rig, 0), c4);
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn cancel_and_a_track_button_asks_to_clear_that_track() {
    for playing in [false, true] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        put(
            &mut rig,
            0,
            1,
            &[
                entered(0, syn_1, 60),
                entered(4, syn_2, 60),
                entered(8, syn_1, 62),
            ],
        );
        if playing {
            rig.tap(10, Button::Play);
        }

        cancel_and_track(&mut rig, 100, Button::T2);
        assert_eq!(
            rig.control.view.question,
            Some(Question::Clear {
                track: 1,
                notes: None,
                count: 3,
                undoable: true
            }),
            "{playing}"
        );
        assert!(asks(
            &mut rig,
            &[
                ("Clear T2?", TEXT),
                ("3 notes", DIM),
                ("OK clears, Cancel keeps", DIM)
            ]
        ));
        assert_eq!(rig.control.project.track, 0);
        versions(&mut rig);
        rig.tap(200, Button::Ok);
        rig.step(210);

        assert_eq!(rig.control.project.patterns[0].tracks[1], Tree(None));
        assert_eq!(
            versions(&mut rig)
                .iter()
                .map(|version| version.track)
                .collect::<Vec<_>>(),
            [1]
        );
        for sound in [syn_1, syn_2] {
            assert_eq!(count(&rig, sound), 0);
            assert_eq!(
                rig.control.project.pool.get(sound).unwrap().on_tracks,
                [0; 4]
            );
        }
    }
}

#[test]
fn a_clear_while_playing_lets_sounding_notes_ring() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    // Two beats from bar 1's start, which PLAY at 100 starts: it ends at 48,100.
    put(
        &mut rig,
        0,
        0,
        &[Note {
            length: 3_840,
            ..entered(0, syn_1, 60)
        }],
    );
    // The control part's own sequencer plays it as a version would give it.
    #[allow(unsafe_code)]
    {
        // SAFETY: the store lives while no step runs.
        let mut store = unsafe { rig.notes.store() };
        let tree = rig.control.project.patterns[0].tracks[0];
        store.hold(tree);
        rig.control.player.switch(0, tree, &store.reader());
    }
    rig.tap(100, Button::Play);
    rig.step(10_000);
    assert!(
        rig.control
            .player
            .sounding()
            .any(|note| note.sound == syn_1)
    );
    rig.sent();
    versions(&mut rig);

    cancel_and_track(&mut rig, 19_000, Button::T1);
    rig.tap(20_000, Button::Ok);
    rig.step(20_010);

    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| (version.track, version.moment, version.tree))
            .collect::<Vec<_>>(),
        [(0, 20_000 + budget::EDIT_LEAD as u64, Tree(None))]
    );
    // The note ends at its own end, and the next pass from 96,100 starts it no more.
    for (sample, rings) in [(48_000, true), (48_200, false), (96_200, false)] {
        rig.step(sample);
        assert_eq!(
            rig.control
                .player
                .sounding()
                .any(|note| note.sound == syn_1),
            rings,
            "{sample}"
        );
    }
    assert_eq!(rig.sent(), []);
}

#[test]
fn a_clear_over_the_undo_budget_asks_cant_undo() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    // Notes in bar 2 on every tick at pitch 0, then at pitch 1 and so on.
    let mut notes = (0..).map(|i: u32| Note {
        bar: 1,
        place: (i % 7_680) as u16,
        pitch: (i / 7_680) as u8,
        ..in_bar(0, syn_1)
    });
    let mut put_in = 0;
    while {
        // SAFETY: the store lives while no step runs.
        #[allow(unsafe_code)]
        let store = unsafe { rig.notes.store() };
        store.cut_cost(
            rig.control.project.patterns[0].tracks[0],
            Key::at(0, 0),
            Key::MAX,
            |_| true,
        ) <= budget::UNDO_BLOCKS
    } {
        put_each(&mut rig, notes.by_ref().take(1_000));
        put_in += 1_000;
    }
    rig.tap(100, Button::Step(4));
    rig.step(110);
    let tapped = rig.control.project.patterns[0].tracks[0];
    cancel_and_hit(&mut rig, 200, 0);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((syn_1, None)),
            count: put_in + 1,
            undoable: false
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Clear Syn 1 on T1?", TEXT),
            (&format!("{} notes", put_in + 1), DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));

    rig.tap(300, Button::Cancel);
    rig.step(310);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(rig.control.project.patterns[0].tracks[0], tapped);
    shift_cancel(&mut rig, 400);
    assert_eq!(on(&rig, 0).len() as u32, put_in);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));

    cancel_and_hit(&mut rig, 500, 0);
    rig.tap(600, Button::Ok);
    rig.step(610);
    assert_eq!(on(&rig, 0), []);
    assert_eq!(count(&rig, syn_1), 0);
    shift_cancel(&mut rig, 700);
    assert_eq!(said(&rig), Some(("Nothing to undo", ACCENT)));
}

#[test]
fn a_sound_clear_short_of_room_runs_bar_by_bar() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 16;
    // 64 notes in each bar, every 120 ticks, of Syn 1 and Syn 2 by turns.
    let notes: Vec<Note> = (0..1_024)
        .map(|i: u16| Note {
            bar: i / 64,
            place: i % 64 * 120,
            ..in_bar(0, if i.is_multiple_of(2) { syn_1 } else { syn_2 })
        })
        .collect();
    put_each(&mut rig, notes.iter().copied());
    fill_until(&rig, RESERVE + 8);
    cancel_and_hit(&mut rig, 100, 0);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((syn_1, None)),
            count: 512,
            undoable: false
        })
    );

    rig.tap(200, Button::Ok);
    let mut rounds = 0;
    for sample in (300..).step_by(100) {
        rig.step(sample);
        rounds += 1;
        if rig.control.trim.is_none() {
            break;
        }
        assert!(rounds < 100, "the removal stalls");
        // Until the reports come it sends nothing more.
        let sent = versions(&mut rig);
        rig.step(sample + 10);
        assert!(rig.control.trim.is_some());
        assert_eq!(versions(&mut rig), []);
        for version in sent {
            rig.applied(version.number, sample + 50);
        }
    }

    assert!(rounds > 2, "{rounds}");
    assert_eq!(
        on(&rig, 0),
        notes
            .into_iter()
            .filter(|note| note.sound == syn_2)
            .collect::<Vec<_>>()
    );
    assert_eq!((count(&rig, syn_1), count(&rig, syn_2)), (0, 512));
}

#[test]
fn a_notes_cut_with_to_at_or_before_from_takes_the_notes_outside_to_from() {
    // `to` before `from` takes both ends of the pattern, `to` at `from` every note.
    for every in [false, true] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        rig.control.project.patterns[0].bars = 2;
        let middle = entered(8, syn_1, 60);
        let other = entered(8, syn_2, 60);
        put(
            &mut rig,
            0,
            0,
            &[entered(0, syn_1, 60), middle, other, in_bar(1, syn_1)],
        );
        let (from, to, kept) = if every {
            (Key::at(0, 3_840), Key::at(0, 3_840), Vec::from([other]))
        } else {
            (Key::at(1, 0), Key::at(0, 3_840), Vec::from([middle, other]))
        };

        rig.control.trim = Some(Trim::new(
            Cut::Notes {
                track: 0,
                sound: syn_1,
                pitch: None,
                from,
                to,
            },
            100,
            0,
        ));
        rig.step(200);

        assert!(rig.control.trim.is_none());
        assert_eq!(on(&rig, 0), kept, "{every}");
        assert_eq!(count(&rig, syn_1), u32::from(!every));
    }
}
