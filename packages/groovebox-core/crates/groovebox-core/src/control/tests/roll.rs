//! ROLL: its screen, its cursor, the row it keeps and its picture (Workflow B, Look).

use super::library::converted_with;
use super::pattern::{count, entered, fill_until, notes_in, put, versions};
use super::timing::{choose, on_bars, playing_4_bars};
use super::*;
use crate::extras::Extras;
use crate::palette::{SHOWN_BAR, sound_color};
use crate::param::ROOT_NOTE;
use crate::project::pool::{Engine, Sample};
use crate::storage::Path;
use crate::store::note::Note;
use crate::ui::test_pixels::{self, ink};
use crate::ui::text;
use view::StepCursor;

/// Names `sound`.
fn named(rig: &mut Rig<'_>, sound: SoundNumber, name: &str) {
    let label = &mut rig.control.project.pool.get_mut(sound).unwrap().name;
    *label = Label::new();
    label.push_str(name);
}

/// A rig on T2 with three new synths named as the factory project's T2 sounds: Bass on pad 1, Sub
/// on pad 2 and Acid on pad 3, in 4 bars of 4/4. Bass is selected.
pub(super) fn on_t2(queue: &Queue<Message, MESSAGE_QUEUE>) -> (Rig<'_>, [SoundNumber; 3]) {
    let mut rig = Rig::new(queue);
    rig.control.project.track = 1;
    rig.control.project.patterns[0].bars = 4;
    let sounds = [("Bass", 0), ("Sub", 1), ("Acid", 2)].map(|(name, pad)| {
        let sound = rig.synth_on(pad);
        named(&mut rig, sound, name);
        sound
    });
    (rig, sounds)
}

/// What the control part draws on T2 with Bass selected, stopped in 4 bars: the header's pieces
/// `left`, then `main` and the strip's cells.
fn t2_drawn(
    left: &[(&str, Color)],
    main: impl FnOnce(&mut Screen),
    strip: &[Option<ItemView>; 4],
) -> Screen {
    let left: Vec<Piece> = left
        .iter()
        .map(|&(text, color)| Piece { text, color })
        .collect();
    let right = ["P1", "1/4", "120.0"].map(|text| Piece { text, color: TEXT });
    let mut screen = Screen::new();
    draw_header(&mut screen, &left, &right, None, false, false, "");
    main(&mut screen);
    draw_strip(&mut screen, strip);
    screen
}

/// Bass's notes at C2, G2 and C3, which put ROLL's row on F#2.
fn bass_notes(rig: &mut Rig<'_>, bass: SoundNumber) {
    put(
        rig,
        0,
        1,
        &[
            entered(0, bass, 36),
            entered(1, bass, 43),
            entered(2, bass, 48),
        ],
    );
}

/// ROLL's row and its top row.
pub(super) fn row(rig: &Rig<'_>) -> (u8, u8) {
    let roll = rig.control.view.roll;
    (roll.pitch, roll.top)
}

/// Taps `button` `times` times from `sample` on, 10 samples apart and each with SHIFT held when
/// `shift`, and steps after each. Gives the sample the next tap may start at.
pub(super) fn taps(
    rig: &mut Rig<'_>,
    mut sample: u64,
    button: Button,
    shift: bool,
    times: u64,
) -> u64 {
    for _ in 0..times {
        if shift {
            rig.press(sample, Button::Shift);
        }
        rig.tap(sample + 1, button);
        if shift {
            rig.let_go(sample + 3, Button::Shift);
        }
        rig.step(sample + 5);
        sample += 10;
    }
    sample
}

/// Hits and releases pad `pad` (0 to 11) at `sample` and steps.
fn hit(rig: &mut Rig<'_>, sample: u64, pad: u8) {
    rig.hit(sample, pad, 100);
    rig.release(sample + 5, pad);
    rig.step(sample + 10);
}

/// Makes `sound` a sample sound whose file is missing, with Root note `root`.
fn sampled(rig: &mut Rig<'_>, sound: SoundNumber, root: i32) {
    let mut path = Path::new();
    path.push_str("samples/roll.wav");
    let sound = rig.control.project.pool.get_mut(sound).unwrap();
    sound.engine = Engine::Sample(Sample::Missing(path));
    sound.set(ROOT_NOTE.id, root);
}

#[test]
fn menu_2_and_the_roll_button_show_roll() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    let roll = view::Screen::Roll;

    // MENU + 2 shows ROLL, whose tile is the current one, and lights the ROLL light.
    rig.press(0, Button::Menu);
    rig.press(10, Button::Step(1));
    rig.step(11);
    assert_eq!(rig.control.view.screen, roll);
    assert!(shows(
        &rig.control,
        &t2_drawn(
            &[
                ("Menu", ACCENT),
                ("T2", TEXT),
                ("Bass", TEXT),
                ("Pads", DIM)
            ],
            |screen| {
                draw_tiles(screen, &menu_tiles(roll), 0);
            },
            &[None; 4],
        )
    ));
    rig.let_go(20, Button::Step(1));
    rig.let_go(30, Button::Menu);
    rig.step(31);
    assert_eq!(rig.lit(), [pad(0), track(1), Lights::ROLL]);

    // SOUND turns the light off, and the ROLL button shows ROLL again, which it keeps showing.
    rig.menu(100, 2);
    rig.step(110);
    assert_eq!(rig.control.view.screen, view::Screen::Sound);
    assert_eq!(rig.lit(), [pad(0), track(1)]);
    for at in [200, 300] {
        rig.tap(at, Button::Roll);
        rig.step(at + 10);
        assert_eq!(rig.control.view.screen, roll);
        assert_eq!(rig.lit(), [pad(0), track(1), Lights::ROLL]);
    }

    // Under MENU, and with the sound picker open, ROLL is taken.
    rig.menu(400, 2);
    rig.press(500, Button::Menu);
    rig.tap(510, Button::Roll);
    rig.let_go(520, Button::Menu);
    rig.step(530);
    assert_eq!(rig.control.view.screen, view::Screen::Sound);
    rig.tap(600, Button::Ok);
    rig.tap(610, Button::Roll);
    rig.step(620);
    assert_eq!(rig.control.view.screen, view::Screen::Sound);
    assert!(matches!(rig.control.view.picker, Some((Picker::Sound, _))));
}

#[test]
fn the_roll_button_stops_the_preview_it_leaves_samples_with() {
    let queue = Queue::new();
    let file = || converted_with(4_800, 1, 60, None);
    let mut rig = Rig::with_files(
        &queue,
        &[("samples/a.wav", file()), ("samples/b.wav", file())],
    );
    rig.open();
    // MENU + 10 shows SAMPLES, where a Down starts b.wav's preview.
    rig.menu(10, 9);
    rig.tap(20, Button::Down);
    rig.step(30);
    assert_eq!(rig.sent().len(), 1);

    rig.tap(100, Button::Roll);
    rig.step(110);

    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert_eq!(rig.sent(), [message(1, 100, MessageKind::StopPreview)]);
}

#[test]
fn roll_uses_sounds_pages_as_step_does() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.page(10, 2);
    rig.step(20);
    let sound = view::Screen::Sound;
    let rolled = rig.control.view.roll;

    // PAGE + 3 on ROLL shows SOUND's Filter page under it: the encoders hold its items.
    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert_eq!(rig.control.view.page(sound), 2);
    assert_eq!(rig.control.encoder_items(), rig.control.items(sound));
    assert_eq!(
        rig.control.encoder_items()[1].kind,
        ItemKind::Param(CUTOFF.id)
    );
    assert_eq!(rig.control.cursor(sound).item, 0);

    // Encoder 2 changes Cutoff and moves SOUND's cursor onto it, and ROLL's row stays.
    let cutoff = rig.control.value(CUTOFF.id);
    rig.turn(30, 1, -5);
    rig.step(40);
    assert_ne!(rig.control.value(CUTOFF.id), cutoff);
    assert_eq!(rig.control.cursor(sound).item, 1);
    assert_eq!(rig.control.view.roll, rolled);
    assert_eq!(rig.control.view.screen, view::Screen::Roll);

    // An empty pad has no page to hold.
    hit(&mut rig, 100, 11);
    rig.sent();
    assert_eq!(rig.control.encoder_items(), []);
    rig.turn(130, 1, 5);
    rig.step(140);
    assert_eq!(rig.sent(), []);
}

#[test]
fn the_rows_run_from_g9_down_to_c_minus_1() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);
    assert_eq!(row(&rig), (60, 67));

    // Up 67 times from C4 reaches G9. The top row follows one row a move once the cursor
    // reaches it, and stops at G9.
    let mut at = 100;
    for pitch in 61..=127u8 {
        at = taps(&mut rig, at, Button::Up, false, 1);
        assert_eq!(row(&rig), (pitch, (pitch + 1).clamp(67, 127)));
    }
    at = taps(&mut rig, at, Button::Up, false, 1);
    assert_eq!(row(&rig), (127, 127));

    // SHIFT + down is an octave; the top row jumps in one go to keep the cursor on screen.
    at = taps(&mut rig, at, Button::Down, true, 1);
    assert_eq!(row(&rig), (115, 127));
    at = taps(&mut rig, at, Button::Down, true, 1);
    assert_eq!(row(&rig), (103, 117));

    // Down to C-1 stops there, with its row at the bottom.
    at = taps(&mut rig, at, Button::Down, true, 8);
    assert_eq!(row(&rig).0, 7);
    at = taps(&mut rig, at, Button::Down, false, 7);
    assert_eq!(row(&rig), (0, 15));
    at = taps(&mut rig, at, Button::Down, false, 1);
    assert_eq!(row(&rig), (0, 15));

    // SHIFT + down from C#-1 + 4 stops at C-1 as well.
    at = taps(&mut rig, at, Button::Up, false, 5);
    assert_eq!(row(&rig), (5, 15));
    taps(&mut rig, at, Button::Down, true, 1);
    assert_eq!(row(&rig), (0, 15));
}

#[test]
fn left_and_right_move_the_shared_cursor() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);

    taps(&mut rig, 100, Button::Right, false, 5);
    assert_eq!(
        rig.control.view.steps,
        StepCursor {
            bar: 0,
            place: 5 * 480
        }
    );

    // STEP shows the same bar and sixteenth.
    rig.menu(1_000, 0);
    rig.step(1_010);
    assert_eq!(rig.control.view.screen, view::Screen::Step);
    assert_eq!(
        rig.control.cursor_at(1_010),
        StepCursor {
            bar: 0,
            place: 5 * 480
        }
    );

    // An arrow on ROLL into bar 2 stops following, as it does on STEP.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    rig.menu(120, 1);
    rig.step(200_000);
    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert!(rig.control.view.following);
    assert_eq!(rig.control.view.steps, StepCursor { bar: 0, place: 0 });

    // Bar 3 plays, so left from its first sixteenth is bar 2's last.
    taps(&mut rig, 200_100, Button::Left, false, 1);
    assert_eq!(
        rig.control.view.steps,
        StepCursor {
            bar: 1,
            place: 15 * 480
        }
    );
    assert!(!rig.control.view.following);
}

#[test]
fn the_first_cell_is_shared_and_kept_with_each_screens_columns() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    // A label of 12 characters leaves STEP 49 columns, and ROLL has 55.
    named(&mut rig, bass, "Žluťoučký kůň");
    rig.control.project.patterns[0].bars = 8;
    assert_eq!(rig.control.step_columns(), (77, 49));

    // On STEP the cursor on cell 60 moves the view a beat at a time to 16.
    rig.control.view.steps = StepCursor {
        bar: 3,
        place: 12 * 480,
    };
    rig.step(10);
    assert_eq!(rig.control.view.step_view.first_tick, 16 * 480);

    // ROLL keeps that first cell, as the cursor shows on it already.
    rig.menu(20, 1);
    rig.step(30);
    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert_eq!(rig.control.view.step_view.first_tick, 16 * 480);

    // The cursor on cell 110 moves it for ROLL's 55 columns: cell 110 is the 51st.
    rig.control.view.steps = StepCursor {
        bar: 6,
        place: 14 * 480,
    };
    rig.step(40);
    assert_eq!(rig.control.view.step_view.first_tick, 60 * 480);

    // Back on STEP the first cell is kept for its 49 columns, 64 to 112.
    rig.menu(50, 0);
    rig.step(60);
    assert_eq!(rig.control.view.screen, view::Screen::Step);
    assert_eq!(rig.control.view.step_view.first_tick, 64 * 480);
}

#[test]
fn roll_opens_on_the_middle_of_the_selected_sounds_notes() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    // Sub's note at F#4 does not count: the selected sound is Bass.
    put(
        &mut rig,
        0,
        1,
        &[
            entered(0, bass, 36),
            entered(1, bass, 43),
            entered(2, bass, 48),
            entered(3, sub, 70),
        ],
    );

    rig.menu(0, 1);
    rig.step(10);

    // Halfway between C2 and C3 is F#2, and the top row is 7 above it.
    assert_eq!(row(&rig), (42, 49));
}

#[test]
fn a_sound_without_notes_opens_at_its_unchanged_pitch() {
    let queue = Queue::new();
    let (mut rig, [bass, _, acid]) = on_t2(&queue);
    bass_notes(&mut rig, bass);
    rig.menu(0, 1);
    rig.step(10);
    assert_eq!(row(&rig), (42, 49));

    // Sub has no notes: a synth's unchanged pitch is C4.
    hit(&mut rig, 100, 1);
    assert_eq!(row(&rig), (60, 67));

    // A sample sound's is its Root note, with the top row held at the bottom.
    sampled(&mut rig, acid, 3);
    hit(&mut rig, 200, 2);
    assert_eq!(row(&rig), (3, 15));

    // And at the top.
    sampled(&mut rig, acid, 125);
    hit(&mut rig, 300, 1);
    hit(&mut rig, 400, 2);
    assert_eq!(row(&rig), (125, 127));
}

#[test]
fn roll_comes_back_on_the_row_it_left_with_the_same_sound() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    bass_notes(&mut rig, bass);
    rig.menu(0, 1);
    rig.step(10);
    assert_eq!(row(&rig), (42, 49));

    let at = taps(&mut rig, 100, Button::Down, false, 10);
    let left = row(&rig);
    assert_eq!(left.0, 32);

    rig.menu(at, 0);
    rig.menu(at + 100, 1);
    rig.step(at + 200);

    assert_eq!(rig.control.view.screen, view::Screen::Roll);
    assert_eq!(row(&rig), left);
}

#[test]
fn another_sound_or_track_centres_roll_again() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    put(
        &mut rig,
        0,
        1,
        &[
            entered(0, bass, 36),
            entered(1, bass, 43),
            entered(2, bass, 48),
            entered(3, sub, 50),
            entered(4, sub, 54),
        ],
    );
    rig.control.project.track = 2;
    let lead = rig.synth_on(0);
    rig.control.project.track = 1;
    put(
        &mut rig,
        0,
        2,
        &[entered(0, lead, 60), entered(1, lead, 72)],
    );
    rig.menu(0, 1);
    rig.step(10);
    assert_eq!(row(&rig), (42, 49));

    // Pad 2 puts Sub's middle, F#3, on the row.
    hit(&mut rig, 100, 1);
    assert_eq!(row(&rig), (52, 59));

    // Pad 2 again selects what is selected: the row stays where the cursor moved it.
    taps(&mut rig, 200, Button::Down, false, 3);
    assert_eq!(row(&rig), (49, 59));
    hit(&mut rig, 300, 1);
    assert_eq!(row(&rig), (49, 59));

    // T3's selected sound is Lead.
    rig.tap(400, Button::T3);
    rig.step(410);
    assert_eq!(row(&rig), (66, 73));

    // A key in KEYS mode selects nothing.
    rig.tap(500, Button::PadsKeys);
    hit(&mut rig, 510, 4);
    assert_eq!(row(&rig), (66, 73));

    // T2 has Sub selected, and POOL selects Bass there.
    rig.tap(600, Button::T2);
    rig.step(610);
    assert_eq!(row(&rig), (52, 59));
    rig.menu(700, 5);
    rig.tap(710, Button::Up);
    rig.step(720);
    assert_eq!(rig.track().selected_sound, Some(bass));
    assert_eq!(row(&rig), (52, 59));
    rig.menu(800, 1);
    rig.step(810);
    assert_eq!(row(&rig), (42, 49));
}

#[test]
fn an_empty_pad_leaves_roll_on_its_row() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    bass_notes(&mut rig, bass);
    rig.menu(0, 1);
    rig.step(10);
    rig.control.view.roll.pitch = 50;
    rig.control.view.roll.top = 57;

    // Pad 12 is empty: it selects no sound, and the row stays.
    hit(&mut rig, 100, 11);
    assert_eq!(rig.track().selected_sound, None);
    assert_eq!(row(&rig), (50, 57));

    // The next sound selected centres.
    hit(&mut rig, 200, 0);
    assert_eq!(row(&rig), (42, 49));
}

#[test]
fn a_reopened_roll_keeps_the_rows_it_was_left_on() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    bass_notes(&mut rig, bass);
    rig.control.view.screen = view::Screen::Roll;
    rig.control.view.roll.pitch = 50;
    rig.control.view.roll.top = 57;
    let mut file = [0; 256];
    let size = rig
        .control
        .view
        .write_to(&rig.control.project, &rig.control.library, &mut file);

    rig.control.view = view::View::new();
    rig.control.view.read_from(
        &file[..size],
        &mut rig.control.project,
        &rig.control.library,
    );
    assert_eq!(row(&rig), (50, 57));

    // The control part keeps ROLL's view after every event, and Bass is selected on T2.
    rig.step(10);
    assert_eq!(row(&rig), (50, 57));
}

#[test]
fn the_header_names_roll_only() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);

    // The strip is the selected sound's page, SOUND's Pad page, which the header does not name.
    assert!(shows_frame(
        &rig.control,
        &t2_drawn(
            &[
                ("Roll", ACCENT),
                ("T2", TEXT),
                ("Bass", TEXT),
                ("Pads", DIM)
            ],
            |_| {},
            &[
                Some(sound("Bass")),
                Some(copy("on 1 pad")),
                Some(engine("Synth")),
                None
            ],
        )
    ));
}

/// Puts `notes` on T2, shows ROLL and moves its cursor 4 rows up from where it centred (off the
/// notes' row) and gives the picture.
fn rolled(rig: &mut Rig<'_>, notes: &[Note]) -> Screen {
    put(rig, 0, 1, notes);
    rig.menu(0, 1);
    rig.step(10);
    taps(rig, 100, Button::Up, false, 4);
    picture(&rig.control)
}

/// The top of the row of `pitch` as ROLL shows it.
fn row_top(rig: &Rig<'_>, pitch: u8) -> usize {
    17 + 14 * usize::from(rig.control.view.roll.top - pitch)
}

/// The first and the last column of `color` on the inner 11 lines of the row of `pitch`, which
/// it fills between them, while the row's top and bottom lines have none of it.
fn block(rig: &Rig<'_>, screen: &Screen, pitch: u8, color: Color) -> Option<(usize, usize)> {
    let top = row_top(rig, pitch);
    let (first, last) = span(screen, 0..=479, top + 1..=top + 11, color)?;
    assert!(filled(screen, first..=last, top + 1..=top + 11, color));
    assert_eq!(span(screen, 0..=479, top..=top, color), None);
    assert_eq!(span(screen, 0..=479, top + 12..=top + 12, color), None);
    Some((first, last))
}

#[test]
fn roll_draws_its_names_rows_and_octave_lines() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);
    assert_eq!(row(&rig), (60, 67));
    let screen = picture(&rig.control);

    // G4 in the text colour from (4, 17); F#4 dim on the next row, 14 px lower.
    for (row, name, color) in [(0, "G4", TEXT), (1, "F#4", DIM)] {
        let top = 17 + 14 * row;
        let mut expected = Screen::new();
        text::draw(&mut expected, 4, top as i32, name, color);
        assert_eq!(
            test_pixels::picture(&screen, 0..=37, top..=top + 12, color),
            test_pixels::picture(&expected, 0..=37, top..=top + 12, color),
            "{name}"
        );
    }
    // The grid's left line at x 38, where bar 0 starts.
    assert!(filled(&screen, 38..=38, 17..=29, LINE));
    // Separators from x 1 to the grid's end: the line grey above B3 (row 8, under C4) and faint
    // above the others. The cursor's outline on C4's first cell covers x 38 to 46 of the lines
    // above and below its row.
    assert!(filled(&screen, 0..=479, 16..=16, BACKGROUND));
    for row in 1..16 {
        let y = 16 + 14 * row;
        let line = if row == 8 { LINE } else { FAINT };
        assert!(filled(&screen, 1..=37, y..=y, line), "row {row}");
        assert!(filled(&screen, 47..=478, y..=y, line), "row {row}");
        assert_eq!(screen.pixel(479, y), BACKGROUND, "row {row}");
    }
    // The shown bar (bar 0) is tinted as on STEP and bar 1 is not.
    assert!(filled(&screen, 39..=69, 17..=29, SHOWN_BAR));
    assert!(filled(&screen, 167..=197, 17..=29, BACKGROUND));

    // With the cursor on the pattern's last cell the view starts at cell 9 and the pattern's end
    // closes the grid at x 478.
    rig.control.view.steps = StepCursor {
        bar: 3,
        place: 15 * 480,
    };
    rig.step(20);
    assert_eq!(rig.control.view.step_view.first_tick, 9 * 480);
    assert!(filled(&picture(&rig.control), 478..=478, 17..=29, LINE));
}

#[test]
fn a_note_is_a_block_from_its_start_to_its_end_in_its_sounds_colour() {
    // Bass at bar 0 place 0 for 960 ticks at velocity 127: from the left line + 2 to 2 px before
    // the line that ends the cell of its last tick, 2 cells on.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let screen = rolled(
        &mut rig,
        &[Note {
            length: 960,
            ..entered(0, bass, 60)
        }],
    );
    let bright = sound_color(bass, 127, true);
    assert_eq!(row(&rig), (64, 67));
    assert_eq!(block(&rig, &screen, 60, bright), Some((40, 52)));
    assert_eq!(ink(&screen, bright), 13 * 11);

    // A note of 10 ticks is 5 px still.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let screen = rolled(
        &mut rig,
        &[Note {
            place: 480,
            length: 10,
            ..entered(0, bass, 60)
        }],
    );
    assert_eq!(block(&rig, &screen, 60, bright), Some((48, 52)));
    assert_eq!(ink(&screen, bright), 5 * 11);

    // A note 30 ticks late starts half a pixel late, a half rounding up.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let screen = rolled(
        &mut rig,
        &[Note {
            place: 30,
            ..entered(0, bass, 60)
        }],
    );
    assert_eq!(block(&rig, &screen, 60, bright), Some((41, 45)));
}

#[test]
fn other_sounds_are_dim_and_the_selected_sound_is_drawn_last() {
    // Bass's note of a sixteenth and Sub's of two from the same tick at C4, Bass's first in key
    // order.
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    let screen = rolled(
        &mut rig,
        &[
            entered(0, bass, 60),
            Note {
                length: 960,
                ..entered(0, sub, 60)
            },
        ],
    );

    // Bass is selected: its note is bright over Sub's, which is dim.
    assert_eq!(
        block(&rig, &screen, 60, sound_color(bass, 127, true)),
        Some((40, 44))
    );
    assert_eq!(
        block(&rig, &screen, 60, sound_color(sub, 127, false)),
        Some((45, 52))
    );

    // With Sub selected, Sub's note is bright over all of Bass's.
    hit(&mut rig, 200, 1);
    taps(&mut rig, 300, Button::Up, false, 4);
    let screen = picture(&rig.control);
    assert_eq!(
        block(&rig, &screen, 60, sound_color(sub, 127, true)),
        Some((40, 52))
    );
    assert_eq!(ink(&screen, sound_color(bass, 127, false)), 0);
}

#[test]
fn a_note_reaching_in_from_the_left_and_one_over_dark_cells() {
    // A note of 2 bars from bar 0, in 8 bars viewed from cell 16 with the cursor in bar 1: it
    // runs in from the grid's left line and ends 2 px before cell 32's line.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.control.project.patterns[0].bars = 8;
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 4 * 480,
    };
    rig.control.view.step_view.first_tick = 16 * 480;
    let screen = rolled(
        &mut rig,
        &[Note {
            length: 2 * 7_680,
            ..entered(0, bass, 60)
        }],
    );
    let bright = sound_color(bass, 127, true);
    assert_eq!(rig.control.view.step_view.first_tick, 16 * 480);
    assert_eq!(block(&rig, &screen, 60, bright), Some((38, 164)));

    // In 3/4 a note at bar 0 step 10 for 3 sixteenths has its last tick in bar 1 step 0: over the
    // dark cells to 2 px before cell 17's line.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.control.project.signature = Signature { beats: 3, unit: 4 };
    let screen = rolled(
        &mut rig,
        &[Note {
            place: 4_800,
            length: 1_440,
            ..entered(0, bass, 60)
        }],
    );
    let top = row_top(&rig, 60);
    assert_eq!(block(&rig, &screen, 60, bright), Some((120, 172)));
    assert!(filled(&screen, 134..=165, top + 1..=top + 11, bright));

    // A note of a sixteenth on bar 0's last step 11 ends with its bar: 5 px, not over the dark
    // cells.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.control.project.signature = Signature { beats: 3, unit: 4 };
    let screen = rolled(
        &mut rig,
        &[Note {
            place: 5_280,
            ..entered(0, bass, 60)
        }],
    );
    assert_eq!(block(&rig, &screen, 60, bright), Some((128, 132)));
}

#[test]
fn nothing_passes_the_grids_end() {
    // A note of 2 bars in a pattern of 1 bar stops 2 px before the line that closes the grid.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.control.project.patterns[0].bars = 1;
    let screen = rolled(
        &mut rig,
        &[Note {
            length: 2 * 7_680,
            ..entered(0, bass, 60)
        }],
    );
    let bright = sound_color(bass, 127, true);
    let top = row_top(&rig, 60);
    assert_eq!(block(&rig, &screen, 60, bright), Some((40, 164)));
    assert!(filled(&screen, 166..=166, top + 1..=top + 11, LINE));

    // On the last of the 55 columns of 4 bars, cell 54, a note of 2 sixteenths ends 2 px before
    // the grid's end.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    let screen = rolled(
        &mut rig,
        &[Note {
            bar: 3,
            length: 960,
            ..entered(6, bass, 60)
        }],
    );
    assert_eq!(block(&rig, &screen, 60, bright), Some((472, 476)));
}

#[test]
fn the_cursor_and_the_music_line_show_on_roll() {
    let queue = Queue::new();
    let (mut rig, _) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);
    let at = taps(&mut rig, 100, Button::Right, false, 2);
    taps(&mut rig, at, Button::Up, false, 1);
    assert_eq!(row(&rig), (61, 67));

    // C#4 is row 6 from the top: the outline lies 1 px outside step 2's cell of that row and no
    // row's name is inverted.
    let screen = picture(&rig.control);
    assert!(outlined(&screen, 54, 16 + 14 * 6, 9, 15, ACCENT));
    assert_eq!(span(&screen, 0..=479, 16..=252, ACCENT), Some((54, 62)));

    // 120 BPM: 60 ticks are 750 samples, a pixel of the music line over the 16 rows.
    rig.tap(1_000, Button::Play);
    assert!(rig.step(1_100));
    assert_eq!(rig.control.music_x(1_100), Some(38));
    assert!(filled(&picture(&rig.control), 38..=38, 17..=239, TEXT));
    assert!(rig.step(1_750));
    assert_eq!(rig.control.music_x(1_750), Some(39));
    assert!(filled(&picture(&rig.control), 39..=39, 17..=239, TEXT));
    assert!(!rig.step(1_850));
}

#[test]
fn roll_redraws_when_a_note_goes_in() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.menu(0, 1);
    rig.step(10);
    taps(&mut rig, 100, Button::Up, false, 4);
    let bright = sound_color(bass, 127, true);
    assert_eq!(ink(&picture(&rig.control), bright), 0);

    // A tap of step 1 enters Bass's note at C4 in sixteenth 0.
    rig.tap(1_000, Button::Step(0));
    assert!(rig.step(1_010));

    let screen = picture(&rig.control);
    assert_eq!(block(&rig, &screen, 60, bright), Some((40, 44)));
    assert_eq!(ink(&screen, bright), 5 * 11);
}

#[test]
fn roll_keeps_its_left_edge_when_the_scale_changes() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    // 8 bars: at 1/16 4 bars are 64 columns, and 55 of them show from column 9 at most.
    rig.control.project.patterns[0].bars = 8;
    rig.control.project.tracks[1].set(GRID.id, 120);
    rig.control.view.step_view.first_tick = 7_680;
    rig.control.view.steps = StepCursor {
        bar: 1,
        place: 7_200,
    };
    rig.menu(0, 1);
    rig.step(10);
    // At 1/16 the cursor's column 31 shows among the 55 from column 16.
    assert_eq!(rig.control.view.step_view.first_tick, 7_680);

    // At T2's 1/64 the left edge is column 64 and the cursor's column 124 lies past the last
    // shown, 118: the view moves a beat, 16 columns.
    rig.tap(100, Button::T2);
    rig.step(110);
    assert_eq!(rig.control.view.step_view.first_tick, 9_600);

    // Back at T1's 1/16 the left edge is column 20, and the cursor's 31 shows.
    rig.tap(200, Button::T1);
    rig.step(210);
    assert_eq!(rig.control.view.step_view.first_tick, 9_600);
}

#[test]
fn roll_draws_notes_at_the_grids_scale() {
    // At 1/8T a column is 320 ticks: a note of 640 ticks from 640 lies on columns 2 and 3.
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rig.control.project.tracks[1].set(GRID.id, 640);
    rolled(
        &mut rig,
        &[Note {
            place: 640,
            length: 640,
            ..entered(0, bass, 60)
        }],
    );

    let ShownNotes::Roll(pixels) = &rig.control.shown_notes else {
        panic!("ROLL shows");
    };
    let row = pixels[usize::from(rig.control.view.roll.top - 60)];
    // From column 2's left line + 2, x 56, to 2 px before column 4's, x 68.
    let bright = RollPixel::new(sound_color(bass, 127, true), false);
    assert!(row[18..=30].iter().all(|&color| color == bright));
    assert_eq!([row[17], row[31]], [RollPixel::NONE; 2]);
}

/// The pixels of the row of `pitch`, as ROLL's latest redraw left them.
fn pixels_of(rig: &Rig<'_>, pitch: u8) -> [RollPixel; ROLL_PIXELS] {
    let ShownNotes::Roll(pixels) = &rig.control.shown_notes else {
        panic!("ROLL shows");
    };
    pixels[usize::from(rig.control.view.roll.top - pitch)]
}

/// A note on `entered(0, ..)`'s first tick of `length` ticks with `condition` and `hits`.
fn ratcheted(sound: SoundNumber, pitch: u8, length: u32, condition: u8, hits: u8) -> Note {
    Note {
        length,
        extras: Extras {
            condition,
            hits,
            shape: 0,
        },
        ..entered(0, sound, pitch)
    }
}

#[test]
fn a_ratchet_breaks_into_its_hits_where_they_fit() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    rolled(
        &mut rig,
        &[
            ratcheted(bass, 60, 1_920, 0, 4),
            ratcheted(bass, 61, 480, 0, 4),
            ratcheted(bass, 62, 480, 0, 3),
            ratcheted(bass, 63, 480, 0, 2),
            ratcheted(bass, 64, 480, 1, 1),
        ],
    );
    let bright = RollPixel::new(sound_color(bass, 127, true), false);
    let shown = |pitch| {
        let row = pixels_of(&rig, pitch);
        (0..ROLL_PIXELS)
            .filter(|&x| row[x] != RollPixel::NONE)
            .collect::<Vec<_>>()
    };

    // A 1/4 note of 4 hits starts them 8 px apart from its first pixel, 2: the 7th, 15th and
    // 23rd pixels after it are left out.
    assert_eq!(
        shown(60),
        (2..=30)
            .filter(|x| ![9, 17, 25].contains(x))
            .collect::<Vec<_>>()
    );
    assert!(
        pixels_of(&rig, 60)[2..=8]
            .iter()
            .all(|&pixel| pixel == bright)
    );
    // A 1/16 note of 4 or 3 hits has a hit begin past its block's last pixel, so it stays whole.
    for pitch in [61, 62] {
        assert_eq!(shown(pitch), (2..=6).collect::<Vec<_>>(), "{pitch}");
    }
    // Of 2 hits it breaks once, 3 px after its first pixel.
    assert_eq!(shown(63), [2, 3, 4, 6]);
    // A note with a condition is drawn on rows 3 to 9, and one with 1 hit is whole.
    assert_eq!(shown(64), (2..=6).collect::<Vec<_>>());
    assert!(
        pixels_of(&rig, 64)[2..=6]
            .iter()
            .all(|&pixel| pixel == RollPixel::new(bright.color(), true))
    );
    assert!(pixels_of(&rig, 60).iter().all(|&pixel| !pixel.short()));
}

#[test]
fn a_ratchet_from_before_the_view_breaks_where_its_hits_are() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    // The view starts at the second sixteenth.
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 4 * 480,
    };
    rig.control.view.step_view.first_tick = 480;
    rolled(&mut rig, &[ratcheted(bass, 60, 1_920, 0, 4)]);

    // The note's hits begin at -6, 2, 10 and 18 px from the grid's left line and it ends at 22.
    let row = pixels_of(&rig, 60);
    assert_eq!(
        (0..ROLL_PIXELS)
            .filter(|&x| row[x] != RollPixel::NONE)
            .collect::<Vec<_>>(),
        [
            0, 2, 3, 4, 5, 6, 7, 8, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 21, 22
        ]
    );
}

#[test]
fn the_music_line_moves_at_the_grids_scale() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.menu(0, 1);
    rig.tap(100, Button::Play);
    // 120 BPM: 12.5 samples a tick from PLAY.
    rig.step(7_600);
    assert_eq!(rig.control.player.at(7_600), Some((0, 600)));

    // Column 1 and 120 ticks, 2 px, at 1/16; column 5 at 1/64.
    assert_eq!(rig.control.music_x(7_600), Some(48));
    rig.control.project.tracks[0].set(GRID.id, 120);
    assert_eq!(rig.control.music_x(7_600), Some(78));
}

#[test]
fn a_scale_change_while_following_stays_in_range() {
    // On STEP and on ROLL.
    for screen in [0, 1] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        let syn_1 = rig.synth_on(0);
        let bars = *LENGTHS.last().unwrap();
        on_bars(&mut rig, 0);
        choose(&mut rig, 100, 0, &[Button::Down; 6]);
        choose(&mut rig, 300, 1, &[Button::Down; 12]);
        rig.menu(400, screen);
        rig.step(410);
        assert_eq!(rig.control.project.patterns[0].bars, bars);
        assert_eq!(
            rig.control.project.signature,
            Signature { beats: 16, unit: 4 }
        );
        // A note over each bar and one on its last 1/64T, where the cursor is.
        let notes: Vec<_> = (0..bars)
            .flat_map(|bar| {
                [
                    Note {
                        bar,
                        length: 30_720,
                        ..entered(0, syn_1, 60)
                    },
                    Note {
                        bar,
                        place: 30_640,
                        length: 80,
                        ..entered(0, syn_1, 60)
                    },
                ]
            })
            .collect();
        put(&mut rig, 0, 0, &notes);
        rig.control.view.steps.place = 30_640;
        rig.tap(500, Button::Play);
        rig.press(600, Button::Tempo);

        // 1/16 to 1/64T, then to 1/1, about 12.6 bars apart: 1/64T comes in the last bar.
        for (click, clicks) in (1..).zip([-1; 5].into_iter().chain([1; 12])) {
            let sample = 600 + click * 4_850_000;
            rig.turn(sample, 1, clicks);
            rig.step(sample + 10);

            picture(&rig.control);
            let (first, last) = rig.control.cursor_cells(sample + 10);
            let shown = rig.control.view.step_view.first_tick / rig.control.column();
            assert!(
                shown <= first && last < shown + rig.control.columns(),
                "screen {screen}, grid {}: columns {first} to {last} from {shown}",
                rig.control.grid()
            );
        }
        assert_eq!(rig.control.grid(), 7_680);
    }
}

/// Shows ROLL on T2 and puts its cursor on `pitch` in sixteenth `step` of bar 1.
pub(super) fn at_cell(rig: &mut Rig<'_>, pitch: u8, step: u8) {
    rig.menu(0, 1);
    rig.step(10);
    rig.control.view.roll.pitch = pitch;
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: u16::from(step) * 480,
    };
}

#[test]
fn ok_on_an_empty_roll_cell_adds_a_note_at_its_pitch() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    // Bass's note of another pitch and Sub's of this one leave the cell empty: a cell is a pitch.
    put(&mut rig, 0, 1, &[entered(3, bass, 46), entered(3, sub, 43)]);
    at_cell(&mut rig, 43, 3);

    rig.tap(100, Button::Ok);
    rig.step(110);

    let note = Note {
        bar: 0,
        place: 1_440,
        length: 480,
        sound: bass,
        pitch: 43,
        velocity: 127,
        curve: None,
        extras: Extras::NEW,
    };
    let notes = notes_in(&rig, rig.control.track_tree());
    assert_eq!(notes.len(), 3);
    assert!(notes.contains(&note));
    assert_eq!(count(&rig, bass), 2);
    assert_eq!(versions(&mut rig).len(), 1);

    // In KEYS mode the last key played, D4 on pad 3, does not change the pitch.
    rig.tap(200, Button::PadsKeys);
    hit(&mut rig, 210, 2);
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 4 * 480,
    };
    rig.tap(300, Button::Ok);
    rig.step(310);
    assert!(notes_in(&rig, rig.control.track_tree()).contains(&entered(4, bass, 43)));
    assert_eq!(count(&rig, bass), 3);
}

#[test]
fn ok_on_a_cell_with_the_sounds_notes_removes_those_of_its_pitch_only() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    // The note starts at place 1_500, inside sixteenth 3.
    let note = Note {
        place: 1_500,
        ..entered(3, bass, 43)
    };
    let others = [entered(3, bass, 46), entered(3, sub, 43)];
    put(&mut rig, 0, 1, &[note, others[0], others[1]]);
    at_cell(&mut rig, 43, 3);

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(notes_in(&rig, rig.control.track_tree()), others);
    assert_eq!(versions(&mut rig).len(), 1);
}

#[test]
fn cancel_on_roll_removes_the_sounds_notes_of_its_pitch_only() {
    let queue = Queue::new();
    let (mut rig, [bass, sub, _]) = on_t2(&queue);
    put(
        &mut rig,
        0,
        1,
        &[
            entered(3, bass, 43),
            entered(3, bass, 46),
            entered(3, sub, 43),
        ],
    );
    at_cell(&mut rig, 43, 3);

    rig.tap(100, Button::Cancel);
    rig.step(110);

    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(3, bass, 46), entered(3, sub, 43)]
    );
    assert_eq!(count(&rig, bass), 1);
    assert_eq!(count(&rig, sub), 1);
    assert_eq!(versions(&mut rig).len(), 1);

    // It acts on the cell it showed at its press: bar 2 starts at sample 96,100, so CANCEL goes
    // down in bar 1 and up in bar 2.
    let queue = Queue::new();
    let mut rig = playing_4_bars(&queue);
    let syn_1 = rig.synth_on(0);
    let in_bar_2 = Note {
        bar: 1,
        ..entered(0, syn_1, 60)
    };
    put(
        &mut rig,
        0,
        0,
        &[entered(0, syn_1, 60), entered(0, syn_1, 62), in_bar_2],
    );
    rig.menu(120, 1);
    rig.step(130);
    rig.control.view.roll.pitch = 60;

    rig.press(96_000, Button::Cancel);
    rig.let_go(96_200, Button::Cancel);
    rig.step(96_300);

    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(0, syn_1, 62), in_bar_2]
    );
}

#[test]
fn ok_and_cancel_do_nothing_on_roll_with_an_empty_pad() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(&mut rig, 0, 1, &[entered(3, bass, 43)]);
    at_cell(&mut rig, 43, 4);
    hit(&mut rig, 50, 11);
    assert_eq!(rig.track().selected_sound, None);
    let before = rig.control.track_tree();

    // OK on an empty cell and CANCEL on the cell with the note.
    rig.tap(100, Button::Ok);
    rig.step(110);
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 3 * 480,
    };
    rig.tap(200, Button::Cancel);
    rig.step(210);

    assert_eq!(rig.control.track_tree(), before);
    assert_eq!(count(&rig, bass), 1);
    assert_eq!(rig.control.message, None);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn shift_cancel_is_taken_on_roll() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(&mut rig, 0, 1, &[entered(3, bass, 43)]);
    at_cell(&mut rig, 43, 3);

    // SHIFT + CANCEL undoes at its press, whichever button goes up first, and a note put by hand
    // is no action: there is nothing to undo.
    rig.press(100, Button::Shift);
    rig.tap(110, Button::Cancel);
    rig.let_go(120, Button::Shift);
    rig.press(200, Button::Shift);
    rig.press(210, Button::Cancel);
    rig.let_go(220, Button::Shift);
    rig.let_go(230, Button::Cancel);
    rig.step(300);
    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(3, bass, 43)]
    );
    assert_eq!(versions(&mut rig), []);

    // It still closes a picker.
    rig.tap(400, Button::Push(0));
    rig.step(405);
    assert!(rig.control.view.picker.is_some());
    rig.press(410, Button::Shift);
    rig.tap(420, Button::Cancel);
    rig.let_go(430, Button::Shift);
    rig.step(500);
    assert!(rig.control.view.picker.is_none());
    assert_eq!(
        notes_in(&rig, rig.control.track_tree()),
        [entered(3, bass, 43)]
    );
}

#[test]
fn ok_on_roll_under_the_reserve_says_not_enough_memory() {
    let queue = Queue::new();
    let (mut rig, [bass, ..]) = on_t2(&queue);
    put(&mut rig, 0, 1, &[entered(4, bass, 43)]);
    at_cell(&mut rig, 43, 2);
    fill_until(&rig, RESERVE - 1);
    let before = rig.control.track_tree();

    rig.tap(100, Button::Ok);
    rig.step(110);

    assert_eq!(rig.control.track_tree(), before);
    assert_eq!(count(&rig, bass), 1);
    assert_eq!(versions(&mut rig), []);
    let message = rig.control.message.unwrap();
    assert_eq!(message.text.as_str(), "Not enough memory");
    assert_eq!(message.color, RECORD);

    // A removal may use the reserve.
    rig.control.view.steps = StepCursor {
        bar: 0,
        place: 4 * 480,
    };
    rig.tap(200, Button::Cancel);
    rig.step(210);
    assert_eq!(notes_in(&rig, rig.control.track_tree()), []);
    assert_eq!(count(&rig, bass), 0);
    assert_eq!(versions(&mut rig).len(), 1);
}
