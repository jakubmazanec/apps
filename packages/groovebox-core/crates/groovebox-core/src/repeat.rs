use crate::input::PADS;
use crate::keys::Chord;
use crate::project::pool::SoundNumber;

/// Every repeat: each pad's on each track, and each track's held and kept arpeggio.
pub const REPEATS: usize = 4 * (PADS as usize + 2);
/// The most keys an arpeggio holds: every pad and every MIDI note.
pub const ARP_KEYS: usize = PADS as usize + 128;

/// A repeat: a pad's on a track, or a track's arpeggio of held keys or of kept keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RepeatId {
    Pad { track: u8, pad: u8 },
    Arp { track: u8, kept: bool },
}

impl RepeatId {
    pub fn track(self) -> u8 {
        match self {
            Self::Pad { track, .. } | Self::Arp { track, .. } => track,
        }
    }
}

/// A change to a repeat, which both sequencers take (S5 to S9, S14, S15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepeatChange {
    /// Starts it, its first step at once, counting for the grid position nearest the sample
    /// `heard`; on a running repeat it only makes it kept when `kept`.
    Start {
        sound: SoundNumber,
        key: Chord,
        velocity: u8,
        kept: bool,
        heard: u64,
    },
    /// An arpeggio's key pressed or let go: it plays from the next step; a held arpeggio ends with
    /// its last key.
    Key {
        key: Chord,
        down: bool,
    },
    Velocity(u8),
    /// No more steps; the sounding one plays to its end.
    End,
}

/// A track's ARP_MODE, RANGE and REPEAT_LENGTH.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RepeatSettings {
    pub mode: u8,
    pub range: u8,
    pub length: u8,
}

/// The pitches that step `step` of an arpeggio of `keys` plays, a bit for each MIDI note (S11);
/// `random` picks Random's (S12). `settings.mode` is ARP_MODE's key: 0 As played, 1 Up, 2 Down,
/// 3 Up and down, 4 Random, 5 Chord.
pub fn arp_step(keys: &[Chord], settings: RepeatSettings, step: u32, random: u32) -> u128 {
    if keys.is_empty() {
        return 0;
    }
    let range = u32::from(settings.range);
    let played = || (0..range).flat_map(|shift| octave(keys, shift));
    match settings.mode {
        0 => bits(played().nth(step as usize % played().count())),
        // The turn runs over the octaves that hold a note, as the other modes' lists leave out
        // the pitches above 127.
        5 => bits(octave(
            keys,
            step % (0..range)
                .take_while(|&shift| octave(keys, shift).next().is_some())
                .count() as u32,
        )),
        mode => {
            let up = bits(played());
            let count = up.count_ones();
            let item = match mode {
                1 => step % count,
                2 => count - 1 - step % count,
                3 => {
                    let turn = (2 * count - 2).max(1);
                    let at = step % turn;
                    at.min(turn - at)
                }
                _ => random % count,
            };
            bits(
                (0..128)
                    .filter(|&pitch| up >> pitch & 1 == 1)
                    .nth(item as usize),
            )
        }
    }
}

/// One octave's notes, `shift` octaves up: each key's chord from its lowest pitch, keys in the
/// order pressed, a pitch listed already left out, those above 127 too.
fn octave(keys: &[Chord], shift: u32) -> impl Iterator<Item = u32> {
    let mut listed: u128 = 0;
    keys.iter()
        .flat_map(|key| key.pitches())
        .map(move |pitch| u32::from(pitch) + 12 * shift)
        .filter(move |&pitch| {
            let new = pitch <= 127 && listed >> pitch & 1 == 0;
            if new {
                listed |= 1 << pitch;
            }
            new
        })
}

fn bits(pitches: impl IntoIterator<Item = u32>) -> u128 {
    pitches.into_iter().fold(0, |bits, pitch| bits | 1 << pitch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn notes(bits: u128) -> Vec<u8> {
        (0..128).filter(|&pitch| bits >> pitch & 1 == 1).collect()
    }

    fn settings(mode: u8, range: u8) -> RepeatSettings {
        RepeatSettings {
            mode,
            range,
            length: 50,
        }
    }

    /// The pitches of the first `count` steps, `random` being 7.
    fn steps(keys: &[Chord], mode: u8, range: u8, count: u32) -> Vec<Vec<u8>> {
        (0..count)
            .map(|step| notes(arp_step(keys, settings(mode, range), step, 7)))
            .collect()
    }

    fn single(steps: Vec<Vec<u8>>) -> Vec<u8> {
        steps.into_iter().map(|step| step[0]).collect()
    }

    const TRIAD: [Chord; 3] = [Chord::note(67), Chord::note(60), Chord::note(64)];

    #[test]
    fn as_played_plays_the_keys_in_the_order_pressed() {
        assert_eq!(single(steps(&TRIAD, 0, 1, 4)), [67, 60, 64, 67]);
    }

    #[test]
    fn up_and_down_go_by_pitch() {
        assert_eq!(single(steps(&TRIAD, 1, 1, 4)), [60, 64, 67, 60]);
        assert_eq!(single(steps(&TRIAD, 2, 1, 4)), [67, 64, 60, 67]);
    }

    #[test]
    fn up_and_down_plays_top_and_bottom_once_a_turn() {
        assert_eq!(single(steps(&TRIAD, 3, 1, 6)), [60, 64, 67, 64, 60, 64]);
        assert_eq!(single(steps(&[Chord::note(60)], 3, 1, 2)), [60, 60]);
    }

    #[test]
    fn range_adds_the_keys_an_octave_up_for_each_octave() {
        assert_eq!(single(steps(&TRIAD, 1, 2, 6)), [60, 64, 67, 72, 76, 79]);
        assert_eq!(single(steps(&TRIAD[..2], 0, 2, 4)), [67, 60, 79, 72]);
        assert_eq!(single(steps(&[Chord::note(60)], 0, 3, 3)), [60, 72, 84]);
    }

    #[test]
    fn a_chord_key_arpeggiates_its_chord() {
        let keys = [Chord {
            pitch: 57,
            shape: 137,
        }];

        assert_eq!(single(steps(&keys, 1, 1, 3)), [57, 60, 64]);
    }

    #[test]
    fn a_pitch_two_keys_share_plays_once() {
        let keys = [
            Chord {
                pitch: 60,
                shape: 145,
            },
            Chord::note(64),
        ];

        assert_eq!(single(steps(&keys, 0, 1, 3)), [60, 64, 67]);
    }

    #[test]
    fn chord_plays_the_keys_together_an_octave_a_step() {
        assert_eq!(
            steps(&TRIAD, 5, 2, 3),
            [[60, 64, 67], [72, 76, 79], [60, 64, 67]]
        );
    }

    #[test]
    fn random_plays_ups_note_of_its_number() {
        // Up's notes are 60, 64 and 67, and 7 % 3 is 1.
        assert_eq!(arp_step(&TRIAD, settings(4, 1), 0, 7), 1 << 64);
    }

    #[test]
    fn notes_above_127_are_left_out() {
        assert_eq!(single(steps(&[Chord::note(120)], 1, 2, 2)), [120, 120]);
    }

    #[test]
    fn a_chord_octave_with_no_note_left_is_no_step() {
        assert_eq!(single(steps(&[Chord::note(120)], 5, 2, 3)), [120, 120, 120]);
    }

    #[test]
    fn no_keys_play_nothing() {
        assert_eq!(arp_step(&[], settings(0, 1), 0, 7), 0);
    }
}
