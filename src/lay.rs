//! How the square tiles lie on the screen. The camera always looks down at the ground halfway between
//! straight down and straight ahead, and only turns around. Whatever way it looks, the ground is as
//! wide as it is, and its depth and its heights are shortened by the same share, so that things keep
//! their size when the camera turns. Seen from a side the tiles are rectangles, and from a corner they
//! are diamonds.

use crate::world::{Cell, Direction};
use std::f32::consts::FRAC_1_SQRT_2;

/// How much of a depth or of a height is seen, at half a right angle.
const SEEN: f32 = FRAC_1_SQRT_2;
/// Height of one level on the screen, in widths of a tile. A level is as high as a tile is wide.
pub const LIFT: f32 = SEEN;
/// A tile toward the eye, seen on the screen.
pub const DEEP: f32 = SEEN;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lay {
    /// From a side of the tiles.
    #[default]
    Square,
    /// From a corner.
    Diamond,
}

impl Lay {
    /// Where a way along the ground goes on the screen, in widths of a tile.
    pub fn flat(self, (x, y): (f32, f32)) -> (f32, f32) {
        match self {
            Self::Square => (x, y * SEEN),
            // Along the ground, the corner lies at the same share of both sides.
            Self::Diamond => ((x - y) * FRAC_1_SQRT_2, (x + y) * FRAC_1_SQRT_2 * SEEN),
        }
    }

    /// Where a place is seen: to the right, and down.
    pub fn at(self, x: f32, y: f32, height: f32) -> (f32, f32) {
        let (u, v) = self.flat((x, y));
        (u, height.mul_add(-LIFT, v))
    }

    pub fn cell(self, Cell(x, y, z): Cell) -> (f32, f32) {
        self.at(f32::from(x), f32::from(y), f32::from(z))
    }

    /// The column and the row that are seen at a place, on ground of some height.
    pub fn back(self, (u, v): (f32, f32), height: f32) -> (f32, f32) {
        let south = height.mul_add(LIFT, v) / SEEN;
        match self {
            Self::Square => (u, south),
            Self::Diamond => ((south + u) * FRAC_1_SQRT_2, (south - u) * FRAC_1_SQRT_2),
        }
    }

    /// How far across the screen the next column lies. From a corner, columns are counted eastward less
    /// the rows southward.
    pub const fn stride(self) -> f32 {
        match self {
            Self::Square => 1.0,
            Self::Diamond => FRAC_1_SQRT_2,
        }
    }

    /// The order in which columns are drawn, from the back to the front.
    pub const fn depth(self, x: i16, y: i16) -> i16 {
        match self {
            Self::Square => y,
            Self::Diamond => x.saturating_add(y),
        }
    }

    /// The sides of a column that face the eye.
    pub const fn fronts(self) -> &'static [Direction] {
        match self {
            Self::Square => &[(0, 1)],
            Self::Diamond => &[(0, 1), (1, 0)],
        }
    }

    /// From the middle of a tile toward the eye.
    pub const fn near(self) -> (f32, f32) {
        match self {
            Self::Square => (0.0, 0.2),
            Self::Diamond => (0.14, 0.14),
        }
    }

    /// The way on the ground of a way on the screen.
    pub const fn way(self, (x, y): Direction) -> Direction {
        match self {
            Self::Square => (x, y),
            Self::Diamond => (x.saturating_add(y).signum(), y.saturating_sub(x).signum()),
        }
    }
}
