//! The PATTERN screen's Patterns page: NEW, SWITCH, COPY, PASTE, CLEAR and DELETE of whole
//! patterns. At 120 BPM in 4/4 a bar is 96,000 samples.

use super::pattern::{entered, put};
use super::record::shows_header;
use super::switch::shift_step;
use super::*;

#[test]
fn each_pattern_counts_its_notes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let kick = rig.synth_on(0);
    rig.control.project.track = 1;
    rig.synth_on(0);
    rig.control.project.track = 0;
    for (sample, step) in [(100, 0), (110, 1), (120, 2)] {
        rig.tap(sample, Button::Step(step));
    }
    rig.tap(130, Button::T2);
    rig.tap(140, Button::Step(0));
    rig.tap(150, Button::Step(1));
    rig.step(160);
    assert_eq!(rig.control.project.patterns[0].notes, 5);

    rig.tap(170, Button::T1);
    rig.tap(180, Button::Step(2));
    rig.step(190);
    assert_eq!(rig.control.project.patterns[0].notes, 4);

    shift_step(&mut rig, 200, 1);
    rig.tap(210, Button::Step(0));
    rig.step(220);
    assert_eq!(rig.control.project.patterns[1].notes, 1);

    // Pattern 2's tap went to T1's selected sound, Kick.
    rig.menu(300, 5);
    rig.tap(310, Button::Ok);
    rig.tap(320, Button::Ok);
    rig.tap(330, Button::Ok);
    rig.step(340);

    assert!(rig.control.project.pool.get(kick).is_none());
    assert_eq!(rig.control.project.patterns[0].notes, 2);
    assert_eq!(rig.control.project.patterns[1].notes, 0);
}

#[test]
fn shift_and_a_step_reach_the_pattern_at_that_place_in_the_list() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let synth = rig.control.project.pool.new_synth().unwrap();
    put(&mut rig, 1, 0, &[entered(4, synth, 60)]);
    rig.control.project.list.remove(1);
    rig.control.project.list.push(1);

    shift_step(&mut rig, 100, 1);

    assert_eq!(rig.control.project.pattern, 2);
    assert!(shows_header(&rig.control, ["P2", "1/1", "120.0"], None));
    rig.press(200, Button::Shift);
    rig.step(210);
    assert_eq!(rig.lit(), [pad(0), step(1), step(15), track(0)]);
}
