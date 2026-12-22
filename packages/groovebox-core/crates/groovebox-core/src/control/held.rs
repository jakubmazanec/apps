//! Held steps and the NOTE strip, whose encoders change the pitch, velocity, length and position
//! of the selected sound's notes in the held steps' sixteenths. A pad or key hit adds a sound or
//! pitch to the held steps or removes it from them. The cell's context menu changes the same four
//! values of the notes in its cell (Workflow B). It also changes the notes' condition, hits and
//! shape and nudges them by ticks, as - and + nudge the held steps' notes (Groove).

use super::Control;
use super::clipboard::key_at;
use super::context_menu::ContextMenu;
use super::pages::ItemKind;
use super::step_view::{grid_index, moved};
use super::steps::{grid_keys, is_of, sixteenth};
use super::view::StepCursor;
use crate::extras::{CONDITIONS, Extras, SHAPES};
use crate::input::{Button, STEPS};
use crate::keys::Chord;
use crate::message::{VERSION_QUEUE, Version};
use crate::palette::RECORD;
use crate::project::Signature;
use crate::project::pool::SoundNumber;
use crate::project::track::PadMode;
use crate::queue::Producer;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::fmt::Write;
use core::ops::Range;

/// The held steps' notes as the strip shows them (S13): the lowest and the highest of each value.
/// The notes of the cell's menu show the same way.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub pitch: (u8, u8),
    pub velocity: (u8, u8),
    pub length: (u32, u32),
    /// How many grid steps POSITION moved the notes from the sixteenths their steps showed at their
    /// press, or from the cell the menu opened on.
    pub position: (i32, i32),
    /// CONDITION's keys and the hits (Groove S11).
    pub condition: (u8, u8),
    pub hits: (u8, u8),
    /// SHAPE's keys of the notes with more than 1 hit, none while every note has 1.
    pub shape: Option<(u8, u8)>,
    /// How many ticks NUDGE moved the notes (Groove S13).
    pub nudge: (i32, i32),
}

/// A length as answer 5 writes it: the shortened fraction of a whole note of 7,680 ticks, such as
/// "1/16" for a sixteenth and "17/256" between steps.
pub fn write_length(ticks: u32, out: &mut impl Write) -> core::fmt::Result {
    let (mut common, mut rest) = (ticks, 7_680);
    while rest > 0 {
        (common, rest) = (rest, common % rest);
    }
    write!(out, "{}/{}", ticks / common, 7_680 / common)
}

/// `range` widened to take in `value`.
fn spread<T: Ord + Copy>((low, high): (T, T), value: T) -> (T, T) {
    (low.min(value), high.max(value))
}

/// The place `by` ticks from `place` of bar `bar`, through the bars, stopping at the first tick.
fn nudged(bar: u16, place: u16, by: i32, bar_ticks: u32) -> Key {
    key_at(
        (u32::from(bar) * bar_ticks + u32::from(place)).saturating_add_signed(by),
        bar_ticks,
    )
}

/// `at` moved `by` ticks (`nudged`).
fn off(at: StepCursor, by: i32, bar_ticks: u32) -> StepCursor {
    let to = nudged(at.bar, at.place, by, bar_ticks);
    StepCursor {
        bar: to.bar,
        place: to.place,
    }
}

/// How far `clicks` move the edited notes, from 0 within `low` to `high`: each click on to the next
/// grid step or semitone that is not `taken`, and the clicks left once none is do nothing (owner's
/// choice of 2026-12-15).
fn hop(clicks: i32, (low, high): (i32, i32), taken: impl Fn(i32) -> bool) -> i32 {
    let (mut by, mut at, mut left) = (0, 0, clicks.abs());
    while left > 0 && (low..=high).contains(&(at + clicks.signum())) {
        at += clicks.signum();
        if !taken(at) {
            (by, left) = (at, left - 1);
        }
    }
    by
}

/// An edit of the NOTE strip or of the cell's menu (S13): its first turn grabs the selected sound's
/// notes its cells hold, and every turn after that edits those notes wherever they moved, and no
/// others, until it no longer goes on (`goes_on`) (owner's choice of 2026-12-15).
#[derive(Clone, Copy)]
pub(super) struct Grab {
    /// The track's tree before the first turn, from which every turn starts again.
    from: Tree,
    /// The tree the latest turn made. The grab holds both trees, this one so that no other tree
    /// takes its root while `goes_on` compares the track's tree with it.
    made: Tree,
    of: Grabbing,
    /// The held places and the step cursor before the first turn.
    held: [StepCursor; STEPS as usize],
    cursor: StepCursor,
    /// The grid steps POSITION and the semitones PITCH moved the notes.
    position: i32,
    pitch: i32,
    /// The ticks NUDGE moved the notes (Groove S12).
    nudge: i32,
    /// The ticks NUDGE had moved each held step's notes, or the menu's, before the first turn: so
    /// far from their cell they lie (`edited`).
    before: [i32; STEPS as usize],
}

/// What an edit is of (`grabbing`): the pattern, the track, the grid, the signature, the selected
/// sound and the held steps, a bit each, or none for the cell's menu.
type Grabbing = (u16, u8, u32, Signature, Option<SoundNumber>, Option<u16>);

/// A cell an edit is of (`edited`): the cell's menu's, or a held step's sixteenth.
#[derive(Clone)]
pub(super) struct Cell {
    /// Where it lay before the edit's first turn, and when the step went down or the menu opened.
    place: StepCursor,
    from: StepCursor,
    /// The ticks NUDGE had moved its notes before the edit's first turn, and the keys of the notes
    /// it held then, which lie so far from it (Groove S12).
    before: i32,
    keys: Range<Key>,
}

type Cells = [Option<Cell>; STEPS as usize];

/// The ticks NUDGE had moved `note` of an edit's first tree: its cell's, of two held steps that hold
/// it the earlier one's. None for a note in none of the `cells`.
fn before(note: &Note, cells: &Cells) -> Option<i32> {
    cells
        .iter()
        .flatten()
        .find(|cell| cell.keys.contains(&note.key()))
        .map(|cell| cell.before)
}

/// What decides a pad's hit while it is held (S1).
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Holder {
    Cancel,
    Copy,
    Steps,
}

impl Control {
    /// The one of CANCEL, COPY and the held steps (`held_steps`) that was pressed first, as a taken
    /// CANCEL or COPY or one pressed under another of these holds does not count (S1); none while
    /// a picker, a question or a context menu is open, as CANCEL belongs to what is open.
    pub(super) fn holder(&self) -> Option<Holder> {
        if self.view.picker.is_some()
            || self.view.question.is_some()
            || self.view.context_menu.is_some()
        {
            return None;
        }
        // The slots past the held steps repeat CANCEL.
        let mut counted = [Button::Cancel; 2 + STEPS as usize];
        counted[1] = Button::Copy;
        for (slot, (step, _)) in counted[2..].iter_mut().zip(self.held_steps()) {
            *slot = Button::Step(step);
        }
        Some(match self.buttons.first_deciding(&counted)? {
            Button::Cancel => Holder::Cancel,
            Button::Copy => Holder::Copy,
            _ => Holder::Steps,
        })
    }

    /// The held steps (S12), each with where its notes lie now (`held`): the steps held and not
    /// taken by a combination whose sixteenth at their press (`pressed`) lies inside the bar and
    /// whose place now lies inside the pattern, as a shorter length or signature may have left it.
    pub(super) fn held_steps(&self) -> impl Iterator<Item = (u8, StepCursor)> + '_ {
        let bar_ticks = self.project.signature.bar_ticks();
        let bars = self.project.patterns[usize::from(self.project.pattern)].bars;
        (0..STEPS)
            .filter(move |&step| {
                self.buttons.first_held(&[Button::Step(step)]).is_some()
                    && u32::from(self.pressed[usize::from(step)].place) < bar_ticks
                    && u32::from(self.held[usize::from(step)].place) < bar_ticks
            })
            .map(move |step| {
                let at = self.held[usize::from(step)];
                (step, off(at, self.nudged[usize::from(step)], bar_ticks))
            })
            .filter(move |(_, now)| now.bar < bars)
    }

    /// What an edit of the NOTE strip or of the cell's menu is of now (`Grabbing`).
    fn grabbing(&self) -> Grabbing {
        (
            self.project.pattern,
            self.project.track,
            self.grid(),
            self.project.signature,
            self.track().selected_sound,
            (!self.in_cell_menu()).then(|| {
                self.held_steps()
                    .fold(0, |steps, (step, _)| steps | 1 << step)
            }),
        )
    }

    /// Whether `grab`'s edit goes on: nothing else changed the track's tree since its latest turn,
    /// and what it is of is the same (`grabbing`). It ends once the menu closes or no held step
    /// is left, and goes stale once a step joins or leaves, or another change of the notes, GRID,
    /// the pattern or the track comes, so the next turn starts a new edit.
    fn goes_on(&self, grab: &Grab) -> bool {
        self.track_tree() == grab.made && self.grabbing() == grab.of
    }

    /// The edit that goes on, or the one the next turn starts, from the track's tree and the cells
    /// as they are.
    fn grab(&self) -> Grab {
        self.grab.filter(|grab| self.goes_on(grab)).unwrap_or(Grab {
            from: self.track_tree(),
            made: self.track_tree(),
            of: self.grabbing(),
            held: self.held,
            cursor: self.view.steps,
            position: 0,
            pitch: 0,
            nudge: 0,
            before: match self.view.context_menu {
                Some(ContextMenu::Cell { nudge, .. }) => [nudge; STEPS as usize],
                _ => self.nudged,
            },
        })
    }

    /// Lets go of the edit's trees once it no longer goes on (`goes_on`).
    pub(super) fn end_grab(&mut self, store: &mut Store<'_>) {
        if self.grab.is_some_and(|grab| !self.goes_on(&grab)) {
            self.drop_grab(store);
        }
    }

    /// Ends the edit and lets go of its trees.
    pub(super) fn drop_grab(&mut self, store: &mut Store<'_>) {
        if let Some(grab) = self.grab.take() {
            store.release(grab.from, self.unreported);
            store.release(grab.made, self.unreported);
        }
    }

    /// The cells the NOTE strip or the cell's menu edits, and ROLL's pitch before `grab`'s first turn
    /// for the menu (S13). While the menu is open they are its cell, the step cursor's; otherwise
    /// they are the held steps, by step.
    pub(super) fn edited(&self, grab: &Grab) -> (Cells, Option<Chord>) {
        let mut cells = [const { None }; STEPS as usize];
        if let Some(ContextMenu::Cell { from, .. }) = self.view.context_menu {
            let keys = grid_keys(grab.cursor, self.grid(), self.project.signature);
            cells[0] = Some(self.cell(grab.cursor, from, grab.before[0], keys));
            return (
                cells,
                self.cell_pitch()
                    .map(|cell| Chord::note((i32::from(cell.pitch) - grab.pitch) as u8)),
            );
        }
        for (step, _) in self.held_steps() {
            // A step pressed where an earlier one's notes lie shares them, at the earlier one's
            // position.
            if self.owner(step, grab) == step {
                let step = usize::from(step);
                let place = grab.held[step];
                let keys = sixteenth(place, self.project.signature);
                cells[step] = Some(self.cell(place, self.pressed[step], grab.before[step], keys));
            }
        }
        (cells, None)
    }

    /// The edited cell at `place`, which held the notes of `keys` before NUDGE moved them by
    /// `before` ticks.
    fn cell(&self, place: StepCursor, from: StepCursor, before: i32, keys: Range<Key>) -> Cell {
        let bar_ticks = self.project.signature.bar_ticks();
        // No note lies before the pattern's first tick.
        let nudge = |key: Key| nudged(key.bar, key.place, before, bar_ticks);
        Cell {
            place,
            from,
            before,
            keys: nudge(keys.start)..nudge(keys.end),
        }
    }

    /// The first held step whose notes lay where held step `step`'s did before `grab`'s first turn.
    fn owner(&self, step: u8, grab: &Grab) -> u8 {
        let bar_ticks = self.project.signature.bar_ticks();
        let lay = |step: u8| {
            let step = usize::from(step);
            off(grab.held[step], grab.before[step], bar_ticks)
        };
        self.held_steps()
            .map(|(step, _)| step)
            .find(|&earlier| lay(earlier) == lay(step))
            .unwrap_or(step)
    }

    /// The edited notes as the strip and the menu show them: the selected sound's notes in each
    /// edited cell's keys (`edited_keys`), of its pitch on ROLL (`edited`), before the edit's first
    /// turn (`grab`), as they are now (`grabbed`). None while there are none.
    pub(super) fn summary(&self, store: &Store<'_>) -> Option<Held> {
        let sound = self.track().selected_sound?;
        let (grid, signature) = (self.grid(), self.project.signature);
        let grab = self.grab();
        let (cells, pitch) = self.edited(&grab);
        let mut summary = None;
        for (step, cell) in cells.iter().enumerate() {
            let Some(Cell {
                place, from, keys, ..
            }) = cell
            else {
                continue;
            };
            let (position, nudge) = match self.view.context_menu {
                Some(ContextMenu::Cell { nudge, .. }) => (
                    grid_index(*place, grid, signature) as i32 + grab.position
                        - grid_index(*from, grid, signature) as i32,
                    nudge,
                ),
                _ => (self.positioned[step], self.nudged[step]),
            };
            for note in store
                .reader()
                .notes(grab.from, keys.start)
                .take_while(|note| keys.contains(&note.key()))
                .filter(|note| is_of(note, sound, pitch))
                .map(|note| self.grabbed(note, &cells, &grab, store))
            {
                let Extras {
                    condition,
                    hits,
                    shape,
                } = note.extras;
                let held = summary.get_or_insert(Held {
                    pitch: (note.pitch, note.pitch),
                    velocity: (note.velocity, note.velocity),
                    length: (note.length, note.length),
                    position: (position, position),
                    condition: (condition, condition),
                    hits: (hits, hits),
                    shape: None,
                    nudge: (nudge, nudge),
                });
                *held = Held {
                    pitch: spread(held.pitch, note.pitch),
                    velocity: spread(held.velocity, note.velocity),
                    length: spread(held.length, note.length),
                    position: spread(held.position, position),
                    condition: spread(held.condition, condition),
                    hits: spread(held.hits, hits),
                    shape: if hits > 1 {
                        Some(spread(held.shape.unwrap_or((shape, shape)), shape))
                    } else {
                        held.shape
                    },
                    nudge: spread(held.nudge, nudge),
                };
            }
        }
        summary
    }

    /// Where `position` grid steps, then `nudge` ticks, and `semitones` move `note` of an edit's
    /// first tree. The grid steps count from where it lay before NUDGE moved it (`before`), so it
    /// moves as its cell does.
    fn lands(&self, note: &Note, cells: &Cells, position: i32, nudge: i32, semitones: i32) -> Key {
        let before = before(note, cells).expect("an edited note lies in an edited cell");
        let signature = self.project.signature;
        let bar_ticks = signature.bar_ticks();
        let at = StepCursor {
            bar: note.bar,
            place: note.place,
        };
        let to = moved(
            off(at, -before, bar_ticks),
            position,
            self.grid(),
            signature,
        );
        let to = off(to, before + nudge, bar_ticks);
        Key {
            bar: to.bar,
            place: to.place,
            pitch: (i32::from(note.pitch) + semitones) as u8,
            ..note.key()
        }
    }

    /// `note` of `grab`'s first tree as the track's tree holds it now, where POSITION, NUDGE and
    /// PITCH moved it.
    fn grabbed(&self, note: Note, cells: &Cells, grab: &Grab, store: &Store<'_>) -> Note {
        store
            .reader()
            .notes(
                self.track_tree(),
                self.lands(&note, cells, grab.position, grab.nudge, grab.pitch),
            )
            .next()
            .expect("a grabbed note lies where it moved")
    }

    /// Whether `position` grid steps, `nudge` ticks and `semitones` from `grab`'s first tree would
    /// land a note it grabbed, of `sound` in `cells` of `pitch` (`edited`), outside the pattern or
    /// on another of its sound and pitch: one it did not grab, or one it did, which only a bar's
    /// last tick may meet, where `moved` stops the places of a short last cell.
    fn taken(
        &self,
        grab: &Grab,
        sound: SoundNumber,
        cells: &Cells,
        pitch: Option<Chord>,
        (position, nudge, semitones): (i32, i32, i32),
        store: &Store<'_>,
    ) -> bool {
        let bar_ticks = self.project.signature.bar_ticks();
        let end =
            u32::from(self.project.patterns[usize::from(self.project.pattern)].bars) * bar_ticks;
        let (reader, grid, signature) = (store.reader(), self.grid(), self.project.signature);
        let notes = || {
            cells
                .iter()
                .flatten()
                .flat_map(|cell| {
                    reader
                        .notes(grab.from, cell.keys.start)
                        .take_while(|note| cell.keys.contains(&note.key()))
                })
                .filter(|note| is_of(note, sound, pitch))
        };
        let lands = |note: &Note| self.lands(note, cells, position, nudge, semitones);
        let mut last_tick = false;
        notes().any(|note| {
            let before = before(&note, cells).expect("an edited note lies in an edited cell");
            let at = StepCursor {
                bar: note.bar,
                place: note.place,
            };
            let at = off(at, -before, bar_ticks);
            // `moved` reaches no grid position before the first.
            if grid_index(at, grid, signature) as i32 + position < 0 {
                return true;
            }
            let placed = moved(at, position, grid, signature);
            last_tick |= u32::from(placed.place) + 1 == bar_ticks;
            // A move in time may not take a note outside the pattern. One a shorter
            // length left past its end, until the removal reaches the track, stays there.
            if (position, nudge) != (grab.position, grab.nudge)
                && (u32::from(placed.bar) * bar_ticks + u32::from(placed.place))
                    .checked_add_signed(before + nudge)
                    .is_none_or(|tick| tick >= end)
            {
                return true;
            }
            let to = lands(&note);
            reader.notes(grab.from, to).next().is_some_and(|there| {
                there.key() == to
                    && !(is_of(&there, sound, pitch) && self::before(&there, cells).is_some())
            })
        })
            // Edited notes meet only on a bar's last tick, where `moved` stops the places of a short
            // last cell, or where NUDGE had moved them by different ticks.
            || (last_tick || cells.iter().flatten().any(|cell| {
                cells.iter().flatten().any(|other| other.before != cell.before)
            })) && notes().any(|note| {
                notes().any(|other| other.key() > note.key() && lands(&other) == lands(&note))
            })
    }

    /// A turn of `clicks` on the NOTE item `kind` (S13, S14). Every edited note, one the edit
    /// grabbed at its first turn (`grab`, `edited`), moves by the same amount: PITCH a semitone and
    /// VELOCITY one a click, LENGTH a grid step and a sixteenth of it, rounded half up, while SHIFT
    /// is held (S11), POSITION a grid step through the grid positions (`moved`, S10). VELOCITY and
    /// LENGTH stop each note at its own end, 1 to 127 and 30 ticks to a bar, or at its own length
    /// for a note longer or shorter than that (S18); PITCH stops all of them where the first note
    /// reaches 0 or 127, and POSITION where the first tick of an edited cell or the last a held
    /// step stands for, with notes or without, reaches the pattern's first or last grid step, so no
    /// edited note leaves the pattern. A turn that changes nothing does nothing, and with fewer
    /// than `RESERVE` blocks free once undo and the edit gave way (`room`), the turn starting a new
    /// edit, none changes and "Not enough memory" shows in red. Each turn starts again from the
    /// track's tree before the edit's first turn: the edited notes leave it and go back changed,
    /// POSITION and PITCH by as far as the edit moved them from where they lay then, and VELOCITY
    /// and LENGTH from their values now. POSITION and PITCH hop over every grid step or semitone
    /// where an edited note would land on another note of its sound and pitch (`hop`, `taken`), so
    /// a moved note never deletes another (owner's choice of 2026-12-15). Every held place moves as
    /// its notes do (`held`), so each stands for the ticks its notes moved to. The menu's
    /// cell moves with its notes too: POSITION moves the step cursor and, on ROLL, PITCH its row.
    /// CONDITION, RATCHET and SHAPE move each note one place a click, SHIFT too, stopping it at its
    /// own ends, 0 to 40, 1 to 8 and 0 to 2, as VELOCITY does; SHAPE moves none while every
    /// edited note has 1 hit (Groove S11). NUDGE moves the notes 10 ticks a click, 1 while SHIFT is
    /// held, through the pattern's ticks after POSITION's grid steps, stopping them where the
    /// earliest reaches the pattern's first tick or the latest its last, and hops over taken ticks
    /// as POSITION does. It adds the ticks to each held step's count (`nudged`) or the menu's
    /// (`ContextMenu::Cell`) and moves each held place by them, never before tick 0, while the
    /// menu's cell keeps its grid step (Groove S12). POSITION counts its grid steps for each held
    /// step apart (`positioned`), so a nudge leaves it as it is (Groove S13).
    pub(super) fn turn_held(
        &mut self,
        kind: ItemKind,
        clicks: i32,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.end_grab(store);
        let (Some(sound), Some(held)) = (self.track().selected_sound, self.summary(store)) else {
            return;
        };
        let grab = self.grab();
        let (cells, pitch) = self.edited(&grab);
        let (grid, signature) = (self.grid(), self.project.signature);
        // shortcut: each position a turn tries searches the tree once per edited cell and once per
        // grabbed note, and in a full lane every click walks the whole pattern while moving
        // nothing: 11 to 21 ms a click on a desktop release build for 16/4, 64 bars at 1/64T and a
        // full lane (24,576 positions), against 0.15 ms for a VELOCITY click; bound the positions
        // tried if long patterns at fine grids make a turn slow on the device.
        let by = match kind {
            ItemKind::NotePitch => hop(
                clicks,
                (-i32::from(held.pitch.0), 127 - i32::from(held.pitch.1)),
                |by| {
                    self.taken(
                        &grab,
                        sound,
                        &cells,
                        pitch,
                        (grab.position, grab.nudge, grab.pitch + by),
                        store,
                    )
                },
            ),
            ItemKind::NotePosition => {
                // A held step's last tick lies 479 on, maybe in the next bar.
                let reach = if self.in_cell_menu() { 0 } else { 479 };
                let bar_ticks = signature.bar_ticks();
                let (first, last) = cells
                    .iter()
                    .flatten()
                    .flat_map(|&Cell { place, .. }| {
                        let end = u32::from(place.bar) * bar_ticks + u32::from(place.place) + reach;
                        [
                            place,
                            StepCursor {
                                bar: (end / bar_ticks) as u16,
                                place: (end % bar_ticks) as u16,
                            },
                        ]
                    })
                    .map(|place| {
                        grid_index(place, grid, signature).saturating_add_signed(grab.position)
                    })
                    .fold((u32::MAX, 0), spread);
                // A held place lies inside the pattern (`held_steps`), as the cursor's does, so the
                // last grid position is never before it; a held step's last tick may lie past the
                // pattern's end after a shorter length or in a bar's short last cell, leaving it
                // no room on. In that cell `moved` stops a place at the bar's last tick, so edited
                // notes would land on one another there, which `taken` hops over, as it does where
                // notes NUDGE moved past their cell would leave the pattern.
                hop(
                    clicks,
                    (
                        -(first as i32),
                        (grid_index(
                            StepCursor {
                                bar: self.project.patterns[usize::from(self.project.pattern)].bars,
                                place: 0,
                            },
                            grid,
                            signature,
                        ) - 1)
                            .saturating_sub(last) as i32,
                    ),
                    |by| {
                        self.taken(
                            &grab,
                            sound,
                            &cells,
                            pitch,
                            (grab.position + by, grab.nudge, grab.pitch),
                            store,
                        )
                    },
                )
            }
            ItemKind::NoteLength if self.buttons.is_held(Button::Shift) => {
                clicks * ((grid + 8) / 16) as i32
            }
            ItemKind::NoteLength => clicks * grid as i32,
            ItemKind::NoteNudge => {
                let (bar_ticks, reader) = (signature.bar_ticks(), store.reader());
                // The ticks of the earliest and the latest edited note.
                let (first, last) = cells
                    .iter()
                    .flatten()
                    .flat_map(|cell| {
                        reader
                            .notes(grab.from, cell.keys.start)
                            .take_while(|note| cell.keys.contains(&note.key()))
                    })
                    .filter(|note| is_of(note, sound, pitch))
                    .map(|note| {
                        let at = self.lands(&note, &cells, grab.position, grab.nudge, grab.pitch);
                        u32::from(at.bar) * bar_ticks + u32::from(at.place)
                    })
                    .fold((u32::MAX, 0), spread);
                let bars = u32::from(self.project.patterns[usize::from(self.project.pattern)].bars);
                hop(
                    clicks
                        * if self.buttons.is_held(Button::Shift) {
                            1
                        } else {
                            10
                        },
                    // A note a shorter length left past the end leaves no room on.
                    (
                        -(first as i32),
                        (bars * bar_ticks - 1).saturating_sub(last) as i32,
                    ),
                    |by| {
                        self.taken(
                            &grab,
                            sound,
                            &cells,
                            pitch,
                            (grab.position, grab.nudge + by, grab.pitch),
                            store,
                        )
                    },
                )
            }
            _ => clicks,
        };
        let (low, high): (u8, u8) = match kind {
            ItemKind::NoteCondition => (0, CONDITIONS - 1),
            ItemKind::NoteRatchet => (1, 8),
            ItemKind::NoteShape => (0, SHAPES.len() as u8 - 1),
            _ => (1, 127),
        };
        let counted = |value: u8| (i32::from(value) + by).clamp(low.into(), high.into()) as u8;
        let unmoved = |range: (u8, u8)| (counted(range.0), counted(range.1)) == range;
        // A note is shorter than 2^31 ticks. Its range reaches its own length, so no turn moves it
        // against the turn (S18).
        let length = |length: u32| {
            let old = length as i32;
            (old + by).clamp(old.min(30), old.max(signature.bar_ticks() as i32)) as u32
        };
        if match kind {
            ItemKind::NoteVelocity => unmoved(held.velocity),
            ItemKind::NoteCondition => unmoved(held.condition),
            ItemKind::NoteRatchet => unmoved(held.hits),
            ItemKind::NoteShape => held.shape.is_none_or(unmoved),
            ItemKind::NoteLength => (length(held.length.0), length(held.length.1)) == held.length,
            _ => by == 0,
        } {
            return;
        }
        if !self.room(RESERVE, store) {
            self.say("Not enough memory", RECORD);
            return;
        }
        // Short of room, the edit gave way with undo (`room`), so the turn starts a new one.
        if self.grab.is_none() && grab.from != self.track_tree() {
            return self.turn_held(kind, clicks, sample, versions, store);
        }
        let next = match kind {
            ItemKind::NotePosition => Grab {
                position: grab.position + by,
                ..grab
            },
            ItemKind::NotePitch => Grab {
                pitch: grab.pitch + by,
                ..grab
            },
            ItemKind::NoteNudge => Grab {
                nudge: grab.nudge + by,
                ..grab
            },
            _ => grab,
        };
        let old = self.track_tree();
        // The grab keeps its own hold of its first tree, as `hold_over` lets go of every tree but
        // the track's.
        if grab.from != old {
            store.hold(grab.from);
        }
        let mut tree = grab.from;
        for cell in cells.iter().flatten() {
            tree = self
                .cleared(
                    self.project.pattern,
                    tree,
                    cell.keys.clone(),
                    sound,
                    pitch,
                    store,
                )
                .0;
        }
        // A step pressed where an earlier one's notes lie shares them, which `edited` leaves out,
        // so they go in once. A note two overlapping held steps share goes in twice, read from the
        // edit's first tree both times, and lands once (S10).
        for Cell { keys, .. } in cells.iter().flatten() {
            let mut cursor = store.reader().seek(grab.from, keys.start);
            while let Some(note) = store
                .reader()
                .peek(&cursor)
                .filter(|note| keys.contains(&note.key()))
            {
                store.reader().advance(&mut cursor);
                if !is_of(&note, sound, pitch) {
                    continue;
                }
                // Grabbed notes never meet, even in a short last cell, as `taken` hops over where
                // they would, so each reads its own velocity and length.
                let mut now = self.grabbed(note, &cells, &grab, store);
                match kind {
                    ItemKind::NoteVelocity => now.velocity = counted(now.velocity),
                    ItemKind::NoteLength => now.length = length(now.length),
                    ItemKind::NoteCondition => now.extras.condition = counted(now.extras.condition),
                    ItemKind::NoteRatchet => now.extras.hits = counted(now.extras.hits),
                    ItemKind::NoteShape => now.extras.shape = counted(now.extras.shape),
                    _ => {}
                }
                let to = self.lands(&note, &cells, next.position, next.nudge, next.pitch);
                let (added, replaced) = store.insert(
                    tree,
                    Note {
                        bar: to.bar,
                        place: to.place,
                        pitch: to.pitch,
                        ..now
                    },
                );
                self.hold_over(self.project.pattern, tree, added, store);
                tree = added;
                self.counted(
                    self.project.pattern,
                    self.project.track,
                    sound,
                    1 - i32::from(replaced.is_some()),
                );
            }
        }
        match (kind, pitch) {
            (ItemKind::NotePosition, _) if self.in_cell_menu() => {
                self.view.steps = moved(grab.cursor, next.position, grid, signature);
            }
            (ItemKind::NoteNudge, _)
                if let Some(ContextMenu::Cell { nudge, .. }) = &mut self.view.context_menu =>
            {
                *nudge += by;
            }
            (ItemKind::NotePosition | ItemKind::NoteNudge, _) => {
                let (mut held, mut positioned, mut nudged_by) =
                    (self.held, self.positioned, self.nudged);
                for (step, _) in self.held_steps() {
                    // Steps that share notes keep sharing them.
                    let owner = usize::from(self.owner(step, &grab));
                    let step = usize::from(step);
                    held[step] = moved(grab.held[owner], next.position, grid, signature);
                    nudged_by[step] = grab.before[owner] + next.nudge;
                    positioned[step] += next.position - grab.position;
                }
                (self.held, self.positioned, self.nudged) = (held, positioned, nudged_by);
            }
            (ItemKind::NotePitch, Some(cell)) => {
                self.view.roll.pitch = (i32::from(cell.pitch) + next.pitch) as u8;
            }
            _ => {}
        }
        // A new grab holds the track's tree as its first, and one that goes on lets go of its
        // latest, which the track holds until `edit`.
        if grab.from == old {
            store.hold(old);
        } else {
            store.release(old, None);
        }
        self.edit(
            self.project.pattern,
            self.project.track,
            tree,
            sample,
            versions,
            store,
        );
        // The grab holds `tree` in place of the turn.
        self.grab = Some(Grab { made: tree, ..next });
    }

    /// A hit of `sound` playing `chord` under held steps (S15, S9). On each sixteenth the held
    /// steps stand for, the earlier step owning one that two share, it removes the notes of `sound`
    /// there, at any of `chord`'s pitches in KEYS mode and at every pitch in PADS mode, or where it
    /// removed none adds a step-entered note at each of `chord`'s pitches. Once fewer than
    /// `RESERVE` blocks are free even when undo gave way (`room`) no note goes in and "Not enough
    /// memory" shows in red, while the removals go ahead. The changes are one new tree and one
    /// version, and a hit that changes nothing sends none.
    pub(super) fn toggle_held(
        &mut self,
        sound: SoundNumber,
        chord: Chord,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let mut steps = [None; STEPS as usize];
        for (step, place) in self.held_steps() {
            steps[usize::from(step)] = Some(place);
        }
        let old = self.track_tree();
        let mut tree = old;
        for (step, place) in steps.iter().enumerate() {
            // A step pressed where an earlier one's notes lie shares them, and they toggle once.
            let Some(place) = place.filter(|place| !steps[..step].contains(&Some(*place))) else {
                continue;
            };
            let (kept, removed) = self.cleared(
                self.project.pattern,
                tree,
                sixteenth(place, self.project.signature),
                sound,
                (self.track().mode == PadMode::Keys).then_some(chord),
                store,
            );
            tree = kept;
            if removed > 0 {
                continue;
            }
            if !self.room(RESERVE, store) {
                self.say("Not enough memory", RECORD);
            } else {
                tree = self.added(tree, place, sound, chord, store);
            }
        }
        if tree != old {
            self.edit(
                self.project.pattern,
                self.project.track,
                tree,
                sample,
                versions,
                store,
            );
            store.release(tree, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::label::Label;

    #[test]
    fn lengths_read_as_shortened_fractions_of_a_whole_note() {
        for (ticks, written) in [
            (480, "1/16"),
            (960, "1/8"),
            (1_440, "3/16"),
            (510, "17/256"),
            (30, "1/256"),
            (7_680, "1/1"),
            (15_360, "2/1"),
        ] {
            let mut out = Label::<16>::new();
            write_length(ticks, &mut out).unwrap();
            assert_eq!(out.as_str(), written, "{ticks} ticks");
        }
    }
}
