//! The ground as the camera sees it. The ground turns by quarters under the
//! camera, the other way, and `Lay` adds the eighths between them, so that whatever draws only knows one direction: away from the eye is up the screen.

use crate::{
    fallen::Log,
    mapgen::Stream,
    player::Player,
    region::Salt,
    sky::{Band, Sky},
    world::{Block, Cell, Column, Direction, HIGH, LOW, Province, Region, Terrain, World},
};

/// The quarters of a turn that the camera has made to the right, from looking north.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Facing {
    #[default]
    North,
    East,
    South,
    West,
}

/// The place on the other side of the middle of the world.
fn across(v: f32) -> f32 {
    f32::from(LOW.saturating_add(HIGH)) - v
}

const fn mirror(v: i16) -> i16 {
    LOW.saturating_add(HIGH).saturating_sub(v)
}

impl Facing {
    pub const fn right(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    pub const fn left(self) -> Self {
        self.right().right().right()
    }

    /// The turn that undoes this one.
    const fn back(self) -> Self {
        match self {
            Self::East => Self::West,
            Self::West => Self::East,
            other => other,
        }
    }

    /// Where a column and a row of the world are seen.
    pub fn point(self, (x, y): (f32, f32)) -> (f32, f32) {
        match self {
            Self::North => (x, y),
            Self::East => (y, across(x)),
            Self::South => (across(x), across(y)),
            Self::West => (across(y), x),
        }
    }

    /// The column and the row of the world that are seen at a place.
    pub fn ground(self, seen: (f32, f32)) -> (f32, f32) {
        self.back().point(seen)
    }

    pub const fn cell(self, Cell(x, y, z): Cell) -> Cell {
        match self {
            Self::North => Cell(x, y, z),
            Self::East => Cell(y, mirror(x), z),
            Self::South => Cell(mirror(x), mirror(y), z),
            Self::West => Cell(mirror(y), x, z),
        }
    }

    pub const fn cell_back(self, seen: Cell) -> Cell {
        self.back().cell(seen)
    }

    /// The way on the screen of a way in the world.
    pub const fn way(self, (x, y): Direction) -> Direction {
        match self {
            Self::North => (x, y),
            Self::East => (y, x.saturating_neg()),
            Self::South => (x.saturating_neg(), y.saturating_neg()),
            Self::West => (y.saturating_neg(), x),
        }
    }

    pub const fn way_back(self, seen: Direction) -> Direction {
        self.back().way(seen)
    }

    /// The same for what flows or blows.
    pub fn stream(self, (x, y): (f32, f32)) -> (f32, f32) {
        match self {
            Self::North => (x, y),
            Self::East => (y, -x),
            Self::South => (-x, -y),
            Self::West => (-y, x),
        }
    }

    const fn block(self, block: Block) -> Block {
        match block {
            Block::Ramp(way) => Block::Ramp(self.way(way)),
            Block::Floor(Terrain::Trunk(plant, way)) => {
                Block::Floor(Terrain::Trunk(plant, self.way(way)))
            }
            other => other,
        }
    }

    /// The player where they are seen, with their path.
    pub fn player(self, player: &Player) -> Player {
        let mut seen = player.clone();
        seen.cell = self.cell(player.cell);
        for cell in &mut seen.path {
            *cell = self.cell(*cell);
        }
        seen
    }
}

/// The world under a turned camera. All its columns, rows and ways are those of the screen.
#[derive(Clone, Copy)]
pub struct Scape<'a> {
    world: &'a World,
    pub facing: Facing,
    pub sky: &'a Sky,
}

impl<'a> Scape<'a> {
    pub const fn new(world: &'a World, facing: Facing) -> Self {
        Self {
            world,
            facing,
            sky: &world.sky,
        }
    }

    /// The world as it is stored, with the north up the screen.
    pub const fn north(world: &'a World) -> Self {
        Self::new(world, Facing::North)
    }

    const fn spot(&self, x: i16, y: i16) -> (i16, i16) {
        let Cell(x, y, _) = self.facing.cell_back(Cell(x, y, 0));
        (x, y)
    }

    /// What changes when all the trees have to be made again.
    pub const fn made(&self) -> (Direction, Facing) {
        (self.world.middle, self.facing)
    }

    pub const fn years(&self) -> i16 {
        self.world.years
    }

    pub fn age(&self) -> f32 {
        self.world.age()
    }

    pub fn top(&self, x: i16, y: i16, level: i16) -> Option<(Cell, Block)> {
        let spot = self.spot(x, y);
        let (cell, block) = self.world.top(spot.0, spot.1, level)?;
        Some((Cell(x, y, cell.2), self.facing.block(block)))
    }

    pub fn block(&self, cell: Cell) -> Option<Block> {
        let block = self.world.block(self.facing.cell_back(cell))?;
        Some(self.facing.block(block))
    }

    pub fn column(&self, x: i16, y: i16) -> Option<Column> {
        let (x, y) = self.spot(x, y);
        let column = self.world.column(x, y)?;
        let stream = column.stream.map(|stream| Stream {
            way: self.facing.stream(stream.way),
            ..stream
        });
        Some(Column { stream, ..column })
    }

    pub fn region(&self, x: i16, y: i16) -> Option<Region> {
        let (x, y) = self.spot(x, y);
        self.world.region(x, y)
    }

    pub fn province(&self, x: i16, y: i16) -> Option<Province> {
        let (x, y) = self.spot(x, y);
        self.world.province(x, y)
    }

    pub fn shallow(&self, x: i16, y: i16) -> bool {
        let (x, y) = self.spot(x, y);
        self.world.shallow(x, y)
    }

    pub fn salt(&self, x: i16, y: i16) -> Salt {
        let (x, y) = self.spot(x, y);
        self.world.salt(x, y)
    }

    pub fn luck(&self, x: i16, y: i16) -> [u8; 4] {
        let (x, y) = self.spot(x, y);
        self.world.luck(x, y)
    }

    pub fn drift(&self, x: i16, y: i16) -> [u8; 4] {
        let (x, y) = self.spot(x, y);
        self.world.drift(x, y)
    }

    /// The luck of a column for the snow.
    pub fn flake(&self, x: i16, y: i16) -> u8 {
        let (x, y) = self.spot(x, y);
        let [luck, ..] = self.world.anchor.roll(x, y, 7).to_le_bytes();
        luck
    }

    pub fn outdoors(&self, cell: Cell) -> bool {
        self.world.outdoors(self.facing.cell_back(cell))
    }

    pub fn footing(&self, cell: Cell) -> f32 {
        self.world.footing(self.facing.cell_back(cell))
    }

    pub fn flooded(&self, cell: Cell) -> bool {
        self.world.flooded(self.facing.cell_back(cell))
    }

    pub fn depth(&self, cell: Cell) -> f32 {
        self.world.depth(self.facing.cell_back(cell))
    }

    pub fn afloat(&self, cell: Cell) -> bool {
        self.world.afloat(self.facing.cell_back(cell))
    }

    /// The current of a cell, as it is seen.
    pub fn current(&self, cell: Cell) -> (f32, f32) {
        let current = self.world.current(self.facing.cell_back(cell));
        self.facing.stream(current)
    }

    pub fn fog(&self, cell: Cell) -> f32 {
        self.world.fog(self.facing.cell_back(cell))
    }

    pub fn scarred(&self, foot: Cell) -> bool {
        self.world.scarred(self.facing.cell_back(foot))
    }

    pub fn flame(&self, cell: Cell) -> f32 {
        self.world.flame(self.facing.cell_back(cell))
    }

    /// The lightning of the last second, where it is seen.
    pub fn bolts(&self) -> impl Iterator<Item = (Cell, f32, f32)> + '_ {
        let bolts = self.world.bolts();
        bolts.map(|(cell, high, since)| (self.facing.cell(cell), high, since))
    }

    pub fn spring(&self, cell: Cell) -> bool {
        self.world.spring(self.facing.cell_back(cell))
    }

    /// How wet the floods have left the floor of a cave.
    pub fn damp(&self, cell: Cell) -> f32 {
        self.world.damp(self.facing.cell_back(cell))
    }

    /// The snow, the leaves and the water of a cell, on its own slope.
    pub fn band(&self, cell: Cell) -> Band {
        self.world.band(self.facing.cell_back(cell))
    }

    pub fn mud(&self, cell: Cell) -> f32 {
        self.world.mud(self.facing.cell_back(cell))
    }

    pub fn frozen(&self, cell: Cell) -> bool {
        self.world.frozen(self.facing.cell_back(cell))
    }

    pub fn foot(&self, cell: Cell) -> Cell {
        let foot = self.world.foot(self.facing.cell_back(cell));
        self.facing.cell(foot)
    }

    pub fn broad(&self, foot: Cell) -> bool {
        self.world.broad(self.facing.cell_back(foot))
    }

    /// The ramps and the trunks keep the way that they have on the screen.
    pub fn today(&self, cell: Cell, block: Block) -> Block {
        self.world.today(self.facing.cell_back(cell), block)
    }

    /// The piece of a fallen trunk on a cell, as it lies on the screen.
    pub fn log(&self, cell: Cell) -> Option<Log> {
        let log = self.world.log(self.facing.cell_back(cell))?;
        Some(Log {
            foot: self.facing.way(log.foot),
            tip: self.facing.way(log.tip),
            ..log
        })
    }

    pub fn step(&self, from: Cell, way: Direction) -> Option<Cell> {
        let from = self.facing.cell_back(from);
        let next = self.world.step(from, self.facing.way_back(way))?;
        Some(self.facing.cell(next))
    }
}
