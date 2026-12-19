//! STEP's main area, which ROLL shares: the lanes' labels, the grid with its tint and lines, the
//! notes, the cursor and the music (Look, "STEP" and "ROLL").

use crate::control::roll::ROLL_PIXELS;
use crate::control::step_view::{CELL, GRID_CELLS, GRID_END, PAGE_TICKS, grid_left, place_of};
use crate::font::glyph;
use crate::palette::{
    ACCENT, BACKGROUND, FAINT, LINE, NOTE_LOUD, NOTE_MID, NOTE_SOFT, SHOWN_BAR, TEXT,
};
use crate::project::Signature;
use crate::screen::{Canvas, Color};
use crate::ui::layout::{ROW_FIRST, ROW_HEIGHT, ROW_PITCH, TEXT_INSET, rect};
use crate::ui::text;

/// The first column of the labels and the separators, 1 px inside the screen's edge.
const LEFT: i32 = 1;
/// A note's block: 2 px right of the pixel its note starts at, 1 px below its lane's top, 5 px wide
/// and 11 high (S6). A note ends 2 px before the line it reaches.
pub const NOTE_X: i32 = 2;
pub const NOTE_WIDTH: i32 = CELL - 3;
const NOTE_HEIGHT: i32 = ROW_HEIGHT - 2;
/// A note with a condition is 7 px tall, on its lane's rows 3 to 9 (S14).
const SHORT_HEIGHT: u32 = 7;

/// What a cell shows (S6): the notes of its lane's sound that start in its grid step, or for a
/// lane's tail from the left, those that start before the first shown cell and reach into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    /// The loudest note's velocity.
    pub velocity: u8,
    /// How many notes there are.
    pub count: u8,
    /// The earliest start of the notes, in ticks after their cell's first tick, 0 for notes from
    /// before the first shown cell.
    pub start: u16,
    /// The latest end of the notes, in layout ticks after their cell's first tick, dark cells
    /// too.
    pub end: u16,
    /// The hits of the first note, which a cell of one note shows as a comb (S14).
    pub hits: u8,
    /// Whether every note has a condition other than Always: the block is 7 px tall (S14).
    pub short: bool,
}

/// A pixel of ROLL's notes in one byte: a palette index in bits 0 to 6 and in bit 7 whether its
/// note has a condition, so it is drawn 7 px tall (S15).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollPixel(pub u8);

impl RollPixel {
    /// No note: the grid shows.
    pub const NONE: Self = Self(BACKGROUND.0);

    pub fn new(color: Color, short: bool) -> Self {
        assert!(color.0 < 0x80, "the palette index leaves bit 7 free");
        Self(color.0 | (u8::from(short) << 7))
    }

    pub fn color(self) -> Color {
        Color(self.0 & 0x7f)
    }

    pub fn short(self) -> bool {
        self.0 >> 7 == 1
    }
}

/// The pixel nearest to `ticks` at `column` ticks to `CELL` pixels, half up.
pub fn pixel(ticks: u32, column: u32) -> i32 {
    ((ticks * CELL as u32 + column / 2) / column) as i32
}

/// A lane as the names column shows it.
#[derive(Clone, Copy)]
pub struct LaneView<'a> {
    pub label: &'a str,
    pub color: Color,
    /// Whether the cursor is on the lane: its label is inverted.
    pub selected: bool,
    /// Whether the separator above the lane is in the line grey instead of faint: STEP's first
    /// extra lane, ROLL's B under each C.
    pub line_above: bool,
}

/// The notes of the shown lanes, from the first shown cell.
#[derive(Clone, Copy)]
pub enum GridNotes<'a> {
    /// STEP's cells, and each lane's notes from before the first shown cell that reach into it as a
    /// mark of that cell's first tick, drawn as its tail alone from the grid's left line.
    Marks(&'a [[Option<Mark>; GRID_CELLS]], &'a [Option<Mark>]),
    /// ROLL's pixel of each lane from the grid's left line, none where no note is.
    Pixels(&'a [[RollPixel; ROLL_PIXELS]]),
}

/// The cells to draw an outline around (S10): their first and last lane and column, counted from
/// the shown ones, which may lie outside the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outline {
    pub lanes: (i32, i32),
    pub columns: (i32, i32),
}

/// STEP's main area as `draw_step` draws it, or ROLL's with its rows as the lanes.
pub struct StepPicture<'a> {
    /// The shown lanes, at most `LANES_SHOWN`.
    pub lanes: &'a [LaneView<'a>],
    pub columns: u32,
    pub first_cell: u32,
    /// The pattern's cells.
    pub cells: u32,
    /// The ticks a cell stands for (S3).
    pub column: u32,
    pub signature: Signature,
    /// The page the step buttons show, counted over the pattern.
    pub shown_page: u32,
    pub notes: GridNotes<'a>,
    /// The cursor's cell, or a region's cells in its place.
    pub cursor: Option<Outline>,
    /// The music line's x.
    pub music: Option<i32>,
}

/// Draws STEP's main area (S3 to S7): the cells from the first one, as many as the columns and the
/// pattern have, with a tint on the dark cells and the page the step buttons show, then the lines
/// that start at each cell's left edge and after the last one; the lanes with their labels,
/// separators and notes, a `Pixels` lane's pixels on its rows + 1 to + 11 or, when short, rows 3
/// to 9; the cursor's outline and last the music. The outline lies in the accent 1 px outside the
/// shown part of its cells, without the sides whose cells go on past the view's edge.
pub fn draw_step(canvas: &mut impl Canvas, picture: &StepPicture) {
    let StepPicture {
        lanes,
        columns,
        first_cell,
        cells,
        column: column_ticks,
        signature,
        shown_page,
        notes,
        cursor,
        music,
        ..
    } = *picture;
    let x = |column: u32| grid_left(columns) + CELL * column as i32;
    let shown = columns.min(cells.saturating_sub(first_cell));
    let height = (ROW_PITCH * lanes.len() as i32 - 1) as u32;
    for column in 0..shown {
        let cell = first_cell + column;
        let tint = if place_of(cell, signature, column_ticks).is_none() {
            FAINT
        } else if cell / (PAGE_TICKS / column_ticks) == shown_page {
            SHOWN_BAR
        } else {
            continue;
        };
        canvas.fill_rect(rect(x(column), ROW_FIRST, CELL, height as i32), tint);
    }
    for column in 0..=shown {
        // A page's start is a beat's too.
        let line = match place_of(first_cell + column, signature, column_ticks) {
            Some(place) if place.place == 0 => LINE,
            Some(place) if u32::from(place.place) % signature.beat_ticks() == 0 => FAINT,
            _ => continue,
        };
        canvas.vline(x(column), ROW_FIRST, height, line);
    }
    for (row, lane) in lanes.iter().enumerate() {
        let y = ROW_FIRST + ROW_PITCH * row as i32;
        if lane.selected {
            canvas.fill_rect(
                rect(
                    LEFT,
                    y,
                    text::width(lane.label) + 2 * TEXT_INSET,
                    ROW_HEIGHT,
                ),
                ACCENT,
            );
        }
        text::draw(
            canvas,
            LEFT + TEXT_INSET,
            y,
            lane.label,
            if lane.selected {
                BACKGROUND
            } else {
                lane.color
            },
        );
        if row > 0 {
            let line = if lane.line_above { LINE } else { FAINT };
            canvas.hline(LEFT, y - 1, (GRID_END - LEFT + 1) as u32, line);
        }
        // The top row and the height of a block, 7 px from row 3 when its notes have a condition.
        let block_rows = |short: bool| {
            if short {
                (y + 3, SHORT_HEIGHT)
            } else {
                (y + 1, NOTE_HEIGHT as u32)
            }
        };
        let (marks, from_left) = match notes {
            GridNotes::Marks(marks, from_left) => (&marks[row], from_left[row]),
            GridNotes::Pixels(pixels) => {
                for (x, &pixel) in (grid_left(columns)..).zip(&pixels[row]) {
                    if pixel != RollPixel::NONE {
                        let (top, height) = block_rows(pixel.short());
                        canvas.vline(x, top, height, pixel.color());
                    }
                }
                continue;
            }
        };
        let grey = |mark: Mark| match mark.velocity {
            100.. => NOTE_LOUD,
            60.. => NOTE_MID,
            _ => NOTE_SOFT,
        };
        // The last pixel of `mark` in `column`: 2 px before the line at its end or the grid's
        // closing line, whichever comes first.
        let last = |column: u32, mark: Mark| {
            (x(column) + pixel(u32::from(mark.end), column_ticks)).min(x(shown)) - NOTE_X
        };
        if let Some(mark) = from_left {
            canvas.fill_rect(
                rect(x(0), y + ROW_HEIGHT / 2 - 1, last(0, mark) + 1 - x(0), 2),
                grey(mark),
            );
        }
        for (column, &mark) in (0..shown).zip(marks) {
            let Some(mark) = mark else { continue };
            let color = grey(mark);
            // From the cell's left line to the grid's closing line, which no block crosses.
            let edge = CELL * (shown - column) as i32;
            let first =
                (NOTE_X + pixel(u32::from(mark.start), column_ticks)).min(edge - NOTE_WIDTH + 1);
            let block = x(column) + first;
            // A single note's hits leave gaps in its block: column 2 for 2 hits, columns 1 and 3
            // for more.
            let (top, height) = block_rows(mark.short);
            for tooth in (0..NOTE_WIDTH).filter(|&tooth| {
                !matches!((mark.count, mark.hits, tooth), (1, 2, 2) | (1, 3.., 1 | 3))
            }) {
                canvas.vline(block + tooth, top, height, color);
            }
            // The tail runs on the block's middle rows from its right edge to the note's last
            // pixel, which is not past the grid's end, and is none when the block is longer.
            canvas.fill_rect(
                rect(
                    block + NOTE_WIDTH,
                    y + ROW_HEIGHT / 2 - 1,
                    last(column, mark) + 1 - block - NOTE_WIDTH,
                    2,
                ),
                color,
            );
            // Two digits do not fit on the block.
            if mark.count > 1
                && let Some(digit) = char::from_digit(u32::from(mark.count), 10)
            {
                canvas.glyph(block, y, glyph(digit), BACKGROUND);
            }
        }
    }
    if let Some(Outline {
        lanes: (top, bottom),
        columns: (left, right),
    }) = cursor
    {
        let (rows, shown_columns) = (lanes.len() as i32, columns as i32);
        let (first, last) = (top.max(0), bottom.min(rows - 1));
        let (from, to) = (left.max(0), right.min(shown_columns - 1));
        if first <= last && from <= to {
            let (x0, x1) = (x(from as u32), x(to as u32 + 1));
            let (y0, y1) = (
                ROW_FIRST + ROW_PITCH * first - 1,
                ROW_FIRST + ROW_PITCH * last + ROW_HEIGHT,
            );
            let (width, height) = ((x1 - x0 + 1) as u32, (y1 - y0 + 1) as u32);
            if top >= 0 {
                canvas.hline(x0, y0, width, ACCENT);
            }
            if bottom < rows {
                canvas.hline(x0, y1, width, ACCENT);
            }
            if left >= 0 {
                canvas.vline(x0, y0, height, ACCENT);
            }
            if right < shown_columns {
                canvas.vline(x1, y0, height, ACCENT);
            }
        }
    }
    if let Some(music) = music {
        canvas.vline(music, ROW_FIRST, height, TEXT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::control::roll::ROLL_COLUMNS;
    use crate::palette::{
        ACCENT, BACKGROUND, DIM, FAINT, LINE, NOTE_LOUD, NOTE_MID, NOTE_SOFT, RECORD, SHOWN_BAR,
        TEXT, sound_color,
    };
    use crate::project::pool::SoundNumber;
    use crate::project::{FOUR_FOUR, Signature};
    use crate::screen::{Canvas, Screen};
    use crate::ui::item::draw_cursor;
    use crate::ui::layout::rect;
    use crate::ui::test_pixels::{filled, ink, outlined, picture, span};
    use crate::ui::text;

    const NO_MARKS: [[Option<Mark>; GRID_CELLS]; 16] = [[None; GRID_CELLS]; 16];

    /// One lane called "1", the 16 cells of a 4/4 bar on the page the step buttons show, names 17 px
    /// wide and 57 columns.
    fn one_lane() -> StepPicture<'static> {
        StepPicture {
            lanes: &[LaneView {
                label: "1",
                color: DIM,
                selected: false,
                line_above: false,
            }],
            columns: 57,
            first_cell: 0,
            cells: 16,
            column: 480,
            signature: FOUR_FOUR,
            shown_page: 0,
            notes: GridNotes::Marks(&NO_MARKS[..1], &[None]),
            cursor: None,
            music: None,
        }
    }

    fn drawn(picture: &StepPicture) -> Screen {
        let mut screen = Screen::new();
        draw_step(&mut screen, picture);
        screen
    }

    /// Lane 0 of `one_lane` with `mark` in column `column` of a pattern of 4 bars.
    fn marked(column: usize, mark: Mark) -> Screen {
        let mut marks = NO_MARKS;
        marks[0][column] = Some(mark);
        drawn(&StepPicture {
            cells: 64,
            notes: GridNotes::Marks(&marks[..1], &[None]),
            ..one_lane()
        })
    }

    /// A note from its cell's first tick to tick `end`.
    fn note(velocity: u8, count: u8, end: u16) -> Mark {
        Mark {
            velocity,
            count,
            start: 0,
            end,
            hits: 1,
            short: false,
        }
    }

    #[test]
    fn pixels_round_half_up_at_every_scale() {
        assert_eq!(pixel(30, 480), 1);
        assert_eq!(pixel(29, 480), 0);
        assert_eq!(pixel(60, 120), 4);
        assert_eq!(pixel(5, 80), 1);
        assert_eq!(pixel(4, 80), 0);
    }

    #[test]
    fn lines_follow_the_scale() {
        // 4/4 at 120 ticks a column: a bar is 64 columns and a beat 16.
        let screen = drawn(&StepPicture {
            columns: 49,
            cells: 64,
            column: 120,
            ..one_lane()
        });
        let rows = 17..=29;

        assert!(filled(&screen, 86..=86, rows.clone(), LINE));
        for column in 1..49 {
            let x = 86 + 8 * column;
            let color = if column % 16 == 0 { FAINT } else { SHOWN_BAR };
            assert!(filled(&screen, x..=x, rows.clone(), color), "x {x}");
        }
    }

    #[test]
    fn a_note_at_1_32_takes_16_px_a_sixteenth() {
        let mut marks = NO_MARKS;
        marks[0][2] = Some(note(100, 1, 960));
        let screen = drawn(&StepPicture {
            columns: 49,
            cells: 32,
            column: 240,
            notes: GridNotes::Marks(&marks[..1], &[None]),
            ..one_lane()
        });

        // Column 2's left line at x 102: the block from + 2 and 960 ticks, 32 px, less 2 px.
        assert_eq!(span(&screen, 0..=479, 18..=18, NOTE_LOUD), Some((104, 108)));
        assert_eq!(span(&screen, 0..=479, 22..=22, NOTE_LOUD), Some((104, 132)));
    }

    #[test]
    fn a_note_is_a_block_in_its_velocitys_grey() {
        for (velocity, grey) in [
            (1, NOTE_SOFT),
            (59, NOTE_SOFT),
            (60, NOTE_MID),
            (99, NOTE_MID),
            (100, NOTE_LOUD),
            (127, NOTE_LOUD),
        ] {
            let screen = marked(0, note(velocity, 1, 0));

            // 5 by 11 px at the cell's left line + 2 and the lane's top + 1: x 24 to 28, y 18 to 28.
            assert!(
                filled(&screen, 24..=28, 18..=28, grey),
                "velocity {velocity}"
            );
            assert_eq!(ink(&screen, grey), 5 * 11, "velocity {velocity}");
        }
    }

    #[test]
    fn a_note_on_its_step_of_one_or_two_steps_is_drawn_as_it_always_was() {
        let one = marked(0, note(100, 1, 480));
        let two = marked(0, note(100, 1, 960));

        // From the cell's left line + 2 to + 6 and no tail, x 24 to 28.
        assert_eq!(span(&one, 0..=479, 22..=22, NOTE_LOUD), Some((24, 28)));
        assert_eq!(ink(&one, NOTE_LOUD), 5 * 11);
        // To + 14, x 36: the block and a tail of 8 px.
        assert_eq!(span(&two, 0..=479, 22..=22, NOTE_LOUD), Some((24, 36)));
        assert_eq!(span(&two, 0..=479, 18..=18, NOTE_LOUD), Some((24, 28)));
        assert_eq!(ink(&two, NOTE_LOUD), 5 * 11 + 8 * 2);
    }

    #[test]
    fn a_note_starts_at_the_pixel_nearest_to_its_start() {
        // 60 ticks to a pixel, half up, from the cell's left line + 2 at x 24.
        for (start, left) in [(29, 24), (30, 25), (224, 28)] {
            let screen = marked(
                0,
                Mark {
                    start,
                    end: start + 480,
                    ..note(100, 1, 0)
                },
            );

            assert_eq!(
                span(&screen, 0..=479, 18..=18, NOTE_LOUD),
                Some((left, left + 4)),
                "{start} ticks late"
            );
        }
    }

    #[test]
    fn a_note_ends_at_the_pixel_nearest_to_its_end_and_a_tap_is_the_block_alone() {
        // 700 ticks are 12 px less the 2 px gap, + 10: x 32.
        let long = marked(0, note(100, 1, 700));
        // 248 ticks would end at + 2, inside the block.
        let tap = marked(0, note(100, 1, 248));

        assert_eq!(span(&long, 0..=479, 22..=22, NOTE_LOUD), Some((24, 32)));
        assert_eq!(span(&tap, 0..=479, 22..=22, NOTE_LOUD), Some((24, 28)));
        assert_eq!(ink(&tap, NOTE_LOUD), 5 * 11);
    }

    #[test]
    fn a_long_note_has_a_tail_and_a_chord_its_count() {
        let tail = marked(0, note(100, 1, 960));

        // 2 px high from the block's right edge at the lane's top + 5: x 29 to 36, y 22 and 23.
        assert!(filled(&tail, 29..=36, 22..=23, NOTE_LOUD));
        assert_eq!(ink(&tail, NOTE_LOUD), 5 * 11 + 8 * 2);

        // A chord's count is a digit in the background colour on the block's rows 3 to 9.
        let three = marked(0, note(100, 3, 0));
        assert_eq!(
            picture(&three, 24..=28, 20..=26, BACKGROUND),
            [
                ".###.", "#...#", "....#", "..##.", "....#", "#...#", ".###."
            ]
        );
        assert!(filled(&three, 24..=28, 18..=19, NOTE_LOUD));
        assert!(filled(&three, 24..=28, 27..=28, NOTE_LOUD));
        // 2 to 9 have one, 1 and 10 or more none.
        for (count, digit) in [(1, false), (2, true), (9, true), (10, false), (255, false)] {
            let screen = marked(0, note(100, count, 0));

            assert_eq!(ink(&screen, NOTE_LOUD) < 5 * 11, digit, "count {count}");
        }
    }

    #[test]
    fn a_mark_with_a_condition_draws_a_7_px_block() {
        let short = Mark {
            short: true,
            ..note(100, 1, 0)
        };
        let screen = marked(0, short);

        // The block's rows 3 to 9, y 20 to 26; its rows 1, 2, 10 and 11 stay as the grid has them.
        assert!(filled(&screen, 24..=28, 20..=26, NOTE_LOUD));
        assert_eq!(ink(&screen, NOTE_LOUD), 5 * 7);
        assert_eq!(span(&screen, 0..=479, 18..=19, NOTE_LOUD), None);
        assert_eq!(span(&screen, 0..=479, 27..=28, NOTE_LOUD), None);
        // The count's digit still shows, on the block's 7 rows.
        let three = marked(0, Mark { count: 3, ..short });
        assert_eq!(
            picture(&three, 24..=28, 20..=26, BACKGROUND),
            [
                ".###.", "#...#", "....#", "..##.", "....#", "#...#", ".###."
            ]
        );
        // A long note's tail is as it was: 2 rows from the block's right edge.
        let tail = marked(0, Mark { end: 960, ..short });
        assert!(filled(&tail, 29..=36, 22..=23, NOTE_LOUD));
        assert_eq!(ink(&tail, NOTE_LOUD), 5 * 7 + 8 * 2);
    }

    #[test]
    fn a_single_note_with_hits_draws_a_comb() {
        let comb = |count, hits, short| {
            marked(
                0,
                Mark {
                    count,
                    hits,
                    short,
                    ..note(100, 1, 0)
                },
            )
        };
        let rows = |screen: &Screen, rows| picture(screen, 24..=28, rows, NOTE_LOUD);

        // One hit is a plain block, 2 hits leave column 2 of the block out, 3 and more columns 1
        // and 3, on all of the block's rows.
        assert_eq!(rows(&comb(1, 1, false), 18..=28), ["#####"; 11]);
        assert_eq!(rows(&comb(1, 2, false), 18..=28), ["##.##"; 11]);
        for hits in [3, 4, 8] {
            assert_eq!(
                rows(&comb(1, hits, false), 18..=28),
                ["#.#.#"; 11],
                "{hits}"
            );
        }
        // The teeth are as tall as a 7 px block.
        assert_eq!(rows(&comb(1, 3, true), 18..=28)[2..9], ["#.#.#"; 7]);
        assert_eq!(ink(&comb(1, 3, true), NOTE_LOUD), 3 * 7);
        // Notes of a chord show their digit and no gap.
        assert_eq!(rows(&comb(2, 4, false), 18..=19), ["#####"; 2]);
        assert_eq!(
            ink(&comb(2, 4, false), NOTE_LOUD),
            ink(&comb(2, 1, false), NOTE_LOUD)
        );
    }

    #[test]
    fn the_gaps_of_a_comb_show_the_grid_under_them() {
        // Column 7 of 64 starts at x 78 and its block, 2 px late, at x 80: 5 px over the line of
        // column 8 at x 86 when it starts 300 ticks (5 px) into the cell.
        let screen = marked(
            7,
            Mark {
                start: 300,
                end: 780,
                hits: 3,
                ..note(100, 1, 0)
            },
        );

        // The block's columns 0, 2 and 4 are x 85, 87 and 89, and its column 1, x 86, is the
        // faint beat line's.
        assert_eq!(span(&screen, 85..=89, 18..=28, NOTE_LOUD), Some((85, 89)));
        assert!(filled(&screen, 86..=86, 18..=28, FAINT));
    }

    #[test]
    fn a_short_roll_pixel_draws_7_px() {
        let lanes = [LaneView {
            label: "",
            color: DIM,
            selected: false,
            line_above: false,
        }; 2];
        let color = sound_color(SoundNumber(7), 127, true);
        let mut pixels = [[RollPixel::NONE; ROLL_PIXELS]; 2];
        pixels[1][2..=6].fill(RollPixel::new(color, true));
        let screen = drawn(&StepPicture {
            lanes: &lanes,
            columns: ROLL_COLUMNS,
            notes: GridNotes::Pixels(&pixels),
            ..one_lane()
        });
        let left = grid_left(ROLL_COLUMNS) as usize;

        // Row 1 lies on rows 31 to 43, and the pixels' rows 3 to 9 are 34 to 40.
        assert!(filled(&screen, left + 2..=left + 6, 34..=40, color));
        assert_eq!(ink(&screen, color), 5 * 7);
    }

    #[test]
    fn a_roll_pixel_holds_its_colour_and_its_mark() {
        let color = sound_color(SoundNumber(12), 127, true);

        for short in [false, true] {
            let pixel = RollPixel::new(color, short);

            assert_eq!((pixel.color(), pixel.short()), (color, short));
        }
        assert_eq!(RollPixel::NONE.color(), BACKGROUND);
        assert!(!RollPixel::NONE.short());
    }

    #[test]
    fn a_tail_stops_at_the_last_cell() {
        // 57 columns, the last one 56: its block ends at x 476 and has no tail, and the tail of
        // column 55 ends there too.
        let second_last = marked(55, note(100, 1, 30_480));
        let last = marked(56, note(100, 1, 30_480));

        assert_eq!(
            span(&second_last, 0..=479, 22..=22, NOTE_LOUD),
            Some((464, 476))
        );
        assert_eq!(
            span(&second_last, 0..=479, 18..=18, NOTE_LOUD),
            Some((464, 468))
        );
        assert_eq!(span(&last, 0..=479, 22..=22, NOTE_LOUD), Some((472, 476)));
        assert_eq!(ink(&last, NOTE_LOUD), 5 * 11);

        // Where the pattern ends before the columns do, the last cell of its 16 is the end.
        let mut marks = NO_MARKS;
        marks[0][14] = Some(note(100, 1, 30_480));
        let short = drawn(&StepPicture {
            notes: GridNotes::Marks(&marks[..1], &[None]),
            ..one_lane()
        });
        assert_eq!(span(&short, 0..=479, 22..=22, NOTE_LOUD), Some((136, 148)));
    }

    #[test]
    fn a_block_that_would_cross_the_grids_closing_line_ends_on_it() {
        // A note from tick 479 starts at + 10 of its cell, past the last cell's closing line at + 8.
        let late = Mark {
            start: 479,
            end: 479 + 480,
            ..note(100, 1, 0)
        };

        // The last of 57 columns of a pattern that goes on: its line at x 478 and the block, still
        // 5 px wide, x 474 to 478.
        let cut = marked(56, late);
        assert_eq!(span(&cut, 0..=479, 18..=18, NOTE_LOUD), Some((474, 478)));
        assert_eq!(ink(&cut, NOTE_LOUD), 5 * 11);
        // The last of a pattern of 16 cells, its line at x 150.
        let mut marks = NO_MARKS;
        marks[0][15] = Some(late);
        let ended = drawn(&StepPicture {
            notes: GridNotes::Marks(&marks[..1], &[None]),
            ..one_lane()
        });
        assert_eq!(span(&ended, 0..=479, 18..=18, NOTE_LOUD), Some((146, 150)));
        assert_eq!(ink(&ended, NOTE_LOUD), 5 * 11);
        // One column before the last it has room: from + 10, x 472 to 476.
        let inside = marked(55, late);
        assert_eq!(span(&inside, 0..=479, 18..=18, NOTE_LOUD), Some((472, 476)));
    }

    #[test]
    fn a_tail_from_the_left_stops_2_px_before_the_grids_closing_line() {
        // Notes from before the view that end far past the grid, from cell 16.
        let from_left = [Some(note(100, 1, 30_480))];
        let from_cell_16 = |cells| {
            drawn(&StepPicture {
                first_cell: 16,
                cells,
                notes: GridNotes::Marks(&NO_MARKS[..1], &from_left),
                ..one_lane()
            })
        };

        // 2 bars end the grid at cell 32's line, x 150: the tail alone, on the lane's middle rows
        // from the left line at x 22 to x 148.
        let ended = from_cell_16(32);
        assert!(filled(&ended, 22..=148, 22..=23, NOTE_LOUD));
        assert_eq!(ink(&ended, NOTE_LOUD), 127 * 2);
        // A pattern that goes on past the 57 columns: to x 476, 2 px before the line at x 478.
        let cut = from_cell_16(128);
        assert!(filled(&cut, 22..=476, 22..=23, NOTE_LOUD));
        assert_eq!(ink(&cut, NOTE_LOUD), 455 * 2);
    }

    #[test]
    fn dark_cells_the_shown_page_and_the_lines() {
        // 3/4 takes 12 of a page's 16 cells: 2 bars end at cell 32, x 278.
        let screen = drawn(&StepPicture {
            cells: 32,
            signature: Signature { beats: 3, unit: 4 },
            shown_page: 1,
            ..one_lane()
        });
        let rows = 17..=29;

        // The cells of the page the step buttons show are tinted, the dark ones faint.
        assert!(filled(&screen, 118..=149, rows.clone(), FAINT));
        assert!(filled(&screen, 151..=181, rows.clone(), SHOWN_BAR));
        assert!(filled(&screen, 183..=213, rows.clone(), SHOWN_BAR));
        assert!(filled(&screen, 215..=245, rows.clone(), SHOWN_BAR));
        assert!(filled(&screen, 246..=277, rows.clone(), FAINT));
        assert!(filled(&screen, 23..=53, rows.clone(), BACKGROUND));
        // Bar lines in the line grey, the last one closing the grid; beats faint.
        for x in [22, 150, 278] {
            assert!(filled(&screen, x..=x, rows.clone(), LINE), "x {x}");
        }
        for x in [54, 86, 182, 214] {
            assert!(filled(&screen, x..=x, rows.clone(), FAINT), "x {x}");
        }
        // A dark cell has no line of its own, and nothing is drawn past the pattern's end.
        assert_eq!(span(&screen, 119..=149, rows.clone(), LINE), None);
        assert_eq!(span(&screen, 247..=277, rows.clone(), LINE), None);
        assert!(filled(&screen, 279..=479, rows.clone(), BACKGROUND));
        // Only the lanes' height: 1 lane is 13 rows.
        assert!(filled(&screen, 0..=479, 30..=252, BACKGROUND));
        assert!(filled(&screen, 0..=479, 15..=16, BACKGROUND));
    }

    #[test]
    fn beats_follow_the_unit_and_a_pages_start_has_a_line() {
        let rows = 17..=29;
        // 7/8: a beat is 2 cells, 14 are used and the bar line comes at cell 16.
        let sevenths = drawn(&StepPicture {
            cells: 32,
            signature: Signature { beats: 7, unit: 8 },
            ..one_lane()
        });

        for x in [38, 54, 70, 86, 102, 118] {
            assert_eq!(sevenths.pixel(x, 20), FAINT, "x {x}");
        }
        assert_eq!(sevenths.pixel(22, 20), LINE);
        assert_eq!(sevenths.pixel(150, 20), LINE);
        // 5/4: the second page of the bar starts at cell 16 with a faint line on the plain
        // background, and cell 20 is dark.
        let fifths = drawn(&StepPicture {
            cells: 32,
            signature: Signature { beats: 5, unit: 4 },
            ..one_lane()
        });

        assert_eq!(fifths.pixel(150, 20), FAINT);
        assert!(filled(&fifths, 151..=157, rows.clone(), BACKGROUND));
        assert!(filled(&fifths, 182..=277, rows.clone(), FAINT));
        assert_eq!(fifths.pixel(278, 20), LINE);
    }

    #[test]
    fn a_view_shows_the_cells_from_its_first_and_ends_where_the_pattern_does() {
        // 4 bars of 4/4 from cell 52: 12 cells show and their edge closes the grid at x 118.
        let screen = drawn(&StepPicture {
            first_cell: 52,
            cells: 64,
            shown_page: 3,
            ..one_lane()
        });
        let rows = 17..=29;

        assert!(filled(&screen, 23..=53, rows.clone(), SHOWN_BAR));
        for x in [22, 54, 86] {
            assert!(filled(&screen, x..=x, rows.clone(), FAINT), "x {x}");
        }
        assert!(filled(&screen, 118..=118, rows.clone(), LINE));
        assert!(filled(&screen, 119..=479, rows, BACKGROUND));
    }

    #[test]
    fn labels_the_selected_block_and_the_extra_lanes_line() {
        let mut lanes = [LaneView {
            label: "",
            color: DIM,
            selected: false,
            line_above: false,
        }; 14];
        let others = [
            (1, "Kick", TEXT),
            (2, "3", DIM),
            (12, "Syn 1", TEXT),
            (13, "Missing", RECORD),
        ];
        for (lane, label, color) in others {
            lanes[lane].label = label;
            lanes[lane].color = color;
        }
        lanes[0] = LaneView {
            label: "Hat",
            color: TEXT,
            selected: true,
            line_above: false,
        };
        lanes[12].line_above = true;
        let screen = drawn(&StepPicture {
            lanes: &lanes,
            notes: GridNotes::Marks(&NO_MARKS[..14], &[None; 14]),
            ..one_lane()
        });

        // The selected label: the accent block from x 1, 3 px, the text's 17 and 3 px wide and
        // 13 high, with the text from x 4 in the background colour.
        let mut selected = Screen::new();
        selected.fill_rect(rect(1, 17, 23, 13), ACCENT);
        text::draw(&mut selected, 4, 17, "Hat", BACKGROUND);
        assert_eq!(
            picture(&screen, 0..=24, 16..=30, ACCENT),
            picture(&selected, 0..=24, 16..=30, ACCENT)
        );
        // The other labels in their colours from x 4 on their rows 14 px apart.
        for (lane, label, color) in others {
            let top = 17 + 14 * lane;
            let mut expected = Screen::new();
            text::draw(&mut expected, 4, top as i32, label, color);
            assert_eq!(
                picture(&screen, 1..=70, top..=top + 12, color),
                picture(&expected, 1..=70, top..=top + 12, color),
                "{label}"
            );
        }
        // Separators from x 1 to the grid's end: faint between lanes, the line grey above the
        // first extra lane, none above the first lane.
        assert!(filled(&screen, 1..=478, 30..=30, FAINT));
        assert!(filled(&screen, 1..=478, 170..=170, FAINT));
        assert!(filled(&screen, 1..=478, 184..=184, LINE));
        assert!(filled(&screen, 0..=479, 16..=16, BACKGROUND));
        assert_eq!(screen.pixel(0, 170), BACKGROUND);
        assert_eq!(screen.pixel(479, 184), BACKGROUND);
    }

    #[test]
    fn a_row_marked_line_above_has_the_line_grey_above_it() {
        let mut lanes = [LaneView {
            label: "",
            color: DIM,
            selected: false,
            line_above: false,
        }; 12];
        for row in [0, 5, 9] {
            lanes[row].line_above = true;
        }
        let screen = drawn(&StepPicture {
            lanes: &lanes,
            notes: GridNotes::Marks(&NO_MARKS[..12], &[None; 12]),
            ..one_lane()
        });

        // A row's separator lies 1 px above its top, from x 1 to the grid's end; the first row has
        // none.
        assert!(filled(&screen, 0..=479, 16..=16, BACKGROUND));
        for row in 1..12 {
            let y = 16 + 14 * row;
            let line = if row == 5 || row == 9 { LINE } else { FAINT };
            assert!(filled(&screen, 1..=478, y..=y, line), "row {row}");
        }
    }

    #[test]
    fn pixels_fill_their_rows_inner_eleven_lines() {
        let lanes = [LaneView {
            label: "",
            color: DIM,
            selected: false,
            line_above: false,
        }; 2];
        let color = sound_color(SoundNumber(7), 127, true);
        let mut pixels = [[RollPixel::NONE; ROLL_PIXELS]; 2];
        pixels[1][2..=6].fill(RollPixel::new(color, false));
        let screen = drawn(&StepPicture {
            lanes: &lanes,
            columns: ROLL_COLUMNS,
            notes: GridNotes::Pixels(&pixels),
            ..one_lane()
        });
        let left = grid_left(ROLL_COLUMNS) as usize;

        // Row 1 lies on rows 31 to 43, and its pixels fill 32 to 42.
        assert!(filled(&screen, left + 2..=left + 6, 32..=42, color));
        assert_eq!(ink(&screen, color), 5 * 11);
        assert_eq!(span(&screen, 0..=479, 31..=31, color), None);
        assert_eq!(span(&screen, 0..=479, 43..=43, color), None);
        // The background pixels leave the grid under them: its left line, a bar line.
        assert!(filled(&screen, left..=left, 31..=43, LINE));
    }

    #[test]
    fn the_cursor_outline_and_the_music_line() {
        let lanes = [LaneView {
            label: "1",
            color: DIM,
            selected: false,
            line_above: false,
        }; 3];
        let with = |cursor: Option<(i32, i32)>, music| {
            drawn(&StepPicture {
                lanes: &lanes,
                notes: GridNotes::Marks(&NO_MARKS[..3], &[None; 3]),
                cursor: cursor.map(|(lane, column)| Outline {
                    lanes: (lane, lane),
                    columns: (column, column),
                }),
                music,
                ..one_lane()
            })
        };

        // Lane 1, column 2: the accent outline 9 by 15 from the cell's left line, 1 px above the
        // lane's top.
        let cursor = with(Some((1, 2)), None);
        assert!(outlined(&cursor, 38, 30, 9, 15, ACCENT));
        assert_eq!(ink(&cursor, ACCENT), 2 * (9 + 15) - 4);

        // The music: 1 px of text colour over the lanes' height, 3 lanes of 13 rows and 2 gaps.
        let music = with(None, Some(41));
        assert!(filled(&music, 41..=41, 17..=57, TEXT));
        assert_eq!(ink(&music, TEXT), 41);

        // It is drawn over the cursor.
        let both = with(Some((1, 2)), Some(41));
        assert_eq!(both.pixel(41, 30), TEXT);
        assert_eq!(both.pixel(40, 30), ACCENT);
        assert_eq!(ink(&both, ACCENT), 2 * (9 + 15) - 4 - 2);

        let neither = with(None, None);
        assert_eq!(ink(&neither, ACCENT) + ink(&neither, TEXT), 0);
    }

    #[test]
    fn an_outline_goes_around_the_shown_cells_and_leaves_open_sides_out() {
        let lanes = [LaneView {
            label: "1",
            color: DIM,
            selected: false,
            line_above: false,
        }; 16];
        let with = |shown: usize, cursor| {
            drawn(&StepPicture {
                lanes: &lanes[..shown],
                notes: GridNotes::Marks(&NO_MARKS[..shown], &[None; 16][..shown]),
                cursor,
                ..one_lane()
            })
        };
        let around = |lanes, columns| Some(Outline { lanes, columns });

        // Lanes 1 and 2, columns 2 to 5: from column 2's left line to column 6's and from 1 px above
        // lane 1 to 1 px below lane 2.
        let cells = with(3, around((1, 2), (2, 5)));
        assert!(outlined(&cells, 38, 30, 33, 29, ACCENT));
        assert_eq!(ink(&cells, ACCENT), 2 * (33 + 29) - 4);

        // Cells from left of the view: no left side, so the grid's left line at x 22 shows.
        let from_left = with(3, around((1, 1), (-3, 2)));
        assert!(filled(&from_left, 22..=46, 30..=30, ACCENT));
        assert!(filled(&from_left, 22..=46, 44..=44, ACCENT));
        assert!(filled(&from_left, 46..=46, 30..=44, ACCENT));
        assert_eq!(span(&from_left, 0..=479, 31..=43, ACCENT), Some((46, 46)));
        assert_eq!(ink(&from_left, ACCENT), 2 * 25 + 13);

        // Lanes going on past the 16 shown: no bottom side.
        let below = with(16, around((0, 20), (2, 2)));
        assert!(filled(&below, 38..=46, 16..=16, ACCENT));
        assert!(filled(&below, 38..=38, 16..=240, ACCENT));
        assert!(filled(&below, 46..=46, 16..=240, ACCENT));
        assert_eq!(ink(&below, ACCENT), 9 + 2 * 224);

        // Cells wholly left of the view: nothing.
        assert_eq!(ink(&with(3, around((1, 1), (-5, -1))), ACCENT), 0);

        // One cell: the cursor as it always was.
        let mut cursor = with(3, None);
        draw_cursor(&mut cursor, 39, 31, CELL - 1, ROW_HEIGHT);
        assert_eq!(with(3, around((1, 1), (2, 2))).pixels(), cursor.pixels());
    }
}
