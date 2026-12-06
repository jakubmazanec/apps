//! COPY copies notes, never sounds, into the clipboard, which holds the tree it copied from and
//! what of it counts: its time and its sounds. A tap copies the selected sound's notes in the
//! cursor's bar, pads their sounds' when COPY is let go, T1 to T4 a track's across the pattern and
//! the arrows a region of beats on STEP or ROLL. SHIFT + COPY pastes them at the cursor, one
//! sound's notes onto the selected sound and several sounds' keeping their own (Workflow B).

use super::lanes::Lane;
use super::roll::HIGHEST;
use super::step_view::PAGE;
use super::view::{Question, Screen, StepCursor};
use super::{Control, HeaderMessage};
use crate::budget;
use crate::input::Button;
use crate::label::Label;
use crate::message::{MESSAGE_QUEUE, Message, VERSION_QUEUE, Version};
use crate::palette::{ACCENT, RECORD};
use crate::project::pool::{Pool, SoundNumber};
use crate::queue::Producer;
use crate::store::note::{Key, Note};
use crate::store::{RESERVE, Store, Tree};
use core::fmt::Write;
use core::ops::{ControlFlow, Range};

/// What the clipboard holds: notes of a track's tree, or a whole pattern (S11).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clipboard {
    Notes(Clip),
    Pattern { tracks: [Tree; 4], bars: u16 },
}

impl Clipboard {
    /// The trees it holds.
    pub(super) fn trees(&self) -> &[Tree] {
        match self {
            Self::Notes(clip) => core::slice::from_ref(&clip.tree),
            Self::Pattern { tracks, .. } => tracks,
        }
    }
}

/// Copied notes: a tree, held, and what of it was copied.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Clip {
    pub(super) tree: Tree,
    pub(super) what: Clipped,
    pub(super) sounds: Sounds,
}

/// The copied time of the clip's tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Clipped {
    /// A tapped bar, from 0. It lands in the cursor's bar.
    Bar(u16),
    /// A region: `ticks` ticks from `place` of bar `bar`, in bars of `bar_ticks` ticks. It lands
    /// on the cursor's beat.
    Region {
        bar: u16,
        place: u16,
        ticks: u32,
        bar_ticks: u32,
    },
    /// A whole pattern's notes, of pads or a track, from a pattern of this many bars. They land
    /// from bar 1.
    Pattern(u16),
}

/// The copied sounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sounds {
    /// One sound's notes, of the pitches `low..=high` for a ROLL region and of every pitch with
    /// `None`. They become the selected sound's.
    One(SoundNumber, Option<(u8, u8)>),
    /// Several sounds' notes, keeping their own.
    Several(SoundSet),
    /// Every sound's: a track.
    All,
}

/// Several sounds, a bit for each place in the pool: sound numbers are never reused, so a deleted
/// sound's place is taken out (`forget`) and the others keep theirs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SoundSet([u64; budget::POOL_SOUNDS.div_ceil(64)]);

impl SoundSet {
    pub(super) fn new() -> Self {
        Self([0; budget::POOL_SOUNDS.div_ceil(64)])
    }

    pub(super) fn insert(&mut self, pool: &Pool, sound: SoundNumber) {
        let place = pool
            .position(sound)
            .expect("a sound put in a set is in the pool");
        self.0[place / 64] |= 1 << (place % 64);
    }

    pub(super) fn contains(&self, pool: &Pool, sound: SoundNumber) -> bool {
        pool.position(sound)
            .is_some_and(|place| self.0[place / 64] & 1 << (place % 64) != 0)
    }

    pub(super) fn len(&self) -> u32 {
        self.0.iter().map(|word| word.count_ones()).sum()
    }

    /// Its sound while it holds exactly one.
    pub(super) fn only(&self, pool: &Pool) -> Option<SoundNumber> {
        let (word, bits) = self.0.iter().enumerate().find(|(_, bits)| **bits != 0)?;
        (self.len() == 1).then(|| pool.sounds()[word * 64 + bits.trailing_zeros() as usize].number)
    }

    /// Its sounds to copy: one sound's notes while it holds exactly one, several sounds' otherwise.
    pub(super) fn sounds(self, pool: &Pool) -> Sounds {
        self.only(pool)
            .map_or(Sounds::Several(self), |sound| Sounds::One(sound, None))
    }

    /// Called before `sound` is deleted from the pool: takes out its bit and moves the bits above
    /// it down one.
    pub(super) fn forget(&mut self, pool: &Pool, sound: SoundNumber) {
        let place = pool
            .position(sound)
            .expect("a sound is forgotten before its delete");
        let (word, below) = (place / 64, (1 << (place % 64)) - 1);
        let kept = self.0[word] & below;
        for at in word..self.0.len() {
            self.0[at] = self.0[at] >> 1 | self.0.get(at + 1).map_or(0, |next| next << 63);
        }
        self.0[word] = self.0[word] & !below | kept;
    }
}

/// What COPY decides while it is held: the first of the arrows, the pads and T1 to T4 used under
/// it (S4).
pub(super) enum Copying {
    /// The pads' sounds collected so far (S3).
    Pads(SoundSet),
    /// A T copied its track at its press.
    Track,
    /// The arrows grow a region (S6, S7).
    Region(Region),
}

/// The beats and the lanes or pitches COPY's arrows grow, each from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Region {
    /// STEP or ROLL, where it grows (S8).
    pub(super) screen: Screen,
    /// The beat it started on and its end's, from 0 over the pattern.
    pub(super) beats: (u32, u32),
    /// The lane (STEP, as `lanes` counts) or pitch (ROLL) it started on and its end's.
    pub(super) lanes: (u32, u32),
}

/// A paste that waits to run (S16): the sample of the press or the OK it comes from, where it
/// lands (S13), whether it keeps its undo and whether the undo gave way for it.
#[derive(Clone, Copy)]
pub(super) struct Paste {
    pub(super) sample: u64,
    pub(super) at: StepCursor,
    pub(super) keep: bool,
    pub(super) lost: bool,
    /// A whole pattern's paste into this slot (S12); none pastes notes on the current track.
    pub(super) into: Option<u16>,
}

/// The first key `ticks` ticks from the pattern's start, in bars of `bar_ticks` ticks.
fn key_at(ticks: u32, bar_ticks: u32) -> Key {
    Key::at((ticks / bar_ticks) as u16, (ticks % bar_ticks) as u16)
}

/// Whether `note` is of the pitches `low..=high`, any pitch with `None`.
fn of_pitches(pitches: Option<(u8, u8)>, note: &Note) -> bool {
    pitches.is_none_or(|(low, high)| (low..=high).contains(&note.pitch))
}

impl Clip {
    /// The copied keys of its tree.
    pub(super) fn keys(&self) -> Range<Key> {
        match self.what {
            Clipped::Bar(bar) => Key::at(bar, 0)..Key::at(bar + 1, 0),
            Clipped::Region {
                bar,
                place,
                ticks,
                bar_ticks,
            } => {
                Key::at(bar, place)
                    ..key_at(
                        u32::from(bar) * bar_ticks + u32::from(place) + ticks,
                        bar_ticks,
                    )
            }
            Clipped::Pattern(bars) => Key::at(0, 0)..Key::at(bars, 0),
        }
    }

    /// Whether `note` is a note of its sounds.
    pub(super) fn holds(&self, note: &Note, pool: &Pool) -> bool {
        match self.sounds {
            Sounds::One(sound, pitches) => note.sound == sound && of_pitches(pitches, note),
            Sounds::Several(set) => set.contains(pool, note.sound),
            Sounds::All => true,
        }
    }
}

impl Control {
    /// A tap of COPY, COPY + pads, COPY + T1 to T4 or a region (S1 to S3, S11): copies the notes
    /// of `sounds` in `what` of track `track` of pattern `pattern`. The clipboard holds the
    /// track's tree, copying no block, and lets go of the old one as a kept version does
    /// (`unreported`). It says "Kick, bar 2 copied", "Kick, 6 beats copied", "3 sounds, 6 beats
    /// copied", "Kick, 1 beat copied", "Kick copied", "3 sounds copied" or "T2 copied" in the
    /// accent, the sound's name being the message's name; with no such note it keeps the clipboard
    /// and says "Nothing to copy".
    pub(super) fn copy(
        &mut self,
        pattern: u16,
        track: u8,
        what: Clipped,
        sounds: Sounds,
        store: &mut Store<'_>,
    ) {
        let clip = Clip {
            tree: self.project.patterns[usize::from(pattern)].tracks[usize::from(track)],
            what,
            sounds,
        };
        let keys = clip.keys();
        if !store
            .reader()
            .notes(clip.tree, keys.start)
            .take_while(|note| keys.contains(&note.key()))
            .any(|note| clip.holds(&note, &self.project.pool))
        {
            self.nothing_to_copy();
            return;
        }
        self.hold_clip(Clipboard::Notes(clip), store);
        let mut text = Label::new();
        let mut name = (0, 0);
        match sounds {
            Sounds::One(sound, _) => {
                let sound = self
                    .project
                    .pool
                    .get(sound)
                    .expect("a copied sound is in the pool")
                    .name
                    .as_str();
                name.1 = sound.len();
                text.push_str(sound);
            }
            Sounds::Several(set) => {
                write!(text, "{} sounds", set.len()).expect("writing to a label never fails");
            }
            Sounds::All => {
                write!(text, "T{}", track + 1).expect("writing to a label never fails");
            }
        }
        match what {
            Clipped::Bar(bar) => write!(text, ", bar {}", bar + 1),
            Clipped::Region { ticks, .. } => {
                let beats = ticks / self.project.signature.beat_ticks();
                write!(text, ", {beats} beat{}", if beats == 1 { "" } else { "s" })
            }
            Clipped::Pattern(_) => Ok(()),
        }
        .expect("writing to a label never fails");
        text.push_str(" copied");
        self.message = Some(HeaderMessage {
            text,
            color: ACCENT,
            name,
        });
    }

    /// The clipboard takes `clipboard`, holding its trees, and lets go of the old one's as a kept
    /// version does (`unreported`).
    pub(super) fn hold_clip(&mut self, clipboard: Clipboard, store: &mut Store<'_>) {
        for &tree in clipboard.trees() {
            store.hold(tree);
        }
        if let Some(old) = self.clip.replace(clipboard) {
            for &tree in old.trees() {
                store.release(tree, self.unreported);
            }
        }
    }

    /// Says "Nothing to copy" in the accent (S1).
    pub(super) fn nothing_to_copy(&mut self) {
        self.say("Nothing to copy", ACCENT);
    }

    /// An arrow under COPY, at its press or a repeat (S6, S7). On STEP or ROLL the first one starts
    /// a region at the beat of `copy_at` and the cursor's lane, or on ROLL its pitch, unless a pad
    /// or a T decided first. Each then moves the region's end on the screen it started on: left and
    /// right a beat, up and down STEP's lane above or below and ROLL's semitone higher or lower,
    /// stopping at the pattern's first and last beat, the first and last lane, C-1 and G9. On
    /// another screen it does nothing and decides nothing.
    pub(super) fn grow_region(&mut self, button: Button) {
        let screen = self.view.screen;
        let (lane, last_lane) = if screen == Screen::Roll {
            (u32::from(self.view.roll.pitch), u32::from(HIGHEST))
        } else {
            (self.cursor_lane() as u32, self.lanes().count() as u32 - 1)
        };
        let beat = self.beat_of(self.copy_at.1);
        let mut region = match self.copying {
            None if matches!(screen, Screen::Step | Screen::Roll) => Region {
                screen,
                beats: (beat, beat),
                lanes: (lane, lane),
            },
            Some(Copying::Region(region)) if region.screen == screen => region,
            _ => return,
        };
        let (end, lane) = (&mut region.beats.1, &mut region.lanes.1);
        match (button, screen) {
            (Button::Left, _) => *end = end.saturating_sub(1),
            (Button::Right, _) => {
                *end = (*end + 1).min(
                    u32::from(self.project.patterns[usize::from(self.project.pattern)].bars)
                        * u32::from(self.project.signature.beats)
                        - 1,
                );
            }
            // STEP's lanes count down the screen and ROLL's pitches up it.
            (Button::Up, Screen::Roll) | (Button::Down, Screen::Step) => {
                *lane = (*lane + 1).min(last_lane);
            }
            _ => *lane = lane.saturating_sub(1),
        }
        self.copying = Some(Copying::Region(region));
    }

    /// The beat `at` is in, from 0 over the pattern (S6).
    fn beat_of(&self, at: StepCursor) -> u32 {
        let signature = self.project.signature;
        u32::from(at.bar) * u32::from(signature.beats)
            + u32::from(at.step) / (PAGE / u32::from(signature.unit))
    }

    /// COPY let go after its arrows grew `region` (S11, S12), whatever shows: copies the notes of
    /// its beats, cut to the pattern, on STEP of the sounds of its lanes but copy lanes and empty
    /// pads, one sound as one sound's notes, and on ROLL the selected sound's of its pitches. With
    /// no sound selected on ROLL it says "Nothing to copy".
    pub(super) fn copy_region(&mut self, region: Region, store: &mut Store<'_>) {
        let Region {
            screen,
            beats,
            lanes,
        } = region;
        let signature = self.project.signature;
        let bar_ticks = signature.bar_ticks();
        let start = beats.0.min(beats.1) * signature.beat_ticks();
        let end = ((beats.0.max(beats.1) + 1) * signature.beat_ticks()).min(
            u32::from(self.project.patterns[usize::from(self.project.pattern)].bars) * bar_ticks,
        );
        let (low, high) = (lanes.0.min(lanes.1), lanes.0.max(lanes.1));
        let sounds = if screen == Screen::Roll {
            let Some(sound) = self.track().selected_sound else {
                self.nothing_to_copy();
                return;
            };
            Sounds::One(sound, Some((low as u8, high as u8)))
        } else {
            let mut set = SoundSet::new();
            for sound in self
                .lanes()
                .skip(low as usize)
                .take((high - low + 1) as usize)
                .filter(|&lane| !matches!(lane, Lane::Pad(pad) if self.copy_of(pad).is_some()))
                .filter_map(|lane| self.lane_sound(lane))
            {
                set.insert(&self.project.pool, sound);
            }
            set.sounds(&self.project.pool)
        };
        let Key { bar, place, .. } = key_at(start, bar_ticks);
        self.copy(
            self.project.pattern,
            self.project.track,
            Clipped::Region {
                bar,
                place,
                ticks: end.saturating_sub(start),
                bar_ticks,
            },
            sounds,
            store,
        );
    }

    /// The region COPY's arrows grow, while the screen it grows on shows (S8).
    pub(super) fn shown_region(&self) -> Option<Region> {
        match self.copying {
            Some(Copying::Region(region)) if region.screen == self.view.screen => Some(region),
            _ => None,
        }
    }

    /// A sound is deleted (S17): the clipboard is emptied when its sounds are or include `sound`,
    /// or when it is a track's copy holding a note of `sound` in the copied bars or a pattern's
    /// holding one anywhere. Otherwise its set of several sounds takes the sound's place out. The
    /// pads' set collected under COPY always does, emptied clipboard or not.
    pub(super) fn empty_clip_of(&mut self, sound: SoundNumber, store: &mut Store<'_>) {
        if let Some(Copying::Pads(set)) = &mut self.copying {
            set.forget(&self.project.pool, sound);
        }
        let Some(clipboard) = self.clip else {
            return;
        };
        let holds = match clipboard {
            Clipboard::Notes(Clip {
                sounds: Sounds::One(copied, _),
                ..
            }) => copied == sound,
            Clipboard::Notes(Clip {
                sounds: Sounds::Several(set),
                ..
            }) => set.contains(&self.project.pool, sound),
            Clipboard::Notes(clip) => {
                let keys = clip.keys();
                store
                    .reader()
                    .notes(clip.tree, keys.start)
                    .take_while(|note| keys.contains(&note.key()))
                    .any(|note| note.sound == sound)
            }
            Clipboard::Pattern { tracks, .. } => tracks.iter().any(|&tree| {
                store
                    .reader()
                    .notes(tree, Key::at(0, 0))
                    .any(|note| note.sound == sound)
            }),
        };
        if holds {
            self.clip = None;
            for &tree in clipboard.trees() {
                store.release(tree, self.unreported);
            }
        } else if let Some(Clipboard::Notes(Clip {
            sounds: Sounds::Several(set),
            ..
        })) = &mut self.clip
        {
            set.forget(&self.project.pool, sound);
        }
    }

    /// The keys a paste of `what` landing at `at` covers on the current track (S13, S14): a bar's
    /// the bar of `at`, a region's its ticks from the start of the beat of `at` up to the
    /// pattern's end, a pattern's its bars from bar 1, as many as the current pattern has.
    pub(super) fn landing(&self, what: Clipped, at: StepCursor) -> Range<Key> {
        match what {
            Clipped::Bar(_) => Key::at(at.bar, 0)..Key::at(at.bar + 1, 0),
            Clipped::Region { ticks, .. } => {
                let bar_ticks = self.project.signature.bar_ticks();
                let start = self.beat_of(at) * self.project.signature.beat_ticks();
                key_at(start, bar_ticks)
                    ..key_at(
                        (start + ticks).min(
                            u32::from(
                                self.project.patterns[usize::from(self.project.pattern)].bars,
                            ) * bar_ticks,
                        ),
                        bar_ticks,
                    )
            }
            Clipped::Pattern(bars) => {
                Key::at(0, 0)
                    ..Key::at(
                        bars.min(self.project.patterns[usize::from(self.project.pattern)].bars),
                        0,
                    )
            }
        }
    }

    /// The notes of the current track that a paste of `sounds` replaces where it lands (S15): one
    /// sound's paste the selected sound's, a ROLL region's of its pitches only, several sounds'
    /// those sounds', a track's every note.
    pub(super) fn replaced(&self, sounds: Sounds) -> impl Fn(&Note) -> bool + '_ {
        move |note| match sounds {
            Sounds::One(_, pitches) => {
                Some(note.sound) == self.track().selected_sound && of_pitches(pitches, note)
            }
            Sounds::Several(set) => set.contains(&self.project.pool, note.sound),
            Sounds::All => true,
        }
    }

    /// SHIFT + COPY at `sample` (S13, S16) pastes the clipboard on the current track at the cursor
    /// as shown then (`cursor_at`), and a copied pattern onto the current pattern (`paste_pattern`,
    /// S12). With an empty clipboard it says "Nothing to paste", and with one sound's notes and no
    /// sound selected "No sound selected on T1", both in the accent. When the `cut_cost` of the
    /// notes it replaces is over `UNDO_BLOCKS` it asks "Can't undo. Paste on T1?" first; otherwise
    /// the paste waits, keeping its undo, and `step` runs it before any later event
    /// (`next_paste`).
    pub(super) fn shift_copy(&mut self, sample: u64, store: &Store<'_>) {
        let Some(Clipboard::Notes(Clip { what, sounds, .. })) = self.clip else {
            self.paste_pattern(self.project.pattern, sample, store);
            return;
        };
        if matches!(sounds, Sounds::One(..)) && self.selected().is_none() {
            let mut text = Label::<32>::new();
            write!(text, "No sound selected on T{}", self.project.track + 1)
                .expect("writing to a label never fails");
            self.say(text.as_str(), ACCENT);
            return;
        }
        let at = self.cursor_at(sample);
        let (count, cost) = {
            let (tree, keys, replaced) = (
                self.track_tree(),
                self.landing(what, at),
                self.replaced(sounds),
            );
            (
                store
                    .reader()
                    .notes(tree, keys.start)
                    .take_while(|note| keys.contains(&note.key()))
                    .filter(|note| replaced(note))
                    .count(),
                store.cut_cost(tree, keys.start, keys.end, &replaced),
            )
        };
        if cost > budget::UNDO_BLOCKS {
            self.view.question = Some(Question::Paste {
                count: count as u32,
                at,
            });
        } else {
            self.paste = Some(Paste {
                sample,
                at,
                keep: true,
                lost: false,
                into: None,
            });
        }
    }

    /// The waiting paste (S14 to S16), which runs once no version waits for its report, so that
    /// every free block can be taken. It builds the current track's new tree on the side. A
    /// track's paste from a pattern at least as long starts from the clip's tree without the notes
    /// the track no longer fits. Any other starts from the track's tree without the notes it
    /// replaces where it lands (`landing`, `replaced`), the removal taking blocks only while its
    /// `cut_cost` leaves them, and then the clip's notes of its sounds (`holds`) come in key order,
    /// each taking blocks only while `RESERVE` are free: a bar's moved into the bar it lands in, a
    /// region's keeping their distance in ticks from its start (counted in the copy's bars) and
    /// one sound's made the selected sound's. A note landing outside the landing time or past a
    /// bar's end is dropped; pitches and lengths stay. Short of room it lets go of what it built,
    /// so nothing changed: when the kept version frees memory (`gives_way`) it gives way as in
    /// `room` and the paste breaks, to try again once the reports are in; otherwise it says "Not
    /// enough memory" in red, "Not enough memory. Undo lost" when the undo gave way for this paste,
    /// and ends. Done, the replaced notes are counted off the old tree and the pasted ones on the
    /// new one, and the track takes the tree (`edit`) at the paste's sample; then it lets go of the
    /// undo unless the paste `keep`s it, and ends. A pattern's paste is a track's from a pattern
    /// at least as long on each of the four tracks (`next_pattern_paste`).
    pub(super) fn next_paste(
        &mut self,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let paste @ Paste {
            sample, at, keep, ..
        } = self.paste.expect("`step` pastes only while a paste waits");
        let clip = match self
            .clip
            .expect("no event empties the clipboard while a paste waits")
        {
            Clipboard::Notes(clip) => clip,
            Clipboard::Pattern { tracks, bars } => {
                return self.next_pattern_paste(paste, tracks, bars, messages, versions, store);
            }
        };
        let (pattern, track) = (self.project.pattern, self.project.track);
        let old = self.track_tree();
        let ticks = self.project.signature.bar_ticks();
        let keys = self.landing(clip.what, at);
        let fits = |note: &Note| keys.contains(&note.key()) && u32::from(note.place) < ticks;
        let shared = matches!(
            (clip.what, clip.sounds),
            (Clipped::Pattern(bars), Sounds::All)
                if bars >= self.project.patterns[usize::from(pattern)].bars
        );
        let selected = self.track().selected_sound;
        let (from, removed) = if shared {
            (clip.tree, Key::at(0, 0)..Key::MAX)
        } else {
            (old, keys.clone())
        };
        // A track's notes all come with its tree.
        let clipped = if shared {
            Key::MAX..Key::MAX
        } else {
            clip.keys()
        };
        let built = 'build: {
            let replaced = self.replaced(clip.sounds);
            let goes = |note: &Note| if shared { !fits(note) } else { replaced(note) };
            if store.free() < store.cut_cost(from, removed.start, removed.end, goes) {
                break 'build None;
            }
            let mut tree = store.remove(from, removed.start, removed.end, goes);
            store.hold(tree);
            let mut cursor = store.reader().seek(clip.tree, clipped.start);
            while let Some(note) = store
                .reader()
                .peek(&cursor)
                .filter(|note| clipped.contains(&note.key()))
            {
                store.reader().advance(&mut cursor);
                if !clip.holds(&note, &self.project.pool) {
                    continue;
                }
                let Key { bar, place, .. } = match clip.what {
                    Clipped::Bar(_) => Key::at(at.bar, note.place),
                    // As far from the landing's start as from the region's, in the copy's bars.
                    Clipped::Region {
                        bar,
                        place,
                        bar_ticks,
                        ..
                    } => key_at(
                        u32::from(keys.start.bar) * ticks
                            + u32::from(keys.start.place)
                            + u32::from(note.bar - bar) * bar_ticks
                            + u32::from(note.place)
                            - u32::from(place),
                        ticks,
                    ),
                    Clipped::Pattern(_) => note.key(),
                };
                let note = Note {
                    bar,
                    place,
                    sound: match clip.sounds {
                        Sounds::One(..) => {
                            selected.expect("one sound's paste waits with a sound selected")
                        }
                        Sounds::Several(_) | Sounds::All => note.sound,
                    },
                    ..note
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
            }
            Some(tree)
        };
        let Some(tree) = built else {
            return self.short_of_room(paste, store);
        };
        // shortcut: the landing range of both trees is read in full, as `undo` reads them; count
        // only the leaves they do not share if a long track's paste is too slow on the device
        for (counted, change) in [(old, -1), (tree, 1)] {
            for note in store
                .reader()
                .notes(counted, keys.start)
                .take_while(|note| keys.contains(&note.key()))
            {
                if self.replaced(clip.sounds)(&note) {
                    self.counted(pattern, track, note.sound, change);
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

    /// The waiting paste of a pattern's four trees `tracks` of `bars` bars into its slot (S12).
    /// Each track's new tree is the copied one less the notes past `bars` or past a bar's end,
    /// built on the side while the removal's `cut_cost` leaves blocks; all four are built before
    /// any track takes its tree, so short of room nothing changes (`short_of_room`). Done, the
    /// pattern's change begins or joins the action (`changes`, S15), the pattern takes `bars`,
    /// changed when they differ, each track's old notes are counted off and the new ones on, and
    /// the track takes its tree (`replace`). Then it lets go of the undo unless the paste `keep`s
    /// it, and a new length of the playing pattern goes to both sequencers (`send_meter`), of the
    /// waiting one into its switch (`requeue`), neither once the switch is set (`switch_set`); the
    /// step cursor's bar stays inside the current pattern's length (`keep_bar`).
    fn next_pattern_paste(
        &mut self,
        paste: Paste,
        tracks: [Tree; 4],
        bars: u16,
        messages: &mut Producer<'_, Message, MESSAGE_QUEUE>,
        versions: &mut Producer<'_, Version, VERSION_QUEUE>,
        store: &mut Store<'_>,
    ) -> ControlFlow<()> {
        let slot = paste.into.expect("a pattern's paste waits with its slot");
        let ticks = self.project.signature.bar_ticks();
        let goes = |note: &Note| note.bar >= bars || u32::from(note.place) >= ticks;
        let mut built = [Tree(None); 4];
        for (track, tree) in tracks.into_iter().enumerate() {
            if store.free() < store.cut_cost(tree, Key::at(0, 0), Key::MAX, goes) {
                for tree in built {
                    store.release(tree, None);
                }
                return self.short_of_room(paste, store);
            }
            built[track] = store.remove(tree, Key::at(0, 0), Key::MAX, goes);
            store.hold(built[track]);
        }
        self.changes(store);
        let pattern = &mut self.project.patterns[usize::from(slot)];
        let old_bars = core::mem::replace(&mut pattern.bars, bars);
        pattern.changed |= old_bars != bars;
        for (track, tree) in (0..).zip(built) {
            let old = self.project.patterns[usize::from(slot)].tracks[usize::from(track)];
            // shortcut: both trees are read in full, as `undo` reads them; count only the leaves
            // they do not share if a long pattern's paste is too slow on the device
            for (counted, change) in [(old, -1), (tree, 1)] {
                for note in store.reader().notes(counted, Key::at(0, 0)) {
                    self.counted(slot, track, note.sound, change);
                }
            }
            self.replace(slot, track, tree, paste.sample, versions, store);
            store.release(tree, None);
        }
        if !paste.keep {
            self.forget(store);
        }
        if old_bars != bars {
            self.keep_bar();
            if slot == self.playing {
                self.send_meter(paste.sample, messages, store);
            } else if Some(slot) == self.queued && !self.switch_set(paste.sample) {
                self.requeue(paste.sample, messages);
            }
        }
        self.paste = None;
        ControlFlow::Continue(())
    }

    /// A waiting paste short of room, which changed nothing (`next_paste`): when the kept version
    /// frees memory (`gives_way`) it gives way as in `room` and the paste breaks, to try again once
    /// the reports are in; otherwise it says "Not enough memory" in red, "Not enough memory. Undo
    /// lost" when the undo gave way for this paste, and ends.
    fn short_of_room(&mut self, paste: Paste, store: &mut Store<'_>) -> ControlFlow<()> {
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
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sound_set_holds_sounds_by_their_place_in_the_pool() {
        let mut pool = Pool::new();
        let [syn_1, syn_2, syn_3] = [(); 3].map(|()| pool.new_synth().unwrap());
        let mut set = SoundSet::new();
        set.insert(&pool, syn_1);
        set.insert(&pool, syn_3);
        assert_eq!(
            [syn_1, syn_2, syn_3].map(|sound| set.contains(&pool, sound)),
            [true, false, true]
        );
        assert_eq!((set.len(), set.only(&pool)), (2, None));
        let mut alone = SoundSet::new();
        alone.insert(&pool, syn_3);
        assert_eq!(alone.only(&pool), Some(syn_3));

        set.forget(&pool, syn_2);
        pool.delete(syn_2);
        assert!(set.contains(&pool, syn_1) && set.contains(&pool, syn_3));
        assert_eq!(set.len(), 2);

        // Places 64 and 65 move down across the set's words.
        let mut pool = Pool::new();
        let sounds = [(); 66].map(|()| pool.new_synth().unwrap());
        let mut set = SoundSet::new();
        set.insert(&pool, sounds[64]);
        set.insert(&pool, sounds[65]);
        set.forget(&pool, sounds[0]);
        pool.delete(sounds[0]);
        assert!(set.contains(&pool, sounds[64]) && set.contains(&pool, sounds[65]));
        assert_eq!(set.len(), 2);
    }
}
