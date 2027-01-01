//! The ground of a whole planet at any place, however close it is seen. All maps draw the same
//! ground, so a closer one shows more of it and never moves a coast, a range, a lake or a river.
//!
//! Places are counted in tiles from the middle of the planet, and heights in meters.

use super::noise::{HIGH, LOW};
use super::{
    globe::Globe,
    noise::{Grid, chance, column, columns, disk, length, rough, smooth},
    scene::{TILE, WATER, meters},
    wander::{BELT, width},
    water::AROUND,
};

/// How far a coast may leave the line between a tile of land and one of sea.
const COAST: f32 = 0.5;
/// Width of a valley, in tiles.
const VALLEY: f32 = 0.11;
/// The largest delta goes this far into the sea, in tiles. Waves and currents take the rest.
const WIDEST: f32 = 2.2;
/// Layers of the finest relief, half as wide each time.
const LAYERS: u8 = 7;

/// What the ground is made from: the tiles of a planet.
pub struct Tiles<'a> {
    pub seed: u16,
    pub sea: &'a Grid<bool>,
    pub lake: &'a Grid<bool>,
    pub river: &'a Grid<bool>,
    pub outlet: &'a Grid<(i16, i16)>,
    pub flow: &'a Grid<f32>,
    /// Height of the ground once its hollows are full, in levels.
    pub surface: &'a Grid<f32>,
    /// Depth of the sea, in meters below zero.
    pub bed: &'a Grid<f32>,
    pub sharp: &'a Grid<f32>,
    /// What the rivers have laid down over the ages, in levels.
    pub silt: &'a Grid<f32>,
    /// Square kilometers of the delta that the river of each tile would build.
    pub delta: &'a Grid<f32>,
    /// The true relief, on the Earth.
    pub globe: Option<Globe>,
}

/// A place and the height of the water there.
pub type Point = (f32, f32, f32);

/// The ground at one place.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spot {
    /// Height of the dry ground or of the water of a lake, or of the bed of the sea.
    pub height: f32,
    pub sea: bool,
    pub lake: bool,
    /// Ground that a river has laid down, from 0 to 1. It is flat.
    pub flat: f32,
}

/// A part of a river, from one point to the next.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub from: Point,
    pub to: Point,
    /// Half the width of the plain that it wanders through, in tiles.
    floor: f32,
}

/// The closest river to a place.
#[derive(Clone, Copy, Debug)]
pub struct Valley {
    /// Distance to its middle, and half the width of its plain, in tiles.
    pub far: f32,
    pub floor: f32,
    /// Height of its water.
    pub level: f32,
}

/// The land that a river has built out into the sea.
struct Delta {
    middle: (f32, f32),
    /// Tiles from its middle to the sea.
    reach: f32,
    /// The way of each arm.
    arms: Vec<(f32, f32)>,
}

/// An arm of a delta: its water, and where it goes out to sea.
struct Arm {
    flow: f32,
    end: (f32, f32),
}

impl Delta {
    /// 1 in the middle of a delta, 0 on its coast, and less in the sea.
    fn at(&self, x: f32, y: f32) -> f32 {
        let (east, south) = (x - self.middle.0, y - self.middle.1);
        let far = length(east, south);
        if far > self.reach * 1.8 {
            return -1.0;
        }
        // The mud reaches the furthest in front of each arm.
        let lobe = self
            .arms
            .iter()
            .map(|arm| east.mul_add(arm.0, south * arm.1) / far.max(0.001))
            .map(|close| ((close - 0.94) / 0.06).clamp(0.0, 1.0))
            .fold(0.0, f32::max);
        1.0 - far / (self.reach * lobe.mul_add(0.24, 0.86))
    }
}

/// The way of a river through a tile.
pub struct Course {
    /// Place and height of the water.
    pub points: Vec<Point>,
    /// Cubic meters in a second.
    pub flow: f32,
    /// The same at its start, before the last rivers that met there have widened it.
    pub from: f32,
    /// Whether it leaves a larger river, as the arms of a delta do, and whether it ends in one.
    pub leaves: bool,
    pub joins: bool,
    /// Whether water comes in at its start that no other part brings.
    pub spring: bool,
}

impl Course {
    /// A river that goes on from another part of it, as large all along.
    pub const fn new(points: Vec<Point>, flow: f32) -> Self {
        Self {
            points,
            flow,
            from: flow,
            leaves: false,
            joins: false,
            spring: false,
        }
    }
}

pub struct Land {
    seed: u16,
    /// Above zero on land, and below in the sea.
    side: Grid<f32>,
    height: Grid<f32>,
    bed: Grid<f32>,
    /// How far the ground goes up and down, in meters.
    relief: Grid<f32>,
    lake: Grid<f32>,
    /// The water of the lakes.
    full: Grid<Option<f32>>,
    pub courses: Vec<Course>,
    /// The parts of rivers close to each tile.
    near: Vec<Vec<Reach>>,
    silt: Grid<f32>,
    /// How much of its force a river loses at each tile, from 0 to 1.
    slows: Grid<f32>,
    deltas: Vec<Delta>,
    /// The true relief, on the Earth.
    globe: Option<Globe>,
}

/// How much of its force each river loses at a tile: its slope and its water give the force.
fn slowing(tiles: &Tiles, level: &Grid<f32>, order: &[(f32, (i16, i16))]) -> Grid<f32> {
    let get = |grid: &Grid<f32>, at: (i16, i16)| grid.get(at.0, at.1).unwrap_or(0.0).max(0.0);
    let (mut comes, mut slows) = (Grid::new(0.0_f32), Grid::new(0.0_f32));
    // From the highest to the lowest.
    for (_, at) in order.iter().rev() {
        let Some(to) = tiles.outlet.get(at.0, at.1).filter(|to| to != at) else {
            continue;
        };
        let (east, south) = (
            f32::from(to.0) - f32::from(at.0),
            f32::from(to.1) - f32::from(at.1),
        );
        let fall = (get(level, *at) - get(level, to)).max(0.0) / length(east, south);
        let force = fall * get(tiles.flow, *at).sqrt();
        let before = get(&comes, *at);
        if before > force {
            slows.set(at.0, at.1, 1.0 - force / before);
        }
        comes.set(to.0, to.1, get(&comes, to).max(force));
    }
    slows
}

/// A smooth value between the middles of the tiles.
pub fn soft(grid: &Grid<f32>, x: f32, y: f32) -> f32 {
    let split = |v: f32| {
        let v = v.clamp(f32::from(LOW), f32::from(HIGH));
        let tile = column(v).unwrap_or(0);
        let rest = v - f32::from(tile);
        let side = |d: f32| (d + 0.5) * (d + 0.5) * 0.5;
        (tile, [side(-rest), rest.mul_add(-rest, 0.75), side(rest)])
    };
    let ((u, across), (v, down)) = (split(x), split(y));
    let inside = |v: i16| v.clamp(LOW, HIGH);
    let mut total = 0.0;
    for (dy, b) in (-1..=1).zip(down) {
        for (dx, a) in (-1..=1).zip(across) {
            let at = (inside(u.saturating_add(dx)), inside(v.saturating_add(dy)));
            total = grid.get(at.0, at.1).unwrap_or(0.0).mul_add(a * b, total);
        }
    }
    total
}

/// A place on the curve that starts toward its second point and comes to its third one from there.
fn bent((from, bend, to): (Point, Point, Point), share: f32) -> Point {
    let along = |a: f32, b: f32| (b - a).mul_add(share, a);
    let curve = |a: f32, b: f32, c: f32| along(along(a, b), along(b, c));
    (
        curve(from.0, bend.0, to.0),
        curve(from.1, bend.1, to.1),
        curve(from.2, bend.2, to.2),
    )
}

/// Goes from 0 to 1 without a corner.
fn ease(share: f32) -> f32 {
    let share = share.clamp(0.0, 1.0);
    share * share * share.mul_add(-2.0, 3.0)
}

/// Gives the tiles without a value the mean of those around them.
fn spread(grid: &Grid<Option<f32>>, other: f32) -> Grid<f32> {
    Grid::from_fn(|x, y| {
        grid.get(x, y).flatten().unwrap_or_else(|| {
            let mut sum = (0.0_f32, 0.0_f32);
            for (u, v, far) in disk(x, y, 2) {
                if let Some(value) = grid.get(u, v).flatten() {
                    let share = 1.0 / (far * far);
                    sum = (value.mul_add(share, sum.0), sum.1 + share);
                }
            }
            if sum.1 > 0.0 { sum.0 / sum.1 } else { other }
        })
    })
}

/// 1 where something is, and more where it stands alone, so that small ones do not vanish.
fn presence(grid: &Grid<bool>, none: f32) -> Grid<f32> {
    let is = |x: i16, y: i16| grid.get(x, y) == Some(true);
    Grid::from_fn(|x, y| {
        if !is(x, y) {
            return none;
        }
        let around = AROUND
            .iter()
            .filter(|(dx, dy)| is(x.saturating_add(*dx), y.saturating_add(*dy)));
        match around.count() {
            0 => 1.7,
            1 => 1.45,
            2 => 1.2,
            _ => 1.0,
        }
    })
}

impl Land {
    pub fn of(mut tiles: Tiles) -> Self {
        let globe = tiles.globe.take();
        let get = |grid: &Grid<f32>, x, y| grid.get(x, y).unwrap_or(0.0);
        let sea = |x, y| tiles.sea.get(x, y) == Some(true);
        let lake = |x, y| tiles.lake.get(x, y) == Some(true);
        let dry = Grid::from_fn(|x, y| !sea(x, y));
        let height = spread(
            &Grid::from_fn(|x, y| (!sea(x, y)).then(|| meters(get(tiles.surface, x, y)).max(4.0))),
            4.0,
        );
        let relief = Grid::from_fn(|x, y| {
            let high = get(&height, x, y);
            // Young ranges are the roughest. Old and low ground only has hills.
            let most = get(tiles.sharp, x, y).mul_add(1_300.0, high.mul_add(0.16, 25.0));
            most.min(high * 0.85)
        });
        let mut land = Self {
            seed: tiles.seed,
            side: presence(&dry, -1.0),
            bed: spread(
                &Grid::from_fn(|x, y| sea(x, y).then(|| get(tiles.bed, x, y).min(-40.0))),
                -40.0,
            ),
            lake: presence(tiles.lake, 0.0),
            full: Grid::from_fn(|x, y| lake(x, y).then(|| get(&height, x, y))),
            height,
            relief,
            courses: Vec::new(),
            near: Vec::new(),
            silt: tiles.silt.clone(),
            slows: Grid::new(0.0),
            deltas: Vec::new(),
            globe,
        };
        land.dig(&tiles);
        land
    }

    /// The height of the rivers. The tiles are given from the lowest to the highest.
    fn levels(&self, tiles: &Tiles, order: &[(f32, (i16, i16))]) -> Grid<f32> {
        let is = |grid: &Grid<bool>, at: (i16, i16)| grid.get(at.0, at.1) == Some(true);
        // Rivers run at the bottom of the relief, and always down.
        let mut level = Grid::from_fn(|x, y| {
            if is(tiles.sea, (x, y)) {
                return 0.0;
            }
            let own = self.height.get(x, y).unwrap_or(0.0);
            if is(tiles.lake, (x, y)) {
                return own;
            }
            self.relief.get(x, y).unwrap_or(0.0).mul_add(-0.55, own)
        });
        // Several tiles of a filled hollow have the same height, and each needs the next one.
        for _ in 0..12 {
            for (_, (x, y)) in order {
                if let Some((u, v)) = tiles.outlet.get(*x, *y).filter(|o| o != &(*x, *y)) {
                    let below = level.get(u, v).unwrap_or(0.0);
                    if !is(tiles.lake, (*x, *y)) && level.get(*x, *y).is_some_and(|l| l < below) {
                        level.set(*x, *y, below);
                    }
                }
            }
        }
        level
    }

    /// Lays the rivers from one tile to the next.
    fn dig(&mut self, tiles: &Tiles) {
        let is = |grid: &Grid<bool>, at: (i16, i16)| grid.get(at.0, at.1) == Some(true);
        let still = |at| is(tiles.sea, at) || is(tiles.lake, at);
        let mut order: Vec<_> = columns()
            .filter(|at| is(tiles.river, *at) && !is(tiles.sea, *at))
            .map(|at| (tiles.surface.get(at.0, at.1).unwrap_or(0.0), at))
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let level = self.levels(tiles, &order);
        self.slows = slowing(tiles, &level, &order);
        let middle = |at: (i16, i16)| {
            let aside = |purpose| (chance(at.0, at.1, purpose, tiles.seed) - 0.5) * 0.5;
            (
                f32::from(at.0) + aside(82),
                f32::from(at.1) + aside(83),
                level.get(at.0, at.1).unwrap_or(0.0),
            )
        };
        let ground = TILE * TILE * WATER;
        let mut mouths = Vec::new();
        for (_, from) in order {
            let Some(to) = tiles.outlet.get(from.0, from.1).filter(|o| *o != from) else {
                continue;
            };
            // A lake needs no river in it, and the one that leaves it starts in its middle.
            let spring = is(tiles.lake, from);
            if spring && still(to) {
                continue;
            }
            let water = |at: (i16, i16)| tiles.flow.get(at.0, at.1).unwrap_or(0.0);
            let above: Vec<_> = AROUND
                .iter()
                .map(|(dx, dy)| (from.0.saturating_add(*dx), from.1.saturating_add(*dy)))
                .filter(|at| is(tiles.river, *at) && !is(tiles.sea, *at) && !spring)
                .filter(|at| tiles.outlet.get(at.0, at.1) == Some(from))
                .collect();
            let own = water(from) * ground;
            let (here, next) = (middle(from), middle(to));
            let main = above
                .iter()
                .copied()
                .max_by(|a, b| water(*a).total_cmp(&water(*b)).then(a.cmp(b)));
            let half =
                |a: Point, b: Point| ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, (a.2 + b.2) * 0.5);
            let start = |at| {
                let start = half(middle(at), here);
                (start.0, start.1, start.2.max(here.2))
            };
            let next = (next.0, next.1, next.2.min(here.2));
            // It goes on to the middle of a lake or of the sea.
            let end = if still(to) { next } else { half(here, next) };
            let first = main.map_or(here, start);
            // A river that rises there starts small.
            let least = if spring { own } else { own * 0.03 };
            let larger = main.map_or(least, |at| water(at) * ground).min(own);
            let mouth = is(tiles.sea, to);
            if above.len() < 2 {
                let points = self.bend((first, here, end), (0.0, 1.0));
                self.courses.push(Course {
                    from: larger,
                    spring,
                    ..Course::new(points, own)
                });
            } else {
                // The smaller rivers join the largest one in the middle of the tile.
                let joint = bent((first, here, end), 0.5);
                for at in &above {
                    let flow = (water(*at) * ground).min(own);
                    let (ends, span) = if Some(*at) == main {
                        ((first, here, end), (0.0, 0.5))
                    } else {
                        let start = start(*at);
                        let level = start.2.min(here.2).max(joint.2);
                        ((start, (here.0, here.1, level), joint), (0.0, 1.0))
                    };
                    self.courses.push(Course {
                        joins: Some(*at) != main,
                        ..Course::new(self.bend(ends, span), flow)
                    });
                }
                let points = self.bend((first, here, end), (0.5, 1.0));
                self.courses.push(Course {
                    from: larger,
                    ..Course::new(points, own)
                });
            }
            let size = tiles.delta.get(from.0, from.1).unwrap_or(0.0);
            if mouth && self.globe.is_none() {
                let count = self.courses.len();
                self.build(size);
                // The arms of a delta come after the river that they leave.
                let arms = self.courses.len() > count;
                let first = count.saturating_sub(usize::from(!arms));
                mouths.extend(first..self.courses.len());
            }
        }
        // The land of a delta may have covered the mouth of another river.
        for number in mouths {
            self.reopen(number);
        }
        self.sort();
    }

    /// A part of the curve of a river through a tile.
    fn bend(&self, ends: (Point, Point, Point), span: (f32, f32)) -> Vec<Point> {
        (0..=24_u8)
            .map(|step| {
                let share = (span.1 - span.0).mul_add(f32::from(step) / 24.0, span.0);
                let (x, y, level) = bent(ends, share);
                let (x, y) = self.wind(x, y);
                (x, y, level)
            })
            .collect()
    }

    /// Leads a river on to the closest sea, if it should end there and does not.
    fn reopen(&mut self, number: usize) {
        let Some(course) = self.courses.get(number) else {
            return;
        };
        let (Some(end), Some(before)) = (course.points.last(), course.points.iter().rev().nth(1))
        else {
            return;
        };
        let (end, before) = (*end, *before);
        let meets = |other: &Course| {
            let first = other.points.first();
            first.is_some_and(|p| length(p.0 - end.0, p.1 - end.1) < 1.0e-4)
        };
        if self.at(end.0, end.1, 0.01).sea || self.courses.iter().any(meets) {
            return;
        }
        let around = (0..=16_u8).flat_map(|v| (0..=16_u8).map(move |u| (u, v)));
        let side = |v: u8| f32::from(v).mul_add(0.125, -1.0);
        let ways = around.filter_map(|(u, v)| {
            let far = length(side(u), side(v));
            (far > 0.1).then(|| (side(u) / far, side(v) / far))
        });
        let found = (1..=30_u8).find_map(|step| {
            let far = f32::from(step) * 0.1;
            ways.clone()
                .find(|way| {
                    // Not a pond behind the coast.
                    [far, far + 0.06, far + 0.12].iter().all(|far| {
                        let (x, y) = (way.0.mul_add(*far, end.0), way.1.mul_add(*far, end.1));
                        self.at(x, y, 0.01).sea
                    })
                })
                .map(|way| {
                    let far = far + 0.06;
                    (way.0.mul_add(far, end.0), way.1.mul_add(far, end.1))
                })
        });
        let Some((x, y)) = found else {
            return;
        };
        let ahead = length(x - end.0, y - end.1) * 0.4;
        let pace = length(end.0 - before.0, end.1 - before.1).max(1.0e-6);
        let bend = (
            ((end.0 - before.0) / pace).mul_add(ahead, end.0),
            ((end.1 - before.1) / pace).mul_add(ahead, end.1),
            end.2,
        );
        let to = (x, y, 0.0);
        if let Some(course) = self.courses.get_mut(number) {
            let more = (1..=16_u8).map(|step| bent((end, bend, to), f32::from(step) / 16.0));
            course.points.extend(more);
            // It may meet the river of that delta on its way.
            course.joins = true;
        }
    }

    /// The land that the last of the courses has built at its mouth, and its arms through it.
    fn build(&mut self, size: f32) {
        // Square kilometers to tiles, for half a disk.
        let wide = TILE / 1_000.0;
        let reach = (size / (wide * wide) * 0.637).sqrt().min(WIDEST);
        let sea = |point: &Point| self.at(point.0, point.1, 0.01).sea;
        let Some(course) = self.courses.last().filter(|_| reach > 0.12) else {
            return;
        };
        let Some(mouth) = course.points.iter().position(sea) else {
            return;
        };
        let Some((x, y, _)) = course.points.get(mouth).copied() else {
            return;
        };
        // The river splits before it gets there.
        let apex = course
            .points
            .iter()
            .take(mouth)
            .rposition(|point| length(point.0 - x, point.1 - y) > reach * 0.4)
            .unwrap_or(0)
            .max(1);
        let Some(top) = course.points.get(apex).copied() else {
            return;
        };
        let flow = course.flow;
        // It goes out between the way of the river and the deepest water.
        let land = |dx: f32, dy: f32| soft(&self.side, x + dx, y + dy);
        let (east, south) = (
            land(-0.6, 0.0) - land(0.6, 0.0),
            land(0.0, -0.6) - land(0.0, 0.6),
        );
        let unit = |(x, y): (f32, f32)| {
            let far = length(x, y).max(0.001);
            (x / far, y / far)
        };
        let out = unit((east, south));
        let before = course.points.get(apex.saturating_sub(1)).copied();
        let before = before.unwrap_or(top);
        let along = unit((top.0 - before.0, top.1 - before.1));
        let out = unit((along.0.mul_add(0.5, out.0), along.1.mul_add(0.5, out.1)));
        let (key, row) = (column(x).unwrap_or(0), column(y).unwrap_or(0));
        let luck = |arm: u8, purpose: u8| chance(key, row, purpose.wrapping_add(arm), self.seed);
        let count = column(reach * 3.0).unwrap_or(0).clamp(0, 5);
        let count = u8::try_from(count).unwrap_or(0).saturating_add(2);
        let arms: Vec<_> = (0..count)
            .map(|arm| {
                // From one side to the other, as a share of the whole fan.
                let place = (f32::from(arm) + luck(arm, 90).mul_add(0.5, 0.25)) / f32::from(count);
                let aside = place.mul_add(2.0, -1.0) * 1.5;
                unit(((-out.1).mul_add(aside, out.0), out.0.mul_add(aside, out.1)))
            })
            // Each one has to come to the sea.
            .filter(|arm| {
                let far = reach * 1.2;
                let end = (arm.0.mul_add(far, x), arm.1.mul_add(far, y), 0.0);
                sea(&end)
            })
            .collect();
        if arms.is_empty() {
            return;
        }
        let shares: Vec<_> = (0_u8..)
            .take(arms.len())
            .map(|arm| luck(arm, 100).mul_add(luck(arm, 100), 0.12))
            .collect();
        let whole: f32 = shares.iter().sum();
        let list: Vec<_> = arms
            .iter()
            .zip(shares)
            .map(|(arm, share)| Arm {
                flow: flow * share / whole,
                end: (arm.0.mul_add(reach * 1.2, x), arm.1.mul_add(reach * 1.2, y)),
            })
            .collect();
        if let Some(course) = self.courses.last_mut() {
            course.points.truncate(apex.saturating_add(1));
        }
        self.part((&list, flow, false), (top, along), reach, 0);
        self.deltas.push(Delta {
            middle: (x, y),
            reach,
            arms,
        });
    }

    /// The arms of a delta part one after the other. This lays those that are still together at a
    /// place, and then each of their two halves.
    fn part(
        &mut self,
        (arms, from, leaves): (&[Arm], f32, bool),
        (top, along): (Point, (f32, f32)),
        reach: f32,
        depth: u8,
    ) {
        let flow: f32 = arms.iter().map(|arm| arm.flow).sum();
        let count = u8::try_from(arms.len()).unwrap_or(u8::MAX);
        let (Some(first), true) = (arms.first(), depth < 8) else {
            return;
        };
        let key = |v: f32| column(v * 64.0).unwrap_or(0);
        let luck = |purpose: u8| {
            let (x, y) = (key(top.0), key(top.1));
            chance(x, y, purpose.wrapping_add(count), self.seed)
        };
        let single = arms.len() == 1;
        // They go on together toward the middle of their ends, and then part.
        let mean = |get: fn(&Arm) -> f32| {
            let sum: f32 = arms.iter().map(|arm| get(arm) * arm.flow).sum();
            sum / flow.max(0.001)
        };
        let (x, y) = (mean(|arm| arm.end.0), mean(|arm| arm.end.1));
        let left = length(x - top.0, y - top.1).max(0.001);
        let far = if single {
            1.0
        } else {
            luck(130).mul_add(0.25, 0.16)
        };
        let end = if single {
            (first.end.0, first.end.1, 0.0)
        } else {
            let (x, y) = (x - top.0, y - top.1);
            (
                x.mul_add(far, top.0),
                y.mul_add(far, top.1),
                top.2 * (1.0 - far),
            )
        };
        // The arm that leaves turns away at once.
        let keeps = if leaves { 0.35 } else { 1.0 };
        let way = ((x - top.0) / left, (y - top.1) / left);
        let hand = left * far * 0.35;
        let bend = (
            along.0.mul_add(keeps, way.0).mul_add(hand, top.0),
            along.1.mul_add(keeps, way.1).mul_add(hand, top.1),
            (top.2 + end.2) * 0.5,
        );
        let wide = (left * far).min(reach * 0.5);
        let points: Vec<_> = (0..=24_u8)
            .map(|step| {
                let share = f32::from(step) / 24.0;
                let point = bent((top, bend, end), share);
                let aside = share * (1.0 - share) * wide * 1.1;
                let wind =
                    |purpose: u8| smooth(point.0, point.1, wide * 0.6, purpose, self.seed) * aside;
                (point.0 + wind(110), point.1 + wind(120), point.2)
            })
            .collect();
        let turned = (end.0 - bend.0, end.1 - bend.1);
        let size = length(turned.0, turned.1).max(0.001);
        let next = (end, (turned.0 / size, turned.1 / size));
        self.courses.push(Course {
            from: if leaves { flow } else { from },
            leaves,
            ..Course::new(points, flow)
        });
        if single {
            return;
        }
        // Most often a single arm leaves, on one side or the other.
        let at = match arms.len() {
            2 => 1,
            long if luck(140) < 0.4 => long.saturating_sub(1),
            _ if luck(150) < 0.6 => 1,
            _ => 2,
        };
        let (some, others) = arms.split_at(at);
        let water = |arms: &[Arm]| arms.iter().map(|arm| arm.flow).sum::<f32>();
        let less = water(some) < water(others);
        let depth = depth.saturating_add(1);
        self.part((some, flow, less), next, reach, depth);
        self.part((others, flow, !less), next, reach, depth);
    }

    /// How much a place belongs to a delta: 1 in its middle, 0 on its coast, and less in the sea.
    pub fn delta(&self, x: f32, y: f32) -> f32 {
        let all = self.deltas.iter().map(|delta| delta.at(x, y));
        all.fold(-1.0, f32::max)
    }

    /// Rivers wind around the straight way.
    fn wind(&self, x: f32, y: f32) -> (f32, f32) {
        let aside = |purpose: u8| {
            let fine = smooth(x, y, 0.13, purpose.wrapping_add(2), self.seed) * 0.05;
            let own = smooth(x, y, 0.4, purpose, self.seed).mul_add(0.16, fine);
            smooth(x, y, 1.1, purpose, self.seed).mul_add(0.36, own)
        };
        (x + aside(56), y + aside(57))
    }

    /// Notes which rivers pass close to each tile.
    fn sort(&mut self) {
        self.near = columns().map(|_| Vec::new()).collect();
        for course in &self.courses {
            let belt = width(course.flow) * BELT / TILE;
            for (from, to) in course.points.iter().zip(course.points.iter().skip(1)) {
                let (Some(x), Some(y)) = (column(from.0), column(from.1)) else {
                    continue;
                };
                // Mountains hold their rivers. Where the ages have laid down a lot, they are free.
                let high = soft(&self.relief, from.0, from.1);
                let silt = soft(&self.silt, from.0, from.1).min(1.0);
                let floor = belt * (1.0 + silt) / (high / 250.0 + 0.8);
                let floor = floor.min(VALLEY * 2.0);
                for (u, v, _) in disk(x, y, 1) {
                    let gap = |tile: i16, place: f32| (f32::from(tile) - place).abs() - 0.5;
                    if gap(u, from.0).max(gap(v, from.1)) < VALLEY.mul_add(2.3, floor) {
                        if let Some(list) = slot(u, v).and_then(|i| self.near.get_mut(i)) {
                            list.push(Reach {
                                from: *from,
                                to: *to,
                                floor,
                            });
                        }
                    }
                }
            }
        }
    }

    /// The closest river, if there is one.
    pub fn river(&self, x: f32, y: f32) -> Option<Valley> {
        let list = self.near.get(slot(column(x)?, column(y)?)?)?;
        list.iter()
            .map(|Reach { from, to, floor }| {
                let (dx, dy) = (to.0 - from.0, to.1 - from.1);
                let along = (x - from.0).mul_add(dx, (y - from.1) * dy);
                let share = (along / dx.mul_add(dx, dy * dy).max(1.0e-9)).clamp(0.0, 1.0);
                Valley {
                    far: length(dx.mul_add(share, from.0) - x, dy.mul_add(share, from.1) - y),
                    floor: *floor,
                    level: (to.2 - from.2).mul_add(share, from.2),
                }
            })
            .min_by(|a, b| (a.far - a.floor).total_cmp(&(b.far - b.floor)))
    }

    /// How freely a river wanders at a place, from 0 to 1.
    pub fn free(&self, x: f32, y: f32) -> f32 {
        let high = soft(&self.relief, x, y) / 220.0;
        // The water hardly runs through a delta.
        let slow = if self.delta(x, y) > 0.0 { 0.6 } else { 1.0 };
        slow / high.mul_add(high, 1.0)
    }

    /// How much sand and mud a river leaves at a place, from 0 to 1. It is what the ages of erosion
    /// laid down there, and more where the river comes to flatter ground.
    pub fn laid(&self, x: f32, y: f32) -> f32 {
        let old = soft(&self.silt, x, y).clamp(0.0, 1.0);
        soft(&self.slows, x, y).mul_add(0.7, old * 0.5).min(1.0)
    }

    /// The ground at a place. `finest` is the width of the smallest shape that is still visible.
    pub fn at(&self, x: f32, y: f32, finest: f32) -> Spot {
        let layers = (1..LAYERS)
            .take_while(|n| 0.5_f32.powi(i32::from(*n)) > finest)
            .last()
            .unwrap_or(1)
            .saturating_add(1);
        if let Some(globe) = &self.globe {
            return self.known(globe, (x, y), finest, layers);
        }
        let relief = soft(&self.relief, x, y);
        let height = soft(&self.height, x, y);
        let side = soft(&self.side, x, y);
        // Coasts are the most broken where mountains meet the sea.
        let broken = (relief / 700.0).min(1.0).mul_add(0.25, COAST);
        let side = if side.abs() < 1.0 {
            rough(x, y, 0.9, layers, 70, self.seed).mul_add(broken, side)
        } else {
            side
        };
        let delta = self.delta(x, y);
        let side = if delta > -0.9 {
            // Mud makes a smoother coast than rock.
            let edge = rough(x, y, 0.3, layers, 72, self.seed).mul_add(0.16, delta);
            side.max(edge * 2.0)
        } else {
            side
        };
        if side < 0.0 {
            let deep = soft(&self.bed, x, y);
            let calm = rough(x, y, 1.7, layers.min(4), 71, self.seed).mul_add(0.25, 1.0);
            return Spot {
                height: (ease(side / -0.9) * calm)
                    .mul_add(deep, side * 25.0)
                    .min(-0.5),
                sea: true,
                lake: false,
                flat: 0.0,
            };
        }
        if let Some(water) = self.pool(x, y, layers) {
            return Spot {
                height: water,
                sea: false,
                lake: true,
                flat: 0.0,
            };
        }
        let shape = self.shape(x, y, relief, layers);
        let mut height = relief.mul_add(shape, height);
        // The land comes down to the sea.
        height *= ease(side / 0.45).mul_add(0.97, 0.03);
        height = height.max(side.mul_add(12.0, 1.0));
        let pool = soft(&self.lake, x, y);
        if let Some(level) = self.shoreline(x, y).filter(|_| pool > 0.1) {
            // The ground climbs away from a lake, except where its river leaves.
            height = height.max((pool - 0.5).mul_add(300.0, level).min(level));
        }
        let mut flat = 0.0;
        if delta > 0.0 {
            // Hardly above the sea.
            flat = ease(delta / 0.25);
            height = (delta.mul_add(6.0, 1.0) - height).mul_add(flat, height);
        }
        if let Some(Valley { far, floor, level }) = self.river(x, y) {
            // Valleys are narrow in the mountains, and wide in the plains. The river has filled the
            // bottom of its own with mud, and made it flat.
            let wide = VALLEY / (relief / 900.0 + 0.45);
            let beyond = far - floor;
            let bank = (far / floor.max(0.001)).min(1.0).mul_add(1.5, level);
            height = (height - bank).mul_add(ease(beyond / wide), bank);
            flat = ease(beyond / wide).mul_add(-4.0, 1.0).max(flat);
        }
        Spot {
            height: height.max(0.6),
            sea: false,
            lake: false,
            flat,
        }
    }

    /// The ground of the Earth, with shapes of our own where its points are too far from each other.
    fn known(&self, globe: &Globe, (x, y): (f32, f32), finest: f32, layers: u8) -> Spot {
        let known = globe.at(x, y, finest);
        let fine = layers.saturating_sub(6);
        let more = if fine == 0 {
            0.0
        } else {
            rough(x, y, 0.12, fine, 60, self.seed)
        };
        let lake = more.mul_add(0.2, known.lake) > 0.5;
        if known.sea && !lake {
            // Only the first 200 meters of the sea are known that well.
            let deep = soft(&self.bed, x, y).min(known.height);
            let share = ease((known.height + 120.0) / -90.0);
            return Spot {
                height: (deep - known.height).mul_add(share, known.height).min(-0.5),
                sea: true,
                lake,
                flat: 0.0,
            };
        }
        let height = if lake {
            known.height
        } else {
            (known.relief * 0.3)
                .min(known.height * 0.5)
                .mul_add(more, known.height)
        };
        Spot {
            height: height.max(0.6),
            sea: false,
            lake,
            flat: 0.0,
        }
    }

    /// Whether the rivers must be found from the relief, because it is known better than they are.
    pub const fn surveyed(&self) -> bool {
        self.globe.is_some()
    }

    /// Share of a tile of the Earth that its lakes cover.
    pub fn flooded(globe: &Globe, x: i16, y: i16) -> f32 {
        let parts = [-0.375_f32, -0.125, 0.125, 0.375];
        let sum: f32 = parts
            .iter()
            .flat_map(|dy| parts.map(move |dx| (f32::from(x) + dx, f32::from(y) + dy)))
            .map(|(x, y)| globe.at(x, y, 1.0).lake)
            .sum();
        sum / 16.0
    }

    /// The relief, around 0 and mostly between -1 and 1. Its ridges are the lines where a noise
    /// changes its side.
    fn shape(&self, x: f32, y: f32, relief: f32, layers: u8) -> f32 {
        let soft = rough(x, y, 1.0, layers, 60, self.seed);
        let sharp = ((relief - 120.0) / 500.0).clamp(0.0, 1.0);
        if sharp <= 0.0 {
            return soft;
        }
        let bend = rough(x, y, 0.8, 3, 63, self.seed) * 0.25;
        let ridges = rough(x + bend, y - bend, 0.85, layers.min(5), 48, self.seed)
            .abs()
            .mul_add(-2.6, soft.mul_add(0.5, 0.72));
        (ridges - soft).mul_add(sharp, soft)
    }

    /// The height of the lake at a place, if there is one.
    fn pool(&self, x: f32, y: f32, layers: u8) -> Option<f32> {
        let share = soft(&self.lake, x, y);
        if share <= 0.2 {
            return None;
        }
        let edge = rough(x, y, 0.8, layers, 58, self.seed) * 0.3;
        if share + edge <= 0.5 {
            return None;
        }
        self.shoreline(x, y)
    }

    /// The water of the closest lake.
    fn shoreline(&self, x: f32, y: f32) -> Option<f32> {
        let (u, v) = (column(x)?, column(y)?);
        disk(u, v, 1)
            .filter_map(|(u, v, _)| {
                let far = length(f32::from(u) - x, f32::from(v) - y);
                Some((far, self.full.get(u, v).flatten()?))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, level)| level)
    }

    /// Climates and biomes never change along a straight line. This is where a place takes its own.
    pub fn stray(&self, x: f32, y: f32) -> (f32, f32) {
        let aside = |purpose| rough(x, y, 0.55, 4, purpose, self.seed) * 0.27;
        (x + aside(65), y + aside(66))
    }
}

/// The place of a tile in a list of all tiles.
fn slot(x: i16, y: i16) -> Option<usize> {
    usize::from(y.abs_diff(LOW))
        .checked_mul(512)?
        .checked_add(usize::from(x.abs_diff(LOW)))
}
