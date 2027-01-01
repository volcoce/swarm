//! Temperature, rain and climate of each tile, and the biomes that follow from them. Latitudes are
//! shares from the equator to a pole, so that they do not depend on the size of the planet.

use super::{
    air::{self, Season, Wind},
    coarse::Coarse,
    koppen::{Climate, Dry, Summer, Year},
    noise::{Grid, HIGH, LOW, blur, rough},
    ocean::{self, Currents},
    tables::between,
    water::MOUNTAIN,
};
use crate::{
    progress::{Progress, Step},
    region::{Region, Salt, Water, Zone},
};
use std::{panic::resume_unwind, thread};

/// Temperature of the sea over the year, by latitude. These tables follow what is measured on the
/// Earth.
const SEA: [(f32, f32); 9] = [
    (0.0, 27.5),
    (0.12, 27.2),
    (0.24, 24.8),
    (0.36, 20.2),
    (0.48, 13.0),
    (0.6, 6.5),
    (0.72, 1.5),
    (0.84, -6.0),
    (1.0, -16.0),
];
/// Degrees that the year far inland stands above the year at sea.
const CONTINENTAL: [(f32, f32); 9] = [
    (0.0, 0.0),
    (0.12, 2.5),
    (0.24, 4.0),
    (0.36, 1.7),
    (0.48, -1.3),
    (0.6, -6.0),
    (0.72, -9.7),
    (0.84, -12.0),
    (1.0, -8.0),
];
/// How much warmer than the year the summer is at sea.
const MARITIME: [(f32, f32); 9] = [
    (0.0, 0.5),
    (0.12, 1.3),
    (0.24, 2.3),
    (0.36, 3.8),
    (0.48, 3.0),
    (0.6, 2.6),
    (0.72, 3.5),
    (0.84, 9.0),
    (1.0, 13.0),
];
/// How much more it is far inland.
const EXTREME: [(f32, f32); 9] = [
    (0.0, 0.2),
    (0.12, 1.4),
    (0.24, 6.2),
    (0.36, 8.0),
    (0.48, 14.5),
    (0.6, 18.5),
    (0.72, 21.5),
    (0.84, 14.0),
    (1.0, 6.0),
];
/// Share of the air that comes from the west, by latitude. The rest comes from the east.
const WESTERLY: [(f32, f32); 6] = [
    (0.0, 0.15),
    (0.28, 0.2),
    (0.4, 0.9),
    (0.66, 0.9),
    (0.8, 0.6),
    (1.0, 0.5),
];
/// How fast the air takes the nature of the land and of the sea below, for each tile.
const GROUND: f32 = 0.02;
const WATER: f32 = 0.05;
/// Degrees lost with each level of height.
pub const LAPSE: f32 = 2.7;
/// Temperature below which bare rock keeps its snow.
const FROST: f32 = -8.5;
/// Temperature above which the sea is tropical.
const HOT: f32 = 21.5;
/// Temperature of the sea below which it stays frozen.
const FREEZING: f32 = -8.0;
/// Our rain on the scale of rainfall of Dwarf Fortress. It is measured by the water that dries, as
/// the climates are: deserts end at half of it and grassland at all of it, where the deserts and
/// the steppes of Köppen end too. Savanna ends at 33 on that scale, and forests start at 66.
const RAINFALL: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.5, 10.0),
    (1.0, 20.0),
    (1.3, 33.0),
    (1.9, 66.0),
    (2.3, 75.0),
    (5.0, 100.0),
];
/// Warmth of the summer on the scale of temperature of Dwarf Fortress. Broadleaf trees start over
/// 64 there, and the first tropical biomes over 74.
const DEGREES: [(f32, f32); 5] = [
    (10.0, 10.0),
    (18.0, 64.0),
    (25.0, 74.0),
    (30.0, 83.0),
    (40.0, 84.0),
];
/// Degrees over which loose ice floats.
pub const FLOES: f32 = 1.6;
/// What is the same for the planet before and after the rivers have worn it down.
pub struct Air {
    land: Coarse<f32>,
    /// Temperature at sea level over the year with the currents, and without any land.
    warmth: Coarse<f32>,
    open: Coarse<f32>,
    season: Coarse<f32>,
    /// Winds of the northern summer and of the northern winter.
    pub winds: [Wind; 2],
    /// The same on one day, with its storms.
    pub days: [Wind; 2],
    pub sea: Currents,
}

/// What the year is like on each tile. Summer is the warm half of the year on both sides of the
/// equator.
pub struct Weather {
    /// Degrees Celsius over the year, at sea level.
    pub warmth: Grid<f32>,
    /// Millimeters of rain in a month, in the northern summer and in the northern winter.
    pub rain: [Grid<f32>; 2],
}

/// Does the same work for both seasons at once.
fn both<T: Send>(work: impl Fn(f32) -> T + Sync) -> [T; 2] {
    let [july, january] = SUNS;
    pair(|| work(july), || work(january)).into()
}

/// Does two pieces of work at once.
fn pair<A: Send, B>(first: impl FnOnce() -> A + Send, second: impl FnOnce() -> B) -> (A, B) {
    thread::scope(|scope| {
        let first = scope.spawn(first);
        let second = second();
        let first = first.join().unwrap_or_else(|panic| resume_unwind(panic));
        (first, second)
    })
}

/// 1 in the northern summer, and -1 in the northern winter.
const SUNS: [f32; 2] = [1.0, -1.0];

impl Air {
    pub fn over(
        sea: &Grid<bool>,
        height: &Grid<f32>,
        inland: &Grid<f32>,
        seed: u16,
        progress: &Progress,
    ) -> Self {
        let relief = Coarse::mean(|x, y| height.get(x, y).unwrap_or(0.0).max(0.0));
        let land = Coarse::mean(|x, y| f32::from(u8::from(sea.get(x, y) == Some(false))));
        let far = Coarse::mean(|x, y| inland.get(x, y).unwrap_or(0.0));
        let open = Coarse::from_fn(|_, y| between(&SEA, air::north(y).abs()));
        let season = Coarse::from_fn(|x, y| swing(air::north(y).abs(), far.get(x, y)));
        let still = Coarse::from_fn(|_, y| swing(air::north(y).abs(), 0.0));
        let dry = Coarse::from_fn(|x, y| {
            let far = far.get(x, y);
            between(&CONTINENTAL, air::north(y).abs()).mul_add(far, open.get(x, y))
        });
        // The winds make the currents, and the warm and cold water then changes the winds.
        let blow = |heat: &Coarse<f32>, storms: bool| {
            let cold = Coarse::from_fn(|x, y| -heat.get(x, y));
            both(|sun| {
                // The seasons are opposite on both sides of the equator.
                let side = |y: i16| if air::north(y) < 0.0 { sun } else { -sun };
                let warmth = Coarse::from_fn(|x, y| {
                    let year = heat.get(x, y).mul_add(1.1, dry.get(x, y));
                    season.get(x, y).mul_add(side(y), year)
                });
                let open = Coarse::from_fn(|x, y| still.get(x, y).mul_add(side(y), open.get(x, y)));
                let season = Season {
                    sun,
                    land: &land,
                    height: &relief,
                    warmth: &warmth,
                    open: &open,
                    sea: &cold,
                    seed,
                };
                season.wind(storms, progress)
            })
        };
        let [summer, winter] = blow(&Coarse::new(0.0), false);
        let beach = |x: i16, y: i16| {
            let tile = |v: i16| v.saturating_mul(2).saturating_add(LOW);
            sea.get(tile(x), tile(y)) == Some(false)
        };
        let sea = ocean::currents(&beach, &summer.mean(&winter), &open, progress);
        let (winds, days) = pair(|| blow(&sea.heat, false), || blow(&sea.heat, true));
        let warmth = Coarse::from_fn(|x, y| sea.heat.get(x, y).mul_add(1.1, dry.get(x, y)));
        Self {
            land,
            warmth,
            open,
            season,
            winds,
            days,
            sea,
        }
    }

    pub fn weather(&self, height: &Grid<f32>, seed: u16, progress: &Progress) -> Weather {
        let coarse = Coarse::mean(|x, y| height.get(x, y).unwrap_or(0.0).max(0.0));
        let cold = Coarse::from_fn(|x, y| -self.sea.heat.get(x, y));
        let [july, january] = &self.winds;
        let rain = both(|sun| {
            let wind = if sun > 0.0 { july } else { january };
            let warmth = Coarse::from_fn(|x, y| {
                let side = if air::north(y) < 0.0 { sun } else { -sun };
                self.season.get(x, y).mul_add(side, self.warmth.get(x, y))
            });
            let season = Season {
                sun,
                land: &self.land,
                height: &coarse,
                seed,
                warmth: &warmth,
                open: &self.open,
                sea: &cold,
            };
            let rain = season.rain(wind).spread();
            let (east, south) = (wind.east.spread(), wind.south.spread());
            let rain = Grid::from_fn(|x, y| {
                let (east, south) = (
                    east.get(x, y).unwrap_or(0.0).clamp(-1.0, 1.0),
                    south.get(x, y).unwrap_or(0.0).clamp(-1.0, 1.0),
                );
                // Single slopes are too small for the coarse view.
                let at = |dx: i16, dy: i16| {
                    let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                    height.get(u, v).unwrap_or(0.0).max(0.0)
                };
                let (across, down) = ((at(2, 0) - at(-2, 0)) / 4.0, (at(0, 2) - at(0, -2)) / 4.0);
                let climb = across.mul_add(east, down * south);
                let slope = climb.max(0.0).mul_add(1.6, 1.0) / (-climb).max(0.0).mul_add(2.0, 1.0);
                let clouds = rough(f32::from(x), f32::from(y), 60.0, 4, 6, seed);
                rain.get(x, y).unwrap_or(0.0) * slope * clouds.mul_add(0.45, 1.0).max(0.3)
            });
            blur(&rain, 1)
        });
        let own = self.warmth.spread();
        let warmth = Grid::from_fn(|x, y| {
            let local = rough(f32::from(x), f32::from(y), 50.0, 3, 50, seed);
            local.mul_add(2.6, own.get(x, y).unwrap_or(0.0))
        });
        progress.tell(Step::Rain);
        Weather { warmth, rain }
    }
}

/// From 0 on the equator to 1 at the poles.
pub fn latitude(y: i16) -> f32 {
    f32::from(y).abs() / (f32::from(HIGH) + 1.0)
}

/// How much the air of each place is that of the land, from 0 on the open sea to 1 far inland. The
/// air keeps the nature of the places it comes from: west coasts are mild and east coasts are not.
/// Mountains keep the air of the sea out.
pub fn inland(sea: &Grid<bool>, height: &Grid<f32>) -> Grid<f32> {
    let land = Grid::from_fn(|x, y| f32::from(u8::from(sea.get(x, y) == Some(false))));
    let mut carried = Grid::new(0.0_f32);
    for y in LOW..=HIGH {
        let west = between(&WESTERLY, latitude(y));
        for (east, share) in [(true, west), (false, 1.0 - west)] {
            let mut air = 0.0_f32;
            // The first turn around the planet only prepares the air.
            for turn in 0..2_u8 {
                for step in LOW..=HIGH {
                    let x = if east {
                        step
                    } else {
                        HIGH.saturating_add(LOW).saturating_sub(step)
                    };
                    let own = land.get(x, y).unwrap_or(0.0);
                    let high = height.get(x, y).unwrap_or(0.0).clamp(0.0, 6.0);
                    let speed = if own > 0.5 {
                        GROUND.mul_add(high, GROUND)
                    } else {
                        WATER
                    };
                    air = (own - air).mul_add(speed, air);
                    if turn > 0 {
                        let sum = carried.get(x, y).unwrap_or(0.0);
                        carried.set(x, y, air.mul_add(share, sum));
                    }
                }
            }
        }
    }
    let (near, carried) = (blur(&land, 14), blur(&carried, 4));
    Grid::from_fn(|x, y| {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        get(&near).mul_add(0.35, get(&carried) * 0.65)
    })
}

/// How much warmer the summer is than the whole year, and the winter colder. The sea keeps its
/// warmth, so the seasons are strong far from it.
fn swing(latitude: f32, inland: f32) -> f32 {
    between(&EXTREME, latitude).mul_add(inland, between(&MARITIME, latitude))
}

pub fn season(y: i16, inland: f32) -> f32 {
    swing(latitude(y), inland)
}

pub fn frozen(warmth: f32) -> bool {
    warmth < FREEZING
}

/// Rain that is left for the rivers once the ground has dried, for a year in millimeters. Warm
/// and dry land keeps little.
pub fn runoff(rain: f32, warmth: f32) -> f32 {
    let thirst = warmth.mul_add(38.0, 260.0).max(120.0);
    let kept = rain / (rain + thirst);
    rain * kept * RUNOFF
}

/// Part of the millimeters of a year in the unit of the rivers.
const RUNOFF: f32 = 0.085;

/// Water that a lake loses to the air in a year, on top of the rain that falls on it, in the unit
/// of the rivers. A lake at 10 degrees loses about 80 centimeters.
pub fn evaporation(rain: f32, warmth: f32) -> f32 {
    (warmth.mul_add(40.0, 400.0).max(150.0) - rain).max(0.0) * RUNOFF
}

/// Temperature at a height above the sea.
pub fn cooled(warmth: f32, height: f32) -> f32 {
    height.max(0.0).mul_add(-LAPSE, warmth)
}

/// What decides the biome of a place. The climate of Köppen comes first, and the height, the
/// drainage and the salt then choose among the biomes that it allows.
#[derive(Clone, Copy)]
pub struct Site {
    /// Height in levels.
    pub height: f32,
    /// How easily water sinks into the ground, from 0 to 100.
    pub drainage: f32,
    /// The year at that height.
    pub year: Year,
    pub salt: Salt,
}

impl Site {
    /// Temperature on the scale of Dwarf Fortress.
    fn temperature(&self) -> f32 {
        match self.year.climate() {
            Climate::Tundra | Climate::IceCap => -10.0,
            Climate::Rainforest
            | Climate::Monsoon
            | Climate::Savanna
            | Climate::Desert(true)
            | Climate::Steppe(true) => 90.0,
            Climate::Mild(_, Summer::Short | Summer::Frozen)
            | Climate::Snowy(_, Summer::Short | Summer::Frozen) => 5.0,
            _ => between(&DEGREES, self.year.warmest()),
        }
    }

    /// Rainfall on the scale of Dwarf Fortress. Plants suffer from a dry summer.
    fn rainfall(&self) -> f32 {
        let wet = self.year.rain() / self.year.thirst();
        let wet = match self.year.climate() {
            Climate::Mild(Dry::Summer, _) => (wet * 0.6).max(1.0),
            _ => wet,
        };
        between(&RAINFALL, wet)
    }

    /// Whether the place is tropical. Some places on the way to the tropics have a dry season, and
    /// count when it is dry enough for the given limit.
    fn zone(&self, limit: f32) -> Zone {
        let temperature = self.temperature();
        // Palms do not survive a frosty winter, however hot the summer.
        let mild = self.year.coldest() > 6.0;
        if temperature > 84.0 || (temperature > 74.0 && mild && self.dry_season() < limit) {
            Zone::Tropical
        } else {
            Zone::Temperate
        }
    }

    /// Low where a dry season follows a wet one, and 100 where rain falls all year. Dwarf Fortress
    /// guesses it from the latitude.
    fn dry_season(&self) -> f32 {
        let (summer, winter) = (self.year.summer, self.year.winter);
        (summer.min(winter) / summer.max(winter).max(1.0))
            .mul_add(250.0, -20.0)
            .clamp(0.0, 100.0)
    }

    pub fn ocean(warmth: f32) -> Region {
        // Ice drifts beyond the water that is always frozen.
        Region::Ocean(if warmth < FREEZING + FLOES {
            Water::Arctic
        } else if warmth > HOT {
            Water::Tropical
        } else {
            Water::Temperate
        })
    }

    pub fn lake(&self) -> Region {
        let warm = self.temperature() > 74.0;
        let zone = if warm {
            Zone::Tropical
        } else {
            Zone::Temperate
        };
        Region::Lake(zone, self.salt)
    }

    pub fn mountain(&self) -> Region {
        if self.year.warmth < FROST {
            Region::Snow
        } else {
            Region::Mountain
        }
    }

    /// The biome of dry land. The order and the limits are those of Dwarf Fortress: height, then
    /// cold, then rain and drainage together, then heat and salt.
    pub fn region(&self) -> Region {
        let (rain, drainage) = (self.rainfall(), self.drainage);
        if self.height > MOUNTAIN {
            return self.mountain();
        }
        if self.temperature() < -4.0 {
            // In Dwarf Fortress the drainage alone makes a glacier. Here the summer must also be
            // too cold to melt it.
            let summer = self.year.warmest();
            return if summer < 0.0 || (summer < 4.0 && drainage >= 75.0) {
                Region::Glacier
            } else {
                Region::Tundra
            };
        }
        let zone = self.zone(66.0);
        // Only the sea makes the ground salty enough.
        let salt = if self.salt == Salt::Salty {
            Salt::Salty
        } else {
            Salt::Fresh
        };
        match rain {
            ..10.0 if drainage < 33.0 => Region::SandDesert,
            ..10.0 if drainage < 66.0 => Region::Wasteland,
            ..10.0 => Region::Badlands,
            10.0..20.0 => Region::Grassland(zone),
            20.0..33.0 => Region::Savanna(self.zone(7.0)),
            33.0..66.0 if drainage < 33.0 => Region::Marsh(zone, salt),
            33.0..66.0 => Region::Shrubland(zone),
            _ if drainage < 10.0 && salt == Salt::Salty && zone == Zone::Tropical => {
                Region::Mangrove
            }
            _ if drainage < 33.0 => Region::Swamp(zone, salt),
            _ => self.woods(rain, zone),
        }
    }

    fn woods(&self, rain: f32, zone: Zone) -> Region {
        let temperature = self.temperature();
        match zone {
            Zone::Tropical if rain < 75.0 => Region::Conifers(zone),
            Zone::Tropical if self.dry_season() < 66.0 => Region::DryBroadleaf,
            Zone::Tropical => Region::MoistBroadleaf,
            Zone::Temperate if rain >= 75.0 && temperature > 64.0 => Region::Broadleaf,
            Zone::Temperate if temperature > 9.0 => Region::Conifers(zone),
            Zone::Temperate => Region::Taiga,
        }
    }
}
