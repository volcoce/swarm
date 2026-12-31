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
/// Warmth of the summer that trees need, and below which the ice never melts.
const TREES: f32 = 9.0;
const THAW: f32 = 2.0;
const HOT: f32 = 20.5;
/// Humidity of the air at the edge.
const ENTRY: f32 = 0.55;
/// Share of the missing humidity that the air takes up from each tile of sea, and what is left
/// to it far inland.
const SEA_GAIN: f32 = 0.05;
const INLAND: f32 = 0.35;
const LAND_PULL: f32 = 0.012;
/// How much a warm current adds to what the air takes up.
const STEAM: f32 = 0.6;
/// Share of the wind that goes to a pole or to the equator.
const SLANT: f32 = 0.35;
/// How strongly air that comes down a slope holds its rain.
const DESCENT: f32 = 2.2;
/// Share of its humidity that the air loses to each tile of land, and to each level it climbs.
const DRIZZLE: f32 = 0.012;
const LIFTING: f32 = 0.09;

/// Temperature of the sea below which it stays frozen.
const FREEZING: f32 = -5.4;
/// The currents of an ocean turn in circles. Along the eastern shores of the sea they carry cold
/// water in the subtropics and warm water closer to the poles. Along its western shores it is the
/// other way round. This is the warmth of the eastern shores.
const GYRES: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.12, -0.9),
    (0.32, -1.0),
    (0.46, 0.0),
    (0.6, 1.0),
    (0.8, 0.9),
    (1.0, 0.0),
];
/// Distance over which a shore holds its current, and width of sea that lets it turn freely.
const SHORE: f32 = 36.0;
const OPEN_SEA: f32 = 60.0;
/// Tiles of land in a row that stop a current. It goes around smaller islands.
const BARRIER: i16 = 4;
/// Degrees and rain that the strongest current brings or takes.
const STREAM_HEAT: f32 = 9.0;
const STREAM_RAIN: f32 = 34.0;

/// Degrees that the year far inland stands above the year at sea.
const CONTINENTAL: [(f32, f32); 5] = [
    (0.0, 0.0),
    (0.28, 3.0),
    (0.45, 0.0),
    (0.66, -6.0),
    (1.0, -6.0),
];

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

/// Follows the wind across the planet. The air fills over the sea and empties where it climbs. It
/// holds its rain on the way down, which leaves the far side of the mountains dry.
fn blow(height: &Grid<f32>, sea: &Grid<bool>, current: &Grid<f32>, eastward: bool) -> Grid<f32> {
    let mut fallen = Grid::new(0.0);
    let mut air = Grid::new(ENTRY);
    let ahead = if eastward { 1_i16 } else { -1 };
    for i in LOW..=HIGH {
        // The tiles go from -256 to 255.
        let x = if eastward {
            i
        } else {
            (-1_i16).saturating_sub(i)
        };
        let back = x.saturating_sub(ahead);
        for y in LOW..=HIGH {
            // Wind from the west drifts to the poles, and wind from the east to the equator.
            let beside = y.saturating_sub(if (y < 0) == eastward { -1 } else { 1 });
            let from = |y| air.get(back, y).unwrap_or(ENTRY);
            let mut own = (from(beside) - from(y)).mul_add(SLANT, from(y));
            let at = |x: i16| height.get(x.clamp(LOW, HIGH), y).unwrap_or(0.0);
            let reach = ahead.saturating_mul(2);
            let slope = (at(x.saturating_add(reach)) - at(x.saturating_sub(reach))) / 4.0;
            let (climb, descent) = (slope.max(0.0), (-slope).max(0.0));
            let falls = climb.mul_add(2.5, 1.0) / descent.mul_add(DESCENT, 1.0);
            fallen.set(x, y, falls * own);
            if sea.get(x, y) == Some(true) {
                let gain = current.get(x, y).unwrap_or(0.0).mul_add(STEAM, 1.0) * SEA_GAIN;
                own = (1.0 - own).mul_add(gain, own);
            } else {
                own -= own * climb.mul_add(LIFTING, DRIZZLE);
                own = (INLAND - own).mul_add(LAND_PULL, own);
            }
            air.set(x, y, own);
        }
    }
    fallen
}

/// How far west or east the closest shore of each tile of sea lies.
fn shore(sea: &Grid<bool>, eastward: bool) -> Grid<f32> {
    let mut shore = Grid::new(0.0);
    for y in LOW..=HIGH {
        // Beyond the edge lies the open sea.
        let (mut far, mut land) = (400.0_f32, 0_i16);
        for i in LOW..=HIGH {
            let x = if eastward {
                (-1_i16).saturating_sub(i)
            } else {
                i
            };
            if sea.get(x, y) == Some(true) {
                land = 0;
            } else {
                land = land.saturating_add(1);
            }
            far = if land >= BARRIER { 0.0 } else { far + 1.0 };
            shore.set(x, y, far);
        }
    }
    shore
}

/// Warm and cold currents, from -1 to 1. Their effect fades over the land behind the coast.
pub fn currents(sea: &Grid<bool>) -> Grid<f32> {
    let (west, east) = (shore(sea, false), shore(sea, true));
    let water = Grid::from_fn(|x, y| {
        if sea.get(x, y) != Some(true) {
            return 0.0;
        }
        let (west, east) = (
            west.get(x, y).unwrap_or(SHORE),
            east.get(x, y).unwrap_or(SHORE),
        );
        let hold = |far: f32| (1.0 - far / SHORE).max(0.0);
        let turn = ((west + east) / OPEN_SEA).min(1.0);
        between(&GYRES, latitude(y)) * (hold(east) - hold(west)) * turn
    });
    blur(&blur(&water, 6), 6)
}

/// From -1 where the wind blows to the west to 1 where it blows to the east.
pub fn wind(y: i16) -> f32 {
    between(&WINDS, latitude(y)).mul_add(2.0, -1.0)
}

/// Share of land around each place, from 0 on the open sea to 1 far inland.
pub fn inland(sea: &Grid<bool>) -> Grid<f32> {
    let land = Grid::from_fn(|x, y| f32::from(u8::from(sea.get(x, y) == Some(false))));
    blur(&land, 14)
}

/// How much warmer the summer is than the whole year, and the winter colder. The sea keeps its
/// warmth, so the seasons are strong far from it.
pub fn season(y: i16, inland: f32) -> f32 {
    latitude(y) * inland.mul_add(17.0, 5.0)
}

pub fn frozen(warmth: f32) -> bool {
    warmth < FREEZING
}

pub fn climate(
    height: &Grid<f32>,
    sea: &Grid<bool>,
    current: &Grid<f32>,
    inland: &Grid<f32>,
    seed: u16,
) -> Climate {
    let stream = |x, y| current.get(x, y).unwrap_or(0.0);
    let (west, east) = (
        blow(height, sea, current, true),
        blow(height, sea, current, false),
    );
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
        // Little water rises from a cold current.
        let belt = stream(x, y).mul_add(STREAM_RAIN, belt);
        (mixed.get(x, y).unwrap_or(mean) - mean)
            .mul_add(70.0, belt)
            .clamp(2.0, 100.0)
    });
    let warmth = Grid::from_fn(|x, y| {
        let local = rough(f32::from(x), f32::from(y), 50.0, 3, 50, seed) * 5.0;
        let local = stream(x, y).mul_add(STREAM_HEAT, local);
        let inland = inland.get(x, y).unwrap_or(0.0);
        let local = (inland * inland).mul_add(between(&CONTINENTAL, latitude(y)), local);
        latitude(y).mul_add(-COOLING, WARM + local)
    });
    Climate { warmth, rain }
}

/// Rain that is left for the rivers once the ground has dried. Warm and dry land keeps little.
pub fn runoff(rain: f32, warmth: f32) -> f32 {
    let thirst = warmth.mul_add(1.6, 10.0).clamp(5.0, 60.0);
    let kept = rain / (rain + thirst);
    rain * kept * 1.45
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
    /// How much warmer the summer is.
    pub season: f32,
    pub moisture: f32,
}

impl Site {
    /// Every region has a cause. High or steep ground is bare rock, under snow where it is cold.
    /// Soaked ground is marsh. Elsewhere the temperature and the rain decide.
    pub fn region(&self) -> Region {
        let warmth = cooled(self.warmth, self.height);
        let summer = warmth + self.season;
        let moisture = self.moisture;
        if self.height > MOUNTAIN || self.steep {
            if warmth < FROST {
                Region::Snow
            } else {
                Region::Rocky
            }
        } else if summer < THAW {
            Region::Glacier
        } else if self.beach {
            Region::Beach
        } else if self.soaked && moisture > 50.0 && warmth > 1.0 {
            Region::Marsh
        } else if warmth < COLD {
            if summer < TREES {
                Region::Tundra
            } else if moisture > 40.0 {
                Region::Taiga
            } else {
                Region::Steppe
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
        } else if moisture < 36.0 {
            Region::Steppe
        } else {
            Region::Meadow
        }
    }
}
