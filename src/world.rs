//! The map and its movement rules. Nothing here knows how the map is drawn.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, VecDeque},
};

pub const EDGE: i16 = 64;
pub const BOTTOM: i16 = -3;
pub const TOP: i16 = 4;
const SIDE: usize = 129;
const LEVELS: usize = 8;

/// Travel costs of a straight and a diagonal step, in tenths of a tile.
const STRAIGHT: u32 = 10;
const DIAGONAL: u32 = 14;

pub type Direction = (i16, i16);

pub const SIDES: [Direction; 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const CORNERS: [Direction; 4] = [(-1, -1), (1, -1), (1, 1), (-1, 1)];

/// Column (east), row (south) and level (up).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell(pub i16, pub i16, pub i16);

impl Cell {
    pub const fn offset(self, (dx, dy): Direction, dz: i16) -> Self {
        Self(
            self.0.saturating_add(dx),
            self.1.saturating_add(dy),
            self.2.saturating_add(dz),
        )
    }

    fn index(self) -> Option<usize> {
        let place = |value: i16, low: i16, size: usize| {
            usize::try_from(value.checked_sub(low)?)
                .ok()
                .filter(|v| *v < size)
        };
        place(self.2, BOTTOM, LEVELS)?
            .checked_mul(SIDE)?
            .checked_add(place(self.1, -EDGE, SIDE)?)?
            .checked_mul(SIDE)?
            .checked_add(place(self.0, -EDGE, SIDE)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Grass,
    Stone,
    Pine,
    Rock,
    River,
    Bridge,
    Iron,
    Copper,
    Coal,
}

impl Terrain {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Grass => "Grassland",
            Self::Stone => "Stone floor",
            Self::Pine => "Forest",
            Self::Rock => "Rock",
            Self::River => "River",
            Self::Bridge => "Bridge",
            Self::Iron => "Iron",
            Self::Copper => "Copper",
            Self::Coal => "Coal",
        }
    }

    pub const fn open(self) -> bool {
        !matches!(self, Self::Pine | Self::Rock | Self::River)
    }
}

/// What fills one cell. A floor or a ramp stands at the bottom of its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Solid,
    Floor(Terrain),
    /// Climbs one level toward the given side.
    Ramp(Direction),
}

impl Block {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Air => "Open air",
            Self::Solid => "Solid rock",
            Self::Floor(terrain) => terrain.name(),
            Self::Ramp(_) => "Ramp",
        }
    }

    pub const fn open(self) -> bool {
        match self {
            Self::Air | Self::Solid => false,
            Self::Floor(terrain) => terrain.open(),
            Self::Ramp(_) => true,
        }
    }
}

pub struct World {
    pub seed: u16,
    blocks: Vec<Block>,
}

impl World {
    pub fn new(seed: u16) -> Self {
        let mut world = Self {
            seed,
            blocks: vec![Block::Air; SIDE.saturating_mul(SIDE).saturating_mul(LEVELS)],
        };
        crate::mapgen::fill(&mut world);
        world
    }

    pub fn set(&mut self, cell: Cell, block: Block) {
        if let Some(slot) = cell.index().and_then(|i| self.blocks.get_mut(i)) {
            *slot = block;
        }
    }

    /// The content of a cell, or nothing outside the map.
    pub fn block(&self, cell: Cell) -> Option<Block> {
        self.blocks.get(cell.index()?).copied()
    }

    pub fn open(&self, cell: Cell) -> bool {
        self.block(cell).is_some_and(Block::open)
    }

    /// The first thing met when looking straight down a column from a level.
    pub fn top(&self, x: i16, y: i16, level: i16) -> Option<(Cell, Block)> {
        (BOTTOM..=level).rev().find_map(|z| {
            let cell = Cell(x, y, z);
            self.block(cell)
                .filter(|b| *b != Block::Air)
                .map(|b| (cell, b))
        })
    }

    /// Whether nothing but air stands above a cell.
    pub fn outdoors(&self, cell: Cell) -> bool {
        self.top(cell.0, cell.1, TOP)
            .is_some_and(|(top, _)| top == cell)
    }

    /// The height on which somebody in this cell stands.
    pub fn footing(&self, cell: Cell) -> f32 {
        let half = matches!(self.block(cell), Some(Block::Ramp(_)));
        f32::from(u8::from(half)).mul_add(0.5, f32::from(cell.2))
    }

    /// Where one step leads. Ramps change level, and diagonals never cut a corner.
    pub fn step(&self, from: Cell, way: Direction) -> Option<Cell> {
        let flat = from.offset(way, 0);
        if way.0 != 0 && way.1 != 0 {
            let clear = self.open(flat)
                && self.open(from.offset((way.0, 0), 0))
                && self.open(from.offset((0, way.1), 0));
            return clear.then_some(flat);
        }
        if self.block(from) == Some(Block::Ramp(way)) {
            let up = from.offset(way, 1);
            return self.open(up).then_some(up);
        }
        if self.open(flat) {
            return Some(flat);
        }
        let down = from.offset(way, -1);
        let back = (way.0.saturating_neg(), way.1.saturating_neg());
        (self.block(flat) == Some(Block::Air) && self.block(down) == Some(Block::Ramp(back)))
            .then_some(down)
    }

    pub fn neighbors(&self, cell: Cell) -> impl Iterator<Item = (Cell, u32)> + '_ {
        let straight = SIDES.into_iter().map(|way| (way, STRAIGHT));
        let diagonal = CORNERS.into_iter().map(|way| (way, DIAGONAL));
        straight
            .chain(diagonal)
            .filter_map(move |(way, cost)| Some((self.step(cell, way)?, cost)))
    }

    /// A shortest route (A*), crossing levels by ramps where needed.
    pub fn path(&self, start: Cell, goal: Cell) -> Option<VecDeque<Cell>> {
        if !self.open(goal) || !self.open(start) {
            return None;
        }
        let mut frontier = BinaryHeap::from([Reverse((estimate(start, goal), 0_u32, start))]);
        let mut best = HashMap::from([(start, (0, start))]);
        while let Some(Reverse((_, cost, cell))) = frontier.pop() {
            if cell == goal {
                let mut result = VecDeque::new();
                let mut node = goal;
                while node != start {
                    result.push_front(node);
                    node = best.get(&node)?.1;
                }
                return Some(result);
            }
            if best.get(&cell).is_some_and(|(known, _)| *known < cost) {
                continue;
            }
            for (other, price) in self.neighbors(cell) {
                let total = cost.saturating_add(price);
                if best.get(&other).is_none_or(|(known, _)| total < *known) {
                    best.insert(other, (total, cell));
                    let rank = total.saturating_add(estimate(other, goal));
                    frontier.push(Reverse((rank, total, other)));
                }
            }
        }
        None
    }
}

fn estimate(from: Cell, to: Cell) -> u32 {
    let dx = u32::from(from.0.abs_diff(to.0));
    let dy = u32::from(from.1.abs_diff(to.1));
    let slant = dx.min(dy).saturating_mul(DIAGONAL);
    dx.abs_diff(dy)
        .saturating_mul(STRAIGHT)
        .saturating_add(slant)
}
