//! CANCEL held with a pad while stopped, or with T1 to T4, clears a sound's or a track's notes
//! after a question, and held with a pad while playing erases the sound's notes as the music
//! passes. At 120 BPM in 4/4 a beat is 24,000 samples, a bar 96,000 and a tick 12.5.

use super::super::bars::{Cut, Trim};
use super::keys::a_minor;
use super::pattern::{count, entered, fill_until, put, versions};
use super::record::moments;
use super::step_view::noted;
use super::undo::{in_bar, on, put_each, shift_cancel, two_synths};
use super::*;
use crate::param::CHORD;
use crate::project::FOUR_FOUR;
use crate::sequencer::Meter;
use crate::store::Tree;
use crate::store::note::{Key, Note};
use crate::ui::layout::rect;
use crate::ui::question::draw_question;
use std::{format, vec};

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
            notes: Some((syn_1, Some(Chord::note(64)))),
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
fn cancel_and_a_chord_key_ask_to_clear_its_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = a_minor(&mut rig);
    put(
        &mut rig,
        0,
        0,
        &[57, 60, 62, 64].map(|pitch| entered(0, syn_1, pitch)),
    );
    cancel_and_hit(&mut rig, 100, 0);
    assert!(asks(
        &mut rig,
        &[
            ("Clear Syn 1 A3 on T1?", TEXT),
            ("1 note", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(200, Button::Cancel);
    rig.control.project.tracks[0].set(CHORD.id, 1);

    cancel_and_hit(&mut rig, 300, 0);
    assert_eq!(
        rig.control.view.question,
        Some(Question::Clear {
            track: 0,
            notes: Some((
                syn_1,
                Some(Chord {
                    pitch: 57,
                    shape: 137
                })
            )),
            count: 3,
            undoable: true
        })
    );
    assert!(asks(
        &mut rig,
        &[
            ("Clear Syn 1 A3 chord on T1?", TEXT),
            ("3 notes", DIM),
            ("OK clears, Cancel keeps", DIM)
        ]
    ));
    rig.tap(400, Button::Ok);
    rig.step(410);

    assert_eq!(on(&rig, 0), [entered(0, syn_1, 62)]);
    assert_eq!(count(&rig, syn_1), 1);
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
        put_each(&mut rig, 0, notes.by_ref().take(1_000));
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
    put_each(&mut rig, 0, notes.iter().copied());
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
/// would give them in the pattern's length, and plays from PLAY at sample 0, stepped past; the
/// messages and versions so far are taken.
#[allow(unsafe_code)]
fn playing(rig: &mut Rig<'_>, notes: &[Note]) {
    put(rig, 0, 0, notes);
    {
        // SAFETY: the store lives while no step runs.
        let mut store = unsafe { rig.notes.store() };
        let tree = rig.control.project.patterns[0].tracks[0];
        store.hold(tree);
        rig.control.player.switch(0, tree, &store.reader());
        let meter = Meter {
            tick: 0,
            bar: 0,
            bars: rig.control.project.patterns[0].bars,
            signature: FOUR_FOUR,
        };
        rig.control.player.meter(meter, &store.reader());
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

/// The cells in which STEP draws Syn 1's notes (lane 1) and Syn 2's (lane 2), and the step buttons
/// that light, stepped to `sample`.
fn shown(rig: &mut Rig<'_>, sample: u64) -> [Vec<u32>; 3] {
    rig.step(sample);
    let marks = noted(rig);
    let cells = |lane: usize| {
        (0..GRID_CELLS as u32)
            .filter(|&cell| marks[lane][cell as usize].is_some())
            .collect()
    };
    let lit = rig
        .lit()
        .into_iter()
        .filter_map(|light| light.checked_sub(step(0)).filter(|&light| light < 16))
        .collect();
    [cells(0), cells(1), lit]
}

/// The cells of `pitch`'s row in which ROLL draws a note, as the latest step that redrew left them.
fn rolled(rig: &Rig<'_>, pitch: u8) -> Vec<i32> {
    let ShownNotes::Roll(pixels) = &rig.control.shown_notes else {
        panic!("ROLL shows");
    };
    let row = &pixels[usize::from(rig.control.view.roll.top - pitch)];
    (0..16)
        .filter(|&cell| row[(CELL * cell + NOTE_X) as usize] != RollPixel::NONE)
        .collect()
}

/// `notes` with Syn 1's E4s between its beats, in order.
fn with_e4(syn_1: SoundNumber, mut notes: Vec<Note>) -> Vec<Note> {
    notes.extend([entered(5, syn_1, 64), entered(9, syn_1, 64)]);
    notes.sort_by_key(Note::key);
    notes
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
    // Answer 4: beats 2 and 3 went silent, and STEP and the step lights show them no more. The
    // music is on step 10.
    assert_eq!(
        shown(&mut rig, 59_000),
        [vec![0, 12], vec![2, 6, 10, 14], vec![0, 9, 12]]
    );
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
        shown(&mut rig, 60_010),
        [vec![0, 12], vec![2, 6, 10, 14], vec![0, 10, 12]]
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
fn an_erase_that_takes_the_open_menus_notes_closes_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    // On beat 2, which the music reaches at 24,000.
    rig.control.view.steps.place = 1_920;
    rig.tap(10_020, Button::Ok);
    rig.press(10_030, Button::Down);
    rig.step(10_040);
    assert!(rig.control.in_cell_menu());

    // Down stays held: on STEP it would repeat into Syn 2's lane.
    rig.release(30_000, 0);
    rig.step(30_010);

    assert_eq!(on(&rig, 0), without(syn_1, syn_2, &[2]));
    picture(&rig.control);
    assert_eq!(rig.control.view.context_menu, None);
    rig.step(10_030 + REPEAT_DELAY + 5 * REPEAT_EVERY);
    assert_eq!(rig.track().selected_sound, Some(syn_1));
}

#[test]
fn an_erased_note_leaves_the_screen_as_the_music_reaches_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);

    // Just before beat 2, at it, after it and after beat 3, the music on steps 4, 5, 6 and 10
    // (answer 4). At beat 2 its step lights, flipped as a step without a note.
    for (sample, syn_1, lit) in [
        (23_999, &[0, 4, 8, 12][..], &[0, 3, 4, 8, 12][..]),
        (24_000, &[0, 8, 12], &[0, 4, 8, 12]),
        (31_000, &[0, 8, 12], &[0, 5, 8, 12]),
        (55_000, &[0, 12], &[0, 9, 12]),
    ] {
        assert_eq!(
            shown(&mut rig, sample),
            [syn_1.to_vec(), vec![2, 6, 10, 14], lit.to_vec()],
            "{sample}"
        );
    }
}

#[test]
fn nothing_vanished_comes_back_while_the_removal_runs() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.patterns[0].bars = 2;
    let notes: Vec<Note> = (0..2)
        .flat_map(|bar| {
            beats(syn_1, syn_2)
                .into_iter()
                .map(move |note| Note { bar, ..note })
        })
        .collect();
    playing(&mut rig, &notes);
    fill_until(&rig, RESERVE - 1);
    // Syn 1 from after beat 1 of bar 1 and Syn 2 from bar 2, until CANCEL goes up after beat 2 of
    // bar 2. The memory is so short that the removals wait for reports.
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    rig.hit(100_000, 1, 100);
    // Bar 2's cells from 16; the music is on step 8 of bar 2, which the step buttons show.
    let kept = [vec![0, 24, 28], vec![2, 6, 10, 14, 26, 30], vec![7, 8, 12]];
    assert_eq!(shown(&mut rig, 139_000), kept);

    rig.let_go(140_000, Button::Cancel);
    rig.release(140_000, 0);
    rig.release(140_000, 1);
    let mut rounds = 0;
    for sample in (140_010..).step_by(100) {
        assert_eq!(shown(&mut rig, sample), kept, "{sample}");
        if rig.control.trim.is_none() && rig.control.removals.peek().is_none() {
            break;
        }
        rounds += 1;
        assert!(rounds < 30, "the removal stalls");
        for version in versions(&mut rig) {
            rig.applied(version.number, sample + 50);
        }
    }

    assert!(rounds > 1, "{rounds}");
    // The 16 notes less the 5 of Syn 1 and the 2 of Syn 2 that went silent.
    assert_eq!(on(&rig, 0).len(), 9);
}

#[test]
fn a_note_reaching_into_the_view_leaves_while_the_music_is_out_of_view() {
    // STEP's view, which ROLL shares, from cell 5 of 4 bars: Syn 1's note from cell 3 runs two
    // beats into it, and the music's line stays left of the view.
    for roll in [false, true] {
        let queue = Queue::new();
        let (mut rig, syn_1, _) = two_synths(&queue);
        rig.control.project.patterns[0].bars = 4;
        rig.control.view.steps.place = 6 * 480;
        rig.control.view.step_view.first_tick = 4 * 480;
        playing(
            &mut rig,
            &[Note {
                length: 3_840,
                ..entered(2, syn_1, 60)
            }],
        );
        if roll {
            rig.menu(20, 1);
        }
        rig.press(5_990, Button::Cancel);
        rig.hit(6_000, 0, 100);

        // Drawn at the hit, gone once the music passed its start.
        for (sample, drawn) in [(6_010, true), (16_000, false)] {
            rig.step(sample);
            assert_eq!(rig.control.music_x(sample), None, "{roll} {sample}");
            let shows = match &rig.control.shown_notes {
                ShownNotes::Step(marks, from_left) => {
                    from_left[0].is_some() || marks[0].iter().any(Option::is_some)
                }
                ShownNotes::Roll(pixels) => pixels[usize::from(rig.control.view.roll.top - 60)]
                    .iter()
                    .any(|&pixel| pixel != RollPixel::NONE),
            };
            assert_eq!(shows, drawn, "{roll} {sample}");
        }
    }
}

#[test]
fn on_roll_in_keys_mode_only_the_keys_pitch_leaves() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    rig.control.project.tracks[0].mode = PadMode::Keys;
    playing(&mut rig, &with_e4(syn_1, beats(syn_1, syn_2)));
    rig.menu(20, 1);
    // Key 1 is C4.
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);

    // Syn 2's off-beats are at C4 too, and the E4s stay as the music passes them.
    for (sample, c4) in [
        (31_000, &[0, 2, 6, 8, 10, 12, 14][..]),
        (55_000, &[0, 2, 6, 10, 12, 14]),
    ] {
        rig.step(sample);
        assert_eq!(rolled(&rig, 60), c4, "{sample}");
        assert_eq!(rolled(&rig, 64), [5, 9], "{sample}");
    }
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
fn an_erase_while_a_swung_note_waits_removes_it() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let track = &mut rig.control.project.tracks[0];
    track.set(GRID.id, 960);
    track.set(SWING.id, 75);
    rig.control.player.set_swing(0, track.swing());
    playing(&mut rig, &beats(syn_1, syn_2));

    // Tick 1,040 is past Syn 2's straight 960, heard at 1,440, and the erase is let go before
    // 2,880 is heard at 3,360.
    rig.press(12_990, Button::Cancel);
    rig.hit(13_000, 1, 100);
    rig.release(20_000, 1);
    rig.step(20_010);

    let kept = beats(syn_1, syn_2)
        .into_iter()
        .filter(|note| note.place != 960)
        .collect::<Vec<_>>();
    assert_eq!(on(&rig, 0), kept);

    // A second erase from tick 2,080 ends at tick 3,042, past 2,880's straight tick but before
    // it is heard, so 2,880 stays.
    rig.hit(26_000, 1, 100);
    rig.release(37_000, 1);
    rig.step(37_010);

    assert_eq!(on(&rig, 0), kept);
}

#[test]
fn raising_swing_while_erasing_keeps_the_erase_within_its_pass() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let track = &mut rig.control.project.tracks[0];
    track.set(GRID.id, 960);
    rig.control.player.set_swing(0, track.swing());
    playing(&mut rig, &beats(syn_1, syn_2));

    // From tick 880, past Syn 2's 960, then SWING goes to 75 as encoder 3 would turn it: the end
    // at tick 1,066 straightens to 711, before the start.
    rig.press(10_990, Button::Cancel);
    rig.hit(11_000, 1, 100);
    rig.step(12_100);
    rig.control.project.tracks[0].set(SWING.id, 75);
    rig.control
        .player
        .set_swing(0, rig.control.project.tracks[0].swing());
    rig.release(12_300, 1);
    rig.step(12_310);

    let kept = beats(syn_1, syn_2)
        .into_iter()
        .filter(|note| note.place != 960)
        .collect::<Vec<_>>();
    assert_eq!(on(&rig, 0), kept);
}

#[test]
fn a_swung_erase_hides_nothing_before_a_note_goes_silent() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    let track = &mut rig.control.project.tracks[0];
    track.set(GRID.id, 960);
    track.set(SWING.id, 75);
    rig.control.player.set_swing(0, track.swing());
    playing(&mut rig, &beats(syn_1, syn_2));
    let before = shown(&mut rig, 17_960);

    // Ticks 1,439 and 1,440 both straighten to Syn 2's 960, which is heard at 1,440.
    rig.press(17_970, Button::Cancel);
    rig.hit(17_980, 1, 100);

    assert_eq!(shown(&mut rig, 17_990)[..2], before[..2]);
}

#[test]
fn an_erase_held_a_pass_or_more_removes_every_note_of_the_sound() {
    let queue = Queue::new();
    let (mut rig, syn_1, syn_2) = two_synths(&queue);
    playing(&mut rig, &beats(syn_1, syn_2));

    // A pass and a beat and a quarter.
    rig.press(10_000, Button::Cancel);
    rig.hit(10_010, 0, 100);
    // A pass after the hit nothing of Syn 1 is drawn or lit; the music is on step 3.
    assert_eq!(
        shown(&mut rig, 110_000),
        [vec![], vec![2, 6, 10, 14], vec![2]]
    );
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
    playing(&mut rig, &with_e4(syn_1, beats(syn_1, syn_2)));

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
                pitch: Some(Chord::note(60))
            }
        )]
    );
    assert_eq!(sounding_at(&mut rig, 25_000), []);
    assert_eq!(sounding_at(&mut rig, 31_000), [(syn_1, 64)]);
    rig.release(60_000, 0);
    rig.step(60_010);

    assert_eq!(on(&rig, 0), with_e4(syn_1, without(syn_1, syn_2, &[2, 3])));
}

#[test]
fn an_erase_by_a_chord_key_takes_its_notes_as_the_music_passes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = a_minor(&mut rig);
    rig.control.project.tracks[0].set(CHORD.id, 1);
    let kept = entered(6, syn_1, 62);
    playing(
        &mut rig,
        &[
            entered(4, syn_1, 57),
            entered(5, syn_1, 60),
            kept,
            entered(8, syn_1, 64),
        ],
    );

    // Key 1 is the chord A3, C4 and E4.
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
                pitch: Some(Chord {
                    pitch: 57,
                    shape: 137
                })
            }
        )]
    );
    assert_eq!(sounding_at(&mut rig, 31_000), []);
    assert_eq!(sounding_at(&mut rig, 37_000), [(syn_1, 62)]);
    assert_eq!(sounding_at(&mut rig, 49_000), []);
    rig.release(60_000, 0);
    rig.step(60_010);

    assert_eq!(on(&rig, 0), [kept]);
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
        // The count-in passes no note.
        assert_eq!(shown(&mut rig, 79_000)[0], [0, 4, 8, 12]);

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
        (48..64).map(Chord::note).collect::<Vec<_>>()
    );
}
