//! SHIFT + step switches to another pattern, and the current pattern follows the playing one
//! (Workflow B).

use super::Control;
use crate::audio::CHUNK;
use crate::budget;
use crate::message::{MESSAGE_QUEUE, Message, MessageKind, VERSION_QUEUE, Version};
use crate::queue::Producer;
use crate::sequencer::Meter;
use crate::store::note::Key;
use crate::store::{Store, Tree};

impl Control {
    /// SHIFT + step on the pattern in slot `pattern` (S1, S2), unless it asks for what is asked
    /// already: the playing pattern with none waiting, or the waiting one. A pattern never changed
    /// first takes the playing one's length (S6). Stopped, it then becomes the playing and the
    /// current pattern (`follow_pattern`), both sequencers take its meter at once (`send_meter`)
    /// and its four trees are published. Playing, the count-in included, its four trees are
    /// published as the waiting pattern's, or with the playing pattern's step four empty trees drop
    /// the one waiting, and the switch goes out (`requeue`).
    pub(super) fn switch_pattern(
        &mut self,
        pattern: u16,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let waiting = (pattern != self.playing).then_some(pattern);
        if waiting == self.queued {
            return;
        }
        let bars = self.project.patterns[usize::from(self.playing)].bars;
        let new = &mut self.project.patterns[usize::from(pattern)];
        if !new.changed {
            new.bars = bars;
            // A switch is no action, so undo and redo leave the length it gave (S18).
            if let Some(kept) = &mut self.kept {
                kept.patterns[usize::from(pattern)].bars = bars;
            }
        }
        let stopped = self.player.run().is_none();
        if stopped {
            self.playing = pattern;
            self.follow_pattern(store);
            self.send_meter(sample, messages, store);
        }
        for (track, tree) in (0..).zip(waiting.map_or([Tree(None); 4], |waiting| {
            self.project.patterns[usize::from(waiting)].tracks
        })) {
            self.publish(track, tree, !stopped, sample, versions, store);
        }
        if !stopped {
            self.queued = waiting;
            self.requeue(sample, messages);
        }
    }

    /// While playing, sends the waiting pattern's switch at the first start of bar 1 a chunk past
    /// both the edit lead and the latest version's moment, so the audio part holds the waiting
    /// trees before it (`next_start`, S3), and gives it to the control part's own sequencer; with
    /// no pattern waiting it drops the switch.
    pub(super) fn requeue(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let meter = self.queued.map(|pattern| Meter {
            tick: self
                .player
                .next_start((sample + budget::EDIT_LEAD as u64).max(self.moment) + CHUNK as u64),
            bar: 0,
            bars: self.project.patterns[usize::from(pattern)].bars,
            signature: self.project.signature,
        });
        self.send(sample, MessageKind::Queue { meter }, messages);
        self.player.queue(meter);
    }

    /// Whether the waiting switch is set: a switch asked for at `sample`, or at the latest step's
    /// `until` when that is later, would wait for the end after it (`requeue`, S3). Anything sent
    /// about it then may reach the audio part before or after its takeover.
    pub(super) fn switch_set(&self, sample: u64) -> bool {
        self.player
            .switch_tick()
            .is_some_and(|tick| self.player.sample_at(tick) < self.set_before(sample))
    }

    /// The sample a waiting switch is set before, measured at `sample` (`switch_set`).
    pub(super) fn set_before(&self, sample: u64) -> u64 {
        // A removal or a paste runs in a later step with its change's sample.
        (sample.max(self.now) + budget::EDIT_LEAD as u64).max(self.moment) + CHUNK as u64
    }

    /// Whether the waiting pattern took over in the control part's own sequencer, at its advance
    /// to `sample` or at STOP (answer 1). It becomes the playing pattern, none waits and none
    /// stands in (`stand_in`, S18), and the one that played is kept with the switch's tick as the
    /// one that ended (`ended`, S11). Each track's tree is published again, and the tree it
    /// replaced is let go of with that version's number, as only its report comes once the audio
    /// part is past the switch (`unreported`, S15). The running erases end at the switch's sample,
    /// their removal in the pattern that played, and go on in the new one (`end_erases`,
    /// `erase_on`, S9). Then the current pattern follows (`follow_pattern`), and when the new
    /// playing pattern's length or the signature changed while the switch was set, both sequencers
    /// get its meter (`send_meter`).
    pub(super) fn switched(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> bool {
        let Some((ended, switch)) = self.player.take_ended() else {
            return false;
        };
        // None runs at STOP's takeover, where a stopped sequencer has no sample for the switch.
        if self.erases.iter().any(Option::is_some) {
            let erases = self.erases;
            let at = self.player.sample_at(switch.tick);
            self.end_erases(None, at, true, messages);
            self.erase_on(erases, at);
        }
        self.ended = Some((self.playing, switch.tick));
        self.playing = self
            .queued
            .take()
            .expect("only a waiting pattern takes over");
        self.stand_in = false;
        for (track, (tree, old)) in (0..).zip(
            self.project.patterns[usize::from(self.playing)]
                .tracks
                .into_iter()
                .zip(ended),
        ) {
            self.publish(track, tree, false, sample, versions, store);
            store.release(old, self.unreported);
        }
        self.follow_pattern(store);
        if (switch.bars, switch.signature)
            != (
                self.project.patterns[usize::from(self.playing)].bars,
                self.project.signature,
            )
        {
            self.send_meter(sample, messages, store);
        }
        true
    }

    /// The pattern a take starting at `tick` goes into: the waiting one from its switch's tick on,
    /// the one the last switch ended before its tick, else the playing one (answer 2, S11).
    pub(super) fn pattern_at(&self, tick: u64) -> u16 {
        match (self.queued, self.player.switch_tick(), self.ended) {
            (Some(queued), Some(switch), _) if tick >= switch => queued,
            (_, _, Some((ended, end))) if tick < end => ended,
            _ => self.playing,
        }
    }

    /// Unless a step is held or the NOTE panel is open, the playing pattern becomes the current
    /// one while it is listed, else the waiting one while that is (S20), the cursor's bar stays
    /// inside its length (S7) and each sound's notes on each of its tracks are counted again (S8,
    /// S17).
    pub(super) fn follow_pattern(&mut self, store: &Store<'_>) {
        let Some(followed) = [Some(self.playing), self.queued]
            .into_iter()
            .flatten()
            .find(|&slot| self.project.list.position(slot).is_some())
        else {
            return;
        };
        if self.project.pattern == followed
            || self.held_steps().next().is_some()
            || self.view.note_panel.is_some()
        {
            return;
        }
        self.project.pattern = followed;
        let steps = &mut self.view.steps;
        steps.bar = steps
            .bar
            .min(self.project.patterns[usize::from(followed)].bars - 1);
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
        for (track, tree) in self.project.patterns[usize::from(followed)]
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
