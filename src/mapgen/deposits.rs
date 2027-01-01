//! Chooses where the player starts, then places what they can collect. Ore lies inside the rock and
//! only shows where a cave or a cliff cuts through it. Deposits grow larger and richer away from
//! the start.

use super::{
    caves::{Opening, lay},
    geology::{layer_at, ore_in},
    kept,
    links::{Zones, back, plain},
    noise::{Anchor, Grid, HIGH, LOW, columns, disk, length},
    scene::Shore,
};
use crate::region::Salt;
use crate::world::{Block, Cell, DEEP, Grade, Ore, Region, Rock, SIDES, TOP, Terrain, World};
use std::collections::{HashMap, VecDeque, hash_map::Entry};

/// How far from the middle of the first plot the player may start.
const CENTRAL: i16 = 130;
/// Distance at which deposits stop getting better.
const FAR: f32 = 230.0;
/// Depth, in levels, at which they stop getting better.
const LOW_DOWN: f32 = 50.0;
/// The deepest veins, in levels below the ground.
const LOWEST: i16 = 56;
/// Walking distance within which the essentials are found.
const NEAR: std::ops::RangeInclusive<u16> = 8..=24;
/// Walking distance within which there is a cave and water.
const OUTING: u16 = 55;
/// Walking distance within which that cave shows its first ores.
const VISIT: u16 = 80;
/// Cave tiles needed within that distance.
const GALLERY: usize = 90;
/// Free tiles needed around the start.
const ROOM: usize = 350;
/// How many good places are looked at closely before settling for less.
const TRIES: u16 = 600;
/// How many entrances are tried for the start, and how far apart they lie.
const DOORS: usize = 20;
const APART: f32 = 40.0;
/// Distance to fresh water beyond which a start counts as dry.
const REACH: f32 = 60.0;

/// Whether a cave opens close enough to the middle of a plot for the start.
pub const fn central(opening: &Opening) -> bool {
    let Cell(x, y, _) = opening.out;
    x.abs() <= CENTRAL && y.abs() <= CENTRAL
}

/// The start always has an entrance to a cave. It is the most natural one that has a good meadow
/// next to it, and it is the only one of the plot.
pub fn open_start(
    world: &mut World,
    zones: &mut Zones,
    openings: &[Opening],
    shore: &Grid<Shore>,
) -> Cell {
    let mut tried: Vec<Cell> = Vec::new();
    let mut best: Option<(Rank, Cell, &Opening)> = None;
    // Those close to water come first.
    let wet = |o: &&Opening| {
        let far = shore.get(o.out.0, o.out.1);
        far.is_some_and(|s| s.far <= REACH)
    };
    let (close, dry): (Vec<_>, Vec<_>) = openings.iter().partition(wet);
    for opening in close.into_iter().chain(dry) {
        let Opening { foot, out, .. } = *opening;
        if !central(opening) || tried.iter().any(|t| distance(*t, out) < APART) {
            continue;
        }
        tried.push(out);
        let inside = walk(world, foot, VISIT.saturating_sub(OUTING));
        if best.is_some() && inside.keys().filter(|c| below(world, **c)).count() < GALLERY {
            continue;
        }
        let before = opening.dig(world);
        let found = choose_start(world, zones, &[out], shore);
        lay(world, before);
        if let Some((rank, cell)) = found {
            // Where no cave lies close to water, the start is at the water, and the cave is further.
            let closer = |known: Rank, at: Cell, other: &Opening| {
                known == rank && distance(at, other.out) > distance(cell, out)
            };
            if best
                .as_ref()
                .is_none_or(|(known, at, other)| rank > *known || closer(*known, *at, other))
            {
                best = Some((rank, cell, opening));
            }
        }
        if tried.len() >= DOORS || best.as_ref().is_some_and(|(rank, ..)| *rank == Rank::Full) {
            break;
        }
    }
    if let Some((_, cell, opening)) = best {
        opening.dig(world);
        opening.seep(world);
        return cell;
    }
    // A plot without caves, or without any good meadow.
    choose_start(world, zones, &[], shore)
        .map_or_else(|| any_ground(world, zones), |(_, cell)| cell)
}

/// A flat meadow with water and a cave entrance close by.
fn choose_start(
    world: &World,
    zones: &mut Zones,
    mouths: &[Cell],
    shore: &Grid<Shore>,
) -> Option<(Rank, Cell)> {
    let main = mainland(world, zones);
    let mut choices: Vec<_> = columns()
        .filter(|(x, y)| x.abs() <= CENTRAL && y.abs() <= CENTRAL)
        .filter_map(|(x, y)| {
            let (cell, block) = world.top(x, y, TOP)?;
            if !plain(Some(block)) || zones.zone(cell) != main {
                return None;
            }
            let cave = closest(mouths, cell);
            let water = shore.get(x, y)?.far;
            let region = match world.region(x, y)? {
                Region::Grassland(_) | Region::Savanna(_) | Region::Shrubland(_) => 0.0,
                Region::Broadleaf | Region::Conifers(_) => 8.0,
                Region::Taiga => 25.0,
                region if region.peak() || region.wetland() => 45.0,
                _ => 35.0,
            };
            let middle = length(f32::from(x), f32::from(y)) * 0.04;
            let reach = (water - 14.0).abs().mul_add(1.5, (cave - 22.0).abs());
            Some((reach + region + middle, cell))
        })
        .collect();
    choices.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let mut best: Option<(Rank, Cell)> = None;
    let mut tries = 0_u16;
    // Between steep hills, a smaller clearing has to do.
    let clearings = [(4, 4), (3, 3), (2, 2)];
    let looks = clearings
        .iter()
        .flat_map(|look| choices.iter().map(move |(_, cell)| (look, *cell)));
    for ((radius, apart), cell) in looks {
        // Neighbors are alike, so only some of them are looked at.
        let apart = |v: i16| v.rem_euclid(*apart) != 0;
        if *radius < 4 && best.is_some_and(|(rank, _)| rank >= Rank::Watered) {
            break;
        }
        if apart(cell.0) || apart(cell.1) || !dry_and_flat(world, cell, *radius) {
            continue;
        }
        // A diagonal step counts as one, but leads further.
        let cave = closest(mouths, cell) <= f32::from(OUTING) * 1.42;
        let water = shore.get(cell.0, cell.1).is_some_and(|s| s.far <= REACH);
        let hope = match (cave, water) {
            (true, true) => Rank::Full,
            (true, false) => Rank::Cave,
            (false, true) => Rank::Water,
            (false, false) => continue,
        };
        if best.is_some_and(|(rank, _)| rank >= hope) {
            continue;
        }
        if let Some(rank) = rank_of(world, cell) {
            if best.is_none_or(|(known, _)| rank > known) {
                best = Some((rank, cell));
            }
        }
        tries = tries.saturating_add(1);
        if tries >= TRIES || best.is_some_and(|(rank, _)| rank == Rank::Full) {
            break;
        }
    }
    best
}

/// The zone of the largest piece of ground.
fn mainland(world: &World, zones: &mut Zones) -> u32 {
    columns()
        .filter(|(x, y)| kept(*x, *y, 0))
        .filter_map(|(x, y)| world.top(x, y, TOP))
        .map(|(c, _)| (zones.size(c), zones.zone(c)))
        .max()
        .map_or(0, |(_, zone)| zone)
}

/// Any ground of the mainland, the flatter and the closer to the middle the better.
fn any_ground(world: &World, zones: &mut Zones) -> Cell {
    let main = mainland(world, zones);
    let mut choices: Vec<_> = columns()
        .filter(|(x, y)| x.abs() <= CENTRAL && y.abs() <= CENTRAL)
        .filter_map(|(x, y)| world.top(x, y, TOP))
        .filter(|(cell, block)| plain(Some(*block)) && zones.zone(*cell) == main)
        .map(|(cell, _)| cell)
        .collect();
    choices.sort_by(|a, b| {
        let far = |c: &Cell| length(f32::from(c.0), f32::from(c.1));
        far(a).total_cmp(&far(b)).then(a.cmp(b))
    });
    [5, 3, 1, 0]
        .into_iter()
        .find_map(|radius| {
            let mut choices = choices.iter().copied();
            choices.find(|cell| dry_and_flat(world, *cell, radius))
        })
        .unwrap_or_default()
}

/// What a start offers, from the least to the best.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Cave,
    Water,
    /// Water and a small cave.
    Watered,
    /// Water, and a cave large enough to hold the first ore.
    Full,
}

/// What a short walk leads to, if there is a cave and enough free ground for the essentials.
fn rank_of(world: &World, start: Cell) -> Option<Rank> {
    let steps = walk(world, start, OUTING);
    let fresh = |cell: Cell| {
        SIDES.iter().map(|way| cell.offset(*way, 0)).any(|c| {
            world.block(c) == Some(Block::Floor(Terrain::Water))
                && world.salt(c.0, c.1) == Salt::Fresh
        })
    };
    let free = |c: &Cell| c.2 == start.2 && plain(world.block(*c));
    if steps.keys().filter(|c| free(c)).count() < ROOM {
        return None;
    }
    let cave = steps.keys().any(|c| below(world, *c));
    let water = steps.keys().any(|c| fresh(*c));
    if !cave || !water {
        return if cave {
            Some(Rank::Cave)
        } else {
            water.then_some(Rank::Water)
        };
    }
    let gallery = walk(world, start, VISIT)
        .keys()
        .filter(|c| below(world, **c))
        .count();
    Some(if gallery >= GALLERY {
        Rank::Full
    } else {
        Rank::Watered
    })
}

/// Whether a cell lies in a cave.
fn below(world: &World, cell: Cell) -> bool {
    matches!(
        world.block(cell),
        Some(Block::Floor(Terrain::Stone | Terrain::Deposit(..)))
    ) && !world.outdoors(cell)
}

/// Distance from a place to the closest cave entrance.
fn closest(mouths: &[Cell], cell: Cell) -> f32 {
    mouths
        .iter()
        .map(|m| {
            length(
                f32::from(m.0) - f32::from(cell.0),
                f32::from(m.1) - f32::from(cell.1),
            )
        })
        .fold(200.0, f32::min)
}

fn dry_and_flat(world: &World, cell: Cell, radius: i16) -> bool {
    disk(cell.0, cell.1, radius).all(|(x, y, _)| {
        world.top(x, y, TOP).is_some_and(|(c, b)| {
            c.2 == cell.2
                && matches!(b, Block::Floor(kind) if !matches!(kind, Terrain::Water | Terrain::Ice))
        })
    })
}

/// Clears the start and puts what the player needs around it.
pub fn supply(world: &mut World, needs: [Terrain; 2]) {
    let start = world.start;
    for (x, y, _) in disk(start.0, start.1, 4) {
        cover(world, x, y, Terrain::Ground);
    }
    essentials(world, needs);
}

/// Places the clay and the ores. They only depend on the ground and on how far the start lies.
pub fn bury(world: &mut World, shore: &Grid<Shore>) {
    clay(world, shore);
    veins(world);
}

/// Replaces what covers dry ground. Water, ramps and tunnels stay.
fn cover(world: &mut World, x: i16, y: i16, kind: Terrain) {
    if let Some((cell, Block::Floor(old))) = world.top(x, y, TOP) {
        if !matches!(old, Terrain::Water | Terrain::Ice | Terrain::Stone) {
            world.set(cell, Block::Floor(kind));
        }
    }
}

/// Number of steps from a place to every cell within a walking distance, with dry feet.
pub fn walk(world: &World, start: Cell, limit: u16) -> HashMap<Cell, u16> {
    let mut steps = HashMap::from([(start, 0)]);
    let mut frontier = VecDeque::from([start]);
    while let Some(cell) = frontier.pop_front() {
        let next = steps.get(&cell).copied().unwrap_or(0_u16).saturating_add(1);
        if next > limit {
            continue;
        }
        for (other, _) in world.neighbors(cell) {
            if world.block(other) == Some(Block::Floor(Terrain::Water)) {
                continue;
            }
            if let Entry::Vacant(slot) = steps.entry(other) {
                slot.insert(next);
                frontier.push_back(other);
            }
        }
    }
    steps
}

/// A grove and a few plants to eat from, at a different place on every map.
fn essentials(world: &mut World, needs: [Terrain; 2]) {
    let anchor = world.anchor;
    let mut spots: Vec<_> = walk(world, world.start, *NEAR.end())
        .into_iter()
        .filter(|(cell, steps)| NEAR.contains(steps) && plain(world.block(*cell)))
        .filter(|(cell, _)| world.outdoors(*cell) && kept(cell.0, cell.1, 3))
        .map(|(cell, _)| cell)
        .collect();
    spots.sort_by_key(|c| (anchor.roll(c.0, c.1, 20), *c));
    let mut taken: Vec<Cell> = Vec::new();
    for kind in needs {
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
    let cave = !kind.open()
        && walk(world, world.start, OUTING)
            .keys()
            .any(|c| below(world, *c));
    for (x, y, far) in disk(spot.0, spot.1, 2) {
        let pick = world.anchor.chance(x, y, 21);
        let covered = match kind {
            // Trees leave ways between them.
            kind if kind.tree() => far < 0.5 || pick < 0.45,
            _ => far < 0.5 || pick < 0.3,
        };
        // Nothing may block the top of a ramp.
        let top = world.top(x, y, TOP).is_some_and(|(cell, _)| {
            SIDES
                .iter()
                .any(|way| world.block(cell.offset(back(*way), -1)) == Some(Block::Ramp(*way)))
        });
        if covered && !top {
            before.extend(world.top(x, y, TOP));
            cover(world, x, y, kind);
        }
    }
    let fine = kind.open() || {
        let steps = walk(world, world.start, OUTING);
        (!cave || steps.keys().any(|c| below(world, *c))) && taken.iter().all(|t| near(&steps, *t))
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

/// A random point in every square of the given size. The squares lie at the same place in all plots.
fn scatter(size: i16, purpose: u8, anchor: Anchor) -> impl Iterator<Item = (i16, i16)> {
    let whole = |v: i32| i16::try_from(v.rem_euclid(i32::from(size))).unwrap_or(0);
    let (east, south) = (whole(anchor.east), whole(anchor.south));
    let squares = move || LOW.div_euclid(size)..=HIGH.div_euclid(size).saturating_add(1);
    let place = move |corner: i16, luck: u32| {
        let shift = luck
            .checked_rem(u32::from(size.unsigned_abs()))
            .unwrap_or(0);
        corner.saturating_add(i16::try_from(shift).unwrap_or(0))
    };
    squares().flat_map(move |v| {
        squares().map(move |u| {
            let corner = (
                u.saturating_mul(size).saturating_sub(east),
                v.saturating_mul(size).saturating_sub(south),
            );
            let luck = anchor.roll(corner.0, corner.1, purpose);
            (place(corner.0, luck >> 16), place(corner.1, luck & 0xffff))
        })
    })
}

/// Clay, where slow water left it: in the marshes and next to low water.
fn clay(world: &mut World, shore: &Grid<Shore>) {
    let anchor = world.anchor;
    let wet = |x, y| shore.get(x, y).is_some_and(|s| s.far <= 7.0);
    for (x, y) in scatter(20, 22, anchor) {
        if !world.region(x, y).is_some_and(Region::wetland) || !wet(x, y) {
            continue;
        }
        let size = remoteness(world, x, y).mul_add(1.8, anchor.chance(x, y, 25)) + 1.6;
        for (u, v, away) in disk(x, y, 5) {
            if anchor.chance(u, v, 21).mul_add(1.1, away) < size
                && world.region(u, v).is_some_and(Region::wetland)
            {
                cover(world, u, v, Terrain::Clay);
            }
        }
    }
}

/// A body of ore in the rock. Coal lies in wide, flat seams. Metals fill long, narrow cracks
/// that lean as they go down.
struct Vein {
    ore: Ore,
    grade: Grade,
    /// The middle of its top.
    head: Cell,
    size: f32,
    /// The rock that it runs through. It stops where another layer starts.
    rock: Rock,
}

impl Vein {
    fn lay(&self, world: &mut World) {
        let anchor = world.anchor;
        let Cell(x, y, top) = self.head;
        let [side, turn, thick, _] = anchor.roll(x, y, 29).to_le_bytes();
        // Eight directions, as the cosine and sine of the angle.
        let (along, across) = match side % 4 {
            0 => (1.0, 0.0),
            1 => (0.924, 0.383),
            2 => (0.707, 0.707),
            _ => (0.383, 0.924),
        };
        let across = if turn < 128 { across } else { -across };
        let flat = self.ore == Ore::Coal;
        let (long, wide, levels) = if flat {
            (self.size.mul_add(1.7, 2.5), self.size.mul_add(1.2, 2.0), 2)
        } else {
            let width = self
                .size
                .mul_add(0.12, f32::from(thick).mul_add(0.002, 0.7));
            (self.size.mul_add(1.5, 2.0), width, 7)
        };
        for down in 0..levels {
            let z = top.saturating_sub(down);
            let lean = f32::from(down) * 0.6;
            for (u, v, _) in disk(x, y, 11) {
                let (dx, dy) = (f32::from(u) - f32::from(x), f32::from(v) - f32::from(y));
                let reach = dx.mul_add(along, dy * across) / long;
                let aside = (dy.mul_add(along, -(dx * across)) - lean) / wide;
                let ragged = anchor.chance(u, v, 30).mul_add(0.35, 0.8);
                if super::noise::length(reach, aside) < ragged {
                    self.fill(world, Cell(u, v, z));
                }
            }
        }
    }

    /// Ore replaces stone, and shows in the floor of a cave that crosses it.
    fn fill(&self, world: &mut World, cell: Cell) {
        match world.block(cell) {
            Some(Block::Solid(rock)) if rock == self.rock => {
                world.set(cell, Block::Solid(Rock::Ore(self.ore, self.grade)));
            }
            Some(Block::Floor(Terrain::Stone))
                if self.rock == layer_at(world, cell) && !world.outdoors(cell) =>
            {
                world.set(cell, Block::Floor(Terrain::Deposit(self.ore, self.grade)));
            }
            _ => {}
        }
    }
}

fn veins(world: &mut World) {
    let anchor = world.anchor;
    let highest = columns()
        .filter_map(|(x, y)| Some(world.column(x, y)?.ground))
        .max()
        .unwrap_or(0);
    for level in DEEP..highest {
        let high = level.saturating_add(world.datum);
        if high.rem_euclid(4) != 0 {
            continue;
        }
        // Each level has its own luck.
        let purpose = u8::try_from(high.div_euclid(4).rem_euclid(50)).unwrap_or(0);
        let purpose = purpose.saturating_add(40);
        let turn = anchor.with(anchor.seed ^ high.unsigned_abs().wrapping_mul(0x9e37));
        for (x, y) in scatter(30, purpose, turn) {
            let luck = |purpose| turn.chance(x, y, purpose);
            let ground = world.column(x, y).map_or(DEEP, |c| c.ground);
            let deep = ground.saturating_sub(level);
            if !(1..=LOWEST).contains(&deep) || luck(24) > 0.4 {
                continue;
            }
            let far = remoteness(world, x, y);
            let rich = f32::from(deep) / LOW_DOWN;
            let rich = luck(27).mul_add(0.3, far.mul_add(0.25, rich.min(1.0) * 0.6));
            let head = Cell(x, y, level);
            let rock = layer_at(world, head);
            let kind = turn.roll(x, y, 26) >> 8;
            let Some(ore) = ore_in(rock, deep, kind) else {
                continue;
            };
            Vein {
                ore,
                rock,
                grade: grade(rich),
                head,
                size: far.mul_add(1.6, luck(28) * 1.8) + 0.8,
            }
            .lay(world);
        }
    }
}

/// Copper in the cave next to the start. Iron, coal and gold lie deeper, where the rock has them.
pub fn first_ores(world: &mut World) {
    let anchor = world.anchor;
    let spots = |limit| -> Vec<Cell> {
        walk(world, world.start, limit)
            .into_iter()
            .filter(|(cell, _)| kept(cell.0, cell.1, 5) && below(world, *cell))
            .filter(|(cell, _)| layer_at(world, *cell) != Rock::Earth)
            .map(|(cell, _)| cell)
            .collect()
    };
    let mut spots = [VISIT, VISIT * 2]
        .into_iter()
        .map(spots)
        .find(|spots| !spots.is_empty())
        .unwrap_or_default();
    spots.sort_by_key(|c| (anchor.roll(c.0, c.1, 31), *c));
    if let Some(spot) = spots.first().copied() {
        Vein {
            ore: Ore::Copper,
            grade: Grade::Poor,
            head: spot,
            rock: layer_at(world, spot),
            size: 1.0,
        }
        .lay(world);
    }
}
