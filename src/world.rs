//! The map and its movement rules. Nothing here knows how the map is drawn.

pub use crate::region::Region;
use crate::{
    bolt::Thunder,
    fallen::Log,
    growth::{BESIDE, Growth, Humus, Life, PACE, Site as Soil, Spot, TRUNK},
    mapgen::{self, Anchor, Atlas, Place, Stream, hash},
    moist::{Lie, fed},
    plants::Plant,
    region::{Salt, Zone},
    sky::{self, Band, Site, Sky},
    swim::STROKE,
    tide::Ledger,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque},
    sync::Arc,
};

/// First and last column, and first and last row, of the ground around the player. It moves along
/// when they walk.
pub const LOW: i16 = -480;
pub const HIGH: i16 = 479;
/// First and last level. Level 0 is the lowest ground close to the player, and a level is as high as
/// a column is wide.
pub const BOTTOM: i16 = -264;
pub const TOP: i16 = 735;
/// First and last level of a single piece, counted from its own lowest ground. Below lies granite.
pub const DEEP: i16 = -64;
const PEAK: i16 = 335;
/// Level 0 always lies a multiple of these above the sea.
pub const STEP: i16 = 10;
/// The levels are stored in slices, and a slice that is all rock or all air takes no room.
const SLICE: usize = 8;
const SLICES: usize = 50;
/// Columns along the side of a plot, the ground that is made at once.
pub const PLOT: i16 = 320;

/// The map is stored in square pieces, so that it can grow without moving what exists.
const CHUNK: i16 = 32;
const CHUNK_AREA: usize = 1024;
const CHUNKS_PER_SIDE: usize = 30;
const CHUNKS: usize = 900;

/// How far above the ground the water of a flood hides it.
const WADE: f32 = 0.7;

/// Travel costs of a straight and a diagonal step, in thousandths of a tile of firm ground.
const STRAIGHT: u32 = 1_000;
const DIAGONAL: u32 = 1_414;
/// Times longer that a step takes in water up to the knees, in deep mud and up a ramp.
const WATER: f32 = 1.7;
const MUD: f32 = 1.6;
const CLIMB: f32 = 1.3;
/// The same on the wet stone of a cave, and the steps that a flood goes into one.
const SLIPPERY: f32 = 1.3;
pub const SEEPS: u16 = 24;
/// The same over a fallen trunk.
const LOG: f32 = 1.5;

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
    /// Trees block the way, and lower plants can be stepped over.
    Plant(Plant),
    /// A tree that is still too small to block the way.
    Sapling(Plant),
    /// The rest of a trunk that is too thick for one column, and the way to its foot.
    Trunk(Plant, Direction),
    Boulder,
    Clay,
    /// Crossed on foot where it is shallow, and by swimming elsewhere.
    Water,
    /// The frozen sea.
    Ice,
    /// A river that has spread over its banks, low enough to wade. It is never stored: the height of
    /// the rivers decides where it lies.
    Flood,
    /// The bed of a river that has run dry.
    Bed,
    Deposit(Ore, Grade),
}

impl Terrain {
    fn name(self) -> String {
        match self {
            Self::Ground => "Open ground",
            Self::Stone => "Stone floor",
            Self::Plant(plant) | Self::Sapling(plant) | Self::Trunk(plant, _) => plant.name(),
            Self::Boulder => "Boulder",
            Self::Clay => "Clay",
            Self::Water => "Water",
            Self::Ice => "Ice",
            Self::Flood => "Flood water",
            Self::Bed => "Dry river bed",
            Self::Deposit(ore, grade) => return format!("{} {}", grade.name(), ore.name()),
        }
        .to_owned()
    }

    pub fn open(self) -> bool {
        !self.tree() && self != Self::Boulder
    }

    /// Whether plants may grow on it.
    pub const fn soil(self) -> bool {
        matches!(
            self,
            Self::Ground | Self::Plant(_) | Self::Sapling(_) | Self::Trunk(..)
        )
    }

    pub fn tree(self) -> bool {
        match self {
            Self::Plant(plant) => plant.tree(),
            Self::Trunk(..) => true,
            _ => false,
        }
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

    pub fn open(self) -> bool {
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
    /// The kinds of block found there, and the number of that of each cell. So few cells never hold as
    /// many kinds as a byte can tell apart.
    Each(Vec<Block>, Vec<u8>),
}

impl Slice {
    fn get(&self, place: usize) -> Option<Block> {
        match self {
            Self::Same(block) => Some(*block),
            Self::Each(kinds, cells) => kinds.get(usize::from(*cells.get(place)?)).copied(),
        }
    }

    fn set(&mut self, place: usize, block: Block) {
        if let Self::Same(known) = self {
            if *known == block {
                return;
            }
            *self = Self::Each(vec![*known], vec![0; World::slice()]);
        }
        let Self::Each(kinds, cells) = self else {
            return;
        };
        let known = kinds.iter().position(|kind| *kind == block);
        let Ok(kind) = u8::try_from(known.unwrap_or(kinds.len())) else {
            return;
        };
        if known.is_none() {
            kinds.push(block);
        }
        if let Some(cell) = cells.get_mut(place) {
            *cell = kind;
        }
    }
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
    /// The salt of its water, and the distance from it to the bank.
    pub salt: Salt,
    pub bank: f32,
    /// How its water runs.
    pub stream: Option<Stream>,
    /// Which height of its river changes it.
    pub turn: Option<Turn>,
    /// 1 where a slope faces the sun, and -1 where it turns away from it.
    pub facing: i8,
    /// The number of its kind of place for the plants, and the year when its plant came up.
    pub site: u32,
    pub born: i16,
    /// What the plants have made of its soil.
    pub humus: Humus,
    /// The piece of a fallen trunk that lies there.
    pub log: Option<Log>,
}

/// How a column answers to the height of a river.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    /// Above this stage the ground is flooded, and below it the bed runs dry.
    pub stage: f32,
    /// Cubic meters in a second for the whole river, which tell whose floods it follows.
    pub flow: f32,
    /// How fast the water of a flood runs there, in meters in a second, and how salt it is.
    pub force: f32,
    pub salt: Salt,
    /// Whether the water comes out of the ground there, and follows the water table.
    pub spring: bool,
}

impl Default for Turn {
    fn default() -> Self {
        Self {
            stage: 0.0,
            flow: 1.0,
            force: 0.0,
            salt: Salt::Fresh,
            spring: false,
        }
    }
}

impl Turn {
    /// Whether the river is a great one, which has floods of its own.
    pub const fn great(self) -> bool {
        sky::great_one(self.flow)
    }
}

const BARE: Column = Column {
    ground: 0,
    cover: 0,
    region: Region::Grassland(Zone::Temperate),
    province: Province::Basin,
    shallow: false,
    salt: Salt::Fresh,
    bank: 1.0,
    stream: None,
    turn: None,
    facing: 0,
    site: 0,
    born: 0,
    humus: Humus::BARE,
    log: None,
};

/// A piece in its place, and how many levels its own level 0 lies above that of the world.
#[derive(Clone)]
struct Slot {
    chunk: Arc<Chunk>,
    lift: i16,
    /// The kinds of places that its columns count.
    sites: Arc<Vec<Soil>>,
}

/// A finished square of ground, that never changes whatever lies around it.
pub struct Plot {
    /// Which one it is, counted from the one where the player starts.
    pub at: Direction,
    /// Levels from the sea to its own level 0.
    datum: i16,
    chunks: Vec<Arc<Chunk>>,
    sites: Arc<Vec<Soil>>,
}

/// One square piece of the map.
#[derive(Clone)]
struct Chunk {
    slices: Vec<Slice>,
    /// The highest level of each column that is not air.
    crest: Vec<i16>,
    columns: Vec<Column>,
    /// The floors of caves that the floods of a river reach, by column and height. There are few.
    seeps: BTreeMap<(usize, usize), Seep>,
}

/// A cell of a cave that opens on the bank of a river.
#[derive(Clone, Copy)]
struct Seep {
    /// The steps from the entrance, and the bank where it lies.
    far: u16,
    turn: Turn,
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
            crest: vec![DEEP; CHUNK_AREA],
            columns: vec![BARE; CHUNK_AREA],
            seeps: BTreeMap::new(),
        }
    }

    fn get(&self, column: usize, height: usize) -> Option<Block> {
        let (slice, place) = cut(column, height)?;
        self.slices.get(slice)?.get(place)
    }

    fn set(&mut self, column: usize, height: usize, block: Block) {
        let Some((slice, place)) = cut(column, height) else {
            return;
        };
        if let Some(slice) = self.slices.get_mut(slice) {
            slice.set(place, block);
        }
        let level = level_at(height);
        let crest = self.crest.get(column).copied().unwrap_or(DEEP);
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
            let Slice::Each(kinds, cells) = slice else {
                continue;
            };
            let Some(first) = cells.first().copied() else {
                continue;
            };
            if cells.iter().all(|cell| *cell == first) {
                if let Some(block) = kinds.get(usize::from(first)).copied() {
                    *slice = Slice::Same(block);
                }
            }
        }
    }
}

fn level_at(height: usize) -> i16 {
    DEEP.saturating_add(i16::try_from(height).unwrap_or(0))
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
    (DEEP..=PEAK)
        .contains(&z)
        .then(|| usize::from(z.abs_diff(DEEP)))
}

pub struct World {
    /// The seed of the planet, and where column 0 lies on it.
    pub anchor: Anchor,
    /// The plot in the middle, counted from the one where the player starts.
    pub middle: Direction,
    /// The place chosen on the planet.
    pub place: Place,
    /// Levels from the sea to level 0.
    pub datum: i16,
    /// The same where the player began, from which they count the levels.
    first: i16,
    /// Where the player began.
    pub start: Cell,
    /// The date and the weather.
    pub sky: Sky,
    /// The years of the game that the plants have lived through.
    pub years: i16,
    /// The kinds of places for the plants, while the ground is being made.
    pub sites: Arc<Vec<Soil>>,
    /// The floods that the plants have grown up with, at the same time.
    pub usual: Ledger,
    /// What lightning does and has done.
    pub thunder: Thunder,
    slots: Vec<Slot>,
}

impl Plot {
    /// The piece of a plot that starts at a column, counted from the middle of the plot.
    fn index(x: i16, y: i16) -> Option<usize> {
        let half = PLOT.div_euclid(2);
        let along = |v: i16| {
            let v = v.saturating_add(half);
            (0..PLOT).contains(&v).then(|| v.div_euclid(CHUNK))
        };
        let (x, y) = (along(x)?, along(y)?);
        usize::try_from(y.saturating_mul(PLOT.div_euclid(CHUNK)).saturating_add(x)).ok()
    }
}

/// A plot and those around it.
pub fn around(middle: Direction) -> impl Iterator<Item = Direction> {
    (-1..=1_i16).flat_map(move |dy| {
        (-1..=1_i16).map(move |dx| (middle.0.saturating_add(dx), middle.1.saturating_add(dy)))
    })
}

/// How far the second place lies from the first one.
const fn between(from: Direction, to: Direction) -> Direction {
    (to.0.saturating_sub(from.0), to.1.saturating_sub(from.1))
}

impl World {
    /// The ground around the place chosen on a planet.
    pub fn new(atlas: &Atlas) -> Self {
        Self::with(atlas, around((0, 0)))
    }

    /// The same, with only some of the plots.
    pub fn with(atlas: &Atlas, plots: impl Iterator<Item = Direction>) -> Self {
        let mut world = Self::empty(atlas.seed());
        world.place = atlas.place();
        world.gather(atlas, (0, 0), &atlas.plots(plots, &[]));
        let (x, y) = atlas.start();
        let level = world.top(x, y, TOP).map_or(0, |(cell, _)| cell.2);
        world.start = Cell(x, y, level);
        world.first = world.datum;
        world.sky = Sky::over(atlas.site(world.anchor.at(x, y)), world.datum);
        world
    }

    pub fn empty(seed: u16) -> Self {
        let bare = Slot {
            chunk: Arc::new(Chunk::new()),
            lift: 0,
            sites: Arc::default(),
        };
        Self {
            anchor: Anchor {
                seed,
                ..Anchor::default()
            },
            middle: (0, 0),
            place: Place::default(),
            datum: 0,
            first: 0,
            start: Cell::default(),
            sky: Sky::over(Site::default(), 0),
            years: 0,
            sites: Arc::default(),
            usual: Ledger::default(),
            thunder: Thunder::default(),
            slots: vec![bare; CHUNKS],
        }
    }

    /// The plots that the world needs around a middle one and does not hold yet.
    pub fn missing(&self, middle: Direction) -> Vec<Direction> {
        let has = |at: Direction| {
            let (x, y) = between(self.middle, at);
            x.abs() <= 1 && y.abs() <= 1
        };
        around(middle).filter(|at| !has(*at)).collect()
    }

    /// Puts another plot in the middle, with those around it. Gives how far everything moved,
    /// counted in columns, rows and levels.
    pub fn gather(&mut self, atlas: &Atlas, middle: Direction, plots: &[Arc<Plot>]) -> Cell {
        let old = std::mem::replace(self, Self::empty(self.anchor.seed));
        let plot = |at: Direction| plots.iter().find(|plot| plot.at == at);
        let (east, south) = between(middle, old.middle);
        let aside = (east.saturating_mul(PLOT), south.saturating_mul(PLOT));
        let datum = plot(middle).map_or_else(
            || {
                let Cell(x, y, _) = Cell::default().offset(aside, 0);
                old.datum.saturating_add(
                    old.slot_at(x.saturating_neg(), y.saturating_neg())
                        .map_or(0, |s| s.lift),
                )
            },
            |plot| plot.datum,
        );
        let down = old.datum.saturating_sub(datum);
        for (x, y) in Self::pieces() {
            let Some((index, _)) = locate(x, y) else {
                continue;
            };
            let whole = |v: i16| v.saturating_add(PLOT.div_euclid(2)).div_euclid(PLOT);
            let (across, along) = (whole(x), whole(y));
            let at = (
                middle.0.saturating_add(across),
                middle.1.saturating_add(along),
            );
            let inside = |v: i16, plot: i16| v.saturating_sub(plot.saturating_mul(PLOT));
            let slot = plot(at).map_or_else(
                || {
                    old.slot_at(x.saturating_sub(aside.0), y.saturating_sub(aside.1))
                        .map(|slot| Slot {
                            lift: slot.lift.saturating_add(down),
                            ..slot.clone()
                        })
                },
                |plot| {
                    let chunk = Plot::index(inside(x, across), inside(y, along));
                    Some(Slot {
                        chunk: Arc::clone(plot.chunks.get(chunk?)?),
                        lift: plot.datum.saturating_sub(datum),
                        sites: Arc::clone(&plot.sites),
                    })
                },
            );
            if let (Some(slot), Some(place)) = (slot, self.slots.get_mut(index)) {
                *place = slot;
            }
        }
        let Self {
            place,
            first,
            start,
            sky,
            years,
            thunder,
            ..
        } = old;
        self.middle = middle;
        self.anchor = atlas.anchor(middle);
        self.datum = datum;
        self.place = place;
        self.first = first;
        self.sky = sky;
        self.years = years;
        self.thunder = thunder;
        self.sky.base = datum;
        let (x, y) = atlas.start();
        let home = |v: i16, plot: i16| v.saturating_sub(plot.saturating_mul(PLOT));
        self.start = Cell(
            home(x, middle.0),
            home(y, middle.1),
            start.2.saturating_add(down),
        );
        // Two plots may not agree on a trunk that lies across their border.
        let border = |v: i16| {
            let inside = v.saturating_add(PLOT.div_euclid(2)).rem_euclid(PLOT);
            inside == 0 || inside == PLOT.saturating_sub(1)
        };
        self.tidy(Self::columns().filter(|(x, y)| border(*x) || border(*y)));
        // The plots that were at hand have burnt already.
        self.mend(|(x, y), _| {
            let whole = |v: i16| v.saturating_add(PLOT.div_euclid(2)).div_euclid(PLOT);
            let at = (
                middle.0.saturating_add(whole(x)),
                middle.1.saturating_add(whole(y)),
            );
            plots.iter().any(|plot| plot.at == at)
        });
        Cell(aside.0, aside.1, down)
    }

    /// Keeps the middle of a finished map.
    pub fn cut_out(&self, at: Direction) -> Plot {
        let chunks = Self::pieces()
            .filter(|(x, y)| Plot::index(*x, *y).is_some())
            .filter_map(|(x, y)| Some(Arc::clone(&self.slot_at(x, y)?.chunk)))
            .collect();
        Plot {
            at,
            datum: self.datum,
            chunks,
            sites: Arc::clone(&self.sites),
        }
    }

    /// The plant that stands on the ground of a column.
    pub fn life(&self, x: i16, y: i16) -> Option<Life> {
        let column = self.column(x, y)?;
        let Block::Floor(Terrain::Plant(plant) | Terrain::Sapling(plant)) =
            self.block(Cell(x, y, column.ground))?
        else {
            return None;
        };
        Some(Life {
            plant,
            born: column.born,
        })
    }

    /// The foot of the broad tree that fills a cell, or the cell itself.
    pub fn foot(&self, cell: Cell) -> Cell {
        match self.block(cell) {
            Some(Block::Floor(Terrain::Trunk(_, way))) => cell.offset(way, 0),
            _ => cell,
        }
    }

    /// Whether the trunk of the tree that stands on a cell fills two columns by two. Those beyond the
    /// edge of the world count as filled.
    pub fn broad(&self, foot: Cell) -> bool {
        let Some(Block::Floor(Terrain::Plant(plant))) = self.block(foot) else {
            return false;
        };
        BESIDE.iter().all(|(dx, dy)| {
            let back = (dx.saturating_neg(), dy.saturating_neg());
            let other = self.block(foot.offset((*dx, *dy), 0));
            other.is_none_or(|block| block == Block::Floor(Terrain::Trunk(plant, back)))
        })
    }

    /// Takes away what is left of the broad trunks that a cave, a ramp or a deposit has cut into.
    pub fn tidy(&mut self, columns: impl Iterator<Item = (i16, i16)>) {
        for (x, y) in columns {
            let Some(column) = self.column(x, y) else {
                continue;
            };
            let cell = Cell(x, y, column.ground);
            let foot = self.foot(cell);
            if foot != cell && self.block(foot).is_some() && !self.broad(foot) {
                self.set(cell, Block::Floor(Terrain::Ground));
            }
        }
    }

    /// The piece of a fallen trunk that lies on a cell, unless something else has taken its place.
    pub fn log(&self, cell: Cell) -> Option<Log> {
        let column = self.column(cell.0, cell.1)?;
        let log = column.log.filter(|_| column.ground == cell.2)?;
        match self.block(cell)? {
            Block::Floor(kind) if kind.soil() && !kind.tree() => Some(log),
            _ => None,
        }
    }

    /// Notes what the plants have made of the soil of a column, and the trunk that lies there.
    pub fn lay(&mut self, (x, y): (i16, i16), (humus, log): (Humus, Option<Log>)) {
        if let Some((slot, place)) = locate(x, y) {
            let chunk = self.slots.get_mut(slot);
            let chunk = chunk.map(|slot| Arc::make_mut(&mut slot.chunk));
            if let Some(column) = chunk.and_then(|c| c.columns.get_mut(place)) {
                column.humus = humus;
                column.log = log;
            }
        }
    }

    /// Puts what has grown on a column there.
    pub fn raise(&mut self, place: (i16, i16), grown: &Growth) {
        let (x, y) = place;
        self.lay(place, (grown.humus(x, y), grown.log(x, y)));
        let Some((plant, way)) = grown.trunk(x, y) else {
            self.sow(place, grown.get(x, y), grown.now());
            return;
        };
        if let Some(column) = self.column(x, y) {
            let trunk = Terrain::Trunk(plant, way);
            self.set(Cell(x, y, column.ground), Block::Floor(trunk));
        }
    }

    /// Puts a plant on the ground of a column, or takes it away. A tree that is high enough at the
    /// given year blocks the way. The rest of a broad trunk leaves with its foot.
    pub fn sow(&mut self, (x, y): (i16, i16), life: Option<Life>, now: i16) {
        if let Some(column) = self.column(x, y) {
            let foot = Cell(x, y, column.ground);
            let same = self.life(x, y).map(|l| l.plant) == life.map(|l| l.plant);
            if !same && self.broad(foot) {
                for way in BESIDE {
                    self.set(foot.offset(way, 0), Block::Floor(Terrain::Ground));
                }
            }
        }
        let Some((slot, place)) = locate(x, y) else {
            return;
        };
        let Some(Slot { chunk, .. }) = self.slots.get_mut(slot) else {
            return;
        };
        let Some(column) = Arc::make_mut(chunk).columns.get_mut(place) else {
            return;
        };
        let level = column.ground;
        let terrain = life.map_or(Terrain::Ground, |life| {
            column.born = life.born;
            if life.plant.tree() && life.height(f32::from(now)) < TRUNK {
                Terrain::Sapling(life.plant)
            } else {
                Terrain::Plant(life.plant)
            }
        });
        if let Some(height) = height_of(level) {
            Arc::make_mut(chunk).set(place, height, Block::Floor(terrain));
        }
    }

    /// The year of the plants on the present day, in years since the start of the game. They live
    /// faster than the days go by.
    pub fn age(&self) -> f32 {
        let part = (self.sky.years() - f32::from(self.years)).clamp(0.0, 1.0);
        (part + f32::from(self.years)) * f32::from(PACE)
    }

    /// The plants of a square of ground, as they stand.
    pub fn plants(&self, low: i16, wide: i16) -> Growth {
        let now = self.years.saturating_mul(PACE);
        let mut growth = Growth::new(low, wide, self.anchor, now);
        growth.base = self.datum;
        for (x, y) in growth.columns() {
            let Some((slot, column)) = self
                .slot_at(x, y)
                .and_then(|slot| Some((slot, slot.chunk.columns.get(locate(x, y)?.1)?)))
            else {
                continue;
            };
            let sites = if slot.sites.is_empty() {
                &self.sites
            } else {
                &slot.sites
            };
            if let Some(stream) = column.stream {
                growth.flow((x, y), stream.way);
            }
            let level = column.ground.saturating_add(slot.lift);
            let soft = match self.block(Cell(x, y, level)) {
                Some(Block::Floor(terrain)) => terrain.soil(),
                _ => false,
            };
            if soft {
                let first = growth.list(sites);
                let site = first.saturating_add(column.site);
                let trail = self.trail(Cell(x, y, level));
                let ground = Spot::Soil { site, trail, level };
                growth.put((x, y), ground, self.life(x, y));
                growth.lay((x, y), column.humus);
                growth.bank((x, y), column.turn);
                growth.lean((x, y), column.facing);
                growth.drop((x, y), column.log);
                let block = self.block(Cell(x, y, level));
                if let Some(Block::Floor(Terrain::Trunk(plant, way))) = block {
                    growth.fill((x, y), plant, way);
                }
            }
        }
        growth
    }

    /// Whether a cell leads to a ramp. No tree grows there, or it would close the way.
    fn trail(&self, cell: Cell) -> bool {
        SIDES.iter().any(|way| {
            let other = cell.offset(*way, 0);
            matches!(self.block(other), Some(Block::Ramp(_)))
                || matches!(self.block(other.offset((0, 0), -1)), Some(Block::Ramp(_)))
        })
    }

    /// Changes the plants to those of a later year.
    pub fn plant(&mut self, grown: &Growth) {
        self.years = grown.now().div_euclid(PACE);
        for (x, y) in grown.columns() {
            let (old, new) = (self.life(x, y), grown.get(x, y));
            self.lay((x, y), (grown.humus(x, y), grown.log(x, y)));
            let ground = self.column(x, y).map_or(0, |c| c.ground);
            let block = self.block(Cell(x, y, ground));
            let young = old.is_some_and(|life| {
                life.plant.tree() && block != Some(Block::Floor(Terrain::Plant(life.plant)))
            });
            let filled = match block {
                Some(Block::Floor(Terrain::Trunk(plant, way))) => Some((plant, way)),
                _ => None,
            };
            if old != new || young || filled != grown.trunk(x, y) {
                self.raise((x, y), grown);
            }
        }
        // The lightning that struck while they grew.
        let now = f32::from(grown.now());
        self.mend(|_, age| age >= now);
    }

    /// The years that the plants have lived through since the start of the game.
    pub fn past(&self) -> Vec<Ledger> {
        let year = |year| self.sky.ledger(year).cloned().unwrap_or_default();
        (0..self.years).map(year).collect()
    }

    /// Lets the plants of a piece of ground that is being made live through some years.
    pub fn grow(&mut self, past: &[Ledger]) {
        if past.is_empty() {
            return;
        }
        let side = mapgen::HIGH.saturating_sub(mapgen::LOW).saturating_add(1);
        let mut growth = self.plants(mapgen::LOW, side);
        for year in past {
            growth.live(year);
            growth.step(PACE);
        }
        self.plant(&growth);
    }

    fn slot_at(&self, x: i16, y: i16) -> Option<&Slot> {
        self.slots.get(locate(x, y)?.0)
    }

    /// The position of a column, counted from the middle of the plot where the player started.
    pub fn way(&self, x: i16, y: i16) -> (i32, i32) {
        let along = |v: i16, plot: i16| {
            let plots = i32::from(plot).saturating_mul(i32::from(PLOT));
            plots.saturating_add(i32::from(v))
        };
        (along(x, self.middle.0), along(y, self.middle.1))
    }

    /// The number by which the player knows a level, wherever the world has moved to.
    pub const fn rung(&self, level: i16) -> i16 {
        level.saturating_add(self.datum).saturating_sub(self.first)
    }

    /// Four random bytes that belong to a column, wherever the world has moved to.
    pub fn luck(&self, x: i16, y: i16) -> [u8; 4] {
        self.anchor.roll(x, y, 0).to_le_bytes()
    }

    /// The same bytes for a few columns side by side.
    pub fn drift(&self, x: i16, y: i16) -> [u8; 4] {
        let (east, south) = self.anchor.at(x, y);
        let whole = |v: i32| {
            let [a, b, ..] = v.div_euclid(3).to_le_bytes();
            i16::from_le_bytes([a, b])
        };
        hash(whole(east), whole(south), self.anchor.seed)
    }

    pub fn set(&mut self, cell: Cell, block: Block) {
        let Some((slot, column)) = locate(cell.0, cell.1) else {
            return;
        };
        if let Some(slot) = self.slots.get_mut(slot) {
            if let Some(height) = height_of(cell.2.saturating_sub(slot.lift)) {
                Arc::make_mut(&mut slot.chunk).set(column, height, block);
            }
        }
    }

    pub fn set_column(&mut self, x: i16, y: i16, column: Column) {
        if let Some((slot, place)) = locate(x, y) {
            let chunk = self.slots.get_mut(slot);
            let chunk = chunk.map(|slot| Arc::make_mut(&mut slot.chunk));
            if let Some(slot) = chunk.and_then(|c| c.columns.get_mut(place)) {
                *slot = column;
            }
        }
    }

    pub fn column(&self, x: i16, y: i16) -> Option<Column> {
        let (slot, column) = locate(x, y)?;
        let Slot { chunk, lift, .. } = self.slots.get(slot)?;
        let column = chunk.columns.get(column)?;
        Some(Column {
            ground: column.ground.saturating_add(*lift),
            cover: column.cover.saturating_add(*lift),
            ..*column
        })
    }

    pub fn shallow(&self, x: i16, y: i16) -> bool {
        self.column(x, y).is_some_and(|c| c.shallow)
    }

    pub fn salt(&self, x: i16, y: i16) -> Salt {
        self.column(x, y).map_or(Salt::Fresh, |c| c.salt)
    }

    pub fn province(&self, x: i16, y: i16) -> Option<Province> {
        self.column(x, y).map(|c| c.province)
    }

    pub fn region(&self, x: i16, y: i16) -> Option<Region> {
        self.column(x, y).map(|c| c.region)
    }

    /// Every column, row by row.
    pub fn columns() -> impl Iterator<Item = (i16, i16)> {
        (LOW..=HIGH).flat_map(|y| (LOW..=HIGH).map(move |x| (x, y)))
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
        if let Some(slot) = locate(x, y).and_then(|(slot, _)| self.slots.get_mut(slot)) {
            Arc::make_mut(&mut slot.chunk).pack();
        }
    }

    /// Every cell of a column that is neither plain rock nor open air for a whole slice around.
    #[cfg(test)]
    pub fn detail(&self, x: i16, y: i16) -> impl Iterator<Item = (Cell, Block)> + '_ {
        let known = locate(x, y).and_then(|(c, column)| Some((self.slots.get(c)?, column)));
        known.into_iter().flat_map(move |(slot, column)| {
            let slices = slot.chunk.slices.iter().enumerate();
            slices.flat_map(move |(n, slice)| {
                let from = n.saturating_mul(SLICE);
                let mixed = Some(slice).filter(|slice| matches!(slice, Slice::Each(..)));
                mixed.into_iter().flat_map(move |slice| {
                    (0..SLICE).filter_map(move |h| {
                        let place = h.checked_mul(CHUNK_AREA)?.checked_add(column)?;
                        let level = level_at(from.saturating_add(h)).saturating_add(slot.lift);
                        Some((Cell(x, y, level), slice.get(place)?))
                    })
                })
            })
        })
    }

    /// Shows every open cell, one piece after the other. Most slices hold only rock and air, and are
    /// passed over at once.
    pub fn each_open(&self, mut show: impl FnMut(Cell)) {
        for corner in Self::pieces() {
            let slot = locate(corner.0, corner.1).and_then(|(slot, _)| self.slots.get(slot));
            let Some(Slot { chunk, lift, .. }) = slot else {
                continue;
            };
            for (n, slice) in chunk.slices.iter().enumerate() {
                let Slice::Each(kinds, cells) = slice else {
                    continue;
                };
                let open: Vec<bool> = kinds.iter().map(|kind| kind.open()).collect();
                if !open.contains(&true) {
                    continue;
                }
                let from = n.saturating_mul(SLICE);
                for (h, layer) in cells.chunks(CHUNK_AREA).enumerate() {
                    let level = level_at(from.saturating_add(h)).saturating_add(*lift);
                    for ((x, y), kind) in Self::piece(corner).zip(layer) {
                        if open.get(usize::from(*kind)) == Some(&true) {
                            show(Cell(x, y, level));
                        }
                    }
                }
            }
        }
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
        let (slot, column) = locate(cell.0, cell.1)?;
        let Slot { chunk, lift, .. } = self.slots.get(slot)?;
        let level = cell.2.saturating_sub(*lift);
        match height_of(level) {
            _ if !(BOTTOM..=TOP).contains(&cell.2) => None,
            Some(height) => chunk.get(column, height),
            None if level < DEEP => Some(Block::Solid(Rock::Granite)),
            None => Some(Block::Air),
        }
    }

    pub fn open(&self, cell: Cell) -> bool {
        self.block(cell).is_some_and(Block::open)
    }

    /// What the height of the river makes of the floor of a cell on the present day.
    fn tide(&self, cell: Cell, kind: Terrain) -> Terrain {
        let column = self.column(cell.0, cell.1);
        let column = column.filter(|column| cell.2 == column.ground);
        let Some(turn) = column.and_then(|column| column.turn) else {
            return kind;
        };
        let stage = self.sky.height(turn);
        let wet = kind == Terrain::Water;
        match stage - turn.stage {
            over if wet && over < 0.0 => Terrain::Bed,
            over if !wet && over >= WADE => Terrain::Water,
            over if !wet && over >= 0.0 => Terrain::Flood,
            _ => kind,
        }
    }

    /// The block that the player meets in a cell on the present day. Trees and boulders stand in
    /// the water of a flood.
    pub fn today(&self, cell: Cell, block: Block) -> Block {
        match block {
            Block::Floor(kind) if !kind.tree() && kind != Terrain::Boulder => {
                Block::Floor(self.tide(cell, kind))
            }
            _ => block,
        }
    }

    /// Whether a river has spread over a cell that is dry on other days.
    pub fn flooded(&self, cell: Cell) -> bool {
        self.column(cell.0, cell.1)
            .filter(|column| column.ground == cell.2)
            .and_then(|column| column.turn)
            .is_some_and(|turn| turn.stage > 0.0 && self.sky.height(turn) >= turn.stage)
    }

    /// The snow, the leaves and the water of a cell, on its own slope.
    pub fn band(&self, cell: Cell) -> Band {
        let facing = self.column(cell.0, cell.1).map_or(0, |c| c.facing);
        let band = self.sky.band(cell.2).on(facing);
        match self.moisture(cell) {
            Some((full, near)) => band.watered(full, near),
            None => band,
        }
    }

    /// Whether the water of a cell comes out of the ground close by.
    pub fn spring(&self, cell: Cell) -> bool {
        let turn = self.column(cell.0, cell.1).and_then(|column| column.turn);
        turn.is_some_and(|turn| turn.spring)
    }

    /// How thick the fog is over a cell, from 0 to 1. It gathers over water and wet ground, and under
    /// trees.
    pub fn fog(&self, cell: Cell) -> f32 {
        let Some(column) = self.column(cell.0, cell.1).filter(|c| c.ground <= cell.2) else {
            return 0.0;
        };
        let (water, shade) = match self.block(Cell(cell.0, cell.1, column.ground)) {
            Some(Block::Floor(Terrain::Water)) => (1.0, 0.0),
            _ => self
                .lie(Cell(cell.0, cell.1, column.ground))
                .map_or((0.0, 0.0), |(lie, near)| (near, lie.shade)),
        };
        self.sky.fog(water, shade)
    }

    /// What a column offers to its plants.
    fn place_of(&self, x: i16, y: i16) -> Option<&Soil> {
        let (slot, _) = locate(x, y)?;
        let slot = self.slots.get(slot)?;
        let sites = if slot.sites.is_empty() {
            &self.sites
        } else {
            &slot.sites
        };
        let column = self.column(x, y)?;
        sites.get(usize::try_from(column.site).ok()?)
    }

    /// Whether the plants of a column burn in the dry season.
    pub fn burns(&self, x: i16, y: i16) -> bool {
        self.place_of(x, y).is_some_and(|site| site.burns)
    }

    /// The kind of ground of a cell, for the water in it.
    pub fn lie(&self, cell: Cell) -> Option<(Lie, f32)> {
        let column = self.column(cell.0, cell.1);
        let column = column.filter(|column| column.ground == cell.2)?;
        let site = self.place_of(cell.0, cell.1)?;
        let lie = Lie::new(column.facing, site.drains, column.humus.leaves);
        Some((lie, site.near))
    }

    /// How full of water the ground of a cell is, and how close the water table is to its roots, both
    /// from 0 to 1.
    pub fn moisture(&self, cell: Cell) -> Option<(f32, f32)> {
        let (lie, near) = self.lie(cell)?;
        let full = self.sky.moist(lie, cell.2);
        Some((fed(full, near, self.sky.table()), near))
    }

    /// How soft the ground of a cell is, from 0 to 1. A flood leaves mud for some days, and so do
    /// heavy rain and melting snow. Roots and dead leaves hold the ground together.
    pub fn mud(&self, cell: Cell) -> f32 {
        let column = self.column(cell.0, cell.1);
        let Some(column) = column.filter(|column| column.ground == cell.2) else {
            return 0.0;
        };
        let band = self.band(cell);
        let (soft, silt) = match self.block(cell) {
            Some(Block::Floor(Terrain::Ground)) => (1.0, 1.0),
            Some(Block::Floor(Terrain::Plant(_) | Terrain::Sapling(_))) => (0.6, 0.9),
            Some(Block::Ramp(_)) => (0.5, 0.5),
            _ => return 0.0,
        };
        if band.mild < 0.0 || self.flooded(cell) {
            return 0.0;
        }
        // Water runs through sand, and hardly any earth covers the bare rock.
        let soft = match column.region {
            Region::SandDesert | Region::Beach | Region::Badlands => soft * 0.15,
            Region::Mountain | Region::Snow | Region::Glacier => soft * 0.3,
            _ => soft,
        };
        let drains = self.lie(cell).map_or(1.0, |(lie, _)| lie.drains.soft());
        let rain = band.mud() * soft * drains * column.humus.leaves.mul_add(-0.6, 1.0);
        let flood = column.turn.map_or(0.0, |turn| self.sky.silt(turn));
        rain.max(flood * silt).clamp(0.0, 1.0)
    }

    /// Notes that the floods of a bank reach the floor of a cave, some steps from its entrance.
    pub fn drench(&mut self, cell: Cell, far: u16, turn: Turn) {
        let Some((slot, column)) = locate(cell.0, cell.1) else {
            return;
        };
        if let Some(slot) = self.slots.get_mut(slot) {
            if let Some(height) = height_of(cell.2.saturating_sub(slot.lift)) {
                let seeps = &mut Arc::make_mut(&mut slot.chunk).seeps;
                seeps.insert((column, height), Seep { far, turn });
            }
        }
    }

    /// How wet the floods have left the floor of a cave, from 0 to 1. The water comes in by the
    /// entrance, and leaves the deepest part first.
    pub fn damp(&self, cell: Cell) -> f32 {
        let seep = locate(cell.0, cell.1).and_then(|(slot, column)| {
            let slot = self.slots.get(slot)?;
            if slot.chunk.seeps.is_empty() {
                return None;
            }
            let height = height_of(cell.2.saturating_sub(slot.lift))?;
            slot.chunk.seeps.get(&(column, height))
        });
        seep.map_or(0.0, |seep| {
            let far = f32::from(seep.far) / f32::from(SEEPS);
            self.sky.seep(seep.turn).mul_add(2.0, -far).clamp(0.0, 1.0)
        })
    }

    /// How many times longer a step onto a cell takes than on firm and dry ground. The worst of the
    /// water, the mud and the snow counts, and not all of them.
    pub fn toll(&self, cell: Cell) -> f32 {
        let block = self.block(cell);
        let climb = if matches!(block, Some(Block::Ramp(_))) {
            CLIMB
        } else {
            1.0
        };
        if !self.under_sky(cell) {
            return self.damp(cell).mul_add(SLIPPERY - 1.0, 1.0) * climb;
        }
        let wet = if self.afloat(cell) {
            STROKE
        } else if self.wet(cell) {
            WATER
        } else {
            self.mud(cell).mul_add(MUD - 1.0, 1.0)
        };
        if self.wet(cell) {
            return wet;
        }
        let log = if self.log(cell).is_some() { LOG } else { 1.0 };
        wet.max(self.drift_toll(cell)).max(log) * climb
    }

    /// Whether rain and snow reach a cell, and not only the ground above its cave.
    fn under_sky(&self, cell: Cell) -> bool {
        self.column(cell.0, cell.1)
            .is_some_and(|column| cell.2 >= column.ground)
    }

    /// How many times longer a step in the snow of a level takes. The effort grows with the depth, and
    /// the pace falls with the root of that. A millimeter of water makes half a centimeter of settled
    /// snow.
    fn drift_toll(&self, cell: Cell) -> f32 {
        let depth = self.band(cell).snow * 0.5;
        if depth < 5.0 {
            1.0
        } else {
            depth.min(60.0).mul_add(0.08, 1.3).sqrt()
        }
    }

    /// The same for a step of a route, as a whole number in hundredths.
    fn price(&self, from: Cell, to: Cell) -> Option<u32> {
        let effort = self.effort(from, to)?;
        // Only small numbers can be made whole, and a slow swim needs less detail.
        let (fine, size) = if effort < 2.5 { (100.0, 1) } else { (10.0, 10) };
        let parts = u32::try_from(mapgen::column((effort * fine).ceil())?).ok()?;
        Some(parts.saturating_mul(size))
    }

    /// How high the largest river close to a cell stands, if there is one in sight.
    pub fn river(&self, cell: Cell) -> Option<f32> {
        let near = (-32..=32_i16).step_by(4);
        let places = near
            .clone()
            .flat_map(|dy| near.clone().map(move |dx| (dx, dy)));
        places
            .filter_map(|way| {
                let Cell(x, y, _) = cell.offset(way, 0);
                self.column(x, y)?.turn.filter(|turn| !turn.spring)
            })
            .max_by(|a, b| a.flow.total_cmp(&b.flow))
            .map(|turn| self.sky.stage(turn.flow))
    }

    /// Whether the water of a cell is hard enough to walk on.
    pub fn frozen(&self, cell: Cell) -> bool {
        let salty = self.salt(cell.0, cell.1) == Salt::Salty;
        // Water that runs holds its ice only as long as it does not rise.
        let turn = self.column(cell.0, cell.1).and_then(|c| c.turn);
        let whole = turn.is_none_or(|turn| self.sky.icebound(turn));
        whole && self.sky.frozen(cell.2, salty)
    }

    /// The closest free place for somebody on whose feet a tree has grown.
    pub fn aside(&self, cell: Cell) -> Cell {
        let ways = SIDES.into_iter().chain(CORNERS);
        let mut places = ways.map(|way| cell.offset(way, 0));
        places.find(|place| self.open(*place)).unwrap_or(cell)
    }

    /// The first thing met when looking straight down a column from a level.
    pub fn top(&self, x: i16, y: i16, level: i16) -> Option<(Cell, Block)> {
        let (chunk, column) = locate(x, y)?;
        let Slot { chunk, lift, .. } = self.slots.get(chunk)?;
        let mut own = level
            .saturating_sub(*lift)
            .min(chunk.crest.get(column).copied()?);
        while own >= DEEP {
            let block = chunk.get(column, height_of(own)?)?;
            if block != Block::Air {
                return Some((Cell(x, y, own.saturating_add(*lift)), block));
            }
            own = own.checked_sub(1)?;
        }
        let level = own.saturating_add(*lift);
        (level >= BOTTOM).then_some((Cell(x, y, level), Block::Solid(Rock::Granite)))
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
        self.straight(from, way, self.open(flat))
    }

    /// Takes one step to a side whose next cell is known to be open or not.
    fn straight(&self, from: Cell, way: Direction, open: bool) -> Option<Cell> {
        let flat = from.offset(way, 0);
        if self.block(from) == Some(Block::Ramp(way)) {
            let up = from.offset(way, 1);
            return self.open(up).then_some(up);
        }
        if open {
            return Some(flat);
        }
        let down = from.offset(way, -1);
        let back = (way.0.saturating_neg(), way.1.saturating_neg());
        (self.block(flat) == Some(Block::Air) && self.block(down) == Some(Block::Ramp(back)))
            .then_some(down)
    }

    pub fn neighbors(&self, cell: Cell) -> impl Iterator<Item = (Cell, u32)> + '_ {
        // Each corner needs both sides next to it, so they are looked at only once.
        let sides = SIDES.map(|way| (way, self.open(cell.offset(way, 0))));
        let open = move |way: Direction| sides.contains(&(way, true));
        let straight = sides.into_iter().filter_map(move |(way, open)| {
            let next = self.straight(cell, way, open)?;
            Some((next, STRAIGHT))
        });
        let diagonal = CORNERS.into_iter().filter_map(move |way| {
            let next = cell.offset(way, 0);
            let clear = open((way.0, 0)) && open((0, way.1)) && self.open(next);
            clear.then_some((next, DIAGONAL))
        });
        straight.chain(diagonal)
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

    /// Whether a route can still be walked from a cell to its end.
    pub fn clear(&self, from: Cell, route: &VecDeque<Cell>) -> bool {
        let steps = std::iter::once(&from).chain(route).zip(route);
        steps.into_iter().all(|(from, to)| self.joins(*from, *to))
    }

    /// Whether one step still leads from a cell to the next one. Both sides of a diagonal count.
    pub fn joins(&self, from: Cell, to: Cell) -> bool {
        let way = (to.0.saturating_sub(from.0), to.1.saturating_sub(from.1));
        self.step(from, way) == Some(to)
    }

    /// The quickest route (A*), crossing levels by ramps where needed.
    pub fn path(&self, start: Cell, goal: Cell) -> Option<VecDeque<Cell>> {
        if !self.open(goal) || !self.open(start) {
            return None;
        }
        if self.shut_in(goal, start) {
            return None;
        }
        // Where snow lies on both ends, hardly any way goes around it.
        let snow = [start, goal].map(|cell| {
            let snow = self.under_sky(cell).then(|| self.drift_toll(cell));
            mapgen::column(snow.unwrap_or(1.0) * 100.0).map_or(100, i16::unsigned_abs)
        });
        let least = snow.into_iter().min().map_or(100, u32::from);
        let left = |cell| estimate(cell, goal).saturating_mul(least).div_euclid(100);
        let mut frontier = BinaryHeap::from([Reverse((left(start), 0_u32, start))]);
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
                let known = best.get(&other).map_or(u32::MAX, |known| known.0);
                // Firm ground is the least that it costs.
                if cost.saturating_add(price) >= known {
                    continue;
                }
                let Some(toll) = self.price(cell, other) else {
                    continue;
                };
                let price = price.saturating_mul(toll).div_euclid(100);
                let total = cost.saturating_add(price);
                if total < known {
                    best.insert(other, (total, cell));
                    let rank = total.saturating_add(left(other));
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
