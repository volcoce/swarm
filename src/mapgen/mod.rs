//! Builds a planet from a seed, and then an area of it, one layer after the other.

mod air;
mod caves;
mod climate;
mod coarse;
mod crust;
mod deposits;
mod earth;
mod flora;
mod geology;
mod globe;
mod koppen;
mod land;
mod links;
mod noise;
mod ocean;
mod planet;
mod plates;
mod relief;
mod scene;
mod sheet;
mod soil;
mod survey;
mod tables;
mod water;

pub use air::Wind;
pub use climate::{LAPSE, cooled};
pub use koppen::Dry;
#[cfg(test)]
pub use koppen::Summer;
pub use koppen::{Climate, Year};
pub use land::{Course, Spot, soft};
pub use noise::{Grid, chance, column, columns, hash, length};
pub use planet::{HALF, LIMIT, Planet, Tile};
pub use scene::{AREA, INNER, LEVEL, Place, Scene, Stream, TILE};
pub use sheet::Sheet;
#[cfg(test)]
pub use soil::Ground;
pub use survey::{Frame, WIDE};

use crate::{
    region::Salt,
    world::{BOTTOM, Block, Cell, Column, Province, Region, Rock, Terrain, World},
};
use flora::Flora;
use links::Zones;
use relief::Relief;

pub fn fill(world: &mut World, planet: &Planet, scene: &Scene) {
    let relief = relief::shape(planet, scene);
    world.base = relief.base;
    let mut flora = Flora::of(planet, scene, relief.base);
    raise(world, &relief, &mut flora);
    let floors = caves::floors(world);
    caves::hollow(world, &floors);
    let mut zones = Zones::of(world);
    let mouths = caves::link(world, &mut zones, &floors);
    links::join_surface(world, &mut zones);
    world.start = deposits::choose_start(world, &mut zones, &mouths, &relief.shore);
    let Cell(x, y, level) = world.start;
    let region = world.region(x, y).unwrap_or(Region::Mountain);
    let needs = flora.essentials(region, level);
    deposits::place(world, &relief.shore, needs);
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
fn raise(world: &mut World, relief: &Relief, flora: &mut Flora) {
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
            raise_column(world, relief, flora, middle, (x, y));
        }
        world.pack(piece);
    }
}

fn raise_column(
    world: &mut World,
    relief: &Relief,
    flora: &mut Flora,
    middle: i16,
    (x, y): (i16, i16),
) {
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
            salt: relief.salt.get(x, y).unwrap_or(Salt::Fresh),
            bank: relief.bank.get(x, y).map_or(0.0, |s| s.far),
            stream: relief.stream.get(x, y).flatten(),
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
        let far = |grid: &Grid<scene::Shore>| grid.get(x, y).map_or(9_999.0, |s| s.far);
        let water = (far(&relief.shore), far(&relief.spray));
        flora.grow(x, y, level, region, water)
    };
    world.set(Cell(x, y, level), Block::Floor(terrain));
}
