//! Builds a planet from a seed, and then an area of it, one layer after the other.

mod air;
mod atlas;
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

pub use air::{Wind, gale};
pub use atlas::Atlas;
pub use climate::{LAPSE, cooled};
pub use koppen::Dry;
#[cfg(test)]
pub use koppen::Summer;
pub use koppen::{Climate, Year};
pub use land::{Course, Spot, soft};
pub use noise::{Anchor, Grid, HIGH, LOW, chance, column, columns, hash, length};
pub use planet::{HALF, LIMIT, Planet, Tile};
pub use scene::{AREA, INNER, LEVEL, Place, Scene, Stream, TILE};
pub use sheet::Sheet;
#[cfg(test)]
pub use soil::Ground;
pub use survey::{Frame, WIDE};

use crate::{
    region::Salt,
    world::{Block, Cell, Column, DEEP, PLOT, Province, Region, Rock, Terrain, World},
};
use flora::Flora;
use links::Zones;
use relief::Relief;

/// Columns on each side of the middle of a map that the finished plot keeps. The others are only
/// there so that its edges come out as they do in the next plot.
const KEPT: i16 = PLOT / 2;

/// Whether a column is kept, and so are some columns around it.
fn kept(x: i16, y: i16, around: i16) -> bool {
    let kept = |v: i16| {
        let low = around.saturating_sub(KEPT);
        (low..KEPT.saturating_sub(around)).contains(&v)
    };
    kept(x) && kept(y)
}

/// Makes the ground seen in the closest view. Without a start, it looks for a good one.
pub fn fill(world: &mut World, planet: &Planet, scene: &Scene, start: Option<(i16, i16)>) {
    let relief = relief::shape(planet, scene);
    world.anchor = scene.anchor;
    world.datum = relief.datum;
    let mut flora = Flora::of(planet, scene, relief.datum);
    raise(world, &relief, &mut flora);
    let floors = caves::floors(world);
    caves::hollow(world, &floors);
    // The plot has to be whole on its own, since the others are not there yet.
    let mut zones = Zones::of(world, |cell| kept(cell.0, cell.1, 0));
    let mouths = caves::link(world, &mut zones, &floors);
    links::join_surface(world, &mut zones);
    world.start = start.map_or_else(
        || deposits::choose_start(world, &mut zones, &mouths, &relief.shore),
        |(x, y)| Cell(x, y, 0),
    );
    if start.is_none() {
        let Cell(x, y, level) = world.start;
        let region = world.region(x, y).unwrap_or(Region::Mountain);
        let needs = flora.essentials(region, level);
        deposits::supply(world, needs);
    }
    deposits::bury(world, &relief.shore);
    if start.is_none() {
        deposits::first_ores(world);
    }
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
    for piece in World::pieces().filter(|(x, y)| (LOW..HIGH).contains(x) && (LOW..HIGH).contains(y))
    {
        for (x, y) in World::piece(piece) {
            raise_column(world, relief, flora, (x, y));
        }
        world.pack(piece);
    }
}

fn raise_column(world: &mut World, relief: &Relief, flora: &mut Flora, (x, y): (i16, i16)) {
    let (Some(level), Some(region)) = (relief.level.get(x, y), relief.region.get(x, y)) else {
        return;
    };
    let province = relief.province.get(x, y).unwrap_or(Province::Basin);
    let middle = relief.broad.get(x, y).unwrap_or(level);
    let cover = geology::cover(x, y, level, middle, world.anchor);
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
            turn: relief.turn.get(x, y).flatten(),
        },
    );
    let (soil, ground) = soil(region);
    for z in DEEP..level {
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
