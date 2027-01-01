//! Makes sure that the player can walk from one place to another.

use super::{kept, noise::columns};
use crate::world::{Block, Cell, Direction, SIDES, TOP, Terrain, World};
use std::collections::HashMap;

/// The parts of the map that one can walk and swim through without a break.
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

/// Whether a ramp can be dug into the bank that stands one level above some water.
fn can_land(world: &World, water: Cell, way: Direction) -> bool {
    let bank = water.offset(way, 0);
    world.block(water) == Some(Block::Floor(Terrain::Water))
        && world.block(bank).is_some_and(Block::solid)
        && plain(world.block(bank.offset((0, 0), 1)))
        && world.outdoors(bank.offset((0, 0), 1))
        && world.open(bank.offset(way, 1))
        // No other ramp may lose the ground that it leads to.
        && SIDES.iter().all(|side| {
            [0, 1]
                .iter()
                .all(|up| !matches!(world.block(bank.offset(*side, *up)), Some(Block::Ramp(_))))
        })
}

/// Digs that ramp. The column keeps the height that its neighbors in the next plot know.
fn land(world: &mut World, water: Cell, way: Direction) {
    let bank = water.offset(way, 0);
    world.set(bank.offset((0, 0), 1), Block::Air);
    world.set(bank, Block::Ramp(way));
}

/// Adds ramps to slopes. Some are scattered at random, and the others go wherever two places would
/// stay apart. In the same way, no water is left without a way out for a swimmer.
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
            if can_land(world, cell, way) && kept(cell.0, cell.1, 3) {
                waters.push((cell, way));
            }
        }
    }
    slopes.sort_by_key(|(c, _)| anchor.roll(c.0, c.1, 11));
    waters.sort_by_key(|(c, _)| anchor.roll(c.0, c.1, 12));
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
    }
    for (cell, way) in &waters {
        let up = cell.offset(*way, 0).offset(*way, 1);
        if !zones.joined(*cell, up) && can_land(world, *cell, *way) {
            land(world, *cell, *way);
            zones.join(*cell, up);
        }
    }
}
