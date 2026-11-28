//! CANCEL held with a pad or with T1 to T4 clears a sound's or a track's notes (Workflow B).

use super::Control;
use super::bars::{Cut, Trim};
use super::steps::is_of;
use super::view::Question;
use crate::budget;
use crate::message::{VERSION_QUEUE, Version};
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::store::note::Key;
use crate::store::{RESERVE, Store, Tree};

impl Control {
    /// CANCEL + a pad while stopped or CANCEL + T1 to T4 (S6): asks to clear `notes`, a sound's
    /// notes or those of one of its pitches, or with none every note, on track `track` of the
    /// current pattern, and asks nothing when there are none. As a length cut's, its undo is kept
    /// when the blocks it holds and the removal copies (`cut_cost`) are at most `UNDO_BLOCKS` and
    /// leave `RESERVE` of the free blocks (S7).
    pub(super) fn ask_clear(
        &mut self,
        track: u8,
        notes: Option<(SoundNumber, Option<u8>)>,
        store: &Store<'_>,
    ) {
        let tree =
            self.project.patterns[usize::from(self.project.pattern)].tracks[usize::from(track)];
        let count = match notes {
            None => self
                .project
                .pool
                .sounds()
                .iter()
                .map(|sound| sound.on_tracks[usize::from(track)])
                .sum(),
            Some((sound, None)) => {
                self.project
                    .pool
                    .get(sound)
                    .expect("a pointed sound is in the pool")
                    .on_tracks[usize::from(track)]
            }
            Some((sound, pitch)) => store
                .reader()
                .notes(tree, Key::at(0, 0))
                .filter(|note| is_of(note, sound, pitch))
                .count() as u32,
        };
        if count == 0 {
            return;
        }
        let cost = store.cut_cost(tree, Key::at(0, 0), Key::MAX, |note| {
            notes.is_none_or(|(sound, pitch)| is_of(note, sound, pitch))
        });
        self.view.question = Some(Question::Clear {
            track,
            notes,
            count,
            undoable: cost <= budget::UNDO_BLOCKS && store.free() >= cost + RESERVE,
        });
    }

    /// OK on the Clear question (S6, S7): a change to the notes that begins or joins the action
    /// (`changes`) and whose undo is let go of unless it `keep`s it. A whole track takes an empty
    /// tree (`edit`), its notes counted off their sounds. A sound's notes, or one pitch's, go by a
    /// removal over the whole pattern (`Cut::Notes`), which `step` runs bar by bar before any later
    /// event (`next_removal`), so it never needs more blocks than are free.
    pub(super) fn clear(
        &mut self,
        track: u8,
        notes: Option<(SoundNumber, Option<u8>)>,
        keep: bool,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.changes(store);
        if !keep {
            self.forget(store);
        }
        let pattern = self.project.pattern;
        match notes {
            None => {
                let tree = self.project.patterns[usize::from(pattern)].tracks[usize::from(track)];
                for note in store.reader().notes(tree, Key::at(0, 0)) {
                    self.counted(pattern, track, note.sound, -1);
                }
                self.edit(pattern, track, Tree(None), sample, versions, store);
            }
            Some((sound, pitch)) => {
                self.trim = Some(Trim::new(
                    Cut::Notes {
                        track,
                        sound,
                        pitch,
                        from: Key::at(0, 0),
                        to: Key::MAX,
                    },
                    sample,
                    pattern,
                ));
            }
        }
    }
}
