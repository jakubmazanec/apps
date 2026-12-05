//! What the opening found wrong (S16): one problem is said in the header, two or more go in a box.

use super::HeaderMessage;
use crate::budget;
use crate::label::Label;
use crate::palette::{ACCENT, RECORD};
use crate::screen::Color;
use crate::ui::text;
use core::fmt::{self, Write};

/// The widest line of the problems box in pixels; a pattern line wider than this is a count.
pub const BOX_LINE_WIDTH: i32 = 464;

/// A bit for each position of the pattern list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Positions([u64; budget::PATTERNS.div_ceil(64)]);

impl Positions {
    pub fn add(&mut self, position: u16) {
        self.0[usize::from(position / 64)] |= 1 << (position % 64);
    }

    /// The positions, from the first.
    fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        (0..budget::PATTERNS as u16)
            .filter(|&position| self.0[usize::from(position / 64)] & 1 << (position % 64) != 0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsProblem {
    /// `settings` was not good and its `.prev` was.
    Restored,
    /// Neither was good, but one was there.
    Unreadable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problems {
    /// Whether a request of the opening failed, so that nothing is saved until the next start.
    pub storage_failed: bool,
    /// The project that could not be opened.
    pub cant_open: Option<u32>,
    /// Whether the project opened from its `.prev`.
    pub restored: bool,
    pub settings: Option<SettingsProblem>,
    /// The patterns whose file was damaged, and those whose file was missing.
    pub damaged: Positions,
    pub missing: Positions,
    /// The notes dropped as their sound is not in the pool, and as they lie past their pattern's
    /// end.
    pub missing_sound_notes: u32,
    pub past_end_notes: u32,
    /// The start-up's message (`StartUp::result`).
    pub library: Option<HeaderMessage>,
    /// The paths of sample sounds that the library does not hold, each once.
    pub samples_missing: u32,
}

impl Problems {
    pub const fn new() -> Self {
        Self {
            storage_failed: false,
            cant_open: None,
            restored: false,
            settings: None,
            damaged: Positions([0; budget::PATTERNS.div_ceil(64)]),
            missing: Positions([0; budget::PATTERNS.div_ceil(64)]),
            missing_sound_notes: 0,
            past_end_notes: 0,
            library: None,
            samples_missing: 0,
        }
    }

    /// Its lines in S16's order, each with its colour.
    pub fn lines(&self) -> impl Iterator<Item = (Label<128>, Color)> + '_ {
        let red = |text| (text, RECORD);
        [
            self.storage_failed
                .then(|| red(Label::of("Storage can't be read. Not saved"))),
            self.cant_open
                .map(|number| red(line(format_args!("Project {number} can't be opened")))),
            self.restored
                .then(|| red(Label::of("Restored from last save"))),
            self.settings.map(|problem| {
                red(Label::of(match problem {
                    SettingsProblem::Restored => "Settings restored from last save",
                    SettingsProblem::Unreadable => "Settings can't be read",
                }))
            }),
            patterns(self.damaged, "damaged").map(red),
            patterns(self.missing, "missing").map(red),
            counted(
                self.missing_sound_notes,
                "note",
                "of a missing sound dropped",
            )
            .map(red),
            counted(self.past_end_notes, "note", "past a pattern's end dropped").map(red),
            self.library.map(|message| (message.text, message.color)),
            counted(self.samples_missing, "sample", "missing").map(|text| (text, ACCENT)),
        ]
        .into_iter()
        .flatten()
    }
}

impl Default for Problems {
    fn default() -> Self {
        Self::new()
    }
}

/// The line `text` writes; what does not fit is cut.
fn line(text: fmt::Arguments<'_>) -> Label<128> {
    let mut line = Label::new();
    line.write_fmt(text)
        .expect("writing to a label never fails");
    line
}

/// "Pattern 3 damaged", "Patterns 3 and 5 damaged" or "Patterns 3, 5 and 9 damaged" for
/// `positions` from 1, or "23 patterns damaged" when the names are too wide for the box; none
/// without any.
fn patterns(positions: Positions, what: &str) -> Option<Label<128>> {
    let count = positions.iter().count();
    let mut text = line(format_args!("Pattern{}", if count == 1 { "" } else { "s" }));
    for (n, position) in positions.iter().enumerate() {
        let before = match n {
            0 => " ",
            n if n == count - 1 => " and ",
            _ => ", ",
        };
        write!(text, "{before}{}", position + 1).expect("writing to a label never fails");
    }
    write!(text, " {what}").expect("writing to a label never fails");
    // A list the label cuts is wider than the box's line too.
    if text::width(text.as_str()) > BOX_LINE_WIDTH {
        text = line(format_args!("{count} patterns {what}"));
    }
    (count > 0).then_some(text)
}

/// "1 note of a missing sound dropped" or "4 notes of a missing sound dropped": `count` of `thing`
/// and the rest; none for 0.
fn counted(count: u32, thing: &str, rest: &str) -> Option<Label<128>> {
    (count > 0).then(|| {
        line(format_args!(
            "{count} {thing}{} {rest}",
            if count == 1 { "" } else { "s" }
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::String;
    use std::vec::Vec;

    fn said(problems: &Problems) -> Vec<(String, Color)> {
        problems
            .lines()
            .map(|(text, color)| (String::from(text.as_str()), color))
            .collect()
    }

    #[test]
    fn lines_follow_their_order() {
        let mut problems = Problems::new();
        problems.samples_missing = 2;
        problems.library = Some(HeaderMessage {
            text: Label::of("Library too big. 1 file not loaded"),
            color: RECORD,
            name: (0, 0),
        });
        problems.past_end_notes = 4;
        problems.missing_sound_notes = 1;
        problems.missing.add(4);
        problems.damaged.add(2);
        problems.settings = Some(SettingsProblem::Restored);
        problems.restored = true;
        problems.cant_open = Some(3);
        problems.storage_failed = true;

        assert_eq!(
            said(&problems),
            [
                ("Storage can't be read. Not saved", RECORD),
                ("Project 3 can't be opened", RECORD),
                ("Restored from last save", RECORD),
                ("Settings restored from last save", RECORD),
                ("Pattern 3 damaged", RECORD),
                ("Pattern 5 missing", RECORD),
                ("1 note of a missing sound dropped", RECORD),
                ("4 notes past a pattern's end dropped", RECORD),
                ("Library too big. 1 file not loaded", RECORD),
                ("2 samples missing", ACCENT),
            ]
            .map(|(text, color)| (String::from(text), color))
        );
        problems.settings = Some(SettingsProblem::Unreadable);
        assert_eq!(said(&problems)[3].0, "Settings can't be read");
        assert_eq!(said(&Problems::new()), []);
    }

    #[test]
    fn patterns_share_a_line() {
        let mut problems = Problems::new();
        problems.damaged.add(2);
        assert_eq!(said(&problems)[0].0, "Pattern 3 damaged");
        problems.damaged.add(4);
        assert_eq!(said(&problems)[0].0, "Patterns 3 and 5 damaged");
        problems.damaged.add(8);
        assert_eq!(said(&problems)[0].0, "Patterns 3, 5 and 9 damaged");
    }

    #[test]
    fn patterns_too_many_to_name_become_a_count() {
        let mut problems = Problems::new();
        for position in 0..17 {
            problems.damaged.add(position);
            problems.missing.add(position);
        }
        assert_eq!(
            said(&problems)[0].0,
            "Patterns 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 and 17 damaged"
        );
        assert_eq!(
            said(&problems)[1].0,
            "Patterns 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16 and 17 missing"
        );
        problems.damaged.add(17);
        problems.missing.add(17);
        assert_eq!(said(&problems)[0].0, "18 patterns damaged");
        assert_eq!(said(&problems)[1].0, "18 patterns missing");
    }

    #[test]
    fn counts_say_one_or_many() {
        let mut problems = Problems::new();
        problems.missing_sound_notes = 1;
        problems.samples_missing = 1;
        assert_eq!(said(&problems)[0].0, "1 note of a missing sound dropped");
        assert_eq!(said(&problems)[1].0, "1 sample missing");
        problems.missing_sound_notes = 4;
        assert_eq!(said(&problems)[0].0, "4 notes of a missing sound dropped");
    }
}
