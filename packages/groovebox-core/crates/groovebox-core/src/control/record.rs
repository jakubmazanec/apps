//! REC, the count-in and the notes recorded (Workflow B).

use super::Control;
use super::notes::{self, Plays, Source, Take};
use crate::audio::CHUNK;
use crate::extras::Extras;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::RECORD;
use crate::param::VELOCITY;
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::repeat::RepeatChange;
use crate::sequencer::Run;
use crate::store::curve::Curve;
use crate::store::note::Note;
use crate::store::{RESERVE, Store, Tree};

/// Whether REC is on, off or armed for the next PLAY or during the count-in (S3). An armed REC's
/// run times its blink while stopped, from the press that armed it (S7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rec {
    Off,
    Armed(Run),
    On,
}

impl Control {
    /// REC at its press, which sends nothing (S3). While stopped or during the count-in it arms
    /// and disarms; while playing it drops in or out. Arming and a drop in start a pass that is not
    /// full (S14), and turning off ends the held takes there (`end_takes`, S11).
    pub(super) fn press_rec(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.rec = match self.rec {
            Rec::Off if self.player.run().is_none() || self.player.counting_in(sample) => {
                self.full = false;
                Rec::Armed(Run {
                    anchor: sample,
                    tick: 0,
                    tempo: self.project.tempo,
                })
            }
            Rec::Off => {
                self.full = false;
                Rec::On
            }
            Rec::Armed(_) | Rec::On => Rec::Off,
        };
        if self.rec == Rec::Off {
            self.end_takes(sample, versions, store);
        }
    }

    /// An armed REC whose player plays past its count-in at `sample` turns on (S5), and the takes
    /// let go of in the count-in go in there (`go_in`); it gives whether REC turned on. Arming
    /// started the pass, which stays full if a take of the count-in filled it (S14).
    pub(super) fn count_in_over(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> bool {
        let over = matches!(self.rec, Rec::Armed(_))
            && self.player.run().is_some()
            && !self.player.counting_in(sample);
        if over {
            self.rec = Rec::On;
            self.go_in(sample, versions, store);
        }
        over
    }

    /// The take of a hit at `sample` that plays `sound` at `velocity`, on the current track, while
    /// REC is on or armed during the count-in (S9): its tick less the output delay, its start
    /// snapped with QUANTIZE on (S10) and stored with the track's swing taken out, the pattern that
    /// start lands in (`pattern_at`) and the sample of the start as heard in its pass (S12).
    /// None for a start before the pattern's start, and while the pass is full, which shows "Full"
    /// again (S14).
    pub(super) fn take(&mut self, sound: SoundNumber, velocity: u8, sample: u64) -> Option<Take> {
        if !(self.rec == Rec::On
            || matches!(self.rec, Rec::Armed(_)) && self.player.counting_in(sample))
        {
            return None;
        }
        if self.full {
            self.say("Full", RECORD);
            return None;
        }
        let tick = self.played_tick(sample);
        let swing = self.swing();
        let start = if self.project.quantize {
            self.player.snap(tick, swing)
        } else {
            tick
        };
        let stored = self.player.straight_tick(start, swing);
        let (bar, place) = self.player.place(stored)?;
        Some(Take {
            pattern: self.pattern_at(start),
            sound,
            velocity,
            tick,
            bar,
            // A bar has 30,720 ticks at most, which fits.
            place: place as u16,
            // A start snapped back has passed, and may lie before the run's first tick.
            due: self
                .player
                .sample_at(self.player.swung_tick(stored, swing).max(tick)),
            pressed: false,
            curve: None,
        })
    }

    /// Pressure `value` at `sample` from `source`, or from the channel for every held note with
    /// `None`: it goes into the curve of each such note that records, which starts at its first
    /// pressure (`Curve::start`, S15) once undo gave way to its first block (`room`, S10). Its
    /// ticks are counted from the hit's. With VELOCITY on it is the velocity, at least 1, of the
    /// repeat the source holds, or with `None` of each repeat a MIDI note holds (S9).
    pub(super) fn pressure(
        &mut self,
        source: Option<Source>,
        value: u8,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if self.settings.get(VELOCITY.id) == 1 {
            let velocity = value.max(1);
            for source in (0..=127)
                .map(Source::Midi)
                .filter(|_| source.is_none())
                .chain(source)
            {
                if let Some(Plays::Repeat(id)) = self.notes.note(source).map(|note| note.plays)
                    && self
                        .player
                        .repeating(id)
                        .is_some_and(|running| running.velocity != velocity)
                {
                    self.change_repeat(sample, id, RepeatChange::Velocity(velocity), messages);
                }
            }
        }
        // Notes record only while the player plays, which alone has ticks.
        if self.notes.taken().next().is_none() {
            return;
        }
        let starts = |take: &mut Take| take.curve.is_none() && !take.pressed;
        if match source {
            Some(source) => self.notes.take_mut(source).is_some_and(starts),
            None => self
                .notes
                .taken()
                .filter_map(|note| note.take.as_mut())
                .any(starts),
        } {
            // `Curve::start` takes a block only while more than `RESERVE` are free.
            self.room(RESERVE + 1, store);
        }
        let tick = self.played_tick(sample);
        let press = |take: &mut Take| {
            let ticks = tick.saturating_sub(take.tick);
            match &mut take.curve {
                Some(curve) => curve.point(store, ticks, value),
                None if !take.pressed => take.curve = Curve::start(store, ticks, value),
                None => {}
            }
            take.pressed = true;
        };
        match source {
            Some(source) => self.notes.take_mut(source).into_iter().for_each(press),
            None => self
                .notes
                .taken()
                .filter_map(|note| note.take.as_mut())
                .for_each(press),
        }
    }

    /// The run's tick of an input at `sample`, less the output delay (S8).
    fn played_tick(&self, sample: u64) -> u64 {
        self.player
            .tick_at(sample.saturating_sub(u64::from(self.output_delay)))
    }

    /// The release of `note` from `source` at `sample`, less the output delay: what it recorded
    /// waits (`Notes::wait`) and goes in at once (`go_in`), or at the first beat when let go of in
    /// the count-in (`count_in_over`). A second take of `source` let go of in the count-in takes
    /// the first one's place, and the first one's curve goes back.
    pub(super) fn keep(
        &mut self,
        source: Source,
        note: notes::Note,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if note.take.is_none() {
            return;
        }
        if let Some(curve) = self
            .notes
            .wait(source, note, self.played_tick(sample))
            .and_then(|(note, _)| note.take?.curve)
        {
            store.give_back(curve.block());
        }
        if !self.player.counting_in(sample) {
            self.go_in(sample, versions, store);
        }
    }

    /// REC turning off, STOP or a jump at `sample` (S11): every held take ends there, less the
    /// output delay, and goes in (`go_in`). During the count-in nothing has played, so the takes go
    /// instead, held or let go of, each giving back its curve. The notes stay on without their
    /// takes, so their release adds nothing.
    pub(super) fn end_takes(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if self.player.counting_in(sample) {
            for note in self.notes.taken() {
                if let Some(curve) = note.take.take().and_then(|take| take.curve) {
                    store.give_back(curve.block());
                }
            }
            for waiting in self.notes.waiting() {
                if let Some(curve) = waiting.take().and_then(|(note, _)| note.take?.curve) {
                    store.give_back(curve.block());
                }
            }
            return;
        }
        // Notes record only while the player plays, which alone has ticks.
        if self.notes.taken().next().is_some() {
            self.notes.end_takes(self.played_tick(sample));
        }
        self.go_in(sample, versions, store);
    }

    /// At `sample`, every take that waits goes into its track's tree (`recorded`), and each track
    /// takes all of its own at once (`edit`), in track order.
    fn go_in(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        while let Some((track, pattern)) = self
            .notes
            .waiting()
            .flatten()
            .map(|(note, _)| {
                (
                    note.track,
                    note.take.expect("a note waits with its take").pattern,
                )
            })
            .min()
        {
            let old = self.project.patterns[usize::from(pattern)].tracks[usize::from(track)];
            let mut tree = old;
            // `let else` rather than `while let`, whose iterator would borrow the notes for the
            // body.
            loop {
                let Some((note, end)) = self
                    .notes
                    .waiting()
                    .find(|waiting| {
                        waiting.is_some_and(|(note, _)| {
                            note.track == track
                                && note.take.is_some_and(|take| take.pattern == pattern)
                        })
                    })
                    .and_then(Option::take)
                else {
                    break;
                };
                tree = self.recorded(tree, note, end, store);
            }
            if tree != old {
                self.edit(pattern, track, tree, sample, versions, store);
                store.release(tree, None);
            }
        }
    }

    /// `tree`, the tree of the track and pattern of `note`'s take or one made from it, with a note
    /// the take recorded at each pitch of `note`'s chord, ended at tick `end` (S8, S11): as long as
    /// it was held from its tick before snapping, at least 1 tick and at most the pattern. It holds
    /// the tree it makes before it lets go of `tree`, unless that is the track's, replaces a note
    /// of the same sound, pitch and start (counting each only when it replaced none) and raises
    /// `moment` past the start's sample in its pass (S12). Each note takes the take's curve, which
    /// goes back first when fewer than `RESERVE` blocks are free with it once undo gave way
    /// (`room`, S10; Project model: the curve gives way first). It gives `tree` itself for a take
    /// it drops: one whose sound left the pool or whose bar or place no longer fits the pattern,
    /// and any once the pass is full or with fewer than `RESERVE` blocks free even without its
    /// curve, which make the pass full and show "Full" (S13, S14). A dropped take gives its curve
    /// back. Its length is counted with the swing of its note's track taken out of both ends
    /// (answer 1).
    fn recorded(
        &mut self,
        mut tree: Tree,
        note: notes::Note,
        end: u64,
        store: &mut Store<'_>,
    ) -> Tree {
        let take = note.take.expect("a recorded note has a take");
        let pattern = self.project.patterns[usize::from(take.pattern)];
        let bar_ticks = self.project.signature.bar_ticks();
        let fits = self.project.pool.get(take.sound).is_some()
            && take.bar < pattern.bars
            && u32::from(take.place) < bar_ticks;
        let mut curve = take.curve.map(|curve| curve.block());
        // A dropped take gives its curve back below, so it costs no undo.
        if fits
            && !self.full
            && !self.room(RESERVE, store)
            && let Some(block) = curve.take()
        {
            store.give_back(block);
        }
        if !fits || self.is_full(store) {
            if let Some(block) = curve {
                store.give_back(block);
            }
            return tree;
        }
        // shortcut: SWING or GRID turned while held sets both ends by the new swing but `due` by
        // the old, so a raise can play the note twice; keep the swing in `Take` if it shows
        let swing = self.project.tracks[usize::from(note.track)].swing();
        for pitch in note.chord.pitches() {
            // Each leaf entry holds the shared curve, so it goes with the last note (S8).
            tree = self.insert(
                tree,
                take.pattern,
                note.track,
                Note {
                    bar: take.bar,
                    place: take.place,
                    // A pattern of 64 bars of 30,720 ticks fits.
                    length: self
                        .player
                        .straight_tick(end, swing)
                        .saturating_sub(self.player.straight_tick(take.tick, swing))
                        .clamp(1, u64::from(pattern.bars) * u64::from(bar_ticks))
                        as u32,
                    sound: take.sound,
                    pitch,
                    velocity: take.velocity,
                    curve,
                    extras: Extras::NEW,
                },
                take.due,
                store,
            );
        }
        tree
    }

    /// Whether the pass is full (S14): it was, or fewer than `RESERVE` blocks are free once undo
    /// gave way (`room`), which makes it full and shows "Full" (S13).
    fn is_full(&mut self, store: &mut Store<'_>) -> bool {
        if self.full || !self.room(RESERVE, store) {
            self.full = true;
            self.say("Full", RECORD);
        }
        self.full
    }

    /// `tree`, the tree of track `track` and pattern `pattern` or one made from it, with `note`
    /// put in: it holds the tree it makes before it lets go of `tree`, unless that is the track's,
    /// replaces a note of the same sound, pitch and start (counting each only when it replaced
    /// none) and raises `moment` a chunk past `due`, the sample of the note's start in its pass
    /// (S12), as the audio part takes a version before it plays the notes since the last chunk.
    fn insert(
        &mut self,
        tree: Tree,
        pattern: u16,
        track: u8,
        note: Note,
        due: u64,
        store: &mut Store<'_>,
    ) -> Tree {
        let (made, replaced) = store.insert(tree, note);
        store.hold(made);
        if tree != self.project.patterns[usize::from(pattern)].tracks[usize::from(track)] {
            store.release(tree, None);
        }
        self.counted(pattern, track, note.sound, i32::from(replaced.is_none()));
        self.moment = self.moment.max(due + CHUNK as u64);
        made
    }

    /// At `sample`, the steps heard while REC is on or armed (`repeated`) go in (S13): each as an
    /// ordinary note at its grid position without a curve, in the pattern that position lands in
    /// (`pattern_at`), and each track takes all of its steps in one pattern at once (`edit`), in
    /// track order, as `go_in` does. A step that counts for a tick before the pattern's start is
    /// dropped, so only one armed in the count-in that counts for the pattern's first tick waits
    /// for the count-in's end (`count_in_over`). One whose sound left the pool is dropped, and so
    /// are all once the pass is full (`is_full`), which shows "Full". Each raises `moment` past
    /// the later of its position as heard and the tick it was heard at (`insert`), so the pattern
    /// does not play it again: a position snapped back can lie before the run's first tick, which
    /// a tempo change moves. It gives whether it edited, as the event after it waits for room.
    pub(super) fn put_repeats(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> bool {
        // Each step is popped once and pushed back to stay, which the room it left allows.
        for _ in 0..self.repeated.iter().count() {
            if let Some(step) = self.repeated.pop()
                && self.rec != Rec::Off
                && self.player.place(step.2).is_some()
            {
                let _ = self.repeated.push(step);
            }
        }
        if self.rec != Rec::On {
            return false;
        }
        let mut edited = false;
        while let Some((track, pattern)) = self
            .repeated
            .iter()
            .map(|(track, _, tick, _)| (track, self.pattern_at(tick)))
            .min()
        {
            let old = self.project.patterns[usize::from(pattern)].tracks[usize::from(track)];
            let mut tree = old;
            for _ in 0..self.repeated.iter().count() {
                let Some(step @ (on, note, tick, heard)) = self.repeated.pop() else {
                    break;
                };
                if (on, self.pattern_at(tick)) != (track, pattern) {
                    let _ = self.repeated.push(step);
                } else if self.project.pool.get(note.sound).is_some() && !self.is_full(store) {
                    tree = self.insert(
                        tree,
                        pattern,
                        track,
                        note,
                        self.player.sample_at(
                            self.player
                                .swung_tick(tick, self.project.tracks[usize::from(track)].swing())
                                .max(self.player.tick_at(heard)),
                        ),
                        store,
                    );
                }
            }
            if tree != old {
                self.edit(pattern, track, tree, sample, versions, store);
                store.release(tree, None);
                edited = true;
            }
        }
        edited
    }
}
