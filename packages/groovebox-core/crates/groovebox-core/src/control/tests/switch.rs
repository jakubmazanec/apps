//! SHIFT + step switches patterns, and the step buttons show them while SHIFT is held. At 120 BPM
//! in 4/4 a bar is 96,000 samples.

use super::pattern::{count, entered, put, versions};
use super::record::shows_header;
use super::step_view::on_tracks;
use super::timing::{choose, meter, on_bars};
use super::*;
use crate::control::lanes::Lane;
use crate::project::FOUR_FOUR;

/// SHIFT held over a tap of step `step` (from 0) at `sample`, stepped past.
pub(super) fn shift_step(rig: &mut Rig<'_>, sample: u64, step: u8) {
    rig.press(sample, Button::Shift);
    rig.tap(sample, Button::Step(step));
    rig.let_go(sample + 2, Button::Shift);
    rig.step(sample + 3);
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
    assert_eq!(
        versions(&mut rig),
        (0..4)
            .map(|track| Version {
                number: 1 + u32::from(track),
                moment: 100 + 1_024,
                track,
                tree: trees[usize::from(track)],
                queued: false,
            })
            .collect::<Vec<_>>()
    );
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
