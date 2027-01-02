//! How water finds its way over a country and digs its valleys. Each cell sends its water to the
//! lowest one beside it. Where a lot of it runs, it digs toward the slope that it needs to carry its
//! sand, and where the ground lies lower than that, it leaves the sand there.

use super::{
    noise::{Anchor, Grid, columns},
    water::{AROUND, patch},
};
use std::{cmp::Reverse, collections::BinaryHeap};

pub type Cell = (i16, i16);

/// Meters along a cell.
pub const SIZE: f32 = super::scene::REGION;
/// Steps of the ages in which the valleys form.
const AGES: u8 = 14;
/// How much of the height above its slope a river of one cubic meter in a second digs in a step.
const FORCE: f32 = 0.3;
/// No ground is steeper than this after a landslide.
const STEEP: f32 = 0.25;
/// From this much water on, in cubic meters in a second, a river cuts through all that stops it.
const CUTS: f32 = 2.0;

pub const fn beside(at: Cell, step: Cell) -> Cell {
    (at.0.saturating_add(step.0), at.1.saturating_add(step.1))
}

/// The eight cells around one, and how far they are.
pub fn around(at: Cell) -> impl Iterator<Item = (Cell, f32)> {
    AROUND.iter().map(move |step| {
        let far = if step.0 != 0 && step.1 != 0 {
            std::f32::consts::SQRT_2
        } else {
            1.0
        };
        (beside(at, *step), far)
    })
}

/// The climb of a meter that a river needs, for its water.
pub fn grade(flow: f32) -> f32 {
    (0.003_5 / flow.max(0.02).sqrt()).min(0.012)
}

/// Where the water of each cell goes.
#[derive(Clone)]
pub struct Way {
    /// The next cell, or the cell itself where the water leaves.
    pub out: Grid<Cell>,
    /// Place of each cell in the order below.
    rank: Grid<u32>,
    /// Every cell after the one that it runs into.
    pub order: Vec<Cell>,
    /// Height once every hollow is full.
    pub full: Grid<f32>,
}

/// Cells to look at, the lowest first.
type Front = BinaryHeap<Reverse<(u32, u32, Cell)>>;

/// Positive floats sort like their bits.
pub fn key(height: f32) -> u32 {
    (height + 9_000.0).to_bits()
}

impl Way {
    /// Leads the water of the open cells to the ends, where it leaves.
    pub fn find(top: &Grid<f32>, open: &Grid<bool>, ends: &Grid<bool>, luck: Anchor) -> Self {
        let mut way = Self {
            out: Grid::new((0, 0)),
            rank: Grid::new(u32::MAX),
            order: Vec::new(),
            full: top.clone(),
        };
        let mut seen = Grid::new(false);
        let mut front = Front::new();
        for at in columns() {
            way.out.put(at, at);
            if ends.of(at) {
                seen.put(at, true);
                if around(at).any(|(next, _)| open.of(next) && !ends.of(next)) {
                    front.push(Reverse((key(top.of(at)), key(top.of(at)), at)));
                }
            }
        }
        way.spread((top, open), &mut seen, &mut front);
        // Ground that no water leaves keeps it in its lowest place.
        let closed = Grid::from_fn(|x, y| open.of((x, y)) && !seen.of((x, y)));
        let mut known = Grid::new(false);
        for at in columns().filter(|at| closed.of(*at)) {
            let low = patch(&closed, &mut known, at)
                .into_iter()
                .min_by(|a, b| top.of(*a).total_cmp(&top.of(*b)).then(a.cmp(b)));
            if let Some(low) = low {
                seen.put(low, true);
                front.push(Reverse((key(top.of(low)), 0, low)));
            }
        }
        way.spread((top, open), &mut seen, &mut front);
        way.steepest(top, luck);
        way.uncross();
        way
    }

    fn spread(
        &mut self,
        (top, open): (&Grid<f32>, &Grid<bool>),
        seen: &mut Grid<bool>,
        front: &mut Front,
    ) {
        while let Some(Reverse((_, _, at))) = front.pop() {
            let rank = u32::try_from(self.order.len()).unwrap_or(u32::MAX);
            self.rank.put(at, rank);
            self.order.push(at);
            let own = self.full.of(at);
            for (next, _) in around(at) {
                if open.of(next) && !seen.of(next) {
                    seen.put(next, true);
                    let full = top.of(next).max(own);
                    self.full.put(next, full);
                    self.out.put(next, at);
                    // Across a filled hollow, the water keeps to the lowest ground.
                    front.push(Reverse((key(full), key(top.of(next)), next)));
                }
            }
        }
    }

    /// Where the ground is not flat, the water takes the steepest way down. A little luck hides the
    /// eight ways of the grid.
    fn steepest(&mut self, top: &Grid<f32>, luck: Anchor) {
        for at in &self.order {
            let (own, rank) = (self.full.of(*at), self.rank.of(*at));
            if self.out.of(*at) == *at || own > top.of(*at) {
                continue;
            }
            let mut best = 0.0;
            for ((next, far), purpose) in around(*at).zip(40_u8..) {
                let drop = own - self.full.of(next);
                if drop <= 0.0 || self.rank.get(next.0, next.1).is_none_or(|r| r >= rank) {
                    continue;
                }
                let far = if far > 1.0 {
                    1.0 / (1.0 + luck.chance(at.0, at.1, purpose)) + 1.0
                } else {
                    1.0
                };
                if drop / far > best {
                    best = drop / far;
                    self.out.put(*at, next);
                }
            }
        }
    }

    /// Two ways never cross at the corner of four cells: one of them joins the other.
    fn uncross(&mut self) {
        for (x, y) in columns() {
            let (a, b) = ((x, y), beside((x, y), (1, 0)));
            let (c, d) = (beside((x, y), (0, 1)), beside((x, y), (1, 1)));
            let link = |way: &Self, a: Cell, b: Cell| {
                if way.out.of(a) == b && a != b {
                    Some((a, b))
                } else if way.out.of(b) == a && a != b {
                    Some((b, a))
                } else {
                    None
                }
            };
            let (Some((from, to)), Some((other, end))) = (link(self, a, d), link(self, b, c))
            else {
                continue;
            };
            if self.rank.of(end) < self.rank.of(from) {
                self.out.put(from, end);
            } else {
                self.out.put(other, to);
            }
        }
    }

    /// The water that runs through each cell, for what each one gives.
    pub fn gather(&self, mut water: Grid<f32>) -> Grid<f32> {
        for at in self.order.iter().rev() {
            let to = self.out.of(*at);
            if to != *at {
                water.add(to, water.of(*at));
            }
        }
        water
    }
}

/// A country that its rivers shape.
#[derive(Clone)]
pub struct Country {
    pub ground: Grid<f32>,
    /// Land that belongs to it.
    pub open: Grid<bool>,
    /// Where its water leaves: the sea and the gates to the next countries.
    pub ends: Grid<bool>,
    /// What each cell gives to the rivers, with the water that comes in from other countries.
    pub supply: Grid<f32>,
    /// No river digs below this.
    pub floor: Grid<f32>,
    /// The ages do not change the ground there.
    pub still: Grid<bool>,
    /// Hollows that the ice of the last cold age dug stay open there.
    pub iced: Grid<bool>,
    pub luck: Anchor,
}

impl Country {
    /// The height that a river needs at a place, above the next one.
    fn goal(&self, at: Cell, next: Cell, flow: f32) -> f32 {
        let below = self.ground.of(next).max(0.0);
        grade(flow).mul_add(SIZE, below).max(self.floor.of(at))
    }

    /// Lets the rivers dig for some ages. Gives the way of the water after them.
    pub fn wear(&mut self) -> Way {
        for _ in 0..AGES {
            let way = self.way();
            let flow = way.gather(self.supply.clone());
            let mut load = Grid::new(0.0_f32);
            // From the sea up, each place wears down toward the next one.
            for at in way.order.iter().filter(|at| way.out.of(**at) != **at) {
                let (own, water) = (self.ground.of(*at), flow.of(*at));
                let goal = self.goal(*at, way.out.of(*at), water);
                if own > goal && !self.still.of(*at) {
                    let force = FORCE * water.sqrt();
                    let new = force.mul_add(goal, own) / (1.0 + force);
                    load.put(*at, (own - new).max(0.0));
                    self.ground.put(*at, new);
                }
            }
            // From the springs down, the sand fills what lies too low.
            for at in way.order.iter().rev() {
                let next = way.out.of(*at);
                if next == *at {
                    continue;
                }
                let carried = load.of(*at);
                let low = self.goal(*at, next, flow.of(*at)) - self.ground.of(*at);
                let laid = if self.still.of(*at) {
                    0.0
                } else {
                    low.clamp(0.0, carried * 0.5)
                };
                self.ground.add(*at, laid);
                load.add(next, carried - laid);
            }
        }
        self.slide();
        self.cut();
        self.way()
    }

    pub fn way(&self) -> Way {
        Way::find(&self.ground, &self.open, &self.ends, self.luck)
    }

    /// The sides of the valleys slide down where they are too steep.
    fn slide(&mut self) {
        for _ in 0..2 {
            let old = &self.ground;
            let new = Grid::from_fn(|x, y| {
                let own = old.of((x, y));
                if !self.open.of((x, y)) || self.ends.of((x, y)) {
                    return own;
                }
                let sides = around((x, y)).take(4);
                let low = sides
                    .filter_map(|((u, v), _)| old.get(u, v))
                    .fold(f32::MAX, |low, h| low.min(h.max(0.0)));
                let most = STEEP.mul_add(SIZE, low);
                if own > most { (own + most) * 0.5 } else { own }
            });
            self.ground = new;
        }
    }

    /// Rivers cut through what closes their valley, except where ice has dug lakes.
    fn cut(&mut self) {
        let way = self.way();
        let flow = way.gather(self.supply.clone());
        for at in way.order.iter().rev() {
            let next = way.out.of(*at);
            let holds = self.ends.of(next) || (self.iced.of(*at) && flow.of(*at) < CUTS * 20.0);
            if next != *at && flow.of(*at) >= CUTS && !holds {
                let low = self.ground.of(*at).min(self.ground.of(next));
                self.ground.put(next, low);
            }
        }
    }
}
