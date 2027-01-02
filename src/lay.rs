//! How the square tiles lie on the screen. The ground itself never changes: seen from the south its
//! tiles are squares, and seen from a corner they are diamonds, twice as wide as high.

use crate::world::{Cell, Direction};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lay {
    #[default]
    Square,
    Diamond,
}

impl Lay {
    pub const fn other(self) -> Self {
        match self {
            Self::Square => Self::Diamond,
            Self::Diamond => Self::Square,
        }
    }

    /// Height of one level on the screen. Like all that follows, it is in widths of a square tile. A
    /// diamond covers as much of the screen as a square does.
    pub const fn lift(self) -> f32 {
        match self {
            Self::Square => 0.5,
            Self::Diamond => 0.7,
        }
    }

    /// How much wider round things look from a corner.
    pub const fn girth(self) -> f32 {
        match self {
            Self::Square => 1.0,
            Self::Diamond => 1.3,
        }
    }

    /// Where a way along the ground goes on the screen.
    pub fn flat(self, (x, y): (f32, f32)) -> (f32, f32) {
        match self {
            Self::Square => (x, y),
            Self::Diamond => (x - y, (x + y) * 0.5),
        }
    }

    /// Where a place is seen: to the right, and down.
    pub fn at(self, x: f32, y: f32, height: f32) -> (f32, f32) {
        let (u, v) = self.flat((x, y));
        (u, height.mul_add(-self.lift(), v))
    }

    pub fn cell(self, Cell(x, y, z): Cell) -> (f32, f32) {
        self.at(f32::from(x), f32::from(y), f32::from(z))
    }

    /// The column and the row that are seen at a place, on ground of some height.
    pub fn back(self, (u, v): (f32, f32), height: f32) -> (f32, f32) {
        let v = height.mul_add(self.lift(), v);
        match self {
            Self::Square => (u, v),
            Self::Diamond => (u.mul_add(0.5, v), u.mul_add(-0.5, v)),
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
            Self::Diamond => (0.2, 0.2),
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
