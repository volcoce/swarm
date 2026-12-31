use std::collections::{HashMap, VecDeque};

pub const EDGE: i16 = 64;
pub const ROW_HEIGHT: f32 = 0.866_025_4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cell(pub i16, pub i16);

impl Cell {
    pub fn center(self) -> (f32, f32) {
        (
            f32::from(self.1 & 1).mul_add(0.5, f32::from(self.0)),
            f32::from(self.1) * ROW_HEIGHT,
        )
    }

    // Odd rows sit half a tile to the right. A vertical key alternates diagonals.
    pub const fn step(self, dx: i16, dy: i16) -> Self {
        let offset = match (dx, dy) {
            (x, 0) => x,
            (-1, _) => (self.1 & 1).saturating_sub(1),
            (1, _) => self.1 & 1,
            _ => 0,
        };
        Self(self.0.saturating_add(offset), self.1.saturating_add(dy))
    }

    pub fn neighbors(self) -> [Self; 6] {
        [(-1, 0), (1, 0), (-1, -1), (1, -1), (-1, 1), (1, 1)].map(|(x, y)| self.step(x, y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Terrain {
    Grass,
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

#[derive(Clone, Copy)]
pub struct Tile {
    pub cell: Cell,
    pub kind: Terrain,
    pub shade: u8,
}

pub struct World {
    pub seed: u16,
    pub tiles: Vec<Tile>,
    lookup: HashMap<Cell, Terrain>,
}

fn terrain(cell: Cell, seed: u16) -> Tile {
    use Terrain::{Bridge, Coal, Copper, Grass, Iron, Pine, River, Rock};
    let (x, y) = cell.center();
    let phase = f32::from(seed % 97);
    let wave = y.mul_add(0.18, phase).sin();
    let river = (x - (2.4f32.mul_add(wave, 11.0) + (y * 0.07).sin())).abs();
    let [col_low, col_high] = cell.0.to_le_bytes();
    let [row_low, row_high] = cell.1.to_le_bytes();
    let n = u32::from_le_bytes([col_low, row_low, col_high, row_high])
        .wrapping_add(u32::from(seed))
        .wrapping_mul(2_654_435_761);
    let [shade, _, jitter, _] = (n ^ n.rotate_left(13)).to_le_bytes();
    let noise = f32::from(jitter) / 255.0;
    let grove = x.mul_add(0.32, phase).sin()
        + y.mul_add(0.48, -phase).cos()
        + x.mul_add(0.22, y * 0.31).sin();
    let near = |u: f32, v: f32| (x - u).hypot(y - v) < 1.25 + noise;
    let kind = if river < 0.45f32.mul_add((y * 0.4).sin(), 1.8) {
        if cell.1 % 24 == 0 { Bridge } else { River }
    } else if x.hypot(y) < 5.0 || (cell.1 % 24 == 0 && (0.0..=17.0).contains(&x)) {
        Grass
    } else if near(-7.0, -4.0) {
        Iron
    } else if near(-9.0, 4.0) {
        Copper
    } else if near(5.5, 5.0) {
        Coal
    } else if near(4.0, -6.0) {
        Rock
    } else if grove + noise > 2.0 || near(-6.0, 0.0) {
        Pine
    } else if grove - noise < -2.96 {
        Rock
    } else {
        Grass
    };
    Tile { cell, kind, shade }
}

impl World {
    pub fn new(seed: u16) -> Self {
        let tiles: Vec<_> = (-EDGE..=EDGE)
            .flat_map(|r| (-EDGE..=EDGE).map(move |i| terrain(Cell(i, r), seed)))
            .collect();
        let lookup = tiles.iter().map(|t| (t.cell, t.kind)).collect();
        Self {
            seed,
            tiles,
            lookup,
        }
    }

    pub fn open(&self, cell: Cell) -> bool {
        self.lookup.get(&cell).is_some_and(|t| t.open())
    }

    pub fn path(&self, start: Cell, goal: Cell) -> Option<VecDeque<Cell>> {
        if !self.open(goal) || !self.open(start) {
            return None;
        }
        let mut frontier = VecDeque::from([start]);
        let mut parent = HashMap::from([(start, start)]);
        while let Some(cell) = frontier.pop_front() {
            if cell == goal {
                let mut result = VecDeque::new();
                let mut node = goal;
                while node != start {
                    result.push_front(node);
                    node = *parent.get(&node)?;
                }
                return Some(result);
            }
            for other in cell.neighbors() {
                if self.open(other) && !parent.contains_key(&other) {
                    parent.insert(other, cell);
                    frontier.push_back(other);
                }
            }
        }
        None
    }
}
