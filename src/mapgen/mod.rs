//! Builds a planet from a seed, and then an area of it, one layer after the other.

mod air;
mod caves;
mod climate;
mod coarse;
mod crust;
mod deposits;
mod earth;
mod geology;
mod koppen;
mod links;
mod noise;
mod ocean;
mod planet;
mod plates;
mod relief;
mod scene;
mod sheet;
mod tables;
mod water;

pub use air::Wind;
pub use climate::{LAPSE, cooled};
pub use koppen::{Climate, Year};
#[cfg(test)]
pub use koppen::{Dry, Summer};
pub use noise::{Grid, chance, columns, hash, length};
pub use planet::{HALF, LIMIT, Planet, Tile};
pub use scene::{AREA, INNER, LEVEL, Place, Scene};
pub use sheet::Sheet;

use crate::world::{BOTTOM, Block, Cell, Column, Province, Region, Rock, Terrain, World};
use links::Zones;
use noise::{rough, smooth};
use relief::Relief;

pub fn fill(world: &mut World, planet: &Planet, scene: &Scene) {
    let relief = relief::shape(planet, scene);
    world.base = relief.base;
    raise(world, &relief);
    let floors = caves::floors(world);
    caves::hollow(world, &floors);
    let mut zones = Zones::of(world);
    let mouths = caves::link(world, &mut zones, &floors);
    links::join_surface(world, &mut zones);
    world.start = deposits::choose_start(world, &mut zones, &mouths, &relief.shore);
    deposits::place(world, &relief.shore);
}

/// Levels of loose ground over the rock.
const fn soil(region: Region) -> (i16, Rock) {
    match region {
        Region::Marsh(..) | Region::Swamp(..) | Region::Mangrove | Region::MoistBroadleaf => {
            (3, Rock::Earth)
        }
        Region::SandDesert | Region::Beach => (3, Rock::Sand),
        Region::Badlands => (1, Rock::Sand),
        Region::Tundra | Region::Taiga => (1, Rock::Earth),
        _ if region.woods() || region.open_land() => (2, Rock::Earth),
        _ => (0, Rock::Earth),
    }
}

/// Fills each column with ground and covers it.
fn raise(world: &mut World, relief: &Relief) {
    let middle = {
        let mut levels: Vec<_> = columns()
            .filter(|(x, y)| x.rem_euclid(8) == 0 && y.rem_euclid(8) == 0)
            .filter_map(|(x, y)| relief.level.get(x, y))
            .collect();
        levels.sort_unstable();
        let half = levels.len().div_euclid(2);
        levels.get(half).copied().unwrap_or(0)
    };
    for piece in World::pieces() {
        for (x, y) in World::piece(piece) {
            raise_column(world, relief, middle, (x, y));
        }
        world.pack(piece);
    }
}

fn raise_column(world: &mut World, relief: &Relief, middle: i16, (x, y): (i16, i16)) {
    let (Some(level), Some(region)) = (relief.level.get(x, y), relief.region.get(x, y)) else {
        return;
    };
    let province = relief.province.get(x, y).unwrap_or(Province::Basin);
    let cover = geology::cover(x, y, level, middle, world.seed);
    world.set_column(
        x,
        y,
        Column {
            ground: level,
            cover,
            region,
            province,
            shallow: relief.shallow.get(x, y) == Some(true),
        },
    );
    let (soil, ground) = soil(region);
    for z in BOTTOM..level {
        let rock = if z >= level.saturating_sub(soil) {
            ground
        } else {
            geology::layer(province, cover, z)
        };
        world.set(Cell(x, y, z), Block::Solid(rock));
    }
    let terrain = if relief.water.get(x, y) == Some(true) {
        Terrain::Water
    } else if relief.ice.get(x, y) == Some(true) {
        Terrain::Ice
    } else {
        let far = relief.shore.get(x, y).map_or(9_999.0, |s| s.far);
        growth(x, y, region, far, world.seed)
    };
    world.set(Cell(x, y, level), Block::Floor(terrain));
}

/// What grows or lies on dry ground.
fn growth(x: i16, y: i16, region: Region, water: f32, seed: u16) -> Terrain {
    let grove = rough(f32::from(x), f32::from(y), 14.0, 2, 9, seed);
    // Denser woods would close every way through.
    let woods = grove.mul_add(0.3, 0.24).clamp(0.03, 0.36);
    let shore: f32 = if water < 2.5 { 0.45 } else { 0.0 };
    // Trees, boulders, berries, reeds and shrubs.
    let (trees, boulders, berries, reeds, shrubs): (f32, f32, f32, f32, f32) = match region {
        Region::Broadleaf | Region::Conifers(_) => (woods, 0.004, 0.008, 0.0, 0.01),
        Region::Taiga => (woods * 0.8, 0.01, 0.006, 0.0, 0.01),
        Region::DryBroadleaf => (woods * 0.7, 0.004, 0.006, 0.0, 0.05),
        Region::MoistBroadleaf => (woods, 0.002, 0.012, 0.03, 0.05),
        Region::Mangrove => (woods * 0.9, 0.0, 0.0, 0.05, 0.0),
        Region::Swamp(..) => (woods * 0.75, 0.0, 0.004, shore.max(0.08), 0.02),
        Region::Marsh(..) => {
            let reeds = grove.mul_add(0.3, 0.1).clamp(0.02, 0.3);
            (0.01, 0.0, 0.0, shore.max(reeds), 0.0)
        }
        Region::Grassland(_) => (
            ((grove - 0.5) * 0.8).clamp(0.003, 0.2),
            0.003,
            0.006,
            0.0,
            0.004,
        ),
        Region::Savanna(_) => (
            grove.mul_add(0.05, 0.03).clamp(0.004, 0.09),
            0.003,
            0.004,
            0.0,
            0.015,
        ),
        Region::Shrubland(_) => (
            grove.mul_add(0.03, 0.012).clamp(0.002, 0.05),
            0.005,
            0.01,
            0.0,
            grove.mul_add(0.2, 0.14).clamp(0.03, 0.25),
        ),
        Region::SandDesert => (
            grove.mul_add(0.02, 0.004).clamp(0.0, 0.02),
            0.001,
            0.0,
            0.0,
            0.003,
        ),
        Region::Wasteland => (
            0.002,
            grove.mul_add(0.12, 0.06).clamp(0.02, 0.14),
            0.0,
            0.0,
            0.012,
        ),
        Region::Badlands => (0.008, 0.025, 0.0, 0.0, 0.015),
        Region::Tundra => (0.0, 0.02, 0.005, 0.0, 0.04),
        Region::Glacier => (0.0, 0.004, 0.0, 0.0, 0.0),
        Region::Mountain => (
            0.025,
            grove.mul_add(0.12, 0.05).clamp(0.01, 0.13),
            0.0,
            0.0,
            0.01,
        ),
        Region::Snow => (0.0, 0.03, 0.0, 0.0, 0.0),
        Region::Beach => (0.0, 0.006, 0.0, 0.0, 0.0),
        Region::Ocean(_) | Region::Lake(..) => (0.0, 0.0, 0.0, 0.0, 0.0),
    };
    // Some trees grow in groups among the others.
    let group = smooth(f32::from(x), f32::from(y), 24.0, 63, seed) > 0.32;
    let tree = if group {
        region.other_tree()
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
        (shrubs, Terrain::Shrub),
    ] {
        limit += share;
        if pick < limit {
            return kind;
        }
    }
    Terrain::Ground
}
