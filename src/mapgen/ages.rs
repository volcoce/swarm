//! The work of the rivers over the ages. Mountains take millions of years to wear down: water cuts
//! its way into them, carries the ground away and lays it down where it slows. The crust rises again
//! where it gets lighter.

use super::{
    noise::{Grid, blur, columns},
    scene::{LEVEL, TILE, WATER},
    water::{self, Drain},
};
use crate::progress::{Progress, Step};

/// Steps of the past, and millions of years in each.
pub const STEPS: u8 = 6;
const YEARS: f32 = 0.8;
/// How much a river wears hard rock down in a million years, for the water of one tile. The height
/// left is divided by one and this, for each tile downstream.
const WEAR: f32 = 0.07;
/// Share of this that a full cover of plants holds back.
const ROOTS: f32 = 0.6;
/// How much better plants grow on mud, for each level of it.
const RICH: f32 = 0.6;
/// Millimeters of water in a year that a usual tile gives to its river.
const USUAL: f32 = 300.0;
/// Share of its load that a river lays down in a tile, for the water of one tile.
const SETTLES: f32 = 1.2;
/// The crust floats: it takes back this share of the height that it loses.
const FLOATS: f32 = 0.8;
/// How far around the crust rises, in tiles.
const STIFF: i16 = 4;

/// The ground after the ages.
pub struct Worn {
    pub height: Grid<f32>,
    /// How much the rivers have laid down on each tile, in levels.
    pub silt: Grid<f32>,
}

/// Lets the rivers work for five million years. `soft` tells how easily the rock of a tile wears,
/// 1 for the hardest, and `green` how well plants cover the ground, from 0 to 1. The relief leads the
/// water, the water digs and lays down mud, plants hold the ground and grow best on that mud, and
/// all this changes the relief again.
pub fn wear(
    mut height: Grid<f32>,
    runoff: &Grid<f32>,
    sea: &Grid<bool>,
    (soft, green): (&Grid<f32>, &Grid<f32>),
    progress: &Progress,
) -> Worn {
    let get = |grid: &Grid<f32>, at: (i16, i16)| grid.get(at.0, at.1).unwrap_or(0.0);
    let still = |at: (i16, i16)| sea.get(at.0, at.1) != Some(false);
    let mut silt = Grid::new(0.0_f32);
    for _ in 0..STEPS {
        let drain = water::drain(&height, runoff, sea);
        let next = |at: (i16, i16)| drain.outlet.get(at.0, at.1).filter(|to| *to != at);
        // Tiles of water that come through.
        let water = |at| get(&drain.flow, at) * 50.0 / USUAL;
        let mut change = Grid::new(0.0_f32);
        let mut load = Grid::new(0.0_f32);
        // From the sea up, each place wears down toward the next one.
        for at in drain.order().filter(|at| !still(*at)) {
            let (own, Some(to)) = (get(&height, at), next(at)) else {
                continue;
            };
            let below = get(&height, to) + get(&change, to);
            if own > below {
                let plants = (get(&silt, at).mul_add(RICH, 1.0) * get(green, at)).min(1.0);
                let bare = plants.mul_add(-ROOTS, 1.0);
                let force = WEAR * YEARS * bare * get(soft, at) * water(at).sqrt();
                let worn = (own - below) * force / (1.0 + force);
                change.set(at.0, at.1, -worn);
                load.set(at.0, at.1, worn);
            }
        }
        // From the springs down, the rivers fill the hollows and raise the plains.
        for at in drain.order().rev().filter(|at| !still(*at)) {
            let carried = get(&load, at);
            let hollow = (get(&drain.filled, at) - get(&height, at)).max(0.0);
            let slow = (SETTLES / water(at).max(1.0)).min(0.5);
            let laid = (carried - hollow)
                .max(0.0)
                .mul_add(slow, carried.min(hollow));
            change.set(at.0, at.1, get(&change, at) + laid);
            if let Some(to) = next(at) {
                load.set(to.0, to.1, get(&load, to) + carried - laid);
            }
        }
        for at in columns() {
            let left = get(&silt, at) + get(&change, at);
            silt.set(at.0, at.1, left.max(0.0));
        }
        let lighter = blur(&change, STIFF);
        height = Grid::from_fn(|x, y| {
            let own = get(&height, (x, y));
            if still((x, y)) {
                return own;
            }
            let rise = get(&lighter, (x, y)) * -FLOATS;
            own + get(&change, (x, y)) + rise
        });
        progress.tell(Step::Ages);
    }
    Worn { height, silt }
}

/// Years since the sea came up to where it is. All deltas are younger.
const SEA_AGE: f32 = 8_000.0;
/// Tonnes in a cubic meter of river mud, and the share of it that stays at the mouth.
const MUD: f32 = 1.5;
const STAYS: f32 = 0.25;
/// Meters of sea that a delta fills.
const FILLS: f32 = 40.0;

/// What the ground above a place gives to its river.
#[derive(Clone, Copy, Default)]
struct Basin {
    /// Square kilometers.
    area: f32,
    /// Highest ground, in levels.
    top: f32,
    /// Warmth and softness of the rock, for each square kilometer.
    warmth: f32,
    soft: f32,
}

/// Million tonnes that a river carries to the sea in a year, for its water in cubic kilometers a
/// year, its basin in square kilometers, the height of that in kilometers, its mean warmth, and how
/// easily its rock breaks. This is the BQART formula of Syvitski and Milliman (2007).
pub fn load(water: f32, area: f32, high: f32, warmth: f32, soft: f32) -> f32 {
    // The power 0.31 of the water, from roots that are the same on all machines.
    let fourth = water.max(0.0).sqrt().sqrt();
    let power = fourth * fourth.sqrt().sqrt();
    0.000_6 * soft * power * area.sqrt() * high * warmth.max(2.0)
}

/// The load of the river on each tile, in million tonnes a year. `soft` is the softness of the rock
/// for that formula, and `wide` the square kilometers of the tiles of a row.
pub fn loads(
    drain: &Drain,
    warmth: &Grid<f32>,
    soft: &Grid<f32>,
    wide: impl Fn(i16) -> f32,
) -> Grid<f32> {
    let mut basins = Grid::new(Basin::default());
    let mut loads = Grid::new(0.0_f32);
    let get = |grid: &Grid<f32>, at: (i16, i16)| grid.get(at.0, at.1).unwrap_or(0.0);
    for at in drain.order().rev() {
        let above = basins.get(at.0, at.1).unwrap_or_default();
        let own = wide(at.1);
        let high = get(&drain.filled, at);
        let basin = Basin {
            area: above.area + own,
            top: above.top.max(high),
            warmth: get(warmth, at).mul_add(own, above.warmth),
            soft: get(soft, at).mul_add(own, above.soft),
        };
        let water = get(&drain.flow, at) * TILE * TILE * WATER * 0.031_56;
        let high = (basin.top - high.max(0.0)).max(0.0) * LEVEL / 1_000.0;
        let (mean, rock) = (basin.warmth / basin.area, basin.soft / basin.area);
        loads.set(at.0, at.1, load(water, basin.area, high, mean, rock));
        if let Some(to) = drain.outlet.get(at.0, at.1).filter(|to| *to != at) {
            let below = basins.get(to.0, to.1).unwrap_or_default();
            basins.set(
                to.0,
                to.1,
                Basin {
                    area: below.area + basin.area,
                    top: below.top.max(basin.top),
                    warmth: below.warmth + basin.warmth,
                    soft: below.soft + basin.soft,
                },
            );
        }
    }
    loads
}

/// Square kilometers of the delta that such a load has built.
pub fn delta(load: f32) -> f32 {
    load * SEA_AGE / MUD / FILLS * STAYS
}
