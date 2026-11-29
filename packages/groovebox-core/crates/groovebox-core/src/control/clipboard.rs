//! COPY copies the cursor's bar, a sound's notes or a track into the clipboard, which holds the
//! tree it copied from and what of it counts, and SHIFT + COPY pastes it into what is selected
//! (Workflow B).

use super::view::Question;
use super::{Control, HeaderMessage};
use crate::budget;
use crate::label::Label;
use crate::message::{VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::fmt::Write;
use core::ops::ControlFlow;

/// What the clipboard holds (S13): a tree, held, and what of it was copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clip {
    pub(super) tree: Tree,
    pub(super) what: Clipped,
}

/// The notes of a tree that were copied: those of a bar (from 0), of a sound or of the whole track.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clipped {
    Bar(u16),
    Sound(SoundNumber),
    Track,
}

/// A paste that waits to run (S19): the sample of the press or the OK it comes from, the bar a
/// bar's notes go into and whether it keeps its undo, and whether the undo gave way for it.
#[derive(Clone, Copy)]
pub(super) struct Paste {
    pub(super) sample: u64,
    pub(super) bar: u16,
    pub(super) keep: bool,
    pub(super) lost: bool,
}

impl Control {
    /// A tap of COPY, COPY + a pad or COPY + T1 to T4 (S13, S14): copies `what` of track `track` of
    /// the current pattern. The clipboard holds the track's tree, copying no block, and lets go of
    /// the old one as a kept version does (`unreported`). It says "Bar 2 copied", "Kick copied" or
    /// "T2 copied" in the accent, the sound's name being the message's name; with no note in what
    /// it would copy it keeps the clipboard.
    pub(super) fn copy(&mut self, track: u8, what: Clipped, store: &mut Store<'_>) {
        let tree =
            self.project.patterns[usize::from(self.project.pattern)].tracks[usize::from(track)];
        let notes = match what {
            Clipped::Bar(bar) => store
                .reader()
                .notes(tree, Key::at(bar, 0))
                .next()
                .is_some_and(|note| note.bar == bar),
            Clipped::Sound(sound) => {
                self.project
                    .pool
                    .get(sound)
                    .expect("a pointed sound is in the pool")
                    .on_tracks[usize::from(track)]
                    > 0
            }
            Clipped::Track => tree.0.is_some(),
        };
        if !notes {
            self.nothing_to_copy();
            return;
        }
        store.hold(tree);
        if let Some(old) = self.clip.replace(Clip { tree, what }) {
            store.release(old.tree, self.unreported);
        }
        let mut text = Label::new();
        let mut name = (0, 0);
        let written = match what {
            Clipped::Bar(bar) => write!(text, "Bar {} copied", bar + 1),
            Clipped::Sound(sound) => {
                let sound = self
                    .project
                    .pool
                    .get(sound)
                    .expect("a pointed sound is in the pool")
                    .name
                    .as_str();
                name.1 = sound.len();
                write!(text, "{sound} copied")
            }
            Clipped::Track => write!(text, "T{} copied", track + 1),
        };
        written.expect("writing to a label never fails");
        self.message = Some(HeaderMessage {
            text,
            color: ACCENT,
            name,
        });
    }

    /// Says "Nothing to copy" in the accent (S14).
    pub(super) fn nothing_to_copy(&mut self) {
        self.say("Nothing to copy", ACCENT);
    }

    /// A sound is deleted (S15): the clipboard is emptied when it holds a note of `sound`, read
    /// from its tree: the notes of its bar, the sound it copied or any note of the tree.
    pub(super) fn empty_clip_of(&mut self, sound: SoundNumber, store: &mut Store<'_>) {
        let Some(Clip { tree, what }) = self.clip else {
            return;
        };
        let reader = store.reader();
        let holds = match what {
            Clipped::Bar(bar) => reader
                .notes(tree, Key::at(bar, 0))
                .take_while(|note| note.bar == bar)
                .any(|note| note.sound == sound),
            Clipped::Sound(copied) => copied == sound,
            Clipped::Track => reader
                .notes(tree, Key::at(0, 0))
                .any(|note| note.sound == sound),
        };
        if holds {
            self.clip = None;
            store.release(tree, self.unreported);
        }
    }

    /// SHIFT + COPY at `sample` (S16, S18) pastes the clipboard on the current track: a bar's notes
    /// into the bar the step buttons show (`shown_bar`), a sound's onto the selected sound and a
    /// track's into the track. With an empty clipboard it says "Nothing to paste", and with a
    /// sound's notes and no sound selected "No sound selected", both in the accent. A sound's or a
    /// track's paste onto notes asks first, "Can't undo. " first when the `cut_cost` of the notes
    /// it replaces is over `UNDO_BLOCKS`; otherwise the paste waits, keeping its undo, and `step`
    /// runs it before any later event (`next_paste`).
    pub(super) fn shift_copy(&mut self, sample: u64, store: &Store<'_>) {
        let Some(Clip { what, .. }) = self.clip else {
            self.say("Nothing to paste", ACCENT);
            return;
        };
        let (track, tree) = (usize::from(self.project.track), self.track_tree());
        let (count, cost) = match what {
            // shortcut: a bar never asks, so its undo is kept whatever its size; ask as a sound's
            // paste does if a bar can outgrow `UNDO_BLOCKS`
            Clipped::Bar(_) => (0, 0),
            Clipped::Sound(_) => {
                let Some(sound) = self.selected() else {
                    self.say("No sound selected", ACCENT);
                    return;
                };
                (
                    sound.on_tracks[track],
                    store.cut_cost(tree, Key::at(0, 0), Key::MAX, |note| {
                        note.sound == sound.number
                    }),
                )
            }
            Clipped::Track => (
                self.project
                    .pool
                    .sounds()
                    .iter()
                    .map(|sound| sound.on_tracks[track])
                    .sum(),
                store.cut_cost(tree, Key::at(0, 0), Key::MAX, |_| true),
            ),
        };
        if count == 0 {
            self.paste = Some(Paste {
                sample,
                bar: self.shown_bar(sample),
                keep: true,
                lost: false,
            });
        } else {
            self.view.question = Some(Question::Paste {
                count,
                undoable: cost <= budget::UNDO_BLOCKS,
            });
        }
    }

    /// The waiting paste (S17, S19), which runs once no version waits for its report, so that
    /// every free block can be taken. It builds the current track's new tree on the side: from the
    /// track's tree without the notes starting in the pasted bar or the selected sound's, or from
    /// the clip's without the notes a track no longer fits, the removal taking blocks only while
    /// its `cut_cost` leaves them. Then the clip's notes of the bar or of the copied sound come in
    /// key order, a bar's in the pasted bar and a sound's as the selected sound's, their pitch
    /// moved by the selected sound's unchanged pitch less the copied sound's (answer 6), each
    /// taking blocks only while `RESERVE` are free. A note in a bar past the pattern's length, past
    /// a bar's end or at a pitch past 0 to 127 is dropped, and lengths stay. Short of room it lets
    /// go of what it built, so nothing changed: when the kept version frees memory (`gives_way`) it
    /// gives way as in `room` and the paste breaks, to try again once the reports are in;
    /// otherwise it says "Not enough memory" in red, "Not enough memory. Undo lost" when the undo
    /// gave way for this paste, and ends. Done, the notes are counted, a bar's and a track's off
    /// the old tree and on the new one and a sound's on its own, and the track takes the tree
    /// (`edit`) at the paste's sample; then it lets go of the undo unless the paste `keep`s it, and
    /// ends.
    pub(super) fn next_paste(
        &mut self,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let paste @ Paste {
            sample, bar, keep, ..
        } = self.paste.expect("`step` pastes only while a paste waits");
        let Clip { tree: clip, what } = self
            .clip
            .expect("no event empties the clipboard while a paste waits");
        let (pattern, track) = (self.project.pattern, self.project.track);
        let old = self.track_tree();
        let bars = self.project.patterns[usize::from(pattern)].bars;
        let ticks = self.project.signature.bar_ticks();
        let fits = |note: &Note| note.bar < bars && u32::from(note.place) < ticks;
        let selected = self.track().selected_sound;
        let shift = match (what, self.selected()) {
            (Clipped::Sound(copied), Some(onto)) => {
                i32::from(onto.unchanged_pitch())
                    - i32::from(
                        self.project
                            .pool
                            .get(copied)
                            .expect("a copied sound is in the pool")
                            .unchanged_pitch(),
                    )
            }
            _ => 0,
        };
        let (from, keys) = match what {
            Clipped::Bar(_) => (old, Key::at(bar, 0)..Key::at(bar + 1, 0)),
            Clipped::Sound(_) => (old, Key::at(0, 0)..Key::MAX),
            Clipped::Track => (clip, Key::at(0, 0)..Key::MAX),
        };
        let goes = |note: &Note| match what {
            Clipped::Bar(_) => true,
            Clipped::Sound(_) => Some(note.sound) == selected,
            Clipped::Track => !fits(note),
        };
        // A track's notes all come with its tree.
        let clipped = match what {
            Clipped::Bar(copied) => Key::at(copied, 0)..Key::at(copied + 1, 0),
            Clipped::Sound(_) => Key::at(0, 0)..Key::MAX,
            Clipped::Track => Key::MAX..Key::MAX,
        };
        let mut inserted = 0;
        let built = 'build: {
            if store.free() < store.cut_cost(from, keys.start, keys.end, goes) {
                break 'build None;
            }
            let mut tree = store.remove(from, keys.start, keys.end, goes);
            store.hold(tree);
            let mut cursor = store.reader().seek(clip, clipped.start);
            while let Some(note) = store
                .reader()
                .peek(&cursor)
                .filter(|note| clipped.contains(&note.key()))
            {
                store.reader().advance(&mut cursor);
                let Some(pitch) = u8::try_from(i32::from(note.pitch) + shift)
                    .ok()
                    .filter(|&pitch| pitch <= 127)
                else {
                    continue;
                };
                let note = match (what, selected) {
                    (Clipped::Sound(copied), Some(sound)) if note.sound == copied => Note {
                        sound,
                        pitch,
                        ..note
                    },
                    (Clipped::Sound(_), _) => continue,
                    _ => Note { bar, ..note },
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
                inserted += 1;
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
        match (what, self.selected()) {
            (Clipped::Sound(_), Some(sound)) => {
                let (sound, removed) = (sound.number, sound.on_tracks[usize::from(track)]);
                self.counted(pattern, track, sound, inserted - removed as i32);
            }
            // shortcut: a track's two trees are read in full, as `undo` reads them; count only the
            // leaves they do not share if a long track's paste is too slow on the device
            _ => {
                for (counted, change) in [(old, -1), (tree, 1)] {
                    for note in store
                        .reader()
                        .notes(counted, keys.start)
                        .take_while(|note| keys.contains(&note.key()))
                    {
                        self.counted(pattern, track, note.sound, change);
                    }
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
