//! The last four lines of the cell's context menu, Condition, Ratchet, Shape and Nudge, which
//! change the step extras of the cell's notes, and - and + under held steps, which nudge theirs
//! (Groove "Step extras").

use super::context_menu::menu_shows;
use super::copy::shift_copy;
use super::pattern::{entered, notes_in, put, versions};
use super::region::copy_over;
use super::roll::taps;
use super::step_view::note_strip;
use super::timing::strip_shows;
use super::undo::shift_cancel;
use super::*;
use crate::extras::Extras;
use crate::param::GRID;
use crate::project::Signature;
use crate::store::note::Note;

/// The strip of a note as a tap enters it: C4 at 127, a sixteenth long, where it lay.
fn new_strip() -> [Option<ItemView<'static>>; 4] {
    note_strip(
        ("C4", Bar::Fill(60, 127)),
        ("127", Bar::Fill(127, 127)),
        "1/16",
        "+0",
    )
}

/// The last four lines of a cell's menu, which no encoder holds.
pub(super) fn extras_lines<'a>(
    condition: &'a str,
    ratchet: (&'a str, Bar),
    shape: &'a str,
    nudge: &'a str,
) -> [ItemView<'a>; 4] {
    [
        ("Condition", (condition, Bar::Track)),
        ("Ratchet", ratchet),
        ("Shape", (shape, Bar::Track)),
        ("Nudge", (nudge, Bar::Track)),
    ]
    .map(|(name, (value, bar))| ItemView {
        encoder: None,
        name,
        value,
        bar,
        alert: false,
    })
}

/// The eight lines of a cell's menu: `strip`, then `extras`.
pub(super) fn cell_lines<'a>(
    strip: [Option<ItemView<'a>>; 4],
    extras: [ItemView<'a>; 4],
) -> [ItemView<'a>; 8] {
    core::array::from_fn(|line| match line.checked_sub(4) {
        None => strip[line].unwrap(),
        Some(line) => extras[line],
    })
}

/// A single note's hits, which fill Ratchet's bar by their number in 8.
fn hits(written: &str, hits: u64) -> (&str, Bar) {
    (written, Bar::Fill(hits, 8))
}

/// The notes of the current track.
fn notes(rig: &Rig<'_>) -> Vec<Note> {
    notes_in(rig, rig.control.track_tree())
}

/// The extras of the current track's notes.
fn extras(rig: &Rig<'_>) -> Vec<Extras> {
    notes(rig).iter().map(|note| note.extras).collect()
}

/// A new project on T1's STEP with Syn 1 on pad 1 and its chord of a note of each of `extras` in
/// the cursor's cell, from C4 up a semitone each, whose menu is open, stepped past sample 200.
fn opened<'a>(queue: &'a Queue<Message, MESSAGE_QUEUE>, extras: &[Extras]) -> Rig<'a> {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let notes: Vec<Note> = (60..)
        .zip(extras)
        .map(|(pitch, &extras)| Note {
            extras,
            ..entered(0, syn_1, pitch)
        })
        .collect();
    put(&mut rig, 0, 0, &notes);
    rig.tap(100, Button::Ok);
    rig.step(200);
    rig
}

/// Whether the menu of a cell as `opened` makes it, of one note or two, shows these extras and
/// Nudge at "+0", with the cursor on line `cursor`.
fn extras_show(
    rig: &Rig<'_>,
    condition: &str,
    ratchet: (&str, Bar),
    shape: &str,
    cursor: i32,
) -> bool {
    let mut strip = new_strip();
    if notes(rig).len() == 2 {
        strip[0] = Some(ItemView {
            value: "C4–C#4",
            bar: Bar::Track,
            ..strip[0].unwrap()
        });
    }
    menu_shows(
        rig,
        &cell_lines(strip, extras_lines(condition, ratchet, shape, "+0")),
        cursor,
    )
}

#[test]
fn condition_moves_through_its_list_and_stops_at_its_ends() {
    let queue = Queue::new();
    let mut rig = opened(&queue, &[Extras::NEW]);
    let condition = |rig: &Rig<'_>| extras(rig)[0].condition;
    let at = taps(&mut rig, 300, Button::Down, false, 4);

    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert!(extras_show(&rig, "1:2", hits("1", 1), "–", 4));
    assert_eq!(condition(&rig), 1);

    let at = taps(&mut rig, at, Button::Plus, false, 2);
    assert!(extras_show(&rig, "1:3", hits("1", 1), "–", 4));
    assert_eq!(condition(&rig), 3);

    let at = taps(&mut rig, at, Button::Plus, false, 100);
    assert!(extras_show(&rig, "10%", hits("1", 1), "–", 4));
    assert_eq!(condition(&rig), 40);
    // Room in the version queue for the way back.
    versions(&mut rig);

    taps(&mut rig, at, Button::Minus, false, 100);
    assert!(extras_show(&rig, "Always", hits("1", 1), "–", 4));
    assert_eq!(condition(&rig), 0);
}

#[test]
fn ratchet_runs_from_1_to_8_and_shape_shows_once_a_note_has_hits() {
    let queue = Queue::new();
    let mut rig = opened(&queue, &[Extras::NEW]);
    let shown =
        |rig: &Rig<'_>, ratchet, shape, cursor| extras_show(rig, "Always", ratchet, shape, cursor);
    let at = taps(&mut rig, 300, Button::Down, false, 5);

    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert!(shown(&rig, hits("2", 2), "Flat", 5));
    let at = taps(&mut rig, at, Button::Down, false, 1);
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert!(shown(&rig, hits("2", 2), "Rising", 6));
    let at = taps(&mut rig, at, Button::Plus, false, 5);
    assert!(shown(&rig, hits("2", 2), "Falling", 6));
    let at = taps(&mut rig, at, Button::Up, false, 1);
    let at = taps(&mut rig, at, Button::Plus, false, 20);
    assert!(shown(&rig, hits("8", 8), "Falling", 5));
    assert_eq!(
        extras(&rig),
        [Extras {
            condition: 0,
            hits: 8,
            shape: 2
        }]
    );

    let at = taps(&mut rig, at, Button::Minus, false, 20);
    assert!(shown(&rig, hits("1", 1), "–", 5));
    versions(&mut rig);

    // Every note plays 1 hit, so Shape does nothing.
    let at = taps(&mut rig, at, Button::Down, false, 1);
    taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(
        extras(&rig),
        [Extras {
            condition: 0,
            hits: 1,
            shape: 2
        }]
    );
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn differing_values_move_by_the_same_amount() {
    let queue = Queue::new();
    let mut rig = opened(
        &queue,
        &[
            Extras::NEW,
            Extras {
                condition: 1,
                ..Extras::NEW
            },
        ],
    );
    let conditions =
        |rig: &Rig<'_>| -> Vec<u8> { extras(rig).iter().map(|extras| extras.condition).collect() };
    let at = taps(&mut rig, 300, Button::Down, false, 4);
    assert!(extras_show(&rig, "Always–1:2", hits("1", 1), "–", 4));

    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert!(extras_show(&rig, "1:2–2:2", hits("1", 1), "–", 4));
    assert_eq!(conditions(&rig), [1, 2]);

    // Each stops at Always.
    taps(&mut rig, at, Button::Minus, false, 5);
    assert!(extras_show(&rig, "Always", hits("1", 1), "–", 4));
    assert_eq!(conditions(&rig), [0, 0]);

    // Ratchets 2 and 3, each stopping at 8.
    let queue = Queue::new();
    let mut rig = opened(
        &queue,
        &[2, 3].map(|hits| Extras {
            hits,
            ..Extras::NEW
        }),
    );
    let at = taps(&mut rig, 300, Button::Down, false, 5);
    assert!(extras_show(&rig, "Always", ("2–3", Bar::Track), "Flat", 5));

    taps(&mut rig, at, Button::Plus, false, 6);
    assert!(extras_show(&rig, "Always", hits("8", 8), "Flat", 5));
    assert_eq!(
        extras(&rig)
            .iter()
            .map(|extras| extras.hits)
            .collect::<Vec<_>>(),
        [8, 8]
    );

    // Shape shows the shapes of the notes with hits alone.
    let queue = Queue::new();
    let rig = opened(
        &queue,
        &[
            Extras::NEW,
            Extras {
                condition: 0,
                hits: 3,
                shape: 1,
            },
        ],
    );
    assert!(extras_show(
        &rig,
        "Always",
        ("1–3", Bar::Track),
        "Rising",
        0
    ));
}

/// The lowest and the highest nudge of the edited notes.
fn nudge(rig: &Rig<'_>) -> Option<(i32, i32)> {
    rig.control.held_values.map(|held| held.nudge)
}

/// Where the current track's notes start, in ticks from the pattern's start at 4/4.
fn starts(rig: &Rig<'_>) -> Vec<u32> {
    notes(rig)
        .iter()
        .map(|note| u32::from(note.bar) * 7_680 + u32::from(note.place))
        .collect()
}

/// A new project on T1's STEP with Syn 1 on pad 1 and its notes at these places of bar 1 and
/// pitches, step `step` held, stepped past sample 200.
fn nudging<'a>(queue: &'a Queue<Message, MESSAGE_QUEUE>, notes: &[(u16, u8)], step: u8) -> Rig<'a> {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let notes: Vec<Note> = notes
        .iter()
        .map(|&(place, pitch)| Note {
            place,
            ..entered(0, syn_1, pitch)
        })
        .collect();
    put(&mut rig, 0, 0, &notes);
    rig.press(100, Button::Step(step));
    rig.step(200);
    rig
}

#[test]
fn minus_and_plus_under_a_held_step_nudge_its_notes() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(1_920, 60)], 4);

    let at = taps(&mut rig, 300, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [1_930]);
    assert_eq!(nudge(&rig), Some((10, 10)));

    let at = taps(&mut rig, at, Button::Minus, true, 1);
    assert_eq!(starts(&rig), [1_929]);
    assert_eq!(nudge(&rig), Some((9, 9)));

    assert!(strip_shows(&rig.control, &new_strip()));

    // On POOL too.
    rig.menu(at, 5);
    taps(&mut rig, at + 10, Button::Plus, false, 1);
    assert_eq!(rig.control.view.screen, view::Screen::Pool);
    assert_eq!(starts(&rig), [1_939]);
}

#[test]
fn a_note_nudged_before_its_step_belongs_to_the_step_before() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(1_920, 60)], 4);

    let at = taps(&mut rig, 300, Button::Minus, false, 2);
    assert_eq!(starts(&rig), [1_900]);
    assert_eq!(nudge(&rig), Some((-20, -20)));
    assert!(rig.lit().contains(&step(3)));
    assert!(!rig.lit().contains(&step(4)));
    assert!(strip_shows(&rig.control, &new_strip()));

    // The held step still edits it.
    taps(&mut rig, at, Button::Plus, false, 3);
    assert_eq!(starts(&rig), [1_930]);
}

#[test]
fn nudge_stops_at_the_patterns_first_and_last_tick() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(0, 60)], 0);
    taps(&mut rig, 300, Button::Minus, false, 1);
    assert_eq!(starts(&rig), [0]);
    assert_eq!(versions(&mut rig), []);

    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(7_675, 60)], 15);
    let at = taps(&mut rig, 300, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [7_679]);
    assert_eq!(nudge(&rig), Some((4, 4)));
    versions(&mut rig);

    taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [7_679]);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn nudge_crosses_a_bar_line() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(7_675, 60)], 15);
    rig.control.project.patterns[0].bars = 2;

    taps(&mut rig, 300, Button::Plus, false, 2);
    let note = notes(&rig)[0];
    assert_eq!((note.bar, note.place), (1, 15));
    assert_eq!(nudge(&rig), Some((20, 20)));
}

#[test]
fn nudge_hops_over_a_taken_tick() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(1_910, 60), (1_920, 60)], 3);

    taps(&mut rig, 300, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [1_920, 1_921]);
    assert_eq!(nudge(&rig), Some((11, 11)));
}

#[test]
fn a_held_step_at_the_patterns_start_keeps_its_notes_nudged_back() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(100, 60), (300, 64)], 0);

    let at = taps(&mut rig, 300, Button::Minus, false, 10);
    assert_eq!(starts(&rig), [0, 200]);
    assert_eq!(nudge(&rig), Some((-100, -100)));

    taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [10, 210]);
}

#[test]
fn the_menu_nudges_its_cell_and_the_cursor_stays() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = rig.synth_on(0);
    put(&mut rig, 0, 0, &[entered(4, syn_1, 60)]);
    rig.control.view.steps.place = 1_920;
    rig.tap(100, Button::Ok);
    rig.step(200);
    let at = taps(&mut rig, 300, Button::Down, false, 7);

    let at = taps(&mut rig, at, Button::Minus, false, 1);
    assert_eq!(starts(&rig), [1_910]);
    assert!(menu_shows(
        &rig,
        &cell_lines(
            new_strip(),
            extras_lines("Always", hits("1", 1), "–", "\u{2212}10")
        ),
        7
    ));
    assert_eq!(
        rig.control.view.steps,
        view::StepCursor {
            bar: 0,
            place: 1_920
        }
    );

    let at = taps(&mut rig, at, Button::Minus, false, 1);
    assert_eq!(starts(&rig), [1_900]);

    let at = taps(&mut rig, at, Button::Plus, false, 3);
    assert_eq!(starts(&rig), [1_930]);

    // The edit goes on from its first tree, where the notes still lie on the grid step.
    taps(&mut rig, at, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [1_940]);
}

#[test]
fn position_after_a_nudge_keeps_the_notes_inside_the_pattern() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(6_720, 60)], 14);
    let at = taps(&mut rig, 300, Button::Plus, false, 45);
    // Room in the version queue for the rest.
    versions(&mut rig);
    let at = taps(&mut rig, at, Button::Plus, false, 50);
    assert_eq!(starts(&rig), [7_670]);
    versions(&mut rig);

    // A grid step on would take it into a second bar.
    rig.turn(at, 3, 1);
    rig.step(at + 10);
    assert_eq!(starts(&rig), [7_670]);
    assert_eq!(versions(&mut rig), []);

    // A grid step back would take it before the first tick.
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(480, 60)], 1);
    let at = taps(&mut rig, 300, Button::Minus, false, 1);
    assert_eq!(starts(&rig), [470]);
    versions(&mut rig);

    rig.turn(at, 3, -1);
    rig.step(at + 10);
    assert_eq!(starts(&rig), [470]);
    assert_eq!(versions(&mut rig), []);
}

#[test]
fn a_nudge_leaves_position_at_plus_0_for_steps_pressed_later() {
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(1_920, 60), (3_840, 60)], 4);
    let at = taps(&mut rig, 300, Button::Minus, false, 1);

    // Step 9 joins, so the next edit starts from the nudged place.
    rig.press(at, Button::Step(8));
    rig.step(at + 10);
    assert_eq!(nudge(&rig), Some((-10, 0)));
    assert!(strip_shows(&rig.control, &new_strip()));
}

#[test]
fn position_moves_a_nudged_note_with_its_step_after_another_sound_joins() {
    // Nudged back off a bar's first tick into the short last cell of the bar before, and nudged
    // on in a bar of one cell: pad 2 starts a new edit, whose POSITION still counts from the step.
    for (beats, unit, grid, step, nudge, lands) in [
        (7, 8, 640, 0, Button::Minus, (1, 630)),
        (4, 4, 7_680, 15, Button::Plus, (2, 7_210)),
    ] {
        let queue = Queue::new();
        let mut rig = Rig::new(&queue);
        let syn_1 = rig.synth_on(0);
        rig.synth_on(1);
        rig.control.project.tracks[0].set(GRID.id, grid);
        rig.control.project.patterns[0].bars = 3;
        rig.control.project.signature = Signature { beats, unit };
        put(
            &mut rig,
            0,
            0,
            &[Note {
                bar: 1,
                ..entered(step, syn_1, 60)
            }],
        );
        rig.control.view.steps = view::StepCursor { bar: 1, place: 0 };
        rig.press(100, Button::Step(step as u8));
        let at = taps(&mut rig, 200, nudge, false, 1);
        rig.hit(at, 1, 100);
        rig.release(at + 10, 1);
        rig.turn(at + 20, 3, 1);
        rig.step(at + 30);

        let moved: Vec<_> = notes(&rig)
            .iter()
            .filter(|note| note.sound == syn_1)
            .map(|note| (note.bar, note.place))
            .collect();
        assert_eq!(moved, [lands], "{beats}/{unit} at {grid}");
    }
}

#[test]
fn notes_nudged_by_different_ticks_hop_over_the_tick_they_would_meet_on() {
    // At 7/8 and 1/8T the cell at 6,400 is short. Step 14's note, nudged from it to 6,280, and step
    // 13's at 5,960 would both move on to 6,600.
    let queue = Queue::new();
    let mut rig = nudging(&queue, &[(5_960, 60), (6_400, 60)], 13);
    rig.control.project.tracks[0].set(GRID.id, 640);
    rig.control.project.patterns[0].bars = 2;
    rig.control.project.signature = Signature { beats: 7, unit: 8 };
    let at = taps(&mut rig, 300, Button::Minus, false, 12);
    rig.press(at, Button::Step(12));
    rig.turn(at + 10, 3, 1);
    rig.step(at + 20);

    assert_eq!(
        notes(&rig)
            .iter()
            .map(|note| (note.bar, note.place))
            .collect::<Vec<_>>(),
        [(1, 200), (1, 520)]
    );
}

#[test]
fn notes_past_a_shortened_end_under_a_held_step_stay_where_they_are() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = rig.synth_on(0);
    put(
        &mut rig,
        0,
        0,
        &[
            entered(15, syn_1, 60),
            Note {
                bar: 1,
                place: 5,
                ..entered(0, syn_1, 60)
            },
        ],
    );
    rig.control.project.patterns[0].bars = 2;
    rig.press(100, Button::Step(15));
    let at = taps(&mut rig, 200, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [7_210, 7_685]);

    // A shorter length whose removal has not reached the track yet, and a new edit whose step's
    // ticks reach the note past the end.
    rig.control.project.patterns[0].bars = 1;
    rig.press(at, Button::Step(0));
    rig.step(at + 10);
    let at = taps(&mut rig, at + 20, Button::Plus, false, 1);
    assert_eq!(starts(&rig), [7_210, 7_685]);

    // It does not stop PITCH, which moves no note in time.
    rig.turn(at, 0, 1);
    rig.step(at + 10);
    assert_eq!(
        notes(&rig)
            .iter()
            .map(|note| note.pitch)
            .collect::<Vec<_>>(),
        [61, 61]
    );
}

#[test]
fn extras_travel_with_copy_paste_and_undo() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = rig.synth_on(0);
    rig.tap(10, Button::Step(0));
    let mut at = 100;
    for (button, times) in [
        (Button::Ok, 1),
        (Button::Down, 4),
        (Button::Plus, 1),
        (Button::Down, 1),
        (Button::Plus, 2),
        (Button::Down, 1),
        (Button::Plus, 1),
        (Button::Cancel, 1),
    ] {
        at = taps(&mut rig, at, button, false, times);
    }
    let made = Note {
        extras: Extras {
            condition: 1,
            hits: 3,
            shape: 1,
        },
        ..entered(0, syn_1, 60)
    };
    assert_eq!(notes(&rig), [made]);

    // Undo takes the values back and a second press puts them back.
    shift_cancel(&mut rig, 300);
    assert_eq!(notes(&rig), [entered(0, syn_1, 60)]);
    shift_cancel(&mut rig, 400);
    assert_eq!(notes(&rig), [made]);

    // Beat 1 copied and pasted on step 9, once the versions' reports let the paste build.
    for version in versions(&mut rig) {
        rig.applied(version.number, 450);
    }
    copy_over(&mut rig, 500, &[Button::Right, Button::Left]);
    rig.control.view.steps.place = 8 * 480;
    shift_copy(&mut rig, 600);
    assert_eq!(
        notes(&rig),
        [
            made,
            Note {
                place: 8 * 480,
                ..made
            }
        ]
    );

    shift_cancel(&mut rig, 700);
    assert_eq!(notes(&rig), [made]);
}

/// A new project with Syn 1's note in step 1 at 1:2 and the empty pad 2 selected, PLAY pressed at
/// 9,600: a pass every 96,000 samples from there, where the note starts.
fn playing_1_of_2(queue: &Queue<Message, MESSAGE_QUEUE>) -> Rig<'_> {
    let mut rig = Rig::new(queue);
    rig.synth_on(0);
    rig.tap(10, Button::Step(0));
    let at = taps(&mut rig, 100, Button::Ok, false, 1);
    let at = taps(&mut rig, at, Button::Down, false, 4);
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    taps(&mut rig, at, Button::Cancel, false, 1);
    rig.hit(200, 1, 100);
    rig.release(210, 1);
    rig.tap(9_600, Button::Play);
    rig
}

#[test]
fn a_pad_lights_only_on_the_times_its_note_plays() {
    let queue = Queue::new();
    let mut rig = playing_1_of_2(&queue);

    for (pass, lit) in [(0, true), (1, false), (2, true)] {
        rig.step(9_601 + pass * 96_000);
        assert_eq!(rig.lit().contains(&pad(0)), lit, "time {}", pass + 1);
    }
}

#[test]
fn a_jump_carries_the_count_of_its_press() {
    let queue = Queue::new();
    let mut rig = playing_1_of_2(&queue);
    rig.step(110_000);
    rig.sent();

    // SHIFT + PLAY in time 2 jumps to bar 1's start at the press, still time 2.
    rig.press(110_000, Button::Shift);
    rig.tap(110_010, Button::Play);
    rig.let_go(110_020, Button::Shift);
    rig.step(110_100);

    assert!(
        rig.sent()
            .iter()
            .any(|message| matches!(message.kind, MessageKind::Play { times: 2, .. }))
    );
    assert!(!rig.lit().contains(&pad(0)));
    rig.step(110_011 + 96_000);
    assert!(rig.lit().contains(&pad(0)));
}
