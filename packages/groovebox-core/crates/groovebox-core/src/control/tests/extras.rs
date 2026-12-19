//! The NOTE strip's and the NOTE panel's second page: PAGE flips them from Pitch, Velocity, Length
//! and Position to Condition, Ratchet, Shape and Nudge, which change the step extras of the held
//! steps' or the panel's notes (Groove "Step extras").

use super::copy::shift_copy;
use super::panel::panel_shows;
use super::pattern::{entered, notes_in, put, versions};
use super::region::copy_over;
use super::roll::taps;
use super::step_view::note_strip;
use super::timing::strip_shows;
use super::undo::shift_cancel;
use super::*;
use crate::extras::Extras;
use crate::store::note::Note;

/// The first page of a note as a tap enters it: C4 at 127, a sixteenth long, where it lay.
fn first_page() -> [Option<ItemView<'static>>; 4] {
    note_strip(
        ("C4", Bar::Fill(60, 127)),
        ("127", Bar::Fill(127, 127)),
        "1/16",
        "+0",
    )
}

/// The second page: Condition, Ratchet and Shape as given, and Nudge at "+0".
fn second_page<'a>(
    condition: &'a str,
    ratchet: (&'a str, Bar),
    shape: &'a str,
) -> [Option<ItemView<'a>>; 4] {
    let mut encoder = 0;
    [
        ("Condition", (condition, Bar::Track)),
        ("Ratchet", ratchet),
        ("Shape", (shape, Bar::Track)),
        ("Nudge", ("+0", Bar::Track)),
    ]
    .map(|(name, (value, bar))| {
        encoder += 1;
        Some(ItemView {
            encoder: Some(encoder),
            name,
            value,
            bar,
            alert: false,
        })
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

/// A new project on T1's STEP with Syn 1 on pad 1 and its notes at C4 of `extras` on steps 1, 5, 9
/// and on, each held, and the second page shown, stepped past sample 200.
fn held<'a>(queue: &'a Queue<Message, MESSAGE_QUEUE>, extras: &[Extras]) -> Rig<'a> {
    let mut rig = Rig::new(queue);
    let syn_1 = rig.synth_on(0);
    let notes: Vec<Note> = (0..)
        .zip(extras)
        .map(|(step, &extras)| Note {
            extras,
            ..entered(step * 4, syn_1, 60)
        })
        .collect();
    put(&mut rig, 0, 0, &notes);
    for step in 0..extras.len() as u8 {
        rig.press(100 + u64::from(step), Button::Step(step * 4));
    }
    rig.tap(150, Button::Page);
    rig.step(200);
    rig
}

#[test]
fn page_flips_a_held_steps_strip_to_its_second_page() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.tap(10, Button::Step(0));
    rig.press(100, Button::Step(0));
    rig.step(110);
    assert!(strip_shows(&rig.control, &first_page()));

    rig.press(200, Button::Page);
    rig.step(210);
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", hits("1", 1), "–")
    ));
    assert!(rig.control.tiles().is_none());
    // A step pressed meanwhile joins the held ones.
    rig.press(220, Button::Step(4));
    rig.step(230);
    assert_eq!(
        rig.control
            .held_steps()
            .map(|(step, _)| step)
            .collect::<Vec<_>>(),
        [0, 4]
    );
    rig.let_go(300, Button::Page);

    rig.tap(400, Button::Page);
    rig.step(410);
    assert!(strip_shows(&rig.control, &first_page()));

    // The page used last shows for the next held step.
    rig.tap(500, Button::Page);
    rig.let_go(600, Button::Step(0));
    rig.let_go(600, Button::Step(4));
    rig.press(30_000, Button::Step(0));
    rig.step(30_010);
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", hits("1", 1), "–")
    ));
    rig.let_go(30_000 + HOLD, Button::Step(0));

    // On SOUND, where PAGE alone shows its pages' tiles.
    rig.menu(60_000, 2);
    rig.press(60_100, Button::Step(0));
    rig.press(60_200, Button::Page);
    rig.step(60_210);
    assert_eq!(rig.control.view.screen, view::Screen::Sound);
    assert!(rig.control.tiles().is_none());
    assert!(strip_shows(&rig.control, &first_page()));
}

#[test]
fn condition_moves_through_its_list_and_stops_at_its_ends() {
    let queue = Queue::new();
    let mut rig = held(&queue, &[Extras::NEW]);
    let condition = |rig: &Rig<'_>| extras(rig)[0].condition;

    rig.turn(300, 0, 1);
    rig.step(310);
    assert!(strip_shows(
        &rig.control,
        &second_page("1:2", hits("1", 1), "–")
    ));
    assert_eq!(condition(&rig), 1);

    rig.turn(400, 0, 2);
    rig.step(410);
    assert!(strip_shows(
        &rig.control,
        &second_page("1:3", hits("1", 1), "–")
    ));
    assert_eq!(condition(&rig), 3);

    rig.turn(500, 0, 100);
    rig.step(510);
    assert!(strip_shows(
        &rig.control,
        &second_page("10%", hits("1", 1), "–")
    ));
    assert_eq!(condition(&rig), 40);

    rig.turn(600, 0, -100);
    rig.step(610);
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", hits("1", 1), "–")
    ));
    assert_eq!(condition(&rig), 0);
}

#[test]
fn ratchet_runs_from_1_to_8_and_shape_shows_once_a_note_has_hits() {
    let queue = Queue::new();
    let mut rig = held(&queue, &[Extras::NEW]);
    let shown = |rig: &Rig<'_>, ratchet, shape| {
        strip_shows(&rig.control, &second_page("Always", ratchet, shape))
    };

    rig.turn(300, 1, 1);
    rig.step(310);
    assert!(shown(&rig, hits("2", 2), "Flat"));
    rig.turn(400, 2, 1);
    rig.step(410);
    assert!(shown(&rig, hits("2", 2), "Rising"));
    rig.turn(500, 2, 5);
    rig.step(510);
    assert!(shown(&rig, hits("2", 2), "Falling"));
    rig.turn(600, 1, 20);
    rig.step(610);
    assert!(shown(&rig, hits("8", 8), "Falling"));
    assert_eq!(
        extras(&rig),
        [Extras {
            condition: 0,
            hits: 8,
            shape: 2
        }]
    );

    rig.turn(700, 1, -20);
    rig.step(710);
    assert!(shown(&rig, hits("1", 1), "–"));
    versions(&mut rig);

    // Every note plays 1 hit, so Shape does nothing.
    rig.turn(800, 2, 1);
    rig.step(810);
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
    let mut rig = held(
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
    assert!(strip_shows(
        &rig.control,
        &second_page("Always–1:2", hits("1", 1), "–")
    ));

    rig.turn(300, 0, 1);
    rig.step(310);
    assert!(strip_shows(
        &rig.control,
        &second_page("1:2–2:2", hits("1", 1), "–")
    ));
    assert_eq!(conditions(&rig), [1, 2]);

    // Each stops at Always.
    rig.turn(400, 0, -5);
    rig.step(410);
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", hits("1", 1), "–")
    ));
    assert_eq!(conditions(&rig), [0, 0]);

    // Ratchets 2 and 3, each stopping at 8.
    let queue = Queue::new();
    let mut rig = held(
        &queue,
        &[2, 3].map(|hits| Extras {
            hits,
            ..Extras::NEW
        }),
    );
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", ("2–3", Bar::Track), "Flat")
    ));

    rig.turn(300, 1, 6);
    rig.step(310);
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", hits("8", 8), "Flat")
    ));
    assert_eq!(
        extras(&rig)
            .iter()
            .map(|extras| extras.hits)
            .collect::<Vec<_>>(),
        [8, 8]
    );

    // Shape shows the shapes of the notes with hits alone.
    let queue = Queue::new();
    let rig = held(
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
    assert!(strip_shows(
        &rig.control,
        &second_page("Always", ("1–3", Bar::Track), "Rising")
    ));
}

#[test]
fn the_panel_flips_between_the_same_two_pages() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    rig.synth_on(0);
    rig.tap(10, Button::Step(0));

    rig.tap(100, Button::Ok);
    rig.step(110);
    assert!(panel_shows(&rig, &first_page(), 0));

    rig.tap(200, Button::Page);
    rig.step(210);
    assert!(panel_shows(
        &rig,
        &second_page("Always", hits("1", 1), "–"),
        0
    ));

    let at = taps(&mut rig, 300, Button::Down, false, 4);
    assert!(panel_shows(
        &rig,
        &second_page("Always", hits("1", 1), "–"),
        3
    ));

    let at = taps(&mut rig, at, Button::Up, false, 3);
    let at = taps(&mut rig, at, Button::Plus, false, 1);
    assert!(panel_shows(&rig, &second_page("1:2", hits("1", 1), "–"), 0));

    // The cursor keeps its row: from Nudge to Position.
    let at = taps(&mut rig, at, Button::Down, false, 3);
    let at = taps(&mut rig, at, Button::Page, false, 1);
    assert!(panel_shows(&rig, &first_page(), 3));

    // It opens again on the page used last.
    let at = taps(&mut rig, at, Button::Cancel, false, 1);
    assert_eq!(rig.control.view.note_panel, None);
    taps(&mut rig, at, Button::Ok, false, 1);
    assert!(panel_shows(&rig, &first_page(), 0));
}

#[test]
fn extras_travel_with_copy_paste_and_undo() {
    let queue = Queue::new();
    let mut rig = Rig::new(&queue);
    let syn_1 = rig.synth_on(0);
    rig.tap(10, Button::Step(0));
    rig.press(100, Button::Step(0));
    rig.tap(110, Button::Page);
    rig.turn(120, 0, 1);
    rig.turn(130, 1, 2);
    rig.turn(140, 2, 1);
    rig.let_go(150, Button::Step(0));
    rig.step(200);
    let made = Note {
        extras: Extras {
            condition: 1,
            hits: 3,
            shape: 1,
        },
        ..entered(0, syn_1, 60)
    };
    assert_eq!(notes(&rig), [made]);

    // Undo takes the turns back and a second press puts them back.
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
