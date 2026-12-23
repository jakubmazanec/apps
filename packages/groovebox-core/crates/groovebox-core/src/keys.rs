/// The most notes a chord has.
pub const CHORD_NOTES: usize = 12;

/// A major triad: the semitones 0, 4 and 7 (S2).
pub const MAJOR_TRIAD: u32 = 0b1001_0001;

/// Each scale's semitones above its root, in SCALE's key order (S1).
pub const SCALES: [&[u8]; 13] = [
    &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11],
    &[0, 2, 4, 5, 7, 9, 11],
    &[0, 2, 3, 5, 7, 8, 10],
    &[0, 2, 3, 5, 7, 9, 10],
    &[0, 1, 3, 5, 7, 8, 10],
    &[0, 2, 4, 6, 7, 9, 11],
    &[0, 2, 4, 5, 7, 9, 10],
    &[0, 1, 3, 5, 6, 8, 10],
    &[0, 2, 3, 5, 7, 8, 11],
    &[0, 2, 3, 5, 7, 9, 11],
    &[0, 2, 4, 7, 9],
    &[0, 3, 5, 7, 10],
    &[0, 3, 5, 6, 7, 10],
];

/// Notes that sound together from one key: `pitch`, the lowest, and `pitch + i` for every bit `i`
/// of `shape`; bit 0 always is set. A single note has shape 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub pitch: u8,
    pub shape: u32,
}

impl Chord {
    pub const fn note(pitch: u8) -> Self {
        Self { pitch, shape: 1 }
    }

    /// The pitches, the lowest first.
    pub fn pitches(self) -> impl Iterator<Item = u8> {
        (0..32)
            .filter(move |bit| self.shape >> bit & 1 == 1)
            .map(move |bit| self.pitch + bit)
    }

    pub fn contains(self, pitch: u8) -> bool {
        pitch
            .checked_sub(self.pitch)
            .is_some_and(|bit| bit < 32 && self.shape >> bit & 1 == 1)
    }

    /// `self` with `pitch` added, or none when it would span more than 30 semitones or hold more
    /// than `CHORD_NOTES` notes (S14). OWN_SHAPE is an `i32`, so bit 31 cannot be stored.
    pub fn with(self, pitch: u8) -> Option<Self> {
        let lowest = self.pitch.min(pitch);
        if self.pitches().fold(pitch, u8::max) - lowest > 30 {
            return None;
        }
        let shape = self.shape << (self.pitch - lowest) | 1 << (pitch - lowest);
        (shape.count_ones() as usize <= CHORD_NOTES).then_some(Self {
            pitch: lowest,
            shape,
        })
    }
}

/// What the pads play in KEYS mode on a track (S4, S5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Keyboard {
    /// Pad 1's note: `12 × (octave + 1) + KEY`, at most 119.
    pub root: u8,
    /// SCALE's key.
    pub scale: u8,
    /// CHORD's key.
    pub chord: u8,
    /// OWN_SHAPE.
    pub shape: u32,
}

impl Keyboard {
    /// The pitch of the scale's degree `degree`, which may pass 119.
    fn degree(self, degree: u8) -> u8 {
        let steps = SCALES[usize::from(self.scale)];
        let notes = steps.len() as u8;
        self.root + 12 * (degree / notes) + steps[usize::from(degree % notes)]
    }

    pub fn note(self, pad: u8) -> Option<u8> {
        Some(self.degree(pad)).filter(|&note| note <= 119)
    }

    pub fn chord(self, pad: u8) -> Option<Chord> {
        let pitch = self.note(pad)?;
        let shape = match self.chord {
            0 => 1,
            1 if self.scale == 0 => MAJOR_TRIAD,
            2 if self.scale == 0 => MAJOR_TRIAD | 1 << 11,
            1 | 2 => (0..self.chord + 2).fold(0, |shape, i| {
                shape | 1 << (self.degree(pad + 2 * i) - pitch)
            }),
            _ => self.shape,
        };
        // The bits whose pitch would pass 127 go.
        let shape = shape & u32::MAX >> 31u8.saturating_sub(127 - pitch);
        Some(Chord { pitch, shape })
    }

    /// The pad whose note is `pitch`, if one is.
    pub fn pad(self, pitch: u8) -> Option<u8> {
        (0..12).find(|&pad| self.note(pad) == Some(pitch))
    }
}

/// `pitch` moved by `notes` notes of the scale up or down, counted from it, stopping at the last
/// scale note within 0 to 127; one outside the scale with no scale note beyond it stays where it
/// is.
pub fn in_scale(pitch: u8, notes: i32, key: u8, scale: u8) -> u8 {
    let held = |pitch: &u8| SCALES[usize::from(scale)].contains(&((pitch + 12 - key) % 12));
    let count = notes.unsigned_abs() as usize;
    if notes > 0 {
        (pitch + 1..=127).filter(held).take(count).last()
    } else {
        (0..pitch).rev().filter(held).take(count).last()
    }
    .unwrap_or(pitch)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(root: u8, scale: u8, chord: u8, shape: u32) -> Keyboard {
        Keyboard {
            root,
            scale,
            chord,
            shape,
        }
    }

    fn chord(pitch: u8, shape: u32) -> Chord {
        Chord { pitch, shape }
    }

    fn notes(keyboard: Keyboard) -> [Option<u8>; 12] {
        core::array::from_fn(|pad| keyboard.note(pad as u8))
    }

    #[test]
    fn chromatic_in_c_plays_a_semitone_a_pad() {
        let keyboard = at(60, 0, 0, 145);

        assert_eq!(
            notes(keyboard),
            core::array::from_fn(|pad| Some(60 + pad as u8))
        );
    }

    #[test]
    fn a_scale_puts_its_notes_on_the_pads_from_the_root() {
        let played = |keyboard| notes(keyboard).map(Option::unwrap);

        assert_eq!(
            played(at(57, 2, 0, 145)),
            [57, 59, 60, 62, 64, 65, 67, 69, 71, 72, 74, 76]
        );
        assert_eq!(
            played(at(60, 10, 0, 145)),
            [60, 62, 64, 67, 69, 72, 74, 76, 79, 81, 84, 86]
        );
        assert_eq!(
            played(at(60, 12, 0, 145)),
            [60, 63, 65, 66, 67, 70, 72, 75, 77, 78, 79, 82]
        );
    }

    #[test]
    fn pads_past_b8_play_nothing() {
        let top = at(119, 0, 0, 145);
        let major = at(108, 1, 0, 145);

        assert_eq!(
            (top.note(0), top.note(1), top.chord(1)),
            (Some(119), None, None)
        );
        assert_eq!((major.note(6), major.note(7)), (Some(119), None));
    }

    #[test]
    fn off_plays_each_pads_note_alone() {
        assert_eq!(at(57, 2, 0, 145).chord(3), Some(chord(62, 1)));
    }

    #[test]
    fn triads_and_sevenths_stay_in_the_scale() {
        let triads = at(57, 2, 1, 145);

        assert_eq!(triads.chord(0), Some(chord(57, 137)));
        assert_eq!(triads.chord(2), Some(chord(60, 145)));
        assert_eq!(triads.chord(4), Some(chord(64, 137)));
        assert_eq!(at(57, 2, 2, 145).chord(0), Some(chord(57, 1_161)));
        assert_eq!(at(60, 10, 1, 145).chord(0), Some(chord(60, 529)));
    }

    #[test]
    fn chromatic_triads_are_major_and_sevenths_major_sevenths() {
        assert_eq!(at(60, 0, 1, 145).chord(3), Some(chord(63, 145)));
        assert_eq!(at(60, 0, 2, 145).chord(3), Some(chord(63, 2_193)));
    }

    #[test]
    fn an_own_shape_starts_on_each_pads_note_whatever_the_scale() {
        assert_eq!(at(57, 2, 3, 137).chord(1), Some(chord(59, 137)));
    }

    #[test]
    fn chord_notes_above_g9_are_left_out() {
        assert_eq!(at(108, 0, 2, 145).chord(11), Some(chord(119, 145)));
        assert_eq!(at(108, 0, 3, 513).chord(11), Some(chord(119, 1)));
        assert_eq!(at(119, 0, 3, 0x1FF).chord(0), Some(chord(119, 0x1FF)));
    }

    #[test]
    fn pad_finds_the_pad_that_plays_a_pitch() {
        let minor = at(57, 2, 0, 145);
        let chromatic = at(60, 0, 0, 145);

        assert_eq!(
            [60, 76, 61, 56, 77].map(|pitch| minor.pad(pitch)),
            [Some(2), Some(11), None, None, None]
        );
        assert_eq!([71, 72].map(|pitch| chromatic.pad(pitch)), [Some(11), None]);
    }

    #[test]
    fn a_pitch_moves_by_notes_of_the_scale() {
        for ((pitch, notes, key, scale), moved) in [
            // A minor, 61 being outside it.
            ((57, 1, 9, 2), 59),
            ((57, 2, 9, 2), 60),
            ((57, -1, 9, 2), 55),
            ((61, 1, 9, 2), 62),
            ((61, -1, 9, 2), 60),
            ((61, 0, 9, 2), 61),
            // C Chromatic.
            ((60, 5, 0, 0), 65),
            ((127, 3, 0, 0), 127),
            ((0, -2, 0, 0), 0),
            // C Major.
            ((125, 3, 0, 1), 127),
            // C# Major, 127 being outside it.
            ((127, 1, 1, 1), 127),
        ] {
            assert_eq!(in_scale(pitch, notes, key, scale), moved, "{pitch} {notes}");
        }
    }

    #[test]
    fn a_chord_lists_and_holds_its_pitches() {
        let chord = chord(57, 137);

        assert!(chord.pitches().eq([57, 60, 64]));
        assert!([60, 61, 56].map(|pitch| chord.contains(pitch)) == [true, false, false]);
    }

    #[test]
    fn a_chord_takes_keys_within_30_semitones_and_12_notes() {
        let low = Chord::note(67).with(60).unwrap();

        assert_eq!(low, chord(60, 129));
        assert_eq!(low.with(63), Some(chord(60, 137)));
        assert_eq!(low.with(63).unwrap().with(60), Some(chord(60, 137)));
        assert_eq!(Chord::note(60).with(90), Some(chord(60, 1 | 1 << 30)));
        assert_eq!(Chord::note(60).with(91), None);
        assert_eq!(chord(60, 0xFFF).with(72), None);
        assert_eq!(chord(60, 0xFFF).with(71), Some(chord(60, 0xFFF)));
    }
}
