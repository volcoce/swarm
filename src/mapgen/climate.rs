//! Temperature, wind and rain. Each has a cause: the latitude, the height, the sea and the
//! mountains that stand in the way of the wind. Latitudes are shares from the equator to a pole, so
//! that they do not depend on the size of the planet.

use super::{
    noise::{Grid, blur, columns, rough},
    water::MOUNTAIN,
};
use crate::world::{HIGH, LOW, Region};

/// Temperature at sea level on the equator, and what is lost on the way to a pole.
const WARM: f32 = 29.0;
const COOLING: f32 = 38.0;
/// Degrees lost with each level of height.
const LAPSE: f32 = 3.2;
/// Temperatures below which bare rock keeps its snow, and at which woods and meadows change.
const FROST: f32 = -8.5;
const COLD: f32 = 3.5;
const HOT: f32 = 20.5;
/// Humidity of the air at the edge.
const ENTRY: f32 = 0.55;
/// Share of the missing humidity that the air takes up from each tile of sea, and what is left
/// to it far inland.
const SEA_GAIN: f32 = 0.05;
const INLAND: f32 = 0.35;
const LAND_PULL: f32 = 0.012;
/// Share of its humidity that the air loses to each tile of land, and to each level it climbs.
const DRIZZLE: f32 = 0.012;
const LIFTING: f32 = 0.09;

/// Bands of rising air, which are wet, and of sinking air, which are dry.
const BELTS: [(f32, f32); 5] = [
    (0.0, 1.0),
    (0.17, -1.0),
    (0.36, -0.1),
    (0.58, 0.5),
    (1.0, -0.5),
];
/// How much of the wind comes from the west. The rest comes from the east.
const WINDS: [(f32, f32); 6] = [
    (0.0, 0.0),
    (0.28, 0.0),
    (0.38, 1.0),
    (0.8, 1.0),
    (0.9, 0.0),
    (1.0, 0.0),
];

pub struct Climate {
    /// Degrees Celsius over the year, at sea level.
    pub warmth: Grid<f32>,
    /// From 0 to 100.
    pub rain: Grid<f32>,
}

/// From 0 on the equator to 1 at the poles.
fn latitude(y: i16) -> f32 {
    f32::from(y).abs() / (f32::from(HIGH) + 1.0)
}

/// The value at a place between known points.
fn between(points: &[(f32, f32)], place: f32) -> f32 {
    points
        .iter()
        .zip(points.iter().skip(1))
        .find(|(_, end)| place <= end.0)
        .map_or(0.0, |(start, end)| {
            let share = (place - start.0) / (end.0 - start.0);
            (end.1 - start.1).mul_add(share, start.1)
        })
}

/// Follows the wind across the planet. The air fills over the sea and empties where it climbs, which
/// leaves the far side of the mountains dry.
fn blow(height: &Grid<f32>, sea: &Grid<bool>, eastward: bool) -> Grid<f32> {
    let mut fallen = Grid::new(0.0);
    for y in LOW..=HIGH {
        let mut air = ENTRY;
        for i in LOW..=HIGH {
            // The tiles go from -256 to 255.
            let x = if eastward {
                i
            } else {
                (-1_i16).saturating_sub(i)
            };
            let ahead = if eastward { 2_i16 } else { -2 };
            let at = |x: i16| height.get(x.clamp(LOW, HIGH), y).unwrap_or(0.0);
            let climb = (at(x.saturating_add(ahead)) - at(x.saturating_sub(ahead))) / 4.0;
            let climb = climb.max(0.0);
            fallen.set(x, y, climb.mul_add(2.5, 1.0) * air);
            if sea.get(x, y) == Some(true) {
                air = (1.0 - air).mul_add(SEA_GAIN, air);
            } else {
                air -= air * climb.mul_add(LIFTING, DRIZZLE);
                air = (INLAND - air).mul_add(LAND_PULL, air);
            }
        }
    }
    fallen
}

pub fn climate(height: &Grid<f32>, sea: &Grid<bool>, seed: u16) -> Climate {
    let (west, east) = (blow(height, sea, true), blow(height, sea, false));
    let mixed = Grid::from_fn(|x, y| {
        let share = between(&WINDS, latitude(y));
        let (west, east) = (west.get(x, y), east.get(x, y));
        (west.unwrap_or(0.0) - east.unwrap_or(0.0)).mul_add(share, east.unwrap_or(0.0))
    });
    let mixed = blur(&mixed, 3);
    let dry_land = || columns().filter(|(x, y)| sea.get(*x, *y) == Some(false));
    let (sum, count) = dry_land()
        .filter_map(|(x, y)| mixed.get(x, y))
        .fold((0.0_f32, 0.0_f32), |(sum, count), v| (sum + v, count + 1.0));
    let mean = sum / count.max(1.0);
    let rain = Grid::from_fn(|x, y| {
        let clouds = rough(f32::from(x), f32::from(y), 60.0, 4, 6, seed) * 34.0;
        let belt = between(&BELTS, latitude(y)).mul_add(14.0, 50.0 + clouds);
        (mixed.get(x, y).unwrap_or(mean) - mean)
            .mul_add(70.0, belt)
            .clamp(2.0, 100.0)
    });
    let warmth = Grid::from_fn(|x, y| {
        let local = rough(f32::from(x), f32::from(y), 50.0, 3, 50, seed) * 5.0;
        latitude(y).mul_add(-COOLING, WARM + local)
    });
    Climate { warmth, rain }
}

/// Temperature at a height above the sea.
pub fn cooled(warmth: f32, height: f32) -> f32 {
    height.max(0.0).mul_add(-LAPSE, warmth)
}

/// What decides the region of a piece of dry land.
pub struct Site {
    /// Height in levels.
    pub height: f32,
    pub steep: bool,
    /// Sand of the sea.
    pub beach: bool,
    /// Low and flat ground that keeps its water.
    pub soaked: bool,
    /// Temperature at sea level.
    pub warmth: f32,
    pub moisture: f32,
}

impl Site {
    /// Every region has a cause. High or steep ground is bare rock, under snow where it is cold.
    /// Soaked ground is marsh. Elsewhere the temperature and the rain decide.
    pub fn region(&self) -> Region {
        let warmth = cooled(self.warmth, self.height);
        let moisture = self.moisture;
        if self.height > MOUNTAIN || self.steep {
            if warmth < FROST {
                Region::Snow
            } else {
                Region::Rocky
            }
        } else if self.beach {
            Region::Beach
        } else if self.soaked && moisture > 50.0 && warmth > 1.0 {
            Region::Marsh
        } else if warmth < COLD {
            if moisture > 50.0 {
                Region::Taiga
            } else {
                Region::Tundra
            }
        } else if warmth > HOT {
            if moisture > 57.0 {
                Region::Jungle
            } else if moisture > 42.0 {
                Region::Savanna
            } else {
                Region::Desert
            }
        } else if moisture > 54.0 {
            Region::Forest
        } else {
            Region::Meadow
        }
    }
}
