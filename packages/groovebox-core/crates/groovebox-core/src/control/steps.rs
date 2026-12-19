//! The step buttons, OK and CANCEL enter and remove the selected sound's notes, and the versions
//! of a track that give its notes to the audio part (Workflow B).

use super::Control;
use super::clipboard::key_at;
use super::step_view::grid_step;
use super::view::{NotePanel, Screen, StepCursor};
use crate::budget;
use crate::extras::Extras;
use crate::keys::Chord;
use crate::message::{VERSION_QUEUE, Version};
use crate::palette::RECORD;
use crate::project::Signature;
use crate::project::pool::SoundNumber;
use crate::project::track::PadMode;
use crate::queue::Producer;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::ops::Range;

/// The keys of the notes that start in the 480 ticks from `at`, on into the next bar.
pub(super) fn sixteenth(at: StepCursor, signature: Signature) -> Range<Key> {
    let bar_ticks = signature.bar_ticks();
    Key::at(at.bar, at.place)
        ..key_at(
            u32::from(at.bar) * bar_ticks + u32::from(at.place) + 480,
            bar_ticks,
        )
}

/// The keys of the notes that start in the grid step of `at`.
pub(super) fn grid_keys(at: StepCursor, grid: u32, signature: Signature) -> Range<Key> {
    let (first, end) = grid_step(at, grid, signature);
    Key::at(at.bar, first)..Key::at(at.bar, end)
}

/// Whether `note` is a note of `sound` at a pitch of `pitch`, or of any pitch with none: a ROLL
/// cell's notes are one pitch, a key's its chord's and a STEP cell's every pitch.
pub(super) fn is_of(note: &Note, sound: SoundNumber, pitch: Option<Chord>) -> bool {
    note.sound == sound && pitch.is_none_or(|chord| chord.contains(note.pitch))
}

impl Control {
    /// A tap of step `button` (0 to 15) on the page the step buttons show (S1 to S5) acts on the
    /// bar and sixteenth the button showed when it went down (`pressed`, S16), at every grid: the
    /// cursor's place goes to the sixteenth, and a step past the bar's end does nothing. With a
    /// selected sound, the sound's notes that start in the sixteenth are removed (`remove_notes`),
    /// whatever their pitch, and with none there a note goes in at the sixteenth (`enter_note`).
    pub(super) fn tap_step(
        &mut self,
        button: u8,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let place = self.pressed[usize::from(button)];
        if u32::from(place.place) >= self.project.signature.bar_ticks() {
            return;
        }
        self.view.steps.place = place.place;
        if !self.remove_notes(
            self.project.pattern,
            sixteenth(place, self.project.signature),
            None,
            sample,
            versions,
            store,
        ) {
            self.enter_note(place, None, sample, versions, store);
        }
    }

    /// OK on the cursor's cell of STEP or ROLL: where the selected sound has no note starting in
    /// the cell, the cursor's grid step, of the row's pitch on ROLL, a note goes in at the cell's
    /// start (`enter_note`). Where it has, the NOTE panel opens on Pitch, the step cursor takes the
    /// cell as shown, following stops and the held arrows, - and + stop repeating (S11).
    pub(super) fn ok_on_cell(
        &mut self,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let Some(sound) = self.selected() else {
            return;
        };
        let place = self.cursor_at(sample);
        let pitch = self.cell_pitch();
        let keys = grid_keys(place, self.grid(), self.project.signature);
        if store
            .reader()
            .notes(self.track_tree(), keys.start)
            .take_while(|note| keys.contains(&note.key()))
            .any(|note| is_of(&note, sound.number, pitch))
        {
            self.view.steps = place;
            self.view.following = false;
            self.view.note_panel = Some(NotePanel {
                item: 0,
                from: place,
                nudge: 0,
            });
            self.end_held_repeats();
            return;
        }
        self.enter_note(place, pitch, sample, versions, store);
    }

    /// The pitch a cell is of: ROLL's row, and none on STEP, where a cell holds every pitch.
    pub(super) fn cell_pitch(&self) -> Option<Chord> {
        (self.view.screen == Screen::Roll).then_some(Chord::note(self.view.roll.pitch))
    }

    /// Removes the notes of the selected sound that start at `keys` of pattern `pattern`, of
    /// `pitch` or of every pitch, and says whether there were any. A removal may use the reserve
    /// (S19).
    pub(super) fn remove_notes(
        &mut self,
        pattern: u16,
        keys: Range<Key>,
        pitch: Option<Chord>,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> bool {
        let Some(sound) = self.track().selected_sound else {
            return false;
        };
        let (tree, removed) =
            self.cleared(pattern, self.tree_in(pattern), keys, sound, pitch, store);
        if removed == 0 {
            return false;
        }
        self.edit(pattern, self.project.track, tree, sample, versions, store);
        store.release(tree, None);
        true
    }

    /// Enters a note of the selected sound at `place` at each pitch of `chord`. Each is a grid step
    /// long, has velocity 127 and no pressure curve. Without `chord` it is where the sound plays
    /// unchanged in PADS mode, and in KEYS mode the last key played, or pad 1's chord before any
    /// key (S7). With fewer than `RESERVE` blocks free once undo gave way (`room`), no note goes
    /// in, and "Not enough memory" shows in red instead (S19).
    pub(super) fn enter_note(
        &mut self,
        place: StepCursor,
        chord: Option<Chord>,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let Some(&sound) = self.selected() else {
            return;
        };
        if !self.room(RESERVE, store) {
            self.say("Not enough memory", RECORD);
            return;
        }
        let tree = self.added(
            self.track_tree(),
            place,
            sound.number,
            chord.unwrap_or(match self.track().mode {
                PadMode::Pads => Chord::note(sound.unchanged_pitch()),
                PadMode::Keys => self
                    .track()
                    .last_key
                    .or(self.keyboard().chord(0))
                    .expect("pad 1 plays the root, at most B8"),
            }),
            store,
        );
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

    /// `tree` without the notes of `sound` that start at `keys`, of `pitch` or of every pitch, and
    /// how many went, each off its counts in pattern `pattern`. It holds the tree it makes before
    /// it lets go of `tree`, unless that is the track's in `pattern` (the order of
    /// `next_removal`), and gives `tree` itself when nothing goes. The caller passes the tree to
    /// `edit` and then lets go of it.
    pub(super) fn cleared(
        &mut self,
        pattern: u16,
        tree: Tree,
        keys: Range<Key>,
        sound: SoundNumber,
        pitch: Option<Chord>,
        store: &mut Store<'_>,
    ) -> (Tree, u32) {
        let mut removed = 0;
        let kept = store.remove(tree, keys.start, keys.end, |note| {
            let taken = is_of(note, sound, pitch);
            removed += u32::from(taken);
            taken
        });
        if kept != tree {
            self.hold_over(pattern, tree, kept, store);
        }
        self.counted(pattern, self.project.track, sound, -(removed as i32));
        (kept, removed)
    }

    /// `tree` with a step-entered note of `sound` at each pitch of `chord` at `at`, a grid step
    /// long at velocity 127 with no curve, each counted. It holds the tree it makes before it lets
    /// go of `tree`, unless that is the track's (the order of `next_removal`), and the caller
    /// passes the tree to `edit` and then lets go of it.
    pub(super) fn added(
        &mut self,
        mut tree: Tree,
        at: StepCursor,
        sound: SoundNumber,
        chord: Chord,
        store: &mut Store<'_>,
    ) -> Tree {
        for pitch in chord.pitches() {
            let note = Note {
                bar: at.bar,
                place: at.place,
                length: self.grid(),
                sound,
                pitch,
                velocity: 127,
                curve: None,
                extras: Extras::NEW,
            };
            let added = store.insert(tree, note).0;
            self.hold_over(self.project.pattern, tree, added, store);
            self.counted(self.project.pattern, self.project.track, sound, 1);
            tree = added;
        }
        tree
    }

    /// Holds `made`, which `old` was edited into, and lets go of `old` unless it is the track's in
    /// pattern `pattern`: the track keeps its own tree until `edit`.
    pub(super) fn hold_over(&self, pattern: u16, old: Tree, made: Tree, store: &mut Store<'_>) {
        store.hold(made);
        if old != self.tree_in(pattern) {
            store.release(old, None);
        }
    }

    /// The current track's tree.
    pub(super) fn track_tree(&self) -> Tree {
        self.tree_in(self.project.pattern)
    }

    /// The current track's tree in pattern `pattern`.
    fn tree_in(&self, pattern: u16) -> Tree {
        self.project.patterns[usize::from(pattern)].tracks[usize::from(self.project.track)]
    }

    /// A change to the notes, which begins or joins the action (`changes`): track `track` of
    /// pattern `pattern` takes `tree` (`replace`).
    pub(super) fn edit(
        &mut self,
        pattern: u16,
        track: u8,
        tree: Tree,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.changes(store);
        self.replace(pattern, track, tree, sample, versions, store);
    }

    /// Track `track` of pattern `pattern` takes `tree` in place of its own, which it lets go of
    /// once the latest version sent is reported (`unreported`, S15): a version reaches the old tree
    /// only through the audio part's own hold (`publish`), and a tree of a pattern that played a
    /// moment ago waits for that report. The playing pattern's track is published, and the waiting
    /// one's as queued; another pattern's sends nothing (S14), and so does either once the waiting
    /// switch is set (`switch_set`): the takeover publishes the new pattern's trees as they are
    /// then. Storage no longer holds the pattern's notes (S6), and the project is unsaved from
    /// `sample`, also where no input changed it, as when a count-in's takes go in (S5).
    pub(super) fn replace(
        &mut self,
        pattern: u16,
        track: u8,
        tree: Tree,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let old = core::mem::replace(
            &mut self.project.patterns[usize::from(pattern)].tracks[usize::from(track)],
            tree,
        );
        store.hold(tree);
        store.release(old, self.unreported);
        self.written[usize::from(pattern)] = false;
        self.unsaved_at(sample);
        if (pattern == self.playing || Some(pattern) == self.queued) && !self.switch_set(sample) {
            self.publish(
                track,
                tree,
                pattern != self.playing,
                sample,
                versions,
                store,
            );
        }
    }

    /// Sends the version in which track `track` of the playing pattern plays `tree`, or with
    /// `queued` of the waiting one, numbered from the messages' count. Its moment is `EDIT_LEAD`
    /// after `sample` and never before the moment before it, or the sample of its replay record
    /// (`stamped`, S18). The audio part holds the tree from now on, and the blocks of the tree it
    /// held before for that track and pattern wait for this version's report. It is the latest
    /// version sent until that report (`unreported`). The control part's own sequencer plays the
    /// tree at once, or queues it.
    pub(super) fn publish(
        &mut self,
        track: u8,
        tree: Tree,
        queued: bool,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let number = self.next_number;
        self.next_number += 1;
        self.unreported = Some(number);
        self.moment = self.stamped(number, (sample + budget::EDIT_LEAD as u64).max(self.moment));
        versions
            .push(Version {
                number,
                moment: self.moment,
                track,
                tree,
                queued,
            })
            .expect("the step leaves room for every version of an event");
        store.hold(tree);
        if queued {
            store.release(self.player.queued_tree(track), Some(number));
            self.player.queue_tree(track, tree);
        } else {
            store.release(self.player.tree(track), Some(number));
            self.player.switch(track, tree, &store.reader());
        }
    }
}
