//! COPY copies notes, never sounds, into the clipboard, which holds the tree it copied from and
//! what of it counts: its time and its sounds. A tap copies the selected sound's notes in the
//! cursor's bar, a pad a sound's and T1 to T4 a track's across the pattern, and SHIFT + COPY pastes
//! them at the cursor, one sound's notes onto the selected sound (Workflow B).

use super::view::{Question, StepCursor};
use super::{Control, HeaderMessage};
use crate::budget;
use crate::label::Label;
use crate::message::{VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::project::pool::{Pool, SoundNumber};
use crate::queue::Producer;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::fmt::Write;
use core::ops::{ControlFlow, Range};

/// What the clipboard holds: a tree, held, and what of it was copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clip {
    pub(super) tree: Tree,
    pub(super) what: Clipped,
    pub(super) sounds: Sounds,
}

/// The copied time of the clip's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clipped {
    /// A tapped bar, from 0. It lands in the cursor's bar.
    Bar(u16),
    /// A whole pattern's notes, of pads or a track, from a pattern of this many bars. They land
    /// from bar 1.
    Pattern(u16),
}

/// The copied sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sounds {
    /// One sound's notes, of the pitches `low..=high` for a ROLL region and of every pitch with
    /// `None`. They become the selected sound's.
    One(SoundNumber, Option<(u8, u8)>),
    /// Every sound's: a track.
    All,
}

/// A paste that waits to run (S16): the sample of the press or the OK it comes from, where it
/// lands (S13), whether it keeps its undo and whether the undo gave way for it.
#[derive(Clone, Copy)]
pub(super) struct Paste {
    pub(super) sample: u64,
    pub(super) at: StepCursor,
    pub(super) keep: bool,
    pub(super) lost: bool,
}

impl Clip {
    /// The copied keys of its tree.
    pub(super) fn keys(&self) -> Range<Key> {
        match self.what {
            Clipped::Bar(bar) => Key::at(bar, 0)..Key::at(bar + 1, 0),
            Clipped::Pattern(bars) => Key::at(0, 0)..Key::at(bars, 0),
        }
    }

    /// Whether `note` is a note of its sounds.
    pub(super) fn holds(&self, note: &Note, _pool: &Pool) -> bool {
        match self.sounds {
            Sounds::One(sound, _) => note.sound == sound,
            Sounds::All => true,
        }
    }
}

impl Control {
    /// A tap of COPY, COPY + a pad or COPY + T1 to T4 (S1, S2): copies the notes of `sounds` in
    /// `what` of track `track` of the current pattern. The clipboard holds the track's tree,
    /// copying no block, and lets go of the old one as a kept version does (`unreported`). It says
    /// "Kick, bar 2 copied", "Kick copied" or "T2 copied" in the accent, the sound's name being the
    /// message's name; with no such note it keeps the clipboard and says "Nothing to copy".
    pub(super) fn copy(&mut self, track: u8, what: Clipped, sounds: Sounds, store: &mut Store<'_>) {
        let clip = Clip {
            tree: self.project.patterns[usize::from(self.project.pattern)].tracks
                [usize::from(track)],
            what,
            sounds,
        };
        let keys = clip.keys();
        if !store
            .reader()
            .notes(clip.tree, keys.start)
            .take_while(|note| keys.contains(&note.key()))
            .any(|note| clip.holds(&note, &self.project.pool))
        {
            self.nothing_to_copy();
            return;
        }
        store.hold(clip.tree);
        if let Some(old) = self.clip.replace(clip) {
            store.release(old.tree, self.unreported);
        }
        let mut text = Label::new();
        let mut name = (0, 0);
        match sounds {
            Sounds::One(sound, _) => {
                let sound = self
                    .project
                    .pool
                    .get(sound)
                    .expect("a copied sound is in the pool")
                    .name
                    .as_str();
                name.1 = sound.len();
                text.push_str(sound);
            }
            Sounds::All => {
                write!(text, "T{}", track + 1).expect("writing to a label never fails");
            }
        }
        if let Clipped::Bar(bar) = what {
            write!(text, ", bar {}", bar + 1).expect("writing to a label never fails");
        }
        text.push_str(" copied");
        self.message = Some(HeaderMessage {
            text,
            color: ACCENT,
            name,
        });
    }

    /// Says "Nothing to copy" in the accent (S1).
    pub(super) fn nothing_to_copy(&mut self) {
        self.say("Nothing to copy", ACCENT);
    }

    /// A sound is deleted (S17): the clipboard is emptied when its sounds are `sound`, or when it
    /// is a track's copy holding a note of `sound` in the copied bars.
    pub(super) fn empty_clip_of(&mut self, sound: SoundNumber, store: &mut Store<'_>) {
        let Some(clip) = self.clip else {
            return;
        };
        let holds = match clip.sounds {
            Sounds::One(copied, _) => copied == sound,
            Sounds::All => {
                let keys = clip.keys();
                store
                    .reader()
                    .notes(clip.tree, keys.start)
                    .take_while(|note| keys.contains(&note.key()))
                    .any(|note| note.sound == sound)
            }
        };
        if holds {
            self.clip = None;
            store.release(clip.tree, self.unreported);
        }
    }

    /// The keys a paste of `what` landing at `at` covers on the current track (S13, S14): a bar's
    /// the bar of `at`, a pattern's its bars from bar 1, as many as the current pattern has.
    pub(super) fn landing(&self, what: Clipped, at: StepCursor) -> Range<Key> {
        match what {
            Clipped::Bar(_) => Key::at(at.bar, 0)..Key::at(at.bar + 1, 0),
            Clipped::Pattern(bars) => {
                Key::at(0, 0)
                    ..Key::at(
                        bars.min(self.project.patterns[usize::from(self.project.pattern)].bars),
                        0,
                    )
            }
        }
    }

    /// The notes of the current track that a paste of `sounds` replaces where it lands (S15): one
    /// sound's paste the selected sound's, a track's every note.
    pub(super) fn replaced(&self, sounds: Sounds) -> impl Fn(&Note) -> bool + '_ {
        move |note| match sounds {
            Sounds::One(..) => Some(note.sound) == self.track().selected_sound,
            Sounds::All => true,
        }
    }

    /// SHIFT + COPY at `sample` (S13, S16) pastes the clipboard on the current track at the cursor
    /// as shown then (`cursor_at`). With an empty clipboard it says "Nothing to paste", and with
    /// one sound's notes and no sound selected "No sound selected", both in the accent. When the
    /// `cut_cost` of the notes it replaces is over `UNDO_BLOCKS` it asks "Can't undo. Paste on
    /// T1?" first; otherwise the paste waits, keeping its undo, and `step` runs it before any later
    /// event (`next_paste`).
    pub(super) fn shift_copy(&mut self, sample: u64, store: &Store<'_>) {
        let Some(Clip { what, sounds, .. }) = self.clip else {
            self.say("Nothing to paste", ACCENT);
            return;
        };
        if matches!(sounds, Sounds::One(..)) && self.selected().is_none() {
            self.say("No sound selected", ACCENT);
            return;
        }
        let at = self.cursor_at(sample);
        let (count, cost) = {
            let (tree, keys, replaced) = (
                self.track_tree(),
                self.landing(what, at),
                self.replaced(sounds),
            );
            (
                store
                    .reader()
                    .notes(tree, keys.start)
                    .take_while(|note| keys.contains(&note.key()))
                    .filter(|note| replaced(note))
                    .count(),
                store.cut_cost(tree, keys.start, keys.end, &replaced),
            )
        };
        if cost > budget::UNDO_BLOCKS {
            self.view.question = Some(Question::Paste {
                count: count as u32,
                at,
            });
        } else {
            self.paste = Some(Paste {
                sample,
                at,
                keep: true,
                lost: false,
            });
        }
    }

    /// The waiting paste (S14 to S16), which runs once no version waits for its report, so that
    /// every free block can be taken. It builds the current track's new tree on the side. A
    /// track's paste from a pattern at least as long starts from the clip's tree without the notes
    /// the track no longer fits. Any other starts from the track's tree without the notes it
    /// replaces where it lands (`landing`, `replaced`), the removal taking blocks only while its
    /// `cut_cost` leaves them, and then the clip's notes of its sounds (`holds`) come in key order,
    /// a bar's moved into the bar it lands in and one sound's as the selected sound's, each taking
    /// blocks only while `RESERVE` are free. A note landing outside the landing time or past a
    /// bar's end is dropped; pitches and lengths stay. Short of room it lets go of what it built,
    /// so nothing changed: when the kept version frees memory (`gives_way`) it gives way as in
    /// `room` and the paste breaks, to try again once the reports are in; otherwise it says "Not
    /// enough memory" in red, "Not enough memory. Undo lost" when the undo gave way for this paste,
    /// and ends. Done, the replaced notes are counted off the old tree and the pasted ones on the
    /// new one, and the track takes the tree (`edit`) at the paste's sample; then it lets go of the
    /// undo unless the paste `keep`s it, and ends.
    pub(super) fn next_paste(
        &mut self,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let paste @ Paste {
            sample, at, keep, ..
        } = self.paste.expect("`step` pastes only while a paste waits");
        let clip = self
            .clip
            .expect("no event empties the clipboard while a paste waits");
        let (pattern, track) = (self.project.pattern, self.project.track);
        let old = self.track_tree();
        let ticks = self.project.signature.bar_ticks();
        let keys = self.landing(clip.what, at);
        let fits = |note: &Note| keys.contains(&note.key()) && u32::from(note.place) < ticks;
        let shared = matches!(
            (clip.what, clip.sounds),
            (Clipped::Pattern(bars), Sounds::All)
                if bars >= self.project.patterns[usize::from(pattern)].bars
        );
        let selected = self.track().selected_sound;
        let (from, removed) = if shared {
            (clip.tree, Key::at(0, 0)..Key::MAX)
        } else {
            (old, keys.clone())
        };
        // A track's notes all come with its tree.
        let clipped = if shared {
            Key::MAX..Key::MAX
        } else {
            clip.keys()
        };
        let built = 'build: {
            let replaced = self.replaced(clip.sounds);
            let goes = |note: &Note| if shared { !fits(note) } else { replaced(note) };
            if store.free() < store.cut_cost(from, removed.start, removed.end, goes) {
                break 'build None;
            }
            let mut tree = store.remove(from, removed.start, removed.end, goes);
            store.hold(tree);
            let mut cursor = store.reader().seek(clip.tree, clipped.start);
            while let Some(note) = store
                .reader()
                .peek(&cursor)
                .filter(|note| clipped.contains(&note.key()))
            {
                store.reader().advance(&mut cursor);
                if !clip.holds(&note, &self.project.pool) {
                    continue;
                }
                let note = Note {
                    bar: match clip.what {
                        Clipped::Bar(_) => at.bar,
                        Clipped::Pattern(_) => note.bar,
                    },
                    sound: match clip.sounds {
                        Sounds::One(..) => {
                            selected.expect("one sound's paste waits with a sound selected")
                        }
                        Sounds::All => note.sound,
                    },
                    ..note
                };
                if !fits(&note) {
                    continue;
                }
                if store.free() < RESERVE {
                    store.release(tree, None);
                    break 'build None;
                }
                let next = store.insert(tree, note).0;
                store.hold(next);
                store.release(tree, None);
                tree = next;
            }
            Some(tree)
        };
        let Some(tree) = built else {
            if self.gives_way() {
                // Short of every block, `room` lets the kept version go.
                self.room(usize::MAX, store);
                self.paste = Some(Paste {
                    lost: true,
                    ..paste
                });
                return ControlFlow::Break(());
            }
            self.say(
                if paste.lost {
                    "Not enough memory. Undo lost"
                } else {
                    "Not enough memory"
                },
                RECORD,
            );
            self.paste = None;
            return ControlFlow::Continue(());
        };
        // shortcut: a track's two trees are read in full, as `undo` reads them; count only the
        // leaves they do not share if a long track's paste is too slow on the device
        for (counted, change) in [(old, -1), (tree, 1)] {
            for note in store
                .reader()
                .notes(counted, keys.start)
                .take_while(|note| keys.contains(&note.key()))
            {
                if self.replaced(clip.sounds)(&note) {
                    self.counted(pattern, track, note.sound, change);
                }
            }
        }
        self.edit(pattern, track, tree, sample, versions, store);
        store.release(tree, None);
        if !keep {
            self.forget(store);
        }
        self.paste = None;
        ControlFlow::Continue(())
    }
}
