//! A sound's random amounts as the control part's own sequencer plays them (Groove
//! "Randomization"). At 120 BPM in 4/4 a bar is 96,000 samples.

use super::opening::{holding, saved, settings_at};
use super::*;
use crate::param::{RANDOM_PITCH, RANDOM_TIMING};

/// A new project with Syn 1's note in step 1 of a pattern of 1 bar and its Pitch at 12.
fn straying(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let sound = rig.control.project.pool.get_mut(syn_1).unwrap();
    sound.set(RANDOM_PITCH.id, 12);
    rig.tap(10, Button::Step(0));
    rig.step(20);
    rig
}

/// Plays 20 passes from sample 1,000: the note's pitch at each one's start is of A minor, and more
/// than one shows up.
fn strays_in_a_minor(rig: &mut Rig<'_>) {
    rig.tap(1_000, Button::Play);
    let pitches: Vec<u8> = (0..20)
        .flat_map(|pass| {
            rig.step(1_010 + pass * 96_000);
            rig.control
                .player
                .sounding()
                .map(|note| note.pitch)
                .collect::<Vec<_>>()
        })
        .collect();

    assert_eq!(pitches.len(), 20);
    assert!(
        pitches
            .iter()
            .all(|pitch| [9, 11, 0, 2, 4, 5, 7].contains(&(pitch % 12))),
        "{pitches:?}"
    );
    assert!(pitches.iter().any(|&pitch| pitch != pitches[0]));
}

#[test]
fn the_player_strays_pitches_in_the_projects_scale() {
    let queue = Queue::new();
    let mut rig = straying(&queue);
    rig.press(100, Button::PadsKeys);
    rig.turn(110, 0, 9);
    rig.turn(120, 1, 2);
    rig.let_go(130, Button::PadsKeys);
    rig.step(140);
    let project = &rig.control.project;
    assert_eq!((project.key, project.scale), (9, 2));

    strays_in_a_minor(&mut rig);
}

#[test]
fn the_player_strays_pitches_in_an_opened_projects_scale() {
    let source_queue = Queue::new();
    let mut source = straying(&source_queue);
    source.control.project.key = 9;
    source.control.project.scale = 2;
    let mut files = saved(&source, 3);
    files.push(settings_at("settings", 3, 4));
    let queue = Queue::new();
    let mut rig = holding(&queue, &files);
    rig.open();

    strays_in_a_minor(&mut rig);
}

#[test]
fn a_pad_lights_when_its_strayed_note_sounds() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = rig.synth_on(0);
    let sound = rig.control.project.pool.get_mut(syn_1).unwrap();
    sound.set(RANDOM_TIMING.id, 50);
    rig.tap(10, Button::Step(4));
    // A selected pad is lit anyway.
    rig.hit(20, 1, 100);
    rig.release(30, 1);
    rig.tap(1_000, Button::Play);

    // Whether pad 1 is lit 200 samples before step 5's place in each pass and 100 after it.
    let lit: Vec<[bool; 2]> = (0..20)
        .map(|pass| {
            let place = 1_000 + pass * 96_000 + 24_000;
            [place - 200, place + 100].map(|sample| {
                rig.step(sample);
                rig.lit().contains(&Lights::PAD)
            })
        })
        .collect();

    assert!(lit.iter().any(|&[before, _]| before), "{lit:?}");
    assert!(lit.iter().any(|&[_, after]| !after), "{lit:?}");
}
