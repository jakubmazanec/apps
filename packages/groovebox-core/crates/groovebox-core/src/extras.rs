use core::fmt::Write;

/// CONDITION's keys: Always, A:B, then the chances (S1).
pub const CONDITIONS: u8 = 41;
pub const SHAPES: [&str; 3] = ["Flat", "Rising", "Falling"];

/// The chances of CONDITION's keys 36 to 40, in percent.
const CHANCES: [u32; 5] = [90, 75, 50, 25, 10];

/// A note's step extras (Groove): CONDITION's key, its hits (1 to 8) and SHAPE's key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras {
    pub condition: u8,
    pub hits: u8,
    pub shape: u8,
}

impl Extras {
    /// A new note's: Always, 1 hit, Flat.
    pub const NEW: Self = Self {
        condition: 0,
        hits: 1,
        shape: 0,
    };
}

/// The A and B of CONDITION's key 1 to 35: A:B is key `B * (B - 1) / 2 + A - 1` (S1).
fn ratio(key: u8) -> (u32, u32) {
    let key = u32::from(key);
    let b = (2..).find(|b| key < b * (b + 1) / 2).unwrap();
    (key + 1 - b * (b - 1) / 2, b)
}

/// Writes CONDITION `key` (S1).
pub fn write_condition(key: u8, out: &mut impl Write) -> core::fmt::Result {
    match key {
        0 => out.write_str("Always"),
        1..=35 => {
            let (a, b) = ratio(key);
            write!(out, "{a}:{b}")
        }
        _ => write!(out, "{}%", CHANCES[usize::from(key - 36)]),
    }
}

/// Whether a note of CONDITION `key` plays on time `times` through, `draw` being its toss, 0 to 99
/// (S5).
pub fn plays(key: u8, times: u32, draw: u32) -> bool {
    match key {
        0 => true,
        1..=35 => {
            let (a, b) = ratio(key);
            (times - 1) % b == a - 1
        }
        _ => draw < CHANCES[usize::from(key - 36)],
    }
}

/// The velocity of hit `hit` (from 0) of `hits` of a note of `velocity` and SHAPE `shape` (S7).
pub fn hit_velocity(velocity: u8, hits: u8, shape: u8, hit: u8) -> u8 {
    if shape == 0 || hits == 1 {
        return velocity;
    }
    let rise = u32::from(if shape == 1 { hit } else { hits - 1 - hit });
    let (velocity, hits) = (u32::from(velocity), u32::from(hits));
    let numerator = velocity * (hits - 1 + 3 * rise);
    let denominator = 4 * (hits - 1);
    // Rounded half up.
    ((2 * numerator + denominator) / (2 * denominator)).max(1) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;

    fn written(key: u8) -> String {
        let mut text = String::new();
        write_condition(key, &mut text).unwrap();
        text
    }

    fn plays_on(key: u8) -> std::vec::Vec<u32> {
        (1..=8).filter(|&times| plays(key, times, 99)).collect()
    }

    #[test]
    fn conditions_read_as_groove_writes_them() {
        for (key, text) in [
            (0, "Always"),
            (1, "1:2"),
            (2, "2:2"),
            (3, "1:3"),
            (5, "3:3"),
            (9, "4:4"),
            (35, "8:8"),
            (36, "90%"),
            (38, "50%"),
            (40, "10%"),
        ] {
            assert_eq!(written(key), text, "key {key}");
        }
    }

    #[test]
    fn a_b_plays_on_time_a_of_every_b() {
        assert_eq!(plays_on(1), [1, 3, 5, 7]);
        assert_eq!(plays_on(4), [2, 5, 8]);
        assert_eq!(plays_on(9), [4, 8]);
        assert_eq!(plays_on(0), [1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn a_chance_plays_below_its_percent() {
        assert!(plays(38, 1, 49));
        assert!(!plays(38, 1, 50));
        assert!(plays(40, 7, 9));
        assert!(!plays(40, 7, 10));
    }

    #[test]
    fn hits_step_from_a_quarter_of_the_velocity() {
        let hits = |velocity, hits, shape| {
            (0..hits)
                .map(|hit| hit_velocity(velocity, hits, shape, hit))
                .collect::<std::vec::Vec<_>>()
        };
        assert_eq!(hits(100, 4, 1), [25, 50, 75, 100]);
        assert_eq!(hits(100, 4, 2), [100, 75, 50, 25]);
        assert_eq!(hits(100, 4, 0), [100; 4]);
        assert_eq!(hits(127, 3, 1), [32, 79, 127]);
        assert_eq!(hit_velocity(1, 8, 1, 0), 1);
        assert_eq!(hit_velocity(90, 1, 1, 0), 90);
    }
}
