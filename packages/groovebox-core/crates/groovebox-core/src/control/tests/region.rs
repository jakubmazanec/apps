//! COPY held with the arrows on STEP or ROLL grows a region of beats and of lanes or pitches from
//! the cursor, and STEP and ROLL outline its cells in the cursor's place. At 120 BPM in 4/4 a beat
//! is 24,000 samples and a bar 96,000.

use super::super::clipboard::{Copying, Region};
use super::holds::pads_lit;
use super::pattern::{entered, put};
use super::roll::taps;
use super::timing::playing_4_bars;
use super::*;

/// A new project on T1, STEP shown, with Syn 1 to 3 on pads 1 to 3, in 2 bars of 4/4, stopped, the
/// cursor in bar 1 on step 6, beat 2, and on pad 2.
fn three_pads(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [SoundNumber; 3]) {
    let mut rig = Rig::new(queue);
    let sounds = [0, 1, 2].map(|pad| rig.synth_on(pad));
    rig.control.project.patterns[0].bars = 2;
    rig.control.view.steps = StepCursor { bar: 0, step: 5 };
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
    rig.control.view.steps = StepCursor { bar: 1, step: 15 };
    assert_eq!(
        grown_by(&mut rig, 100, Button::Right),
        on_step((7, 7), (1, 1))
    );
    rig.control.view.steps = StepCursor { bar: 0, step: 0 };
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
    rig.control.view.steps = StepCursor { bar: 0, step: 0 };

    rig.press(100, Button::Copy);
    taps(&mut rig, 110, Button::Right, false, 7);
    // Beat 7 is bar 2's first eighth.
    assert_eq!(region(&rig), on_step((0, 7), (1, 1)));
    rig.let_go(200, Button::Copy);

    // Step 3 starts the second eighth.
    rig.control.view.steps = StepCursor { bar: 0, step: 2 };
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
    assert_eq!(rig.control.view.step_view.first_cell, 0);
    taps(&mut rig, at, Button::Right, false, 1);
    assert_eq!(region(&rig), on_step((0, 14), (0, 0)));
    assert_eq!(rig.control.view.step_view.first_cell, 4);
    // Bar 1 plays again from 384,100, and the view stays on the region's end.
    rig.step(390_000);
    assert_eq!(rig.control.shown_bar(390_000), 0);
    assert_eq!(rig.control.view.step_view.first_cell, 4);
    assert!(rig.control.view.following);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, step: 0 });

    rig.let_go(390_000, Button::Copy);
    rig.step(390_010);
    assert_eq!(rig.control.view.step_view.first_cell, 0);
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

    // On ROLL the rows of 61 and 60 are the 7th and 8th under its top row, 67: rows 100 to 128.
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
    rig.control.view.steps = StepCursor { bar: 0, step: 8 };

    rig.press(100, Button::Copy);
    taps(&mut rig, 110, Button::Right, false, 1);

    // From cell 8, step 9 of bar 1, to cell 19, step 4 of bar 2, over the dark cells 12 to 15: x 102
    // to 198 on pad 2's lane.
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 102, 30, 97, 15, ACCENT));
    assert_eq!(accent_in_grid(&screen), 2 * (97 + 15) - 4);
}
