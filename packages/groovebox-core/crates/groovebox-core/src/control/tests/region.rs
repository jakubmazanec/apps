//! COPY held with the arrows on STEP or ROLL grows a region of beats and of lanes or pitches from
//! the cursor, and STEP and ROLL outline its cells in the cursor's place. COPY let go copies the
//! region's notes, and SHIFT + COPY pastes them on the cursor's beat. At 120 BPM in 4/4 a beat is
//! 24,000 samples and a bar 96,000.

use super::super::clipboard::{Clipped, Copying, Region, Sounds};
use super::copy::{clip_notes, delete_syn_2, holding, set_of, shift_copy, tree};
use super::holds::pads_lit;
use super::pattern::{entered, put, versions};
use super::roll::taps;
use super::step_view::on_tracks;
use super::timing::{choose, on_bars, playing_4_bars};
use super::undo::{on, shift_cancel};
use super::*;
use crate::store::note::Note;

/// A new project on T1, STEP shown, with Syn 1 to 3 on pads 1 to 3, in 2 bars of 4/4, stopped, the
/// cursor in bar 1 on step 6, beat 2, and on pad 2.
fn three_pads(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [SoundNumber; 3]) {
    let mut rig = Rig::new(queue);
    let sounds = [0, 1, 2].map(|pad| rig.synth_on(pad));
    rig.control.project.patterns[0].bars = 2;
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 5 * 480,
    };
    rig.control.project.tracks[0].select(1);
    rig.step(10);
    (rig, sounds)
}

/// The region COPY's arrows grow, none while they grow none.
fn region(rig: &Rig<'_>) -> Option<Region> {
    match rig.control.copying {
        Some(Copying::Region(region)) => Some(region),
        _ => None,
    }
}

/// A region of STEP from its start to its end beat and lane.
fn on_step(beats: (u32, u32), lanes: (u32, u32)) -> Option<Region> {
    Some(Region {
        screen: view::Screen::Step,
        beats,
        lanes,
    })
}

/// A region of ROLL from its start to its end beat and pitch.
fn on_roll(beats: (u32, u32), pitches: (u32, u32)) -> Option<Region> {
    Some(Region {
        screen: view::Screen::Roll,
        beats,
        lanes: pitches,
    })
}

/// The region that COPY, held over a tap of `button` at `sample`, grows, COPY let go after.
fn grown_by(rig: &mut Rig<'_>, sample: u64, button: Button) -> Option<Region> {
    rig.press(sample, Button::Copy);
    taps(rig, sample + 10, button, false, 1);
    let grown = region(rig);
    rig.let_go(sample + 30, Button::Copy);
    rig.step(sample + 40);
    grown
}

/// Holds COPY at `sample`, taps each of `arrows` in turn and lets go of COPY, stepped past.
pub(super) fn copy_over(rig: &mut Rig<'_>, sample: u64, arrows: &[Button]) {
    rig.press(sample, Button::Copy);
    let mut at = sample + 10;
    for &arrow in arrows {
        at = taps(rig, at, arrow, false, 1);
    }
    rig.let_go(at, Button::Copy);
    rig.step(at + 10);
}

/// Syn 1 to 3's notes at 60 on every beat of bar 1.
fn every_beat(sounds: [SoundNumber; 3]) -> Vec<Note> {
    (0..4)
        .flat_map(|beat| sounds.map(|sound| entered(beat * 4, sound, 60)))
        .collect()
}

/// The notes of T1 after bar 1.
fn after_bar_1(rig: &Rig<'_>) -> Vec<Note> {
    on(rig, 0).into_iter().filter(|note| note.bar > 0).collect()
}

/// Each sound's notes on T1 as the pool counts them and as the tree holds them.
fn counted_and_held(rig: &Rig<'_>, sounds: [SoundNumber; 3]) -> [(u32, usize); 3] {
    let held = on(rig, 0);
    sounds.map(|sound| {
        (
            on_tracks(rig, sound)[0],
            held.iter().filter(|note| note.sound == sound).count(),
        )
    })
}

/// The accent pixels of the grid's area: from x 38, the left line of 55 columns, over 16 lanes.
fn accent_in_grid(screen: &Screen) -> usize {
    (16..=240)
        .flat_map(|y| (38..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| screen.pixel(x, y) == ACCENT)
        .count()
}

#[test]
fn copy_and_the_arrows_grow_a_region_from_the_cursor() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    let cursor = |rig: &Rig<'_>| {
        (
            rig.control.view.steps,
            rig.track().selected_pad,
            rig.control.view.following,
        )
    };
    let before = cursor(&rig);

    rig.press(100, Button::Copy);
    let at = taps(&mut rig, 110, Button::Right, false, 1);
    assert_eq!(region(&rig), on_step((1, 2), (1, 1)));
    // Beat 4 is bar 2's first.
    let at = taps(&mut rig, at, Button::Right, false, 2);
    assert_eq!(region(&rig), on_step((1, 4), (1, 1)));
    let at = taps(&mut rig, at, Button::Left, false, 4);
    assert_eq!(region(&rig), on_step((1, 0), (1, 1)));
    let at = taps(&mut rig, at, Button::Up, false, 1);
    assert_eq!(region(&rig), on_step((1, 0), (1, 0)));
    let at = taps(&mut rig, at, Button::Down, false, 2);
    assert_eq!(region(&rig), on_step((1, 0), (1, 2)));
    // SHIFT changes nothing under COPY.
    taps(&mut rig, at, Button::Right, true, 1);
    assert_eq!(region(&rig), on_step((1, 1), (1, 2)));
    assert_eq!(cursor(&rig), before);
}

#[test]
fn on_roll_a_region_grows_by_pitches() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    rig.tap(20, Button::Roll);
    rig.step(30);
    assert_eq!(rig.control.view.roll.pitch, 60);

    rig.press(100, Button::Copy);
    let at = taps(&mut rig, 110, Button::Up, false, 1);
    assert_eq!(region(&rig), on_roll((1, 1), (60, 61)));
    taps(&mut rig, at, Button::Down, false, 3);
    assert_eq!(region(&rig), on_roll((1, 1), (60, 58)));
    assert_eq!(rig.control.view.roll.pitch, 60);
}

#[test]
fn a_region_stays_inside_the_pattern() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);

    // Bar 2's step 16 is in the last beat, 7.
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 15 * 480,
    };
    assert_eq!(
        grown_by(&mut rig, 100, Button::Right),
        on_step((7, 7), (1, 1))
    );
    rig.control.view.steps = StepCursor { bar: 0, place: 0 };
    assert_eq!(
        grown_by(&mut rig, 200, Button::Left),
        on_step((0, 0), (1, 1))
    );
    rig.control.project.tracks[0].select(0);
    assert_eq!(grown_by(&mut rig, 300, Button::Up), on_step((0, 0), (0, 0)));
    // Pad 12's lane is the last of 12.
    rig.control.project.tracks[0].select(11);
    assert_eq!(
        grown_by(&mut rig, 400, Button::Down),
        on_step((0, 0), (11, 11))
    );

    rig.tap(500, Button::Roll);
    rig.step(510);
    rig.control.view.roll.pitch = HIGHEST;
    assert_eq!(
        grown_by(&mut rig, 600, Button::Up),
        on_roll((0, 0), (127, 127))
    );
    rig.control.view.roll.pitch = 0;
    assert_eq!(
        grown_by(&mut rig, 700, Button::Down),
        on_roll((0, 0), (0, 0))
    );
}

#[test]
fn in_x_8_a_beat_is_an_eighth() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    rig.control.project.signature = Signature { beats: 7, unit: 8 };
    rig.control.view.steps = StepCursor { bar: 0, place: 0 };

    rig.press(100, Button::Copy);
    taps(&mut rig, 110, Button::Right, false, 7);
    // Beat 7 is bar 2's first eighth.
    assert_eq!(region(&rig), on_step((0, 7), (1, 1)));
    rig.let_go(200, Button::Copy);

    // Step 3 starts the second eighth.
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 2 * 480,
    };
    assert_eq!(
        grown_by(&mut rig, 300, Button::Right),
        on_step((1, 2), (1, 1))
    );
}

#[test]
fn the_arrows_repeat_under_copy() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    let cursor = rig.control.view.steps;

    rig.press(100, Button::Copy);
    rig.press(110, Button::Right);
    rig.step(110 + REPEAT_DELAY + 2 * REPEAT_EVERY + 1);

    // The press and 3 repeats.
    assert_eq!(region(&rig), on_step((1, 5), (1, 1)));
    assert_eq!(rig.control.view.steps, cursor);
}

#[test]
fn letting_go_of_copy_stops_a_held_arrow() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    let cursor = rig.control.view.steps;

    rig.press(100, Button::Copy);
    rig.press(110, Button::Right);
    rig.let_go(120, Button::Copy);
    rig.step(110 + REPEAT_DELAY + 2 * REPEAT_EVERY + 1);

    assert_eq!(rig.control.view.steps, cursor);
}

#[test]
fn the_first_of_the_arrows_the_pads_and_a_track_button_decides() {
    let queue = Queue::new();
    let (mut rig, [syn_1, ..]) = three_pads(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    let cursor = rig.control.view.steps;

    // An arrow first: pad 1 adds nothing and T2 is only taken.
    rig.press(100, Button::Copy);
    taps(&mut rig, 110, Button::Right, false, 1);
    let first = region(&rig);
    rig.hit(200, 0, 100);
    rig.release(210, 0);
    rig.tap(220, Button::T2);
    rig.step(230);
    assert_eq!(region(&rig), first);
    assert_eq!(rig.control.project.track, 0);
    assert_eq!(rig.control.clip, None);
    rig.let_go(240, Button::Copy);
    rig.step(250);

    // A pad first: an arrow starts no region and moves no cursor.
    rig.press(300, Button::Copy);
    rig.hit(310, 0, 100);
    rig.release(320, 0);
    taps(&mut rig, 330, Button::Right, false, 1);
    assert_eq!(region(&rig), None);
    assert_eq!(rig.control.view.steps, cursor);
    rig.let_go(340, Button::Copy);
    rig.step(350);

    // A T first.
    rig.press(400, Button::Copy);
    rig.tap(410, Button::T2);
    taps(&mut rig, 420, Button::Right, false, 1);
    assert_eq!(region(&rig), None);
    assert_eq!(rig.control.view.steps, cursor);
    rig.let_go(440, Button::Copy);
    rig.step(450);

    // On SOUND an arrow moves no cursor and decides nothing, so pad 1 still collects.
    rig.menu(500, 2);
    rig.step(510);
    let item = rig.control.cursor(view::Screen::Sound).item;
    rig.press(600, Button::Copy);
    taps(&mut rig, 610, Button::Down, false, 1);
    assert_eq!(region(&rig), None);
    assert_eq!(rig.control.cursor(view::Screen::Sound).item, item);
    rig.hit(620, 0, 100);
    rig.release(630, 0);
    rig.step(640);
    assert!(matches!(
        &rig.control.copying,
        Some(Copying::Pads(set)) if set.contains(&rig.control.project.pool, syn_1)
    ));
}

#[test]
fn no_pad_blinks_once_the_arrows_decide() {
    let queue = Queue::new();
    let (mut rig, [syn_1, ..]) = three_pads(&queue);
    put(&mut rig, 0, 0, &[entered(0, syn_1, 60)]);
    // Pad 1 selected, lit as without COPY.
    rig.control.project.tracks[0].select(0);
    rig.step(20);
    assert_eq!(pads_lit(&rig), [pad(0)]);

    rig.press(10_000, Button::Copy);
    rig.tap(10_000, Button::Right);

    // With the pads deciding, pad 1 would blink off half a beat after COPY's press.
    for sample in [10_001, 22_000] {
        rig.step(sample);
        assert_eq!(pads_lit(&rig), [pad(0)], "at {sample}");
    }
}

#[test]
fn while_following_a_region_starts_at_copys_press_and_the_view_keeps_its_end() {
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.menu(120, 0);
    rig.step(130);
    assert!(rig.control.view.following);

    // Bar 2 plays from 96,100.
    rig.press(90_000, Button::Copy);
    let at = taps(&mut rig, 100_000, Button::Right, false, 1);
    assert_eq!(region(&rig), on_step((0, 1), (0, 0)));

    // 57 columns show cells 0 to 56: beat 13 ends on cell 55 and beat 14 on cell 59, which moves
    // the view a beat.
    let at = taps(&mut rig, at, Button::Right, false, 12);
    assert_eq!(rig.control.view.step_view.first_tick, 0);
    taps(&mut rig, at, Button::Right, false, 1);
    assert_eq!(region(&rig), on_step((0, 14), (0, 0)));
    assert_eq!(rig.control.view.step_view.first_tick, 4 * 480);
    // Bar 1 plays again from 384,100, and the view stays on the region's end.
    rig.step(390_000);
    assert_eq!(rig.control.shown_bar(390_000), 0);
    assert_eq!(rig.control.view.step_view.first_tick, 4 * 480);
    assert!(rig.control.view.following);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, place: 0 });

    rig.let_go(390_000, Button::Copy);
    rig.step(390_010);
    assert_eq!(rig.control.view.step_view.first_tick, 0);
}

#[test]
fn a_region_takes_the_cursors_place_on_the_screen() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);

    // Steps 5 to 12, beats 1 and 2, are cells 4 to 11, x 70 to 134, and pad 1's and pad 2's lanes
    // rows 16 to 44.
    rig.press(100, Button::Copy);
    let at = taps(&mut rig, 110, Button::Right, false, 1);
    taps(&mut rig, at, Button::Up, false, 1);
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 70, 16, 65, 29, ACCENT));
    assert_eq!(accent_in_grid(&screen), 2 * (65 + 29) - 4);
    rig.let_go(200, Button::Copy);

    // On ROLL the rows of 61 and 60 are the 6th and 7th under its top row, 67: rows 100 to 128.
    rig.tap(300, Button::Roll);
    rig.press(400, Button::Copy);
    let at = taps(&mut rig, 410, Button::Right, false, 1);
    taps(&mut rig, at, Button::Up, false, 1);
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 70, 100, 65, 29, ACCENT));
    assert_eq!(accent_in_grid(&screen), 2 * (65 + 29) - 4);
    rig.let_go(500, Button::Copy);

    // A region of STEP while MENU + 2 shows ROLL: only ROLL's cursor, on 60 in step 6.
    rig.menu(600, 0);
    rig.press(700, Button::Copy);
    let at = taps(&mut rig, 710, Button::Right, false, 1);
    taps(&mut rig, at, Button::Up, false, 1);
    rig.menu(800, 1);
    rig.step(810);
    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 78, 114, 9, 15, ACCENT));
    assert_eq!(accent_in_grid(&screen), 2 * (9 + 15) - 4);
}

#[test]
fn a_region_across_a_short_bar_line_takes_in_its_dark_cells() {
    let queue = Queue::new();
    let (mut rig, _) = three_pads(&queue);
    rig.control.project.signature = Signature { beats: 3, unit: 4 };
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 8 * 480,
    };

    rig.press(100, Button::Copy);
    taps(&mut rig, 110, Button::Right, false, 1);

    // From cell 8, step 9 of bar 1, to cell 19, step 4 of bar 2, over the dark cells 12 to 15: x 102
    // to 198 on pad 2's lane.
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 102, 30, 97, 15, ACCENT));
    assert_eq!(accent_in_grid(&screen), 2 * (97 + 15) - 4);
}

#[test]
fn letting_go_of_copy_copies_the_region() {
    let queue = Queue::new();
    let (mut rig, sounds @ [_, syn_2, syn_3]) = three_pads(&queue);
    put(&mut rig, 0, 0, &every_beat(sounds));
    let beats_2_and_3 = Clipped::Region {
        bar: 0,
        place: 1_920,
        ticks: 3_840,
        bar_ticks: 7_680,
    };

    // Beats 2 and 3 over pad 2's and pad 3's lanes: nothing is copied until COPY is let go.
    rig.press(100, Button::Copy);
    let at = taps(&mut rig, 110, Button::Right, false, 1);
    taps(&mut rig, at, Button::Down, false, 1);
    assert_eq!(rig.control.clip, None);
    rig.let_go(200, Button::Copy);
    rig.step(210);
    assert_eq!(
        rig.control.clip,
        holding(
            tree(&rig, 0),
            beats_2_and_3,
            Sounds::Several(set_of(&rig, &[syn_2, syn_3]))
        )
    );
    assert_eq!(said(&rig), Some(("2 sounds, 2 beats copied", ACCENT)));
    assert_eq!(rig.sent(), []);

    // Pad 2's lane alone, grown the other way from beat 3.
    rig.control.view.steps.place = 8 * 480;
    copy_over(&mut rig, 300, &[Button::Left]);
    assert_eq!(
        rig.control.clip,
        holding(tree(&rig, 0), beats_2_and_3, Sounds::One(syn_2, None))
    );
    assert_eq!(said(&rig), Some(("Syn 2, 2 beats copied", ACCENT)));

    copy_over(&mut rig, 400, &[Button::Right, Button::Left]);
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.what),
        Some(Clipped::Region {
            bar: 0,
            place: 3_840,
            ticks: 1_920,
            bar_ticks: 7_680
        })
    );
    assert_eq!(said(&rig), Some(("Syn 2, 1 beat copied", ACCENT)));
}

#[test]
fn every_sound_lane_counts_but_copy_lanes_and_empty_pads() {
    let queue = Queue::new();
    let (mut rig, [syn_1, syn_2, syn_3]) = three_pads(&queue);
    // Syn 3 has no note.
    put(
        &mut rig,
        0,
        0,
        &[entered(4, syn_1, 60), entered(4, syn_2, 60)],
    );

    copy_over(&mut rig, 100, &[Button::Right, Button::Down]);
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::Several(set_of(&rig, &[syn_2, syn_3])))
    );
    assert_eq!(said(&rig), Some(("2 sounds, 2 beats copied", ACCENT)));

    // Pad 3 given Syn 2 is a copy lane, and pad 4 is empty.
    rig.control.project.put(2, Some(syn_2));
    copy_over(&mut rig, 200, &[Button::Right, Button::Down, Button::Down]);
    let syn_2s = rig.control.clip;
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::One(syn_2, None))
    );
    assert_eq!(said(&rig), Some(("Syn 2, 2 beats copied", ACCENT)));
    rig.control.project.tracks[0].select(2);
    copy_over(&mut rig, 300, &[Button::Right, Button::Down]);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)));
    assert_eq!(rig.control.clip, syn_2s);

    // Syn 1, on no pad, has the extra lane under pad 12's.
    rig.control.project.put(0, None);
    rig.control.project.tracks[0].select(11);
    copy_over(&mut rig, 400, &[Button::Right, Button::Down]);
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::One(syn_1, None))
    );
    assert_eq!(said(&rig), Some(("Syn 1, 2 beats copied", ACCENT)));
}

#[test]
fn a_roll_region_copies_the_selected_sounds_pitches() {
    let queue = Queue::new();
    let (mut rig, sounds @ [_, syn_2, _]) = three_pads(&queue);
    let at_62_and_64 = [62, 64].map(|pitch| entered(4, syn_2, pitch));
    let mut notes = every_beat(sounds);
    notes.extend(at_62_and_64);
    put(&mut rig, 0, 0, &notes);
    rig.tap(20, Button::Roll);
    rig.step(30);
    // Halfway between Syn 2's lowest and highest pitch.
    assert_eq!(rig.control.view.roll.pitch, 62);

    // Rows 62 down to 60 over beat 2.
    copy_over(&mut rig, 100, &[Button::Down, Button::Down]);
    let clip = rig.control.clip;
    assert_eq!(
        clip,
        holding(
            tree(&rig, 0),
            Clipped::Region {
                bar: 0,
                place: 1_920,
                ticks: 1_920,
                bar_ticks: 7_680
            },
            Sounds::One(syn_2, Some((60, 62)))
        )
    );
    assert_eq!(said(&rig), Some(("Syn 2, 1 beat copied", ACCENT)));
    assert_eq!(
        [entered(4, syn_2, 60), at_62_and_64[0], at_62_and_64[1]].map(|note| clip_notes(&rig)
            .unwrap()
            .holds(&note, &rig.control.project.pool)),
        [true, true, false]
    );

    // Empty pad 4 selected.
    rig.control.project.tracks[0].select(3);
    copy_over(&mut rig, 200, &[Button::Up]);
    assert_eq!(said(&rig), Some(("Nothing to copy", ACCENT)));
    assert_eq!(rig.control.clip, clip);
}

#[test]
fn a_region_lands_on_the_cursors_beat() {
    let queue = Queue::new();
    let (mut rig, sounds @ [syn_1, syn_2, syn_3]) = three_pads(&queue);
    rig.control.project.patterns[0].bars = 3;
    // A sound's notes at `pitch` on bar 2's beat 4 and bar 3's beat 1.
    let landed = |sound, pitch| {
        [
            Note {
                bar: 1,
                ..entered(12, sound, pitch)
            },
            Note {
                bar: 2,
                ..entered(0, sound, pitch)
            },
        ]
    };
    let mut notes = every_beat(sounds);
    for sound in sounds {
        notes.extend(landed(sound, 67));
    }
    put(&mut rig, 0, 0, &notes);
    // In key order, Syn 1's at `pitch` and Syn 2's and Syn 3's at 60 on each of those beats.
    let after = |pitch| {
        let [syn_1s, syn_2s, syn_3s] =
            [(syn_1, pitch), (syn_2, 60), (syn_3, 60)].map(|(sound, pitch)| landed(sound, pitch));
        (0..2)
            .flat_map(|beat| [syn_1s[beat], syn_2s[beat], syn_3s[beat]])
            .collect::<Vec<_>>()
    };

    // Pad 2's and pad 3's lanes over beats 2 and 3, and the cursor on step 15 of bar 2, in its
    // beat 4.
    copy_over(&mut rig, 100, &[Button::Right, Button::Down]);
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 14 * 480,
    };
    shift_copy(&mut rig, 200);
    assert_eq!(rig.control.view.question, None);
    assert_eq!(on(&rig, 0)[..12], every_beat(sounds));
    assert_eq!(after_bar_1(&rig), after(67));

    // Pad 2's lane alone, pasted with Syn 1 selected.
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 5 * 480,
    };
    copy_over(&mut rig, 300, &[Button::Right]);
    rig.control.project.tracks[0].select(0);
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 14 * 480,
    };
    shift_copy(&mut rig, 400);
    assert_eq!(after_bar_1(&rig), after(60));
}

#[test]
fn a_region_replaces_the_notes_of_a_lane_with_none_to_paste_too() {
    let queue = Queue::new();
    let (mut rig, sounds @ [syn_1, syn_2, syn_3]) = three_pads(&queue);
    let in_bar_2 = |sixteenth, sound, pitch| Note {
        bar: 1,
        ..entered(sixteenth, sound, pitch)
    };
    // Bar 1: Syn 2's notes on beats 2 and 3 (the copied ones) and Syn 3's on beats 1 and 4 (none in
    // the copied beats). Bar 2: Syn 2 and Syn 3 each have a note in beats 1 and 2, where the copy
    // lands; each has another after them, and Syn 1 has one among them.
    let bar_1 = [
        entered(0, syn_3, 62),
        entered(4, syn_2, 60),
        entered(5, syn_1, 60),
        entered(9, syn_2, 61),
        entered(12, syn_3, 62),
    ];
    let kept = [
        in_bar_2(1, syn_1, 74),
        in_bar_2(10, syn_2, 71),
        in_bar_2(14, syn_3, 73),
    ];
    let mut notes = bar_1.to_vec();
    notes.extend(kept);
    notes.extend([in_bar_2(5, syn_2, 70), in_bar_2(2, syn_3, 72)]);
    put(&mut rig, 0, 0, &notes);

    // Pad 2's and pad 3's lanes over beats 2 and 3, pasted on beat 1 of bar 2.
    copy_over(&mut rig, 100, &[Button::Right, Button::Down]);
    assert_eq!(said(&rig), Some(("2 sounds, 2 beats copied", ACCENT)));
    rig.control.view.steps = StepCursor { bar: 1, place: 0 };
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(2, 2), (4, 4), (4, 4)],
        "before"
    );
    shift_copy(&mut rig, 200);

    let pasted = [
        in_bar_2(0, syn_2, 60),
        kept[0],
        in_bar_2(5, syn_2, 61),
        kept[1],
        kept[2],
    ];
    assert_eq!(on(&rig, 0)[..5], bar_1);
    assert_eq!(after_bar_1(&rig), pasted);
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(2, 2), (5, 5), (3, 3)],
        "pasted"
    );
    shift_cancel(&mut rig, 300);
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(2, 2), (4, 4), (4, 4)],
        "undone"
    );
    shift_cancel(&mut rig, 400);
    assert_eq!(after_bar_1(&rig), pasted, "redone");
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(2, 2), (5, 5), (3, 3)],
        "redone"
    );
}

#[test]
fn a_roll_region_lands_on_its_pitches_and_replaces_only_them() {
    let queue = Queue::new();
    let (mut rig, sounds @ [syn_1, syn_2, _]) = three_pads(&queue);
    // Syn 1 at 60 and 67 on step 2 of bar 2, in its beat 1.
    let kept = Note {
        bar: 1,
        ..entered(1, syn_1, 67)
    };
    let mut notes = every_beat(sounds);
    notes.extend([
        entered(4, syn_2, 62),
        entered(4, syn_2, 64),
        Note {
            bar: 1,
            ..entered(1, syn_1, 60)
        },
        kept,
    ]);
    put(&mut rig, 0, 0, &notes);
    rig.tap(20, Button::Roll);
    rig.step(30);

    // Pitches 62 down to 60 over beat 2, pasted with Syn 1 selected and the cursor on step 2 of
    // bar 2.
    copy_over(&mut rig, 100, &[Button::Down, Button::Down]);
    rig.control.project.tracks[0].select(0);
    rig.control.view.steps = StepCursor { bar: 1, place: 480 };
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(6, 6), (6, 6), (4, 4)],
        "before"
    );
    shift_copy(&mut rig, 200);

    let pasted = [
        Note {
            bar: 1,
            ..entered(0, syn_1, 60)
        },
        Note {
            bar: 1,
            ..entered(0, syn_1, 62)
        },
        kept,
    ];
    assert_eq!(after_bar_1(&rig), pasted);
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(7, 7), (6, 6), (4, 4)],
        "pasted"
    );
    shift_cancel(&mut rig, 300);
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(6, 6), (6, 6), (4, 4)],
        "undone"
    );
    shift_cancel(&mut rig, 400);
    assert_eq!(after_bar_1(&rig), pasted, "redone");
    assert_eq!(
        counted_and_held(&rig, sounds),
        [(7, 7), (6, 6), (4, 4)],
        "redone"
    );
}

#[test]
fn a_region_pasted_near_the_end_drops_what_runs_past_it() {
    let queue = Queue::new();
    let (mut rig, sounds @ [_, syn_2, _]) = three_pads(&queue);
    // A note past the pattern's 2 bars, put by hand.
    let past = Note {
        bar: 2,
        velocity: 50,
        ..entered(0, syn_2, 60)
    };
    let mut notes = every_beat(sounds);
    notes.push(past);
    put(&mut rig, 0, 0, &notes);

    // Pad 2's lane over bar 1's 4 beats, and the cursor on step 9 of bar 2, in its beat 3.
    rig.control.view.steps = StepCursor { bar: 0, place: 0 };
    copy_over(&mut rig, 100, &[Button::Right; 3]);
    assert_eq!(said(&rig), Some(("Syn 2, 4 beats copied", ACCENT)));
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 8 * 480,
    };
    shift_copy(&mut rig, 200);

    assert_eq!(
        after_bar_1(&rig),
        [
            Note {
                bar: 1,
                ..entered(8, syn_2, 60)
            },
            Note {
                bar: 1,
                ..entered(12, syn_2, 60)
            },
            past
        ]
    );
    assert_eq!(versions(&mut rig).len(), 1);
}

#[test]
fn a_region_keeps_its_notes_distances_across_a_signature_change() {
    let queue = Queue::new();
    let (mut rig, [syn_1, ..]) = three_pads(&queue);
    // Syn 1's note on beat `beat` from 0 over the pattern, in bars of `bar_ticks`, its pitch
    // counting the beats up from 60.
    let on_beat = |beat: u16, bar_ticks: u16| Note {
        bar: beat * 1_920 / bar_ticks,
        place: beat * 1_920 % bar_ticks,
        pitch: 60 + beat as u8,
        ..entered(0, syn_1, 60)
    };
    put(
        &mut rig,
        0,
        0,
        &(0..8).map(|beat| on_beat(beat, 7_680)).collect::<Vec<_>>(),
    );
    rig.control.project.tracks[0].select(0);
    rig.control.view.steps = StepCursor { bar: 0, place: 0 };
    copy_over(&mut rig, 100, &[Button::Right; 5]);
    assert_eq!(said(&rig), Some(("Syn 1, 6 beats copied", ACCENT)));

    on_bars(&mut rig, 200);
    // 3/4, the row above 4/4, and OK on "Delete 2 notes?".
    choose(&mut rig, 300, 1, &[Button::Up]);
    rig.tap(400, Button::Ok);
    rig.control.project.patterns[0].bars = 4;
    shift_copy(&mut rig, 500);

    assert_eq!(rig.control.project.signature.bar_ticks(), 5_760);
    // The 5th on bar 2's beat 2.
    assert_eq!(
        on(&rig, 0),
        (0..6).map(|beat| on_beat(beat, 5_760)).collect::<Vec<_>>()
    );
}

#[test]
fn deleting_a_sound_empties_a_region_holding_it() {
    let queue = Queue::new();
    let (mut rig, sounds @ [_, _, syn_3]) = three_pads(&queue);
    put(&mut rig, 0, 0, &every_beat(sounds));
    copy_over(&mut rig, 100, &[Button::Right, Button::Down]);
    assert!(matches!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::Several(_))
    ));
    // POOL lands on Syn 2, selected, and the row under it is Syn 3's.
    delete_syn_2(&mut rig, 200);
    assert!(rig.control.project.pool.get(syn_3).is_none());
    assert_eq!(rig.control.clip, None);

    let queue = Queue::new();
    let (mut rig, sounds @ [syn_1, syn_2, _]) = three_pads(&queue);
    put(&mut rig, 0, 0, &every_beat(sounds));
    rig.tap(20, Button::Roll);
    rig.step(30);
    copy_over(&mut rig, 100, &[Button::Up]);
    let clip = rig.control.clip;
    assert_eq!(
        clip_notes(&rig).map(|clip| clip.sounds),
        Some(Sounds::One(syn_2, Some((60, 61))))
    );
    // With empty pad 4 selected POOL lands on Remove unused, and the row under it is Syn 1's.
    rig.control.project.tracks[0].select(3);
    delete_syn_2(&mut rig, 200);
    assert!(rig.control.project.pool.get(syn_1).is_none());
    assert_eq!(rig.control.clip, clip);
}
