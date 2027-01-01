//! Winds and rain, in the middle of the northern summer and of the northern winter. Air sinks in
//! the subtropics and rises along the equator and around 60 degrees. Land grows hotter than the sea
//! in summer and colder in winter, which moves these belts and makes the monsoons. The wind goes
//! from high to low pressure, turned aside by the rotation of the planet.

use super::{
    coarse::{CELLS, Coarse, around, cells},
    tables::between,
};
use crate::progress::{Progress, Step};

/// Pressure at sea by the distance to the belt of rising air.
const PRESSURE: [(f32, f32); 6] = [
    (0.0, -0.519),
    (0.08, -0.599),
    (0.33, 0.502),
    (0.66, -0.9),
    (0.95, -0.3),
    (1.3, 0.0),
];
/// Share of the way to the air with the most energy that they follow.
const DRAWN: f32 = 0.207;
/// Degrees that a gram of water in a kilogram of air is worth.
const WATERY: f32 = 1.15;
/// The place of a row among the belts. Those near the poles hardly move.
fn belt(north: f32, shift: f32) -> f32 {
    let held = (north.abs() - 0.4).max(0.0) * 1.7;
    shift.mul_add((1.0 - held).max(0.1), north)
}
/// Pressure that each degree above the temperature of the sea takes away.
const THERMAL: f32 = 0.132;
/// How much of it counts, by latitude. The cold and heavy air near the poles hardly moves.
const WEIGHT: [(f32, f32); 5] = [
    (0.0, 1.0),
    (0.2, 0.608),
    (0.35, 3.62),
    (0.55, -0.5),
    (0.75, 0.0),
];
/// Degrees that each level of height adds in summer, and takes in winter.
const PLATEAU: f32 = 5.0;
/// How strongly the air resists when heat drives it, and how far its answer reaches, in cells.
const AIRY: f32 = 0.6;
const REACH: f32 = 152.0;
/// Pressure that falls under a month of rain, which heats the air far above the ground.
const LATENT: f32 = 2.5;
/// How strongly air that comes down from mountains stays dry, and how fast it forgets.
const LEE: f32 = 0.225;
const FORGET: f32 = 0.0593;
/// How much air that flows to the equator sinks, and air that flows to a pole rises.
const TURNED: f32 = 0.5;
/// How strongly the sea and the land slow the wind.
const SMOOTH: f32 = 0.235;
const COARSE: f32 = 0.527;
const FORCE: f32 = 8.0;
/// Air on its way to the equator is left behind by the ground, which turns faster there. This gives
/// the wind from the east at the equator, and `TRADES` the latitude where it ends.
const BEHIND: f32 = 0.853;
const TRADES: f32 = 0.48;
const AHEAD: f32 = 0.672;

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
    (0.0, 0.05),
    (0.3, 0.03),
    (0.48, 1.44),
    (0.68, 3.2),
    (0.85, 0.2),
    (1.0, 0.1),
];
/// How far the storms follow the sun. They leave the edge of the subtropics dry in summer.
const SWAY: f32 = 0.0452;
/// How much the dry air right behind mountains hinders them, and how fast that ends.
const SHADE: f32 = 1.26;
const BRIEF: f32 = 0.1;
const ROUNDS: u8 = 130;
/// Share of the missing water that the air takes from each cell of sea.
const EVAPORATION: f32 = 0.0428;
/// Part of the rain on land that goes back to the air from plants and soil.
const RETURNED: f32 = 1.0;
/// Millimeters that the ground can give back in a month for each degree.
const THIRST: f32 = 21.4;
/// Share of the water that always falls, and what rising and climbing air add to it.
const DRIZZLE: f32 = 0.0336;
const RISING: f32 = 0.625;
const CLIMBING: f32 = 0.03;
const STORMY: f32 = 0.126;
/// How much storms stir the air in all directions.
const STIR: f32 = 1.07;
/// How much each degree of cold in the sea holds the rain back.
const STILL: f32 = 0.12;
/// Temperature from which clouds pile up over land, and share of the rain that dry air withholds.
const WARM: f32 = 16.7;
const WITHHELD: f32 = 0.73;
/// How much high pressure holds the rain back.
const HIGHS: f32 = 5.55;
const CLOUDS: f32 = 0.0191;
const SINKING: f32 = 30.0;
/// Millimeters of rain in a month for one unit of falling water.
const MILLIMETERS: f32 = 324.0;

/// The water of the air in one season.
struct Sky {
    /// Millimeters of rain in a month.
    rain: Coarse<f32>,
    /// Water that the air holds.
    damp: Coarse<f32>,
}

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

/// How stormy a season is at a latitude, given like by `north`. The storms follow the sun.
pub fn gale(north: f32, sun: f32) -> f32 {
    between(&STORMS, belt(north, sun * SWAY).abs())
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
    /// How far the belts move at each longitude. The rising air follows the place where the air
    /// near the ground holds the most energy, as heat and as water. Dry air from the north keeps it
    /// away from the Sahara, and high mountains keep it over India.
    fn pull(&self, damp: &Coarse<f32>) -> Coarse<f32> {
        let energy =
            Coarse::from_fn(|x, y| damp.get(x, y).mul_add(WATERY, self.warmth.get(x, y))).soften(3);
        let own = Coarse::from_fn(|x, y| {
            if y > 0 {
                return 0.0;
            }
            let rows = || (0..CELLS).filter(|y| north(*y).abs() < 0.45);
            let most = rows().map(|y| energy.get(x, y)).fold(-99.0_f32, f32::max);
            let (sum, whole) = rows().fold((0.0_f32, 0.0_f32), |(sum, whole), y| {
                let share = (energy.get(x, y) - most).mul_add(0.25, 1.0).max(0.0);
                (north(y).mul_add(share, sum), whole + share)
            });
            sum / whole
        });
        Coarse::from_fn(|x, y| {
            if y > 0 {
                return 0.0;
            }
            let near = (-6..=6_i16).map(|by| own.get(x.saturating_add(by), 0));
            let mean = near.sum::<f32>() / 13.0;
            (-mean * DRAWN).clamp(-0.35, 0.35)
        })
    }

    /// Pressure of the air. The storms of a single day are added if asked for.
    fn pressure(&self, storms: bool, sky: &Sky) -> Coarse<f32> {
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
        });
        let pull = self.pull(&sky.damp);
        let rows = Coarse::from_fn(|x, y| {
            if x > 0 {
                return 0.0;
            }
            (0..CELLS).map(|x| sky.rain.get(x, y)).sum::<f32>() / f32::from(CELLS)
        });
        let heat = answer(&Coarse::from_fn(|x, y| {
            let weight = between(&WEIGHT, north(y).abs());
            let rain = sky.rain.get(x, y) - rows.get(0, y);
            (heat.get(x, y) * weight).mul_add(THERMAL, rain / MILLIMETERS * LATENT)
        }));
        let belts = Coarse::from_fn(|x, y| {
            let north = north(y);
            // The belts are never quite straight.
            let place = belt(noise(x, y, 30.0, 80).mul_add(0.06, north), pull.get(x, 0)).abs();
            let own = between(&PRESSURE, place);
            noise(x, y, 26.0, 81).mul_add(0.22, heat.get(x, y) + own)
        })
        .soften(7);
        if !storms {
            return belts;
        }
        Coarse::from_fn(|x, y| {
            let strength = gale(north(y), self.sun);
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
    pub fn wind(&self, storms: bool, progress: &Progress) -> Wind {
        let mut sky = Sky {
            rain: Coarse::new(0.0),
            damp: Coarse::from_fn(|x, y| between(&HOLD, self.open.get(x, y)) * 0.75),
        };
        // The rain and the wind depend on each other.
        for _ in 0..3 {
            let next = self.sky(&self.blow(self.pressure(false, &sky)));
            let half = |a: &Coarse<f32>, b: &Coarse<f32>| {
                Coarse::from_fn(|x, y| (a.get(x, y) + b.get(x, y)) * 0.5)
            };
            sky = Sky {
                rain: half(&sky.rain, &next.rain),
                damp: half(&sky.damp, &next.damp),
            };
            progress.tell(Step::Wind);
        }
        let wind = self.blow(self.pressure(storms, &sky));
        progress.tell(Step::Wind);
        wind
    }

    fn blow(&self, pressure: Coarse<f32>) -> Wind {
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
            let away = if near > 0.0 { south } else { -south } * FORCE;
            let behind = behind * (away * AHEAD).clamp(0.0, 3.0).mul_add(-1.0, 1.0);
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
        self.sky(wind).rain
    }

    fn sky(&self, wind: &Wind) -> Sky {
        let height = self.height;
        let held = |x, y| {
            between(
                &HOLD,
                height
                    .get(x, y)
                    .max(0.0)
                    .mul_add(-2.2, self.warmth.get(x, y)),
            )
        };
        let limit = Coarse::from_fn(held);
        let source = Coarse::from_fn(|x, y| between(&HOLD, self.warmth.get(x, y)) * 0.8);
        let way = |x, y| {
            let (east, south) = (wind.east.get(x, y), wind.south.get(x, y));
            let speed = super::noise::length(east, south).max(0.45);
            (east / speed, south / speed)
        };
        let ways = Coarse::from_fn(way);
        // Where the winds part, air sinks, and where they meet, it rises.
        let parting = Coarse::from_fn(|x, y| {
            let turn = sine(north(y));
            let home = -wind.south.get(x, y) * turn / turn.mul_add(turn, 0.1);
            home.mul_add(TURNED, wind.east.slope(x, y).0 + wind.south.slope(x, y).1)
        })
        .soften(4);
        let falls = Coarse::from_fn(|x, y| {
            let (across, down) = height.slope(x, y);
            let (east, south) = ways.get(x, y);
            (-across.mul_add(east, down * south)).max(0.0)
        });
        let behind = |forget: f32| {
            let mut lee = Coarse::new(0.0_f32);
            for _ in 0..40 {
                lee = Coarse::from_fn(|x, y| {
                    lee.upstream((x, y), ways.get(x, y))
                        .mul_add(1.0 - forget, falls.get(x, y))
                });
            }
            lee
        };
        let (lee, close) = (behind(FORGET), behind(BRIEF));
        // Cold water keeps the air above it still, and no clouds grow there. Warm water feeds them.
        let still = Coarse::from_fn(|x, y| self.sea.get(x, y) * STILL).soften(3);
        let stormy = Coarse::from_fn(|_, y| gale(north(y), self.sun));
        // Share of the water that falls on each cell.
        let share = Coarse::from_fn(|x, y| {
            let spread = parting.get(x, y);
            let (across, down) = height.slope(x, y);
            let (east, south) = ways.get(x, y);
            let climb = across.mul_add(east, down * south);
            let storm = stormy.get(x, y);
            let up = (-spread)
                .max(0.0)
                .mul_add(RISING, climb.max(0.0) * CLIMBING);
            let down = spread.max(0.0).mul_add(SINKING, (-climb).max(0.0) * 1.2);
            let calm = still.get(x, y);
            let feed = (-calm).max(0.0).mul_add(0.5, 1.0) / (1.0 + calm.max(0.0));
            // Under high pressure the air sinks and dries. Storms come through all the same.
            let plain = (DRIZZLE + up)
                / (1.0 + down)
                / wind.pressure.get(x, y).max(0.0).mul_add(HIGHS, 1.0)
                / lee.get(x, y).mul_add(LEE, 1.0);
            let storm = storm * STORMY / close.get(x, y).mul_add(SHADE, 1.0);
            (plain + storm) * feed
        });
        // Over hot and damp ground, clouds pile up in the afternoon.
        let clouds = Coarse::from_fn(|x, y| {
            (self.warmth.get(x, y) - WARM).clamp(0.0, 14.0) * CLOUDS * self.land.get(x, y)
        });
        let stirred = Coarse::from_fn(|x, y| (stormy.get(x, y) * STIR).min(0.6));
        // Warm ground gives back more water than cold ground. The rest runs off to the rivers.
        let thirst = Coarse::from_fn(|x, y| {
            let warmth = height
                .get(x, y)
                .mul_add(-2.2, self.warmth.get(x, y))
                .max(0.0);
            warmth.mul_add(THIRST, 10.0) / MILLIMETERS
        });
        let mut air = Coarse::from_fn(|x, y| source.get(x, y));
        let mut fallen = Coarse::new(0.0);
        for _ in 0..ROUNDS {
            let mixed = air.soften(1);
            let wide = mixed.soften(3);
            air = Coarse::from_fn(|x, y| {
                let own = mixed.upstream((x, y), ways.get(x, y));
                // Storms stir the air in all directions.
                let around = wide.get(x, y);
                let own = (around - own).mul_add(stirred.get(x, y), own);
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
                let thirst = thirst.get(x, y);
                let back = RETURNED * thirst / (thirst + rain);
                (land * back).mul_add(rain, own - rain).max(0.0)
            });
        }
        Sky {
            rain: Coarse::from_fn(|x, y| fallen.get(x, y) * MILLIMETERS),
            damp: air,
        }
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

/// Pressure that makes up for the heat put into the air, once the wind that it causes carries
/// air in. The rotation of the planet sends the answer far to the east along the equator, and
/// to the west on both sides of it, where dry air sinks.
fn answer(heat: &Coarse<f32>) -> Coarse<f32> {
    let whole = |y: i16| {
        let turn = sine(north(y));
        AIRY.mul_add(AIRY, turn * turn)
    };
    let ease = |y: i16| AIRY / whole(y);
    let bend = |y: i16| sine(north(y)) / whole(y);
    // All the cells of a row share these.
    let rows: Vec<_> = (0..CELLS)
        .map(|y| {
            let (up, down) = (y.saturating_sub(1), y.saturating_add(1));
            let own = ease(y);
            let [above, below] = [up, down].map(|y| (ease(y) + own) * 0.5);
            let whole = REACH.mul_add(own.mul_add(2.0, above + below), 1.0);
            (y, own, above, below, (bend(down) - bend(up)) * 0.25, whole)
        })
        .collect();
    let mut air = Coarse::from_fn(|x, y| -heat.get(x, y));
    for _ in 0..120 {
        let cells = rows
            .iter()
            .flat_map(|row| (0..CELLS).map(move |x| (x, row)));
        for (x, (y, own, above, below, bent, whole)) in cells {
            let y = *y;
            let (up, down) = (y.saturating_sub(1), y.saturating_add(1));
            let [before, after] = [x.saturating_sub(1), x.saturating_add(1)].map(|x| air.get(x, y));
            let near = own.mul_add(
                before + after,
                above.mul_add(air.get(x, up), below * air.get(x, down)),
            );
            let drift = bent * (after - before);
            let goal = REACH.mul_add(near - drift, -heat.get(x, y)) / whole;
            let old = air.get(x, y);
            air.set(x, y, (goal - old).mul_add(1.6, old));
        }
    }
    air
}
