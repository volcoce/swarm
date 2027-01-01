//! The water of the rivers of a place, hour after hour. Rain and melting snow fill the ground, and
//! the ground gives the water back to the rivers, fast at first and then slowly.

/// Days that rain takes to reach the river over the ground, and through it.
const FAST: f32 = 3.0;
const SLOW: f32 = 60.0;
/// Days that the water table takes to give its water back to the springs.
const DEEP: f32 = 180.0;
/// Millimeters that the ground holds before all of the water runs off over it.
const DEPTH: f32 = 140.0;
/// Millimeters of water that melt in a day for each degree.
const MELT: f32 = 3.5;
/// Days over which the usual amount of water is measured.
const USUAL: f32 = 365.0;
/// Lowest and highest stage.
const LOWEST: f32 = -3.0;
const HIGHEST: f32 = 3.0;

/// The ground that feeds a river. Everything is in millimeters over the whole of it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Basin {
    snow: f32,
    soil: f32,
    /// Water on its way to the river.
    fast: f32,
    /// Water below the table, and how much is usual.
    deep: f32,
    level: f32,
    /// Water that reaches the river in a day, now and over the year.
    flow: f32,
    usual: f32,
    /// Days since the basin was made, up to a year.
    age: f32,
}

impl Basin {
    /// Some days pass, with the millimeters that fall in them. The rock lets a share of what leaves
    /// the ground sink to the water table, from 0 to 1.
    pub fn pass(&mut self, warmth: f32, water: f32, days: f32, rock: f32) {
        let melt = (warmth.max(0.0) * MELT * days).min(self.snow);
        let (rain, snow) = if warmth < 0.5 {
            (0.0, water)
        } else {
            (water, 0.0)
        };
        self.snow += snow - melt;
        let water = rain + melt;
        // The fuller the ground, the more runs off at once.
        let full = (self.soil / DEPTH).min(1.0);
        let off = water * full.mul_add(full * 0.7, 0.06);
        self.fast += off;
        self.soil += water - off;
        // Plants and the sun take their share first.
        let thirst = warmth.max(0.0).mul_add(0.16, 0.1) * full.sqrt();
        self.soil = thirst.mul_add(-days, self.soil).max(0.0);
        let late = self.soil / SLOW * days;
        let quick = self.fast * (days / FAST).min(1.0);
        let springs = self.deep / DEEP * days;
        self.soil -= late;
        self.fast -= quick;
        self.deep += late.mul_add(rock, -springs);
        self.flow = (late.mul_add(1.0 - rock, springs) + quick) / days.max(0.001);
        let young = self.age < USUAL;
        self.age = (self.age + days).min(USUAL);
        let share = (days / self.age).min(1.0);
        self.level = (self.deep - self.level).mul_add(share, self.level);
        if young && self.age >= USUAL {
            // The water below started out empty, and a year does not fill it.
            let share = DEEP / USUAL;
            let left = (-1.0 / share).exp();
            self.level /= share.mul_add(left - 1.0, 1.0);
            self.deep += self.level * left;
        }
        self.usual = (self.flow - self.usual).mul_add(share, self.usual);
    }

    /// The water that the ground holds.
    pub const fn store(&self) -> f32 {
        self.soil
    }

    /// The water below the table.
    pub const fn deep(&self) -> f32 {
        self.deep
    }

    /// The same over a year.
    pub const fn level(&self) -> f32 {
        self.level
    }

    /// How full of water the ground is, from 0 to 1.
    pub fn full(&self) -> f32 {
        (self.soil / DEPTH).min(1.0)
    }

    /// How high the water table stands: 0 as usual, and each step twice or half as much water.
    pub fn table(&self) -> f32 {
        if self.level <= 0.0 {
            return 0.0;
        }
        (self.deep / self.level)
            .max(0.01)
            .log2()
            .clamp(LOWEST, HIGHEST)
    }

    /// How the river stands. 0 is its usual height, and each step up or down is twice or half as
    /// much water.
    pub fn stage(&self) -> f32 {
        if self.usual <= 0.0 {
            return 0.0;
        }
        (self.flow / self.usual)
            .max(0.01)
            .log2()
            .clamp(LOWEST, HIGHEST)
    }
}
