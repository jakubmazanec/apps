//! COPY copies the cursor's bar, a sound's notes or a track into the clipboard, which holds the
//! tree it copied from and what of it counts (Workflow B).

use super::{Control, HeaderMessage};
use crate::label::Label;
use crate::palette::ACCENT;
use crate::project::pool::SoundNumber;
use crate::store::note::Key;
use crate::store::{Store, Tree};
use core::fmt::Write;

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
    /// from its tree: the notes of its bar, the sound it copied, or any note of the tree.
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
}
