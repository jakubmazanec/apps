//! CANCEL held with a pad while stopped, or with T1 to T4, clears a sound's or a track's notes
//! after a question, and held with a pad while playing erases the sound's notes as the music
//! passes. At 120 BPM in 4/4 a beat is 24,000 samples, a bar 96,000 and a tick 12.5.

use super::super::bars::{Cut, Trim};
use super::pattern::{count, entered, fill_until, put, versions};
use super::record::moments;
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
pub(super) fn asks(rig: &mut Rig<'_>, lines: &[(&str, Color)]) -> bool {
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
fn undo_takes_back_a_track_clear() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let notes = [
        entered(0, syn_1, 60),
        entered(4, syn_2, 60),
        entered(8, syn_1, 62),
    ];
    put(&mut rig, 0, 1, &notes);
    let on_tracks = |rig: &Rig<'_>, sound| rig.control.project.pool.get(sound).unwrap().on_tracks;
    let counts = [on_tracks(&rig, syn_1), on_tracks(&rig, syn_2)];
    cancel_and_track(&mut rig, 100, Button::T2);
    rig.tap(200, Button::Ok);
    rig.step(210);
    assert_eq!(on(&rig, 1), []);

    shift_cancel(&mut rig, 300);

    assert_eq!(on(&rig, 1), notes);
    assert_eq!(counts, [[0, 2, 0, 0], [0, 1, 0, 0]]);
    assert_eq!([on_tracks(&rig, syn_1), on_tracks(&rig, syn_2)], counts);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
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
fn a_track_clear_short_of_room_keeps_its_undo_but_a_sound_clear_does_not() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let notes = [
        entered(0, syn_1, 60),
        entered(4, syn_2, 60),
        entered(8, syn_1, 62),
    ];
    put(&mut rig, 0, 0, &notes);
    fill_until(&rig, RESERVE);

    // A sound's removal copies blocks, which would leave fewer than `RESERVE`.
    cancel_and_hit(&mut rig, 100, 0);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((syn_1, None)),
            count: 2,
            undoable: false
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Can't undo. Clear Syn 1 on T1?", TEXT),
            ("2 notes", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(200, Button::Cancel);

    // A whole track's takes an empty tree, which takes no block.
    cancel_and_track(&mut rig, 300, Button::T1);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: None,
            count: 3,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Clear T1?", TEXT),
            ("3 notes", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(400, Button::Ok);
    rig.step(410);
    assert_eq!(on(&rig, 0), []);

    shift_cancel(&mut rig, 500);
    assert_eq!(on(&rig, 0), notes);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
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

/// Syn 1 on every beat of bar 1 and Syn 2 on every off-beat, in order.
fn beats(syn_1: SoundNumber, syn_2: SoundNumber) -> Vec<Note> {
    (0..16)
        .step_by(2)
        .map(|sixteenth| {
            entered(
                sixteenth,
                if sixteenth % 4 == 0 { syn_1 } else { syn_2 },
                60,
            )
        })
        .collect()
}

/// `beats` without Syn 1's beats `gone`, counted from 1.
fn without(syn_1: SoundNumber, syn_2: SoundNumber, gone: &[u16]) -> Vec<Note> {
    beats(syn_1, syn_2)
        .into_iter()
        .filter(|note| note.sound != syn_1 || !gone.contains(&(note.place / 1_920 + 1)))
        .collect()
}

/// Puts `notes` on T1 of pattern 1, which the control part's own sequencer plays as a version
/// would give them, and plays from PLAY at sample 0, stepped past; the messages and versions so
/// far are taken.
#[allow(unsafe_code)]
fn playing(rig: &mut Rig<'_>, notes: &[Note]) {
    put(rig, 0, 0, notes);
    {
        // SAFETY: the store lives while no step runs.
        let mut store = unsafe { rig.notes.store() };
        let tree = rig.control.project.patterns[0].tracks[0];
        store.hold(tree);
        rig.control.player.switch(0, tree, &store.reader());
    }
    rig.tap(0, Button::Play);
    rig.step(10);
    rig.sent();
    versions(rig);
}

/// The sounds the control part's own sequencer has sounding, stepped to `sample`.
fn sounding_at(rig: &mut Rig<'_>, sample: u64) -> Vec<(SoundNumber, u8)> {
    rig.step(sample);
    rig.control
        .player
        .sounding()
        .map(|note| (note.sound, note.pitch))
        .collect()
}

/// The sample and kind of every message that was sent.
fn sent_kinds(rig: &mut Rig<'_>) -> Vec<(u64, MessageKind)> {
    rig.sent()
        .into_iter()
        .map(|message| (message.at, message.kind))
        .collect()
}

#[test]
fn cancel_and_a_pad_while_playing_silences_its_sound_at_once() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.synth_on(2);
    playing(&mut rig, &beats(syn_1, syn_2));

    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    // Syn 3 has no notes on T1.
    rig.hit(10_020, 2, 100);
    rig.step(10_030);

    assert_eq!(
        sent_kinds(&mut rig),
        [(
            10_010,
            MessageKind::Erase {
                track: 0,
                sound: syn_1,
                pitch: None
            }
        )]
    );
    // Syn 1's beats 2 to 4 start nothing, and Syn 2's off-beats play.
    for beat in 1..4 {
        let at = 24_000 * beat;
        assert_eq!(sounding_at(&mut rig, at + 1_000), [], "{beat}");
        assert_eq!(sounding_at(&mut rig, at + 13_000), [(syn_2, 60)], "{beat}");
    }
}

#[test]
fn letting_go_removes_what_went_silent() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    let until = 60_000 + budget::EDIT_LEAD as u64;
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.step(59_000);
    // Answer 4: Syn 1's step lights still show beats 2 and 3.
    for beat in [0, 4, 8, 12] {
        assert!(rig.lit().contains(&step(beat)), "{beat}");
    }
    rig.sent();

    rig.release(60_000, 0);
    rig.step(60_010);

    assert_eq!(
        sent_kinds(&mut rig),
        [(
            60_000,
            MessageKind::EndErase {
                of: Some((0, syn_1, None)),
                until
            }
        )]
    );
    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2, 3]));
    // The music is on step 11.
    assert_eq!(
        rig.lit()
            .into_iter()
            .filter(|light| (step(0)..step(16)).contains(light))
            .collect::<Vec<_>>(),
        [step(0), step(10), step(12)]
    );
    assert_eq!(
        versions(&mut rig)
            .iter()
            .map(|version| (version.track, version.moment))
            .collect::<Vec<_>>(),
        [(0, until)]
    );
    assert_eq!(count(&rig, syn_1), 2);
}

#[test]
fn an_erase_across_the_loop_point_removes_both_ends() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));

    // From between beats 3 and 4 to between beats 1 and 2 of the next pass.
    rig.press(60_000, Button::Cancel);
    rig.hit(60_010, 0, 100);
    rig.release(100_000, 0);
    rig.step(100_010);

    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[1, 4]));
}

#[test]
fn an_erase_held_a_pass_or_more_removes_every_note_of_the_sound() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));

    // A pass and a beat and a quarter.
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.release(10_010 + 126_000, 0);
    rig.step(140_000);

    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[1, 2, 3, 4]));
    assert_eq!(count(&rig, syn_1), 0);
}

#[test]
fn cancel_let_go_first_ends_every_erase_as_one_action() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    let before = rig.control.project.patterns[0].tracks[0];
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.hit(10_020, 1, 100);
    rig.step(10_030);
    rig.sent();

    rig.let_go(60_000, Button::Cancel);
    rig.release(70_000, 0);
    rig.release(70_000, 1);
    rig.step(70_010);

    assert_eq!(
        sent_kinds(&mut rig),
        [(
            60_000,
            MessageKind::EndErase {
                of: None,
                until: 60_000 + budget::EDIT_LEAD as u64
            }
        )]
    );
    assert_eq!(
        on(&rig, 0),
        [
            entered(0, syn_1, 60),
            entered(12, syn_1, 60),
            entered(14, syn_2, 60)
        ]
    );
    shift_cancel(&mut rig, 80_000);
    assert_eq!(rig.control.project.patterns[0].tracks[0], before);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn two_pads_of_one_sound_erase_until_both_are_let_go() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.put(2, Some(syn_1));
    playing(&mut rig, &beats(syn_1, syn_2));
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.hit(34_010, 2, 100);

    rig.release(60_000, 0);
    rig.step(60_010);

    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2, 3]));
    // Beat 4 is still silent.
    assert_eq!(sounding_at(&mut rig, 73_000), []);
    rig.release(80_000, 2);
    rig.step(80_010);
    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2, 3, 4]));
}

#[test]
fn stop_ends_a_held_erase() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.step(10_020);
    rig.sent();

    // Less than `EDIT_LEAD` before beat 3, which stays. Bar 1 plays again from 70,000.
    rig.tap(47_500, Button::Stop);
    rig.tap(70_000, Button::Play);
    rig.step(71_000);

    assert!(
        !rig.sent()
            .iter()
            .any(|message| matches!(message.kind, MessageKind::EndErase { .. }))
    );
    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2]));
    assert!(sounding_at(&mut rig, 71_000).contains(&(syn_1, 60)));
    versions(&mut rig);
    rig.release(75_000, 0);
    rig.step(75_010);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn a_jump_removes_what_was_erased_and_erasing_goes_on_from_the_bar_it_lands_on() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    let before = rig.control.project.patterns[0].tracks[0];
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.step(10_020);
    rig.sent();

    // Less than `EDIT_LEAD` before beat 3, which stays. Bar 1 plays again from 47,500, its beats
    // at 47,500, 71,500, 95,500 and 119,500.
    rig.press(47_500, Button::Shift);
    rig.tap(47_500, Button::Play);
    rig.let_go(47_502, Button::Shift);
    rig.step(47_510);

    assert!(matches!(
        sent_kinds(&mut rig)[..],
        [(47_500, MessageKind::Play { .. })]
    ));
    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2]));
    assert_eq!(moments(&mut rig), [(0, 47_500 + budget::EDIT_LEAD as u64)]);
    // Syn 1 starts nothing while the pad is held, beat 1 at the bar line included.
    for at in [48_500, 96_500] {
        assert_eq!(sounding_at(&mut rig, at), [], "{at}");
    }
    let until = 100_000 + budget::EDIT_LEAD as u64;
    rig.release(100_000, 0);
    rig.step(100_010);
    assert_eq!(
        sent_kinds(&mut rig),
        [(
            100_000,
            MessageKind::EndErase {
                of: Some((0, syn_1, None)),
                until
            }
        )]
    );
    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[1, 2, 3]));
    assert_eq!(moments(&mut rig), [(0, until)]);
    assert_eq!(sounding_at(&mut rig, 120_500), [(syn_1, 60)]);

    rig.let_go(125_000, Button::Cancel);
    shift_cancel(&mut rig, 130_000);
    assert_eq!(rig.control.project.patterns[0].tracks[0], before);
    assert_eq!(said(&rig), Some(("Undo", ACCENT)));
}

#[test]
fn in_keys_mode_an_erase_takes_only_that_pitch() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    // Syn 1's E4s between its beats.
    let with_e4 = |mut notes: Vec<Note>| {
        notes.extend([entered(5, syn_1, 64), entered(9, syn_1, 64)]);
        notes.sort_by_key(Note::key);
        notes
    };
    playing(&mut rig, &with_e4(beats(syn_1, syn_2)));

    // Key 1 is C4.
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.step(10_020);
    assert_eq!(
        sent_kinds(&mut rig),
        [(
            10_010,
            MessageKind::Erase {
                track: 0,
                sound: syn_1,
                pitch: Some(60)
            }
        )]
    );
    assert_eq!(sounding_at(&mut rig, 25_000), []);
    assert_eq!(sounding_at(&mut rig, 31_000), [(syn_1, 64)]);
    rig.release(60_000, 0);
    rig.step(60_010);

    assert_eq!(on(&rig, 0), with_e4(without(syn_1, syn_2, &[2, 3])));
}

#[test]
fn an_erase_in_the_count_in_starts_at_the_patterns_start() {
    // Let go of after beat 2 or in the count-in.
    for (release, gone) in [(126_000, &[1, 2][..]), (80_000, &[])] {
        let queue = Queue::new();
        let (mut rig, syn_1, syn_2) = two_synths(&queue);
        // REC armed with COUNT-IN at 1 bar: the pattern starts at 96,000.
        rig.tap(0, Button::Rec);
        playing(&mut rig, &beats(syn_1, syn_2));
        rig.press(50_000, Button::Cancel);
        rig.hit(50_010, 0, 100);

        rig.release(release, 0);
        rig.step(release + 10);

        assert_eq!(on(&rig, 0), without(syn_1, syn_2, gone), "{release}");
    }
}

#[test]
fn an_erase_while_recording_joins_the_pass() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.settings.set(COUNT_IN.id, 0);
    rig.tap(0, Button::Rec);
    playing(&mut rig, &beats(syn_1, syn_2));
    let before = rig.control.project.patterns[0].tracks[0];
    rig.hit(30_000, 1, 100);
    rig.release(31_000, 1);
    rig.press(40_000, Button::Cancel);
    rig.hit(40_010, 0, 100);
    rig.release(60_000, 0);
    rig.let_go(60_010, Button::Cancel);
    rig.tap(70_000, Button::Rec);
    rig.step(70_010);
    let recorded = on(&rig, 0);
    assert_eq!(recorded.len(), 8);
    assert!(!recorded.contains(&entered(8, syn_1, 60)));

    shift_cancel(&mut rig, 80_000);

    assert_eq!(rig.control.project.patterns[0].tracks[0], before);
}

#[test]
fn at_most_sixteen_erases_run_at_once() {
    let queue = Queue::new();
    let (mut rig, syn_1, _) = two_synths(&queue);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    playing(
        &mut rig,
        &(48..65)
            .map(|pitch| entered(0, syn_1, pitch))
            .collect::<Vec<_>>(),
    );

    rig.press(10_000, Button::Cancel);
    // A MIDI note that erases already starts no second erase when it comes again.
    rig.note_on(10_000, 48, 100);
    for pitch in 48..65 {
        rig.note_on(10_000 + u64::from(pitch), pitch, 100);
    }
    rig.step(11_000);

    assert_eq!(
        rig.sent()
            .into_iter()
            .filter_map(|message| match message.kind {
                MessageKind::Erase { pitch, .. } => pitch,
                _ => None,
            })
            .collect::<Vec<_>>(),
        (48..64).collect::<Vec<_>>()
    );
}
