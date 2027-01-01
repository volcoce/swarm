//! Makes sure that the player can walk from one place to another.

use super::{kept, noise::columns};
use crate::world::{Block, Cell, Direction, Region, SIDES, TOP, Terrain, World};
use std::collections::HashMap;

/// Widest water that a ford crosses.
const FORD: i16 = 12;

/// The parts of the map that can be walked without a break.
pub struct Zones {
    /// Number of the zone of each cell, or zero. Slices without any open cell stay empty.
    label: Vec<Vec<u32>>,
    /// A zone that was joined to another one points to it.
    parent: HashMap<u32, u32>,
    size: HashMap<u32, u32>,
}

impl Zones {
    /// The zones of the cells that fit.
    pub fn of(world: &World, fits: impl Fn(Cell) -> bool) -> Self {
        let mut zones = Self {
            label: Vec::new(),
            parent: HashMap::new(),
            size: HashMap::new(),
        };
        let mut last = 0_u32;
        for (x, y) in columns() {
            for (cell, block) in world.detail(x, y) {
                if block.open() && zones.raw(cell) == 0 && fits(cell) {
                    last = last.saturating_add(1);
                    let size = zones.flood(world, cell, last, &fits);
                    zones.size.insert(last, size);
                }
            }
        }
        zones
    }

    fn raw(&self, cell: Cell) -> u32 {
        World::slot(cell)
            .and_then(|(slice, place)| self.label.get(slice)?.get(place).copied())
            .unwrap_or(0)
    }

    fn mark(&mut self, cell: Cell, zone: u32) {
        let Some((slice, place)) = World::slot(cell) else {
            return;
        };
        if self.label.len() <= slice {
            self.label.resize(slice.saturating_add(1), Vec::new());
        }
        if let Some(labels) = self.label.get_mut(slice) {
            if labels.is_empty() {
                labels.resize(World::slice(), 0);
            }
            if let Some(slot) = labels.get_mut(place) {
                *slot = zone;
            }
        }
    }

    fn flood(&mut self, world: &World, from: Cell, zone: u32, fits: &impl Fn(Cell) -> bool) -> u32 {
        let mut frontier = vec![from];
        let mut size = 0_u32;
        self.mark(from, zone);
        while let Some(cell) = frontier.pop() {
            size = size.saturating_add(1);
            for (next, _) in world.neighbors(cell) {
                if self.raw(next) == 0 && fits(next) {
                    self.mark(next, zone);
                    frontier.push(next);
                }
            }
        }
        size
    }

    fn root(&mut self, zone: u32) -> u32 {
        let mut root = zone;
        while let Some(next) = self.parent.get(&root) {
            root = *next;
        }
        if root != zone {
            self.parent.insert(zone, root);
        }
        root
    }

    pub fn zone(&mut self, cell: Cell) -> u32 {
        let raw = self.raw(cell);
        self.root(raw)
    }

    pub fn size(&mut self, cell: Cell) -> u32 {
        let zone = self.zone(cell);
        self.size.get(&zone).copied().unwrap_or(0)
    }

    pub fn joined(&mut self, a: Cell, b: Cell) -> bool {
        self.zone(a) == self.zone(b)
    }

    pub fn join(&mut self, a: Cell, b: Cell) {
        let (a, b) = (self.zone(a), self.zone(b));
        if a == b || a == 0 || b == 0 {
            return;
        }
        let count = |z| self.size.get(&z).copied().unwrap_or(0);
        let (small, large) = if count(a) < count(b) { (a, b) } else { (b, a) };
        let total = count(a).saturating_add(count(b));
        self.size.insert(large, total);
        self.parent.insert(small, large);
    }
}

pub const fn back((dx, dy): Direction) -> Direction {
    (dx.saturating_neg(), dy.saturating_neg())
}

/// Ground that a ramp may replace.
pub fn plain(block: Option<Block>) -> bool {
    match block {
        Some(Block::Floor(Terrain::Plant(plant))) => !plant.tree(),
        Some(Block::Floor(kind)) => matches!(kind, Terrain::Ground | Terrain::Sapling(_)),
        _ => false,
    }
}

fn can_climb(world: &World, cell: Cell, way: Direction) -> bool {
    plain(world.block(cell))
        && world.block(cell.offset((0, 0), 1)) == Some(Block::Air)
        && world.block(cell.offset(way, 0)).is_some_and(Block::solid)
        && world.open(cell.offset(way, 1))
        && world.open(cell.offset(back(way), 0))
}

/// The far bank of the river that starts next to a cell. The sea has no fords.
fn far_bank(world: &World, cell: Cell, way: Direction) -> Option<Cell> {
    let mut at = cell.offset(way, 0);
    for _ in 0..=FORD {
        if world.region(at.0, at.1).is_some_and(Region::ocean) {
            return None;
        }
        match world.block(at)? {
            Block::Floor(Terrain::Water) => at = at.offset(way, 0),
            Block::Floor(kind) if kind.open() && at != cell.offset(way, 0) => return Some(at),
            _ => return None,
        }
    }
    None
}

/// Whether a line of water runs across a river rather than along its bank.
fn crosses(world: &World, cell: Cell, way: Direction, bank: Cell) -> bool {
    let width = cell.0.abs_diff(bank.0).max(cell.1.abs_diff(bank.1));
    let half = i16::try_from(width).unwrap_or(0).div_euclid(2);
    let middle = cell.offset((way.0.saturating_mul(half), way.1.saturating_mul(half)), 0);
    let side = (way.1, way.0);
    width < 4
        || [side, back(side)]
            .iter()
            .all(|side| world.block(middle.offset(*side, 0)) == Some(Block::Floor(Terrain::Water)))
}

/// Adds ramps to slopes and fords to rivers. Some are scattered at random, and the others
/// go wherever two places would stay apart.
pub fn join_surface(world: &mut World, zones: &mut Zones) {
    let anchor = world.anchor;
    let mut slopes = Vec::new();
    let mut waters = Vec::new();
    for (x, y) in columns().filter(|(x, y)| kept(*x, *y, 1)) {
        let Some((cell, block)) = world.top(x, y, TOP).filter(|(_, b)| b.open()) else {
            continue;
        };
        for way in SIDES {
            if plain(Some(block)) && can_climb(world, cell, way) {
                slopes.push((cell, way));
            }
            // Each crossing is found once, from its north or west bank.
            if way == (1, 0) || way == (0, 1) {
                if let Some(bank) = far_bank(world, cell, way).filter(|b| kept(b.0, b.1, 1)) {
                    waters.push((cell, way, bank));
                }
            }
        }
    }
    slopes.sort_by_key(|(c, _)| anchor.roll(c.0, c.1, 11));
    waters.sort_by_key(|(c, _, _)| anchor.roll(c.0, c.1, 12));
    for scattered in [true, false] {
        for (cell, way) in &slopes {
            let up = cell.offset(*way, 1);
            // Neighbors share their luck, so that ramps come out a few tiles wide.
            let wanted = if scattered {
                anchor.chance(cell.0.div_euclid(3), cell.1.div_euclid(3), 13) < 0.22
            } else {
                !zones.joined(*cell, up)
            };
            if wanted && can_climb(world, *cell, *way) {
                world.set(*cell, Block::Ramp(*way));
                zones.join(*cell, up);
            }
        }
        for (cell, way, bank) in &waters {
            let wanted = if scattered {
                anchor.chance(cell.0, cell.1, 14) < 0.015 && crosses(world, *cell, *way, *bank)
            } else {
                !zones.joined(*cell, *bank)
            };
            if wanted && far_bank(world, *cell, *way) == Some(*bank) {
                let mut at = cell.offset(*way, 0);
                while at != *bank {
                    world.set(at, Block::Floor(Terrain::Ford));
                    at = at.offset(*way, 0);
                }
                zones.join(*cell, *bank);
            }
        }
    }
}
