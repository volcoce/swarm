//! Temperature, rain and climate of each tile, and the biomes that follow from them. Latitudes are
//! shares from the equator to a pole, so that they do not depend on the size of the planet.

use super::{
    air::{self, Season, Wind},
    coarse::Coarse,
    koppen::{Climate, Dry, Summer, Year},
    noise::{Grid, blur, rough},
    ocean::{self, Currents},
    tables::between,
    water::MOUNTAIN,
};
use crate::{
    region::{Region, Salt, Water, Zone},
    world::HIGH,
};

/// Temperature of the sea over the year, by latitude.
const SEA: [(f32, f32); 10] = [
    (0.0, 27.5),
    (0.11, 27.3),
    (0.22, 25.3),
    (0.33, 21.0),
    (0.44, 15.5),
    (0.55, 9.0),
    (0.66, 3.0),
    (0.77, -3.0),
    (0.88, -10.0),
    (1.0, -18.0),
];
/// Degrees that the year far inland stands above the year at sea.
const CONTINENTAL: [(f32, f32); 5] = [
    (0.0, 0.5),
    (0.28, 3.0),
    (0.45, 0.0),
    (0.66, -6.0),
    (1.0, -10.0),
];
/// Degrees lost with each level of height.
const LAPSE: f32 = 3.2;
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

/// 1 in the northern summer, and -1 in the northern winter.
const SUNS: [f32; 2] = [1.0, -1.0];

impl Air {
    pub fn over(sea: &Grid<bool>, inland: &Grid<f32>) -> Self {
        let land = Coarse::mean(|x, y| f32::from(u8::from(sea.get(x, y) == Some(false))));
        let far = Coarse::mean(|x, y| inland.get(x, y).unwrap_or(0.0));
        let open = Coarse::from_fn(|_, y| between(&SEA, air::north(y).abs()));
        let season = Coarse::from_fn(|x, y| swing(air::north(y).abs(), far.get(x, y)));
        let still = Coarse::from_fn(|_, y| swing(air::north(y).abs(), 0.0));
        let dry = Coarse::from_fn(|x, y| {
            let far = far.get(x, y);
            between(&CONTINENTAL, air::north(y).abs()).mul_add(far * far, open.get(x, y))
        });
        let winds = SUNS.map(|sun| {
            // The seasons are opposite on both sides of the equator.
            let shift = |swing: &Coarse<f32>, y: i16, x| {
                let side = if air::north(y) < 0.0 { sun } else { -sun };
                swing.get(x, y) * side
            };
            let warmth = Coarse::from_fn(|x, y| dry.get(x, y) + shift(&season, y, x));
            let open = Coarse::from_fn(|x, y| open.get(x, y) + shift(&still, y, x));
            Season {
                sun,
                land: &land,
                warmth: &warmth,
                open: &open,
            }
            .wind()
        });
        let [summer, winter] = &winds;
        let sea = ocean::currents(&land, &summer.mean(winter), &open);
        let warmth = Coarse::from_fn(|x, y| sea.heat.get(x, y).mul_add(1.1, dry.get(x, y)));
        Self {
            land,
            warmth,
            open,
            season,
            winds,
            sea,
        }
    }

    pub fn weather(&self, height: &Grid<f32>, seed: u16) -> Weather {
        let coarse = Coarse::mean(|x, y| height.get(x, y).unwrap_or(0.0).max(0.0));
        let mut rains = SUNS.iter().zip(&self.winds).map(|(sun, wind)| {
            let warmth = Coarse::from_fn(|x, y| {
                let side = if air::north(y) < 0.0 { *sun } else { -*sun };
                self.season.get(x, y).mul_add(side, self.warmth.get(x, y))
            });
            let season = Season {
                sun: *sun,
                land: &self.land,
                warmth: &warmth,
                open: &self.open,
            };
            let rain = season.rain(wind, &coarse).spread();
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
        let first = rains.next();
        let rain = [first, rains.next()].map(|r| r.unwrap_or_else(|| Grid::new(0.0)));
        let own = self.warmth.spread();
        let warmth = Grid::from_fn(|x, y| {
            let local = rough(f32::from(x), f32::from(y), 50.0, 3, 50, seed);
            local.mul_add(2.6, own.get(x, y).unwrap_or(0.0))
        });
        Weather { warmth, rain }
    }
}

/// From 0 on the equator to 1 at the poles.
pub fn latitude(y: i16) -> f32 {
    f32::from(y).abs() / (f32::from(HIGH) + 1.0)
}

/// Share of land around each place, from 0 on the open sea to 1 far inland.
pub fn inland(sea: &Grid<bool>) -> Grid<f32> {
    let land = Grid::from_fn(|x, y| f32::from(u8::from(sea.get(x, y) == Some(false))));
    blur(&land, 14)
}

/// How much warmer the summer is than the whole year, and the winter colder. The sea keeps its
/// warmth, so the seasons are strong far from it.
fn swing(latitude: f32, inland: f32) -> f32 {
    latitude * inland.mul_add(26.0, 5.5)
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
    rain * kept * 0.085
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
