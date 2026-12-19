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
