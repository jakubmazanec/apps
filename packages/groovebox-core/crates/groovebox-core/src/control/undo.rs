//! SHIFT + CANCEL takes back the last action on the notes and a second press puts it back. One
//! action is every change to the notes from its first until nothing keeps it going (Workflow B).

use super::Control;
use super::record::Rec;
use super::view::{Cursor, scrolled};
use crate::budget;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::project::{Pattern, PatternList, Signature};
use crate::queue::Producer;
use crate::store::Store;
use crate::store::note::Key;
use crate::ui::layout::LIST_VISIBLE;

/// The kept notes, each tree held by it, each pattern's length, the list, the signature and whether
/// the next press redoes (S2): the version from before the last action, or after an undo the one
/// it took back.
pub(super) struct Kept {
    pub patterns: [Pattern; budget::PATTERNS],
    pub list: PatternList,
    pub signature: Signature,
    pub redo: bool,
}

impl Control {
    /// A change begins or joins the action (S1, S2). Unless one is open, it lets go of the kept
    /// version (`forget`), keeps the project's notes as they are before the change and opens one.
    pub(super) fn changes(&mut self, store: &mut Store<'_>) {
        if !self.open {
            self.forget(store);
            self.kept = Some(self.hold_notes(false, store));
            self.open = true;
        }
        self.removed_at = None;
    }

    /// Lets go of the kept version's trees, which wait for the report of the latest version sent
    /// (`unreported`, S12): the audio part may read a tree it switched away from until then, and
    /// the kept version's hold kept those blocks out of the waiting ring when the audio part let
    /// go.
    pub(super) fn forget(&mut self, store: &mut Store<'_>) {
        if let Some(kept) = self.kept.take() {
            for tree in kept.patterns.iter().flat_map(|pattern| pattern.tracks) {
                store.release(tree, self.unreported);
            }
        }
    }

    /// Whether at least `blocks` are free once the kept version and the NOTE edit gave way (S10).
    /// With fewer, the edit ends (`drop_grab`), and the kept version gives way when some kept tree
    /// differs from the live one and is not empty, as only such a tree frees memory when let go
    /// of: that of an ended action silently, since the change replaces it anyway, and that of the
    /// open action with "Undo lost" in red, which then lasts without undo.
    pub(super) fn room(&mut self, blocks: usize, store: &mut Store<'_>) -> bool {
        // shortcut: removals never call this; about 250 in new leaves in one pass with memory full
        // and no add between reach `Store::take`'s panic; call it for them if a pass gets that long
        if store.free() < blocks {
            // The NOTE edit holds its first tree, often undo's, so it gives way with undo.
            self.drop_grab(store);
        }
        if store.free() < blocks && self.gives_way() {
            self.forget(store);
            if self.open {
                self.say("Undo lost", RECORD);
            }
        }
        store.free() >= blocks
    }

    /// Whether letting go of the kept version frees memory (S10, S19): some kept tree differs from
    /// the live one and is not empty.
    pub(super) fn gives_way(&self) -> bool {
        self.kept.as_ref().is_some_and(|kept| {
            kept.patterns
                .iter()
                .zip(&self.project.patterns)
                .flat_map(|(kept, live)| kept.tracks.into_iter().zip(live.tracks))
                .any(|(kept, live)| kept != live && kept.0.is_some())
        })
    }

    /// Whether something keeps the action going (S1): REC on, a held step, the open menu of a cell,
    /// the removal a length or signature change or a clear runs, an erase that runs or an erase's
    /// removal that waits (S11).
    pub(super) fn going(&self) -> bool {
        self.rec == Rec::On
            || self.held_steps().next().is_some()
            || self.in_cell_menu()
            || self.trim.is_some()
            || self.erases.iter().any(Option::is_some)
            || self.removals.peek().is_some()
    }

    /// SHIFT + CANCEL (S4 to S7): with no kept version it says "Nothing to undo" in the accent.
    /// Otherwise each track whose tree the kept version holds another of takes that one back
    /// (`replace`), its own notes counted off their sounds and the kept tree's on (`counted`), each
    /// pattern of the kept list takes back its kept length, then the project takes back the kept
    /// list and the kept signature, with a new meter when the playing pattern's length or the
    /// signature changed (`send_meter`, S6), or the waiting pattern's switch again when only its
    /// length changed (`requeue`, S18), neither while the switch is set (`switch_set`), and the
    /// notes it let go of become the kept version, which the next press puts back. A pattern that
    /// leaves the list or joins it again has its notes counted off or on (`count_notes`, S5), the
    /// Patterns page's cursor stays on the list's last row or above (S7), the step cursor's bar
    /// inside the current pattern's length (`keep_bar`) and the current and the waiting pattern
    /// settle (`settle`, S19). The action ends, so the next change begins another,
    /// and a full pass records again (S5). "Undo" or "Redo" shows in the accent.
    pub(super) fn undo(
        &mut self,
        sample: u64,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) {
        let Some(Kept {
            patterns,
            list,
            signature,
            redo,
        }) = self.kept
        else {
            self.say("Nothing to undo", ACCENT);
            return;
        };
        let live = self.hold_notes(!redo, store);
        // shortcut: each slot is looked up in the other list, about 2 million comparisons at 999
        // patterns; mark the listed slots in an array as `let_go` does if a device measures undo
        // too slow
        for slot in live.list.slots() {
            if list.position(slot).is_none() {
                self.count_notes(slot, -1, store);
            }
        }
        for pattern in list.slots() {
            let kept = &patterns[usize::from(pattern)];
            self.project.patterns[usize::from(pattern)].bars = kept.bars;
            for (track, tree) in (0..).zip(kept.tracks) {
                let old = live.patterns[usize::from(pattern)].tracks[usize::from(track)];
                if tree == old {
                    continue;
                }
                // shortcut: both trees are read in full; count only the leaves they do not share
                // if a long pattern's undo is too slow on the device.
                for (counted, change) in [(old, -1), (tree, 1)] {
                    for note in store.reader().notes(counted, Key::at(0, 0)) {
                        self.counted(pattern, track, note.sound, change);
                    }
                }
                self.replace(pattern, track, tree, sample, versions, store);
            }
        }
        self.project.list = list;
        // `counted` skipped them while they were not listed.
        for slot in list.slots() {
            if live.list.position(slot).is_none() {
                self.count_notes(slot, 1, store);
            }
        }
        let cursor = &mut self.view.patterns;
        let item = cursor.item.min(usize::from(list.len()));
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, LIST_VISIBLE),
        };
        self.project.signature = signature;
        self.keep_bar();
        let playing = usize::from(self.playing);
        if (live.patterns[playing].bars, live.signature) != (patterns[playing].bars, signature) {
            self.send_meter(sample, messages, store);
        } else if let Some(queued) = self.queued.map(usize::from)
            && live.patterns[queued].bars != patterns[queued].bars
            && !self.switch_set(sample)
        {
            self.requeue(sample, messages);
        }
        self.forget(store);
        let before = live.list;
        self.kept = Some(live);
        self.open = false;
        self.full = false;
        self.settle(before, sample, messages, versions, store);
        self.say(if redo { "Redo" } else { "Undo" }, ACCENT);
    }

    /// The project's notes as they are now, kept, with every tree held.
    fn hold_notes(&self, redo: bool, store: &mut Store<'_>) -> Kept {
        for pattern in &self.project.patterns {
            for &tree in &pattern.tracks {
                store.hold(tree);
            }
        }
        Kept {
            patterns: self.project.patterns,
            list: self.project.list,
            signature: self.project.signature,
            redo,
        }
    }
}
