//! CANCEL held with a pad or with T1 to T4 clears a sound's or a track's notes, and held with a pad
//! while playing erases a sound's notes as the music passes (Workflow B).

use super::Control;
use super::bars::{Cut, Trim};
use super::notes::Source;
use super::steps::is_of;
use super::view::Question;
use crate::budget;
use crate::keys::Chord;
use crate::message::{MESSAGE_QUEUE, Message, MessageKind, VERSION_QUEUE, Version};
use crate::project::pool::SoundNumber;
use crate::queue::Producer;
use crate::sequencer::ERASES;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};

/// A running erase (S8): the source whose release ends it, the sound and pitch it silences on the
/// current track, the first tick due at its hit, or at the last jump it went on through, and that
/// tick's place with the swing taken out, in the count-in the pattern's start, as a run tick and a
/// key, and the furthest such run tick due while it is held (`reach_erases`).
#[derive(Clone, Copy)]
pub(super) struct Erasing {
    source: Source,
    sound: SoundNumber,
    pitch: Option<Chord>,
    tick: u64,
    straight: u64,
    from: Key,
    reached: u64,
}

impl Control {
    /// CANCEL + a pad while stopped or CANCEL + T1 to T4 (S6): asks to clear `notes`, a sound's
    /// notes or those at a chord's pitches, or with none every note, on track `track` of the
    /// current pattern, and asks nothing when there are none. As a length cut's, its undo is kept
    /// when the blocks it holds and the removal copies (`cut_cost`) are at most `UNDO_BLOCKS` and
    /// leave `RESERVE` of the free blocks (S7); a whole track's takes an empty tree and copies
    /// nothing, so only the first counts.
    pub(super) fn ask_clear(
        &mut self,
        track: u8,
        notes: Option<(SoundNumber, Option<Chord>)>,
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
            undoable: cost <= budget::UNDO_BLOCKS
                && (notes.is_none() || store.free() >= cost + RESERVE),
        });
    }

    /// OK on the Clear question (S6, S7): a change to the notes that begins or joins the action
    /// (`changes`) and whose undo is let go of unless it `keep`s it. A whole track takes an empty
    /// tree (`edit`), its notes counted off their sounds. A sound's notes, or a chord's, go by a
    /// removal over the whole pattern (`Cut::Notes`), which `step` runs bar by bar before any later
    /// event (`next_removal`), so it never needs more blocks than are free.
    pub(super) fn clear(
        &mut self,
        track: u8,
        notes: Option<(SoundNumber, Option<Chord>)>,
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

    /// CANCEL + a pad or a key at `sample` while playing, the count-in included (S8): unless the
    /// sound has no notes on the current track, `source` erases already or `ERASES` run, both
    /// sequencers start nothing of `sound`, of `pitch` or of every pitch, on the track from then
    /// on (`Erase`). The erase keeps the first tick due at the hit and its place, in the count-in
    /// the pattern's start, from which its removal takes the notes (S10).
    pub(super) fn erase(
        &mut self,
        source: Source,
        sound: SoundNumber,
        pitch: Option<Chord>,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let track = self.project.track;
        if self
            .project
            .pool
            .get(sound)
            .expect("a pointed sound is in the pool")
            .on_tracks[usize::from(track)]
            == 0
            || self
                .erases
                .iter()
                .flatten()
                .any(|erasing| erasing.source == source)
        {
            return;
        }
        let (tick, straight, from) = self.due(sample);
        let Some(slot) = self.erases.iter_mut().find(|slot| slot.is_none()) else {
            return;
        };
        *slot = Some(Erasing {
            source,
            sound,
            pitch,
            tick,
            straight,
            from,
            reached: straight,
        });
        self.send(
            sample,
            MessageKind::Erase {
                track,
                sound,
                pitch,
            },
            messages,
        );
        self.player.erase(track, sound, pitch);
    }

    /// Ends the erase of `of`, or every erase with none, at `sample` (S9, S10). Each ended erase's
    /// removal waits in `removals` with `sample` and the playing pattern, and `step` runs it before
    /// any later event: it takes the notes that went silent, those starting from the erase's tick
    /// up to the first tick due at its end, or every note of its sound once it lasted a pass or
    /// more; none when it ends in the count-in. STOP and a jump end the erases at `sample`
    /// (`ended_by_transport`), as both sequencers drop every erase at STOP and keep them running
    /// through a jump, where `erase_on` starts them again. Otherwise they end at `until`, the
    /// moment the removal's version plays: `EDIT_LEAD` after `sample` and never before the latest
    /// version's moment (`moment`); one `EndErase` tells both sequencers, naming the erase of `of`
    /// or none.
    pub(super) fn end_erases(
        &mut self,
        of: Option<Source>,
        sample: u64,
        ended_by_transport: bool,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
    ) {
        let until = if ended_by_transport {
            sample
        } else {
            (sample + budget::EDIT_LEAD as u64).max(self.moment)
        };
        let track = self.project.track;
        let mut ended = None;
        for slot in 0..ERASES {
            let Some(erasing) = self.erases[slot]
                .take_if(|erasing| of.is_none_or(|source| erasing.source == source))
            else {
                continue;
            };
            ended = Some(erasing);
            if let Some(cut) = self.silenced(erasing, self.player.due_tick(until)) {
                self.removals
                    .push((cut, sample, self.playing))
                    .expect("`step` runs every removal before a later event ends erases");
            }
        }
        if !ended_by_transport && let Some(erasing) = ended {
            let of = of.map(|_| (track, erasing.sound, erasing.pitch));
            self.send(sample, MessageKind::EndErase { of, until }, messages);
            self.player.end_erase(of, until);
        }
    }

    /// After a jump at `sample`, the erases it ended (`erases`) go on in its new run (S9), each as
    /// if hit again there (`due`), so a release removes only what went silent after the jump.
    pub(super) fn erase_on(&mut self, erases: [Option<Erasing>; ERASES], sample: u64) {
        self.erases = erases.map(|slot| {
            slot.map(|erasing| {
                // Per running erase: a first PLAY's count-in must never reach `next_bar_line(0)`.
                let (tick, straight, from) = self.due(sample);
                Erasing {
                    tick,
                    straight,
                    from,
                    reached: straight,
                    ..erasing
                }
            })
        });
    }

    /// The cut of what `erasing` silenced on the current track of the playing pattern before tick
    /// `end` (S10): its sound's notes heard from its tick up to the furthest straight tick it
    /// reached, `end`'s counted, every one once that is a pass or more, and none when `end` is not
    /// past its tick, as in the count-in, or it reached no further than its start.
    fn silenced(&self, erasing: Erasing, end: u64) -> Option<Cut> {
        let pass = u64::from(self.project.patterns[usize::from(self.playing)].bars)
            * u64::from(self.project.signature.bar_ticks());
        // shortcut: a meter change during the hold is read at the end, so a note can stay
        // silent once or go after sounding; keep each erase's meter if Milestone 5's pattern
        // switches make that common
        let reached = self
            .player
            .straight_tick(end, self.swing())
            .max(erasing.reached);
        let (bar, place) = self
            .player
            .place(reached)
            .filter(|_| end > erasing.tick && reached > erasing.straight)?;
        let (from, to) = if end - erasing.tick >= pass {
            (Key::at(0, 0), Key::MAX)
        } else {
            // A bar has 30,720 ticks at most, which fits.
            (erasing.from, Key::at(bar, place as u16))
        };
        Some(Cut::Notes {
            track: self.project.track,
            sound: erasing.sound,
            pitch: erasing.pitch,
            from,
            to,
        })
    }

    /// Whether the screen leaves out `note` of the current track at `sample` (answer 4): a running
    /// erase silenced it up to the tick the music's line shows, or a removal that waits or runs
    /// takes it, an ended erase's or a clear's, so nothing comes back before it lands.
    pub(super) fn erased(&self, note: &Note, sample: u64) -> bool {
        // shortcut: works out each running erase's cut again for every note drawn; build the cuts
        // once a step if the device's redraw time matters
        self.erases
            .iter()
            .flatten()
            .filter_map(|&erasing| self.silenced(erasing, self.player.tick_at(sample) + 1))
            .chain(self.removals.iter().map(|(cut, ..)| cut))
            .chain(self.trim.map(|trim| trim.cut))
            .any(|cut| {
                matches!(cut, Cut::Notes { track, .. } if track == self.project.track)
                    && cut.takes(note)
            })
    }

    /// The first tick due at `sample` and its place with the swing taken out, as a run tick and a
    /// key, in the count-in the pattern's start (S8).
    fn due(&self, sample: u64) -> (u64, u64, Key) {
        let (tick, straight, (bar, place)) = if self.player.counting_in(sample) {
            let (start, bar) = self.player.next_bar_line(sample);
            (start, start, (bar, 0))
        } else {
            let tick = self.player.due_tick(sample);
            let straight = self.player.straight_tick(tick, self.swing());
            (
                tick,
                straight,
                self.player
                    .place(straight)
                    .expect("a tick past the count-in is in the pattern"),
            )
        };
        // A bar has 30,720 ticks at most, which fits.
        (tick, straight, Key::at(bar, place as u16))
    }

    /// Each running erase reaches the straight tick due at `sample` with the swing in force, so a
    /// later turn of SWING or GRID keeps what went silent before it.
    pub(super) fn reach_erases(&mut self, sample: u64) {
        if self.erases.iter().any(Option::is_some) {
            let straight = self
                .player
                .straight_tick(self.player.due_tick(sample), self.swing());
            for erasing in self.erases.iter_mut().flatten() {
                erasing.reached = erasing.reached.max(straight);
            }
        }
    }
}
