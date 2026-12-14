//! PATTERN's Patterns page: New, then a picker for each pattern of the list (Workflow A).

use super::Control;
use super::clipboard::{Clipboard, Paste};
use super::pages::PATTERNS;
use super::view::{Cursor, PatternAction, Picker, Question, Screen, StepCursor, moved, scrolled};
use crate::budget;
use crate::input::Button;
use crate::label::Label;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::project::{Pattern, PatternList};
use crate::queue::Producer;
use crate::store::note::Key;
use crate::store::{Store, Tree};
use crate::ui::layout::LIST_VISIBLE;
use core::fmt::Write;

impl Control {
    /// Whether PATTERN shows its Patterns page.
    pub(super) fn on_patterns(&self) -> bool {
        self.view.screen == Screen::Pattern && self.page(Screen::Pattern) == Some(PATTERNS)
    }

    /// An arrow, - or + on the Patterns page moves its cursor over New and the listed patterns as
    /// in a list (`moved`) by as many rows as fit (S7).
    pub(super) fn move_in_patterns(&mut self, button: Button) {
        let cursor = &mut self.view.patterns;
        let item = moved(
            button,
            cursor.item,
            usize::from(self.project.list.len()),
            LIST_VISIBLE,
        );
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, LIST_VISIBLE),
        };
    }

    /// OK on the Patterns page: on New it adds a pattern (`new_pattern`), on a pattern it opens
    /// the pattern's picker (S8). What opens takes the arrows, - and + that are held, as a picker
    /// does.
    pub(super) fn ok_in_patterns(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        match self.view.patterns.item {
            0 => self.new_pattern(sample, messages, versions, store),
            item => {
                self.view
                    .highlight(Picker::Pattern(self.project.list.slot(item as u16 - 1)), 0);
                self.end_held_repeats();
            }
        }
    }

    /// Whether the list may switch patterns: not while a step is held, as its action is still
    /// going, and not once the waiting switch is set (S9, S10).
    pub(super) fn may_switch(&self, sample: u64) -> bool {
        self.held_steps().next().is_none() && !self.switch_set(sample)
    }

    /// NEW (S9): adds an empty pattern at the end of the list, and of the kept version's, and
    /// switches to it as SHIFT + step does (`switch_pattern`). It is no action, so undo and redo
    /// leave the pattern listed, and the kept version's slot takes its length and trees too
    /// (S9), letting go of those the kept copy held. With no slot free, as with 999 patterns
    /// listed, it says "999 patterns at most" in red; with no internal number left it does nothing
    /// (S3).
    pub(super) fn new_pattern(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        if !self.may_switch(sample) {
            return;
        }
        let Some(slot) = self.fresh_slot(store) else {
            if self.project.next_number < u16::MAX {
                self.say("999 patterns at most", RECORD);
            }
            return;
        };
        self.project.list.push(slot);
        if let Some(kept) = &mut self.kept {
            kept.list.push(slot);
            for tree in kept.patterns[usize::from(slot)].tracks {
                store.release(tree, self.unreported);
            }
            kept.patterns[usize::from(slot)] = self.project.patterns[usize::from(slot)];
        }
        self.stand_in = false;
        self.switch_pattern(slot, sample, messages, versions, store);
    }

    /// The lowest slot that no list has (the project's or the kept version's) and nothing names
    /// (`names`), so undo never finds its slot taken (S2). It lets go of the trees the slot still
    /// holds, and becomes an empty pattern of 1 bar, never changed, with the next internal number
    /// (S3), whose notes storage does not hold (S6); none while no slot is free or no number is
    /// left.
    pub(super) fn fresh_slot(&mut self, store: &mut Store<'_>) -> Option<u16> {
        let number = self.project.next_number;
        // shortcut: a project that made 65,534 patterns gets no more; widen `number` to `u32` if
        // one ever does
        let next = number.checked_add(1)?;
        let slot = (0..budget::PATTERNS as u16).find(|&slot| {
            !self.names(slot)
                && self.project.list.position(slot).is_none()
                && self
                    .kept
                    .as_ref()
                    .is_none_or(|kept| kept.list.position(slot).is_none())
        })?;
        let pattern = &mut self.project.patterns[usize::from(slot)];
        for tree in pattern.tracks {
            store.release(tree, self.unreported);
        }
        *pattern = Pattern {
            bars: 1,
            tracks: [Tree(None); 4],
            changed: false,
            number,
            notes: 0,
        };
        self.project.next_number = next;
        self.written[usize::from(slot)] = false;
        Some(slot)
    }

    /// COPY on the pattern in `slot` (S11): the clipboard holds its four trees and its length
    /// (`hold_clip`), and it says "Pattern 3 copied" in the accent. A pattern with no notes says
    /// "Nothing to copy" and keeps the clipboard.
    pub(super) fn copy_pattern(&mut self, slot: u16, store: &mut Store<'_>) {
        let Pattern {
            bars,
            tracks,
            notes,
            ..
        } = self.project.patterns[usize::from(slot)];
        if notes == 0 {
            self.nothing_to_copy();
            return;
        }
        self.hold_clip(Clipboard::Pattern { tracks, bars }, store);
        let mut text = Label::<32>::new();
        write!(
            text,
            "Pattern {} copied",
            self.project
                .list
                .position(slot)
                .expect("a copied pattern is listed")
                + 1
        )
        .expect("writing to a label never fails");
        self.say(text.as_str(), ACCENT);
    }

    /// PASTE on the pattern in `slot` at `sample` (S12): with no pattern copied it says "Nothing to
    /// paste" in the accent. A pattern with notes asks first (`ask_pattern`); otherwise the paste
    /// waits, keeping its undo, and `step` runs it before any later event (`next_paste`).
    pub(super) fn paste_pattern(&mut self, slot: u16, sample: u64, store: &Store<'_>) {
        if !matches!(self.clip, Some(Clipboard::Pattern { .. })) {
            self.say("Nothing to paste", ACCENT);
            return;
        }
        if self.project.patterns[usize::from(slot)].notes == 0 {
            self.paste = Some(Paste {
                sample,
                at: StepCursor { bar: 0, place: 0 },
                keep: true,
                lost: false,
                into: Some(slot),
            });
        } else {
            self.ask_pattern(PatternAction::Paste, slot, store);
        }
    }

    /// Asks `action` on the pattern in `slot`, "Can't undo." first when the `cut_cost` of its four
    /// trees together is over `UNDO_BLOCKS`, as `ask_clear` counts a whole track's.
    pub(super) fn ask_pattern(&mut self, action: PatternAction, slot: u16, store: &Store<'_>) {
        let Pattern { tracks, notes, .. } = self.project.patterns[usize::from(slot)];
        self.view.question = Some(Question::Pattern {
            action,
            slot,
            count: notes,
            undoable: tracks
                .iter()
                .map(|&tree| store.cut_cost(tree, Key::at(0, 0), Key::MAX, |_| true))
                .sum::<usize>()
                <= budget::UNDO_BLOCKS,
        });
    }

    /// OK on the Clear question (S13, S15): each track of the pattern in `slot` takes an empty tree
    /// (`edit`) with its notes counted off, in one change that begins or joins the action
    /// (`changes`) and whose undo is let go of unless it `keep`s it. The length and "changed" stay.
    pub(super) fn clear_pattern(
        &mut self,
        slot: u16,
        keep: bool,
        sample: u64,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.changes(store);
        if !keep {
            self.forget(store);
        }
        self.count_notes(slot, -1, store);
        for track in 0..4 {
            self.edit(slot, track, Tree(None), sample, versions, store);
        }
    }

    /// OK on the Delete question (answer 1, S15, S16): the pattern in `slot` leaves the list with
    /// its notes counted off (S5), in a change that begins or joins the action (`changes`) and
    /// whose undo is let go of unless it `keep`s it. The ones after it move up a number, and while
    /// fewer than 16 are left an empty pattern joins at the end (`fresh_slot`), never in the slot
    /// undo can bring back (S2). Then the current and the waiting pattern settle (`settle`).
    pub(super) fn delete_pattern(
        &mut self,
        slot: u16,
        keep: bool,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        self.changes(store);
        if !keep {
            self.forget(store);
        }
        self.count_notes(slot, -1, store);
        let before = self.project.list;
        self.project
            .list
            .remove(before.position(slot).expect("a deleted pattern is listed"));
        if self.project.list.len() < 16
            && let Some(refill) = self.fresh_slot(store)
        {
            self.project.list.push(refill);
        }
        self.settle(before, sample, messages, versions, store);
    }

    /// After the list changed from `before` (S16 to S19), as in a switch (`switch_pattern`):
    /// stopped, a current pattern that left it gives way to the pattern now at its number, or the
    /// last, while one out of it before stays until a switch (S19). Playing, unless the switch is
    /// set: a playing pattern that left it with none waiting plays to its end, the pattern now at
    /// its number waiting as its stand-in (`stand_in`, S18); a waiting pattern that left it drops
    /// its switch, or while the playing one is not listed the pattern now at its number waits
    /// instead as a stand-in (S17); a playing pattern listed again drops its stand-in's switch
    /// (S19).
    pub(super) fn settle(
        &mut self,
        before: PatternList,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let list = &self.project.list;
        let listed = |slot| list.position(slot).is_some();
        let left = |slot| !listed(slot) && before.position(slot).is_some();
        let at_its_number = |slot| {
            list.slot(
                before
                    .position(slot)
                    .expect("a pattern that left the list was listed")
                    .min(list.len() - 1),
            )
        };
        let pattern = if self.player.run().is_none() {
            if !left(self.project.pattern) {
                return;
            }
            at_its_number(self.project.pattern)
        } else if self.switch_set(sample) {
            // shortcut: an undo or redo within ~21 ms of a switch that takes the waiting pattern
            // out of the list lets it take over and play on unlisted until the next switch; settle
            // it at the takeover if anyone meets it
            return;
        } else {
            match self.queued {
                // After the shortcut above a pattern can play that was not listed before either.
                None if left(self.playing) => {
                    self.stand_in = true;
                    at_its_number(self.playing)
                }
                Some(queued) if left(queued) && !listed(self.playing) => {
                    self.stand_in = true;
                    at_its_number(queued)
                }
                Some(queued) if !listed(queued) || self.stand_in && listed(self.playing) => {
                    self.stand_in = false;
                    self.playing
                }
                _ => return,
            }
        };
        self.switch_pattern(pattern, sample, messages, versions, store);
    }

    /// Lets go of the trees of each slot that is not listed and that nothing names (`names`, S2),
    /// once the latest version sent is reported (`unreported`), as the audio part may still read
    /// them. A kept version holds its own, so undo can still bring them back.
    pub(super) fn let_go(&mut self, store: &mut Store<'_>) {
        let mut listed = [false; budget::PATTERNS];
        for slot in self.project.list.slots() {
            listed[usize::from(slot)] = true;
        }
        for slot in 0..budget::PATTERNS as u16 {
            let tracks = self.project.patterns[usize::from(slot)].tracks;
            if !listed[usize::from(slot)] && tracks != [Tree(None); 4] && !self.names(slot) {
                for tree in tracks {
                    store.release(tree, self.unreported);
                }
                self.project.patterns[usize::from(slot)].tracks = [Tree(None); 4];
            }
        }
    }

    /// Counts every note of the pattern in `slot` off its sounds and the pattern with a `change`
    /// of -1, or on with 1 (`counted`, S5).
    pub(super) fn count_notes(&mut self, slot: u16, change: i32, store: &Store<'_>) {
        for (track, tree) in (0..).zip(self.project.patterns[usize::from(slot)].tracks) {
            for note in store.reader().notes(tree, Key::at(0, 0)) {
                self.counted(slot, track, note.sound, change);
            }
        }
    }

    /// Whether something still names `slot` (S1): the current, playing, waiting or ended pattern,
    /// the pattern of a take, a trim, a removal or a paste that waits, and while CANCEL or COPY is
    /// held the pattern it went down on.
    pub(super) fn names(&self, slot: u16) -> bool {
        [self.project.pattern, self.playing].contains(&slot)
            || self.buttons.is_held(Button::Cancel) && self.cancel_at.0 == slot
            || self.buttons.is_held(Button::Copy) && self.copy_at.0 == slot
            || self.queued == Some(slot)
            // shortcut: a played-out deleted pattern's blocks stay until the next switch or PLAY,
            // as `ended` names its slot for late hits; stop naming it once the output delay has
            // passed if note memory runs short
            || self.ended.is_some_and(|(ended, _)| ended == slot)
            || self.notes.patterns().any(|pattern| pattern == slot)
            || self.trim.is_some_and(|trim| trim.pattern == slot)
            || self.removals.iter().any(|(_, _, pattern)| pattern == slot)
            || self.paste.is_some_and(|paste| paste.into == Some(slot))
    }
}
