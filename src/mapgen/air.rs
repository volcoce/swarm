//! Winds and rain, in the middle of the northern summer and of the northern winter. Air sinks in
//! the subtropics and rises along the equator and around 60 degrees. Land grows hotter than the sea
//! in summer and colder in winter, which moves these belts and makes the monsoons. The wind goes
//! from high to low pressure, turned aside by the rotation of the planet.

use super::{
    coarse::{CELLS, Coarse},
    tables::between,
};

/// Pressure at sea by the distance to the belt of rising air.
const PRESSURE: [(f32, f32); 6] = [
    (0.0, -1.0),
    (0.08, -0.85),
    (0.33, 1.0),
    (0.66, -1.1),
    (0.95, 0.5),
    (1.3, 0.5),
];
/// How far the belts follow the sun, as a share of the way from the equator to a pole.
const SUN: f32 = 0.075;
/// Pressure that each degree above the temperature of the sea takes away.
const THERMAL: f32 = 0.085;
/// How strongly the sea and the land slow the wind.
const DRAG: (f32, f32) = (0.3, 0.55);
const FORCE: f32 = 8.0;

/// Water that the air can hold, by temperature.
const HOLD: [(f32, f32); 8] = [
    (-40.0, 0.1),
    (-20.0, 0.9),
    (-10.0, 2.0),
    (0.0, 3.9),
    (10.0, 7.7),
    (20.0, 14.7),
    (30.0, 27.0),
    (45.0, 40.0),
];
/// Storms that carry water between the subtropics and the polar circle.
const STORMS: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.3, 0.1),
    (0.48, 0.9),
    (0.68, 1.0),
    (0.85, 0.35),
    (1.0, 0.2),
];
const ROUNDS: u8 = 130;
/// Share of the missing water that the air takes from each cell of sea.
const EVAPORATION: f32 = 0.09;
/// Part of the rain on land that goes back to the air from plants and soil.
const RETURNED: f32 = 0.42;
/// Share of the water that always falls, and what rising and climbing air add to it.
const DRIZZLE: f32 = 0.012;
const RISING: f32 = 0.55;
const CLIMBING: f32 = 0.11;
const SINKING: f32 = 14.0;
/// Millimeters of rain in a month for one unit of falling water.
const MILLIMETERS: f32 = 170.0;

/// The winds of a season, east and south.
#[derive(Clone)]
pub struct Wind {
    pub east: Coarse<f32>,
    pub south: Coarse<f32>,
}

/// From -1 at the north pole to 1 at the south pole, for the middle of a row of cells.
pub fn north(y: i16) -> f32 {
    let half = f32::from(CELLS) * 0.5;
    (f32::from(y) + 0.5 - half) / half
}

/// The sine of a latitude, close enough.
fn sine(latitude: f32) -> f32 {
    latitude * (latitude * latitude).mul_add(-0.57, 1.57)
}

/// The temperature of the air and the land under it, in one season.
pub struct Season<'a> {
    /// 1 in the northern summer, and -1 in the northern winter.
    pub sun: f32,
    /// Share of land in each cell.
    pub land: &'a Coarse<f32>,
    /// Temperature at sea level, and what it would be if there were only sea.
    pub warmth: &'a Coarse<f32>,
    pub open: &'a Coarse<f32>,
}

impl Season<'_> {
    pub fn wind(&self) -> Wind {
        let pressure = Coarse::from_fn(|x, y| {
            let place = self.sun.mul_add(SUN, north(y)).abs();
            let heat = self.warmth.get(x, y) - self.open.get(x, y);
            heat.mul_add(-THERMAL, between(&PRESSURE, place))
        })
        .soften(14);
        let blow = |x, y| {
            let (across, down) = pressure.slope(x, y);
            let turn = sine(north(y));
            let drag = (DRAG.1 - DRAG.0).mul_add(self.land.get(x, y), DRAG.0);
            let whole = drag.mul_add(drag, turn * turn);
            // South of the equator the wind turns to the left, and north of it to the right.
            let east = across.mul_add(-drag, -turn * down) / whole;
            let south = down.mul_add(-drag, turn * across) / whole;
            (east * FORCE, south * FORCE)
        };
        Wind {
            east: Coarse::from_fn(|x, y| blow(x, y).0),
            south: Coarse::from_fn(|x, y| blow(x, y).1),
        }
        .soften()
    }

    /// Follows the water of the air from the seas over the land. Gives millimeters in a month.
    pub fn rain(&self, wind: &Wind, height: &Coarse<f32>) -> Coarse<f32> {
        let held = |x, y| {
            let ground = height.get(x, y).max(0.0);
            between(&HOLD, ground.mul_add(-2.2, self.warmth.get(x, y)))
        };
        let limit = Coarse::from_fn(held);
        let source = Coarse::from_fn(|x, y| between(&HOLD, self.warmth.get(x, y)) * 0.8);
        let way = |x, y| {
            let (east, south) = (wind.east.get(x, y), wind.south.get(x, y));
            let speed = super::noise::length(east, south).max(0.45);
            (east / speed, south / speed)
        };
        // Where the winds part, air sinks, and where they meet, it rises.
        let parting =
            Coarse::from_fn(|x, y| wind.east.slope(x, y).0 + wind.south.slope(x, y).1).soften(4);
        // Share of the water that falls on each cell.
        let share = Coarse::from_fn(|x, y| {
            let spread = parting.get(x, y);
            let (across, down) = height.slope(x, y);
            let (east, south) = way(x, y);
            let climb = across.mul_add(east, down * south);
            let storm = between(&STORMS, self.sun.mul_add(SUN * 0.6, north(y)).abs());
            let up = (-spread)
                .max(0.0)
                .mul_add(RISING, climb.max(0.0) * CLIMBING);
            let down = spread.max(0.0).mul_add(SINKING, (-climb).max(0.0) * 1.2);
            storm.mul_add(0.035, DRIZZLE + up) / (1.0 + down)
        });
        let mut air = Coarse::from_fn(|x, y| source.get(x, y));
        let mut fallen = Coarse::new(0.0);
        for _ in 0..ROUNDS {
            let mixed = air.soften(1);
            air = Coarse::from_fn(|x, y| {
                let storm = between(&STORMS, north(y).abs());
                let own = mixed.upstream((x, y), way(x, y));
                // Storms stir the air in all directions.
                let around = mixed.get(x, y);
                let own = (around - own).mul_add(storm * 0.4, own);
                let land = self.land.get(x, y);
                let gain = (source.get(x, y) - own).max(0.0) * EVAPORATION * (1.0 - land);
                let own = own + gain;
                let excess = (own - limit.get(x, y)).max(0.0) * 0.35;
                let rain = own.mul_add(share.get(x, y).min(0.5), excess);
                fallen.set(x, y, rain);
                (land * RETURNED).mul_add(rain, own - rain).max(0.0)
            });
        }
        Coarse::from_fn(|x, y| fallen.get(x, y) * MILLIMETERS).soften(1)
    }
}

impl Wind {
    fn soften(&self) -> Self {
        Self {
            east: self.east.soften(1),
            south: self.south.soften(1),
        }
    }

    /// Halfway between two seasons.
    pub fn mean(&self, other: &Self) -> Self {
        let mean = |a: &Coarse<f32>, b: &Coarse<f32>| {
            Coarse::from_fn(|x, y| (a.get(x, y) + b.get(x, y)) * 0.5)
        };
        Self {
            east: mean(&self.east, &other.east),
            south: mean(&self.south, &other.south),
        }
    }
}
