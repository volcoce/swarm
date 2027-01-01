//! A coarser view of the planet, for what moves over long distances: plates, winds and currents.
//! Each of its cells stands for a square of tiles. Its east joins its west, as on a real planet.

use super::noise::LOW;
use super::noise::{Grid, column, rough};

/// Cells along each side, and tiles along the side of a cell.
pub const CELLS: i16 = 128;
pub const STEP: i16 = 4;
const COUNT: usize = 128;

#[derive(Clone)]
pub struct Coarse<T>(Vec<T>);

/// Every cell, row by row from the north.
pub fn cells() -> impl Iterator<Item = (i16, i16)> {
    (0..CELLS).flat_map(|y| (0..CELLS).map(move |x| (x, y)))
}

/// The cell that holds a tile.
pub const fn cell(x: i16, y: i16) -> (i16, i16) {
    (
        x.saturating_sub(LOW).div_euclid(STEP),
        y.saturating_sub(LOW).div_euclid(STEP),
    )
}

fn slot(x: i16, y: i16) -> usize {
    let row = usize::from(y.clamp(0, CELLS.saturating_sub(1)).unsigned_abs());
    let column = usize::from(x.rem_euclid(CELLS).unsigned_abs());
    row.saturating_mul(COUNT).saturating_add(column)
}

/// Noise that meets itself around the planet. The place is given in cells.
pub fn around(x: f32, y: f32, scale: f32, layers: u8, purpose: u8, seed: u16) -> f32 {
    let wide = f32::from(CELLS);
    let share = ((x / wide - 0.75) * 4.0).clamp(0.0, 1.0);
    let here = rough(x, y, scale, layers, purpose, seed);
    if share <= 0.0 {
        return here;
    }
    let there = rough(x - wide, y, scale, layers, purpose, seed);
    (there - here).mul_add(share, here)
}

/// How much the three cells around a place count, for a place from 0 to 1 across the middle one.
fn shares(place: f32) -> [f32; 3] {
    let rest = place - 0.5;
    let side = |d: f32| (d + 0.5) * (d + 0.5) * 0.5;
    [side(-rest), rest.mul_add(-rest, 0.75), side(rest)]
}

/// A place between cells, and how much each of the nine cells around it counts.
pub struct Spot {
    cell: (i16, i16),
    across: [f32; 3],
    down: [f32; 3],
}

impl Spot {
    /// The place is given in tiles.
    pub fn new(x: f32, y: f32) -> Self {
        let split = |place: f32| {
            let place = place.clamp(-255.9, 255.4);
            let tile = column(place).unwrap_or(LOW);
            let from = tile.saturating_sub(LOW);
            let inside = f32::from(from.rem_euclid(STEP)) + place - f32::from(tile) + 0.5;
            (from.div_euclid(STEP), shares(inside / f32::from(STEP)))
        };
        let ((x, across), (y, down)) = (split(x), split(y));
        Self {
            cell: (x, y),
            across,
            down,
        }
    }
}

impl<T: Copy + Default> Coarse<T> {
    pub fn new(value: T) -> Self {
        Self(vec![value; COUNT.saturating_mul(COUNT)])
    }

    pub fn from_fn(mut make: impl FnMut(i16, i16) -> T) -> Self {
        Self(cells().map(|(x, y)| make(x, y)).collect())
    }

    /// The value of a cell. Beyond a pole it is that of the last row.
    pub fn get(&self, x: i16, y: i16) -> T {
        self.0.get(slot(x, y)).copied().unwrap_or_default()
    }

    pub fn set(&mut self, x: i16, y: i16, value: T) {
        if let Some(place) = self.0.get_mut(slot(x, y)) {
            *place = value;
        }
    }
}

impl Coarse<f32> {
    /// The mean of the tiles of each cell.
    pub fn mean(value: impl Fn(i16, i16) -> f32) -> Self {
        Self::from_fn(|x, y| {
            let start = |v: i16| v.saturating_mul(STEP).saturating_add(LOW);
            let mut sum = 0.0;
            for v in 0..STEP {
                for u in 0..STEP {
                    sum += value(start(x).saturating_add(u), start(y).saturating_add(v));
                }
            }
            sum / f32::from(STEP) / f32::from(STEP)
        })
    }

    /// A smooth value at a place given in tiles.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        self.within(&Spot::new(x, y))
    }

    pub fn within(&self, spot: &Spot) -> f32 {
        let (x, y) = spot.cell;
        let mut total = 0.0;
        for (dy, b) in (-1..=1).zip(spot.down) {
            for (dx, a) in (-1..=1).zip(spot.across) {
                let value = self.get(x.saturating_add(dx), y.saturating_add(dy));
                total = value.mul_add(a * b, total);
            }
        }
        total
    }

    /// The same values for every tile, without steps between the cells.
    pub fn spread(&self) -> Grid<f32> {
        let split = |tile: i16| {
            let from = tile.saturating_sub(LOW);
            let inside = f32::from(from.rem_euclid(STEP)) + 0.5;
            (from.div_euclid(STEP), shares(inside / f32::from(STEP)))
        };
        Grid::from_fn(|x, y| {
            let ((x, across), (y, down)) = (split(x), split(y));
            let cell = (x, y);
            self.within(&Spot { cell, across, down })
        })
    }

    /// The value less than one cell away, where a wind or a current that moves a cell comes from.
    pub fn upstream(&self, (x, y): (i16, i16), (east, south): (f32, f32)) -> f32 {
        let back = |v: i16, way: f32| {
            if way > 0.0 {
                v.saturating_sub(1)
            } else {
                v.saturating_add(1)
            }
        };
        let (u, v) = (back(x, east), back(y, south));
        let (east, south) = (east.abs().min(1.0), south.abs().min(1.0));
        let blend = |from: f32, to: f32, share: f32| (to - from).mul_add(share, from);
        blend(
            blend(self.get(x, y), self.get(u, y), east),
            blend(self.get(x, v), self.get(u, v), east),
            south,
        )
    }

    /// The mean of each cell and of those around it, taken several times.
    pub fn soften(&self, times: u8) -> Self {
        let mean = |(own, beside): (&f32, f32)| own.mul_add(0.5, beside * 0.25);
        let mut own = self.clone();
        for _ in 0..times {
            let mut across = Vec::with_capacity(own.0.len());
            for row in own.0.chunks_exact(COUNT) {
                let (west, east) = (
                    row.iter().cycle().skip(COUNT - 1),
                    row.iter().cycle().skip(1),
                );
                let beside = west.zip(east).map(|(west, east)| west + east);
                across.extend(row.iter().zip(beside).map(mean));
            }
            let row = |at: usize| across.chunks_exact(COUNT).nth(at.min(COUNT - 1));
            own.0.clear();
            for at in 0..COUNT {
                let [north, here, south] = [at.saturating_sub(1), at, at.saturating_add(1)]
                    .map(|at| row(at).unwrap_or(&[]));
                let beside = north.iter().zip(south).map(|(north, south)| north + south);
                own.0.extend(here.iter().zip(beside).map(mean));
            }
        }
        own
    }

    /// How fast the value grows to the east and to the south, for each cell.
    pub fn slope(&self, x: i16, y: i16) -> (f32, f32) {
        let across = self.get(x.saturating_add(1), y) - self.get(x.saturating_sub(1), y);
        let down = self.get(x, y.saturating_add(1)) - self.get(x, y.saturating_sub(1));
        (across * 0.5, down * 0.5)
    }
}
