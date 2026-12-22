use super::bars::Change;
use super::context_menu::ContextMenu;
use super::pages::{MENU, PageDef};
use super::roll::HIGHEST;
use super::samples::Row;
use super::step_view::{StepView, cells};
use crate::format::{Reader, Writer, put_file, read_chunks};
use crate::input::{Button, STEPS};
use crate::keys::Chord;
use crate::library::{Entry, FileId, FolderId, Library};
use crate::project::Project;
use crate::project::pool::SoundNumber;
use crate::project::track::{MAX_OCTAVE, PadMode};
use crate::storage::Path;
use crate::ui::layout::{CONTEXT_MENU_VISIBLE, LIST_VISIBLE, PAGE_VISIBLE, SAMPLES_VISIBLE};
use crate::ui::tiles::{Tile, TileState};

/// The screens of the device that exist so far. A new project opens on STEP.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Step,
    Roll,
    Sound,
    Fx,
    Mix,
    Pool,
    Project,
    Settings,
    Pattern,
    Samples,
}

/// How many screens there are.
const SCREENS: usize = Screen::Samples as usize + 1;
/// The most pages a screen can have: one per step.
const PAGES: usize = STEPS as usize;
/// The view file's pad byte for a sound that POOL selected and that sits on none of the track's
/// pads.
const NO_PAD: u8 = 255;

impl Screen {
    /// Every screen, in the order of their steps under MENU.
    pub const ALL: [Self; SCREENS] = [
        Self::Step,
        Self::Roll,
        Self::Sound,
        Self::Fx,
        Self::Mix,
        Self::Pool,
        Self::Project,
        Self::Settings,
        Self::Pattern,
        Self::Samples,
    ];

    /// The name the header starts with.
    pub fn name(self) -> &'static str {
        match self {
            Self::Step => "Step",
            Self::Roll => "Roll",
            Self::Sound => "Sound",
            Self::Fx => "Fx",
            Self::Mix => "Mix",
            Self::Pool => "Pool",
            Self::Project => "Project",
            Self::Settings => "Settings",
            Self::Pattern => "Pattern",
            Self::Samples => "Samples",
        }
    }

    /// The screen whose pages PAGE shows here and whose page the encoders use: SOUND on STEP and
    /// ROLL, which have no pages of their own, and the screen itself elsewhere.
    pub fn paged(self) -> Self {
        match self {
            Self::Step | Self::Roll => Self::Sound,
            screen => screen,
        }
    }
}

/// The cursor of a page or a context menu or the highlight of a picker: the item, line or row it is
/// on and the first one the page's column, the menu or the picker shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub item: usize,
    pub scroll: usize,
}

/// The folder and cursor of SAMPLES or of the sample picker. The cursor stays on its row while rows
/// come or go above it (`Control::keep_samples_cursor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SamplesView {
    /// The folder shown; none at the top level.
    pub folder: Option<FolderId>,
    pub cursor: Cursor,
    /// The row under the cursor; none while the folder has no rows.
    pub on: Option<Row>,
    /// Whether a line is above the rows at every level, as the sample picker's top line is, and
    /// not only inside a folder, as SAMPLES' folder line is.
    pub top_line: bool,
}

impl SamplesView {
    /// The top level with the cursor on its first row, before keeping it there names the row
    /// (`Control::keep_samples_cursor`).
    pub const fn top(top_line: bool) -> Self {
        Self {
            folder: None,
            cursor: Cursor { item: 0, scroll: 0 },
            on: None,
            top_line,
        }
    }

    /// How many rows fit: 15 under the sample picker's top line, and on SAMPLES 15 at the top
    /// level and 14 inside a folder, under its line.
    pub fn fit(&self) -> usize {
        if self.top_line {
            LIST_VISIBLE - 1
        } else {
            SAMPLES_VISIBLE - usize::from(self.folder.is_some())
        }
    }

    /// Puts the cursor on row `item`, which is `on`, and scrolls the rows as far as they must to
    /// keep it on the screen.
    pub fn land(&mut self, item: usize, on: Option<Row>) {
        self.cursor = Cursor {
            item,
            scroll: scrolled(item, self.cursor.scroll, self.fit()),
        };
        self.on = on;
    }
}

/// POOL's cursor: row 0 is Remove unused, row `n` the pool's sound `n - 1` in number order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PoolView {
    pub cursor: Cursor,
    /// The current track and its selected sound when the cursor last landed (S8).
    pub shows: (u8, Option<SoundNumber>),
}

/// A picker: the sound picker of the selected pad, the Engine picker of the selected sound, the
/// sample picker or the Delete picker of a file of SAMPLES or of a sound of POOL; PATTERN's Length
/// or Signature picker or the picker of a pattern on its Patterns page; FX's Type picker of the
/// slot the Chain page is on; or the picker of a project on PROJECT.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picker {
    Sound,
    /// Sample, then Synth.
    Engine,
    Sample(Pick),
    Delete(FileId),
    DeleteSound(SoundNumber),
    /// The lengths of `LENGTHS`.
    Length,
    /// 1/4 to 16/4, then 1/8 to 16/8.
    Signature,
    /// Empty, Delay and Reverb.
    Effect,
    /// Switch, Copy, Paste, Clear and Delete of the pattern in this slot (S8).
    Pattern(u16),
    /// Open, Copy and Delete of the project with this number (S5).
    Project(u32),
}

/// What choosing a file in the sample picker does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    /// Puts a new sample sound of the file on the selected pad (New sample).
    NewSound,
    /// Gives the selected sound the file and keeps its other values (the Sample item).
    Change,
    /// Switches the selected sound to the sample engine with the file (ENGINE).
    Switch,
}

/// A question, which only OK and CANCEL answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// "Delete clap.wav?"
    DeleteFile(FileId),
    /// "Delete Kick?"
    DeleteSound(SoundNumber),
    /// "Delete Project 3?"
    DeleteProject(u32),
    /// "Remove 3 unused sounds?"
    RemoveUnused,
    /// "Delete 24 notes?": the `count` notes that `change` no longer fits (S12). "Can't undo.
    /// Delete 24 notes?" unless its undo is `undoable` (S9).
    DeleteNotes {
        count: u32,
        change: Change,
        undoable: bool,
    },
    /// "Clear Kick on T1?", "Clear Acid E4 on T1?", "Clear Acid A3 chord on T1?" or "Clear T2?":
    /// the `count` notes of a sound, of one pitch or a chord's pitches of it or, with no `notes`, of
    /// every sound on track `track` (S6, S9). "Can't undo. Clear T2?" unless its undo is
    /// `undoable` (S7).
    Clear {
        track: u8,
        notes: Option<(SoundNumber, Option<Chord>)>,
        count: u32,
        undoable: bool,
    },
    /// "Can't undo. Paste on T1?": a paste landing at `at` whose undo of the `count` notes it
    /// replaces is too big to keep (S16).
    Paste { count: u32, at: StepCursor },
    /// "Paste on pattern 3?": `action` on the pattern in `slot`, of `count` notes (S12 to S14).
    /// "Can't undo. Paste on pattern 3?" unless its undo is `undoable`.
    Pattern {
        action: PatternAction,
        slot: u16,
        count: u32,
        undoable: bool,
    },
    /// What the opening found wrong, two problems or more: one line each (`Control::problems`).
    Problems,
}

/// What a pattern's question asks to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternAction {
    Paste,
    Clear,
    Delete,
}

/// STEP and ROLL's shared cursor, from 0: a bar and a place in it (S5).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StepCursor {
    pub bar: u16,
    /// Ticks from the bar's start.
    pub place: u16,
}

/// ROLL's own state: its cursor's pitch, the pitch of the top row it shows and the track and
/// selected sound its row was last put on (S5). Its bar and place are STEP's (`StepCursor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RollView {
    pub pitch: u8,
    pub top: u8,
    /// The current track and its selected sound when ROLL last centred its row on them, or last
    /// found none selected; ROLL centres again once they differ.
    pub shows: (u8, Option<SoundNumber>),
}

/// What the screen shows: the screen, the page each screen shows, the cursor of each page, the
/// folder and cursor of SAMPLES and of the sample picker, POOL's cursor, the Patterns page's,
/// PROJECT's, the step cursor, STEP's view, ROLL's, whether it follows the music, FX Chain's slot,
/// a picker, a question or a context menu while one is open and the cursor of each kind of menu.
/// They are kept while the control part lives and the view file keeps those S15 lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    pub screen: Screen,
    /// The page each screen shows, by screen.
    pages: [usize; SCREENS],
    /// The cursor of each page, by screen and page.
    cursors: [[Cursor; PAGES]; SCREENS],
    pub samples: SamplesView,
    /// The sample picker's folder, kept while it is closed, and its cursor.
    pub sample_picker: SamplesView,
    pub pool: PoolView,
    /// The Patterns page's cursor: row 0 is New, row `n` the pattern at position `n - 1` (S7).
    pub patterns: Cursor,
    /// PROJECT's cursor: row 0 is New, row `n` the project at position `n - 1` of the list (S4).
    pub projects: Cursor,
    pub steps: StepCursor,
    pub step_view: StepView,
    pub roll: RollView,
    /// Whether the step buttons and the header show the bar playing while the music plays (S16).
    /// PLAY and SHIFT + PLAY set it, and an arrow on STEP or ROLL that moves the cursor into
    /// another bar clears it.
    pub following: bool,
    /// FX Chain's chosen slot, 0 to 5: the one the cursor last stood on among the tiles, drawn in
    /// the accent, which Type and Move act on and which stays when the track changes (S15).
    pub fx_slot: u8,
    /// The picker while it is open over the main area of `screen`, with its highlight. The sample
    /// picker's highlight is `sample_picker`'s cursor, and this one stays on its first row.
    pub picker: Option<(Picker, Cursor)>,
    /// The question while it is open over the middle of the main area of `screen`.
    pub question: Option<Question>,
    /// The context menu while it is open over the middle of the main area of `screen`.
    pub context_menu: Option<ContextMenu>,
    /// The cursor of each kind of context menu (`ContextMenu::kind`), kept after a menu closes, so
    /// that the next of its kind opens on the line used last.
    pub menu_cursors: [Cursor; ContextMenu::KINDS],
}

impl View {
    /// STEP, where a new project opens, with every screen on its first page, every cursor on the
    /// first item, SAMPLES and the sample picker at the top level, POOL's cursor on Remove unused
    /// for T1 with no sound selected, the Patterns page's and PROJECT's on New, the step cursor on
    /// bar 1, step 1, STEP's view at its first cell and lane, ROLL's cursor on C4 under its top row
    /// G4 with no sound centred on, not following, FX Chain on slot 1, no picker, question or
    /// context menu open and every menu's cursor on its first line.
    pub const fn new() -> Self {
        Self {
            screen: Screen::Step,
            pages: [0; SCREENS],
            cursors: [[Cursor { item: 0, scroll: 0 }; PAGES]; SCREENS],
            samples: SamplesView::top(false),
            sample_picker: SamplesView::top(true),
            pool: PoolView {
                cursor: Cursor { item: 0, scroll: 0 },
                shows: (0, None),
            },
            patterns: Cursor { item: 0, scroll: 0 },
            projects: Cursor { item: 0, scroll: 0 },
            steps: StepCursor { bar: 0, place: 0 },
            step_view: StepView {
                first_tick: 0,
                first_lane: 0,
            },
            roll: RollView {
                pitch: 60,
                top: 67,
                shows: (0, None),
            },
            following: false,
            fx_slot: 0,
            picker: None,
            question: None,
            context_menu: None,
            menu_cursors: [Cursor { item: 0, scroll: 0 }; ContextMenu::KINDS],
        }
    }

    /// The folder and cursor that the arrows, OK and CANCEL move: the sample picker's while it is
    /// open, else SAMPLES'.
    pub fn list(&mut self) -> &mut SamplesView {
        match self.picker {
            Some((Picker::Sample(_), _)) => &mut self.sample_picker,
            _ => &mut self.samples,
        }
    }

    /// The page `screen` remembers, counted from 0. It is not shown while the screen has fewer
    /// pages (`Control::shown_page`).
    pub fn page(&self, screen: Screen) -> usize {
        self.pages[screen as usize]
    }

    /// Makes `screen` show page `page`, with its cursor where it was left.
    pub fn show_page(&mut self, screen: Screen, page: usize) {
        self.pages[screen as usize] = page;
    }

    /// The cursor of page `page` of `screen`.
    pub fn cursor(&self, screen: Screen, page: usize) -> Cursor {
        self.cursors[screen as usize][page]
    }

    /// Puts the cursor of page `page` of `screen` on item `item`, and scrolls the page's column as
    /// far as it must to keep the item on the screen.
    pub fn move_cursor(&mut self, screen: Screen, page: usize, item: usize) {
        let cursor = &mut self.cursors[screen as usize][page];
        *cursor = Cursor {
            item,
            scroll: scrolled(item, cursor.scroll, PAGE_VISIBLE),
        };
    }

    /// Keeps the cursor of page `page` of `screen` on one of the page's `items` items: when it is
    /// past the last one, as when the item under it vanished, it moves up to the last one and
    /// stays there.
    pub fn keep_cursor(&mut self, screen: Screen, page: usize, items: usize) {
        let cursor = &mut self.cursors[screen as usize][page];
        if cursor.item >= items {
            let item = items.saturating_sub(1);
            *cursor = Cursor {
                item,
                scroll: scrolled(item, cursor.scroll, PAGE_VISIBLE),
            };
        }
    }

    /// Highlights row `row` of `picker`, opening it when it is closed, and scrolls it as far as it
    /// must to keep the row on the screen.
    pub fn highlight(&mut self, picker: Picker, row: usize) {
        let scroll = self.picker.map_or(0, |(_, highlight)| highlight.scroll);
        self.picker = Some((
            picker,
            Cursor {
                item: row,
                scroll: scrolled(row, scroll, LIST_VISIBLE),
            },
        ));
    }

    /// The cursor of the context menu while one is open.
    pub fn menu_cursor(&self) -> Option<Cursor> {
        self.context_menu.map(|menu| self.menu_cursors[menu.kind()])
    }

    /// Puts the open context menu's cursor on line `line`, and scrolls the menu as far as it must
    /// to keep the line on the screen.
    pub fn move_in_menu(&mut self, line: usize) {
        if let Some(menu) = self.context_menu {
            let cursor = &mut self.menu_cursors[menu.kind()];
            *cursor = Cursor {
                item: line,
                scroll: scrolled(line, cursor.scroll, CONTEXT_MENU_VISIBLE),
            };
        }
    }

    /// Writes the view file, which keeps the parts of the view and of `project` that S15 lists.
    /// Gives the bytes.
    pub fn write_to(&self, project: &Project, library: &Library, out: &mut [u8]) -> usize {
        let folder = self.sample_picker.folder.map_or(Path::new(), |folder| {
            library.storage_path(Entry::Folder(folder))
        });
        put_file(
            out,
            *b"VIEW",
            // The pattern, track and screen; the pages; the step cursor; STEP's view; ROLL's rows;
            // 7 bytes of each track; the folder's length and text.
            4 + SCREENS + 4 + 6 + 2 + 4 * 7 + 1 + folder.as_str().len(),
            |content| {
                let mut fields = Writer(content);
                fields.put(
                    &project.patterns[usize::from(project.pattern)]
                        .number
                        .to_le_bytes(),
                );
                fields.put(&[project.track]);
                fields.put(&[Screen::ALL
                    .iter()
                    .position(|&screen| screen == self.screen)
                    .expect("every screen is in `ALL`") as u8]);
                for screen in Screen::ALL {
                    fields.put(&[self.page(screen) as u8]);
                }
                fields.put(&self.steps.bar.to_le_bytes());
                fields.put(&self.steps.place.to_le_bytes());
                fields.put(&self.step_view.first_tick.to_le_bytes());
                fields.put(&(self.step_view.first_lane as u16).to_le_bytes());
                fields.put(&[self.roll.pitch, self.roll.top]);
                for track in &project.tracks {
                    fields.put(&[track.selected_pad.unwrap_or(NO_PAD)]);
                    fields.put(
                        &track
                            .selected_sound
                            .map_or(0, |sound| sound.0)
                            .to_le_bytes(),
                    );
                    fields.put(&[u8::from(track.mode == PadMode::Keys), track.octave]);
                }
                fields.text(folder.as_str());
            },
        )
    }

    /// Reads what it can of the view file into `self` and `project`, each value falling back to
    /// what a new view or a new track holds when it is out of range or gone (S15). A view file
    /// that is damaged or old leaves both as they are.
    pub fn read_from(&mut self, file: &[u8], project: &mut Project, library: &Library) {
        let _ = read_chunks(file, |tag, content| {
            if &tag == b"VIEW" {
                let mut fields = Reader(content);
                let number = fields.u16()?;
                if let Some(slot) = project
                    .list
                    .slots()
                    .find(|&slot| project.patterns[usize::from(slot)].number == number)
                {
                    project.pattern = slot;
                }
                let track = fields.u8()?;
                if usize::from(track) < project.tracks.len() {
                    project.track = track;
                }
                if let Some(&screen) = Screen::ALL.get(usize::from(fields.u8()?)) {
                    self.screen = screen;
                }
                for screen in Screen::ALL {
                    let page = usize::from(fields.u8()?);
                    if page < PAGES {
                        self.show_page(screen, page);
                    }
                }
                let pattern = project.patterns[usize::from(project.pattern)];
                let (bar, place) = (fields.u16()?, fields.u16()?);
                if bar < pattern.bars && u32::from(place) < project.signature.bar_ticks() {
                    self.steps = StepCursor { bar, place };
                }
                let (first_tick, first_lane) = (fields.u32()?, fields.u16()?);
                if first_tick < cells(pattern.bars, project.signature, 1) {
                    self.step_view.first_tick = first_tick;
                }
                self.step_view.first_lane = usize::from(first_lane);
                let (pitch, top) = (fields.u8()?, fields.u8()?);
                let rows_kept = pitch <= HIGHEST && top <= HIGHEST;
                if rows_kept {
                    self.roll.pitch = pitch;
                    self.roll.top = top;
                }
                for track in &mut project.tracks {
                    let (pad, sound) = (fields.u8()?, SoundNumber(fields.u32()?));
                    if pad < 12 {
                        track.select(pad);
                    } else if pad == NO_PAD && project.pool.get(sound).is_some() {
                        track.select_sound(sound);
                    }
                    match fields.u8()? {
                        0 => track.mode = PadMode::Pads,
                        1 => track.mode = PadMode::Keys,
                        _ => {}
                    }
                    let octave = fields.u8()?;
                    if octave <= MAX_OCTAVE {
                        track.octave = octave;
                    }
                }
                // `keep_roll_view` centres the rows again once these differ from `shows`.
                if rows_kept {
                    self.roll.shows = (
                        project.track,
                        project.tracks[usize::from(project.track)].selected_sound,
                    );
                }
                if let Some(folder) = library.find_folder(fields.text()?) {
                    self.sample_picker.folder = Some(folder);
                }
            }
            Ok(())
        });
    }
}

impl Default for View {
    fn default() -> Self {
        Self::new()
    }
}

/// The first item a column shows once its cursor is on item `cursor`, when it showed item `scroll`
/// first before and `visible` items fit. The column moves only as far as it must: one item when
/// the cursor passes the last item fully shown, and up to the cursor when the cursor goes above
/// the first. Pages, context menus and pickers scroll this way.
pub fn scrolled(cursor: usize, scroll: usize, visible: usize) -> usize {
    scroll.clamp((cursor + 1).saturating_sub(visible), cursor)
}

/// The row an arrow, - or + moves a list's highlight to from row `row`, when `last` is its last row
/// and `visible` rows fit: up, down, - and + move one row and left and right `visible` rows,
/// stopping at the ends. Pickers, SAMPLES and POOL move this way.
pub fn moved(button: Button, row: usize, last: usize, visible: usize) -> usize {
    match button {
        Button::Up | Button::Minus => row.saturating_sub(1),
        Button::Down | Button::Plus => (row + 1).min(last),
        Button::Left => row.saturating_sub(visible),
        Button::Right => (row + visible).min(last),
        _ => unreachable!("only the arrows, - and + move a list"),
    }
}

/// The tiles MENU shows: each screen that exists on the tile of its step, `current` as the
/// current one.
pub fn menu_tiles(current: Screen) -> [Tile<'static>; 16] {
    MENU.map(|screen| tile(screen.map(Screen::name), screen == Some(current)))
}

/// The tiles PAGE shows for a screen's `pages`: each page on the tile of its step, page `current`
/// as the current one. The steps without a page have empty tiles, all 16 of them when there are no
/// pages.
pub fn page_tiles(pages: &[PageDef], current: usize) -> [Tile<'static>; 16] {
    core::array::from_fn(|step| tile(pages.get(step).map(|page| page.name), step == current))
}

/// The tile of the screen or page with this name, which is the current one or not; an empty tile
/// without one.
fn tile(name: Option<&'static str>, current: bool) -> Tile<'static> {
    Tile {
        name,
        state: match (name, current) {
            (None, _) => TileState::Empty,
            (Some(_), true) => TileState::Current,
            (Some(_), false) => TileState::Exists,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::{HEADER, put_chunk, take_chunk};
    use std::boxed::Box;
    use std::vec::Vec;

    const EMPTY: Tile = Tile {
        name: None,
        state: TileState::Empty,
    };

    #[test]
    fn no_pages_give_16_empty_tiles() {
        assert_eq!(page_tiles(&[], 0), [EMPTY; 16]);
    }

    #[test]
    fn each_page_has_its_tile_and_the_current_one_is_marked() {
        let page = |name| PageDef {
            name,
            items: &[],
            picture: None,
        };
        let tiles = page_tiles(&[page("Pad"), page("Sample"), page("Filter")], 1);

        assert_eq!(
            tiles[..3],
            [
                Tile {
                    name: Some("Pad"),
                    state: TileState::Exists
                },
                Tile {
                    name: Some("Sample"),
                    state: TileState::Current
                },
                Tile {
                    name: Some("Filter"),
                    state: TileState::Exists
                },
            ]
        );
        assert_eq!(tiles[3..], [EMPTY; 13]);
    }

    #[test]
    fn the_menu_tiles_show_step_roll_sound_fx_mix_pool_project_settings_pattern_and_samples() {
        let tiles = menu_tiles(Screen::Settings);

        assert_eq!(
            tiles[0],
            Tile {
                name: Some("Step"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[1],
            Tile {
                name: Some("Roll"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[2],
            Tile {
                name: Some("Sound"),
                state: TileState::Exists
            }
        );
        // Step 4 is FX's.
        assert_eq!(
            tiles[3],
            Tile {
                name: Some("Fx"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[4],
            Tile {
                name: Some("Mix"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[5],
            Tile {
                name: Some("Pool"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[6],
            Tile {
                name: Some("Project"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[7],
            Tile {
                name: Some("Settings"),
                state: TileState::Current
            }
        );
        assert_eq!(
            tiles[8],
            Tile {
                name: Some("Pattern"),
                state: TileState::Exists
            }
        );
        assert_eq!(
            tiles[9],
            Tile {
                name: Some("Samples"),
                state: TileState::Exists
            }
        );
        assert_eq!(tiles.iter().filter(|&&tile| tile == EMPTY).count(), 6);
        assert_eq!(menu_tiles(Screen::Roll)[1].state, TileState::Current);
        assert_eq!(menu_tiles(Screen::Fx)[3].state, TileState::Current);
        assert_eq!(menu_tiles(Screen::Mix)[4].state, TileState::Current);
        assert_eq!(menu_tiles(Screen::Step)[0].state, TileState::Current);
        assert_eq!(menu_tiles(Screen::Pool)[5].state, TileState::Current);
    }

    #[test]
    fn scrolling_keeps_the_cursor_on_screen_one_item_at_a_time() {
        assert_eq!(scrolled(12, 0, 13), 0);
        assert_eq!(scrolled(13, 0, 13), 1);
        assert_eq!(scrolled(0, 5, 13), 0);

        // Down a page of 20 items and back up.
        let mut scroll = 0;
        for cursor in 0..20 {
            scroll = scrolled(cursor, scroll, 13);
            assert_eq!(scroll, cursor.saturating_sub(12), "down to {cursor}");
        }
        for cursor in (0..20).rev() {
            scroll = scrolled(cursor, scroll, 13);
            assert_eq!(scroll, cursor.min(7), "up to {cursor}");
        }
    }

    #[test]
    fn each_page_remembers_its_cursor() {
        let mut view = View::new();
        let top = Cursor { item: 0, scroll: 0 };

        view.move_cursor(Screen::Settings, 0, 14);
        assert_eq!(
            view.cursor(Screen::Settings, 0),
            Cursor {
                item: 14,
                scroll: 2
            }
        );
        view.show_page(Screen::Settings, 1);
        assert_eq!(view.page(Screen::Settings), 1);
        assert_eq!(view.cursor(Screen::Settings, 1), top);
        view.move_cursor(Screen::Settings, 1, 3);
        view.show_page(Screen::Settings, 0);

        assert_eq!(
            view.cursor(Screen::Settings, 0),
            Cursor {
                item: 14,
                scroll: 2
            }
        );
        assert_eq!(view.page(Screen::Sound), 0);
        assert_eq!(view.cursor(Screen::Sound, 0), top);
    }

    #[test]
    fn a_context_menu_scrolls_once_its_cursor_passes_the_12_lines_it_shows() {
        let mut view = View::new();
        view.context_menu = Some(ContextMenu::Cell {
            from: view.steps,
            nudge: 0,
        });

        view.move_in_menu(11);
        assert_eq!(
            view.menu_cursor(),
            Some(Cursor {
                item: 11,
                scroll: 0
            })
        );
        view.move_in_menu(12);
        assert_eq!(
            view.menu_cursor(),
            Some(Cursor {
                item: 12,
                scroll: 1
            })
        );
    }

    /// A new project to copy into a `Box`: a debug build of a call of `Project::new` needs more
    /// stack than the test thread leaves room for.
    #[expect(
        clippy::large_const_arrays,
        reason = "a constant is copied straight to the heap, a call is built on the stack first"
    )]
    const NEW: Project = Project::new();
    /// The same for a library.
    #[expect(
        clippy::large_const_arrays,
        reason = "a constant is copied straight to the heap, a call is built on the stack first"
    )]
    const NEW_LIBRARY: Library = Library::new();

    static NO_FILES: Library = Library::new();

    /// Three synths on pads 1 to 3 of T1, and pattern 5 four bars long.
    fn project() -> Box<Project> {
        let mut project = Box::new(NEW);
        for pad in 0..3 {
            let sound = project.pool.new_synth().unwrap();
            project.put(pad, Some(sound));
        }
        project.patterns[4].bars = 4;
        project
    }

    fn library_with_drums() -> Box<Library> {
        let mut library = Box::new(NEW_LIBRARY);
        library.add(FileId(0), "drums/kick.wav").unwrap();
        library
    }

    /// The view file of `view` and `project`, read into a new view and the same project as it
    /// was before the selections.
    fn round_trip(view: &View, project: &Project, library: &Library) -> (View, Box<Project>) {
        let mut out = [0; 256];
        let size = view.write_to(project, library, &mut out);
        let (mut read, mut fresh) = (View::new(), self::project());
        read.read_from(&out[..size], &mut fresh, library);
        (read, fresh)
    }

    #[test]
    fn the_view_comes_back() {
        let library = library_with_drums();
        let mut project = project();
        project.pattern = 4;
        project.track = 2;
        project.tracks[0].select(5);
        project.tracks[0].mode = PadMode::Keys;
        project.tracks[0].octave = 3;
        project.tracks[3].select(11);
        project.tracks[2].select_sound(SoundNumber(3));
        project.tracks[3].octave = 8;
        let mut view = View::new();
        view.screen = Screen::Roll;
        view.show_page(Screen::Sound, 2);
        view.show_page(Screen::Settings, 1);
        view.show_page(Screen::Samples, 4);
        view.steps = StepCursor {
            bar: 3,
            place: 9 * 480,
        };
        view.step_view = StepView {
            first_tick: 32 * 480,
            first_lane: 3,
        };
        view.roll.pitch = 50;
        view.roll.top = 61;
        // What ROLL last centred on, so that it does not centre again and move the rows.
        view.roll.shows = (2, Some(SoundNumber(3)));
        view.sample_picker.folder = library.find_folder("samples/drums/");
        assert!(view.sample_picker.folder.is_some());

        let (read, fresh) = round_trip(&view, &project, &library);

        assert_eq!(read, view);
        assert_eq!(read.roll.shows, (2, Some(SoundNumber(3))));
        assert_eq!(*fresh, *project);
    }

    #[test]
    fn the_view_file_keeps_the_cursors_ticks() {
        let mut project = project();
        project.pattern = 4;
        let mut view = View::new();
        view.steps = StepCursor {
            bar: 3,
            place: 4_440,
        };
        view.step_view = StepView {
            first_tick: 15_360,
            first_lane: 3,
        };

        let (read, _) = round_trip(&view, &project, &NO_FILES);

        assert_eq!(read.steps, view.steps);
        assert_eq!(read.step_view, view.step_view);
    }

    #[test]
    fn the_view_file_keeps_project_as_the_screen() {
        let mut view = View::new();
        view.screen = Screen::Project;

        let (read, _) = round_trip(&view, &project(), &NO_FILES);

        assert_eq!(read.screen, Screen::Project);
    }

    #[test]
    fn a_pool_picked_sound_on_no_pad_comes_back_as_that_sound() {
        let mut project = project();
        project.tracks[2].select_sound(SoundNumber(3));
        assert_eq!(project.tracks[2].selected_pad, None);

        let (_, fresh) = round_trip(&View::new(), &project, &NO_FILES);

        assert_eq!(fresh.tracks[2].selected_pad, None);
        assert_eq!(fresh.tracks[2].selected_sound, Some(SoundNumber(3)));
        assert_eq!(*fresh, *project);
    }

    #[test]
    fn an_empty_selected_pad_comes_back_selected() {
        let mut project = project();
        project.tracks[1].select(7);

        let (_, fresh) = round_trip(&View::new(), &project, &NO_FILES);

        assert_eq!(fresh.tracks[1].selected_pad, Some(7));
        assert_eq!(fresh.tracks[1].selected_sound, None);
        assert_eq!(*fresh, *project);
    }

    #[test]
    fn values_out_of_range_or_gone_fall_back() {
        let library = library_with_drums();
        let mut view = View::new();
        view.sample_picker.folder = library.find_folder("samples/drums/");
        let mut out = [0; 256];
        let size = view.write_to(&project(), &library, &mut out);
        let (_, content, _) = take_chunk(&out[HEADER..size]).unwrap().unwrap();
        let mut content = content.to_vec();
        // Where the fields start in the content.
        let patches: [(usize, &[u8]); 12] = [
            (0, &9_999u16.to_le_bytes()[..]), // a pattern not listed
            (2, &[7]),                        // a track that does not exist
            (3, &[200]),                      // screen 200
            (4, &[99]),                       // a page of no screen
            (14, &[99, 0, 0xff, 0xff]),       // a bar and a place past the pattern
            (18, &u32::MAX.to_le_bytes()),    // a first tick past the pattern
            (24, &[200, 200]),                // ROLL's pitch and top row past G9
            (26, &[12]),                      // T1: pad 13
            (33, &[255]),                     // T2: no pad,
            (34, &77u32.to_le_bytes()),       //     and sound 77, which is not in the pool
            (38, &[5]),                       //     in mode 5
            (39, &[9]),                       //     at octave 9
        ];
        for (at, bytes) in patches {
            content[at..at + bytes.len()].copy_from_slice(bytes);
        }
        put_chunk(&mut out[HEADER..], *b"VIEW", content.len(), |put| {
            put.copy_from_slice(&content)
        })
        .unwrap();
        let (mut read, mut fresh) = (View::new(), project());

        // The folder is gone: the library that reads has no drums.
        read.read_from(&out[..size], &mut fresh, &NO_FILES);

        assert_eq!(read, View::new());
        assert_eq!(*fresh, *project());
    }

    #[test]
    fn a_place_past_the_bar_falls_back_in_a_bar_of_the_pattern() {
        let mut view = View::new();
        view.steps = StepCursor {
            bar: 0,
            place: 0xffff,
        };

        let (read, _) = round_trip(&view, &project(), &NO_FILES);

        assert_eq!(read.steps, View::new().steps);
    }

    #[test]
    fn a_damaged_view_leaves_the_defaults() {
        let mut project = project();
        project.pattern = 4;
        project.tracks[0].select(5);
        let mut view = View::new();
        view.screen = Screen::Pool;
        let mut out = [0; 256];
        let size = view.write_to(&project, &NO_FILES, &mut out);
        let file = out[..size].to_vec();
        let mut flipped = file.clone();
        flipped[HEADER + 8] ^= 1;
        let mut wrong_magic = file.clone();
        wrong_magic[0] = b'X';
        let mut old = file.clone();
        old[4] = 3;

        for damaged in [
            flipped,
            file[..size - 1].to_vec(),
            wrong_magic,
            old,
            Vec::new(),
        ] {
            let (mut read, mut fresh) = (View::new(), self::project());

            read.read_from(&damaged, &mut fresh, &NO_FILES);

            assert_eq!(read, View::new());
            assert_eq!(*fresh, *self::project());
        }
    }
}
