//! Builds a planet from a seed, and then an area of it, one layer after the other.

mod caves;
mod climate;
mod deposits;
mod geology;
mod links;
mod noise;
mod planet;
mod plates;
mod relief;
mod water;

pub use climate::{cooled, wind};
pub use noise::{columns, hash};
pub use planet::{HALF, LIMIT, Planet, Tile};

use crate::world::{BOTTOM, Block, Cell, Province, Region, Rock, Terrain, World};
use links::Zones;
use noise::{chance, rough, smooth};
use relief::Relief;

pub fn fill(world: &mut World, planet: &Planet) {
    let relief = relief::shape(planet, world.spot);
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
        let province = relief.province.get(x, y).unwrap_or(Province::Basin);
        world.set_province(x, y, province);
        let (soil, ground) = match region {
            Region::Rocky
            | Region::Snow
            | Region::Glacier
            | Region::Sea
            | Region::Shallows
            | Region::Ice => (0, Rock::Earth),
            Region::Marsh | Region::Jungle => (2, Rock::Earth),
            Region::Desert | Region::Beach => (2, Rock::Sand),
            Region::Steppe
            | Region::Meadow
            | Region::Forest
            | Region::Taiga
            | Region::Tundra
            | Region::Savanna => (1, Rock::Earth),
        };
        for z in BOTTOM..level {
            let rock = if z >= level.saturating_sub(soil) {
                ground
            } else {
                geology::layer(province, Cell(x, y, z), level, world.seed)
            };
            world.set(Cell(x, y, z), Block::Solid(rock));
        }
        let cover = if relief.water.get(x, y) == Some(true) {
            Terrain::Water
        } else if region == Region::Ice {
            Terrain::Ice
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
    // Denser woods would close every way through.
    let woods = grove.mul_add(0.3, 0.24).clamp(0.03, 0.36);
    let (trees, boulders, berries, reeds): (f32, f32, f32, f32) = match region {
        Region::Forest => (woods, 0.004, 0.008, 0.0),
        Region::Taiga => (woods * 0.8, 0.01, 0.006, 0.0),
        Region::Jungle => (woods, 0.002, 0.012, 0.03),
        Region::Meadow => (((grove - 0.42) * 1.6).clamp(0.006, 0.3), 0.003, 0.008, 0.0),
        Region::Savanna => (
            grove.mul_add(0.05, 0.025).clamp(0.004, 0.08),
            0.003,
            0.004,
            0.0,
        ),
        Region::Desert => (grove.mul_add(0.03, 0.01).clamp(0.0, 0.04), 0.008, 0.0, 0.0),
        Region::Steppe => (0.004, 0.006, 0.004, 0.0),
        Region::Tundra => (0.004, 0.02, 0.005, 0.0),
        Region::Rocky => (0.025, grove.mul_add(0.12, 0.05).clamp(0.01, 0.13), 0.0, 0.0),
        Region::Glacier => (0.0, 0.004, 0.0, 0.0),
        Region::Snow => (0.0, 0.03, 0.0, 0.0),
        Region::Beach => (0.0, 0.006, 0.0, 0.0),
        Region::Sea | Region::Shallows | Region::Ice => (0.0, 0.0, 0.0, 0.0),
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
    // Some of the woods are pines.
    let pines = smooth(f32::from(x), f32::from(y), 24.0, 63, seed) > 0.32;
    let tree = if region == Region::Forest && pines {
        Terrain::Pine
    } else {
        region.tree()
    };
    let pick = chance(x, y, 10, seed);
    let mut limit = 0.0;
    for (share, kind) in [
        (trees, tree),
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
