//! What the high water of a river leaves behind. The banks stay wet for some days, and the plants
//! count how long their roots had no air. All that depends only on the height of a bank above its
//! river, so that it is noted for some heights, and not for each column.

use crate::{mapgen::column, world::Turn};

/// Heights that are followed, from the usual stage of the river up, and how many in a step of it.
const MARKS: usize = 25;
const EACH: f32 = 8.0;
/// Air temperature from which roots breathe. Plants that rest do not mind the water.
const AWAKE: f32 = 5.0;

/// The height that is followed for a bank. It is never below it.
fn mark(stage: f32) -> Option<usize> {
    let mark = column((stage * EACH).ceil()).filter(|_| stage > 0.0)?;
    usize::try_from(mark).ok().filter(|mark| *mark < MARKS)
}

/// The banks of a river. All times are real days.
#[derive(Clone, Copy, Debug)]
pub struct Tide {
    /// How much of the water the ground still holds, from 0 to 1.
    wet: [f32; MARKS],
    /// Days under water without a break while the plants grow, now and the most in the year.
    under: [f32; MARKS],
    most: [f32; MARKS],
}

impl Default for Tide {
    fn default() -> Self {
        Self {
            wet: [0.0; MARKS],
            under: [0.0; MARKS],
            most: [0.0; MARKS],
        }
    }
}

impl Tide {
    /// Some days pass with the river at a stage.
    pub fn pass(&mut self, stage: f32, warmth: f32, days: f32) {
        // Two weeks dry the silt in spring, and one in summer. Frozen ground keeps its water.
        let dry = warmth.max(0.0).mul_add(0.005, 0.01) * days;
        let marks = self.wet.iter_mut().zip(&mut self.under).zip(&mut self.most);
        let mut height = 0.0;
        for ((wet, under), most) in marks {
            if stage >= height / EACH {
                *wet = 1.0;
                if warmth > AWAKE {
                    *under += days;
                }
                *most = most.max(*under);
            } else {
                *wet = (*wet - dry).max(0.0);
                *under = 0.0;
            }
            height += 1.0;
        }
    }

    /// How much water of the last flood the ground of a bank still holds, from 0 to 1.
    pub fn wet(&self, stage: f32) -> f32 {
        let wet = mark(stage).and_then(|mark| self.wet.get(mark));
        wet.copied().unwrap_or(0.0)
    }

    /// The longest floods of the year, which is over. One that still lasts goes on in the next year.
    const fn close(&mut self) -> [f32; MARKS] {
        std::mem::replace(&mut self.most, self.under)
    }
}

/// What the plants remember of a year of weather.
#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    /// The longest flood at each height, for small rivers and for great ones.
    floods: [[f32; MARKS]; 2],
    /// The water in the ground while the plants grew, 1 for a usual year.
    pub water: f32,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            floods: [[0.0; MARKS]; 2],
            water: 1.0,
        }
    }
}

impl Ledger {
    pub fn of([near, great]: &mut [Tide; 2], water: f32) -> Self {
        Self {
            floods: [near.close(), great.close()],
            water,
        }
    }

    /// A year with a flood of some days over all banks, and some water in the ground.
    #[cfg(test)]
    pub const fn flood(days: f32, water: f32) -> Self {
        Self {
            floods: [[days; MARKS]; 2],
            water,
        }
    }

    /// Days that the longest flood of the year has covered a bank.
    pub fn under(&self, turn: Turn) -> f32 {
        let [near, great] = &self.floods;
        let days = if turn.great() { great } else { near };
        let days = mark(turn.stage).and_then(|mark| days.get(mark));
        days.copied().unwrap_or(0.0)
    }
}
