use super::pool::SoundNumber;
use crate::keys::Chord;
use crate::param::{
    self, ARP_MODE, ENTRIES, GRID, MUTE, ParamId, RANGE, REPEAT_LENGTH, SWING, Scope,
};
use crate::repeat::RepeatSettings;
use crate::swing::Swing;

/// The values a track holds: one for each `Track` entry of the master list, in list order.
pub const TRACK_VALUES: usize = param::count(ENTRIES, Scope::Track);
/// The values an effect slot holds: one for each `Slot` entry of the master list, in list order.
pub const SLOT_VALUES: usize = param::count(ENTRIES, Scope::Slot);

/// The highest octave: C8, whose pad 1 plays MIDI note 108. The lowest is 0 (C0, note 12).
pub const MAX_OCTAVE: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PadMode {
    /// A pad plays its own sound at C4.
    Pads,
    /// The pads are a keyboard that plays the selected sound.
    Keys,
}

/// What an effect slot holds (S2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Empty = 0,
    Delay = 1,
    Reverb = 2,
}

impl Effect {
    /// Every effect, in key order, as the Type picker lists them.
    pub const ALL: [Self; 3] = [Self::Empty, Self::Delay, Self::Reverb];

    /// Its permanent key: 0, 1 and 2.
    pub const fn key(self) -> u16 {
        self as u16
    }

    /// The name that Type, the Type picker and the slot's tile and page show.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "Empty",
            Self::Delay => "Delay",
            Self::Reverb => "Reverb",
        }
    }
}

/// An effect slot: its effect and the values of every effect type, in list order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub effect: Effect,
    pub values: [i32; SLOT_VALUES],
}

impl Slot {
    /// `effect` with every value at its default.
    pub const fn new(effect: Effect) -> Self {
        Self {
            effect,
            values: param::defaults(ENTRIES, Scope::Slot),
        }
    }

    /// The value of the `Slot` entry `id`.
    ///
    /// # Panics
    ///
    /// When `id` is not a `Slot` entry: an ID comes from the master list.
    pub fn value(&self, id: ParamId) -> i32 {
        self.values[Self::place(id)]
    }

    /// Stores the value, stopping it at the entry's lowest or highest value.
    pub fn set(&mut self, id: ParamId, value: i32) {
        let entry = param::entry(id);
        self.values[Self::place(id)] = value.clamp(entry.low, entry.high);
    }

    /// The place of the entry `id` among the slot's values.
    pub fn place(id: ParamId) -> usize {
        param::position(ENTRIES, Scope::Slot, id).expect("every ID in use is a slot entry")
    }
}

/// Moves the item at `from` to `to`; the items between move one place towards `from` (S3).
pub fn move_item<T>(items: &mut [T], from: u8, to: u8) {
    let (from, to) = (usize::from(from), usize::from(to));
    if from < to {
        items[from..=to].rotate_left(1);
    } else {
        items[to..=from].rotate_right(1);
    }
}

/// What a track keeps: its 12 pads, what is selected, the pad mode and the octave. It also keeps
/// its level, its mute and its effect slots.
///
/// The selection rule: when `selected_pad` is `Some(p)`, `selected_sound` is `pads[p]`. `select`,
/// `select_sound` and `put` keep it, so a pad or the selection changes through them and never by
/// writing the fields. When `selected_pad` is `None` the sound was selected on no pad, as POOL does
/// through `select_sound`, and putting a sound on a pad leaves `selected_sound` alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Track {
    pub pads: [Option<SoundNumber>; 12],
    pub selected_pad: Option<u8>,
    pub selected_sound: Option<SoundNumber>,
    pub mode: PadMode,
    /// 0 to `MAX_OCTAVE`.
    pub octave: u8,
    /// The chord of the last key played in KEYS mode, by a pad or by a MIDI note that KEYS mode
    /// plays, whether or not a sound played it, or the chord a stored shape was played as. A step
    /// entered in KEYS mode gets it, or pad 1's chord (`Keyboard::chord`) while it is `None`, before
    /// any key has been played.
    pub last_key: Option<Chord>,
    /// TRACK_LEVEL, MUTE, GRID, SWING, CHORD, OWN_SHAPE, REPEAT, ARP_MODE, RANGE and REPEAT_LENGTH,
    /// in list order.
    pub values: [i32; TRACK_VALUES],
    /// Slots 1 to 6 in chain order: a delay, a reverb and four empty in a new track (S2).
    pub slots: [Slot; 6],
}

impl Track {
    /// A track with empty pads, pad 1 selected, PADS mode and octave 4, on which no key has been
    /// played.
    pub const fn new() -> Self {
        let empty = Slot::new(Effect::Empty);
        Self {
            pads: [None; 12],
            selected_pad: Some(0),
            selected_sound: None,
            mode: PadMode::Pads,
            octave: 4,
            last_key: None,
            values: param::defaults(ENTRIES, Scope::Track),
            slots: [
                Slot::new(Effect::Delay),
                Slot::new(Effect::Reverb),
                empty,
                empty,
                empty,
                empty,
            ],
        }
    }

    /// Selects pad `pad` (0 to 11) and its sound, which is none when the pad is empty.
    pub fn select(&mut self, pad: u8) {
        self.selected_pad = Some(pad);
        self.selected_sound = self.pads[usize::from(pad)];
    }

    /// Selects `sound` and the first pad that holds it, or no pad when none does.
    pub fn select_sound(&mut self, sound: SoundNumber) {
        self.selected_pad = (0..12).find(|&pad| self.pads[usize::from(pad)] == Some(sound));
        self.selected_sound = Some(sound);
    }

    /// Empties every pad that holds `sound`. A selection of `sound` on no pad goes back to pad 1.
    pub fn remove(&mut self, sound: SoundNumber) {
        for pad in 0..12 {
            if self.pads[usize::from(pad)] == Some(sound) {
                self.put(pad, None);
            }
        }
        if self.selected_pad.is_none() && self.selected_sound == Some(sound) {
            self.select(0);
        }
    }

    /// Puts `sound` on pad `pad` (0 to 11), or empties the pad. When the pad is the selected pad,
    /// the sound becomes the selected one too.
    pub const fn put(&mut self, pad: u8, sound: Option<SoundNumber>) {
        self.pads[pad as usize] = sound;
        if matches!(self.selected_pad, Some(selected) if selected == pad) {
            self.selected_sound = sound;
        }
    }

    /// The value of the `Track` entry `id`.
    ///
    /// # Panics
    ///
    /// When `id` is not a `Track` entry: an ID comes from the master list.
    pub fn value(&self, id: ParamId) -> i32 {
        self.values[Self::place(id)]
    }

    /// Stores the value, stopping it at the entry's lowest or highest value.
    pub fn set(&mut self, id: ParamId, value: i32) {
        let entry = param::entry(id);
        self.values[Self::place(id)] = value.clamp(entry.low, entry.high);
    }

    pub fn muted(&self) -> bool {
        self.value(MUTE.id) != 0
    }

    /// GRID and SWING.
    pub fn swing(&self) -> Swing {
        // GRID is at least 80 and SWING at most 75, so they fit.
        Swing {
            grid: self.value(GRID.id) as u32,
            percent: self.value(SWING.id) as u8,
        }
    }

    /// ARP_MODE, RANGE and REPEAT_LENGTH.
    pub fn repeat_settings(&self) -> RepeatSettings {
        // ARP_MODE is at most 5, RANGE at most 4 and REPEAT_LENGTH at most 100, so they fit.
        RepeatSettings {
            mode: self.value(ARP_MODE.id) as u8,
            range: self.value(RANGE.id) as u8,
            length: self.value(REPEAT_LENGTH.id) as u8,
        }
    }

    /// The slot at `from` goes to `to`; the slots between move one place towards `from` (S3).
    pub fn move_slot(&mut self, from: u8, to: u8) {
        move_item(&mut self.slots, from, to);
    }

    fn place(id: ParamId) -> usize {
        param::position(ENTRIES, Scope::Track, id).expect("every ID in use is a track entry")
    }
}

impl Default for Track {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::{DELAY_LEVEL, TRACK_LEVEL};

    #[test]
    fn a_tracks_repeat_settings_are_its_mode_range_and_length() {
        let mut track = Track::new();
        assert_eq!(
            track.repeat_settings(),
            RepeatSettings {
                mode: 0,
                range: 1,
                length: 50
            }
        );

        track.set(ARP_MODE.id, 4);
        track.set(RANGE.id, 3);
        track.set(REPEAT_LENGTH.id, 25);

        assert_eq!(
            track.repeat_settings(),
            RepeatSettings {
                mode: 4,
                range: 3,
                length: 25
            }
        );
    }

    #[test]
    fn a_new_track_selects_pad_1_in_pads_mode_at_c4() {
        let track = Track::new();

        assert_eq!(track.pads, [None; 12]);
        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, None);
        assert_eq!(track.mode, PadMode::Pads);
        assert_eq!(track.octave, 4);
        assert_eq!(track.last_key, None);
        assert_eq!(Track::default(), track);
    }

    #[test]
    fn a_new_track_is_at_full_level_and_not_muted() {
        let track = Track::new();

        assert_eq!(track.value(TRACK_LEVEL.id), 65_535);
        assert!(!track.muted());
    }

    #[test]
    fn a_track_keeps_its_level_and_mute_and_stops_them_at_their_ends() {
        let mut track = Track::new();

        track.set(MUTE.id, 1);
        track.set(TRACK_LEVEL.id, 70_000);

        assert!(track.muted());
        assert_eq!(track.value(TRACK_LEVEL.id), 65_535);
        track.set(MUTE.id, 0);
        track.set(TRACK_LEVEL.id, -1);
        assert!(!track.muted());
        assert_eq!(track.value(TRACK_LEVEL.id), 0);
    }

    #[test]
    fn moving_a_slot_moves_the_slots_between_towards_where_it_came_from() {
        let mut track = Track::new();
        for (level, slot) in (0..).zip(&mut track.slots) {
            slot.set(DELAY_LEVEL.id, level);
        }
        let levels = |track: &Track| track.slots.map(|slot| slot.value(DELAY_LEVEL.id));

        track.move_slot(0, 2);
        assert_eq!(levels(&track), [1, 2, 0, 3, 4, 5]);
        assert_eq!(track.slots[2].effect, Effect::Delay);
        track.move_slot(5, 3);
        assert_eq!(levels(&track), [1, 2, 0, 5, 3, 4]);
        track.move_slot(4, 4);
        assert_eq!(levels(&track), [1, 2, 0, 5, 3, 4]);
    }

    #[test]
    fn selecting_a_pad_with_a_sound_selects_that_sound() {
        let mut track = Track::new();
        track.put(3, Some(SoundNumber(7)));

        track.select(3);

        assert_eq!(track.selected_pad, Some(3));
        assert_eq!(track.selected_sound, Some(SoundNumber(7)));
    }

    #[test]
    fn selecting_an_empty_pad_clears_the_selected_sound() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));
        assert_eq!(track.selected_sound, Some(SoundNumber(1)));

        track.select(5);

        assert_eq!(track.selected_pad, Some(5));
        assert_eq!(track.selected_sound, None);
        assert_eq!(track.pads[0], Some(SoundNumber(1)));
    }

    #[test]
    fn selecting_the_selected_pad_again_changes_nothing() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));
        let before = track;

        track.select(0);

        assert_eq!(track, before);
    }

    #[test]
    fn putting_a_sound_on_the_selected_pad_selects_it() {
        let mut track = Track::new();

        track.put(0, Some(SoundNumber(4)));

        assert_eq!(track.pads[0], Some(SoundNumber(4)));
        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, Some(SoundNumber(4)));
    }

    #[test]
    fn putting_nothing_on_the_selected_pad_clears_the_selected_sound() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(4)));

        track.put(0, None);

        assert_eq!(track.pads[0], None);
        assert_eq!(track.selected_sound, None);
    }

    #[test]
    fn putting_a_sound_on_another_pad_keeps_the_selection() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));

        track.put(7, Some(SoundNumber(2)));

        assert_eq!(track.pads[7], Some(SoundNumber(2)));
        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, Some(SoundNumber(1)));
    }

    #[test]
    fn putting_a_sound_without_a_selected_pad_leaves_the_selected_sound_alone() {
        let mut track = Track::new();
        // A sound selected somewhere other than a pad, as POOL does.
        track.selected_pad = None;
        track.selected_sound = Some(SoundNumber(1));

        track.put(0, Some(SoundNumber(2)));

        assert_eq!(track.pads[0], Some(SoundNumber(2)));
        assert_eq!(track.selected_sound, Some(SoundNumber(1)));
    }

    #[test]
    fn selecting_a_sound_selects_the_first_pad_that_holds_it() {
        let mut track = Track::new();
        track.put(7, Some(SoundNumber(5)));
        track.put(3, Some(SoundNumber(5)));

        track.select_sound(SoundNumber(5));

        assert_eq!(track.selected_pad, Some(3));
        assert_eq!(track.selected_sound, Some(SoundNumber(5)));
    }

    #[test]
    fn selecting_a_sound_on_no_pad_leaves_no_pad_selected() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));

        track.select_sound(SoundNumber(9));

        assert_eq!(track.selected_pad, None);
        assert_eq!(track.selected_sound, Some(SoundNumber(9)));
    }

    #[test]
    fn removing_a_sound_empties_its_pads_and_keeps_the_selected_pad() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(4)));
        track.put(2, Some(SoundNumber(4)));

        track.remove(SoundNumber(4));

        assert_eq!(track.pads, [None; 12]);
        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, None);
    }

    #[test]
    fn removing_a_sound_selected_on_no_pad_selects_pad_1() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));
        track.select_sound(SoundNumber(2));

        track.remove(SoundNumber(2));

        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, Some(SoundNumber(1)));
    }

    #[test]
    fn removing_another_sound_keeps_the_selection() {
        let mut track = Track::new();
        track.put(0, Some(SoundNumber(1)));
        track.put(4, Some(SoundNumber(3)));

        track.remove(SoundNumber(3));

        assert_eq!(track.pads[4], None);
        assert_eq!(track.selected_pad, Some(0));
        assert_eq!(track.selected_sound, Some(SoundNumber(1)));

        track.select_sound(SoundNumber(2));
        track.remove(SoundNumber(1));

        assert_eq!(track.selected_pad, None);
        assert_eq!(track.selected_sound, Some(SoundNumber(2)));
    }
}
