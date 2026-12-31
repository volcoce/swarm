//! Winds and rain, in the middle of the northern summer and of the northern winter. Air sinks in
//! the subtropics and rises along the equator and around 60 degrees. Land grows hotter than the sea
//! in summer and colder in winter, which moves these belts and makes the monsoons. The wind goes
//! from high to low pressure, turned aside by the rotation of the planet.

use super::{
    coarse::{CELLS, Coarse, around, cells},
    tables::between,
};

/// Pressure at sea by the distance to the belt of rising air.
const PRESSURE: [(f32, f32); 6] = [
    (0.0, -0.524),
    (0.08, -0.624),
    (0.33, 1.52),
    (0.66, -0.9),
    (0.95, 0.171),
    (1.3, 0.232),
];
/// How far the belts follow the sun, as a share of the way from the equator to a pole.
const SUN: f32 = 0.0425;
/// How much further each degree that the land adds there draws them.
const DRAWN: f32 = 0.015;
/// Degrees that only the widest and highest continents reach.
const VAST: f32 = 11.5;
/// The place of a row among the belts. Those near the poles hardly move.
fn belt(north: f32, shift: f32) -> f32 {
    let held = (north.abs() - 0.4).max(0.0) * 1.7;
    shift.mul_add((1.0 - held).max(0.1), north)
}
/// Pressure that each degree above the temperature of the sea takes away.
const THERMAL: f32 = 0.122;
/// How far the heat of the land spreads in the air: passes that mix neighboring cells.
const WIDTH: u8 = 36;
/// How much of it counts, by latitude. The cold and heavy air near the poles hardly moves.
const WEIGHT: [(f32, f32); 5] = [
    (0.0, 1.0),
    (0.2, 0.543),
    (0.35, 0.765),
    (0.55, 0.788),
    (0.75, 0.0),
];
/// Degrees that each level of height adds in summer, and takes in winter.
const PLATEAU: f32 = 4.39;
/// How strongly the sea and the land slow the wind.
const SMOOTH: f32 = 0.171;
const COARSE: f32 = 0.3;
const FORCE: f32 = 8.0;
/// Air on its way to the equator is left behind by the ground, which turns faster there. This gives
/// the wind from the east at the equator, and `TRADES` the latitude where it ends.
const BEHIND: f32 = 1.2;
const TRADES: f32 = 0.371;
const AHEAD: f32 = 0.0884;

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
    (0.3, 0.03),
    (0.48, 1.68),
    (0.68, 0.405),
    (0.85, 0.2),
    (1.0, 0.178),
];
const ROUNDS: u8 = 130;
/// Share of the missing water that the air takes from each cell of sea.
const EVAPORATION: f32 = 0.0472;
/// Part of the rain on land that goes back to the air from plants and soil.
const RETURNED: f32 = 0.65;
/// Share of the water that always falls, and what rising and climbing air add to it.
const DRIZZLE: f32 = 0.003;
const RISING: f32 = 0.38;
const CLIMBING: f32 = 0.05;
const STORMY: f32 = 0.38;
/// How much storms stir the air in all directions.
const STIR: f32 = 0.493;
/// How much each degree of cold in the sea holds the rain back.
const STILL: f32 = 0.399;
/// Temperature from which clouds pile up over land, and share of the rain that dry air withholds.
const WARM: f32 = 16.3;
const WITHHELD: f32 = 0.878;
/// How much high pressure holds the rain back.
const HIGHS: f32 = 1.44;
const CLOUDS: f32 = 0.0113;
const SINKING: f32 = 3.81;
/// Millimeters of rain in a month for one unit of falling water.
const MILLIMETERS: f32 = 311.0;

/// The winds of a season, east and south.
#[derive(Clone)]
pub struct Wind {
    /// Pressure of the air, from about -1 to 1.
    pub pressure: Coarse<f32>,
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
    /// Share of land in each cell, and its height.
    pub land: &'a Coarse<f32>,
    pub height: &'a Coarse<f32>,
    /// Temperature at sea level, and what it would be if there were only sea.
    pub warmth: &'a Coarse<f32>,
    pub open: &'a Coarse<f32>,
    /// Degrees that the currents take from the sea.
    pub sea: &'a Coarse<f32>,
    pub seed: u16,
}

impl Season<'_> {
    /// How far the belts move at each longitude. The rising air follows the hottest ground, so it
    /// goes much further over a wide continent in summer than over the sea.
    fn pull(&self, heat: &Coarse<f32>) -> Coarse<f32> {
        let summer = |y: &i16| (0.1..0.45).contains(&(north(*y) * -self.sun));
        let rows: Vec<_> = (0..CELLS).filter(summer).collect();
        let count = rows.iter().fold(0.0_f32, |sum, _| sum + 1.0);
        let own = Coarse::from_fn(|x, y| {
            if y > 0 {
                return 0.0;
            }
            let sum = rows.iter().map(|y| heat.get(x, *y)).sum::<f32>();
            sum.max(0.0) / count
        });
        Coarse::from_fn(|x, y| {
            if y > 0 {
                return 0.0;
            }
            let near = (-9..=9_i16).map(|by| own.get(x.saturating_add(by), 0));
            let mean = near.sum::<f32>() / 19.0;
            self.sun * (mean - VAST).max(0.0).mul_add(DRAWN, SUN).min(0.26)
        })
    }

    /// Pressure of the air. The storms of a single day are added if asked for.
    fn pressure(&self, storms: bool) -> Coarse<f32> {
        let noise = |x: i16, y: i16, scale: f32, purpose: u8| {
            // Each season has its own.
            let shift = self.sun.mul_add(200.0, f32::from(y));
            around(f32::from(x), shift, scale, 2, purpose, self.seed)
        };
        // Wide lands count for more than narrow ones.
        let heat = Coarse::from_fn(|x, y| {
            // High ground heats the air far above the sea, which draws in the monsoon.
            let summer = if north(y) < 0.0 { self.sun } else { -self.sun };
            let plateau = self.height.get(x, y).min(6.0) * summer * PLATEAU;
            self.warmth.get(x, y) - self.open.get(x, y) + plateau
        })
        .soften(WIDTH);
        let pull = self.pull(&heat);
        let belts = Coarse::from_fn(|x, y| {
            let north = north(y);
            // The belts are never quite straight.
            let place = belt(noise(x, y, 30.0, 80).mul_add(0.06, north), pull.get(x, 0)).abs();
            let own = between(&PRESSURE, place);
            let weight = between(&WEIGHT, north.abs());
            noise(x, y, 26.0, 81).mul_add(0.22, (heat.get(x, y) * weight).mul_add(-THERMAL, own))
        })
        .soften(7);
        if !storms {
            return belts;
        }
        Coarse::from_fn(|x, y| {
            let strength = between(&STORMS, belt(north(y), self.sun * SUN).abs());
            let sea = self.land.get(x, y).mul_add(-0.45, 1.0);
            let storm = noise(x, y, 10.0, 82);
            // Lows are deeper than highs are high.
            let storm = if storm < 0.0 {
                storm * 1.3
            } else {
                storm * 0.7
            };
            (strength.mul_add(0.9, 0.1) * sea).mul_add(storm, belts.get(x, y))
        })
        .soften(1)
    }

    /// The wind of the season, or of one of its days.
    pub fn wind(&self, storms: bool) -> Wind {
        let pressure = self.pressure(storms);
        let blow = |x, y| {
            let (across, down) = pressure.slope(x, y);
            let turn = sine(north(y));
            let drag = (COARSE - SMOOTH).mul_add(self.land.get(x, y), SMOOTH);
            let whole = drag.mul_add(drag, turn * turn);
            // South of the equator the wind turns to the left, and north of it to the right.
            let east = across.mul_add(-drag, -turn * down) / whole;
            let south = down.mul_add(-drag, turn * across) / whole;
            let near = north(y) / TRADES;
            let behind = near.mul_add(-near, 1.0).max(0.0) * BEHIND;
            // Air that leaves the equator gets ahead of the ground instead, as in the monsoon.
            let away = if near > 0.0 { -south } else { south } * FORCE;
            let behind = behind * (away * AHEAD).clamp(0.0, 2.0).mul_add(-1.0, 1.0);
            (east.mul_add(FORCE, -behind), south * FORCE)
        };
        let east = Coarse::from_fn(|x, y| blow(x, y).0);
        let south = Coarse::from_fn(|x, y| blow(x, y).1);
        self.bypass(Wind {
            pressure,
            east,
            south,
        })
    }

    /// Mountains leave little room for the air above them, so most of it goes around.
    fn bypass(&self, wind: Wind) -> Wind {
        let room = Coarse::from_fn(|x, y| {
            let high = self.height.get(x, y).max(0.0) / 2.2;
            1.0 / high.mul_add(high, 1.0).min(14.0)
        });
        let lost = Coarse::from_fn(|x, y| {
            let (across, down) = room.slope(x, y);
            wind.east
                .get(x, y)
                .mul_add(across, wind.south.get(x, y) * down)
        });
        let sides = [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)];
        let mut push = Coarse::new(0.0_f32);
        for _ in 0..60 {
            for (x, y) in cells() {
                let own = room.get(x, y);
                let (sum, whole) = sides.iter().fold((0.0_f32, 0.0_f32), |sum, (dx, dy)| {
                    let (u, v) = (x.saturating_add(*dx), y.saturating_add(*dy));
                    let gate = (own + room.get(u, v)) * 0.5;
                    (gate.mul_add(push.get(u, v), sum.0), sum.1 + gate)
                });
                let goal = (sum - lost.get(x, y)) / whole;
                let old = push.get(x, y);
                push.set(x, y, (goal - old).mul_add(1.6, old));
            }
        }
        Wind {
            east: Coarse::from_fn(|x, y| wind.east.get(x, y) - push.slope(x, y).0),
            south: Coarse::from_fn(|x, y| wind.south.get(x, y) - push.slope(x, y).1),
            pressure: wind.pressure,
        }
    }

    /// Follows the water of the air from the seas over the land. Gives millimeters in a month.
    pub fn rain(&self, wind: &Wind) -> Coarse<f32> {
        let height = self.height;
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
        // Cold water keeps the air above it still, and no clouds grow there. Warm water feeds them.
        let still = Coarse::from_fn(|x, y| self.sea.get(x, y) * STILL).soften(3);
        // Share of the water that falls on each cell.
        let share = Coarse::from_fn(|x, y| {
            let spread = parting.get(x, y);
            let (across, down) = height.slope(x, y);
            let (east, south) = way(x, y);
            let climb = across.mul_add(east, down * south);
            let storm = between(&STORMS, belt(north(y), self.sun * SUN).abs());
            let up = (-spread)
                .max(0.0)
                .mul_add(RISING, climb.max(0.0) * CLIMBING);
            let down = spread.max(0.0).mul_add(SINKING, (-climb).max(0.0) * 1.2);
            let calm = still.get(x, y);
            let feed = (-calm).max(0.0).mul_add(0.5, 1.0) / (1.0 + calm.max(0.0));
            // Under high pressure the air sinks and dries.
            let feed = feed / wind.pressure.get(x, y).max(0.0).mul_add(HIGHS, 1.0);
            storm.mul_add(STORMY, DRIZZLE + up) * feed / (1.0 + down)
        });
        // Over hot and damp ground, clouds pile up in the afternoon.
        let clouds = Coarse::from_fn(|x, y| {
            (self.warmth.get(x, y) - WARM).clamp(0.0, 14.0) * CLOUDS * self.land.get(x, y)
        });
        let storms = Coarse::from_fn(|_, y| between(&STORMS, north(y).abs()) * STIR);
        let ways = Coarse::from_fn(way);
        let mut air = Coarse::from_fn(|x, y| source.get(x, y));
        let mut fallen = Coarse::new(0.0);
        for _ in 0..ROUNDS {
            let mixed = air.soften(1);
            air = Coarse::from_fn(|x, y| {
                let own = mixed.upstream((x, y), ways.get(x, y));
                // Storms stir the air in all directions.
                let around = mixed.get(x, y);
                let own = (around - own).mul_add(storms.get(x, y), own);
                let land = self.land.get(x, y);
                let gain = (source.get(x, y) - own).max(0.0) * EVAPORATION * (1.0 - land);
                let own = own + gain;
                let excess = (own - limit.get(x, y)).max(0.0) * 0.35;
                // Dry air can rise far without raining, as over the Sahara.
                let damp = (own / source.get(x, y).max(0.01)).min(1.0);
                let heap = clouds.get(x, y) * damp * damp * damp;
                let share = (share.get(x, y) + heap) * (1.0 - damp).mul_add(-WITHHELD, 1.0);
                let rain = own.mul_add(share.min(0.5), excess);
                fallen.set(x, y, rain);
                (land * RETURNED).mul_add(rain, own - rain).max(0.0)
            });
        }
        Coarse::from_fn(|x, y| fallen.get(x, y) * MILLIMETERS).soften(1)
    }
}

impl Wind {
    /// Halfway between two seasons.
    pub fn mean(&self, other: &Self) -> Self {
        let mean = |a: &Coarse<f32>, b: &Coarse<f32>| {
            Coarse::from_fn(|x, y| (a.get(x, y) + b.get(x, y)) * 0.5)
        };
        Self {
            pressure: mean(&self.pressure, &other.pressure),
            east: mean(&self.east, &other.east),
            south: mean(&self.south, &other.south),
        }
    }
}
