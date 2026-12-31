//! Builds a whole map from a seed, one layer after the other.

mod caves;
mod deposits;
mod links;
mod noise;
mod relief;

pub use noise::{columns, hash};

use crate::world::{BOTTOM, Block, Cell, Region, Rock, Terrain, World};
use links::Zones;
use noise::{Grid, chance, disk, rough};
use relief::Relief;

/// First level of the harder stone.
const BASALT: i16 = -5;

pub fn fill(world: &mut World) {
    let relief = relief::shape(world.seed);
    raise(world, &relief);
    caves::hollow(world);
    let mut zones = Zones::of(world);
    let mouths = caves::link(world, &mut zones);
    links::join_surface(world, &mut zones);
    let shore = shore(&relief);
    world.start = deposits::choose_start(world, &mut zones, &mouths, &shore);
    deposits::place(world);
}

/// Fills each column with ground and covers it.
fn raise(world: &mut World, relief: &Relief) {
    for (x, y) in columns() {
        let (Some(level), Some(region)) = (relief.level.get(x, y), relief.region.get(x, y)) else {
            continue;
        };
        world.set_region(x, y, region);
        let soil = match region {
            Region::Rocky => 0,
            Region::Marsh => 2,
            Region::Meadow | Region::Forest => 1,
        };
        for z in BOTTOM..level {
            let rock = if z >= level.saturating_sub(soil) {
                Rock::Earth
            } else if z > BASALT {
                Rock::Stone
            } else {
                Rock::Basalt
            };
            world.set(Cell(x, y, z), Block::Solid(rock));
        }
        let cover = if relief.water.get(x, y) == Some(true) {
            Terrain::Water
        } else {
            growth(x, y, region, world.seed)
        };
        world.set(Cell(x, y, level), Block::Floor(cover));
    }
}

/// What grows or lies on dry ground.
fn growth(x: i16, y: i16, region: Region, seed: u16) -> Terrain {
    let grove = rough(f32::from(x), f32::from(y), 14.0, 2, 9, seed);
    let (trees, boulders, berries, reeds): (f32, f32, f32, f32) = match region {
        // Denser woods would close every way through.
        Region::Forest => (
            grove.mul_add(0.3, 0.24).clamp(0.03, 0.36),
            0.004,
            0.008,
            0.0,
        ),
        Region::Meadow => (((grove - 0.42) * 1.6).clamp(0.006, 0.3), 0.003, 0.008, 0.0),
        Region::Rocky => (0.025, grove.mul_add(0.12, 0.05).clamp(0.01, 0.13), 0.0, 0.0),
        Region::Marsh => (0.03, 0.0, 0.0, grove.mul_add(0.5, 0.16).clamp(0.02, 0.5)),
    };
    let pick = chance(x, y, 10, seed);
    let mut limit = 0.0;
    for (share, kind) in [
        (trees, Terrain::Pine),
        (boulders, Terrain::Boulder),
        (berries, Terrain::Berries),
        (reeds, Terrain::Reeds),
    ] {
        limit += share;
        if pick < limit {
            return kind;
        }
    }
    Terrain::Ground
}

/// Distance to open water, up to a limit.
fn shore(relief: &Relief) -> Grid<f32> {
    const LIMIT: i16 = 20;
    let mut shore = Grid::new(f32::from(LIMIT) + 1.0);
    for (x, y) in columns().filter(|(x, y)| relief.water.get(*x, *y) == Some(true)) {
        let inner = [(0, -1), (1, 0), (0, 1), (-1, 0)].iter().all(|(dx, dy)| {
            relief
                .water
                .get(x.saturating_add(*dx), y.saturating_add(*dy))
                == Some(true)
        });
        for (u, v, far) in disk(x, y, if inner { 0 } else { LIMIT }) {
            if shore.get(u, v).is_some_and(|known| far < known) {
                shore.set(u, v, far);
            }
        }
    }
    shore
}
