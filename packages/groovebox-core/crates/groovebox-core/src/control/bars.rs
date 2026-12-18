//! PATTERN's Bars page: LENGTH and SIGNATURE (Workflow B).

use super::Control;
use super::steps::is_of;
use crate::budget;
use crate::keys::Chord;
use crate::message::{MESSAGE_QUEUE, Message, MessageKind, VERSION_QUEUE, Version};
use crate::project::Signature;
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::sequencer::Meter;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::fmt;
use core::ops::ControlFlow;

/// A choice of LENGTH or SIGNATURE.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Length(u16),
    Signature(Signature),
}

/// LENGTH's choices in bars (answer 1).
pub const LENGTHS: [u16; 7] = [1, 2, 4, 8, 16, 32, 64];

/// What a removal takes: the notes a change no longer fits (S15), or the notes of `sound` (of
/// `pitch`, or every pitch) on track `track` of the current pattern keyed in `from..to`, or outside
/// `to..from` when `to <= from`. A whole sound is `Key::at(0, 0)..Key::MAX`.
#[derive(Clone, Copy, Debug)]
pub(super) enum Cut {
    Change(Change),
    Notes {
        track: u8,
        sound: SoundNumber,
        pitch: Option<Chord>,
        from: Key,
        to: Key,
    },
}

/// The removal of the notes a cut takes (S15): the cut, the sample of its event, the pattern,
/// track and bar it has reached and its latest tree.
#[derive(Clone, Copy)]
pub(super) struct Trim {
    pub(super) cut: Cut,
    sample: u64,
    pub(super) pattern: u16,
    track: u8,
    /// The track's next removal: a length's is the bars past the end, a signature's the tail of
    /// this bar and a `Notes` cut's this bar.
    bar: u16,
    /// The track without the notes removed so far, which the removal holds: none until a removal
    /// takes a note, and again once the track has it.
    tree: Option<Tree>,
}

impl Cut {
    /// Whether the cut takes `note` of the range its removal walks: a change every note, a `Notes`
    /// cut those of its sound and pitch keyed in its keys.
    pub(super) fn takes(&self, note: &Note) -> bool {
        match *self {
            Cut::Change(_) => true,
            Cut::Notes {
                sound,
                pitch,
                from,
                to,
                ..
            } => {
                is_of(note, sound, pitch)
                    && if from < to {
                        (from..to).contains(&note.key())
                    } else {
                        !(to..from).contains(&note.key())
                    }
            }
        }
    }
}

impl Trim {
    /// The removal of `cut` from its first track's first bar, `pattern` the current one: a
    /// signature's runs over every pattern from the first, a `Notes` cut's on its own track.
    pub(super) fn new(cut: Cut, sample: u64, pattern: u16) -> Self {
        let (pattern, track) = match cut {
            Cut::Change(Change::Length(_)) => (pattern, 0),
            Cut::Change(Change::Signature(_)) => (0, 0),
            Cut::Notes { track, .. } => (pattern, track),
        };
        Self {
            cut,
            sample,
            pattern,
            track,
            bar: 0,
            tree: None,
        }
    }
}

impl fmt::Display for Change {
    /// As the items and the pickers' rows read it: "1 bar", "4 bars" or "7/8".
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length(1) => f.write_str("1 bar"),
            Self::Length(bars) => write!(f, "{bars} bars"),
            Self::Signature(Signature { beats, unit }) => write!(f, "{beats}/{unit}"),
        }
    }
}

impl Control {
    /// The notes `change` no longer fits, over the four tracks (S12): for a length those of the
    /// current pattern in bars past it, for a signature those of every pattern past each bar's new
    /// end.
    pub(super) fn doomed(&self, change: Change, store: &Store<'_>) -> u32 {
        let reader = store.reader();
        match change {
            Change::Length(bars) => self.project.patterns[usize::from(self.project.pattern)]
                .tracks
                .iter()
                .map(|&tree| reader.notes(tree, Key::at(bars, 0)).count() as u32)
                .sum(),
            Change::Signature(signature) => self
                .project
                .patterns
                .iter()
                .flat_map(|pattern| {
                    (0..pattern.bars).flat_map(|bar| pattern.tracks.map(|tree| (tree, bar)))
                })
                .map(|(tree, bar)| {
                    // A bar has 30,720 ticks at most, which fits.
                    reader
                        .notes(tree, Key::at(bar, signature.bar_ticks() as u16))
                        .take_while(|note| note.bar == bar)
                        .count() as u32
                })
                .sum(),
        }
    }

    /// At most the blocks that the undo of `change` holds and its removal copies (S9): `cut_cost`
    /// over every tree it cuts, as `doomed` counts their notes.
    pub(super) fn undo_cost(&self, change: Change, store: &Store<'_>) -> usize {
        match change {
            Change::Length(bars) => self.project.patterns[usize::from(self.project.pattern)]
                .tracks
                .iter()
                .map(|&tree| store.cut_cost(tree, Key::at(bars, 0), Key::MAX, |_| true))
                .sum(),
            Change::Signature(signature) => self
                .project
                .patterns
                .iter()
                .flat_map(|pattern| pattern.tracks)
                .map(|tree| {
                    store.cut_cost(tree, Key::at(0, 0), Key::MAX, |note| {
                        u32::from(note.place) >= signature.bar_ticks()
                    })
                })
                .sum(),
        }
    }

    /// Applies `change` (S13), a change to the notes that begins or joins the action (`changes`)
    /// and whose undo is let go of unless it `keep`s it (S9): the project's record changes at once
    /// and both sequencers get the new meter (`send_meter`). Then the removal of the notes the
    /// change no longer fits starts, which `step` runs before any later event (`next_removal`,
    /// S15), and which keeps the action going.
    pub(super) fn reshape(
        &mut self,
        change: Change,
        keep: bool,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.changes(store);
        if !keep {
            self.forget(store);
        }
        let pattern = &mut self.project.patterns[usize::from(self.project.pattern)];
        match change {
            Change::Length(bars) => {
                pattern.changed |= pattern.bars != bars;
                pattern.bars = bars;
            }
            Change::Signature(signature) => self.project.signature = signature,
        }
        self.send_meter(sample, messages, store);
        self.trim = Some(Trim::new(Cut::Change(change), sample, self.project.pattern));
    }

    /// Sends the meter of the playing pattern's length and the signature, which both sequencers
    /// get, and keeps the cursor's bar and step inside the current pattern's length and the
    /// signature. Stopped, they take it at once.
    /// Playing, it takes hold at the first bar line `EDIT_LEAD` after `sample`, or at that of a
    /// meter already waiting (S14), so the bar under the music keeps its length; the pattern goes
    /// on there with the bar after the one ending there (in the count-in the start bar, S4), or
    /// with bar 1 when that is past the new length. A waiting pattern's switch then goes out again
    /// for where the playing pattern now next starts bar 1 (`requeue`, S4). Once that switch is
    /// set (`switch_set`) it sends nothing, as the playing pattern ends before a meter could take
    /// hold; the takeover sends the new pattern's (`switched`).
    pub(super) fn send_meter(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        store: &Store<'_>,
    ) {
        let (bars, signature) = (
            self.project.patterns[usize::from(self.playing)].bars,
            self.project.signature,
        );
        self.keep_bar();
        let steps = &mut self.view.steps;
        if u32::from(steps.place) >= signature.bar_ticks() {
            // A bar has 30,720 ticks at most, which fits.
            steps.place = signature.bar_ticks() as u16 - 480;
        }
        if self.switch_set(sample) {
            return;
        }
        let meter = if self.player.run().is_some() {
            let (tick, bar) = self.player.next_bar_line(sample + budget::EDIT_LEAD as u64);
            Meter {
                tick,
                bar: if bar < bars { bar } else { 0 },
                bars,
                signature,
            }
        } else {
            Meter {
                tick: 0,
                bar: 0,
                bars,
                signature,
            }
        };
        self.send(sample, MessageKind::Meter { meter }, messages);
        self.player.meter(meter, &store.reader());
        if self.queued.is_some() {
            self.requeue(sample, messages);
        }
    }

    /// Keeps the cursor's bar inside the current pattern's length (S7).
    pub(super) fn keep_bar(&mut self) {
        let steps = &mut self.view.steps;
        steps.bar = steps
            .bar
            .min(self.project.patterns[usize::from(self.project.pattern)].bars - 1);
    }

    /// The removal's next move (S15), or `Break` with nothing done when a removal is due while
    /// fewer than `RESERVE` blocks are ready and some wait for a version's report: the step then
    /// waits for reports.
    ///
    /// Its decisions count the free blocks (`Store::free`), which reports do not change, so when
    /// they come changes nothing it sends. Unless fewer than `RESERVE` are free once undo gave way
    /// (`room`, S10) while it holds a tree of its own, it removes the track's next range from its
    /// tree, or from the track's: the bars past a new length, the tail of a bar past a new bar's
    /// end, or the notes of a bar that a `Notes` cut takes (`is_of`). Each note goes off its sound's
    /// count. `remove` gives a root nobody holds, so it holds
    /// the new tree before it lets go of the one it replaces. Once the track is done, or with fewer
    /// than `RESERVE` free, its tree takes the track's place (`edit`): the current pattern's is
    /// published, another's is swapped at once. Then it goes on to the next track, of the current
    /// pattern for a length and of every pattern for a signature, or ends, as a `Notes` cut does
    /// after its own track.
    pub(super) fn next_removal(
        &mut self,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let mut trim = self.trim.expect("`step` removes only while a removal runs");
        let short = !self.room(RESERVE, store);
        if !short || trim.tree.is_none() {
            if store.ready() < RESERVE && store.waiting() {
                return ControlFlow::Break(());
            }
            let (from, to) = match trim.cut {
                Cut::Change(Change::Length(bars)) => (Key::at(bars, 0), Key::MAX),
                // A bar has 30,720 ticks at most, which fits.
                Cut::Change(Change::Signature(signature)) => (
                    Key::at(trim.bar, signature.bar_ticks() as u16),
                    Key::at(trim.bar + 1, 0),
                ),
                Cut::Notes { .. } => (Key::at(trim.bar, 0), Key::at(trim.bar + 1, 0)),
            };
            let old = trim.tree.unwrap_or(
                self.project.patterns[usize::from(trim.pattern)].tracks[usize::from(trim.track)],
            );
            let new = store.remove(old, from, to, |note| {
                let taken = trim.cut.takes(note);
                if taken {
                    self.counted(trim.pattern, trim.track, note.sound, -1);
                }
                taken
            });
            if new != old {
                store.hold(new);
                if trim.tree.replace(new).is_some() {
                    store.release(old, None);
                }
            }
            trim.bar += 1;
        }
        let done = trim.bar
            == match trim.cut {
                Cut::Change(Change::Length(_)) => 1,
                _ => self.project.patterns[usize::from(trim.pattern)].bars,
            };
        if (short || done)
            && let Some(tree) = trim.tree.take()
        {
            self.edit(trim.pattern, trim.track, tree, trim.sample, versions, store);
            store.release(tree, None);
        }
        self.trim = if done {
            let (pattern, track) = match trim.track {
                3 => (trim.pattern + 1, 0),
                track => (trim.pattern, track + 1),
            };
            // A length's removal ends after the current pattern's last track, a signature's after
            // the last pattern's.
            match trim.cut {
                Cut::Change(Change::Length(_)) => track > 0,
                Cut::Change(Change::Signature(_)) => {
                    usize::from(pattern) < self.project.patterns.len()
                }
                Cut::Notes { .. } => false,
            }
            .then_some(Trim {
                pattern,
                track,
                bar: 0,
                ..trim
            })
        } else {
            Some(trim)
        };
        ControlFlow::Continue(())
    }
}
