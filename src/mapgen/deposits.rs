//! Chooses where the player starts, then places what they can collect. The essentials are close
//! to the start, and the deposits grow larger and richer away from it.

use super::{
    links::{Zones, plain},
    noise::{Grid, chance, columns, disk, length, roll},
};
use crate::world::{
    BOTTOM, Block, Cell, Grade, HIGH, LOW, Ore, Region, Rock, SIDES, TOP, Terrain, World,
};
use std::collections::{HashMap, VecDeque, hash_map::Entry};

/// How far from the middle of the map the player may start.
const CENTRAL: i16 = 110;
/// Distance at which deposits stop getting better.
const FAR: f32 = 230.0;
/// Walking distance within which the essentials are found.
const NEAR: std::ops::RangeInclusive<u16> = 8..=24;
/// Walking distance within which there is a cave and water.
const OUTING: u16 = 28;
/// Free tiles needed around the start.
const ROOM: usize = 350;
/// How many good places are looked at closely before settling for less.
const TRIES: usize = 200;
/// Deposits other than the essentials stay this far from the start.
const QUIET: f32 = 34.0;

/// A flat meadow with water and a cave entrance close by.
pub fn choose_start(world: &World, zones: &mut Zones, mouths: &[Cell], shore: &Grid<f32>) -> Cell {
    let main = columns()
        .filter_map(|(x, y)| world.top(x, y, TOP))
        .map(|(c, _)| (zones.size(c), zones.zone(c)))
        .max()
        .map_or(0, |(_, zone)| zone);
    let mut choices: Vec<_> = columns()
        .filter(|(x, y)| x.abs() <= CENTRAL && y.abs() <= CENTRAL)
        .filter_map(|(x, y)| {
            let (cell, block) = world.top(x, y, TOP)?;
            if !plain(Some(block)) || zones.zone(cell) != main {
                return None;
            }
            let cave = mouths
                .iter()
                .map(|m| length(f32::from(m.0) - f32::from(x), f32::from(m.1) - f32::from(y)))
                .fold(200.0, f32::min);
            let water = shore.get(x, y)?;
            let region = match world.region(x, y)? {
                Region::Meadow => 0.0,
                Region::Forest => 8.0,
                Region::Marsh | Region::Rocky => 40.0,
            };
            let middle = length(f32::from(x), f32::from(y)) * 0.04;
            let reach = (water - 9.0).abs().mul_add(2.0, (cave - 18.0).abs());
            Some((reach + region + middle, cell))
        })
        .collect();
    choices.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let handy = choices
        .iter()
        .map(|(_, cell)| *cell)
        // Neighbors are alike, so only some of them are looked at.
        .filter(|c| c.0.rem_euclid(4) == 0 && c.1.rem_euclid(4) == 0)
        .filter(|cell| dry_and_flat(world, *cell, 4))
        .take(TRIES)
        .find(|cell| is_handy(world, *cell));
    if let Some(cell) = handy {
        return cell;
    }
    // Failing that, any reachable ground will do, the flatter the better.
    [5, 3, 1, 0]
        .into_iter()
        .find_map(|radius| {
            let mut choices = choices.iter().map(|(_, cell)| *cell);
            choices.find(|cell| dry_and_flat(world, *cell, radius))
        })
        .unwrap_or_default()
}

/// Whether a short walk leads to a cave, to water and to enough free ground for the essentials.
fn is_handy(world: &World, start: Cell) -> bool {
    let steps = walk(world, start, OUTING);
    let wet = |cell: Cell| {
        SIDES
            .iter()
            .any(|way| world.block(cell.offset(*way, 0)) == Some(Block::Floor(Terrain::Water)))
    };
    let free = |c: &Cell| c.2 == start.2 && plain(world.block(*c));
    steps.keys().filter(|c| free(c)).count() >= ROOM
        && steps.keys().any(|c| c.2 < 0)
        && steps.keys().any(|c| wet(*c))
}

fn dry_and_flat(world: &World, cell: Cell, radius: i16) -> bool {
    disk(cell.0, cell.1, radius).all(|(x, y, _)| {
        world.top(x, y, TOP).is_some_and(|(c, b)| {
            c.2 == cell.2
                && matches!(b, Block::Floor(kind) if !matches!(kind, Terrain::Water | Terrain::Ford))
        })
    })
}

pub fn place(world: &mut World) {
    let start = world.start;
    for (x, y, _) in disk(start.0, start.1, 4) {
        cover(world, x, y, Terrain::Ground);
    }
    essentials(world);
    patches(world);
    veins(world);
}

/// Replaces what covers dry ground. Water, ramps and tunnels stay.
fn cover(world: &mut World, x: i16, y: i16, kind: Terrain) {
    if let Some((cell, Block::Floor(old))) = world.top(x, y, TOP) {
        if cell.2 >= 0 && !matches!(old, Terrain::Water | Terrain::Ford) {
            world.set(cell, Block::Floor(kind));
        }
    }
}

/// Number of steps from a place to every cell within a walking distance.
fn walk(world: &World, start: Cell, limit: u16) -> HashMap<Cell, u16> {
    let mut steps = HashMap::from([(start, 0)]);
    let mut frontier = VecDeque::from([start]);
    while let Some(cell) = frontier.pop_front() {
        let next = steps.get(&cell).copied().unwrap_or(0_u16).saturating_add(1);
        if next > limit {
            continue;
        }
        for (other, _) in world.neighbors(cell) {
            if let Entry::Vacant(slot) = steps.entry(other) {
                slot.insert(next);
                frontier.push_back(other);
            }
        }
    }
    steps
}

/// One small patch of everything needed at first, at a different place on every map.
fn essentials(world: &mut World) {
    let seed = world.seed;
    let mut spots: Vec<_> = walk(world, world.start, *NEAR.end())
        .into_iter()
        .filter(|(cell, steps)| NEAR.contains(steps) && plain(world.block(*cell)))
        .filter(|(cell, _)| world.outdoors(*cell))
        .map(|(cell, _)| cell)
        .collect();
    spots.sort_by_key(|c| (roll(c.0, c.1, 20, seed), *c));
    let mut taken: Vec<Cell> = Vec::new();
    for kind in [
        Terrain::Deposit(Ore::Iron, Grade::Fair),
        Terrain::Deposit(Ore::Copper, Grade::Fair),
        Terrain::Deposit(Ore::Coal, Grade::Fair),
        Terrain::Boulder,
        Terrain::Pine,
        Terrain::Berries,
    ] {
        // Room for the whole patch first, then whatever is left.
        let spot = [(2, 7.0), (1, 5.0), (0, 3.0)]
            .into_iter()
            .find_map(|(radius, gap)| {
                spots.iter().copied().find(|spot| {
                    dry_and_flat(world, *spot, radius)
                        && taken.iter().all(|t| distance(*spot, *t) >= gap)
                        && settle(world, *spot, kind, &taken)
                })
            });
        taken.extend(spot);
    }
}

/// Lays a small patch, unless it would close the way to the cave or to another patch.
fn settle(world: &mut World, spot: Cell, kind: Terrain, taken: &[Cell]) -> bool {
    let mut before = Vec::new();
    for (x, y, far) in disk(spot.0, spot.1, 2) {
        let pick = chance(x, y, 21, world.seed);
        let covered = match kind {
            // Trees and boulders leave ways between them.
            Terrain::Pine | Terrain::Boulder => far < 0.5 || pick < 0.45,
            Terrain::Berries => far < 0.5 || pick < 0.3,
            _ => pick.mul_add(0.9, far) < 2.3,
        };
        if covered {
            before.extend(world.top(x, y, TOP));
            cover(world, x, y, kind);
        }
    }
    let fine = kind.open() || {
        let steps = walk(world, world.start, OUTING);
        steps.keys().any(|c| c.2 < 0) && taken.iter().all(|t| near(&steps, *t))
    };
    if !fine {
        for (cell, block) in before {
            world.set(cell, block);
        }
    }
    fine
}

/// Whether a walk leads to a place or right next to it.
fn near(steps: &HashMap<Cell, u16>, place: Cell) -> bool {
    steps.contains_key(&place)
        || SIDES
            .iter()
            .any(|way| steps.contains_key(&place.offset(*way, 0)))
}

fn distance(a: Cell, b: Cell) -> f32 {
    length(
        f32::from(a.0) - f32::from(b.0),
        f32::from(a.1) - f32::from(b.1),
    )
}

/// From 0 at the start to 1 far away.
fn remoteness(world: &World, x: i16, y: i16) -> f32 {
    (distance(world.start, Cell(x, y, 0)) / FAR).min(1.0)
}

fn grade(value: f32) -> Grade {
    if value > 0.72 {
        Grade::Rich
    } else if value > 0.36 {
        Grade::Fair
    } else {
        Grade::Poor
    }
}

/// A random point in every square of the given size.
fn scatter(size: i16, purpose: u8, seed: u16) -> impl Iterator<Item = (i16, i16)> {
    let squares = move || LOW.div_euclid(size)..=HIGH.div_euclid(size);
    let place = move |square: i16, luck: u32| {
        let shift = luck
            .checked_rem(u32::from(size.unsigned_abs()))
            .unwrap_or(0);
        square
            .saturating_mul(size)
            .saturating_add(i16::try_from(shift).unwrap_or(0))
    };
    squares().flat_map(move |v| {
        squares().map(move |u| {
            let luck = roll(u, v, purpose, seed);
            (place(u, luck >> 16), place(v, luck & 0xffff))
        })
    })
}

/// Patches on the surface. Each region has its own.
fn patches(world: &mut World) {
    let seed = world.seed;
    for (x, y) in scatter(26, 22, seed) {
        let far = remoteness(world, x, y);
        let Some(region) = world.region(x, y) else {
            continue;
        };
        let ore = |ore| {
            Some(Terrain::Deposit(
                ore,
                grade(chance(x, y, 23, seed).mul_add(0.4, far * 0.75)),
            ))
        };
        let luck = chance(x, y, 24, seed);
        let kind = match region {
            Region::Rocky if luck < 0.4 => ore(Ore::Iron),
            Region::Rocky if luck < 0.65 => ore(Ore::Coal),
            Region::Rocky if luck < 0.85 => ore(Ore::Copper),
            Region::Forest if luck < 0.25 => ore(Ore::Coal),
            Region::Meadow if luck < 0.25 => ore(Ore::Copper),
            Region::Meadow if luck < 0.35 => ore(Ore::Iron),
            Region::Marsh if luck < 0.75 => Some(Terrain::Clay),
            _ => None,
        };
        let near = distance(world.start, Cell(x, y, 0)) < QUIET;
        if let (Some(kind), false) = (kind, near) {
            let size = far.mul_add(2.8, chance(x, y, 25, seed)) + 1.2;
            for (u, v, away) in disk(x, y, 5) {
                if chance(u, v, 21, seed).mul_add(1.1, away) < size + 0.4 {
                    cover(world, u, v, kind);
                }
            }
        }
    }
}

/// The ore that a level holds. Each one has its own depth.
const fn ore_at(level: i16, luck: u32) -> Ore {
    match (level, luck % 10) {
        (0.., 0..=5) | (-3..=-1, 0..=4) | (-4, 0..=2) => Ore::Coal,
        (0.. | -1, _) | (-3..=-2, 5..=8) | (-5..=-4, 0..=4) => Ore::Copper,
        (-7..=-6, 8..=9) | (..=-8, 6..=9) => Ore::Gold,
        _ => Ore::Iron,
    }
}

/// Veins in the rock, two levels thick. They show in the floor of the caves that cross them.
fn veins(world: &mut World) {
    let seed = world.seed;
    for (level, purpose) in (BOTTOM..TOP).zip(40..) {
        for (x, y) in scatter(18, purpose, seed) {
            let rocky = world.region(x, y) == Some(Region::Rocky);
            if chance(x, y, purpose, seed) > if rocky { 0.6 } else { 0.38 } {
                continue;
            }
            let far = remoteness(world, x, y);
            let depth = f32::from(level.min(0)) / f32::from(BOTTOM);
            let ore = ore_at(level, roll(x, y, 26, seed) >> 8);
            let rich = chance(x, y, 27, seed).mul_add(0.3, far.mul_add(0.5, depth * 0.35));
            let grade = grade(rich);
            let size = far.mul_add(1.6, chance(x, y, 28, seed) * 1.5) + 1.2;
            for (z, shrink) in [(level, 0.0), (level.saturating_add(1), 0.8)] {
                for (u, v, away) in disk(x, y, 5) {
                    if chance(u, v, purpose, seed).mul_add(1.2, away) + shrink > size + 0.5 {
                        continue;
                    }
                    let cell = Cell(u, v, z);
                    match world.block(cell) {
                        Some(Block::Solid(Rock::Stone | Rock::Basalt)) => {
                            world.set(cell, Block::Solid(Rock::Ore(ore, grade)));
                        }
                        Some(Block::Floor(Terrain::Stone)) => {
                            world.set(cell, Block::Floor(Terrain::Deposit(ore, grade)));
                        }
                        _ => {}
                    }
                }
            }
        }
    }
}
