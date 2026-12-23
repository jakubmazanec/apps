use crate::label::Label;
use core::fmt::Write;

/// A parameter's permanent ID. One flat space, never reused; the block an ID lies in tells what it
/// belongs to (see `check`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParamId(pub u16);

/// Where a value lives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Device,
    Project,
    Track,
    Sound,
    /// An effect slot of a track.
    Slot,
}

/// How a number becomes sound (`real`) and how it is shown (`format`). `p` is the value as a
/// share of 65,535.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    /// Off (0) or on (1).
    Switch,
    /// One of the entry's choices, by key.
    List,
    /// A whole number, moved one unit per click.
    Count,
    /// `p`.
    Fraction,
    /// From −1 to 1, with 32,768 in the middle.
    Bipolar,
    /// `max_ms / 1000 × p³` seconds.
    Time { max_ms: u32 },
    /// `20 × 1000^p` Hz.
    Cutoff,
    /// `p²` as a gain.
    Level,
    /// A frame of a sample file, from 0 to `i32::MAX`. The control part holds it within its file,
    /// moves it with `moved_frame` and shows it with `format_frame`; it is never modulated.
    Frame,
    /// Hundredths of a BPM: moved 100 a click and 10 with SHIFT, shown with one decimal.
    Tempo,
}

/// How a value is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    None,
    Percent,
    Signed,
    Time,
    /// A MIDI note, shown by its name.
    Note,
}

/// One choice of a named list. Its key is permanent; its label can be renamed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub key: u16,
    pub label: &'static str,
}

/// An entry of the master list: one adjustable value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: ParamId,
    pub name: &'static str,
    pub scope: Scope,
    pub low: i32,
    pub high: i32,
    pub default: i32,
    pub curve: Curve,
    pub unit: Unit,
    /// How far one encoder click moves a smooth value; 0 for a counted value.
    pub click: u32,
    /// The choices of a named list; empty for an entry that is not a list.
    pub choices: &'static [Choice],
    /// The samples a change glides over; 0 means it changes exactly at T.
    pub glide: u32,
    pub modulated: bool,
}

pub const VELOCITY: Entry = Entry {
    id: ParamId(1),
    name: "Velocity",
    scope: Scope::Device,
    low: 0,
    high: 1,
    default: 1,
    curve: Curve::Switch,
    unit: Unit::None,
    click: 0,
    choices: &[],
    glide: 0,
    modulated: false,
};

/// The device's output volume. No page shows it; the volume encoder moves it.
pub const OUTPUT_VOLUME: Entry = Entry {
    id: ParamId(2),
    name: "Volume",
    scope: Scope::Device,
    low: 0,
    high: 65_535,
    default: 45_875,
    curve: Curve::Level,
    unit: Unit::Percent,
    click: 512,
    choices: &[],
    glide: 128,
    modulated: false,
};

/// Whether the metronome clicks on the beats while the music plays.
pub const METRONOME: Entry = Entry {
    id: ParamId(3),
    name: "Metronome",
    scope: Scope::Device,
    low: 0,
    high: 1,
    default: 0,
    curve: Curve::Switch,
    unit: Unit::None,
    click: 0,
    choices: &[],
    glide: 0,
    modulated: false,
};

/// The metronome's click level at the start, tuned by ear.
pub const METRONOME_LEVEL_DEFAULT: i32 = 32_768;

/// How loud the metronome clicks.
pub const METRONOME_LEVEL: Entry = Entry {
    id: ParamId(4),
    name: "Metronome level",
    scope: Scope::Device,
    low: 0,
    high: 65_535,
    default: METRONOME_LEVEL_DEFAULT,
    curve: Curve::Level,
    unit: Unit::Percent,
    click: 512,
    choices: &[],
    glide: 128,
    modulated: false,
};

/// How long the music is counted in before recording starts: not at all or one bar.
pub const COUNT_IN: Entry = Entry {
    id: ParamId(5),
    name: "Count-in",
    scope: Scope::Device,
    low: 0,
    high: 1,
    default: 1,
    curve: Curve::List,
    unit: Unit::None,
    click: 0,
    choices: &[choice(0, "Off"), choice(1, "1 bar")],
    glide: 0,
    modulated: false,
};

/// The project's tempo in hundredths of a BPM, from 30 to 300.
pub const TEMPO: Entry = Entry {
    id: ParamId(100),
    name: "Tempo",
    scope: Scope::Project,
    low: 3_000,
    high: 30_000,
    default: 12_000,
    curve: Curve::Tempo,
    unit: Unit::None,
    click: 0,
    choices: &[],
    glide: 0,
    modulated: false,
};

/// Whether a recorded note snaps to the nearest position of the current track's grid or stays
/// where it was played.
pub const QUANTIZE: Entry = Entry {
    id: ParamId(102),
    name: "Quantize",
    scope: Scope::Project,
    low: 0,
    high: 1,
    default: 1,
    curve: Curve::Switch,
    unit: Unit::None,
    click: 0,
    choices: &[],
    glide: 0,
    modulated: false,
};

/// Note names from C, a sharp being "#": `format`'s for a note and the Shape item's.
pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// KEY's choices: `NOTE_NAMES`, each keyed by its place from C.
const KEY_CHOICES: [Choice; 12] = {
    let mut choices = [choice(0, ""); 12];
    let mut key = 0;
    while key < choices.len() {
        choices[key] = choice(key as i32, NOTE_NAMES[key]);
        key += 1;
    }
    choices
};

/// The project's key: the note that pad 1 plays in KEYS mode, whatever the octave.
pub const KEY: Entry = Entry {
    id: ParamId(103),
    name: "Key",
    scope: Scope::Project,
    high: 11,
    choices: &KEY_CHOICES,
    ..LIST_SOUND
};

/// The project's scale: the notes the pads play from the key up, which Random's Pitch strays within
/// too.
pub const SCALE: Entry = Entry {
    id: ParamId(104),
    name: "Scale",
    scope: Scope::Project,
    high: 12,
    choices: &[
        choice(0, "Chromatic"),
        choice(1, "Major"),
        choice(2, "Minor"),
        choice(3, "Dorian"),
        choice(4, "Phrygian"),
        choice(5, "Lydian"),
        choice(6, "Mixolydian"),
        choice(7, "Locrian"),
        choice(8, "Harmonic minor"),
        choice(9, "Melodic minor"),
        choice(10, "Major pentatonic"),
        choice(11, "Minor pentatonic"),
        choice(12, "Blues"),
    ],
    ..LIST_SOUND
};

/// GRID's choices, keyed by a grid step's ticks and ordered by them: 1/64T 80, 1/64 120, 1/32T 160,
/// 1/32 240, 1/16T 320, 1/16 480, 1/8T 640, 1/8 960, 1/4T 1,280, 1/4 1,920, 1/2T 2,560, 1/2 3,840,
/// 1/1 7,680.
pub const GRIDS: [Choice; 13] = [
    choice(80, "1/64T"),
    choice(120, "1/64"),
    choice(160, "1/32T"),
    choice(240, "1/32"),
    choice(320, "1/16T"),
    choice(480, "1/16"),
    choice(640, "1/8T"),
    choice(960, "1/8"),
    choice(1_280, "1/4T"),
    choice(1_920, "1/4"),
    choice(2_560, "1/2T"),
    choice(3_840, "1/2"),
    choice(7_680, "1/1"),
];

/// A track's grid: the length of a step it enters and the scale its steps are drawn at.
pub const GRID: Entry = Entry {
    id: ParamId(202),
    name: "Grid",
    scope: Scope::Track,
    low: 80,
    high: 7_680,
    default: 480,
    choices: &GRIDS,
    ..LIST_SOUND
};

/// A track's swing: the percent of a pair of its grid steps at which the second one falls, 50 being
/// straight.
pub const SWING: Entry = Entry {
    id: ParamId(203),
    name: "Swing",
    scope: Scope::Track,
    low: 50,
    high: 75,
    default: 50,
    unit: Unit::Percent,
    ..COUNT_SOUND
};

/// What a track's pads play: a note alone, a triad or a seventh chord of the scale, or the track's
/// own shape.
pub const CHORD: Entry = Entry {
    id: ParamId(204),
    name: "Chord",
    scope: Scope::Track,
    high: 3,
    choices: &[
        choice(0, "Off"),
        choice(1, "Triads"),
        choice(2, "Sevenths"),
        choice(3, "Own shape"),
    ],
    ..LIST_SOUND
};

/// A track's own chord shape, stored as a bit for each semitone above the lowest note: bit 0 is
/// the lowest note, set always. The default is a major triad. No page shows it as a value.
pub const OWN_SHAPE: Entry = Entry {
    id: ParamId(205),
    name: "Own shape",
    scope: Scope::Track,
    low: 1,
    high: i32::MAX,
    default: 145,
    ..COUNT_SOUND
};

/// Whether held pads repeat at their track's grid, and in KEYS mode held keys play as an arpeggio.
pub const REPEAT: Entry = Entry {
    id: ParamId(206),
    name: "Repeat",
    scope: Scope::Track,
    high: 1,
    curve: Curve::Switch,
    ..LIST_SOUND
};

/// The order in which a track's arpeggio plays the keys held.
pub const ARP_MODE: Entry = Entry {
    id: ParamId(207),
    name: "Mode",
    scope: Scope::Track,
    high: 5,
    choices: &[
        choice(0, "As played"),
        choice(1, "Up"),
        choice(2, "Down"),
        choice(3, "Up and down"),
        choice(4, "Random"),
        choice(5, "Chord"),
    ],
    ..LIST_SOUND
};

/// How many octaves a track's arpeggio spans.
pub const RANGE: Entry = Entry {
    id: ParamId(208),
    name: "Range",
    scope: Scope::Track,
    low: 1,
    high: 4,
    default: 1,
    unit: Unit::None,
    ..COUNT_SOUND
};

/// How much of its grid step a repeat's step sounds.
pub const REPEAT_LENGTH: Entry = Entry {
    id: ParamId(209),
    name: "Length",
    scope: Scope::Track,
    low: 10,
    high: 100,
    default: 50,
    unit: Unit::Percent,
    ..COUNT_SOUND
};

/// What the smooth sound entries share. An entry of the list names its ID and name, and what
/// differs.
const SMOOTH_SOUND: Entry = Entry {
    id: ParamId(0),
    name: "",
    scope: Scope::Sound,
    low: 0,
    high: 65_535,
    default: 0,
    curve: Curve::Fraction,
    unit: Unit::Percent,
    click: 512,
    choices: &[],
    glide: 128,
    modulated: true,
};

/// What the time entries of the envelopes share: a change takes effect at once.
const TIME_SOUND: Entry = Entry {
    curve: Curve::Time { max_ms: 10_000 },
    unit: Unit::Time,
    glide: 0,
    ..SMOOTH_SOUND
};

/// What the list entries share. A list sets its highest key and its choices.
const LIST_SOUND: Entry = Entry {
    high: 0,
    curve: Curve::List,
    unit: Unit::None,
    click: 0,
    glide: 0,
    modulated: false,
    ..SMOOTH_SOUND
};

/// What the counted entries share. A count sets its range.
const COUNT_SOUND: Entry = Entry {
    curve: Curve::Count,
    unit: Unit::Signed,
    ..LIST_SOUND
};

/// A choice of a list. A list's keys lie within `u16`.
const fn choice(key: i32, label: &'static str) -> Choice {
    Choice {
        key: key as u16,
        label,
    }
}

mod chain;
mod effect;
mod mix;
mod sample;
mod synth;

pub use chain::*;
pub use effect::*;
pub use mix::*;
pub use sample::*;
pub use synth::*;

/// The master list, in ID order: a sound keeps its values in this order.
pub const ENTRIES: &[Entry] = &[
    VELOCITY,
    OUTPUT_VOLUME,
    METRONOME,
    METRONOME_LEVEL,
    COUNT_IN,
    TEMPO,
    MASTER_LEVEL,
    QUANTIZE,
    KEY,
    SCALE,
    TRACK_LEVEL,
    MUTE,
    GRID,
    SWING,
    CHORD,
    OWN_SHAPE,
    REPEAT,
    ARP_MODE,
    RANGE,
    REPEAT_LENGTH,
    MODE,
    CUTOFF,
    RESONANCE,
    ENVELOPE_AMOUNT,
    KEY_FOLLOW,
    FILTER_VELOCITY,
    FILTER_TYPE,
    FILTER_ATTACK,
    FILTER_DECAY,
    FILTER_SUSTAIN,
    FILTER_RELEASE,
    ATTACK,
    DECAY,
    SUSTAIN,
    RELEASE,
    VOLUME_VELOCITY,
    LEVEL,
    PAN,
    PLAY_MODE,
    GLIDE_TIME,
    GLIDE,
    TRIGGER,
    CHOKE_GROUP,
    TRANSPOSE,
    FINE_TUNE,
    PITCH_AMOUNT,
    PITCH_DECAY,
    RANDOM_VELOCITY,
    RANDOM_TIMING,
    RANDOM_PITCH,
    RANDOM_LENGTH,
    WAVE,
    SHAPE,
    SPREAD,
    SUB_LEVEL,
    NOISE_LEVEL,
    OSCILLATOR_2_LEVEL,
    OSCILLATOR_2_INTERVAL,
    OSCILLATOR_2_FINE_TUNE,
    START,
    END,
    LOOP,
    LOOP_START,
    LOOP_END,
    REVERSE,
    ROOT_NOTE,
    DELAY_TIME,
    DELAY_FEEDBACK,
    DELAY_TONE,
    DELAY_PING_PONG,
    DELAY_LEVEL,
    REVERB_DECAY,
    REVERB_TONE,
    REVERB_PRE_DELAY,
    REVERB_LEVEL,
];

const _: () = assert!(check(ENTRIES).is_ok());

/// The rules the list keeps, checked when the core builds. They apply in this order: IDs are
/// unique; each ID lies in its scope's block (device 1 to 99, project 100 to 199, track 200 to 299,
/// sound 1,000 to 9,999, slot from 10,000); the default lies between the lowest and the highest
/// value; a frame entry has no click and runs 0 to `i32::MAX`; a tempo has no click and no choices;
/// a smooth entry (click above 0) runs 0 to 65,535 and its click divides by 16, so a fine click is
/// a whole sixteenth; a switch runs 0 to 1; a list has choices with unique keys, its default among
/// them and no click; a count has no click; a fraction, a bipolar value, a time, a cutoff and a
/// level are smooth.
pub const fn check(entries: &[Entry]) -> Result<(), &'static str> {
    let mut first = 0;
    while first < entries.len() {
        let mut second = first + 1;
        while second < entries.len() {
            if entries[first].id.0 == entries[second].id.0 {
                return Err("two entries share an ID");
            }
            second += 1;
        }
        first += 1;
    }

    let mut index = 0;
    while index < entries.len() {
        let entry = &entries[index];
        let in_block = match entry.scope {
            Scope::Device => matches!(entry.id.0, 1..=99),
            Scope::Project => matches!(entry.id.0, 100..=199),
            Scope::Track => matches!(entry.id.0, 200..=299),
            Scope::Sound => matches!(entry.id.0, 1_000..=9_999),
            Scope::Slot => matches!(entry.id.0, 10_000..),
        };
        if !in_block {
            return Err("an ID lies outside its scope's block");
        }
        if entry.default < entry.low || entry.default > entry.high {
            return Err("a default lies outside the range");
        }
        if matches!(entry.curve, Curve::Frame)
            && (entry.click != 0 || entry.low != 0 || entry.high != i32::MAX)
        {
            return Err("a frame entry has a click or does not run from 0 to 2,147,483,647");
        }
        if matches!(entry.curve, Curve::Tempo) && (entry.click != 0 || !entry.choices.is_empty()) {
            return Err("a tempo has a click or choices");
        }
        if entry.click > 0 {
            if entry.low != 0 || entry.high != 65_535 {
                return Err("a smooth entry does not run from 0 to 65,535");
            }
            if !entry.click.is_multiple_of(16) {
                return Err("a smooth entry's click does not divide by 16");
            }
        }
        if matches!(entry.curve, Curve::Switch) && (entry.low != 0 || entry.high != 1) {
            return Err("a switch does not run from 0 to 1");
        }
        if matches!(entry.curve, Curve::List) {
            let mut has_default = false;
            let mut at = 0;
            while at < entry.choices.len() {
                if entry.choices[at].key as i32 == entry.default {
                    has_default = true;
                }
                let mut after = at + 1;
                while after < entry.choices.len() {
                    if entry.choices[at].key == entry.choices[after].key {
                        return Err("a list's choices share a key");
                    }
                    after += 1;
                }
                at += 1;
            }
            if !has_default {
                return Err("a list's default is not one of its choices");
            }
        }
        if matches!(entry.curve, Curve::List | Curve::Count) && entry.click != 0 {
            return Err("a list or a count has a click");
        }
        if matches!(
            entry.curve,
            Curve::Fraction | Curve::Bipolar | Curve::Time { .. } | Curve::Cutoff | Curve::Level
        ) && entry.click == 0
        {
            return Err("a smooth curve has no click");
        }
        index += 1;
    }

    Ok(())
}

/// The entry with this ID. It panics when the list has none: an ID comes from the list itself.
pub fn entry(id: ParamId) -> &'static Entry {
    ENTRIES
        .iter()
        .find(|entry| entry.id == id)
        .expect("every ID in use is on the master list")
}

/// Whether two scopes are the same. `PartialEq` cannot be used in a constant.
const fn same(first: Scope, second: Scope) -> bool {
    first as u8 == second as u8
}

/// How many entries lie in `scope`. A scope's values are kept in arrays of this length, in list
/// order, so an entry added to the list gets its place without any other change.
pub const fn count(entries: &[Entry], scope: Scope) -> usize {
    let mut count = 0;
    let mut index = 0;
    while index < entries.len() {
        if same(entries[index].scope, scope) {
            count += 1;
        }
        index += 1;
    }
    count
}

/// The defaults of the entries in `scope`, in list order. `N` must be `count(entries, scope)`.
pub const fn defaults<const N: usize>(entries: &[Entry], scope: Scope) -> [i32; N] {
    let mut defaults = [0; N];
    let mut filled = 0;
    let mut index = 0;
    while index < entries.len() {
        if same(entries[index].scope, scope) {
            defaults[filled] = entries[index].default;
            filled += 1;
        }
        index += 1;
    }
    assert!(filled == N, "N is not the number of entries in the scope");
    defaults
}

/// The place of the entry `id` among the entries in `scope`, in list order; none when the list
/// has no such entry.
pub const fn position(entries: &[Entry], scope: Scope, id: ParamId) -> Option<usize> {
    let mut place = 0;
    let mut index = 0;
    while index < entries.len() {
        if same(entries[index].scope, scope) {
            if entries[index].id.0 == id.0 {
                return Some(place);
            }
            place += 1;
        }
        index += 1;
    }
    None
}

/// The place of `value`'s key among the choices of the list `entry`.
///
/// # Panics
///
/// When `value` is not a key of the list: a value comes from the list itself.
fn place(entry: &Entry, value: i32) -> usize {
    entry
        .choices
        .iter()
        .position(|choice| i32::from(choice.key) == value)
        .expect("a list's value is one of its keys")
}

/// The value after `clicks` encoder clicks (negative is down): a list moves that many places along
/// its choices and gives that choice's key, a counted value moves 1 per click and a smooth one by
/// its click, or a sixteenth of it when `fine`; a tempo moves 100 a click and 10 when `fine`. It
/// stops at the ends.
pub fn moved(entry: &Entry, value: i32, clicks: i32, fine: bool) -> i32 {
    if entry.curve == Curve::List {
        let target = place(entry, value).saturating_add_signed(clicks as isize);
        return i32::from(entry.choices[target.min(entry.choices.len() - 1)].key);
    }
    let step = match (entry.curve, entry.click, fine) {
        (Curve::Tempo, _, true) => 10,
        (Curve::Tempo, _, false) => 100,
        (_, 0, _) => 1,
        (_, click, true) => click / 16,
        (_, click, false) => click,
    };
    let target = i64::from(value) + i64::from(clicks) * i64::from(step);

    // The result lies between two `i32` values, so it fits.
    target.clamp(i64::from(entry.low), i64::from(entry.high)) as i32
}

/// A bipolar value's distance from the middle, held within −32,767 and 32,767.
fn offset(value: i32) -> i32 {
    (value - 32_768).clamp(-32_767, 32_767)
}

/// The number the sound gets for `value`, by the entry's curve.
pub fn real(entry: &Entry, value: i32) -> f32 {
    let p = value as f32 / 65_535.0;
    match entry.curve {
        Curve::Switch | Curve::List | Curve::Count | Curve::Frame | Curve::Tempo => value as f32,
        Curve::Fraction => p,
        Curve::Bipolar => offset(value) as f32 / 32_767.0,
        Curve::Time { max_ms } => max_ms as f32 / 1_000.0 * p * p * p,
        Curve::Cutoff => 20.0 * libm::powf(1_000.0, p),
        Curve::Level => p * p,
    }
}

/// The frame after `clicks` encoder clicks (negative is down) in a file of `frames` frames, at
/// least one: a click is a 128th of the file and a fine one a sixteenth of that, each at least a
/// frame. It stops at the first frame and the last.
pub fn moved_frame(value: i32, clicks: i32, fine: bool, frames: u32) -> i32 {
    let click = (frames / 128).max(1);
    let step = if fine { (click / 16).max(1) } else { click };
    let target = i64::from(value) + i64::from(clicks) * i64::from(step);

    // A file lies within the sample RAM, so its last frame fits in an `i32`.
    target.clamp(0, i64::from(frames) - 1) as i32
}

/// Appends the frame `value` of a file of `frames` frames as the share of the file it is at, in
/// tenths of a percent of the last frame, rounded half up on integers. A file of one frame reads
/// "0.0%".
pub fn format_frame<const N: usize>(value: i32, frames: u32, out: &mut Label<N>) {
    let last = i64::from(frames) - 1;
    let tenths = if last > 0 {
        (2 * i64::from(value) * 1_000 + last) / (2 * last)
    } else {
        0
    };

    write!(out, "{}.{}%", tenths / 10, tenths % 10).expect("writing to a label never fails");
}

/// Appends the value as it is shown. Rounding is half away from zero, done on integers. A frame is
/// shown by `format_frame`, never by this.
pub fn format<const N: usize>(entry: &Entry, value: i32, out: &mut Label<N>) {
    let written = match entry.curve {
        Curve::Switch => out.write_str(if value == 0 { "Off" } else { "On" }),
        Curve::List => out.write_str(entry.choices[place(entry, value)].label),
        Curve::Count if entry.unit == Unit::Note => {
            // The MIDI note's name, from 0 to 127: C4 is 60, a sharp is "#" and note 0 is "C−1".
            let octave = value / 12 - 1;
            write!(
                out,
                "{}{}{}",
                NOTE_NAMES[(value % 12) as usize],
                if octave < 0 { MINUS } else { "" },
                octave.unsigned_abs()
            )
        }
        Curve::Count if entry.unit == Unit::Percent => write!(out, "{value}%"),
        Curve::Count if entry.unit == Unit::None => write!(out, "{value}"),
        Curve::Count => signed(value, out),
        Curve::Frame => unreachable!("a frame is shown by `format_frame`"),
        Curve::Tempo => {
            let tenths = (value + 5) / 10;
            write!(out, "{}.{}", tenths / 10, tenths % 10)
        }
        Curve::Bipolar => {
            let from_middle = offset(value);
            signed(
                from_middle.signum() * ((from_middle.abs() * 100 + 16_383) / 32_767),
                out,
            )
        }
        Curve::Time { max_ms } => {
            // The time is `scaled / full` milliseconds.
            let scaled = i128::from(max_ms) * i128::from(value).pow(3);
            let full = 65_535_i128.pow(3);
            let milliseconds = (2 * scaled + full) / (2 * full);
            if milliseconds < 1_000 {
                write!(out, "{milliseconds} ms")
            } else {
                let tenths = (scaled + 50 * full) / (100 * full);
                write!(out, "{}.{} s", tenths / 10, tenths % 10)
            }
        }
        Curve::Fraction | Curve::Cutoff | Curve::Level => {
            write!(out, "{}%", (value * 100 + 32_767) / 65_535)
        }
    };
    written.expect("writing to a label never fails");
}

/// The sign of a value below 0.
const MINUS: &str = "\u{2212}";

/// Appends `value` with its sign, "+" for 0 and above and "−" below.
pub(crate) fn signed<const N: usize>(value: i32, out: &mut Label<N>) -> core::fmt::Result {
    write!(
        out,
        "{}{}",
        if value < 0 { MINUS } else { "+" },
        value.unsigned_abs()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::pool::SOUND_VALUES;

    /// A smooth sound entry.
    const SMOOTH: Entry = Entry {
        id: ParamId(1000),
        name: "Smooth",
        scope: Scope::Sound,
        low: 0,
        high: 65_535,
        default: 0,
        curve: Curve::Fraction,
        unit: Unit::Percent,
        click: 512,
        choices: &[],
        glide: 0,
        modulated: false,
    };

    fn text(entry: &Entry, value: i32) -> Label<16> {
        let mut out = Label::new();
        format(entry, value, &mut out);
        out
    }

    #[test]
    fn velocity_is_a_device_switch_numbered_1_and_on() {
        assert_eq!(VELOCITY.id, ParamId(1));
        assert_eq!(VELOCITY.scope, Scope::Device);
        assert_eq!(VELOCITY.default, 1);
        assert_eq!(entry(ParamId(1)).name, "Velocity");
    }

    /// Entries of every scope, two of them in `Sound`, with defaults that tell them apart.
    const MIXED: [Entry; 4] = [
        VELOCITY,
        Entry {
            id: ParamId(1000),
            default: 11,
            high: 20,
            scope: Scope::Sound,
            ..VELOCITY
        },
        Entry {
            id: ParamId(200),
            default: 0,
            scope: Scope::Track,
            ..VELOCITY
        },
        Entry {
            id: ParamId(1001),
            default: 7,
            high: 20,
            scope: Scope::Sound,
            ..VELOCITY
        },
    ];

    #[test]
    fn a_scope_counts_its_entries_and_lists_their_defaults_in_list_order() {
        const SOUND: [i32; 2] = defaults(&MIXED, Scope::Sound);

        assert_eq!(count(&MIXED, Scope::Sound), 2);
        assert_eq!(count(&MIXED, Scope::Device), 1);
        assert_eq!(count(&MIXED, Scope::Track), 1);
        assert_eq!(count(&MIXED, Scope::Project), 0);
        assert_eq!(SOUND, [11, 7]);
        assert_eq!(defaults::<0>(&MIXED, Scope::Project), []);
        assert_eq!(count(ENTRIES, Scope::Device), 5);
        assert_eq!(
            defaults::<5>(ENTRIES, Scope::Device),
            [1, 45_875, 0, METRONOME_LEVEL_DEFAULT, 1]
        );
        assert_eq!(
            defaults::<5>(ENTRIES, Scope::Project),
            [12_000, 65_535, 1, 0, 0]
        );
    }

    #[test]
    #[should_panic(expected = "N is not the number of entries in the scope")]
    fn defaults_refuse_a_length_that_is_not_the_count() {
        let _ = defaults::<1>(&MIXED, Scope::Project);
    }

    #[test]
    fn an_entry_is_found_by_its_place_in_its_scope() {
        assert_eq!(position(&MIXED, Scope::Sound, ParamId(1000)), Some(0));
        assert_eq!(position(&MIXED, Scope::Sound, ParamId(1001)), Some(1));
        assert_eq!(position(&MIXED, Scope::Device, ParamId(1)), Some(0));
        assert_eq!(position(&MIXED, Scope::Track, ParamId(1001)), None);
        assert_eq!(position(&MIXED, Scope::Sound, ParamId(7)), None);
    }

    #[test]
    fn counted_values_move_one_per_click_and_stop_at_the_ends() {
        assert_eq!(moved(&VELOCITY, 0, 1, false), 1);
        assert_eq!(moved(&VELOCITY, 1, 1, false), 1);
        assert_eq!(moved(&VELOCITY, 1, -5, false), 0);
        assert_eq!(moved(&VELOCITY, 0, 1, true), 1);
        assert_eq!(moved(&VELOCITY, 1, -1, true), 0);
    }

    #[test]
    fn smooth_values_move_by_the_click_or_a_sixteenth_with_shift() {
        assert_eq!(moved(&SMOOTH, 0, 1, false), 512);
        assert_eq!(moved(&SMOOTH, 0, 1, true), 32);
        assert_eq!(moved(&SMOOTH, 0, 3, false), 1_536);
        assert_eq!(moved(&SMOOTH, 65_500, 1, false), 65_535);
        assert_eq!(moved(&SMOOTH, 100, -1, false), 0);
        assert_eq!(moved(&SMOOTH, 100, i32::MIN, false), 0);
        assert_eq!(moved(&SMOOTH, 100, i32::MAX, false), 65_535);
    }

    #[test]
    fn switches_read_off_and_on() {
        assert_eq!(text(&VELOCITY, 0).as_str(), "Off");
        assert_eq!(text(&VELOCITY, 1).as_str(), "On");
    }

    #[test]
    fn the_master_list_passes_its_own_check() {
        assert_eq!(check(ENTRIES), Ok(()));
    }

    #[test]
    fn check_accepts_the_edges_of_every_block() {
        for (scope, id) in [
            (Scope::Device, 1),
            (Scope::Device, 99),
            (Scope::Project, 100),
            (Scope::Project, 199),
            (Scope::Track, 200),
            (Scope::Track, 299),
            (Scope::Sound, 1_000),
            (Scope::Sound, 9_999),
            (Scope::Slot, 10_000),
            (Scope::Slot, u16::MAX),
        ] {
            let entry = Entry {
                id: ParamId(id),
                scope,
                ..VELOCITY
            };

            assert_eq!(check(&[entry]), Ok(()), "{scope:?} {id}");
        }
    }

    #[test]
    fn check_refuses_what_the_rules_forbid() {
        let outside = "an ID lies outside its scope's block";

        assert_eq!(check(&[VELOCITY, VELOCITY]), Err("two entries share an ID"));
        assert_eq!(
            check(&[Entry {
                id: ParamId(100),
                ..VELOCITY
            }]),
            Err(outside)
        );
        assert_eq!(
            check(&[Entry {
                id: ParamId(50),
                scope: Scope::Sound,
                ..SMOOTH
            }]),
            Err(outside)
        );
        assert_eq!(
            check(&[Entry {
                id: ParamId(9_999),
                scope: Scope::Track,
                ..SMOOTH
            }]),
            Err(outside)
        );
        assert_eq!(
            check(&[Entry {
                id: ParamId(10_000),
                scope: Scope::Track,
                ..SMOOTH
            }]),
            Err(outside)
        );
        assert_eq!(
            check(&[Entry {
                id: ParamId(299),
                scope: Scope::Slot,
                ..SMOOTH
            }]),
            Err(outside)
        );
        assert_eq!(
            check(&[Entry {
                default: 2,
                ..VELOCITY
            }]),
            Err("a default lies outside the range")
        );
        assert_eq!(
            check(&[Entry {
                high: 1_000,
                ..SMOOTH
            }]),
            Err("a smooth entry does not run from 0 to 65,535")
        );
        assert_eq!(
            check(&[Entry {
                click: 700,
                ..SMOOTH
            }]),
            Err("a smooth entry's click does not divide by 16")
        );
        assert_eq!(
            check(&[Entry {
                high: 2,
                ..VELOCITY
            }]),
            Err("a switch does not run from 0 to 1")
        );
    }

    /// A list whose keys are not in order, to show that a list moves along its choices.
    const OUT_OF_ORDER: Entry = Entry {
        id: ParamId(1000),
        name: "Out of order",
        high: 7,
        default: 3,
        choices: &[choice(3, "Three"), choice(0, "Zero"), choice(7, "Seven")],
        ..LIST_SOUND
    };

    #[test]
    fn the_list_passes_its_check_with_46_sound_5_device_5_project_and_10_track_entries() {
        assert_eq!(check(ENTRIES), Ok(()));
        assert_eq!(count(ENTRIES, Scope::Sound), 46);
        assert_eq!(count(ENTRIES, Scope::Device), 5);
        assert_eq!(count(ENTRIES, Scope::Project), 5);
        assert_eq!(count(ENTRIES, Scope::Track), 10);
    }

    #[test]
    fn check_refuses_a_frame_entry_with_a_click() {
        assert_eq!(check(&[START]), Ok(()));
        assert_eq!(
            check(&[Entry {
                click: 512,
                ..START
            }]),
            Err("a frame entry has a click or does not run from 0 to 2,147,483,647")
        );
    }

    #[test]
    fn frames_move_by_a_128th_of_the_file_or_a_sixteenth_with_shift() {
        assert_eq!(moved_frame(0, 1, false, 48_000), 375);
        assert_eq!(moved_frame(0, 1, true, 48_000), 23);
        assert_eq!(moved_frame(47_900, 1, false, 48_000), 47_999);
        assert_eq!(moved_frame(10, -1, false, 48_000), 0);
        assert_eq!(moved_frame(0, 1, true, 100), 1);
    }

    #[test]
    fn frames_read_as_a_percent_with_one_decimal() {
        let percent = |value| {
            let mut out = Label::<16>::new();
            format_frame(value, 48_000, &mut out);
            out
        };

        assert_eq!(percent(0).as_str(), "0.0%");
        assert_eq!(percent(47_999).as_str(), "100.0%");
        assert_eq!(percent(2_016).as_str(), "4.2%");
        assert_eq!(percent(44_160).as_str(), "92.0%");
    }

    #[test]
    fn a_one_frame_file_reads_0_percent_and_never_moves() {
        let mut out = Label::<16>::new();

        format_frame(0, 1, &mut out);

        assert_eq!(out.as_str(), "0.0%");
        assert_eq!(moved_frame(0, 5, false, 1), 0);
    }

    #[test]
    fn notes_read_as_names() {
        assert_eq!(text(&ROOT_NOTE, 60).as_str(), "C4");
        assert_eq!(text(&ROOT_NOTE, 61).as_str(), "C#4");
        assert_eq!(text(&ROOT_NOTE, 0).as_str(), "C\u{2212}1");
        assert_eq!(text(&ROOT_NOTE, 127).as_str(), "G9");
    }

    #[test]
    fn lists_move_along_their_choices_and_stop_at_the_ends() {
        assert_eq!(moved(&OUT_OF_ORDER, 0, 1, false), 7);
        assert_eq!(moved(&OUT_OF_ORDER, 0, 5, false), 7);
        assert_eq!(moved(&OUT_OF_ORDER, 3, -1, false), 3);
        assert_eq!(moved(&OUT_OF_ORDER, 7, -1, false), 0);
        assert_eq!(moved(&OUT_OF_ORDER, 7, i32::MIN, false), 3);
        assert_eq!(moved(&OUT_OF_ORDER, 3, i32::MAX, false), 7);
        assert_eq!(moved(&WAVE, SAW, 10, true), SUPERSAW);
    }

    #[test]
    fn counts_ignore_shift() {
        assert_eq!(moved(&TRANSPOSE, 0, 1, true), 1);
        assert_eq!(moved(&FINE_TUNE, 50, 1, false), 50);
        assert_eq!(moved(&PITCH_AMOUNT, 47, 1, true), 48);
        assert_eq!(moved(&PITCH_AMOUNT, 48, 1, false), 48);
        assert_eq!(moved(&PITCH_AMOUNT, -47, -5, false), -48);
    }

    #[test]
    fn percentages_are_whole() {
        assert_eq!(text(&CUTOFF, 65_535).as_str(), "100%");
        assert_eq!(text(&CUTOFF, 41_943).as_str(), "64%");
        assert_eq!(text(&CUTOFF, 0).as_str(), "0%");
        assert_eq!(text(&LEVEL, 52_428).as_str(), "80%");
    }

    #[test]
    fn signed_values_read_plus_zero_in_the_middle() {
        assert_eq!(text(&ENVELOPE_AMOUNT, 32_768).as_str(), "+0");
        assert_eq!(text(&ENVELOPE_AMOUNT, 45_875).as_str(), "+40");
        assert_eq!(text(&ENVELOPE_AMOUNT, 0).as_str(), "\u{2212}100");
        assert_eq!(text(&ENVELOPE_AMOUNT, 65_535).as_str(), "+100");
        assert_eq!(text(&TRANSPOSE, 12).as_str(), "+12");
        assert_eq!(text(&TRANSPOSE, -7).as_str(), "\u{2212}7");
        assert_eq!(text(&TRANSPOSE, 0).as_str(), "+0");
        assert_eq!(text(&PITCH_AMOUNT, 0).as_str(), "+0");
        assert_eq!(text(&PITCH_AMOUNT, 48).as_str(), "+48");
        assert_eq!(text(&PITCH_AMOUNT, -48).as_str(), "\u{2212}48");
    }

    #[test]
    fn times_read_in_milliseconds_then_seconds() {
        assert_eq!(text(&ATTACK, 0).as_str(), "0 ms");
        assert_eq!(text(&ATTACK, 6_554).as_str(), "10 ms");
        assert_eq!(text(&ATTACK, 14_117).as_str(), "100 ms");
        assert_eq!(text(&ATTACK, 49_151).as_str(), "4.2 s");
        assert_eq!(text(&ATTACK, 65_535).as_str(), "10.0 s");
        assert_eq!(text(&GLIDE_TIME, 65_535).as_str(), "2.0 s");
        assert_eq!(text(&PITCH_DECAY, PITCH_DECAY.default).as_str(), "40 ms");
        assert_eq!(text(&PITCH_DECAY, 65_535).as_str(), "10.0 s");
    }

    #[test]
    fn lists_read_their_labels() {
        assert_eq!(text(&MODE, LP_24).as_str(), "LP 24");
        assert_eq!(text(&CHOKE_GROUP, 0).as_str(), "None");
        assert_eq!(text(&CHOKE_GROUP, 3).as_str(), "3");
        assert_eq!(text(&TRIGGER, ONE_SHOT).as_str(), "One-shot");
    }

    #[test]
    fn curves_give_the_sound_its_numbers() {
        assert_eq!(real(&CUTOFF, 0), 20.0);
        assert!(libm::fabsf(real(&CUTOFF, 65_535) - 20_000.0) < 0.5);
        assert!(libm::fabsf(real(&RELEASE, 14_117) - 0.1) < 0.0001);
        assert_eq!(real(&LEVEL, 65_535), 1.0);
        assert_eq!(real(&PAN, 0), -1.0);
        assert_eq!(real(&PAN, 32_768), 0.0);
    }

    #[test]
    fn a_new_sound_is_the_plain_open_saw() {
        const DEFAULTS: [i32; SOUND_VALUES] = defaults(ENTRIES, Scope::Sound);
        let default = |entry: &Entry| {
            DEFAULTS[position(ENTRIES, Scope::Sound, entry.id).expect("a sound entry")]
        };

        assert_eq!(default(&WAVE), SAW);
        assert_eq!(default(&CUTOFF), 65_535);
        assert_eq!(default(&MODE), LP_24);
        assert_eq!(default(&SUSTAIN), 65_535);
        assert_eq!(default(&RELEASE), 14_117);
        assert_eq!(default(&LEVEL), 52_428);
        assert_eq!(default(&PLAY_MODE), POLY);
        assert_eq!(default(&TRIGGER), GATE);
        assert_eq!(default(&PITCH_AMOUNT), 0);
    }

    #[test]
    fn tempo_moves_1_bpm_a_click_and_0_1_with_shift_within_30_and_300() {
        assert_eq!(moved(&TEMPO, 12_000, 1, false), 12_100);
        assert_eq!(moved(&TEMPO, 12_000, -3, true), 11_970);
        assert_eq!(moved(&TEMPO, 29_950, 1, false), 30_000);
        assert_eq!(moved(&TEMPO, 3_005, -1, true), 3_000);
    }

    #[test]
    fn tempo_shows_one_decimal() {
        assert_eq!(text(&TEMPO, 12_000).as_str(), "120.0");
        assert_eq!(text(&TEMPO, 3_000).as_str(), "30.0");
        assert_eq!(text(&TEMPO, 30_000).as_str(), "300.0");
        assert_eq!(text(&TEMPO, 12_345).as_str(), "123.5");
        assert_eq!(text(&TEMPO, 12_344).as_str(), "123.4");
        assert_eq!(real(&TEMPO, 12_345), 12_345.0);
    }

    #[test]
    fn the_list_refuses_a_tempo_with_a_click_or_choices() {
        const WITH_CHOICES: Entry = Entry {
            choices: &[choice(12_000, "Normal")],
            ..TEMPO
        };

        assert_eq!(check(&[TEMPO]), Ok(()));
        assert_eq!(
            check(&[Entry {
                click: 512,
                ..TEMPO
            }]),
            Err("a tempo has a click or choices")
        );
        assert_eq!(
            check(&[WITH_CHOICES]),
            Err("a tempo has a click or choices")
        );
    }

    #[test]
    fn the_metronome_entries_are_device_entries_numbered_3_and_4() {
        assert_eq!((METRONOME.id, METRONOME.scope), (ParamId(3), Scope::Device));
        assert_eq!(METRONOME.default, 0);
        assert_eq!(
            (METRONOME_LEVEL.id, METRONOME_LEVEL.scope),
            (ParamId(4), Scope::Device)
        );
        assert_eq!(METRONOME_LEVEL.default, METRONOME_LEVEL_DEFAULT);
        assert_eq!((TEMPO.id, TEMPO.scope), (ParamId(100), Scope::Project));
        assert_eq!(TEMPO.default, 12_000);
    }

    #[test]
    fn quantize_and_count_in_are_on_the_list() {
        assert_eq!(
            (
                QUANTIZE.id,
                QUANTIZE.scope,
                QUANTIZE.curve,
                QUANTIZE.default
            ),
            (ParamId(102), Scope::Project, Curve::Switch, 1)
        );
        assert_eq!(
            (
                COUNT_IN.id,
                COUNT_IN.scope,
                COUNT_IN.curve,
                COUNT_IN.default
            ),
            (ParamId(5), Scope::Device, Curve::List, 1)
        );
        assert_eq!(text(&COUNT_IN, 0).as_str(), "Off");
        assert_eq!(text(&COUNT_IN, 1).as_str(), "1 bar");
        assert_eq!(check(ENTRIES), Ok(()));
    }

    #[test]
    fn the_mix_entries_are_numbered_101_200_and_201_with_full_levels_and_no_mute() {
        assert_eq!(
            (MASTER_LEVEL.id, MASTER_LEVEL.scope),
            (ParamId(101), Scope::Project)
        );
        assert_eq!(
            (TRACK_LEVEL.id, TRACK_LEVEL.scope),
            (ParamId(200), Scope::Track)
        );
        assert_eq!((MUTE.id, MUTE.scope), (ParamId(201), Scope::Track));
        assert_eq!(
            [MASTER_LEVEL.default, TRACK_LEVEL.default, MUTE.default],
            [65_535, 65_535, 0]
        );
        assert_eq!(
            defaults::<10>(ENTRIES, Scope::Track),
            [65_535, 0, 480, 50, 0, 145, 0, 0, 1, 50]
        );
        assert_eq!(MUTE.curve, Curve::Switch);
        assert_eq!(
            [MASTER_LEVEL.curve, TRACK_LEVEL.curve],
            [Curve::Level, Curve::Level]
        );
    }

    #[test]
    fn grid_is_a_track_list_of_13_note_values_in_ticks_from_1_64t_to_1_1() {
        assert_eq!(
            (GRID.id, GRID.scope, GRID.curve, GRID.low, GRID.high),
            (ParamId(202), Scope::Track, Curve::List, 80, 7_680)
        );
        assert_eq!(position(ENTRIES, Scope::Track, GRID.id), Some(2));
        assert!(GRIDS.is_sorted_by(|a, b| a.key < b.key));
        assert_eq!((GRIDS[0].key, GRIDS[12].key), (80, 7_680));
        assert_eq!(text(&GRID, GRID.default).as_str(), "1/16");
        assert_eq!(text(&GRID, 320).as_str(), "1/16T");
        assert_eq!(moved(&GRID, 480, -9, false), 80);
        assert_eq!(moved(&GRID, 480, 9, false), 7_680);
    }

    #[test]
    fn swing_is_a_track_count_from_50_to_75_shown_in_percent() {
        assert_eq!(
            (SWING.id, SWING.scope, SWING.default),
            (ParamId(203), Scope::Track, 50)
        );
        assert_eq!(text(&SWING, 66).as_str(), "66%");
        assert_eq!(moved(&SWING, 50, 1, false), 51);
        assert_eq!(moved(&SWING, 50, 1, true), 51);
        assert_eq!(moved(&SWING, 74, 3, false), 75);
        assert_eq!(moved(&SWING, 51, -5, false), 50);
    }

    #[test]
    fn key_and_scale_are_the_projects_and_chord_and_its_shape_the_tracks() {
        assert_eq!(
            (KEY.id, KEY.scope, KEY.default),
            (ParamId(103), Scope::Project, 0)
        );
        assert_eq!(
            (SCALE.id, SCALE.scope, SCALE.default),
            (ParamId(104), Scope::Project, 0)
        );
        assert_eq!(
            (CHORD.id, CHORD.scope, CHORD.default),
            (ParamId(204), Scope::Track, 0)
        );
        assert_eq!(
            (OWN_SHAPE.id, OWN_SHAPE.scope, OWN_SHAPE.default),
            (ParamId(205), Scope::Track, 145)
        );
        assert_eq!(text(&KEY, 10).as_str(), "A#");
        assert_eq!(text(&SCALE, 0).as_str(), "Chromatic");
        assert_eq!(text(&SCALE, 12).as_str(), "Blues");
        assert_eq!(text(&CHORD, 3).as_str(), "Own shape");
        assert_eq!(SCALE.choices.len(), 13);
    }

    #[test]
    fn repeat_mode_range_and_length_are_the_tracks() {
        assert_eq!(
            (REPEAT.id, REPEAT.scope, REPEAT.default),
            (ParamId(206), Scope::Track, 0)
        );
        assert_eq!(
            (ARP_MODE.id, ARP_MODE.scope, ARP_MODE.default),
            (ParamId(207), Scope::Track, 0)
        );
        assert_eq!(
            (RANGE.id, RANGE.scope, RANGE.default),
            (ParamId(208), Scope::Track, 1)
        );
        assert_eq!(
            (REPEAT_LENGTH.id, REPEAT_LENGTH.scope, REPEAT_LENGTH.default),
            (ParamId(209), Scope::Track, 50)
        );
        assert_eq!(text(&REPEAT, 1).as_str(), "On");
        assert_eq!(text(&ARP_MODE, 3).as_str(), "Up and down");
        assert_eq!(text(&ARP_MODE, 5).as_str(), "Chord");
        assert_eq!(text(&RANGE, 4).as_str(), "4");
        assert_eq!(text(&REPEAT_LENGTH, 50).as_str(), "50%");
        assert_eq!(moved(&REPEAT_LENGTH, 50, 1, false), 51);
        assert_eq!(moved(&REPEAT_LENGTH, 11, -5, false), 10);
        assert_eq!(moved(&RANGE, 3, 5, false), 4);
    }

    #[test]
    fn check_refuses_a_bad_list_or_count() {
        const LIST: Entry = Entry {
            id: ParamId(1000),
            high: 1,
            choices: &[choice(1, "One")],
            default: 1,
            ..LIST_SOUND
        };
        const SHARED_KEY: Entry = Entry {
            choices: &[choice(1, "One"), choice(1, "Uno")],
            ..LIST
        };

        assert_eq!(check(&[LIST]), Ok(()));
        assert_eq!(check(&[SHARED_KEY]), Err("a list's choices share a key"));
        assert_eq!(
            check(&[Entry { default: 0, ..LIST }]),
            Err("a list's default is not one of its choices")
        );
        assert_eq!(
            check(&[Entry {
                high: 65_535,
                click: 512,
                ..LIST
            }]),
            Err("a list or a count has a click")
        );
        assert_eq!(
            check(&[Entry {
                curve: Curve::Count,
                ..SMOOTH
            }]),
            Err("a list or a count has a click")
        );
        assert_eq!(
            check(&[Entry { click: 0, ..SMOOTH }]),
            Err("a smooth curve has no click")
        );
    }
}
