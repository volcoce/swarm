//! A whole planet, on a coarse grid. Each of its tiles stands for a square of ground as wide as
//! `TILE` columns. The player picks a place on it, and the relief of that area is then drawn in
//! detail from what the planet says about it.

use super::{
    climate::{Climate, Site, climate, cooled, currents, frozen, inland, runoff, season},
    noise::{Grid, columns, disk, rough},
    plates,
    water::{self, AROUND, SEA, SEA_BED, settle, unsettle},
};
use crate::world::{HIGH, LOW, Province, Region};

/// Columns of an area that one tile of the planet stands for.
pub const TILE: i16 = 32;
/// Half the side of an area, in tiles of the planet.
pub const HALF: i16 = 8;
/// The area must not leave the planet.
pub const LIMIT: i16 = 244;
/// Ground this low is open sea for certain.
const DEEP: f32 = -4.0;
/// Down to this height, the sea is shallow.
const SHELF: f32 = -3.6;
/// The sea is at least this deep, so that small bumps never dry it.
const LEAST_DEPTH: f32 = -2.6;
/// Rain gathered upstream, in tiles, that makes a river worth a place on the map of a planet.
const SPRING: f32 = 24.0;

/// Everything known about one tile.
#[derive(Clone, Copy)]
pub struct Tile {
    pub region: Region,
    pub province: Province,
    /// Height in levels.
    pub height: f32,
    pub river: bool,
    pub lake: bool,
}

pub struct Planet {
    pub seed: u16,
    /// Height of the ground before it is settled, and of the bed of the sea.
    pub ground: Grid<f32>,
    /// Height of the water where there is some, and of the ground elsewhere.
    pub surface: Grid<f32>,
    pub sharp: Grid<f32>,
    pub sea: Grid<bool>,
    pub lake: Grid<bool>,
    pub river: Grid<bool>,
    /// Rain gathered from upstream, in tiles.
    pub flow: Grid<f32>,
    pub outlet: Grid<(i16, i16)>,
    /// Temperature at sea level, and rain from 0 to 100.
    pub warmth: Grid<f32>,
    pub rain: Grid<f32>,
    pub province: Grid<Province>,
    /// Cold and warm currents of the sea, from -1 to 1.
    pub current: Grid<f32>,
    /// How far the summer and the winter go from the mean temperature of the year.
    pub season: Grid<f32>,
    /// Rain that reaches the rivers.
    pub runoff: Grid<f32>,
    /// The number of the plate below.
    pub plate: Grid<u8>,
    region: Grid<Region>,
}

/// How easily water sinks into the ground, from 0 to 100, at a column of the planet.
pub fn drainage(x: i16, y: i16, seed: u16) -> f32 {
    rough(f32::from(x), f32::from(y), 130.0, 3, 5, seed)
        .mul_add(75.0, 50.0)
        .clamp(0.0, 100.0)
}

impl Planet {
    pub fn new(seed: u16) -> Self {
        let plates = plates::draw(seed);
        let bed = Grid::from_fn(|x, y| {
            let lift = plates.lift.get(x, y).unwrap_or(0.0);
            let sharp = plates.sharp.get(x, y).unwrap_or(0.0);
            let (x, y) = (f32::from(x), f32::from(y));
            let plain = rough(x, y, 70.0, 5, 3, seed).mul_add(3.6, 1.0 + lift);
            // The zero lines of the noise become the ridges of young mountains.
            let crest = rough(x, y, 11.0, 2, 47, seed)
                .abs()
                .mul_add(-3.6, 1.0)
                .max(-0.8);
            (crest * sharp).mul_add(1.8, plain)
        });
        let deep = |x, y| bed.get(x, y).is_some_and(|h| h < DEEP);
        let sea = water::flood(&bed, deep);
        let is_sea = |x, y| sea.get(x, y) == Some(true);
        let height = Grid::from_fn(|x, y| {
            if is_sea(x, y) {
                SEA
            } else {
                settle(bed.get(x, y).unwrap_or(0.0))
            }
        });
        let current = currents(&sea);
        let inland = inland(&sea);
        let left = |climate: &Climate| {
            Grid::from_fn(|x, y| {
                let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
                runoff(get(&climate.rain), get(&climate.warmth))
            })
        };
        let before = left(&climate(&height, &sea, &current, &inland, seed));
        // Small bumps make the rivers wind instead of running side by side down even slopes.
        let bump = |x, y| rough(f32::from(x), f32::from(y), 9.0, 2, 34, seed) * 0.9;
        let height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if is_sea(x, y) { own } else { own + bump(x, y) }
        });
        let height = water::erode(height, &before, &sea);
        let drain = water::drain(&height, &before, &sea);
        let river = water::rivers(&height, &drain, SPRING);
        let lake = water::lakes(&height, &drain, &river, 0.55);
        // The wind meets the mountains as erosion left them.
        let after = climate(&drain.filled, &sea, &current, &inland, seed);
        let ground = Grid::from_fn(|x, y| {
            if is_sea(x, y) {
                bed.get(x, y).unwrap_or(0.0).min(LEAST_DEPTH)
            } else {
                unsettle(drain.filled.get(x, y).unwrap_or(0.0))
            }
        });
        let mut planet = Self {
            seed,
            season: Grid::from_fn(|x, y| season(y, inland.get(x, y).unwrap_or(0.0))),
            runoff: left(&after),
            current,
            plate: plates.plate,
            ground,
            surface: drain.filled,
            sharp: plates.sharp,
            sea,
            lake,
            river,
            flow: drain.flow,
            outlet: drain.outlet,
            warmth: after.warmth,
            rain: after.rain,
            province: plates.province,
            region: Grid::new(Region::Sea),
        };
        planet.region = Grid::from_fn(|x, y| planet.judge(x, y));
        planet
    }

    fn judge(&self, x: i16, y: i16) -> Region {
        let ground = self.ground.get(x, y).unwrap_or(0.0);
        if self.sea.get(x, y) == Some(true) {
            return if frozen(self.warmth.get(x, y).unwrap_or(0.0)) {
                Region::Ice
            } else if ground > SHELF {
                Region::Shallows
            } else {
                Region::Sea
            };
        }
        let height = self.surface.get(x, y).unwrap_or(0.0);
        let close = |grid: &Grid<bool>| {
            AROUND.iter().any(|(dx, dy)| {
                grid.get(x.saturating_add(*dx), y.saturating_add(*dy)) == Some(true)
            })
        };
        let wet = close(&self.river) || close(&self.lake);
        let sour = drainage(x.saturating_mul(TILE), y.saturating_mul(TILE), self.seed) < 50.0;
        Site {
            height,
            steep: false,
            beach: false,
            soaked: height < 0.8 && wet && sour,
            warmth: self.warmth.get(x, y).unwrap_or(0.0),
            season: self.season.get(x, y).unwrap_or(0.0),
            moisture: self.rain.get(x, y).unwrap_or(0.0) + if wet { 6.0 } else { 0.0 },
        }
        .region()
    }

    pub fn tile(&self, x: i16, y: i16) -> Option<Tile> {
        Some(Tile {
            region: self.region.get(x, y)?,
            province: self.province.get(x, y)?,
            height: self.surface.get(x, y)?,
            river: self.river.get(x, y)?,
            lake: self.lake.get(x, y)?,
        })
    }

    /// The tiles of the area around a place.
    pub fn area(&self, (x, y): (i16, i16)) -> impl Iterator<Item = Tile> + '_ {
        let span = HALF.saturating_neg()..HALF;
        span.clone().flat_map(move |dy| {
            span.clone()
                .filter_map(move |dx| self.tile(x.saturating_add(dx), y.saturating_add(dy)))
        })
    }

    /// Mean temperature and rain on the ground around a place.
    pub fn weather(&self, (x, y): (i16, i16)) -> (f32, f32) {
        let mut sum = (0.0_f32, 0.0_f32, 0.0_f32);
        for (u, v, _) in disk(x, y, HALF) {
            if let (Some(warmth), Some(rain), Some(height)) = (
                self.warmth.get(u, v),
                self.rain.get(u, v),
                self.surface.get(u, v),
            ) {
                sum = (sum.0 + cooled(warmth, height), sum.1 + rain, sum.2 + 1.0);
            }
        }
        (sum.0 / sum.2.max(1.0), sum.1 / sum.2.max(1.0))
    }

    /// Whether there is enough land around a place to play there.
    pub fn habitable(&self, place: (i16, i16)) -> bool {
        let dry = self.area(place).filter(|t| !t.region.salt() && !t.lake);
        let middle = disk(place.0, place.1, 2)
            .all(|(x, y, _)| self.tile(x, y).is_some_and(|t| !t.region.salt() && !t.lake));
        middle && dry.count() >= 90
    }

    /// A mild place with some of everything, for those who do not want to choose.
    pub fn suggest(&self) -> (i16, i16) {
        let score = |place: (i16, i16)| {
            let share = |test: &dyn Fn(Tile) -> bool, most: f32| {
                let count = self.area(place).filter(|t| test(*t)).count();
                (f32::from(u8::try_from(count).unwrap_or(u8::MAX)) / 256.0).min(most) / most
            };
            let woods = share(&|t| t.region == Region::Forest, 0.2);
            let fields = share(&|t| t.region == Region::Meadow, 0.3);
            let peak = |t: Tile| matches!(t.region, Region::Rocky | Region::Snow);
            // Some mountains, but no more than a quarter of the area.
            let peaks = (share(&peak, 1.0) - 0.25)
                .max(0.0)
                .mul_add(-4.0, share(&peak, 0.14));
            let coast = share(&|t| t.region.salt(), 0.08);
            let water = share(&|t| t.river || t.lake, 0.06);
            // The start is near the middle, and its cave needs rock with coal and iron.
            let middle = |test: &dyn Fn(Tile) -> bool| {
                let tiles = disk(place.0, place.1, 4).filter_map(|(x, y, _)| self.tile(x, y));
                f32::from(u8::try_from(tiles.filter(|t| test(*t)).count()).unwrap_or(0))
            };
            let seabed = middle(&|t| t.province == Province::Basin && !t.region.salt());
            let seabed = (seabed / middle(&|_| true).max(1.0) / 0.6).min(1.0);
            // A place that lacks one of them loses much of its value. The sea matters less.
            [
                woods,
                fields,
                peaks,
                water,
                seabed,
                coast.mul_add(0.92, 0.08),
            ]
            .into_iter()
            .map(|part: f32| part.max(0.0) + 0.05)
            .product::<f32>()
                * if (7.0..18.0).contains(&self.weather(place).0) {
                    1.0
                } else {
                    0.4
                }
        };
        let range = || {
            (LOW..=HIGH)
                .filter(|v| v.rem_euclid(6) == 0)
                .filter(|v| v.abs() <= LIMIT)
        };
        range()
            .flat_map(|y| range().map(move |x| (x, y)))
            .filter(|(x, y)| {
                let tile = self.tile(*x, *y);
                tile.is_some_and(|t| matches!(t.region, Region::Meadow | Region::Forest))
                    && self.habitable((*x, *y))
            })
            .map(|place| (score(place), place))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            .or_else(|| {
                // A planet without a mild place still has land.
                let mut land = columns().filter(|(x, y)| x.abs() <= LIMIT && y.abs() <= LIMIT);
                land.find(|place| self.habitable(*place)).map(|p| (0.0, p))
            })
            .map_or((0, 0), |(_, place)| place)
    }

    /// Whether the sea covers ground of this height if it can reach it.
    pub fn drowned(ground: f32) -> bool {
        ground < SEA_BED
    }

    pub fn shallow(ground: f32) -> bool {
        ground > SHELF
    }
}
