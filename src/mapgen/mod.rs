//! Builds a whole map from a seed, one layer after the other.

mod caves;
mod deposits;
mod links;
mod noise;
mod relief;

pub use noise::{columns, hash};

use crate::world::{BOTTOM, Block, Cell, Region, Rock, Terrain, World};
use links::Zones;
use noise::{chance, rough, smooth};
use relief::Relief;

/// The rock at a level: limestone at the top, then gneiss, then granite. The layers wave, and
/// they rise under the mountains.
fn layer(x: i16, y: i16, z: i16, ground: i16, seed: u16) -> Rock {
    let wave = smooth(f32::from(x), f32::from(y), 60.0, 33, seed);
    let lift = f32::from(ground).mul_add(0.3, wave * 1.2);
    let z = f32::from(z);
    if z > lift - 4.5 {
        Rock::Limestone
    } else if z > lift - 6.8 {
        Rock::Gneiss
    } else {
        Rock::Granite
    }
}

pub fn fill(world: &mut World) {
    let relief = relief::shape(world.seed);
    raise(world, &relief);
    caves::hollow(world);
    let mut zones = Zones::of(world);
    let mouths = caves::link(world, &mut zones);
    links::join_surface(world, &mut zones);
    world.start = deposits::choose_start(world, &mut zones, &mouths, &relief.shore);
    deposits::place(world, &relief.shore);
}

/// Fills each column with ground and covers it.
fn raise(world: &mut World, relief: &Relief) {
    for (x, y) in columns() {
        let (Some(level), Some(region)) = (relief.level.get(x, y), relief.region.get(x, y)) else {
            continue;
        };
        world.set_region(x, y, region);
        let soil = match region {
            Region::Rocky | Region::Snow => 0,
            Region::Marsh => 2,
            Region::Meadow | Region::Forest => 1,
        };
        for z in BOTTOM..level {
            let rock = if z >= level.saturating_sub(soil) {
                Rock::Earth
            } else {
                layer(x, y, z, level, world.seed)
            };
            world.set(Cell(x, y, z), Block::Solid(rock));
        }
        let cover = if relief.water.get(x, y) == Some(true) {
            Terrain::Water
        } else {
            let far = relief.shore.get(x, y).map_or(99.0, |s| s.far);
            growth(x, y, region, far, world.seed)
        };
        world.set(Cell(x, y, level), Block::Floor(cover));
    }
}

/// What grows or lies on dry ground.
fn growth(x: i16, y: i16, region: Region, water: f32, seed: u16) -> Terrain {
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
        Region::Snow => (0.0, 0.03, 0.0, 0.0),
        Region::Marsh => (
            0.03,
            0.0,
            0.0,
            if water < 2.5 {
                0.45
            } else {
                grove.mul_add(0.3, 0.06).clamp(0.0, 0.3)
            },
        ),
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
