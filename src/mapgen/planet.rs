//! A whole planet, on a coarse grid. Each of its tiles stands for a square of ground as wide as
//! `TILE` columns. The player picks a place on it, and the relief of that area is then drawn in
//! detail from what the planet says about it.

use super::{
    ages::{self, Worn},
    climate::{
        Air, FLOES, Site, Weather, cooled, evaporation, frozen, inland, latitude, runoff, season,
    },
    country::Countries,
    earth,
    globe::Globe,
    koppen::{Climate, Year},
    land::{Land, Tiles, soft},
    noise::{Grid, HIGH, LOW, column, columns, disk, rough},
    plates::{self, Plates},
    realms,
    scene::LEVEL,
    scene::TILE,
    soil::Ground,
    water::{self, Drain, SEA, SEA_BED, Waters, settle, unsettle},
};
use crate::{
    progress::{Progress, Step},
    region::{Region, Salt, Water, Zone},
    world::Province,
};

/// Half the side of a region, in tiles of the planet.
pub const HALF: i16 = 2;
/// Half the side of the country around a good place to live.
const COUNTRY: i16 = 8;
/// The area must not leave the planet.
pub const LIMIT: i16 = 244;
/// Ground this low is open sea for certain.
const DEEP: f32 = -4.0;
/// The sea is at least this deep, so that small bumps never dry it.
const LEAST_DEPTH: f32 = -2.6;
/// Rain gathered upstream, in tiles, that makes a river worth a place on the map of a planet.
const SPRING: f32 = 24.0;
/// Height, in levels, up to which a lake next to the sea is a lagoon.
const LAGOON: f32 = 0.1;
/// Height, in levels, of the ground where the rivers rise.
const HIGHLAND: f32 = 1.2;

/// How much better the ground drains with each level of height.
pub const RUN: f32 = 7.0;

/// Everything known about one tile.
#[derive(Clone, Copy, Debug)]
pub struct Tile {
    pub region: Region,
    pub province: Province,
    /// Height in levels.
    pub height: f32,
    pub river: bool,
    pub lake: bool,
    /// Sea that stays frozen.
    pub ice: bool,
}

pub struct Planet {
    pub seed: u16,
    /// Whether this is the Earth.
    pub real: bool,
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
    /// Temperature at sea level, and millimeters of rain in a month of the northern summer and of
    /// the northern winter.
    pub warmth: Grid<f32>,
    pub rains: [Grid<f32>; 2],
    pub province: Grid<Province>,
    /// Winds and currents.
    pub air: Air,
    climate: Grid<Climate>,
    /// How far the summer and the winter go from the mean temperature of the year.
    pub season: Grid<f32>,
    /// Rain that reaches the rivers.
    pub runoff: Grid<f32>,
    /// What the rivers have laid down over the ages, in levels.
    pub silt: Grid<f32>,
    /// How easily water sinks into the ground, from 0 to 100.
    pub drainage: Grid<f32>,
    salt: Grid<Salt>,
    /// The number of the plate below.
    pub plate: Grid<u8>,
    /// The way of each plate, east and south.
    pub drift: Vec<(f32, f32)>,
    /// The ground at any place, for all maps.
    pub land: Land,
    region: Grid<Region>,
    /// The part of the world that the plants come from.
    realm: Grid<u8>,
    pub countries: Countries,
}

/// Rain that reaches the rivers in a year.
fn left(weather: &Weather) -> Grid<f32> {
    let [summer, winter] = &weather.rain;
    Grid::from_fn(|x, y| {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        runoff((get(summer) + get(winter)) * 6.0, get(&weather.warmth))
    })
}

/// How much water the air takes from a lake on each tile.
fn drying(weather: &Weather, height: &Grid<f32>) -> Grid<f32> {
    let [summer, winter] = &weather.rain;
    Grid::from_fn(|x, y| {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        let warmth = cooled(get(&weather.warmth), get(height));
        evaporation((get(summer) + get(winter)) * 6.0, warmth)
    })
}

/// The tiles of a planet before and after the deltas.
struct Grown {
    sea: Grid<bool>,
    river: Grid<bool>,
    surface: Grid<f32>,
    flow: Grid<f32>,
    outlet: Grid<(i16, i16)>,
    ground: Grid<f32>,
}

impl Grown {
    /// The tiles of the sea that the deltas cover are land from now on. The rivers go on through
    /// them, each time to the deepest sea beside them.
    fn with(mut self, land: &Land, depth: &Grid<f32>) -> Self {
        let inside = |x: i16, y: i16| land.delta(f32::from(x), f32::from(y)) > 0.1;
        let dry = Grid::from_fn(|x, y| self.sea.get(x, y) == Some(true) && inside(x, y));
        let new: Vec<_> = columns()
            .filter(|(x, y)| dry.get(*x, *y) == Some(true))
            .collect();
        for (x, y) in new.iter().copied() {
            self.sea.set(x, y, false);
            self.surface.set(x, y, SEA * 0.95);
            self.ground.set(x, y, SEA_BED);
        }
        let mouths: Vec<_> = columns()
            .filter(|(x, y)| self.river.get(*x, *y) == Some(true))
            .filter_map(|(x, y)| Some((self.outlet.get(x, y)?, self.flow.get(x, y)?)))
            .filter(|((x, y), _)| dry.get(*x, *y) == Some(true))
            .collect();
        let deep = |at: &(i16, i16)| depth.get(at.0, at.1).unwrap_or(0.0);
        for (mut here, water) in mouths {
            while dry.get(here.0, here.1) == Some(true) {
                let known = self.river.get(here.0, here.1) == Some(true);
                let more = if known { water } else { 0.0 };
                let own = self.flow.get(here.0, here.1).unwrap_or(0.0);
                self.flow.set(here.0, here.1, own.max(water + more));
                if known {
                    break;
                }
                self.river.set(here.0, here.1, true);
                let beside = disk(here.0, here.1, 1).map(|(x, y, _)| (x, y));
                let next = beside
                    .filter(|at| *at != here)
                    .filter(|(x, y)| {
                        self.sea.get(*x, *y) == Some(true)
                            || (dry.get(*x, *y) == Some(true)
                                && self.river.get(*x, *y) != Some(true))
                    })
                    .min_by(|a, b| deep(a).total_cmp(&deep(b)).then(a.cmp(b)));
                let Some(next) = next else {
                    break;
                };
                self.outlet.set(here.0, here.1, next);
                here = next;
            }
        }
        self
    }
}

/// How easily the rivers wear a rock down, 1 for the hardest.
const fn softness(rock: Province) -> f32 {
    match rock {
        Province::Basin => 3.0,
        Province::Belt => 1.6,
        Province::Lava => 1.3,
        Province::Shield => 1.0,
    }
}

/// How much mud each rock gives, for the formula of the load of a river.
const fn crumbling(rock: Province) -> f32 {
    match rock {
        Province::Basin => 2.0,
        Province::Belt | Province::Lava => 1.0,
        Province::Shield => 0.5,
    }
}

/// The ground after the rivers have worked for a long time.
fn aged(
    height: Grid<f32>,
    (runoff, weather): (&Grid<f32>, &Weather),
    sea: &Grid<bool>,
    (plates, real): (&Plates, bool),
    progress: &Progress,
) -> Worn {
    if real {
        // The Earth has already gone through its ages.
        for _ in 0..ages::STEPS {
            progress.tell(Step::Ages);
        }
        return Worn {
            height: water::erode(height, runoff, sea),
            silt: Grid::new(0.0),
        };
    }
    let soft = Grid::from_fn(|x, y| {
        let rock = plates.province.get(x, y).unwrap_or(Province::Basin);
        softness(rock) * plates.sharp.get(x, y).unwrap_or(0.0).mul_add(3.0, 1.0)
    });
    let [summer, winter] = &weather.rain;
    let green = Grid::from_fn(|x, y| {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        let warmth = cooled(get(&weather.warmth), get(&height));
        let rain = (get(summer) + get(winter)) * 6.0;
        (rain / 900.0).min(1.0) * ((warmth + 8.0) / 14.0).clamp(0.0, 1.0)
    });
    ages::wear(height, runoff, sea, (&soft, &green), progress)
}

/// Meters from the top of the sea down to its bed.
fn depths(ground: &Grid<f32>) -> Grid<f32> {
    Grid::from_fn(|x, y| {
        let bed = ground.get(x, y).unwrap_or(0.0);
        ((bed + 1.8) * LEVEL).min(-150.0)
    })
}

/// The rivers and the lakes of a planet.
fn running(
    height: Grid<f32>,
    (runoff, loss): (&Grid<f32>, &Grid<f32>),
    sea: &Grid<bool>,
    globe: Option<&Globe>,
) -> Waters {
    water::gather(height, runoff, loss, sea, |height, drain| {
        let river = water::great_rivers(drain, SPRING, HIGHLAND);
        let lake = water::lakes(height, drain, &river, 0.55);
        // On the Earth, only the lakes that are there.
        let lake = match globe {
            Some(globe) => Grid::from_fn(|x, y| {
                lake.get(x, y) == Some(true) && Land::flooded(globe, x, y) > 0.15
            }),
            None => lake,
        };
        (river, lake)
    })
}

/// Square kilometers of the delta that the river of each tile would build.
fn deltas(
    drain: &Drain,
    weather: &Weather,
    province: &Grid<Province>,
    wide: impl Fn(i16) -> f32,
) -> Grid<f32> {
    let soft = Grid::from_fn(|x, y| crumbling(province.get(x, y).unwrap_or(Province::Basin)));
    let warmth = Grid::from_fn(|x, y| {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        cooled(get(&weather.warmth), get(&drain.filled))
    });
    let loads = ages::loads(drain, &warmth, &soft, wide);
    Grid::from_fn(|x, y| ages::delta(loads.get(x, y).unwrap_or(0.0)))
}

/// Small bumps make the rivers wind instead of running side by side down even slopes.
fn bumped(height: &Grid<f32>, sea: &Grid<bool>, seed: u16) -> Grid<f32> {
    let bump = |x, y| rough(f32::from(x), f32::from(y), 9.0, 2, 34, seed) * 0.9;
    Grid::from_fn(|x, y| {
        let own = height.get(x, y).unwrap_or(0.0);
        if sea.get(x, y) == Some(true) {
            own
        } else {
            own + bump(x, y)
        }
    })
}

/// Small hills send the rivers to each other, or they would run side by side to the sea.
fn hills(height: &Grid<f32>, sea: &Grid<bool>, seed: u16) -> Grid<f32> {
    Grid::from_fn(|x, y| {
        let own = height.get(x, y).unwrap_or(0.0);
        if sea.get(x, y) == Some(true) {
            return own;
        }
        let climb = disk(x, y, 1)
            .filter_map(|(u, v, _)| height.get(u, v))
            .map(|h| (h.max(0.0) - own.max(0.0)).abs())
            .fold(0.0, f32::max);
        let much = climb.min(1.0).mul_add(1.5, 0.12);
        rough(f32::from(x), f32::from(y), 5.5, 2, 35, seed).mul_add(much, own)
    })
}

/// The sea makes the ground next to it salty. A lake is salty if no river leaves it, and brackish
/// if it is a lagoon, next to the sea and hardly higher. All others are fresh.
fn salinity(sea: &Grid<bool>, waters: &Waters) -> Grid<Salt> {
    let close = |x, y, reach| disk(x, y, reach).any(|(u, v, _)| sea.get(u, v) == Some(true));
    let mut salt = Grid::from_fn(|x, y| {
        let own = |(u, v, _): (i16, i16, f32)| waters.closed.get(u, v) == Some(true);
        if close(x, y, 1) || disk(x, y, 1).any(own) {
            Salt::Salty
        } else {
            Salt::Fresh
        }
    });
    // The water of a lake is the same everywhere.
    let mut seen = Grid::new(false);
    for place in columns() {
        let lake = water::patch(&waters.lake, &mut seen, place);
        let shut = lake
            .iter()
            .any(|(x, y)| waters.closed.get(*x, *y) == Some(true));
        let lagoon = lake.iter().any(|(x, y)| {
            close(*x, *y, 1) && waters.drain.filled.get(*x, *y).is_some_and(|h| h < LAGOON)
        });
        let kind = if shut {
            Salt::Salty
        } else if lagoon {
            Salt::Brackish
        } else {
            Salt::Fresh
        };
        for (x, y) in lake {
            salt.set(x, y, kind);
        }
    }
    salt
}

/// The ground of a planet before the rivers.
pub struct Shape {
    pub plates: Plates,
    /// Height of the ground before it is settled, also under the sea.
    pub bed: Grid<f32>,
    pub sea: Grid<bool>,
    pub height: Grid<f32>,
    /// The relief in detail, where it is known.
    pub globe: Option<Globe>,
}

impl Shape {
    fn draw(seed: u16) -> Self {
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
        Self {
            globe: None,
            plates,
            bed,
            sea,
            height,
        }
    }
}

impl Planet {
    pub fn new(seed: u16, progress: &Progress) -> Self {
        Self::form(seed, Shape::draw(seed), false, progress)
    }

    /// The real Earth, with the climate that our rules give it.
    pub fn earth(progress: &Progress) -> Option<Self> {
        Some(Self::form(0, earth::shape()?, true, progress))
    }

    fn form(seed: u16, shape: Shape, real: bool, progress: &Progress) -> Self {
        progress.tell(Step::Shape);
        let Shape {
            plates,
            bed,
            sea,
            height,
            globe,
        } = shape;
        let is_sea = |x, y| sea.get(x, y) == Some(true);
        let inland = inland(&sea, &height);
        let air = Air::over(&sea, &height, &inland, seed, progress);
        let first = air.weather(&height, seed, progress);
        let before = left(&first);
        let height = bumped(&height, &sea, seed);
        let Worn { height, silt } =
            aged(height, (&before, &first), &sea, (&plates, real), progress);
        let height = hills(&height, &sea, seed);
        let loss = drying(&first, &height);
        let waters = running(height, (&before, &loss), &sea, globe.as_ref());
        let salt = salinity(&sea, &waters);
        progress.tell(Step::Rivers);
        let Waters {
            drain, river, lake, ..
        } = waters;
        // The wind meets the mountains as erosion left them.
        let after = air.weather(&drain.filled, seed, progress);
        let ground = Grid::from_fn(|x, y| {
            if is_sea(x, y) {
                bed.get(x, y).unwrap_or(0.0).min(LEAST_DEPTH)
            } else {
                unsettle(drain.filled.get(x, y).unwrap_or(0.0))
            }
        });
        let depth = depths(&ground);
        let side = TILE / 1_000.0;
        let delta = deltas(&drain, &after, &plates.province, |_| side * side);
        let land = Land::of(Tiles {
            silt: &silt,
            delta: &delta,
            seed,
            sea: &sea,
            lake: &lake,
            river: &river,
            outlet: &drain.outlet,
            flow: &drain.flow,
            surface: &drain.filled,
            bed: &depth,
            sharp: &plates.sharp,
            globe,
        });
        let grown = Grown {
            sea,
            river,
            surface: drain.filled,
            flow: drain.flow,
            outlet: drain.outlet,
            ground,
        };
        let Grown {
            sea,
            river,
            surface,
            flow,
            outlet,
            ground,
        } = grown.with(&land, &depth);
        let mut planet = Self {
            seed,
            land,
            real,
            season: Grid::from_fn(|x, y| season(y, inland.get(x, y).unwrap_or(0.0))),
            runoff: left(&after),
            silt,
            drainage: Grid::new(0.0),
            salt,
            air,
            climate: Grid::new(Climate::Tundra),
            plate: plates.plate,
            drift: plates.drift,
            ground,
            surface,
            sharp: plates.sharp,
            sea,
            lake,
            river,
            flow,
            outlet,
            warmth: after.warmth,
            rains: after.rain,
            province: plates.province,
            region: Grid::new(Region::Ocean(Water::Temperate)),
            realm: Grid::new(0),
            countries: Countries::default(),
        };
        planet.drainage = Grid::from_fn(|x, y| planet.soil(x, y));
        planet.climate = Grid::from_fn(|x, y| planet.year(x, y).climate());
        planet.region = Grid::from_fn(|x, y| planet.judge(x, y));
        planet.realm = realms::draw(&planet);
        progress.tell(Step::Biomes);
        planet
    }

    /// The year of a tile, at its own height.
    pub fn year(&self, x: i16, y: i16) -> Year {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        let [summer, winter] = self.halves(y);
        Year {
            warmth: cooled(get(&self.warmth), get(&self.surface)),
            season: get(&self.season),
            summer: get(summer),
            winter: get(winter),
        }
    }

    /// The year at any place, for a height in levels.
    pub fn year_at(&self, x: f32, y: f32, height: f32) -> Year {
        let (x, y) = self.land.stray(x, y);
        let [summer, winter] = self.halves(if y < 0.0 { -1 } else { 0 });
        Year {
            warmth: cooled(soft(&self.warmth, x, y), height),
            season: soft(&self.season, x, y),
            summer: soft(summer, x, y),
            winter: soft(winter, x, y),
        }
    }

    /// The parts of the world whose plants have reached a place. They mix where two of them meet.
    pub fn lands(&self, x: f32, y: f32) -> u8 {
        let (x, y) = self.land.stray(x, y);
        [(-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4), (0.4, 0.4)]
            .into_iter()
            .filter_map(|(u, v)| self.realm.get(column(x + u)?, column(y + v)?))
            .fold(0, |all, land| all | land)
    }

    /// Temperature of the sea in its warm season, where a place lies close to it and far enough from
    /// the equator for a cyclone to turn.
    pub fn hot_sea(&self, (x, y): (i16, i16)) -> Option<f32> {
        if !(0.06..0.4).contains(&latitude(y)) {
            return None;
        }
        disk(x, y, 3)
            .filter(|(u, v, _)| self.sea.get(*u, *v) == Some(true))
            .filter_map(|(u, v, _)| Some(self.warmth.get(u, v)? + season(v, 0.0)))
            .max_by(f32::total_cmp)
    }

    /// The year over all the ground that the largest river close to a place comes from. The
    /// seasons are those of the place, even where the river comes from across the equator.
    pub fn upstream(&self, (x, y): (i16, i16)) -> Option<Year> {
        let water = |u: i16, v: i16| self.flow.get(u, v).unwrap_or(0.0);
        let mouth = disk(x, y, 1)
            .filter(|(u, v, _)| self.river.get(*u, *v) == Some(true))
            .max_by(|a, b| water(a.0, a.1).total_cmp(&water(b.0, b.1)))?;
        let mut found = vec![(mouth.0, mouth.1)];
        let (mut sum, mut next) = ([0.0_f32; 5], 0_usize);
        while let Some((u, v)) = found.get(next).copied() {
            next = next.saturating_add(1);
            let own = self.year(u, v);
            let side = if (v < 0) == (y < 0) { 1.0 } else { -1.0 };
            let [summer, winter] = self.halves(y);
            let rain = |grid: &Grid<f32>| grid.get(u, v).unwrap_or(0.0);
            // Dry ground sends nothing down the river.
            let share = self.runoff.get(u, v).unwrap_or(0.0).max(0.001);
            let parts = [
                own.warmth,
                own.season * side,
                rain(summer),
                rain(winter),
                1.0,
            ];
            for (sum, part) in sum.iter_mut().zip(parts) {
                *sum = part.mul_add(share, *sum);
            }
            for (a, b, _) in disk(u, v, 1) {
                if (a, b) != (u, v) && self.outlet.get(a, b) == Some((u, v)) {
                    found.push((a, b));
                }
            }
        }
        let [warmth, season, summer, winter, whole] = sum;
        Some(Year {
            warmth: warmth / whole,
            season: season / whole,
            summer: summer / whole,
            winter: winter / whole,
        })
    }

    /// The biome of dry ground at any place, for its height in meters and its slope.
    pub fn biome_at(&self, (x, y): (f32, f32), height: f32, slope: f32) -> Region {
        let level = height / LEVEL;
        let drain = level.mul_add(RUN, soft(&self.drainage, x, y));
        Site {
            height: level,
            drainage: slope.mul_add(120.0, drain),
            year: self.year_at(x, y, level),
            salt: Salt::Fresh,
        }
        .region()
    }

    /// The rock at any place. Provinces do not end along the sides of a tile.
    pub fn province_at(&self, x: f32, y: f32) -> Province {
        let (x, y) = self.land.stray(x, y);
        let tile = |v: f32, purpose| {
            column(rough(x, y, 0.17, 3, purpose, self.seed).mul_add(0.09, v)).unwrap_or(0)
        };
        let own = self.province.get(tile(x, 67), tile(y, 68));
        own.unwrap_or(Province::Basin)
    }

    /// The salt of a lake at any place, which is that of the closest one among the tiles.
    pub fn salt_near(&self, x: f32, y: f32) -> Salt {
        let tile = |v: f32| column(v).unwrap_or(0);
        disk(tile(x), tile(y), 1)
            .filter(|(u, v, _)| self.lake.get(*u, *v) == Some(true))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(Salt::Fresh, |(u, v, _)| self.salt(u, v))
    }

    /// Whether the sea is frozen at any place.
    pub fn icy(&self, x: f32, y: f32) -> bool {
        let floes = rough(x, y, 1.4, 3, 62, self.seed) * FLOES;
        frozen(soft(&self.warmth, x, y) + floes.clamp(-FLOES, FLOES))
    }

    /// Rain of the summer and of the winter of a row, which are opposite south of the equator.
    pub const fn halves(&self, y: i16) -> [&Grid<f32>; 2] {
        let [first, second] = &self.rains;
        if y < 0 {
            [first, second]
        } else {
            [second, first]
        }
    }

    pub fn climate(&self, x: i16, y: i16) -> Option<Climate> {
        self.climate.get(x, y)
    }

    fn soil(&self, x: i16, y: i16) -> f32 {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        let own = get(&self.surface);
        let climb = disk(x, y, 1)
            .filter_map(|(u, v, _)| Some((self.surface.get(u, v)?.max(0.0) - own.max(0.0)).abs()))
            .fold(0.0, f32::max);
        let wet = |(u, v, _): (i16, i16, f32)| {
            self.sea.get(u, v) == Some(true) || self.lake.get(u, v) == Some(true)
        };
        Ground {
            rock: self.province.get(x, y).unwrap_or(Province::Basin),
            slope: get(&self.sharp).mul_add(0.8, climb * 0.45),
            river: (get(&self.flow) / 200.0).min(1.0),
            shore: own < 0.3 && disk(x, y, 1).any(wet),
            year: self.year(x, y),
        }
        .drainage()
    }

    fn judge(&self, x: i16, y: i16) -> Region {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        if self.sea.get(x, y) == Some(true) {
            return Site::ocean(get(&self.warmth));
        }
        let height = get(&self.surface);
        // High ground always lets its water go.
        let least = if height > 0.8 { 33.0 } else { 0.0 };
        let site = Site {
            height,
            drainage: height.max(0.0).mul_add(RUN, get(&self.drainage)).max(least),
            year: self.year(x, y),
            salt: self.salt.get(x, y).unwrap_or(Salt::Fresh),
        };
        if self.lake.get(x, y) == Some(true) {
            site.lake()
        } else {
            site.region()
        }
    }

    pub fn tile(&self, x: i16, y: i16) -> Option<Tile> {
        Some(Tile {
            region: self.region.get(x, y)?,
            province: self.province.get(x, y)?,
            height: self.surface.get(x, y)?,
            river: self.river.get(x, y)?,
            lake: self.lake.get(x, y)?,
            ice: self.sea.get(x, y)? && frozen(self.warmth.get(x, y)?),
        })
    }

    /// The salt of the ground or of the lake of a tile.
    pub fn salt(&self, x: i16, y: i16) -> Salt {
        self.salt.get(x, y).unwrap_or(Salt::Fresh)
    }

    /// Whether thick ice covered a place in the last cold age. It needs cold summers and snow.
    pub fn scoured(&self, x: f32, y: f32) -> bool {
        let [summer, winter] = &self.rains;
        let warmth = cooled(soft(&self.warmth, x, y), soft(&self.surface, x, y));
        warmth < 5.0 && soft(summer, x, y) + soft(winter, x, y) > 60.0
    }

    /// The tiles of the region around a place.
    pub fn area(&self, place: (i16, i16)) -> impl Iterator<Item = Tile> + '_ {
        self.around(place, HALF)
    }

    fn around(&self, (x, y): (i16, i16), half: i16) -> impl Iterator<Item = Tile> + '_ {
        let span = half.saturating_neg()..half;
        span.clone().flat_map(move |dy| {
            span.clone()
                .filter_map(move |dx| self.tile(x.saturating_add(dx), y.saturating_add(dy)))
        })
    }

    /// Mean temperature, and millimeters of rain in a year, on the ground around a place.
    pub fn weather(&self, (x, y): (i16, i16)) -> (f32, f32) {
        let mut sum = (0.0_f32, 0.0_f32, 0.0_f32);
        for (u, v, _) in disk(x, y, HALF) {
            if let (Some(warmth), Some(rain), Some(height)) = (
                self.warmth.get(u, v),
                Some(self.year(u, v).rain()),
                self.surface.get(u, v),
            ) {
                sum = (sum.0 + cooled(warmth, height), sum.1 + rain, sum.2 + 1.0);
            }
        }
        (sum.0 / sum.2.max(1.0), sum.1 / sum.2.max(1.0))
    }

    /// Whether there is any land close to the middle of the region around a place.
    pub fn habitable(&self, (x, y): (i16, i16)) -> bool {
        let near = disk(x, y, 1).filter_map(|(u, v, _)| self.tile(u, v));
        near.into_iter().any(|t| !t.region.ocean() && !t.lake)
    }

    /// Whether there is land everywhere close to a place, and enough further away.
    pub fn spacious(&self, place: (i16, i16)) -> bool {
        let dry = self
            .around(place, COUNTRY)
            .filter(|t| !t.region.ocean() && !t.lake);
        let middle = disk(place.0, place.1, 2).all(|(x, y, _)| {
            self.tile(x, y)
                .is_some_and(|t| !t.region.ocean() && !t.lake)
        });
        middle && dry.count() >= 90
    }

    /// A mild place with some of everything, for those who do not want to choose.
    pub fn suggest(&self) -> (i16, i16) {
        let score = |place: (i16, i16)| {
            let share = |test: &dyn Fn(Tile) -> bool, most: f32| {
                let count = self.around(place, COUNTRY).filter(|t| test(*t)).count();
                (f32::from(u8::try_from(count).unwrap_or(u8::MAX)) / 256.0).min(most) / most
            };
            let woods = share(
                &|t| {
                    matches!(
                        t.region,
                        Region::Broadleaf | Region::Conifers(Zone::Temperate)
                    )
                },
                0.2,
            );
            let fields = share(&|t| t.region.open_land(), 0.3);
            let peak = |t: Tile| t.region.peak();
            // Some mountains, but no more than a quarter of the area.
            let peaks = (share(&peak, 1.0) - 0.25)
                .max(0.0)
                .mul_add(-4.0, share(&peak, 0.14));
            let coast = share(&|t| t.region.ocean(), 0.08);
            let water = share(&|t| t.river || t.lake, 0.06);
            // Caves are common in the rock of old seas, and it holds coal and iron.
            let middle = |test: &dyn Fn(Tile) -> bool| {
                let tiles = disk(place.0, place.1, 4).filter_map(|(x, y, _)| self.tile(x, y));
                f32::from(u8::try_from(tiles.filter(|t| test(*t)).count()).unwrap_or(0))
            };
            let seabed = middle(&|t| t.province == Province::Basin && !t.region.ocean());
            let seabed = (seabed / middle(&|_| true).max(1.0) / 0.6).min(1.0);
            // The region that opens there is only four tiles wide, and needs hills of its own.
            let (low, high) = disk(place.0, place.1, 2)
                .filter_map(|(x, y, _)| self.surface.get(x, y))
                .fold((f32::MAX, 0.0_f32), |(low, high), h| {
                    (low.min(h.max(0.0)), high.max(h))
                });
            let hills = (high - low).clamp(0.0, 1.5) / 1.5;
            // A place that lacks one of them loses much of its value. The sea matters less.
            [
                woods,
                fields,
                peaks,
                water,
                seabed,
                hills * hills,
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
                tile.is_some_and(|t| t.region.open_land() || t.region.woods())
                    && self.spacious((*x, *y))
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
}
