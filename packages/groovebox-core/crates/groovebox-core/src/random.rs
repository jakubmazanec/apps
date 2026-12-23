use crate::dsp::osc::seed;
use crate::keys::in_scale;
use crate::param::{Entry, RANDOM_LENGTH, RANDOM_PITCH, RANDOM_TIMING, RANDOM_VELOCITY};
use crate::project::pool::{SOUND_VALUES, Sound};
use crate::store::note::Note;

/// How far a sound's pattern notes may stray (S1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amounts {
    pub velocity: u8,
    pub timing: u8,
    pub pitch: u8,
    pub length: u8,
}

impl Amounts {
    pub const NONE: Self = Self {
        velocity: 0,
        timing: 0,
        pitch: 0,
        length: 0,
    };

    pub fn of(values: &[i32; SOUND_VALUES]) -> Self {
        // Each amount is at most 127, so it fits.
        let read = |entry: &Entry| values[Sound::place(entry.id)] as u8;
        Self {
            velocity: read(&RANDOM_VELOCITY),
            timing: read(&RANDOM_TIMING),
            pitch: read(&RANDOM_PITCH),
            length: read(&RANDOM_LENGTH),
        }
    }
}

/// The seed of what a note of `track` does on time `times` through (S2): with its own `pitch` the
/// note's, with 0 its chord's.
pub fn draw(times: u32, track: u8, note: Note, pitch: u8) -> u32 {
    seed(
        seed(times ^ ((u32::from(note.bar) << 15) + u32::from(note.place)))
            ^ note.sound.0.wrapping_mul(128)
            ^ u32::from(pitch)
            ^ u32::from(track) << 29,
    )
}

/// A whole number from −`amount` to `amount`, each as likely: `draw % (2 × amount + 1) − amount`.
fn stray(draw: u32, amount: u32) -> i32 {
    // An amount is at most half the longest grid step, 3,840 ticks, so both fit.
    (draw % (2 * amount + 1)) as i32 - amount as i32
}

/// The ticks TIMING moves a note, negative for early, on a grid of `grid` ticks (S2, S3).
pub fn shift(own: u32, timing: u8, grid: u32) -> i32 {
    stray(seed(own.wrapping_add(2)), grid * u32::from(timing) / 100)
}

/// `note` with its velocity, pitch and length changed (S2, S3), from its own draw and its chord's.
pub fn strayed(note: Note, amounts: Amounts, own: u32, chord: u32, key: u8, scale: u8) -> Note {
    let change = |draw: u32, amount| stray(seed(draw), u32::from(amount));
    Note {
        velocity: (i32::from(note.velocity) + change(own.wrapping_add(1), amounts.velocity))
            .clamp(1, 127) as u8,
        pitch: in_scale(
            note.pitch,
            change(chord.wrapping_add(3), amounts.pitch),
            key,
            scale,
        ),
        // A length is below 2^21, so 200 times it fits.
        length: (note.length * (100 + change(own.wrapping_add(4), amounts.length)) as u32 / 100)
            .max(1),
        ..note
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extras::Extras;
    use crate::project::pool::SoundNumber;

    #[test]
    fn a_stray_covers_its_amount_and_no_more() {
        assert_eq!([0, 40, 41].map(|draw| stray(draw, 20)), [-20, 20, -20]);
        assert!([0, 1, 41, u32::MAX].iter().all(|&draw| stray(draw, 0) == 0));
    }

    #[test]
    fn changed_values_stay_valid() {
        let highest = Amounts {
            velocity: 127,
            timing: 50,
            pitch: 12,
            length: 100,
        };
        for (velocity, pitch) in [(1, 0), (1, 127), (127, 0), (127, 127)] {
            let note = Note {
                bar: 0,
                place: 0,
                length: 1,
                sound: SoundNumber(1),
                pitch,
                velocity,
                curve: None,
                extras: Extras::NEW,
            };
            for draw in 0..1_000 {
                let changed = strayed(note, highest, draw, draw, 9, 2);
                assert!((1..=127).contains(&changed.velocity), "{changed:?}");
                assert!(changed.pitch <= 127, "{changed:?}");
                assert!(changed.length >= 1, "{changed:?}");
                assert_eq!(strayed(note, Amounts::NONE, draw, draw, 9, 2), note);
            }
        }
    }
}
