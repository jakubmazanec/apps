//! SHIFT + step switches patterns, and the step buttons show them while SHIFT is held. At 120 BPM
//! in 4/4 a bar is 96,000 samples.

use super::super::clipboard::Clipped;
use super::copy::clip_notes;
use super::pattern::{count, entered, fill_until, notes_in, put, ready, versions};
use super::patterns::on_patterns;
use super::record::shows_header;
use super::step_view::on_tracks;
use super::timing::{THREE_FOUR, choose, meter, on_bars, playing_4_bars, tempo};
use super::undo::shift_cancel;
use super::*;
use crate::control::context_menu::ContextMenu;
use crate::control::lanes::Lane;
use crate::project::FOUR_FOUR;
use crate::sequencer::{Meter, Run};
use crate::store::Tree;
use crate::store::note::Note;

/// SHIFT held over a tap of step `step` (from 0) at `sample`, stepped past.
pub(super) fn shift_step(rig: &mut Rig<'_>, sample: u64, step: u8) {
    rig.press(sample, Button::Shift);
    rig.tap(sample, Button::Step(step));
    rig.let_go(sample + 2, Button::Shift);
    rig.step(sample + 3);
}

/// The `Queue` of a pattern of `bars` bars of 4/4 that waits to take over at tick `tick`.
pub(super) fn waiting(tick: u64, bars: u16) -> MessageKind {
    MessageKind::Queue {
        meter: Some(Meter {
            tick,
            bar: 0,
            bars,
            signature: FOUR_FOUR,
        }),
    }
}

/// The versions numbered from `first` in which the four tracks take `trees` at `moment`, queued
/// or not.
pub(super) fn four(first: u32, moment: u64, trees: [Tree; 4], queued: bool) -> Vec<Version> {
    (0..4)
        .map(|track| Version {
            number: first + u32::from(track),
            moment,
            track,
            tree: trees[usize::from(track)],
            queued,
        })
        .collect()
}

#[test]
fn stopped_shift_and_a_step_switch_at_once() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(4, synth, 60)]);

    shift_step(&mut rig, 100, 1);

    assert_eq!((rig.control.project.pattern, rig.control.playing), (1, 1));
    assert_eq!(rig.sent(), [message(0, 100, meter(0, 0, 1, FOUR_FOUR))]);
    let trees = rig.control.project.patterns[1].tracks;
    assert_eq!(versions(&mut rig), four(1, 100 + 1_024, trees, false));
    assert!(shows_header(&rig.control, ["P2", "1/1", "120.0"], None));
}

#[test]
fn a_fresh_pattern_takes_the_length_it_came_from() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    on_bars(&mut rig, 0);
    // Its own length, 1 bar.
    choose(&mut rig, 30, 0, &[]);
    rig.step(40);
    assert!(!rig.control.project.patterns[0].changed);

    // 4 bars, two rows down.
    choose(&mut rig, 70, 0, &[Button::Down, Button::Down]);
    rig.step(80);
    assert!(rig.control.project.patterns[0].changed);
    shift_step(&mut rig, 100, 1);
    assert_eq!(rig.control.project.patterns[1].bars, 4);
    assert!(!rig.control.project.patterns[1].changed);

    // Back with step 1, 2 bars, the row above 4 bars, and step 2 again.
    shift_step(&mut rig, 200, 0);
    choose(&mut rig, 320, 0, &[Button::Up]);
    shift_step(&mut rig, 400, 1);
    assert_eq!(rig.control.project.patterns[1].bars, 2);

    // Pattern 3 gets a note while 1 bar long, and pattern 2 becomes 4 bars, the row below 2 bars.
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 2, 0, &[entered(0, synth, 60)]);
    assert!(rig.control.project.patterns[2].changed);
    choose(&mut rig, 520, 0, &[Button::Down]);
    shift_step(&mut rig, 600, 2);
    assert_eq!(rig.control.project.patterns[1].bars, 4);
    assert_eq!(rig.control.project.patterns[2].bars, 1);
}

#[test]
fn shift_and_the_current_patterns_step_or_a_held_step_do_nothing() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(4, synth, 60)]);

    shift_step(&mut rig, 100, 0);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);

    // Step 5 held over SHIFT + step 2.
    rig.press(200, Button::Step(4));
    shift_step(&mut rig, 300, 1);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 0));
    assert!(rig.control.held_values.is_some());
}

#[test]
fn shift_and_a_step_do_nothing_while_cancel_or_copy_decides() {
    for holder in [Button::Cancel, Button::Copy] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);

        rig.press(100, holder);
        shift_step(&mut rig, 200, 1);
        rig.let_go(300, holder);
        rig.step(310);

        assert_eq!(rig.sent(), []);
        assert_eq!(versions(&mut rig), []);
        assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 0));
    }
}

#[test]
fn the_lanes_count_the_new_patterns_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // On no pad, so its notes on T1 give it an extra lane.
    let kick = rig.control.project.pool.new_synth().unwrap();
    put(
        &mut rig,
        0,
        0,
        &[0, 4, 8].map(|sixteenth| entered(sixteenth, kick, 60)),
    );
    put(&mut rig, 1, 0, &[entered(0, kick, 60)]);
    let lanes = |rig: &Rig<'_>| rig.control.lanes().collect::<Vec<_>>();
    let pads = (0..12).map(Lane::Pad).collect::<Vec<_>>();
    let with_kick = [&pads[..], &[Lane::Extra(kick)]].concat();
    assert_eq!(on_tracks(&rig, kick), [3, 0, 0, 0]);
    assert_eq!(lanes(&rig), with_kick);

    shift_step(&mut rig, 100, 1);
    assert_eq!(on_tracks(&rig, kick), [1, 0, 0, 0]);
    assert_eq!(lanes(&rig), with_kick);

    // Pattern 3 has none.
    shift_step(&mut rig, 200, 2);
    assert_eq!(on_tracks(&rig, kick), [0; 4]);
    assert_eq!(lanes(&rig), pads);
    assert_eq!(count(&rig, kick), 4);
}

#[test]
fn holding_shift_lights_the_patterns_with_notes_and_the_playing_one() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 2, 0, &[entered(0, synth, 60)]);
    put(&mut rig, 8, 3, &[entered(0, synth, 60)]);

    rig.press(100, Button::Shift);
    rig.step(110);
    assert_eq!(rig.lit(), [pad(0), step(0), step(2), step(8), track(0)]);

    rig.press(200, Button::Menu);
    rig.step(210);
    assert_eq!(
        rig.lit(),
        [
            pad(0),
            step(0),
            step(1),
            step(2),
            step(3),
            step(4),
            step(5),
            step(6),
            step(7),
            step(8),
            step(9),
            track(0)
        ]
    );

    rig.let_go(300, Button::Menu);
    rig.let_go(310, Button::Shift);
    rig.step(320);
    assert_eq!(rig.lit(), [pad(0), track(0)]);
}

#[test]
fn playing_a_switch_waits_for_the_end_of_the_pattern() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(4, synth, 60)]);
    rig.control.project.patterns[1].bars = 4;
    let trees = rig.control.project.patterns[1].tracks;
    // STEP, whose header the test reads.
    rig.menu(150_000, 0);

    shift_step(&mut rig, 200_000, 1);

    assert_eq!(rig.sent(), [message(6, 200_000, waiting(30_720, 4))]);
    assert_eq!(versions(&mut rig), four(2, 200_000 + 1_024, trees, true));
    assert_eq!(
        (rig.control.project.pattern, rig.control.queued),
        (0, Some(1))
    );
    assert!(shows_header(
        &rig.control,
        ["P1→2", "3/4 ▶3", "120.0"],
        None
    ));
    // The beat from 192,100 is lit up to 204,100.
    rig.press(201_000, Button::Shift);
    rig.step(201_010);
    assert!(rig.lit().contains(&step(1)));
    rig.step(210_000);
    assert!(!rig.lit().contains(&step(1)));
    rig.let_go(210_010, Button::Shift);

    rig.step(384_100);

    assert_eq!(
        (
            rig.control.project.pattern,
            rig.control.playing,
            rig.control.queued
        ),
        (1, 1, None)
    );
    assert_eq!(versions(&mut rig), four(7, 384_100 + 1_024, trees, false));
    assert!(shows_header(&rig.control, ["P2", "1/4 ▶1", "120.0"], None));
}

#[test]
fn a_switch_inside_the_lead_waits_for_the_next_end() {
    // The moment 1,024 later plus a chunk of 32 is past the end at 384,100, or still before it.
    for (sample, tick) in [(384_100 - 1_000, 61_440), (384_100 - 1_100, 30_720)] {
        let queue = Queue::new();
        let mut rig = playing_4_bars(&queue);

        shift_step(&mut rig, sample, 1);

        assert_eq!(rig.sent(), [message(6, sample, waiting(tick, 4))]);
    }
}

#[test]
fn the_playing_patterns_step_drops_the_wait_and_another_replaces_it() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 2, 0, &[entered(4, synth, 60)]);
    rig.control.project.patterns[2].bars = 4;
    rig.menu(150_000, 0);
    shift_step(&mut rig, 200_000, 1);
    rig.sent();
    versions(&mut rig);

    shift_step(&mut rig, 210_000, 2);
    assert_eq!(rig.sent(), [message(11, 210_000, waiting(30_720, 4))]);
    let trees = rig.control.project.patterns[2].tracks;
    assert_eq!(versions(&mut rig), four(7, 210_000 + 1_024, trees, true));
    assert_eq!(rig.control.queued, Some(2));

    shift_step(&mut rig, 220_000, 0);
    assert_eq!(
        rig.sent(),
        [message(16, 220_000, MessageKind::Queue { meter: None })]
    );
    assert_eq!(
        versions(&mut rig),
        four(12, 220_000 + 1_024, [Tree(None); 4], true)
    );
    assert_eq!(rig.control.queued, None);
    assert!(shows_header(&rig.control, ["P1", "3/4 ▶3", "120.0"], None));

    shift_step(&mut rig, 230_000, 1);
    assert_eq!(rig.sent().len(), 1);
    assert_eq!(versions(&mut rig).len(), 4);
    shift_step(&mut rig, 240_000, 1);
    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn stop_makes_the_waiting_pattern_current() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    rig.control.project.patterns[1].bars = 4;
    let trees = rig.control.project.patterns[1].tracks;
    rig.menu(150_000, 0);
    shift_step(&mut rig, 160_000, 1);
    rig.sent();
    versions(&mut rig);

    rig.tap(200_000, Button::Stop);
    rig.step(200_010);

    assert_eq!(rig.sent(), [message(7, 200_000, MessageKind::Stop)]);
    assert_eq!(versions(&mut rig), four(8, 200_000 + 1_024, trees, false));
    assert_eq!(
        (
            rig.control.project.pattern,
            rig.control.playing,
            rig.control.queued
        ),
        (1, 1, None)
    );

    rig.tap(300_000, Button::Play);
    rig.step(300_010);
    assert_eq!(
        rig.sent(),
        [message(
            12,
            300_000,
            MessageKind::Play {
                run: Run {
                    anchor: 300_000,
                    tick: 0,
                    tempo: 12_000
                },
                count_in: false,
                times: 1
            }
        )]
    );
    assert_eq!(rig.control.player.tree(0), trees[0]);
    assert!(
        rig.control
            .player
            .sounding()
            .any(|note| note.sound == synth)
    );
    assert!(shows_header(&rig.control, ["P2", "1/4 ▶1", "120.0"], None));
}

#[test]
fn a_jump_or_a_length_change_moves_the_switch() {
    // SHIFT + PLAY in bar 2, which plays from 96,100: the new run reaches tick 30,720 288,000
    // samples after the press.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    shift_step(&mut rig, 120_000, 1);
    rig.sent();
    rig.press(150_000, Button::Shift);
    rig.tap(150_000, Button::Play);
    rig.let_go(150_002, Button::Shift);
    rig.step(150_010);
    assert_eq!(
        rig.sent(),
        [
            message(
                7,
                150_000,
                MessageKind::Play {
                    run: Run {
                        anchor: 150_000,
                        tick: 7_680,
                        tempo: 12_000
                    },
                    count_in: false,
                    times: 1
                }
            ),
            message(8, 150_000, waiting(30_720, 4))
        ]
    );
    assert_eq!(rig.control.player.sample_at(30_720), 150_000 + 288_000);

    // LENGTH chosen in bar 2 takes hold at bar 3, from tick 15,360: 8 bars play on to 61,440,
    // and 1 bar starts bar 1 again there.
    for (moves, bar, bars, end) in [
        (&[Button::Down][..], 2, 8, 61_440),
        (&[Button::Up, Button::Up], 0, 1, 15_360),
    ] {
        let queue = Queue::new();
        let mut rig = playing_4_bars(&queue);
        shift_step(&mut rig, 120_000, 1);
        rig.sent();

        choose(&mut rig, 150_000, 0, moves);
        rig.step(150_010);

        assert_eq!(
            rig.sent(),
            [
                message(7, 150_000, meter(15_360, bar, bars, FOUR_FOUR)),
                message(8, 150_000, waiting(end, 4))
            ]
        );
    }
}

#[test]
fn a_switch_in_the_count_in_waits_for_the_first_beat() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    // REC armed and COUNT-IN at 1 bar: the pattern starts at 96,000.
    rig.press(0, Button::Rec);
    rig.press(0, Button::Play);
    rig.let_go(1, Button::Rec);
    rig.let_go(1, Button::Play);

    shift_step(&mut rig, 10_000, 1);

    assert_eq!(
        rig.sent(),
        [
            message(
                0,
                0,
                MessageKind::Play {
                    run: Run {
                        anchor: 0,
                        tick: 0,
                        tempo: 12_000
                    },
                    count_in: true,
                    times: 1
                }
            ),
            message(5, 10_000, waiting(7_680, 1))
        ]
    );
    rig.hit(100_000, 0, 100);
    rig.release(101_000, 0);
    rig.step(101_010);
    assert_eq!((rig.control.project.pattern, rig.control.playing), (1, 1));
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[1].tracks[0]).len(),
        1
    );
    assert_eq!(rig.control.project.patterns[0].tracks[0], Tree(None));
}

#[test]
fn following_moves_to_the_new_pattern_and_otherwise_keeps_the_bar() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.menu(10_000, 0);
    shift_step(&mut rig, 200_000, 1);
    rig.step(384_200);
    assert!(shows_header(&rig.control, ["P2", "1/4 ▶1", "120.0"], None));

    // The cursor on bar 3 with SHIFT + right twice in bar 1.
    for (bars, shown) in [(4, "3/4 ▶1"), (2, "2/2 ▶1")] {
        let queue = Queue::new();
        let mut rig = playing_4_bars(&queue);
        let pattern_2 = &mut rig.control.project.patterns[1];
        (pattern_2.bars, pattern_2.changed) = (bars, true);
        rig.menu(10_000, 0);
        rig.press(20_000, Button::Shift);
        rig.tap(20_010, Button::Right);
        rig.tap(20_020, Button::Right);
        rig.let_go(20_030, Button::Shift);
        rig.step(20_040);
        assert!(!rig.control.view.following);

        shift_step(&mut rig, 200_000, 1);
        rig.step(384_200);

        assert!(shows_header(&rig.control, ["P2", shown, "120.0"], None));
    }
}

#[test]
fn a_held_step_or_the_open_menu_keeps_the_pattern_until_let_go() {
    // Pattern 1's note in bar 4, sixteenth 5.
    let note = |synth| Note {
        bar: 3,
        ..entered(4, synth, 60)
    };

    // Step 5 down in bar 4 over the takeover.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[note(synth)]);
    shift_step(&mut rig, 200_000, 1);
    rig.press(380_000, Button::Step(4));
    rig.step(384_200);
    versions(&mut rig);
    assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 1));
    rig.turn(390_000, 1, -27);
    rig.step(390_010);
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [Note {
            velocity: 100,
            ..note(synth)
        }]
    );
    assert_eq!(versions(&mut rig), []);
    rig.let_go(395_000, Button::Step(4));
    rig.step(395_010);
    assert_eq!(rig.control.project.pattern, 1);

    // The context menu opened with OK on the note's cell in bar 4.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 0, 0, &[note(synth)]);
    rig.menu(10_000, 0);
    rig.control.view.steps.place = 4 * 480;
    shift_step(&mut rig, 200_000, 1);
    rig.tap(380_000, Button::Ok);
    rig.step(380_010);
    assert!(rig.control.view.context_menu.is_some());
    rig.step(384_200);
    versions(&mut rig);
    assert_eq!((rig.control.project.pattern, rig.control.playing), (0, 1));
    picture(&rig.control);
    rig.turn(390_000, 1, -27);
    rig.step(390_010);
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [Note {
            velocity: 100,
            ..note(synth)
        }]
    );
    assert_eq!(versions(&mut rig), []);
    picture(&rig.control);
    rig.tap(395_000, Button::Cancel);
    rig.step(395_010);
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!(rig.control.project.pattern, 1);
}

#[test]
fn a_menu_whose_notes_an_erase_takes_at_the_switch_gives_way_to_the_new_pattern() {
    // Pattern 1's note in bar 4, sixteenth 5, from 312,100, erased until the switch at 384,100.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(
        &mut rig,
        0,
        0,
        &[Note {
            bar: 3,
            ..entered(4, synth, 60)
        }],
    );
    rig.menu(10_000, 0);
    rig.control.view.steps.place = 4 * 480;
    shift_step(&mut rig, 200_000, 1);
    rig.press(300_000, Button::Cancel);
    rig.hit(300_010, 0, 100);
    rig.tap(300_020, Button::Ok);
    rig.step(300_030);
    assert!(rig.control.in_cell_menu());

    rig.step(384_200);

    assert_eq!(rig.control.project.patterns[0].tracks[0], Tree(None));
    assert_eq!(rig.control.view.context_menu, None);
    assert_eq!((rig.control.project.pattern, rig.control.playing), (1, 1));
    picture(&rig.control);
}

#[test]
fn the_view_follows_a_switch_under_a_row_menu() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    shift_step(&mut rig, 200_000, 1);
    on_patterns(&mut rig, 300_000);
    rig.tap(300_100, Button::Down);
    rig.tap(300_110, Button::Ok);

    rig.step(384_200);

    assert_eq!(rig.control.view.context_menu, Some(ContextMenu::Pattern(0)));
    assert_eq!((rig.control.project.pattern, rig.control.playing), (1, 1));
}

#[test]
#[allow(unsafe_code)]
fn a_switched_away_tree_waits_for_its_replacements_report() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.synth_on(0);
    rig.tap(150_000, Button::Step(0));
    shift_step(&mut rig, 200_000, 1);
    rig.step(384_200);
    // The tap's, the four queued and the four the takeover sent again.
    let sent = versions(&mut rig);
    let republished = &sent[5..];
    assert_eq!(republished.len(), 4);

    {
        // SAFETY: the version producer and the store live only for this block, and the rig has
        // no audio part.
        let (mut versions, mut store) = unsafe { (rig.versions.producer(), rig.notes.store()) };
        rig.control
            .replace(0, 0, Tree(None), 384_300, &mut versions, &mut store);
    }
    let before = ready(&rig);
    for version in &republished[..3] {
        rig.applied(version.number, 385_200);
    }
    assert_eq!(ready(&rig), before);
    rig.applied(republished[3].number, 385_200);

    assert_eq!(ready(&rig), before + 1);
}

#[test]
fn an_erase_goes_on_across_a_switch() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let hat = rig.synth_on(0);
    let hats: Vec<Note> = (0..4)
        .flat_map(|bar| {
            (0..16).map(move |sixteenth| Note {
                bar,
                ..entered(sixteenth, hat, 60)
            })
        })
        .collect();
    put(&mut rig, 0, 0, &hats);
    put(&mut rig, 1, 0, &hats);
    rig.control.project.patterns[1].bars = 4;
    let before = [0, 1].map(|pattern| rig.control.project.patterns[pattern].tracks[0]);
    shift_step(&mut rig, 200_000, 1);

    // Hit in bar 4, from 288,100: its first tick due is 23,993, at place 953 of the bar. Let go in
    // pattern 2's bar 1, from 384,100: the erase ends at 401,024, at place 1,354.
    rig.press(300_000, Button::Cancel);
    rig.hit(300_010, 0, 100);
    rig.release(400_000, 0);
    rig.let_go(400_010, Button::Cancel);
    rig.step(400_020);

    let without = |gone: &[(u16, u16)]| {
        hats.iter()
            .copied()
            .filter(|note| !gone.contains(&(note.bar, note.place / 480)))
            .collect::<Vec<_>>()
    };
    let tracks =
        |rig: &Rig<'_>| [0, 1].map(|pattern| rig.control.project.patterns[pattern].tracks[0]);
    let [pattern_1, pattern_2] = tracks(&rig);
    assert_eq!(
        notes_in(&rig, pattern_1),
        without(&(2..16).map(|step| (3, step)).collect::<Vec<_>>())
    );
    assert_eq!(
        notes_in(&rig, pattern_2),
        without(&[(0, 0), (0, 1), (0, 2)])
    );

    shift_cancel(&mut rig, 500_000);
    assert_eq!(tracks(&rig), before);
}

#[test]
fn edits_to_the_waiting_pattern_go_out_as_queued_versions() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let syn_1 = rig.synth_on(0);
    let syn_2 = rig.control.project.pool.new_synth().unwrap();
    put(
        &mut rig,
        1,
        0,
        &[entered(0, syn_1, 60), entered(4, syn_2, 60)],
    );
    put(&mut rig, 1, 2, &[entered(8, syn_1, 60)]);
    put(&mut rig, 2, 0, &[entered(0, syn_1, 60)]);
    rig.control.project.patterns[1].bars = 4;
    shift_step(&mut rig, 150_000, 1);
    rig.sent();
    versions(&mut rig);

    // POOL opens on Syn 1, the selected sound, and OK deletes it at 200,030.
    rig.menu(200_000, 5);
    rig.tap(200_010, Button::Ok);
    rig.tap(200_020, Button::Ok);
    rig.tap(200_030, Button::Ok);
    rig.step(200_040);

    let trees = rig.control.project.patterns[1].tracks;
    assert_eq!(notes_in(&rig, trees[0]), [entered(4, syn_2, 60)]);
    let queued = |number, track: u8| Version {
        number,
        moment: 200_030 + 1_024,
        track,
        tree: trees[usize::from(track)],
        queued: true,
    };
    assert_eq!(versions(&mut rig), [queued(7, 0), queued(8, 2)]);
    assert_eq!(rig.control.project.patterns[2].tracks[0], Tree(None));
}

#[test]
fn an_undo_of_the_waiting_patterns_length_sends_its_switch_again() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // Pattern 1 keeps its 1 bar, and pattern 2 becomes 2 bars long while current.
    rig.control.project.patterns[0].changed = true;
    on_bars(&mut rig, 0);
    shift_step(&mut rig, 20, 1);
    choose(&mut rig, 60, 0, &[Button::Down]);
    shift_step(&mut rig, 100, 0);
    rig.tap(200, Button::Play);
    shift_step(&mut rig, 1_000, 1);
    rig.sent();

    shift_cancel(&mut rig, 2_000);

    assert_eq!(rig.control.project.patterns[1].bars, 1);
    assert_eq!(rig.sent(), [message(17, 2_000, waiting(7_680, 1))]);
}

/// `playing_4_bars` with pattern 2 waiting from SHIFT + step 2 at 200,000, its messages and
/// versions taken. The switch at 384,100 is set from 383,045 on: 383,044 plus the lead of 1,024
/// and a chunk of 32 reaches it.
pub(super) fn waiting_at_200_000(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = playing_4_bars(queue);
    shift_step(&mut rig, 200_000, 1);
    rig.sent();
    versions(&mut rig);
    rig
}

#[test]
fn a_set_switch_ignores_shift_and_a_step() {
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    rig.press(383_100, Button::Shift);
    rig.tap(383_100, Button::Step(0));
    rig.tap(383_110, Button::Step(2));
    rig.let_go(383_120, Button::Shift);
    rig.step(383_130);

    assert_eq!(rig.sent(), []);
    assert_eq!(versions(&mut rig), []);
    rig.step(384_200);
    assert_eq!(
        (
            rig.control.project.pattern,
            rig.control.playing,
            rig.control.queued
        ),
        (1, 1, None)
    );

    // At 383,000, before the switch is set, step 1 drops the wait.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);
    shift_step(&mut rig, 383_000, 0);
    assert_eq!(
        rig.sent(),
        [message(11, 383_000, MessageKind::Queue { meter: None })]
    );
}

#[test]
fn a_set_switch_ignores_a_jump() {
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    rig.press(383_100, Button::Shift);
    rig.tap(383_100, Button::Play);
    rig.let_go(383_102, Button::Shift);
    rig.step(384_099);

    assert_eq!(rig.sent(), []);
    assert_eq!(rig.control.queued, Some(1));
    rig.step(384_100);
    assert_eq!((rig.control.playing, rig.control.queued), (1, None));
}

#[test]
fn a_length_or_signature_change_waits_for_a_set_switch() {
    // 8 bars, the row below 4 bars.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    choose(&mut rig, 383_100, 0, &[Button::Down]);
    rig.step(383_110);

    assert_eq!(rig.control.project.patterns[0].bars, 8);
    assert_eq!(rig.sent(), []);
    rig.step(384_200);
    assert_eq!(rig.control.playing, 1);
    assert_eq!(rig.sent(), []);

    // 3/4, the row above 4/4. Pattern 2 starts in the switch's 4/4 and takes 3/4 at the first bar
    // line a lead after the takeover: bar 2, at tick 38,400.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    choose(&mut rig, 383_100, 1, &[Button::Up]);
    rig.step(383_110);

    assert_eq!(rig.control.project.signature, THREE_FOUR);
    assert_eq!(rig.sent(), []);
    rig.step(384_200);
    assert_eq!(rig.control.playing, 1);
    assert_eq!(
        rig.sent(),
        [message(11, 384_200, meter(38_400, 1, 4, THREE_FOUR))]
    );
}

#[test]
#[allow(unsafe_code)]
fn an_edit_near_a_set_switch_sends_no_version() {
    /// Pattern 1 with Syn 1's note in bar 2, published, and pattern 2 waiting, every version
    /// reported.
    fn noted(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, SoundNumber) {
        let mut rig = playing_4_bars(queue);
        let synth = rig.synth_on(0);
        rig.tap(150_000, Button::Step(0));
        shift_step(&mut rig, 200_000, 1);
        rig.sent();
        for version in versions(&mut rig) {
            rig.applied(version.number, 202_000);
        }
        (rig, synth)
    }

    // A tap in bar 4 of pattern 1, the playing pattern.
    let queue = Queue::new();
    let (mut rig, synth) = noted(&queue);
    let played = rig.control.player.tree(0);

    rig.tap(383_100, Button::Step(4));
    rig.step(383_110);

    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        [
            Note {
                bar: 1,
                ..entered(0, synth, 60)
            },
            Note {
                bar: 3,
                ..entered(4, synth, 60)
            }
        ]
    );
    assert_eq!(versions(&mut rig), []);
    assert_eq!(rig.control.player.tree(0), played);
    rig.step(384_200);
    let trees = rig.control.project.patterns[1].tracks;
    assert_eq!(versions(&mut rig), four(8, 384_200 + 1_024, trees, false));

    // The tree the music plays, which the project lets go of, waits for the takeover's version.
    let queue = Queue::new();
    let (mut rig, _) = noted(&queue);
    {
        // SAFETY: the version producer and the store live only for this block, and the rig has
        // no audio part.
        let (mut versions, mut store) = unsafe { (rig.versions.producer(), rig.notes.store()) };
        rig.control
            .replace(0, 0, Tree(None), 383_100, &mut versions, &mut store);
    }
    assert_eq!(versions(&mut rig), []);
    let before = ready(&rig);
    rig.step(384_200);
    let republished = versions(&mut rig);
    assert_eq!(ready(&rig), before);
    rig.applied(republished[0].number, 385_300);
    assert_eq!(ready(&rig), before + 1);

    // POOL's DELETE of Syn 1, whose note pattern 2 has.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    rig.control.project.patterns[1].bars = 4;
    shift_step(&mut rig, 200_000, 1);
    versions(&mut rig);
    let queued = rig.control.player.queued_tree(0);

    rig.menu(383_000, 5);
    rig.tap(383_010, Button::Ok);
    rig.tap(383_020, Button::Ok);
    rig.tap(383_100, Button::Ok);
    rig.step(383_110);

    assert_eq!(rig.control.project.patterns[1].tracks[0], Tree(None));
    assert_eq!(versions(&mut rig), []);
    assert_eq!(rig.control.player.queued_tree(0), queued);
    rig.step(384_200);
    assert_eq!(
        versions(&mut rig),
        four(8, 384_200 + 1_024, [Tree(None); 4], false)
    );
}

#[test]
fn a_removal_waiting_past_a_set_switch_sends_no_version() {
    // Tails past 3/4's bar end in bars 1 and 2, sixteenth 13.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.synth_on(0);
    rig.tap(50_000, Button::Step(12));
    rig.tap(150_000, Button::Step(12));
    shift_step(&mut rig, 200_000, 1);
    rig.sent();
    for version in versions(&mut rig) {
        rig.applied(version.number, 202_000);
    }
    // Nothing waits and one block fewer than `RESERVE` is ready, so the question asks "Can't
    // undo." and the removal publishes bar 1's and waits for that version's report.
    fill_until(&rig, RESERVE - 1);
    choose(&mut rig, 300_000, 1, &[Button::Up]);
    rig.tap(300_100, Button::Ok);
    rig.step(300_200);
    rig.sent();
    let bar_1 = versions(&mut rig);
    assert_eq!(bar_1.len(), 1);
    rig.applied(bar_1[0].number, 301_200);

    // The removal goes on with the change's sample, in a step whose `until` is past the switch.
    rig.step(385_000);

    let trees = rig.control.project.patterns[1].tracks;
    assert_eq!(
        versions(&mut rig),
        four(bar_1[0].number + 1, 385_000 + 1_024, trees, false)
    );
    assert_eq!(
        notes_in(&rig, rig.control.project.patterns[0].tracks[0]),
        []
    );
}

#[test]
fn an_undo_of_the_waiting_patterns_length_waits_for_a_set_switch() {
    // As `an_undo_of_the_waiting_patterns_length_sends_its_switch_again`, with the undo inside the
    // lead: the switch at 96,200 is set from 95,145 on.
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.control.project.patterns[0].changed = true;
    on_bars(&mut rig, 0);
    shift_step(&mut rig, 20, 1);
    choose(&mut rig, 60, 0, &[Button::Down]);
    shift_step(&mut rig, 100, 0);
    rig.tap(200, Button::Play);
    shift_step(&mut rig, 1_000, 1);
    rig.sent();

    shift_cancel(&mut rig, 95_200);

    assert_eq!(rig.control.project.patterns[1].bars, 1);
    assert_eq!(rig.sent(), []);
    // The switch brought 2 bars: pattern 2 takes its 1 bar from the bar line after the lead.
    rig.step(96_300);
    assert_eq!(rig.control.playing, 1);
    assert_eq!(
        rig.sent(),
        [message(21, 96_300, meter(15_360, 0, 1, FOUR_FOUR))]
    );
}

/// `waiting_at_200_000` on T4 with a synth on pad 1 and REC on from 250,000.
fn recording_into_the_switch(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = waiting_at_200_000(queue);
    rig.control.project.track = 3;
    rig.synth_on(0);
    rig.tap(250_000, Button::Rec);
    rig
}

/// The notes on T4 of pattern `pattern`, from 0.
fn on_t4(rig: &Rig<'_>, pattern: usize) -> Vec<Note> {
    notes_in(rig, rig.control.project.patterns[pattern].tracks[3])
}

#[test]
fn a_hit_just_early_for_the_switch_lands_on_the_new_patterns_first_step() {
    // Answer 2: recording, pattern 2 waits at tick 30,720 (sample 384,100): a hit at 383,000
    // (tick 30,632, snapped to 30,720) goes into pattern 2 at bar 1, place 0, not pattern 1.
    let queue = Queue::new();
    let mut rig = recording_into_the_switch(&queue);

    rig.hit(383_000, 0, 100);
    rig.release(386_000, 0);
    rig.step(386_128);

    let [note] = on_t4(&rig, 1)[..] else {
        panic!("one note in pattern 2");
    };
    assert_eq!((note.bar, note.place), (0, 0));
    assert_eq!(on_t4(&rig, 0), []);
}

#[test]
fn a_hit_heard_before_the_switch_goes_into_the_pattern_that_played() {
    // S11: output delay 1,200, quantize off, a hit at 384,700 handled after the takeover: its tick
    // 30,672 lies before the switch, so it goes into pattern 1, bar 4, place 7,632.
    let queue = Queue::new();
    let mut rig = recording_into_the_switch(&queue);
    rig.control.project.quantize = false;
    rig.queue(250_010, Input::OutputDelay { samples: 1_200 });

    rig.hit(384_700, 0, 100);
    rig.release(386_000, 0);
    rig.step(386_128);

    let [note] = on_t4(&rig, 0)[..] else {
        panic!("one note in pattern 1");
    };
    assert_eq!((note.bar, note.place), (3, 7_632));
    assert_eq!(on_t4(&rig, 1), []);
}

#[test]
fn recording_carries_on_into_the_new_pattern() {
    // A hit in pattern 2's bar 1 after the takeover goes into pattern 2.
    let queue = Queue::new();
    let mut rig = recording_into_the_switch(&queue);

    // Tick 31,992, snapped to 32,160 from the switch's 30,720.
    rig.hit(400_000, 0, 100);
    rig.release(401_000, 0);
    rig.step(401_128);

    let [note] = on_t4(&rig, 1)[..] else {
        panic!("one note in pattern 2");
    };
    assert_eq!((note.bar, note.place), (0, 1_440));
    assert_eq!(on_t4(&rig, 0), []);
}

#[test]
fn a_note_held_across_a_switch_stays_in_the_pattern_it_was_pressed_in() {
    // S10: pressed in pattern 1's bar 4, released in pattern 2's bar 1: in pattern 1, as long as
    // held.
    let queue = Queue::new();
    let mut rig = recording_into_the_switch(&queue);

    // Ticks 30,392, snapped to 30,240, and 31,192.
    rig.hit(380_000, 0, 100);
    rig.release(390_000, 0);
    rig.step(390_128);

    let [note] = on_t4(&rig, 0)[..] else {
        panic!("one note in pattern 1");
    };
    assert_eq!((note.bar, note.place, note.length), (3, 7_200, 800));
    assert_eq!(on_t4(&rig, 1), []);
}

#[test]
fn a_jump_forgets_the_pattern_that_ended() {
    // SHIFT + PLAY in pattern 2's bar 1 runs from tick 0 again, before the switch's 30,720.
    let queue = Queue::new();
    let mut rig = recording_into_the_switch(&queue);
    rig.press(390_000, Button::Shift);
    rig.tap(390_000, Button::Play);
    rig.let_go(390_002, Button::Shift);

    // Tick 800, snapped to 960.
    rig.hit(400_000, 0, 100);
    rig.release(401_000, 0);
    rig.step(401_128);

    let [note] = on_t4(&rig, 1)[..] else {
        panic!("one note in pattern 2");
    };
    assert_eq!((note.bar, note.place), (0, 960));
    assert_eq!(on_t4(&rig, 0), []);
}

/// TEMPO held and encoder 1 turned 20 clicks up at `sample`, to 140 BPM.
fn to_140_bpm(rig: &mut Rig<'_>, sample: u64) {
    rig.press(sample, Button::Tempo);
    rig.turn(sample, 0, 20);
    rig.step(sample + 10);
}

#[test]
fn a_tempo_rise_that_would_pull_the_switch_ahead_of_a_tap_waits_for_it() {
    // At 140 BPM from 383,050's next tick, 30,637 at 383,062, the switch's tick 30,720 would come
    // at 383,951, before the version of a tap of step 5 on pattern 1, let go at 383,041, lands: the
    // new tempo takes hold at the switch, at 384,100.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);
    rig.synth_on(0);
    rig.tap(383_040, Button::Step(4));
    rig.step(383_042);
    let [tap] = versions(&mut rig)[..] else {
        panic!("one version");
    };
    assert_eq!((tap.moment, tap.queued), (384_065, false));

    to_140_bpm(&mut rig, 383_050);

    assert_eq!(
        rig.sent(),
        [message(8, 383_050, tempo(384_100, 30_720, 14_000))]
    );
    assert_eq!(rig.control.player.sample_at(30_720), 384_100);
}

#[test]
fn a_tempo_rise_that_would_pull_the_switch_ahead_of_a_queued_version_waits_for_it() {
    // As `a_tempo_rise_that_would_pull_the_switch_ahead_of_a_tap_waits_for_it`, with POOL's DELETE
    // at 383,040 of Syn 1, whose note pattern 2 has: its queued version lands at 384,064, so the
    // audio part never plays the waiting tree it replaces, which comes free at its report.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let synth = rig.synth_on(0);
    put(&mut rig, 1, 0, &[entered(0, synth, 60)]);
    rig.control.project.patterns[1].bars = 4;
    shift_step(&mut rig, 200_000, 1);
    versions(&mut rig);
    rig.menu(382_000, 5);
    rig.tap(382_010, Button::Ok);
    rig.tap(382_020, Button::Ok);
    rig.tap(383_040, Button::Ok);
    rig.step(383_042);
    rig.sent();
    let [deleted] = versions(&mut rig)[..] else {
        panic!("one version");
    };
    assert_eq!((deleted.moment, deleted.queued), (384_064, true));
    let before = ready(&rig);

    to_140_bpm(&mut rig, 383_050);

    assert_eq!(
        rig.sent(),
        [message(9, 383_050, tempo(384_100, 30_720, 14_000))]
    );
    assert_eq!(rig.control.player.sample_at(30_720), 384_100);
    rig.step(384_200);
    assert_eq!(ready(&rig), before);
    rig.applied(deleted.number, 384_064);
    assert_eq!(ready(&rig), before + 1);
}

#[test]
fn a_tempo_drop_while_the_switch_is_set_waits_for_it() {
    // At 383,050 the switch at 384,100 is set: at 60 BPM it would come after 385,000, out of the
    // window, but the audio part may have taken it already, so the new tempo waits for the switch.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    rig.press(383_050, Button::Tempo);
    rig.turn(383_050, 0, -60);
    rig.step(383_060);

    assert_eq!(
        rig.sent(),
        [message(7, 383_050, tempo(384_100, 30_720, 6_000))]
    );
}

#[test]
fn a_tempo_change_far_from_the_switch_takes_hold_at_once() {
    // From 250,000's next tick, 19,993 at 250,012.
    let queue = Queue::new();
    let mut rig = waiting_at_200_000(&queue);

    to_140_bpm(&mut rig, 250_000);

    assert_eq!(
        rig.sent(),
        [message(7, 250_000, tempo(250_012, 19_993, 14_000))]
    );
}

/// `playing_4_bars` on STEP with Syn 1 on pad 1, its note in bar 4, step 1 of patterns 1 and 2,
/// both 4 bars long, and pattern 2 waiting.
fn noted_in_bar_4(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, Note) {
    let mut rig = playing_4_bars(queue);
    let note = Note {
        bar: 3,
        ..entered(0, rig.synth_on(0), 60)
    };
    put(&mut rig, 0, 0, &[note]);
    put(&mut rig, 1, 0, &[note]);
    rig.control.project.patterns[1].bars = 4;
    rig.menu(150_000, 0);
    shift_step(&mut rig, 200_000, 1);
    (rig, note)
}

#[test]
fn a_cancel_tap_across_a_switch_removes_from_the_pattern_it_went_down_in() {
    // Down in pattern 1's bar 4 and up after the takeover at 384,100.
    let queue = Queue::new();
    let (mut rig, note) = noted_in_bar_4(&queue);
    rig.press(384_000, Button::Cancel);
    rig.step(384_200);
    assert_eq!(rig.control.project.pattern, 1);
    versions(&mut rig);

    rig.let_go(384_300, Button::Cancel);
    rig.step(384_310);

    let tracks = rig
        .control
        .project
        .patterns
        .map(|pattern| pattern.tracks[0]);
    assert_eq!(notes_in(&rig, tracks[0]), []);
    assert_eq!(notes_in(&rig, tracks[1]), [note]);
    assert_eq!(versions(&mut rig), []);
    assert_eq!(on_tracks(&rig, note.sound), [1, 0, 0, 0]);
}

#[test]
fn a_copy_tap_across_a_switch_copies_from_the_pattern_it_went_down_in() {
    let queue = Queue::new();
    let (mut rig, _) = noted_in_bar_4(&queue);
    rig.press(384_000, Button::Copy);
    rig.step(384_200);
    assert_eq!(rig.control.project.pattern, 1);

    rig.let_go(384_300, Button::Copy);
    rig.step(384_310);

    assert_eq!(
        clip_notes(&rig).map(|clip| (clip.tree, clip.what)),
        Some((rig.control.project.patterns[0].tracks[0], Clipped::Bar(3)))
    );
}

#[test]
fn undo_and_redo_leave_the_length_a_fresh_pattern_took_at_a_switch() {
    // A tap on pattern 1 at 150,000 begins the action, which keeps pattern 2's 1 bar; SHIFT + step
    // 2 then gives pattern 2 pattern 1's 4 bars, and it plays from 384,100.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.synth_on(0);
    rig.tap(150_000, Button::Step(0));
    shift_step(&mut rig, 200_000, 1);
    rig.step(384_200);
    rig.sent();

    for (sample, said) in [(400_000, "Undo"), (410_000, "Redo")] {
        shift_cancel(&mut rig, sample);
        assert_eq!(rig.control.project.patterns[1].bars, 4, "{said}");
        assert_eq!(rig.sent(), [], "{said}");
    }

    // An undo before the switch keeps pattern 2's 1 bar for the redo.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.synth_on(0);
    rig.tap(150_000, Button::Step(0));
    shift_cancel(&mut rig, 160_000);
    shift_step(&mut rig, 200_000, 1);
    rig.step(384_200);
    rig.sent();

    shift_cancel(&mut rig, 400_000);

    assert_eq!(rig.control.project.patterns[1].bars, 4);
    assert_eq!(rig.sent(), []);
}
