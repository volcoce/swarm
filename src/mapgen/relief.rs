//! The shape of the land: height, rivers, lakes and regions.
//!
//! Height, rain and drainage come first. Water then runs downhill to the edge of the map,
//! fills the hollows and gathers into rivers. The regions follow from all of these.

use super::noise::{Grid, chance, columns, disk, rough, smooth};
use crate::world::{Region, TOP};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Rain gathered upstream before a stream shows, and the half width it then has.
const STREAMS: [(f32, f32); 3] = [(18_000.0, 2.3), (6_000.0, 1.5), (1_000.0, 0.6)];
/// Depth of a hollow, in levels, from which it holds a lake.
const LAKE: f32 = 0.35;
/// How far a river shapes its banks.
const VALLEY: i16 = 8;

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
}

/// Height in levels before the water shapes it. The lowest plains are below zero.
fn height(x: i16, y: i16, seed: u16) -> f32 {
    let (x, y) = (f32::from(x), f32::from(y));
    let bend = |purpose| smooth(x, y, 70.0, purpose, seed) * 16.0;
    let (x, y) = (x + bend(1), y + bend(2));
    let height = rough(x, y, 165.0, 5, 3, seed).mul_add(11.5, 1.7);
    // Shallow lowlands keep the lakes small and leave room for rivers.
    if height < 0.0 { height * 0.3 } else { height }
}

/// Height after hollows are filled, and the rain that each column drains.
fn drain(height: &Grid<f32>, rain: &Grid<f32>) -> (Grid<f32>, Grid<f32>) {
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
    for (x, y) in order.into_iter().rev() {
        let total = flow.get(x, y).unwrap_or(0.0) + rain.get(x, y).unwrap_or(0.0) + 1.0;
        flow.set(x, y, total);
        if let Some((u, v)) = outlet.get(x, y).filter(|o| *o != (x, y)) {
            flow.set(u, v, flow.get(u, v).unwrap_or(0.0) + total);
        }
    }
    let filled = Grid::from_fn(|x, y| filled.get(x, y).unwrap_or(64.0) - 64.0);
    (filled, flow)
}

/// What the closest river asks of a column.
#[derive(Clone, Copy)]
struct Bank {
    far: f32,
    /// Height of the river there.
    river: f32,
    wet: bool,
}

fn banks(filled: &Grid<f32>, flow: &Grid<f32>) -> Grid<Option<Bank>> {
    let mut banks: Grid<Option<Bank>> = Grid::new(None);
    for (x, y) in columns() {
        let (Some(river), Some(flow)) = (filled.get(x, y), flow.get(x, y)) else {
            continue;
        };
        let Some((_, half)) = STREAMS.into_iter().find(|(least, _)| flow >= *least) else {
            continue;
        };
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

fn region(x: i16, y: i16, height: f32, rain: f32, seed: u16) -> Region {
    let blur = chance(x, y, 4, seed).mul_add(0.05, -0.025);
    let (u, v) = (f32::from(x), f32::from(y));
    let drainage = rough(u, v, 130.0, 3, 5, seed) + blur;
    let rain = rain + blur;
    if height > drainage.mul_add(-5.0, 4.6) {
        Region::Rocky
    } else if height < 1.6 && drainage < -0.02 && rain > -0.02 {
        Region::Marsh
    } else if rain > 0.0 {
        Region::Forest
    } else {
        Region::Meadow
    }
}

pub fn shape(seed: u16) -> Relief {
    let height = Grid::from_fn(|x, y| height(x, y, seed));
    let rain = Grid::from_fn(|x, y| rough(f32::from(x), f32::from(y), 125.0, 3, 6, seed));
    let (filled, flow) = drain(&height, &rain);
    let banks = banks(&filled, &flow);
    let mut water = Grid::new(false);
    let mut level = Grid::new(0);
    let mut regions = Grid::new(Region::Meadow);
    for (x, y) in columns() {
        let (Some(bare), Some(full)) = (height.get(x, y), filled.get(x, y)) else {
            continue;
        };
        let bank = banks.get(x, y).flatten();
        let lake = full - bare > LAKE;
        let wet = lake || bank.is_some_and(|b| b.wet);
        // Banks never stand below the river and climb gently away from it.
        let shaped = bank.map_or(full, |b| {
            if b.wet {
                b.river
            } else if b.far < 3.5 {
                full.max(b.river).min(b.far.mul_add(0.45, b.river))
            } else {
                full.min(b.far.mul_add(0.45, b.river))
            }
        });
        let shaped = if lake { full } else { shaped };
        // Away from the water, some slopes break into cliffs of two levels.
        let steep = smooth(f32::from(x), f32::from(y), 60.0, 7, seed) > 0.12;
        let cliff = steep && !wet && bank.is_none() && shaped >= 1.0;
        let plain = level_of(shaped);
        water.set(x, y, wet);
        level.set(
            x,
            y,
            if cliff {
                plain.saturating_sub(plain.rem_euclid(2)).max(1)
            } else {
                plain
            },
        );
        let rain = rain.get(x, y).unwrap_or(0.0);
        regions.set(x, y, region(x, y, shaped, rain, seed));
    }
    let mut relief = Relief {
        level,
        water,
        region: regions,
    };
    add_pools(&mut relief, seed);
    raise_banks(&mut relief);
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
fn raise_banks(relief: &mut Relief) {
    for (x, y) in columns() {
        if relief.water.get(x, y) != Some(true) {
            continue;
        }
        let Some(surface) = relief.level.get(x, y) else {
            continue;
        };
        for (dx, dy) in AROUND {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if relief.water.get(u, v) == Some(false)
                && relief.level.get(u, v).is_some_and(|z| z < surface)
            {
                relief.level.set(u, v, surface);
            }
        }
    }
}
