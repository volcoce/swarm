//! The shape of the land, built from causes in the order that Dwarf Fortress uses: plates and
//! height, rain, erosion, rivers, temperature and drainage. The regions follow from all of these.

use super::{
    noise::{Grid, chance, columns, disk, rough, smooth},
    plates::{self, Plates},
};
use crate::world::{LOW, Province, Region, TOP};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Height, in levels, from which the land counts as mountain. Rivers rise above it.
const MOUNTAIN: f32 = 3.4;
/// Rain gathered upstream that makes a spring.
const SPRING: f32 = 260.0;
/// Rain gathered upstream, and the half width that a river then has.
const WIDTHS: [(f32, f32); 3] = [(14_000.0, 2.3), (5_000.0, 1.5), (0.0, 0.6)];
/// How many times the rivers wear the land down before it takes its final shape.
const EROSION: u8 = 4;
/// Depth of a hollow, in levels, from which it holds a lake.
const LAKE: f32 = 0.55;
/// How far a river shapes its banks.
const VALLEY: i16 = 6;

const AROUND: [(i16, i16); 8] = [
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
    (-1, -1),
    (1, -1),
    (1, 1),
    (-1, 1),
];

pub struct Relief {
    /// Ground level, or water level where there is water.
    pub level: Grid<i16>,
    pub water: Grid<bool>,
    pub region: Grid<Region>,
    pub shore: Grid<Shore>,
    pub province: Grid<Province>,
}

/// The closest open water.
#[derive(Clone, Copy)]
pub struct Shore {
    /// Distance, up to a limit.
    pub far: f32,
    level: i16,
}

/// How easily water sinks into the ground, from 0 to 100.
fn drainage(x: i16, y: i16, seed: u16) -> f32 {
    rough(f32::from(x), f32::from(y), 130.0, 3, 5, seed)
        .mul_add(75.0, 50.0)
        .clamp(0.0, 100.0)
}

/// Height in levels before the water shapes it. The lowest plains are below zero.
fn height(x: i16, y: i16, plates: &Plates, seed: u16) -> f32 {
    let lift = plates.lift.get(x, y).unwrap_or(0.0);
    let sharp = plates.sharp.get(x, y).unwrap_or(0.0);
    // Ground that drains well breaks into hills.
    let hills = ((drainage(x, y, seed) - 55.0) * 0.03).max(0.0);
    let (x, y) = (f32::from(x), f32::from(y));
    let plain = rough(x, y, 150.0, 5, 3, seed).mul_add(4.4, 0.9 + lift);
    let uneven = smooth(x, y, 26.0, 32, seed).mul_add(hills, plain);
    // The zero lines of the noise become the ridges of young mountains.
    let crest = rough(x, y, 30.0, 3, 47, seed)
        .abs()
        .mul_add(-4.0, 1.0)
        .max(-0.9);
    let height = (crest * sharp).mul_add(3.0, uneven);
    if height < 0.0 {
        // Shallow lowlands keep the lakes small and leave room for rivers.
        height * 0.4
    } else if height > 5.0 {
        // Only the highest summits reach the top level.
        (height - 5.0).mul_add(0.6, 5.0)
    } else {
        height
    }
}

/// Rain, from 0 to 100. The wind comes from the west. Rain falls where the ground rises and
/// leaves the far side of the mountains dry.
fn rain(height: &Grid<f32>, seed: u16) -> Grid<f32> {
    Grid::from_fn(|x, y| {
        let climb = |from: i16| {
            let before = height.get(x.saturating_sub(from).max(LOW), y);
            height.get(x, y).unwrap_or(0.0) - before.unwrap_or(0.0)
        };
        let clouds = rough(f32::from(x), f32::from(y), 125.0, 3, 6, seed);
        let wind = (climb(12) + climb(28)) * 2.2;
        clouds.mul_add(75.0, 50.0 + wind).clamp(0.0, 100.0)
    })
}

/// The way that water takes to the edge of the map.
struct Drain {
    /// Height once every hollow is full.
    filled: Grid<f32>,
    /// Rain gathered from upstream.
    flow: Grid<f32>,
    /// The next column downstream, or the column itself at the edge.
    outlet: Grid<(i16, i16)>,
    /// Every column, each one after the one it flows into.
    order: Vec<(i16, i16)>,
}

fn drain(height: &Grid<f32>, rain: &Grid<f32>) -> Drain {
    let mut filled = Grid::new(-1.0_f32);
    let mut flow = Grid::new(0.0_f32);
    let mut outlet = Grid::new((0_i16, 0_i16));
    let mut order = Vec::new();
    let mut shore = BinaryHeap::new();
    // Positive floats sort like their bits.
    let raised = |x, y| height.get(x, y).map(|h| h + 64.0);
    for (x, y) in columns() {
        let inside = AROUND.iter().all(|(dx, dy)| {
            height
                .get(x.saturating_add(*dx), y.saturating_add(*dy))
                .is_some()
        });
        if let (false, Some(h)) = (inside, raised(x, y)) {
            filled.set(x, y, h);
            outlet.set(x, y, (x, y));
            shore.push(Reverse((h.to_bits(), h.to_bits(), x, y)));
        }
    }
    while let Some(Reverse((bits, _, x, y))) = shore.pop() {
        order.push((x, y));
        for (dx, dy) in AROUND {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if filled.get(u, v).is_some_and(|f| f < 0.0) {
                let bare = raised(u, v).unwrap_or(0.0);
                let h = bare.max(f32::from_bits(bits));
                filled.set(u, v, h);
                outlet.set(u, v, (x, y));
                // Across a filled hollow, the river keeps to the lowest ground.
                shore.push(Reverse((h.to_bits(), bare.to_bits(), u, v)));
            }
        }
    }
    for (x, y) in order.iter().rev().copied() {
        let fallen = rain.get(x, y).unwrap_or(0.0) / 50.0;
        let total = flow.get(x, y).unwrap_or(0.0) + fallen;
        flow.set(x, y, total);
        if let Some((u, v)) = outlet.get(x, y).filter(|o| *o != (x, y)) {
            flow.set(u, v, flow.get(u, v).unwrap_or(0.0) + total);
        }
    }
    Drain {
        filled: Grid::from_fn(|x, y| filled.get(x, y).unwrap_or(64.0) - 64.0),
        flow,
        outlet,
        order,
    }
}

/// Running water digs, and digs more where there is more of it. This opens valleys through the
/// mountains and lets most hollows drain.
fn erode(mut height: Grid<f32>, rain: &Grid<f32>) -> Grid<f32> {
    for _ in 0..EROSION {
        let drain = drain(&height, rain);
        for (x, y) in drain.order {
            let (Some(own), Some((u, v)), Some(flow)) = (
                height.get(x, y),
                drain.outlet.get(x, y),
                drain.flow.get(x, y),
            ) else {
                continue;
            };
            let below = height.get(u, v).unwrap_or(own);
            if own > below {
                let force = flow.sqrt() * 0.01;
                height.set(x, y, force.mul_add(below, own) / (1.0 + force));
            }
        }
        // Loose ground slides into the new valleys.
        height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            let near = |(dx, dy): (i16, i16)| {
                height
                    .get(x.saturating_add(dx), y.saturating_add(dy))
                    .unwrap_or(own)
            };
            let mean = AROUND.into_iter().map(near).sum::<f32>() / 8.0;
            (mean - own).mul_add(0.4, own)
        });
    }
    height
}

/// Every river starts at a mountain spring and is followed downhill to the edge of the map.
fn rivers(height: &Grid<f32>, drain: &Drain) -> Grid<bool> {
    let mut river = Grid::new(false);
    for (x, y) in drain.order.iter().rev().copied() {
        let spring = height.get(x, y).is_some_and(|h| h >= MOUNTAIN)
            && drain.flow.get(x, y).is_some_and(|f| f >= SPRING);
        if spring {
            river.set(x, y, true);
        }
        if let (Some(true), Some((u, v))) = (river.get(x, y), drain.outlet.get(x, y)) {
            river.set(u, v, true);
        }
    }
    river
}

/// The hollows that a river fills on its way. The others stay dry.
fn lakes(height: &Grid<f32>, drain: &Drain, river: &Grid<bool>) -> Grid<bool> {
    let deep = |x, y| match (height.get(x, y), drain.filled.get(x, y)) {
        (Some(bare), Some(full)) => full - bare > LAKE,
        _ => false,
    };
    let mut lake = Grid::new(false);
    for (x, y) in columns().filter(|(x, y)| river.get(*x, *y) == Some(true)) {
        let mut frontier = vec![(x, y)];
        while let Some((u, v)) = frontier.pop() {
            if deep(u, v) && lake.get(u, v) == Some(false) {
                lake.set(u, v, true);
                frontier.extend(
                    AROUND
                        .iter()
                        .map(|(dx, dy)| (u.saturating_add(*dx), v.saturating_add(*dy))),
                );
            }
        }
    }
    lake
}

/// What the closest river asks of a column.
#[derive(Clone, Copy)]
struct Bank {
    far: f32,
    /// Height of the river there.
    river: f32,
    wet: bool,
}

fn banks(drain: &Drain, course: &Grid<bool>) -> Grid<Option<Bank>> {
    let mut banks: Grid<Option<Bank>> = Grid::new(None);
    for (x, y) in columns().filter(|(x, y)| course.get(*x, *y) == Some(true)) {
        let (Some(river), Some(flow)) = (drain.filled.get(x, y), drain.flow.get(x, y)) else {
            continue;
        };
        let half = WIDTHS
            .into_iter()
            .find(|(least, _)| flow >= *least)
            .map_or(0.6, |(_, half)| half);
        for (u, v, far) in disk(x, y, VALLEY) {
            let wet = far <= half;
            let known = banks.get(u, v).flatten();
            let closer = known.is_none_or(|b| {
                (wet && !b.wet)
                    || (wet == b.wet && (far < b.far || (far <= b.far && river < b.river)))
            });
            if closer {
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

/// How far the search for water goes.
const DRY: i16 = 20;

fn shores(level: &Grid<i16>, water: &Grid<bool>) -> Grid<Shore> {
    let mut shores = Grid::new(Shore {
        far: f32::from(DRY) + 1.0,
        level: 0,
    });
    for (x, y) in columns().filter(|(x, y)| water.get(*x, *y) == Some(true)) {
        let inner = AROUND
            .iter()
            .all(|(dx, dy)| water.get(x.saturating_add(*dx), y.saturating_add(*dy)) != Some(false));
        let level = level.get(x, y).unwrap_or(0);
        for (u, v, far) in disk(x, y, if inner { 0 } else { DRY }) {
            if shores.get(u, v).is_some_and(|known| far < known.far) {
                shores.set(u, v, Shore { far, level });
            }
        }
    }
    shores
}

/// Every region has a cause. High or steep ground is bare rock, under snow where it is cold. Low
/// and flat ground next to water stays soaked where it drains badly and gets enough rain.
/// Elsewhere forests need rain or water close by, and dry ground is left to grass.
fn regions(relief: &Relief, height: &Grid<f32>, rain: &Grid<f32>, seed: u16) -> Grid<Region> {
    // The cold side of the map is the north or the south.
    let pole = if seed % 2 == 0 { -1.0 } else { 1.0 };
    let first = Grid::from_fn(|x, y| {
        let level = relief.level.get(x, y).unwrap_or(0);
        let height = height.get(x, y).unwrap_or(0.0).max(0.0);
        let blur = chance(x, y, 4, seed).mul_add(4.0, -2.0);
        let slope = disk(x, y, 3)
            .filter_map(|(u, v, _)| relief.level.get(u, v))
            .map(|z| z.abs_diff(level))
            .max()
            .unwrap_or(0);
        let low = relief.shore.get(x, y).is_some_and(|shore| {
            level == 0 && slope == 0 && shore.level == level && shore.far <= 14.0
        });
        let close = relief.shore.get(x, y).map_or(0.0, |s| 1.0 - s.far / 21.0);
        let moisture = close.mul_add(14.0, rain.get(x, y).unwrap_or(0.0) + blur);
        // Colder toward the pole and with height.
        let warmth =
            (f32::from(y) * pole).mul_add(0.012, height.mul_add(-3.0, blur.mul_add(0.2, 19.8)));
        if height > blur.mul_add(0.04, MOUNTAIN) || slope >= 3 {
            if warmth < 0.0 {
                Region::Snow
            } else {
                Region::Rocky
            }
        } else if low && drainage(x, y, seed) + blur < 50.0 && moisture > 50.0 {
            Region::Marsh
        } else if moisture > 56.0 {
            Region::Forest
        } else {
            Region::Meadow
        }
    });
    // Scraps of marsh are too small to hold water.
    Grid::from_fn(|x, y| {
        let own = first.get(x, y).unwrap_or(Region::Meadow);
        if own != Region::Marsh {
            return own;
        }
        let (wet, all) = disk(x, y, 4).fold((0_u8, 0_u8), |(wet, all), (u, v, _)| {
            let same =
                first.get(u, v) == Some(Region::Marsh) || relief.water.get(u, v) == Some(true);
            (wet.saturating_add(u8::from(same)), all.saturating_add(1))
        });
        if f32::from(wet) < f32::from(all) * 0.6 {
            Region::Forest
        } else {
            own
        }
    })
}

pub fn shape(seed: u16) -> Relief {
    let plates = plates::draw(seed);
    let height = Grid::from_fn(|x, y| height(x, y, &plates, seed));
    let rain = rain(&height, seed);
    let height = erode(height, &rain);
    // Small bumps make the rivers wind instead of running straight down even slopes.
    let height = Grid::from_fn(|x, y| {
        let bump = rough(f32::from(x), f32::from(y), 13.0, 2, 34, seed);
        bump.mul_add(0.32, height.get(x, y).unwrap_or(0.0))
    });
    let drain = drain(&height, &rain);
    let river = rivers(&height, &drain);
    let lake = lakes(&height, &drain, &river);
    let banks = banks(&drain, &river);
    let mut water = Grid::new(false);
    let mut level = Grid::new(0);
    for (x, y) in columns() {
        let Some(full) = drain.filled.get(x, y) else {
            continue;
        };
        let bank = banks.get(x, y).flatten();
        let lake = lake.get(x, y) == Some(true);
        let wet = lake || bank.is_some_and(|b| b.wet);
        // Banks never stand below the river and climb away from it.
        let shaped = bank.filter(|_| !lake).map_or(full, |b| {
            if b.wet {
                b.river
            } else {
                full.max(b.river).min(b.far.mul_add(0.6, b.river))
            }
        });
        // Hard rock high above the water breaks into cliffs of two levels.
        let steep = smooth(f32::from(x), f32::from(y), 60.0, 7, seed) > 0.12;
        let plain = level_of(shaped);
        let cliff = steep && !wet && bank.is_none() && shaped >= 3.0;
        let drop = if cliff { plain.rem_euclid(2) } else { 0 };
        water.set(x, y, wet);
        level.set(x, y, plain.saturating_sub(drop));
    }
    raise_banks(&mut level, &water);
    let shore = shores(&level, &water);
    let mut relief = Relief {
        level,
        water,
        region: Grid::new(Region::Meadow),
        shore,
        province: plates.province,
    };
    // The wind meets the mountains as erosion left them.
    let rain = self::rain(&drain.filled, seed);
    relief.region = regions(&relief, &drain.filled, &rain, seed);
    add_pools(&mut relief, seed);
    relief
}

/// Small pools in the marshes, on level ground.
fn add_pools(relief: &mut Relief, seed: u16) {
    for (x, y) in columns() {
        let flat = || {
            AROUND.iter().all(|(dx, dy)| {
                relief
                    .level
                    .get(x.saturating_add(*dx), y.saturating_add(*dy))
                    == relief.level.get(x, y)
            })
        };
        if relief.region.get(x, y) == Some(Region::Marsh)
            && smooth(f32::from(x), f32::from(y), 7.0, 8, seed) > 0.36
            && flat()
        {
            relief.water.set(x, y, true);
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
