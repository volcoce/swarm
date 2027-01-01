//! The cold nights that the flowers of a year have met. Days are counted by the season of the
//! northern half, as the months of the plants are.

use crate::mapgen::column;

/// Days in a year of the game.
const DAYS: usize = 96;
/// Mean temperature from which plants dare to flower.
pub const MILD: f32 = 2.5;
/// Temperature at which the first flowers die, and how many degrees less kill all of them.
const NIPS: f32 = -1.8;
const KILLS: f32 = 2.4;
/// Days that a flower stays open. Each of them stands for almost four real ones.
const OPEN: u16 = 3;

/// The nights of the last twelve months.
#[derive(Clone, Debug, PartialEq)]
pub struct Nights {
    /// The lowest temperature of each day at the height of the sea, and the mean one of those before.
    days: Vec<(f32, f32)>,
}

impl Default for Nights {
    /// A year without any frost.
    fn default() -> Self {
        Self {
            days: vec![(99.0, 99.0); DAYS],
        }
    }
}

/// The day of a date from 0 to 1.
fn day(date: f32) -> usize {
    let day = column((date.rem_euclid(1.0) * 96.0).floor()).unwrap_or(0);
    usize::try_from(day)
        .unwrap_or(0)
        .min(DAYS.saturating_sub(1))
}

impl Nights {
    /// An hour passes. The first one of a day takes the place of the same day a year ago.
    pub fn pass(&mut self, date: f32, fresh: bool, warmth: f32, mild: f32) {
        if let Some(own) = self.days.get_mut(day(date)) {
            let low = if fresh { warmth } else { own.0.min(warmth) };
            *own = (low, mild);
        }
    }

    /// The share of the flowers that frosts have killed, for plants that flower from a date on for a
    /// part of the year, where it is some degrees colder than at the height of the sea. As many of
    /// them open each day.
    pub fn nipped(&self, from: f32, long: f32, colder: f32) -> f32 {
        let at = |turn: u16| {
            let date = f32::from(turn).mul_add(1.0 / 96.0, from + 0.5 / 96.0);
            self.days
                .get(day(date))
                .map(|d| (d.0 - colder, d.1 - colder))
        };
        let count = column((long * 96.0).round()).unwrap_or(1).max(1);
        let (mut lost, mut all) = (0.0, 0.0);
        for turn in 0..count.unsigned_abs() {
            // Plants wait until the winter is over.
            if at(turn).is_none_or(|(_, mild)| mild <= MILD) {
                continue;
            }
            let nights = (0..OPEN).filter_map(|by| at(turn.saturating_add(by)));
            let low = nights.map(|night| night.0).fold(99.0, f32::min);
            all += 1.0;
            lost += ((NIPS - low) / KILLS).clamp(0.0, 1.0);
        }
        lost / f32::max(all, 1.0)
    }

    /// The coldest night of those on which something may flower, at the height of the sea.
    pub fn worst(&self) -> f32 {
        self.days.iter().map(|day| day.0).fold(99.0, f32::min)
    }
}
