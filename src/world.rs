//! The map and its movement rules. Nothing here knows how the map is drawn.

use crate::mapgen::Planet;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet, VecDeque},
};

/// First and last column, and first and last row.
pub const LOW: i16 = -256;
pub const HIGH: i16 = 255;
pub const BOTTOM: i16 = -8;
pub const TOP: i16 = 7;
const LEVELS: usize = 16;

/// The map is stored in square pieces, so that it can grow without moving what exists.
const CHUNK: i16 = 32;
const CHUNK_AREA: usize = 1024;
const CHUNKS_PER_SIDE: usize = 16;
const CHUNKS: usize = 256;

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
}

/// Something to dig out, in a vein underground or in a patch on the surface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ore {
    Coal,
    Copper,
    Iron,
    Gold,
}

impl Ore {
    const fn name(self) -> &'static str {
        match self {
            Self::Coal => "coal",
            Self::Copper => "copper",
            Self::Iron => "iron",
            Self::Gold => "gold",
        }
    }
}

/// How much a deposit holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Grade {
    Poor,
    Fair,
    Rich,
}

impl Grade {
    const fn name(self) -> &'static str {
        match self {
            Self::Poor => "Poor",
            Self::Fair => "Fair",
            Self::Rich => "Rich",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Meadow,
    Forest,
    Rocky,
    Snow,
    Marsh,
    /// Cold woods.
    Taiga,
    Tundra,
    /// Land under ice all year.
    Glacier,
    /// Dry grass where winters are cold.
    Steppe,
    Savanna,
    Desert,
    Jungle,
    Beach,
    Shallows,
    Sea,
    /// Sea that stays frozen. It can be walked on.
    Ice,
}

impl Region {
    pub const ALL: [Self; 16] = [
        Self::Meadow,
        Self::Forest,
        Self::Rocky,
        Self::Snow,
        Self::Marsh,
        Self::Taiga,
        Self::Tundra,
        Self::Glacier,
        Self::Steppe,
        Self::Savanna,
        Self::Desert,
        Self::Jungle,
        Self::Beach,
        Self::Shallows,
        Self::Sea,
        Self::Ice,
    ];

    /// The tree that grows there.
    pub const fn tree(self) -> Terrain {
        match self {
            Self::Forest | Self::Meadow | Self::Marsh => Terrain::Oak,
            Self::Jungle | Self::Beach => Terrain::Palm,
            Self::Savanna => Terrain::Acacia,
            Self::Desert => Terrain::Cactus,
            _ => Terrain::Pine,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Meadow => "Meadow",
            Self::Forest => "Forest",
            Self::Rocky => "Mountain",
            Self::Snow => "Snowy peaks",
            Self::Marsh => "Marsh",
            Self::Taiga => "Taiga",
            Self::Tundra => "Tundra",
            Self::Glacier => "Ice cap",
            Self::Steppe => "Steppe",
            Self::Savanna => "Savanna",
            Self::Desert => "Desert",
            Self::Jungle => "Jungle",
            Self::Beach => "Beach",
            Self::Shallows => "Shallow sea",
            Self::Sea => "Sea",
            Self::Ice => "Sea ice",
        }
    }

    /// Whether its water is salt water.
    pub const fn salt(self) -> bool {
        matches!(self, Self::Shallows | Self::Sea | Self::Ice)
    }
}

/// A large part of the map that shares its layers of rock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Province {
    /// An old seabed under the lowlands.
    Basin,
    /// Folded rock under the mountains.
    Belt,
    /// Lava that covered older rock.
    Lava,
    /// Granite laid bare.
    Shield,
}

/// What solid ground is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rock {
    Earth,
    Sand,
    /// Old sand, pressed together. May hold coal.
    Sandstone,
    /// Laid down by old seas. May hold coal.
    Limestone,
    /// Old mud, folded and pressed.
    Slate,
    /// Changed by heat and weight.
    Gneiss,
    /// Cooled lava.
    Basalt,
    /// The base of everything. The only rock with gold.
    Granite,
    Ore(Ore, Grade),
}

/// What covers a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    /// Plain ground outdoors. Its look follows the region.
    Ground,
    /// The floor of a cave.
    Stone,
    Oak,
    Pine,
    Palm,
    Acacia,
    Cactus,
    Boulder,
    Berries,
    Reeds,
    Clay,
    Water,
    /// Shallow water that can be crossed on foot.
    Ford,
    /// The frozen sea.
    Ice,
    Deposit(Ore, Grade),
}

impl Terrain {
    fn name(self) -> String {
        match self {
            Self::Ground => "Open ground",
            Self::Stone => "Stone floor",
            Self::Oak => "Oak",
            Self::Pine => "Pine",
            Self::Palm => "Palm",
            Self::Acacia => "Acacia",
            Self::Cactus => "Cactus",
            Self::Boulder => "Boulder",
            Self::Berries => "Berry bush",
            Self::Reeds => "Reeds",
            Self::Clay => "Clay",
            Self::Water => "Water",
            Self::Ford => "Ford",
            Self::Ice => "Ice",
            Self::Deposit(ore, grade) => return format!("{} {}", grade.name(), ore.name()),
        }
        .to_owned()
    }

    pub const fn open(self) -> bool {
        !self.tree() && !matches!(self, Self::Boulder | Self::Water)
    }

    pub const fn tree(self) -> bool {
        matches!(
            self,
            Self::Oak | Self::Pine | Self::Palm | Self::Acacia | Self::Cactus
        )
    }
}

/// What fills one cell. A floor or a ramp stands at the bottom of its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Block {
    Air,
    Solid(Rock),
    Floor(Terrain),
    /// Climbs one level toward the given side.
    Ramp(Direction),
}

impl Block {
    pub fn name(self) -> String {
        match self {
            Self::Air => "Open air".to_owned(),
            Self::Solid(Rock::Earth) => "Earth".to_owned(),
            Self::Solid(Rock::Sand) => "Sand".to_owned(),
            Self::Solid(Rock::Sandstone) => "Sandstone".to_owned(),
            Self::Solid(Rock::Slate) => "Slate".to_owned(),
            Self::Solid(Rock::Basalt) => "Basalt".to_owned(),
            Self::Solid(Rock::Limestone) => "Limestone".to_owned(),
            Self::Solid(Rock::Gneiss) => "Gneiss".to_owned(),
            Self::Solid(Rock::Granite) => "Granite".to_owned(),
            Self::Solid(Rock::Ore(ore, grade)) => Terrain::Deposit(ore, grade).name(),
            Self::Floor(terrain) => terrain.name(),
            Self::Ramp(_) => "Ramp".to_owned(),
        }
    }

    pub const fn solid(self) -> bool {
        matches!(self, Self::Solid(_))
    }

    pub const fn open(self) -> bool {
        match self {
            Self::Air | Self::Solid(_) => false,
            Self::Floor(terrain) => terrain.open(),
            Self::Ramp(_) => true,
        }
    }
}

/// One square piece of the map. The levels of a column lie next to each other.
#[derive(Clone)]
struct Chunk {
    blocks: Vec<Block>,
    /// The highest level of each column that is not air.
    crest: Vec<i16>,
    regions: Vec<Region>,
    provinces: Vec<Province>,
}

impl Chunk {
    fn new() -> Self {
        Self {
            blocks: vec![Block::Air; CHUNK_AREA.saturating_mul(LEVELS)],
            crest: vec![BOTTOM; CHUNK_AREA],
            regions: vec![Region::Meadow; CHUNK_AREA],
            provinces: vec![Province::Basin; CHUNK_AREA],
        }
    }

    fn column(&self, column: usize) -> &[Block] {
        let start = column.saturating_mul(LEVELS);
        self.blocks
            .get(start..start.saturating_add(LEVELS))
            .unwrap_or_default()
    }

    fn set(&mut self, column: usize, height: usize, block: Block) {
        let place = column.saturating_mul(LEVELS).saturating_add(height);
        if let Some(slot) = self.blocks.get_mut(place) {
            *slot = block;
        }
        let top = self.column(column).iter().rposition(|b| *b != Block::Air);
        let top = top.and_then(|h| i16::try_from(h).ok()).unwrap_or(0);
        if let Some(crest) = self.crest.get_mut(column) {
            *crest = BOTTOM.saturating_add(top);
        }
    }
}

/// The piece that holds a column, and the place of the column in it.
fn locate(x: i16, y: i16) -> Option<(usize, usize)> {
    if !(LOW..=HIGH).contains(&x) || !(LOW..=HIGH).contains(&y) {
        return None;
    }
    let (x, y, size) = (x.abs_diff(LOW), y.abs_diff(LOW), CHUNK.unsigned_abs());
    let join = |row: u16, side: usize, column: u16| {
        usize::from(row)
            .saturating_mul(side)
            .saturating_add(usize::from(column))
    };
    Some((
        join(y.checked_div(size)?, CHUNKS_PER_SIDE, x.checked_div(size)?),
        join(
            y.checked_rem(size)?,
            usize::from(size),
            x.checked_rem(size)?,
        ),
    ))
}

fn height_of(z: i16) -> Option<usize> {
    (BOTTOM..=TOP)
        .contains(&z)
        .then(|| usize::from(z.abs_diff(BOTTOM)))
}

pub struct World {
    /// Every area of a planet has its own.
    pub seed: u16,
    /// The seed of the planet, and the place on it.
    pub planet: u16,
    pub spot: (i16, i16),
    /// Where the player begins.
    pub start: Cell,
    chunks: Vec<Chunk>,
}

impl World {
    /// The area around a place on a planet.
    pub fn new(planet: &Planet, spot: (i16, i16)) -> Self {
        let [a, b, ..] = crate::mapgen::hash(spot.0, spot.1, planet.seed);
        let mut world = Self::empty(u16::from_le_bytes([a, b]));
        world.planet = planet.seed;
        world.spot = spot;
        crate::mapgen::fill(&mut world, planet);
        world
    }

    pub fn empty(seed: u16) -> Self {
        Self {
            seed,
            planet: seed,
            spot: (0, 0),
            start: Cell::default(),
            chunks: vec![Chunk::new(); CHUNKS],
        }
    }

    pub fn set(&mut self, cell: Cell, block: Block) {
        if let (Some((chunk, column)), Some(height)) = (locate(cell.0, cell.1), height_of(cell.2)) {
            if let Some(chunk) = self.chunks.get_mut(chunk) {
                chunk.set(column, height, block);
            }
        }
    }

    pub fn set_region(&mut self, x: i16, y: i16, region: Region) {
        if let Some((chunk, column)) = locate(x, y) {
            let chunk = self.chunks.get_mut(chunk);
            if let Some(slot) = chunk.and_then(|c| c.regions.get_mut(column)) {
                *slot = region;
            }
        }
    }

    pub fn region(&self, x: i16, y: i16) -> Option<Region> {
        let (chunk, column) = locate(x, y)?;
        self.chunks.get(chunk)?.regions.get(column).copied()
    }

    pub fn set_province(&mut self, x: i16, y: i16, province: Province) {
        if let Some((chunk, column)) = locate(x, y) {
            let chunk = self.chunks.get_mut(chunk);
            if let Some(slot) = chunk.and_then(|c| c.provinces.get_mut(column)) {
                *slot = province;
            }
        }
    }

    pub fn province(&self, x: i16, y: i16) -> Option<Province> {
        let (chunk, column) = locate(x, y)?;
        self.chunks.get(chunk)?.provinces.get(column).copied()
    }

    /// A number of its own for each cell of the map.
    pub fn slot(cell: Cell) -> Option<usize> {
        let (chunk, column) = locate(cell.0, cell.1)?;
        chunk
            .checked_mul(CHUNK_AREA)?
            .checked_add(column)?
            .checked_mul(LEVELS)?
            .checked_add(height_of(cell.2)?)
    }

    /// The content of a cell, or nothing outside the map.
    pub fn block(&self, cell: Cell) -> Option<Block> {
        let (chunk, column) = locate(cell.0, cell.1)?;
        let height = height_of(cell.2)?;
        self.chunks.get(chunk)?.column(column).get(height).copied()
    }

    pub fn open(&self, cell: Cell) -> bool {
        self.block(cell).is_some_and(Block::open)
    }

    /// The first thing met when looking straight down a column from a level.
    pub fn top(&self, x: i16, y: i16, level: i16) -> Option<(Cell, Block)> {
        let (chunk, column) = locate(x, y)?;
        let chunk = self.chunks.get(chunk)?;
        let level = level.min(chunk.crest.get(column).copied()?);
        let blocks = chunk.column(column).get(..=height_of(level)?)?;
        let (height, block) = blocks
            .iter()
            .enumerate()
            .rev()
            .find(|(_, b)| **b != Block::Air)?;
        let z = BOTTOM.checked_add(i16::try_from(height).ok()?)?;
        Some((Cell(x, y, z), *block))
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

    /// Whether a small closed place surrounds one cell but not the other. This saves a search
    /// of the whole map before giving up on a clearing behind trees or a sealed cave.
    fn shut_in(&self, inside: Cell, other: Cell) -> bool {
        const SMALL: usize = 2_000;
        let mut seen = HashSet::from([inside]);
        let mut frontier = VecDeque::from([inside]);
        while let Some(cell) = frontier.pop_front() {
            if cell == other || seen.len() > SMALL {
                return false;
            }
            for (next, _) in self.neighbors(cell) {
                if seen.insert(next) {
                    frontier.push_back(next);
                }
            }
        }
        true
    }

    /// A shortest route (A*), crossing levels by ramps where needed.
    pub fn path(&self, start: Cell, goal: Cell) -> Option<VecDeque<Cell>> {
        if !self.open(goal) || !self.open(start) {
            return None;
        }
        if self.shut_in(goal, start) {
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
