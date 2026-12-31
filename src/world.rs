//! The map and its movement rules. Nothing here knows how the map is drawn.

pub use crate::region::Region;
use crate::{
    mapgen::{Place, Planet, Scene},
    region::Zone,
    sky::{Site, Sky},
};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet, VecDeque},
};

/// First and last column, and first and last row.
pub const LOW: i16 = -256;
pub const HIGH: i16 = 255;
/// First and last level. Level 0 is the lowest ground of the area, and a level is as high as a
/// column is wide. Relief, caves and ores follow these numbers.
pub const BOTTOM: i16 = -64;
pub const TOP: i16 = 335;
/// The levels are stored in slices, and a slice that is all rock or all air takes no room.
const SLICE: usize = 8;
const SLICES: usize = 50;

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
    /// Stands on its roots in salt water.
    Mangrove,
    /// A low bush, easy to step over.
    Shrub,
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
            Self::Mangrove => "Mangrove",
            Self::Shrub => "Shrub",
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
            Self::Oak | Self::Pine | Self::Mangrove | Self::Palm | Self::Acacia | Self::Cactus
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

/// A few levels of a piece of the map.
#[derive(Clone)]
enum Slice {
    Same(Block),
    Each(Vec<Block>),
}

/// What is known about a whole column.
#[derive(Clone, Copy)]
pub struct Column {
    /// Level of the ground when the map was made.
    pub ground: i16,
    /// Level from which the layers of rock are counted.
    pub cover: i16,
    pub region: Region,
    pub province: Province,
    /// Where the bottom of the sea is close.
    pub shallow: bool,
}

const BARE: Column = Column {
    ground: 0,
    cover: 0,
    region: Region::Grassland(Zone::Temperate),
    province: Province::Basin,
    shallow: false,
};

/// One square piece of the map.
#[derive(Clone)]
struct Chunk {
    slices: Vec<Slice>,
    /// The highest level of each column that is not air.
    crest: Vec<i16>,
    columns: Vec<Column>,
}

/// The slice that holds a height, and the place of a cell in it.
fn cut(column: usize, height: usize) -> Option<(usize, usize)> {
    let place = height
        .checked_rem(SLICE)?
        .checked_mul(CHUNK_AREA)?
        .checked_add(column)?;
    Some((height.checked_div(SLICE)?, place))
}

impl Chunk {
    fn new() -> Self {
        Self {
            slices: vec![Slice::Same(Block::Air); SLICES],
            crest: vec![BOTTOM; CHUNK_AREA],
            columns: vec![BARE; CHUNK_AREA],
        }
    }

    fn get(&self, column: usize, height: usize) -> Option<Block> {
        let (slice, place) = cut(column, height)?;
        match self.slices.get(slice)? {
            Slice::Same(block) => Some(*block),
            Slice::Each(blocks) => blocks.get(place).copied(),
        }
    }

    fn set(&mut self, column: usize, height: usize, block: Block) {
        let Some((slice, place)) = cut(column, height) else {
            return;
        };
        let Some(slice) = self.slices.get_mut(slice) else {
            return;
        };
        if let Slice::Same(known) = slice {
            if *known == block {
                return;
            }
            *slice = Slice::Each(vec![*known; CHUNK_AREA.saturating_mul(SLICE)]);
        }
        if let Slice::Each(blocks) = slice {
            if let Some(slot) = blocks.get_mut(place) {
                *slot = block;
            }
        }
        let level = level_at(height);
        let crest = self.crest.get(column).copied().unwrap_or(BOTTOM);
        let crest = if block != Block::Air {
            crest.max(level)
        } else if level == crest {
            let below = (0..height).rev();
            let top = below.into_iter().find(|h| {
                let block = self.get(column, *h);
                block.is_some_and(|b| b != Block::Air)
            });
            level_at(top.unwrap_or(0))
        } else {
            crest
        };
        if let Some(slot) = self.crest.get_mut(column) {
            *slot = crest;
        }
    }

    /// Gives back the room of slices that turned out to be all alike.
    fn pack(&mut self) {
        for slice in &mut self.slices {
            if let Slice::Each(blocks) = slice {
                if let Some(first) = blocks.first().copied() {
                    if blocks.iter().all(|block| *block == first) {
                        *slice = Slice::Same(first);
                    }
                }
            }
        }
    }
}

fn level_at(height: usize) -> i16 {
    BOTTOM.saturating_add(i16::try_from(height).unwrap_or(0))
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
    pub place: Place,
    /// Meters above the sea of level 0.
    pub base: f32,
    /// Where the player begins.
    pub start: Cell,
    /// The date and the weather.
    pub sky: Sky,
    chunks: Vec<Chunk>,
}

impl World {
    /// The ground seen in the closest view.
    pub fn new(planet: &Planet, scene: &Scene) -> Self {
        let mut world = Self::empty(scene.seed(planet));
        world.planet = planet.seed;
        world.place = scene.place;
        crate::mapgen::fill(&mut world, planet, scene);
        let Cell(x, y, level) = world.start;
        world.sky = Sky::over(Site::of(planet, scene, (x, y), level));
        world
    }

    pub fn empty(seed: u16) -> Self {
        Self {
            seed,
            planet: seed,
            place: Place::default(),
            base: 0.0,
            start: Cell::default(),
            sky: Sky::over(Site::default()),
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

    pub fn set_column(&mut self, x: i16, y: i16, column: Column) {
        if let Some((chunk, place)) = locate(x, y) {
            let chunk = self.chunks.get_mut(chunk);
            if let Some(slot) = chunk.and_then(|c| c.columns.get_mut(place)) {
                *slot = column;
            }
        }
    }

    pub fn column(&self, x: i16, y: i16) -> Option<Column> {
        let (chunk, column) = locate(x, y)?;
        self.chunks.get(chunk)?.columns.get(column).copied()
    }

    pub fn shallow(&self, x: i16, y: i16) -> bool {
        self.column(x, y).is_some_and(|c| c.shallow)
    }

    pub fn province(&self, x: i16, y: i16) -> Option<Province> {
        self.column(x, y).map(|c| c.province)
    }

    pub fn region(&self, x: i16, y: i16) -> Option<Region> {
        self.column(x, y).map(|c| c.region)
    }

    /// The columns of each square piece, one piece after the other.
    pub fn pieces() -> impl Iterator<Item = (i16, i16)> {
        let along = || (LOW..=HIGH).filter(|v| v.rem_euclid(CHUNK) == 0);
        along().flat_map(move |y| along().map(move |x| (x, y)))
    }

    pub fn piece((x, y): (i16, i16)) -> impl Iterator<Item = (i16, i16)> {
        (0..CHUNK).flat_map(move |dy| {
            (0..CHUNK).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy)))
        })
    }

    /// Gives back the room that a finished piece does not need.
    pub fn pack(&mut self, (x, y): (i16, i16)) {
        if let Some(chunk) = locate(x, y).and_then(|(chunk, _)| self.chunks.get_mut(chunk)) {
            chunk.pack();
        }
    }

    /// Every cell of a column that is neither plain rock nor open air for a whole slice around.
    pub fn detail(&self, x: i16, y: i16) -> impl Iterator<Item = (Cell, Block)> + '_ {
        let known = locate(x, y).and_then(|(c, column)| Some((self.chunks.get(c)?, column)));
        known.into_iter().flat_map(move |(chunk, column)| {
            let slices = chunk.slices.iter().enumerate();
            slices.flat_map(move |(n, slice)| {
                let from = n.saturating_mul(SLICE);
                let blocks = match slice {
                    Slice::Same(_) => None,
                    Slice::Each(blocks) => Some(blocks),
                };
                blocks.into_iter().flat_map(move |blocks| {
                    (0..SLICE).filter_map(move |h| {
                        let place = h.checked_mul(CHUNK_AREA)?.checked_add(column)?;
                        let level = level_at(from.saturating_add(h));
                        Some((Cell(x, y, level), blocks.get(place).copied()?))
                    })
                })
            })
        })
    }

    /// The slice of the map that holds a cell, and the place of the cell in it.
    pub fn slot(cell: Cell) -> Option<(usize, usize)> {
        let (chunk, column) = locate(cell.0, cell.1)?;
        let (slice, place) = cut(column, height_of(cell.2)?)?;
        Some((chunk.checked_mul(SLICES)?.checked_add(slice)?, place))
    }

    /// Number of cells in a slice.
    pub const fn slice() -> usize {
        CHUNK_AREA.saturating_mul(SLICE)
    }

    /// The content of a cell, or nothing outside the map.
    pub fn block(&self, cell: Cell) -> Option<Block> {
        let (chunk, column) = locate(cell.0, cell.1)?;
        let height = height_of(cell.2)?;
        self.chunks.get(chunk)?.get(column, height)
    }

    pub fn open(&self, cell: Cell) -> bool {
        match self.block(cell) {
            Some(Block::Floor(Terrain::Water)) => self.frozen(cell),
            block => block.is_some_and(Block::open),
        }
    }

    /// Whether the water of a cell is hard enough to walk on.
    pub fn frozen(&self, cell: Cell) -> bool {
        let salty = self.region(cell.0, cell.1).is_some_and(Region::ocean);
        self.sky.frozen(cell.2, salty)
    }

    /// The closest ground for somebody whose ice has melted.
    pub fn ashore(&self, cell: Cell) -> Cell {
        let mut seen = HashSet::from([cell]);
        let mut frontier = VecDeque::from([cell]);
        while let Some(next) = frontier.pop_front() {
            if self.open(next) {
                return next;
            }
            for way in SIDES {
                let other = next.offset(way, 0);
                let near = matches!(self.block(other), Some(block) if block.open() || block == Block::Floor(Terrain::Water));
                if near && seen.insert(other) {
                    frontier.push_back(other);
                }
            }
        }
        cell
    }

    /// The first thing met when looking straight down a column from a level.
    pub fn top(&self, x: i16, y: i16, level: i16) -> Option<(Cell, Block)> {
        let (chunk, column) = locate(x, y)?;
        let chunk = self.chunks.get(chunk)?;
        let mut level = level.min(chunk.crest.get(column).copied()?);
        while level >= BOTTOM {
            let block = chunk.get(column, height_of(level)?)?;
            if block != Block::Air {
                return Some((Cell(x, y, level), block));
            }
            level = level.checked_sub(1)?;
        }
        None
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
