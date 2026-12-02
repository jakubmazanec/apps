//! SHIFT + step switches to another pattern, and the current pattern follows the playing one
//! (Workflow B).

use super::Control;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::queue::Producer;
use crate::store::Store;
use crate::store::note::Key;

impl Control {
    /// SHIFT + step `pattern` while stopped (S1): a pattern never changed first takes the playing
    /// one's length (S6), then it becomes the playing and the current pattern (`follow_pattern`),
    /// both sequencers take its meter at once (`send_meter`) and its four trees are published.
    pub(super) fn switch_pattern(
        &mut self,
        pattern: u8,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let bars = self.project.patterns[usize::from(self.playing)].bars;
        let new = &mut self.project.patterns[usize::from(pattern)];
        if !new.changed {
            new.bars = bars;
        }
        self.playing = pattern;
        self.follow_pattern(store);
        self.send_meter(sample, messages, store);
        for (track, tree) in (0..).zip(self.project.patterns[usize::from(pattern)].tracks) {
            self.publish(track, tree, false, sample, versions, store);
        }
    }

    /// Unless a step is held or the NOTE panel is open, the playing pattern becomes the current
    /// one, and each sound's notes on each of its tracks are counted again (S8, S17).
    pub(super) fn follow_pattern(&mut self, store: &Store<'_>) {
        if self.project.pattern == self.playing
            || self.held_steps().next().is_some()
            || self.view.note_panel.is_some()
        {
            return;
        }
        self.project.pattern = self.playing;
        for index in 0..self.project.pool.sounds().len() {
            let number = self.project.pool.sounds()[index].number;
            self.project
                .pool
                .get_mut(number)
                .expect("a sound of the pool is in it")
                .on_tracks = [0; 4];
        }
        // shortcut: a walk of every note of the pattern at each switch; keep counts per pattern if
        // a device measures it too slow
        for (track, tree) in self.project.patterns[usize::from(self.playing)]
            .tracks
            .into_iter()
            .enumerate()
        {
            for note in store.reader().notes(tree, Key::at(0, 0)) {
                self.project
                    .pool
                    .get_mut(note.sound)
                    .expect("a note's sound is in the pool")
                    .on_tracks[track] += 1;
            }
        }
    }
}
