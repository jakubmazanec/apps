use crate::param::{GRID, SWING};

/// A track's swing: SWING `percent` on its grid of `grid` ticks (S3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swing {
    pub grid: u32,
    pub percent: u8,
}

impl Swing {
    /// A new track's: 1/16 at 50%.
    pub const NEW: Self = Self {
        grid: GRID.default as u32,
        percent: SWING.default as u8,
    };

    /// Where a note at `place` of a bar of `bar` ticks is heard, `place` at most `bar` (S3).
    pub fn swung(self, place: u32, bar: u32) -> u32 {
        let (grid, percent) = (u64::from(self.grid), u64::from(self.percent));
        let start = u64::from(place) / (2 * grid) * (2 * grid);
        let second = start + grid;
        if percent == 50 || grid % 3 != 0 || second >= u64::from(bar) {
            return place;
        }
        let place = u64::from(place);
        let late = (u64::from(bar).min(start + 2 * grid) - second) * (2 * percent - 100);
        (if place <= second {
            start + (place - start) * (100 * grid + late) / (100 * grid)
        } else {
            second + (late + (place - second) * (200 - 2 * percent)) / 100
        }) as u32
    }

    /// The first place of the bar heard at `at` or later, `at` at most `bar`.
    pub fn straight(self, at: u32, bar: u32) -> u32 {
        let (mut low, mut high) = (0, bar);
        while low < high {
            let place = low + (high - low) / 2;
            if self.swung(place, bar) < at {
                low = place + 1;
            } else {
                high = place;
            }
        }
        low
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::param::GRIDS;

    const BAR: u32 = 7_680;

    fn at(grid: u32, percent: u8) -> Swing {
        Swing { grid, percent }
    }

    #[test]
    fn fifty_percent_and_triplets_play_straight() {
        assert_eq!(at(480, 50).swung(240, BAR), 240);
        assert_eq!(at(320, 75).swung(320, BAR), 320);
        assert_eq!(at(80, 75).swung(80, BAR), 80);
    }

    #[test]
    fn every_second_grid_step_comes_late() {
        let swing = at(480, 75);
        assert_eq!(swing.swung(0, BAR), 0);
        assert_eq!(swing.swung(480, BAR), 720);
        assert_eq!(swing.swung(960, BAR), 960);
        assert_eq!(at(480, 66).swung(480, BAR), 633);
        assert_eq!(at(480, 51).swung(480, BAR), 489);
    }

    #[test]
    fn places_between_move_in_proportion() {
        let swing = at(480, 75);
        assert_eq!(swing.swung(240, BAR), 360);
        assert_eq!(swing.swung(720, BAR), 840);
        assert_eq!(swing.swung(7_440, BAR), 7_560);
    }

    #[test]
    fn a_pair_the_bar_cuts_short_swings_its_shorter_room() {
        let swing = at(3_840, 75);
        assert_eq!(swing.swung(3_840, 5_760), 4_800);
        assert_eq!(swing.swung(1_920, 5_760), 2_400);
        assert_eq!(swing.swung(4_800, 5_760), 5_280);
        assert_eq!(swing.swung(5_760, 5_760), 5_760);
        assert_eq!(at(1_920, 75).swung(5_760, 6_720), 6_240);
    }

    #[test]
    fn a_step_without_its_pair_stays() {
        assert_eq!(at(960, 75).swung(6_000, 6_720), 6_000);
        assert_eq!(at(960, 75).swung(1_440, 6_720), 1_680);
        assert_eq!(at(7_680, 75).swung(3_840, BAR), 3_840);
    }

    #[test]
    fn straight_is_the_first_place_heard_at_or_after() {
        let swing = at(480, 75);
        assert_eq!(swing.straight(720, BAR), 480);
        assert_eq!(swing.straight(721, BAR), 482);
        assert_eq!(swing.straight(360, BAR), 240);
        assert_eq!(swing.straight(302, BAR), 202);
        assert_eq!(swing.straight(0, BAR), 0);
        assert_eq!(swing.straight(7_680, BAR), 7_680);
        assert_eq!(at(3_840, 75).straight(4_800, 5_760), 3_840);
    }

    #[test]
    fn swing_never_goes_down_or_leaves_its_bar() {
        for grid in GRIDS.map(|choice| u32::from(choice.key)) {
            for percent in [51, 66, 75] {
                for bar in [2_880, 5_760, 6_720, 7_680] {
                    let swing = at(grid, percent);
                    for place in 0..bar {
                        assert!(swing.swung(place, bar) <= swing.swung(place + 1, bar));
                        assert!(swing.swung(place, bar) < bar);
                    }
                    assert_eq!(swing.swung(bar, bar), bar);
                    for heard in 0..=bar {
                        let place = swing.straight(heard, bar);
                        assert!(swing.swung(place, bar) >= heard);
                        assert!(place == 0 || swing.swung(place - 1, bar) < heard);
                    }
                }
            }
        }
    }
}
