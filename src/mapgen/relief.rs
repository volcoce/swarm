//! The shape of an area. The planet gives the large forms, the sea, the lakes, the great rivers
//! and the climate. Hills, ridges, streams, banks and beaches are added here.

use super::{
    climate::{FLOES, Site, cooled, frozen},
    koppen::Year,
    noise::{Grid, chance, column, columns, disk, rough, smooth},
    planet::{HALF, Planet, RUN, TILE},
    water::{self, AROUND, SEA, settle},
};
use crate::{
    region::{Region, Salt, Zone},
    world::{HIGH, LOW, Province, TOP},
};

/// Rain gathered upstream that makes a spring.
const SPRING: f32 = 260.0;
/// Rain gathered upstream, and the half width that a river then has.
const WIDTHS: [(f32, f32); 5] = [
    (900_000.0, 3.7),
    (120_000.0, 3.0),
    (14_000.0, 2.3),
    (5_000.0, 1.5),
    (0.0, 0.6),
];
/// Depth of a hollow, in levels, from which it holds a lake.
const LAKE: f32 = 1.0;
/// Columns in one tile of the planet.
const TILE_AREA: f32 = 1024.0;
/// How far a river shapes its banks, and how far a great river shapes its valley.
const BANKS: i16 = 8;
const VALLEY: i16 = 26;
/// How far the sea is looked for.
const COAST: i16 = 28;
/// How far from the sea the ground stays salty.
const SALTY: f32 = 26.0;

pub struct Relief {
    /// Ground level, or water level where there is water.
    pub level: Grid<i16>,
    pub water: Grid<bool>,
    pub region: Grid<Region>,
    pub shore: Grid<Shore>,
    pub province: Grid<Province>,
    lake: Grid<bool>,
    /// Sea that stays frozen, and sea whose bottom is close.
    pub ice: Grid<bool>,
    pub shallow: Grid<bool>,
}

/// The closest fresh water.
#[derive(Clone, Copy)]
pub struct Shore {
    /// Distance, up to a limit.
    pub far: f32,
}

/// A place on a great river.
#[derive(Clone, Copy)]
struct Course {
    height: f32,
    flow: f32,
}

/// An area as the planet describes it.
struct Area<'a> {
    planet: &'a Planet,
    /// The tile at the middle of the area.
    spot: (i16, i16),
}

impl Area<'_> {
    /// Where a column lies on the planet, counted in columns.
    const fn on_planet(&self, x: i16, y: i16) -> (i16, i16) {
        (
            self.spot.0.saturating_mul(TILE).saturating_add(x),
            self.spot.1.saturating_mul(TILE).saturating_add(y),
        )
    }

    /// A value of the planet at a column of the area.
    fn read(&self, grid: &Grid<f32>, x: i16, y: i16) -> f32 {
        let (x, y) = self.on_planet(x, y);
        grid.near(x, y, TILE)
    }

    /// The tile that holds a column.
    const fn tile_of(&self, x: i16, y: i16) -> (i16, i16) {
        let (x, y) = self.on_planet(x, y);
        let half = TILE.div_euclid(2);
        (
            x.saturating_add(half).div_euclid(TILE),
            y.saturating_add(half).div_euclid(TILE),
        )
    }

    /// The kind of the lake of the planet that covers a column, or comes close to it.
    fn lake_kind(&self, x: i16, y: i16) -> Option<Region> {
        let (x, y) = self.tile_of(x, y);
        let near = disk(x, y, 1).filter_map(|(x, y, far)| Some((far, self.planet.tile(x, y)?)));
        near.filter(|(_, tile)| tile.lake)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, tile)| tile.region)
    }

    /// The tile that gives a column its rock. The borders of these are not straight.
    fn tile(&self, x: i16, y: i16) -> (i16, i16) {
        let (x, y) = self.on_planet(x, y);
        let shift = |purpose| smooth(f32::from(x), f32::from(y), 24.0, purpose, self.planet.seed);
        let tile = |v: i16, shift: f32| {
            let near = f32::from(v.rem_euclid(TILE)).mul_add(1.0, shift * 20.0);
            let step = if near < 0.0 {
                -1
            } else {
                i16::from(near >= f32::from(TILE))
            };
            v.div_euclid(TILE).saturating_add(step)
        };
        let half = TILE.div_euclid(2);
        (
            tile(x.saturating_add(half), shift(54)),
            tile(y.saturating_add(half), shift(55)),
        )
    }

    /// Height before the ground settles and the water shapes it.
    fn ground(&self, x: i16, y: i16) -> f32 {
        let seed = self.planet.seed;
        let base = self.read(&self.planet.ground, x, y);
        let sharp = self.read(&self.planet.sharp, x, y);
        let (x, y) = self.on_planet(x, y);
        // Ground that drains well breaks into hills.
        let hills = ((self.read(&self.planet.drainage, x, y) - 50.0) * 0.03).max(0.0);
        let (x, y) = (f32::from(x), f32::from(y));
        // The bed of the sea is smoother than the land.
        let bumps = base.mul_add(0.2, 0.6).clamp(0.5, 1.0);
        let plain = rough(x, y, 110.0, 4, 60, seed) * 2.0;
        let uneven = smooth(x, y, 26.0, 32, seed).mul_add(hills, plain);
        // The zero lines of the noise become ridges.
        let crest = rough(x, y, 30.0, 3, 48, seed)
            .abs()
            .mul_add(-4.0, 1.0)
            .max(-0.5);
        (crest * sharp).mul_add(1.8, uneven.mul_add(bumps, base))
    }

    /// The great rivers, which run from one tile of the planet to the next.
    fn rivers(&self) -> Vec<(i16, i16, Course)> {
        let planet = self.planet;
        let mut places = Vec::new();
        let reach = HALF.saturating_add(2);
        for (dx, dy, _) in disk(0, 0, reach.saturating_mul(2)) {
            let from = (
                self.spot.0.saturating_add(dx),
                self.spot.1.saturating_add(dy),
            );
            let here = |grid: &Grid<bool>| grid.get(from.0, from.1) == Some(true);
            if dx.abs() > reach || dy.abs() > reach || !here(&planet.river) || here(&planet.sea) {
                continue;
            }
            let (Some(to), Some(flow)) = (
                planet.outlet.get(from.0, from.1),
                planet.flow.get(from.0, from.1),
            ) else {
                continue;
            };
            let level = |at: (i16, i16)| planet.surface.get(at.0, at.1).unwrap_or(0.0);
            // The bed lies a little lower than the ground around.
            let bed = |at| (level(at) - 0.2).max(SEA);
            let middle = |at: (i16, i16)| {
                let along =
                    |v: i16, spot: i16| f32::from(v.saturating_sub(spot).saturating_mul(TILE));
                (along(at.0, self.spot.0), along(at.1, self.spot.1))
            };
            let ((ax, ay), (bx, by)) = (middle(from), middle(to));
            for step in 0..=90_u8 {
                let share = f32::from(step) / 90.0;
                let (x, y) = ((bx - ax).mul_add(share, ax), (by - ay).mul_add(share, ay));
                let (left, up) = self.on_planet(0, 0);
                let (u, v) = (x + f32::from(left), y + f32::from(up));
                let wind = |purpose| {
                    let fine = smooth(u, v, 17.0, purpose, planet.seed) * 5.0;
                    smooth(u, v, 50.0, purpose, planet.seed).mul_add(16.0, fine)
                };
                if let (Some(x), Some(y)) = (column(x + wind(56)), column(y + wind(57))) {
                    let height = (bed(to) - bed(from)).mul_add(share, bed(from));
                    let flow = flow * TILE_AREA;
                    places.push((x, y, Course { height, flow }));
                }
            }
        }
        places
    }

    /// Height of the water of a great lake, for a column that lies inside by a share.
    fn lake(&self, x: i16, y: i16, share: f32) -> Option<f32> {
        if share <= 0.0 {
            return None;
        }
        let (x, y) = self.tile_of(x, y);
        disk(x, y, 1)
            .filter(|(u, v, _)| self.planet.lake.get(*u, *v) == Some(true))
            .filter_map(|(u, v, _)| self.planet.surface.get(u, v))
            .max_by(f32::total_cmp)
    }
}

/// Everything about the water that comes from the planet.
struct Given {
    sea: Grid<bool>,
    lake: Grid<bool>,
    course: Grid<Option<Course>>,
    /// Height of the ground, or of the water where there is some.
    height: Grid<f32>,
    /// Height of the bed of the sea.
    bed: Grid<f32>,
}

/// Keeps the rivers that come from a mountain, a lake or outside of the area. An inlet of the sea
/// can cut the others from their source.
fn fed(course: &Grid<Option<Course>>, lake: impl Fn(i16, i16) -> bool) -> Grid<Option<Course>> {
    let edge = |v: i16| v <= LOW.saturating_add(1) || v >= HIGH.saturating_sub(1);
    let mut kept = Grid::new(None);
    let mut frontier: Vec<_> = columns()
        .filter(|(x, y)| {
            let place = course.get(*x, *y).flatten();
            place.is_some_and(|c| c.height >= 3.0 || edge(*x) || edge(*y) || lake(*x, *y))
        })
        .collect();
    while let Some((x, y)) = frontier.pop() {
        let place = course.get(x, y).flatten();
        if place.is_some() && kept.get(x, y).flatten().is_none() {
            kept.set(x, y, place);
            frontier.extend(disk(x, y, 2).map(|(u, v, _)| (u, v)));
        }
    }
    kept
}

fn receive(area: &Area) -> Given {
    let planet = area.planet;
    let mut bed = Grid::from_fn(|x, y| area.ground(x, y));
    let rivers = area.rivers();
    let in_sea = |x: i16, y: i16| {
        let (x, y) = area.tile_of(x, y);
        planet.sea.get(x, y) == Some(true)
    };
    let planet_lake = |x: i16, y: i16| {
        let (x, y) = area.tile_of(x, y);
        planet.lake.get(x, y) == Some(true)
    };
    // Rivers keep their mouth open.
    let mut mouth = Grid::new(false);
    for (x, y, _) in rivers.iter().filter(|(x, y, _)| in_sea(*x, *y)) {
        for (u, v, _) in disk(*x, *y, 4) {
            mouth.set(u, v, true);
            bed.set(u, v, bed.get(u, v).unwrap_or(0.0).min(-2.2));
        }
    }
    let sea = water::flood(&bed, |x, y| {
        mouth.get(x, y) == Some(true)
            || (in_sea(x, y) && Planet::drowned(bed.get(x, y).unwrap_or(0.0)))
    });
    let mut course: Grid<Option<Course>> = Grid::new(None);
    for (x, y, place) in rivers {
        let known = course.get(x, y).flatten();
        if sea.get(x, y) == Some(false) && known.is_none_or(|c| c.flow < place.flow) {
            course.set(x, y, Some(place));
        }
    }
    let course = fed(&course, planet_lake);
    let mut valley: Grid<Option<(f32, f32)>> = Grid::new(None);
    for (x, y) in columns() {
        let Some(place) = course.get(x, y).flatten() else {
            continue;
        };
        for (u, v, far) in disk(x, y, VALLEY) {
            let known = valley.get(u, v).flatten();
            if known.is_none_or(|(known, _)| far < known) {
                valley.set(u, v, Some((far, place.height)));
            }
        }
    }
    let lakes = Grid::from_fn(|x, y| f32::from(u8::from(planet.lake.get(x, y) == Some(true))));
    let mut lake = Grid::new(false);
    let height = Grid::from_fn(|x, y| {
        if sea.get(x, y) == Some(true) {
            return SEA;
        }
        let own = settle(bed.get(x, y).unwrap_or(0.0));
        let inside = area.read(&lakes, x, y);
        let full = area.lake(x, y, inside);
        let (u, v) = area.on_planet(x, y);
        let edge = smooth(f32::from(u), f32::from(v), 30.0, 58, planet.seed) * 0.2;
        if let Some(full) = full.filter(|_| inside + edge > 0.5) {
            lake.set(x, y, true);
            return full;
        }
        // The ground around a lake holds it, and the ground around a river slopes toward it.
        let own = full
            .filter(|_| inside > 0.1)
            .map_or(own, |full| own.max(full));
        valley.get(x, y).flatten().map_or(own, |(far, river)| {
            let share = (far / (f32::from(VALLEY) + 1.0)).min(1.0);
            let share = share * share * share.mul_add(-2.0, 3.0);
            (own - river - 0.1).mul_add(share, river + 0.1)
        })
    });
    let mut given = Given {
        sea,
        lake,
        course,
        height,
        bed,
    };
    for (x, y) in columns() {
        if let Some(place) = given.course.get(x, y).flatten() {
            if given.lake.get(x, y) == Some(true) {
                given.course.set(x, y, None);
            } else {
                given.height.set(x, y, place.height);
            }
        }
    }
    given
}

/// What the closest river asks of a column.
#[derive(Clone, Copy)]
struct Bank {
    far: f32,
    /// Height of the river there.
    river: f32,
    wet: bool,
}

/// Finds the closest river around each column, from the places on rivers.
fn banks(rivers: impl Iterator<Item = (i16, i16, Course)>) -> Grid<Option<Bank>> {
    let mut banks: Grid<Option<Bank>> = Grid::new(None);
    for (x, y, Course { height, flow }) in rivers {
        let half = WIDTHS
            .into_iter()
            .find(|(least, _)| flow >= *least)
            .map_or(0.6, |(_, half)| half);
        for (u, v, far) in disk(x, y, BANKS) {
            let wet = far <= half;
            let known = banks.get(u, v).flatten();
            let closer = known.is_none_or(|b| {
                (wet && !b.wet)
                    || (wet == b.wet && (far < b.far || (far <= b.far && height < b.river)))
            });
            if closer {
                let river = height;
                banks.set(u, v, Some(Bank { far, river, wet }));
            }
        }
    }
    banks
}

fn level_of(height: f32) -> i16 {
    (1..=TOP)
        .rev()
        .find(|z| f32::from(*z) <= height)
        .unwrap_or(0)
}

/// How far the search for fresh water goes.
const DRY: i16 = 34;

fn shores(water: impl Fn(i16, i16) -> Option<bool>, reach: i16) -> Grid<Shore> {
    let mut shores = Grid::new(Shore {
        far: f32::from(reach) + 1.0,
    });
    for (x, y) in columns().filter(|(x, y)| water(*x, *y) == Some(true)) {
        let inner = AROUND
            .iter()
            .all(|(dx, dy)| water(x.saturating_add(*dx), y.saturating_add(*dy)) != Some(false));
        for (u, v, far) in disk(x, y, if inner { 0 } else { reach }) {
            if shores.get(u, v).is_some_and(|known| far < known.far) {
                shores.set(u, v, Shore { far });
            }
        }
    }
    shores
}

/// What the region of every column depends on, once the water is in place.
struct Ground<'a> {
    relief: &'a Relief,
    height: &'a Grid<f32>,
    given: &'a Given,
    area: &'a Area<'a>,
    /// Distance to the sea.
    coast: Grid<Shore>,
}

impl Ground<'_> {
    /// The region of a column, and the one it would have if the ground were better drained.
    fn region(&self, x: i16, y: i16) -> (Region, Region) {
        let (relief, area) = (self.relief, self.area);
        let planet = area.planet;
        let warmth = area.read(&planet.warmth, x, y);
        if self.given.sea.get(x, y) == Some(true) {
            let ocean = Site::ocean(warmth);
            return (ocean, ocean);
        }
        let level = relief.level.get(x, y).unwrap_or(0);
        let (u, v) = area.on_planet(x, y);
        let blur = chance(u, v, 4, planet.seed).mul_add(4.0, -2.0);
        let slope = disk(x, y, 3)
            .filter_map(|(u, v, _)| relief.level.get(u, v))
            .map(|z| z.abs_diff(level))
            .max()
            .unwrap_or(0);
        let close = relief
            .shore
            .get(x, y)
            .map_or(0.0, |s| (1.0 - s.far / 21.0).max(0.0));
        let (u, v) = (f32::from(u), f32::from(v));
        let sea = self.coast.get(x, y).map_or(99.0, |c| c.far);
        let sand = smooth(u, v, 30.0, 52, planet.seed).mul_add(4.0, 2.4);
        let clouds = blur.mul_add(0.03, rough(u, v, 95.0, 3, 61, planet.seed) * 0.15);
        let (_, tile) = area.tile(x, y);
        let [summer, winter] = planet.halves(tile);
        let soil = rough(u, v, 110.0, 3, 64, planet.seed).mul_add(24.0, blur);
        let height = blur.mul_add(-0.04, self.height.get(x, y).unwrap_or(0.0).max(0.0));
        // Only low and flat ground keeps its water.
        let least = if level == 0 && slope == 0 { 0.0 } else { 33.0 };
        let site = Site {
            height,
            drainage: height
                .max(0.0)
                .mul_add(RUN, area.read(&planet.drainage, x, y) + soil)
                .max(least),
            // The banks of rivers and lakes are greener than the rain alone would make them.
            year: Year {
                warmth: cooled(blur.mul_add(0.3, warmth), height),
                season: area.read(&planet.season, x, y),
                summer: area.read(summer, x, y),
                winter: area.read(winter, x, y),
            }
            .watered(close.mul_add(0.3, clouds)),
            salt: if sea <= SALTY {
                Salt::Salty
            } else {
                Salt::Fresh
            },
        };
        let own = if self.lake(x, y) {
            area.lake_kind(x, y).unwrap_or_else(|| site.lake())
        } else if slope >= 3 {
            site.mountain()
        } else if level == 0 && sea <= sand {
            Region::Beach
        } else {
            site.region()
        };
        let drained = Site {
            drainage: site.drainage.max(33.0),
            ..site
        };
        (own, if own.wetland() { drained.region() } else { own })
    }

    fn lake(&self, x: i16, y: i16) -> bool {
        self.given.lake.get(x, y) == Some(true) || self.relief.lake.get(x, y) == Some(true)
    }

    fn regions(&self) -> Grid<Region> {
        let first = Grid::from_fn(|x, y| self.region(x, y));
        // Scraps of wetland are too small to hold water.
        Grid::from_fn(|x, y| {
            let Some((own, drained)) = first.get(x, y) else {
                return Region::Grassland(Zone::Temperate);
            };
            if !own.wetland() {
                return own;
            }
            let (wet, all) = disk(x, y, 4).fold((0_u8, 0_u8), |(wet, all), (u, v, _)| {
                let same = first.get(u, v).is_some_and(|(r, _)| r.wetland())
                    || self.relief.water.get(u, v) == Some(true);
                (wet.saturating_add(u8::from(same)), all.saturating_add(1))
            });
            if f32::from(wet) < f32::from(all) * 0.6 {
                drained
            } else {
                own
            }
        })
    }
}

pub fn shape(planet: &Planet, spot: (i16, i16)) -> Relief {
    let area = Area { planet, spot };
    let mut given = receive(&area);
    let is_sea = |sea: &Grid<bool>, x, y| sea.get(x, y) == Some(true);
    let still = Grid::from_fn(|x, y| {
        is_sea(&given.sea, x, y)
            || given.lake.get(x, y) == Some(true)
            || given.course.get(x, y).flatten().is_some()
    });
    let rain = Grid::from_fn(|x, y| area.read(&planet.runoff, x, y));
    let height = std::mem::replace(&mut given.height, Grid::new(0.0));
    let height = water::erode(height, &rain, &still);
    // Small bumps make the streams wind instead of running straight down even slopes.
    let height = Grid::from_fn(|x, y| {
        let own = height.get(x, y).unwrap_or(0.0);
        if still.get(x, y) == Some(true) {
            return own;
        }
        let (u, v) = area.on_planet(x, y);
        rough(f32::from(u), f32::from(v), 13.0, 2, 34, planet.seed).mul_add(0.32, own)
    });
    let drain = water::drain(&height, &rain, &still);
    let stream = water::rivers(&height, &drain, SPRING);
    let lake = water::lakes(&height, &drain, &stream, LAKE);
    let courses = columns().filter_map(|(x, y)| {
        if is_sea(&given.sea, x, y) || given.lake.get(x, y) == Some(true) {
            return None;
        }
        if let Some(place) = given.course.get(x, y).flatten() {
            return Some((x, y, place));
        }
        stream.get(x, y).filter(|wet| *wet)?;
        let (height, flow) = (drain.filled.get(x, y)?, drain.flow.get(x, y)?);
        Some((x, y, Course { height, flow }))
    });
    let banks = banks(courses);
    let mut water = Grid::new(false);
    let mut level = Grid::new(0);
    for (x, y) in columns() {
        let Some(full) = drain.filled.get(x, y) else {
            continue;
        };
        let bank = banks.get(x, y).flatten();
        let flat = lake.get(x, y) == Some(true) || given.lake.get(x, y) == Some(true);
        let salt = is_sea(&given.sea, x, y);
        let wet = flat || salt || bank.is_some_and(|b| b.wet);
        // Banks never stand below the river and climb away from it.
        let shaped = bank.filter(|_| !flat).map_or(full, |b| {
            if b.wet {
                b.river
            } else {
                full.max(b.river).min(b.far.mul_add(0.6, b.river))
            }
        });
        // Hard rock high above the water breaks into cliffs of two levels.
        let (u, v) = area.on_planet(x, y);
        let steep = smooth(f32::from(u), f32::from(v), 60.0, 7, planet.seed) > 0.12;
        let plain = if salt { 0 } else { level_of(shaped) };
        let cliff = steep && !wet && bank.is_none() && shaped >= 3.0;
        let drop = if cliff { plain.rem_euclid(2) } else { 0 };
        water.set(x, y, wet);
        level.set(x, y, plain.saturating_sub(drop));
    }
    raise_banks(&mut level, &water);
    let fresh = |x, y| Some(water.get(x, y)? && !is_sea(&given.sea, x, y));
    let shore = shores(fresh, DRY);
    let mut relief = Relief {
        level,
        water,
        region: Grid::new(Region::Mountain),
        shore,
        lake,
        ice: Grid::new(false),
        shallow: Grid::new(false),
        province: Grid::from_fn(|x, y| {
            let (u, v) = area.tile(x, y);
            planet.province.get(u, v).unwrap_or(Province::Basin)
        }),
    };
    let ground = Ground {
        relief: &relief,
        height: &drain.filled,
        given: &given,
        area: &area,
        coast: shores(|x, y| given.sea.get(x, y), COAST),
    };
    relief.region = ground.regions();
    for (x, y) in columns().filter(|(x, y)| is_sea(&given.sea, *x, *y)) {
        // The edge of the ice is broken.
        let (u, v) = area.on_planet(x, y);
        let floes = rough(f32::from(u), f32::from(v), 40.0, 4, 62, planet.seed) * FLOES;
        let ice = frozen(area.read(&planet.warmth, x, y) + floes.clamp(-FLOES, FLOES));
        relief.ice.set(x, y, ice);
        relief.water.set(x, y, !ice);
        let shallow = given.bed.get(x, y).is_some_and(Planet::shallow);
        relief.shallow.set(x, y, shallow);
    }
    add_pools(&mut relief, planet.seed);
    // The pools count as fresh water too.
    let fresh = |x, y| Some(relief.water.get(x, y)? && !is_sea(&given.sea, x, y));
    relief.shore = shores(fresh, DRY);
    relief
}

/// Small pools in the marshes, on level ground. No part of a marsh is far from one.
fn add_pools(relief: &mut Relief, seed: u16) {
    let flat = |relief: &Relief, x: i16, y: i16| {
        relief.region.get(x, y).is_some_and(Region::wetland)
            && AROUND.iter().all(|(dx, dy)| {
                relief
                    .level
                    .get(x.saturating_add(*dx), y.saturating_add(*dy))
                    == relief.level.get(x, y)
            })
    };
    for (x, y) in columns() {
        if smooth(f32::from(x), f32::from(y), 7.0, 8, seed) > 0.36 && flat(relief, x, y) {
            relief.water.set(x, y, true);
        }
    }
    for (x, y) in columns() {
        if !flat(relief, x, y)
            || disk(x, y, 14).any(|(u, v, _)| relief.water.get(u, v) == Some(true))
        {
            continue;
        }
        for (u, v, _) in disk(x, y, 1) {
            if flat(relief, u, v) {
                relief.water.set(u, v, true);
            }
        }
    }
}

/// Water would spill over ground lower than itself, so such ground is raised.
fn raise_banks(level: &mut Grid<i16>, water: &Grid<bool>) {
    for (x, y) in columns() {
        if water.get(x, y) != Some(true) {
            continue;
        }
        let Some(surface) = level.get(x, y) else {
            continue;
        };
        for (dx, dy) in AROUND {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if water.get(u, v) == Some(false) && level.get(u, v).is_some_and(|z| z < surface) {
                level.set(u, v, surface);
            }
        }
    }
}
