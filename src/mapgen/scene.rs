//! A square piece of the planet, seen closer and closer: a region of 330 km, then a district of
//! 20 km, then the area of 1 km where the player lives. Each one takes its large forms and its
//! rivers from the one before, and adds what was too small to show there. Heights are in meters.

use super::{
    climate::{FLOES, Site, frozen},
    koppen::Year,
    land::soft,
    noise::{Grid, chance, column, columns, disk, hash, length, rough, smooth},
    planet::{Planet, RUN},
    soil::hollow,
    survey::Frame,
    water::{self, AROUND},
};
use crate::{
    region::{Region, Salt},
    world::{HIGH, LOW, Province},
};

/// Meters along the side of a tile of the planet, and of a cell of each closer view.
pub const TILE: f32 = 81_920.0;
pub const REGION: f32 = 640.0;
pub const DISTRICT: f32 = 40.0;
pub const AREA: f32 = 2.0;
/// Cells of a view for each cell of the one before.
const ZOOMS: [i16; 3] = [128, 16, 20];
/// How far from the middle of a view the next one may lie.
pub const INNER: i16 = 200;
/// Meters in a level of the planet.
pub const LEVEL: f32 = 490.0;
/// Height of the lowest plains of the planet, in levels, and in meters once they are drained.
const SHORE: f32 = -0.64;
const PLAIN: f32 = 60.0;
/// Cubic meters of water in a second for the rain that a square meter leaves to the rivers.
pub const WATER: f32 = 5.2e-9;
/// Water in a second that makes a stream, in each view.
const SPRINGS: [f32; 3] = [12.0, 0.25, 0.012];
/// How far a river shapes its valley, in cells.
const VALLEYS: [i16; 3] = [5, 9, 22];
/// The most that a view adds to the ground, and the height from which summits get rare, in meters.
const RELIEF: f32 = 5_000.0;
const SUMMITS: f32 = 6_000.0;
/// How far still water climbs away from its outlet for each meter, so that rivers know their way.
const TILT: f32 = 0.000_03;
/// Depth of the hollows that hold a lake, in meters.
const LAKES: [f32; 3] = [25.0, 6.0, 2.5];
/// How steep the ground stays once a stream has cut into it, in each view.
const SLIDES: [f32; 3] = [0.15, 0.3, 9.0];
/// Height that the rivers have worn down beside them, for the root of their water.
const BED: f32 = 0.35;

/// Where a view lies: the tile of the planet, then the cell of each view on the way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub tile: (i16, i16),
    pub region: (i16, i16),
    pub district: (i16, i16),
    /// Where the cells of the region lie on the planet.
    pub frame: Frame,
}

pub struct Scene {
    /// 0 for a region, 1 for a district and 2 for an area.
    pub depth: usize,
    pub place: Place,
    /// Meters along a cell.
    pub size: f32,
    /// Height of the ground, or of the water where there is some. Under the sea it is its bed.
    pub ground: Grid<f32>,
    pub sea: Grid<bool>,
    pub lake: Grid<bool>,
    /// The middle of every river.
    pub river: Grid<bool>,
    /// Every cell under a river, as wide as it really is.
    pub wet: Grid<bool>,
    /// How the water of each of these cells runs.
    pub stream: Grid<Option<Stream>>,
    /// The salt of the water, where there is some.
    pub brine: Grid<Salt>,
    /// Cubic meters in a second.
    pub flow: Grid<f32>,
    pub outlet: Grid<(i16, i16)>,
    /// How far the ground climbs for each meter, from 0 to about 1.
    pub steep: Grid<f32>,
    pub province: Grid<Province>,
    /// Distance to the closest fresh water and to the sea, in cells, and the height of that water.
    pub shore: Grid<Shore>,
    pub coast: Grid<Shore>,
    /// Distance to water that cannot be drunk, on land and in the sea.
    pub salted: Grid<Shore>,
}

/// Water that runs.
#[derive(Clone, Copy, Debug)]
pub struct Stream {
    /// Cubic meters in a second for the whole river.
    pub flow: f32,
    /// 1 in the middle of the river, and 0 along its banks.
    pub middle: f32,
    /// Where it goes, east and south.
    pub way: (f32, f32),
}

/// The closest water of a kind.
#[derive(Clone, Copy)]
pub struct Shore {
    /// Distance in cells, or a very large number.
    pub far: f32,
    pub height: f32,
}

/// What the finer view is drawn from.
struct Parent<'a> {
    ground: &'a Grid<f32>,
    sea: &'a Grid<bool>,
    lake: &'a Grid<bool>,
    river: &'a Grid<bool>,
    flow: &'a Grid<f32>,
    outlet: &'a Grid<(i16, i16)>,
    steep: &'a Grid<f32>,
    province: &'a Grid<Province>,
    /// The cell in the middle of the finer view, and how many of its cells one of these holds.
    spot: (i16, i16),
    zoom: i16,
}

impl Parent<'_> {
    fn at(&self, x: i16, y: i16) -> (i16, i16) {
        let along = |spot: i16, v: i16| spot.saturating_mul(self.zoom).saturating_add(v);
        (along(self.spot.0, x), along(self.spot.1, y))
    }

    /// A smooth value at a cell of the finer view.
    fn read(&self, grid: &Grid<f32>, x: i16, y: i16) -> f32 {
        let (x, y) = self.at(x, y);
        grid.near(x, y, self.zoom)
    }

    /// The cell that holds a cell of the finer view.
    fn cell(&self, x: i16, y: i16) -> (i16, i16) {
        let (x, y) = self.at(x, y);
        let half = self.zoom.div_euclid(2);
        let cell = |v: i16| v.saturating_add(half).div_euclid(self.zoom);
        (cell(x), cell(y))
    }

    /// The middle of a cell, in cells of the finer view.
    fn middle(&self, (x, y): (i16, i16)) -> (f32, f32) {
        let along = |v: i16, spot: i16| f32::from(v.saturating_sub(spot).saturating_mul(self.zoom));
        (along(x, self.spot.0), along(y, self.spot.1))
    }
}

/// Meters above the sea for a height of the planet in levels.
pub fn meters(level: f32) -> f32 {
    if level < 0.0 {
        ((level - SHORE) / -SHORE).max(0.0) * PLAIN
    } else {
        level.mul_add(LEVEL, PLAIN)
    }
}

/// The closest cell with water, found by looking at each neighbor twice.
pub fn shores(water: impl Fn(i16, i16) -> bool, ground: &Grid<f32>) -> Grid<Shore> {
    let mut shores = Grid::from_fn(|x, y| Shore {
        far: if water(x, y) { 0.0 } else { 9_999.0 },
        height: ground.get(x, y).unwrap_or(0.0),
    });
    let mut look = |x: i16, y: i16, sides: [(i16, i16); 4]| {
        let Some(mut best) = shores.get(x, y) else {
            return;
        };
        for (dx, dy) in sides {
            if let Some(next) = shores.get(x.saturating_add(dx), y.saturating_add(dy)) {
                let far = next.far + if dx != 0 && dy != 0 { 1.414 } else { 1.0 };
                if far < best.far {
                    best = Shore { far, ..next };
                }
            }
        }
        shores.set(x, y, best);
    };
    for (x, y) in columns() {
        look(x, y, [(-1, 0), (-1, -1), (0, -1), (1, -1)]);
    }
    for y in (LOW..=HIGH).rev() {
        for x in (LOW..=HIGH).rev() {
            look(x, y, [(1, 0), (1, 1), (0, 1), (-1, 1)]);
        }
    }
    shores
}

/// A river that comes from the wider view, cell by cell.
struct Course {
    cells: Vec<(i16, i16, f32)>,
    /// Water at its start, if it comes from outside or from a lake.
    fed: f32,
    /// Half the width of its water, in cells.
    half: f32,
}

/// The ground before the rain runs over it.
struct Bare {
    raw: Grid<f32>,
    sea: Grid<bool>,
    lake: Grid<bool>,
    levels: Grid<Option<f32>>,
    courses: Vec<Course>,
}

/// Half the width of a river, in cells.
fn half_width(flow: f32, size: f32) -> f32 {
    flow.sqrt() * 2.5 / size
}

/// The cells under a curve. Water that comes from outside is added where it enters.
fn trace(points: &[(f32, f32, f32)], flow: f32, spring: bool, size: f32) -> Course {
    let mut cells: Vec<(i16, i16, f32)> = Vec::new();
    let mut outside = spring;
    for (from, to) in points.iter().zip(points.iter().skip(1)) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()) * 1.5;
        let steps = column(steps.min(200.0)).unwrap_or(0).max(1);
        for step in 0..=steps {
            let share = f32::from(step) / f32::from(steps);
            let along = |a: f32, b: f32| (b - a).mul_add(share, a);
            let (x, y, level) = (
                along(from.0, to.0),
                along(from.1, to.1),
                along(from.2, to.2),
            );
            // A river leaves through the edge, but starts just inside of it. This keeps its water
            // from turning back where the ground is flat.
            let limit = if cells.is_empty() { 252.0 } else { 255.0 };
            let cell = Some((x, y))
                .filter(|(x, y)| x.abs() < limit && y.abs() < limit)
                .and_then(|(x, y)| Some((column(x)?, column(y)?)));
            let Some((x, y)) = cell else {
                outside |= cells.is_empty();
                continue;
            };
            if cells.last().is_none_or(|(u, v, _)| (*u, *v) != (x, y)) {
                cells.push((x, y, level));
            }
        }
    }
    Course {
        cells,
        fed: if outside { flow } else { 0.0 },
        half: half_width(flow, size),
    }
}

struct Draft<'a> {
    planet: &'a Planet,
    parent: Parent<'a>,
    depth: usize,
    size: f32,
    seed: u16,
    /// The bends of the largest river: their length and how far they go aside, in cells.
    bends: (f32, f32),
}

fn pick<T: Copy + Default>(list: [T; 3], depth: usize) -> T {
    list.get(depth).copied().unwrap_or_default()
}

impl Draft<'_> {
    /// Height before the water shapes it.
    fn raw(&self, x: i16, y: i16) -> f32 {
        let (parent, seed) = (&self.parent, self.seed);
        let (u, v) = (f32::from(x), f32::from(y));
        // Coasts and slopes bend a little inside the cells of the wider view.
        let zoom = f32::from(parent.zoom);
        let aside = |purpose| {
            let bend = rough(u, v, zoom * 1.3, 3, purpose, seed) * zoom * 0.7;
            column(bend).unwrap_or(0)
        };
        let (near_x, near_y) = (x.saturating_add(aside(74)), y.saturating_add(aside(75)));
        let base = parent.read(parent.ground, near_x, near_y);
        let steep = parent.read(parent.steep, x, y);
        let wide = zoom * 1.6;
        let layers = 4;
        let soft = rough(u, v, wide, layers, 60, seed);
        // The zero lines of the widest noise become the ridges of steep ground, and smaller noise
        // breaks them. Lines at every size would make a maze.
        let ridges = rough(u, v, wide * 0.8, 2, 48, seed)
            .abs()
            .mul_add(-2.4, soft.mul_add(0.6, 0.6));
        let sharp = (steep * 6.0).min(1.0);
        let shape = (ridges - soft).mul_add(sharp, soft);
        // The bed of the sea is smoother than the land.
        let calm = if base < 0.0 { 0.35 } else { 1.0 };
        let much = if self.depth == 1 { 0.42 } else { 0.9 };
        let climb = steep * calm * wide * self.size * much;
        // Summits rarely stand more than a few kilometers above the ground around them.
        // No hill rises from the bed of the sea, and none falls below it, so that the coast stays.
        let most = base.abs() * 0.7;
        let more = (shape * climb * RELIEF / (climb + RELIEF)).clamp(-most.max(0.0), f32::MAX);
        let height = base + if base < 0.0 { more.min(most) } else { more };
        if height > SUMMITS {
            (height - SUMMITS).mul_add(0.3, SUMMITS)
        } else {
            height
        }
    }

    /// The rivers of the wider view that cross this one.
    fn courses(&self) -> Vec<Course> {
        let parent = &self.parent;
        let reach = 256_i16.div_euclid(parent.zoom).saturating_add(2);
        let mut courses = Vec::new();
        let flag = |grid: &Grid<bool>, at: (i16, i16)| grid.get(at.0, at.1) == Some(true);
        for dy in reach.saturating_neg()..=reach {
            for dx in reach.saturating_neg()..=reach {
                let from = (
                    parent.spot.0.saturating_add(dx),
                    parent.spot.1.saturating_add(dy),
                );
                if !flag(parent.river, from) || flag(parent.sea, from) {
                    continue;
                }
                let (Some(to), Some(flow)) = (
                    parent.outlet.get(from.0, from.1),
                    parent.flow.get(from.0, from.1),
                ) else {
                    continue;
                };
                if to == from {
                    continue;
                }
                // A river bends in the middle of each cell, on its way from the side where it comes
                // in to the side where it leaves. Rivers that join here each have their own bend.
                let above: Vec<_> = AROUND
                    .iter()
                    .map(|(dx, dy)| (from.0.saturating_add(*dx), from.1.saturating_add(*dy)))
                    .filter(|at| flag(parent.river, *at) && !flag(parent.sea, *at))
                    .filter(|at| parent.outlet.get(at.0, at.1) == Some(from))
                    .collect();
                let water = |at: &(i16, i16)| parent.flow.get(at.0, at.1).unwrap_or(0.0);
                let total: f32 = above.iter().map(water).sum();
                if above.is_empty() {
                    // The brooks above the first cell of a river are too small to be drawn on the
                    // wider view, but their water is there, and so is the one of a lake.
                    courses.push(self.course(None, (from, to), flow, true));
                }
                for at in above {
                    let part = flow * water(&at) / total.max(0.001);
                    let fed = flag(parent.lake, from);
                    courses.push(self.course(Some(at), (from, to), part, fed));
                }
            }
        }
        courses
    }

    /// The way of a river through a cell of the wider view, from the one before to the next one.
    fn course(
        &self,
        before: Option<(i16, i16)>,
        (from, to): ((i16, i16), (i16, i16)),
        flow: f32,
        fed: bool,
    ) -> Course {
        let parent = &self.parent;
        let still = |at: (i16, i16)| {
            [parent.lake, parent.sea]
                .iter()
                .any(|grid| grid.get(at.0, at.1) == Some(true))
        };
        let middle = |at: (i16, i16)| {
            let (x, y) = parent.middle(at);
            let level = parent.ground.get(at.0, at.1).unwrap_or(0.0).max(0.0);
            (x, y, level)
        };
        let half = |a: (f32, f32, f32), b: (f32, f32, f32)| {
            ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5, (a.2 + b.2) * 0.5)
        };
        let bend = middle(from);
        let start = before.map_or(bend, |at| half(middle(at), bend));
        // It goes on to the middle of a lake or of the sea.
        let next = middle(to);
        let next = (next.0, next.1, next.2.min(bend.2));
        let end = if still(to) { next } else { half(bend, next) };
        let points: Vec<_> = (0..=24_u8)
            .map(|step| {
                let share = f32::from(step) / 24.0;
                let along = |a: f32, b: f32| (b - a).mul_add(share, a);
                let curve = |a: f32, b: f32, c: f32| along(along(a, b), along(b, c));
                let (x, y) =
                    self.wind(curve(start.0, bend.0, end.0), curve(start.1, bend.1, end.1));
                (x, y, curve(start.2.max(bend.2), bend.2, end.2))
            })
            .collect();
        trace(&points, flow, fed, self.size)
    }

    /// Rivers wind around the straight line from one cell to the next.
    fn wind(&self, x: f32, y: f32) -> (f32, f32) {
        let wide = f32::from(self.parent.zoom);
        let bend = |purpose: u8| {
            let fine = smooth(x, y, wide * 0.4, purpose, self.seed) * 0.16;
            let own = smooth(x, y, wide * 1.1, purpose, self.seed).mul_add(0.42, fine) * wide;
            // On flat ground a river makes bends eleven times as long as it is wide. The small
            // ones would only tear its banks.
            let (long, aside) = self.bends;
            if aside <= 0.0 {
                return own;
            }
            let bend = smooth(x, y, long, purpose.wrapping_add(11), self.seed);
            own.mul_add((wide / long).min(1.0), bend * aside)
        };
        (x + bend(56), y + bend(57))
    }

    /// Rain that each cell leaves to the rivers, in the unit of the planet.
    fn runoff(&self, place: Place, x: i16, y: i16) -> f32 {
        let (u, v) = spot_of(place, self.depth, f32::from(x), f32::from(y));
        soft(&self.planet.runoff, u, v).max(0.05)
    }

    /// The ground of a region, which is that of the planet.
    fn survey(&self, place: Place) -> Bare {
        let planet = self.planet;
        let spots = planet.survey(place.frame, self.size / TILE);
        let get = |x, y| spots.get(x, y).unwrap_or_default();
        let found = planet
            .land
            .surveyed()
            .then(|| planet.rivers(place.tile))
            .unwrap_or_default();
        let known = if found.is_empty() {
            &planet.land.courses
        } else {
            &found
        };
        let courses = known.iter().filter_map(|course| {
            let points = course.points.iter();
            let points: Vec<_> = points
                .map(|(x, y, level)| {
                    let (x, y) = place.frame.cell((*x, *y));
                    (x, y, *level)
                })
                .collect();
            let close = points.iter().any(|(x, y, _)| x.abs().max(y.abs()) < 300.0);
            close.then(|| trace(&points, course.flow, course.spring, self.size))
        });
        Bare {
            courses: courses.collect(),
            raw: Grid::from_fn(|x, y| get(x, y).height),
            sea: Grid::from_fn(|x, y| get(x, y).sea),
            lake: Grid::from_fn(|x, y| get(x, y).lake),
            levels: Grid::from_fn(|x, y| Some(get(x, y)).filter(|s| s.lake).map(|s| s.height)),
        }
    }

    /// The ground of the wider view, with shapes that were too small for it.
    fn refine(&self) -> Bare {
        let parent = &self.parent;
        let bare = Grid::from_fn(|x, y| self.raw(x, y));
        // The new shapes go up and down around the height of each cell of the wider view, and
        // never move it.
        let raw = self.settle(&bare);
        let courses = self.courses();
        let near_sea = |x: i16, y: i16| {
            let (u, v) = parent.cell(x, y);
            disk(u, v, 1).any(|(u, v, _)| parent.sea.get(u, v) == Some(true))
        };
        let in_sea = |x: i16, y: i16| {
            let (u, v) = parent.cell(x, y);
            parent.sea.get(u, v) == Some(true)
        };
        let mut sea = Grid::new(false);
        let low = |x: i16, y: i16| raw.get(x, y).is_some_and(|h| h < 0.0);
        let mut frontier: Vec<_> = columns()
            .filter(|(x, y)| in_sea(*x, *y) && low(*x, *y))
            .collect();
        while let Some((x, y)) = frontier.pop() {
            if low(x, y) && sea.get(x, y) == Some(false) && near_sea(x, y) {
                sea.set(x, y, true);
                frontier.extend(
                    AROUND
                        .iter()
                        .map(|(dx, dy)| (x.saturating_add(*dx), y.saturating_add(*dy))),
                );
            }
        }
        let (lake, levels) = self.lakes(&sea);
        Bare {
            raw,
            sea,
            lake,
            levels,
            courses,
        }
    }

    /// Takes away from each cell of the wider view what the new shapes add to its mean.
    fn settle(&self, bare: &Grid<f32>) -> Grid<f32> {
        let parent = &self.parent;
        let mut sums = Grid::new((0.0_f32, 0.0_f32));
        for (x, y) in columns() {
            let (u, v) = parent.cell(x, y);
            let known = parent.read(parent.ground, x, y);
            let own = bare.get(x, y).unwrap_or(known) - known;
            if let Some((sum, count)) = sums.get(u, v) {
                sums.set(u, v, (sum + own, count + 1.0));
            }
        }
        let extra = Grid::from_fn(|u, v| {
            let (sum, count) = sums.get(u, v).unwrap_or_default();
            sum / count.max(1.0)
        });
        Grid::from_fn(|x, y| {
            let own = bare.get(x, y).unwrap_or(0.0);
            let most = own.abs() * 0.5;
            own - parent.read(&extra, x, y).clamp(-most, most)
        })
    }

    fn draw(self, place: Place) -> Scene {
        let parent = &self.parent;
        let Bare {
            raw,
            sea,
            lake,
            levels,
            courses,
        } = if self.depth == 0 {
            self.survey(place)
        } else {
            self.refine()
        };
        let mut height = Grid::from_fn(|x, y| {
            if sea.get(x, y) == Some(true) {
                return 0.0;
            }
            if let Some(full) = levels.get(x, y).flatten() {
                return full;
            }
            raw.get(x, y).unwrap_or(0.0).max(0.6)
        });
        let still =
            Grid::from_fn(|x, y| sea.get(x, y) == Some(true) || lake.get(x, y) == Some(true));
        self.carve(&mut height, &courses, &still);
        let runoff = Grid::from_fn(|x, y| self.runoff(place, x, y));
        // Plants hold the ground where it rains a lot, so that rain digs less than it could.
        let force = Grid::from_fn(|x, y| runoff.get(x, y).unwrap_or(0.0).sqrt() * 1.5);
        // Real valleys are already there.
        let height = if self.depth == 0 && self.planet.land.surveyed() {
            height
        } else {
            water::erode(height, &force, &still)
        };
        let bump = self.size * 0.05;
        let mut height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if still.get(x, y) == Some(true) {
                return own;
            }
            if self.depth == 0 {
                // The map of the planet already holds these shapes.
                return own.max(0.3);
            }
            let steep = parent.read(parent.steep, x, y).clamp(0.02, 0.3) * self.size * 2.0;
            let noise = rough(f32::from(x), f32::from(y), 9.0, 2, 34, self.seed);
            let much = if self.depth == 1 { 0.4 } else { 1.0 };
            noise.mul_add((steep + bump) * much, own).max(0.3)
        });
        self.carve(&mut height, &courses, &still);
        let scoured = |x: i16, y: i16| {
            let (u, v) = spot_of(place, self.depth, f32::from(x), f32::from(y));
            self.planet.scoured(u, v)
        };
        // Water that comes in from outside, on top of the rain that falls here.
        let each = self.size * self.size * WATER;
        let mut supply = runoff;
        for course in &courses {
            let first = course
                .cells
                .iter()
                .find(|(x, y, _)| still.get(*x, *y) == Some(false));
            if let Some((x, y, _)) = first.filter(|_| course.fed > 0.0) {
                let own = supply.get(*x, *y).unwrap_or(0.0);
                supply.set(*x, *y, course.fed.mul_add(50.0 / each, own));
            }
        }
        // Streams cut their way out of small hollows, except where ice dug them not long ago.
        let known = self.depth == 0 && self.planet.land.surveyed();
        if known || (self.depth < 2 && !scoured(0, 0)) {
            height = water::drain(&height, &supply, &still).breach(&height);
            // The sides of a valley slide down to its stream.
            water::slide(&mut height, self.size * pick(SLIDES, self.depth));
        }
        let drain = water::drain(&height, &supply, &still).tilted(self.size * TILT);
        let flow = Grid::from_fn(|x, y| drain.flow.get(x, y).unwrap_or(0.0) * each);
        let spring = pick(SPRINGS, self.depth);
        let river = Grid::from_fn(|x, y| {
            still.get(x, y) == Some(false) && flow.get(x, y).is_some_and(|f| f >= spring)
        });
        let pools = water::lakes(&height, &drain, &river, pick(LAKES, self.depth));
        // Rivers cut a way out of the hollows and empty them. Only the ice of the last cold age dug
        // new ones too recently for that.
        let lake = Grid::from_fn(|x, y| {
            lake.get(x, y) == Some(true)
                || (!known && pools.get(x, y) == Some(true) && scoured(x, y))
        });
        let stream = self.widen(&river, &flow, &drain.outlet);
        let ground = Grid::from_fn(|x, y| {
            if sea.get(x, y) == Some(true) {
                raw.get(x, y).unwrap_or(0.0).min(-0.5)
            } else {
                drain.filled.get(x, y).unwrap_or(0.0)
            }
        });
        self.finish(
            place,
            ground,
            [sea, lake, river],
            &stream,
            flow,
            drain.outlet,
        )
    }

    /// The lakes of the wider view, and the height of their water.
    fn lakes(&self, sea: &Grid<bool>) -> (Grid<bool>, Grid<Option<f32>>) {
        let parent = &self.parent;
        let inside = Grid::from_fn(|x, y| f32::from(u8::from(parent.lake.get(x, y) == Some(true))));
        let mut lake = Grid::new(false);
        let levels = Grid::from_fn(|x, y| {
            let share = parent.read(&inside, x, y);
            if share <= 0.0 || sea.get(x, y) == Some(true) {
                return None;
            }
            let wide = f32::from(parent.zoom);
            let edge = rough(f32::from(x), f32::from(y), wide, 3, 58, self.seed) * 0.25;
            if share + edge <= 0.5 {
                return None;
            }
            let (u, v) = parent.cell(x, y);
            let full = disk(u, v, 1)
                .filter(|(u, v, _)| parent.lake.get(*u, *v) == Some(true))
                .filter_map(|(u, v, _)| parent.ground.get(u, v))
                .max_by(f32::total_cmp)?;
            lake.set(x, y, true);
            Some(full.max(0.5))
        });
        (lake, levels)
    }

    /// Lowers the ground along the rivers of the wider view, and slopes the land toward them.
    fn carve(&self, height: &mut Grid<f32>, courses: &[Course], still: &Grid<bool>) {
        let reach = pick(VALLEYS, self.depth);
        let mut valley: Grid<Option<(f32, f32, f32)>> = Grid::new(None);
        for course in courses {
            // The valley starts at the banks, not in the middle of the water.
            let water = (course.half - 1.0).clamp(0.0, 40.0);
            let wide = reach.saturating_add(column(water).unwrap_or(0));
            for (x, y, level) in &course.cells {
                for (u, v, far) in disk(*x, *y, wide) {
                    // Its bed is deepest in the middle.
                    let deep = (1.0 - far / course.half.max(0.5)).max(0.0);
                    let far = (far - water).max(0.0);
                    let known = valley.get(u, v).flatten();
                    if known.is_none_or(|(near, low, most)| {
                        far < near || (far <= near && (deep > most || *level < low))
                    }) {
                        let (low, most) = known
                            .filter(|(near, ..)| far >= *near)
                            .map_or((*level, deep), |(_, low, most)| {
                                (level.min(low), deep.max(most))
                            });
                        valley.set(u, v, Some((far, low, most)));
                    }
                }
            }
        }
        for (x, y) in columns() {
            let (Some((far, river, deep)), Some(own), Some(false)) = (
                valley.get(x, y).flatten(),
                height.get(x, y),
                still.get(x, y),
            ) else {
                continue;
            };
            let share = (far / (f32::from(reach) + 1.0)).min(1.0);
            let share = share * share * share.mul_add(-2.0, 3.0);
            // The bed lies below the banks.
            let above = (BED * deep).mul_add(-self.size.min(4.0), river);
            let slope = (own - above).mul_add(share, above);
            // A region has hollows deeper than the river. It fills them and makes a lake, instead of
            // crossing them on a wall.
            height.set(
                x,
                y,
                if self.depth == 0 {
                    slope.min(own)
                } else {
                    slope
                },
            );
        }
    }

    /// Every cell under a river, from its middle and its water. A river that carries a hundred
    /// times more water is ten times as wide.
    fn widen(
        &self,
        river: &Grid<bool>,
        flow: &Grid<f32>,
        outlet: &Grid<(i16, i16)>,
    ) -> Grid<Option<Stream>> {
        let mut wet: Grid<Option<Stream>> = Grid::new(None);
        // The way of the water is taken over some cells, or it would turn at each of them.
        let way = |x: i16, y: i16| {
            let end = (0..7).fold((x, y), |at, _| outlet.get(at.0, at.1).unwrap_or(at));
            let along = |to: i16, from: i16| f32::from(to.saturating_sub(from));
            let (east, south) = (along(end.0, x), along(end.1, y));
            let far = length(east, south).max(1.0);
            (east / far, south / far)
        };
        for (x, y) in columns().filter(|(x, y)| river.get(*x, *y) == Some(true)) {
            let water = flow.get(x, y).unwrap_or(0.0);
            let half = half_width(water, self.size);
            let way = way(x, y);
            let reach = (0..40_i16)
                .rev()
                .find(|r| f32::from(*r) <= half)
                .unwrap_or(0);
            for (u, v, far) in disk(x, y, reach) {
                let middle = (1.0 - far / half.max(0.5)).max(0.0);
                let known = wet.get(u, v).flatten().map_or(-1.0, |s| s.middle);
                let near = far <= half || far <= 0.0;
                if near && middle > known {
                    let flow = water;
                    wet.set(u, v, Some(Stream { flow, middle, way }));
                }
            }
        }
        wet
    }

    fn finish(
        &self,
        place: Place,
        ground: Grid<f32>,
        [sea, lake, river]: [Grid<bool>; 3],
        stream: &Grid<Option<Stream>>,
        flow: Grid<f32>,
        outlet: Grid<(i16, i16)>,
    ) -> Scene {
        let parent = &self.parent;
        let is = |grid: &Grid<bool>, x, y| grid.get(x, y) == Some(true);
        let stream = Grid::from_fn(|x, y| {
            let still = is(&sea, x, y) || is(&lake, x, y);
            stream.get(x, y).flatten().filter(|_| !still)
        });
        let wet = Grid::from_fn(|x, y| stream.get(x, y).flatten().is_some());
        let steep = Grid::from_fn(|x, y| {
            let at = |dx: i16, dy: i16| {
                let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                let own = ground.get(x, y).unwrap_or(0.0);
                ground.get(u, v).unwrap_or(own).max(0.0)
            };
            let slope = length(at(1, 0) - at(-1, 0), at(0, 1) - at(0, -1)) / (2.0 * self.size);
            // Flat ground stays flat when it is seen closer, and rough ground stays rough.
            let own = if self.depth == 0 {
                let (u, v) = spot_of(place, 0, f32::from(x), f32::from(y));
                soft(parent.steep, u, v)
            } else {
                parent.read(parent.steep, x, y)
            };
            slope.min(1.0).mul_add(0.3, own * 0.7)
        });
        let wide = f32::from(parent.zoom);
        let province = Grid::from_fn(|x, y| {
            let bend = |purpose| {
                let noise = smooth(f32::from(x), f32::from(y), wide * 0.7, purpose, self.seed);
                column(noise * wide * 0.6).unwrap_or(0)
            };
            if self.depth == 0 {
                let (u, v) = spot_of(place, 0, f32::from(x), f32::from(y));
                return self.planet.province_at(u, v);
            }
            let (u, v) = parent.cell(x.saturating_add(bend(54)), y.saturating_add(bend(55)));
            let own = parent.province.get(u, v);
            own.unwrap_or(Province::Basin)
        });
        let brine = Grid::from_fn(|x, y| {
            if is(&sea, x, y) {
                Salt::Salty
            } else if is(&lake, x, y) {
                self.salt_of_lake(place, x, y)
            } else {
                let height = ground.get(x, y).unwrap_or(0.0);
                stream.get(x, y).flatten().map_or(Salt::Fresh, |s| {
                    self.salt_of_river(place, (x, y), height, s.flow)
                })
            }
        });
        let fresh = |x, y| brine.get(x, y) == Some(Salt::Fresh);
        let shore = shores(
            |x, y| fresh(x, y) && (is(&wet, x, y) || is(&lake, x, y)),
            &ground,
        );
        let salted = shores(|x, y| !fresh(x, y), &ground);
        let coast = shores(|x, y| is(&sea, x, y), &ground);
        Scene {
            depth: self.depth,
            place,
            size: self.size,
            steep,
            province,
            shore,
            coast,
            ground,
            sea,
            lake,
            river,
            wet,
            flow,
            outlet,
            stream,
            brine,
            salted,
        }
    }

    /// The tile of the planet that holds a cell.
    fn tile(&self, place: Place, x: i16, y: i16) -> (i16, i16) {
        let (u, v) = spot_of(place, self.depth, f32::from(x), f32::from(y));
        (column(u).unwrap_or(0), column(v).unwrap_or(0))
    }

    /// A lake has the salt of the one of the planet that it is a part of.
    fn salt_of_lake(&self, place: Place, x: i16, y: i16) -> Salt {
        let (u, v) = self.tile(place, x, y);
        disk(u, v, 1)
            .filter(|(u, v, _)| self.planet.lake.get(*u, *v) == Some(true))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(Salt::Fresh, |(u, v, _)| self.planet.salt(u, v))
    }

    /// The tide pushes salt up the last kilometers of a river. A strong one keeps it out.
    fn salt_of_river(&self, place: Place, (x, y): (i16, i16), height: f32, flow: f32) -> Salt {
        let (u, v) = self.tile(place, x, y);
        let reach = 1.4 / flow.sqrt().mul_add(0.05, 1.0);
        let sea = || disk(u, v, 1).any(|(u, v, _)| self.planet.sea.get(u, v) == Some(true));
        if height >= reach || !sea() {
            Salt::Fresh
        } else if height >= reach * 0.3 {
            Salt::Brackish
        } else {
            Salt::Salty
        }
    }
}

/// The length of the bends of the largest river close to a finer view, and how far they go aside.
fn bends(parent: &Parent, size: f32) -> (f32, f32) {
    let (x, y) = parent.spot;
    let reach = 256_i16.div_euclid(parent.zoom);
    let flow = disk(x, y, reach)
        .filter(|(u, v, _)| parent.river.get(*u, *v) == Some(true))
        .filter_map(|(u, v, _)| parent.flow.get(u, v))
        .fold(0.0, f32::max);
    let long = flow.sqrt() * 27.0 / size;
    let zoom = f32::from(parent.zoom);
    if long < zoom * 0.6 {
        return (1.0, 0.0);
    }
    // In the mountains a river goes straight down.
    let flat = 1.0 / parent.steep.get(x, y).unwrap_or(0.0).mul_add(14.0, 1.0);
    (long, (long * 0.55 * flat).min(zoom * 1.1))
}

/// Where a cell lies on the planet, in tiles.
fn spot_of(place: Place, depth: usize, x: f32, y: f32) -> (f32, f32) {
    let [_, near, close] = ZOOMS.map(f32::from);
    let along = |region: i16, district: i16, v: f32| match depth {
        0 => v,
        1 => v / near + f32::from(region),
        _ => (v / close + f32::from(district)) / near + f32::from(region),
    };
    place.frame.place(
        along(place.region.0, place.district.0, x),
        along(place.region.1, place.district.1, y),
    )
}

impl Scene {
    /// The region around a tile of the planet.
    pub fn region(planet: &Planet, tile: (i16, i16)) -> Self {
        let sea = |x, y| planet.sea.get(x, y) == Some(true);
        let ground = Grid::from_fn(|x, y| {
            if sea(x, y) {
                let bed = planet.ground.get(x, y).unwrap_or(0.0);
                ((bed + 1.8) * LEVEL).min(-150.0)
            } else {
                meters(planet.surface.get(x, y).unwrap_or(0.0)).max(4.0)
            }
        });
        let steep = Grid::from_fn(|x, y| {
            if sea(x, y) {
                return 0.01;
            }
            let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
            // Ground that drains well breaks into hills.
            let hills = ((get(&planet.drainage) - 40.0) * 0.000_9).max(0.0);
            let high = get(&planet.surface).max(0.0);
            get(&planet.sharp).mul_add(0.13, high.mul_add(0.014, hills + 0.007))
        });
        let flow = Grid::from_fn(|x, y| planet.flow.get(x, y).unwrap_or(0.0) * TILE * TILE * WATER);
        let [zoom, ..] = ZOOMS;
        let parent = Parent {
            ground: &ground,
            sea: &planet.sea,
            lake: &planet.lake,
            river: &planet.river,
            flow: &flow,
            outlet: &planet.outlet,
            steep: &steep,
            province: &planet.province,
            spot: tile,
            zoom,
        };
        let place = Place {
            tile,
            frame: planet.frame(tile, f32::from(zoom)),
            ..Place::default()
        };
        Draft::of(planet, parent, 0, REGION, place).draw(place)
    }

    /// A closer view of the ground around one of the cells.
    pub fn closer(&self, planet: &Planet, spot: (i16, i16)) -> Self {
        let depth = self.depth.saturating_add(1);
        let (place, size) = if self.depth == 0 {
            (
                Place {
                    region: spot,
                    ..self.place
                },
                DISTRICT,
            )
        } else {
            (
                Place {
                    district: spot,
                    ..self.place
                },
                AREA,
            )
        };
        let parent = Parent {
            ground: &self.ground,
            sea: &self.sea,
            lake: &self.lake,
            river: &self.river,
            flow: &self.flow,
            outlet: &self.outlet,
            steep: &self.steep,
            province: &self.province,
            spot,
            zoom: pick(ZOOMS, depth),
        };
        Draft::of(planet, parent, depth, size, place).draw(place)
    }

    /// A value of the planet at a cell.
    pub fn read(&self, grid: &Grid<f32>, x: i16, y: i16) -> f32 {
        let (u, v) = self.spot(x, y);
        soft(grid, u, v)
    }

    /// The place of a cell on the planet, in tiles.
    fn spot(&self, x: i16, y: i16) -> (f32, f32) {
        spot_of(self.place, self.depth, f32::from(x), f32::from(y))
    }

    /// The year at a cell, at the height of its ground.
    pub fn year(&self, planet: &Planet, x: i16, y: i16) -> Year {
        let height = self.ground.get(x, y).unwrap_or(0.0).max(0.0) / LEVEL;
        let (u, v) = self.spot(x, y);
        planet.year_at(u, v, height)
    }

    pub fn salt(&self, x: i16, y: i16) -> bool {
        self.sea.get(x, y) == Some(true)
    }

    /// Whether the sea is frozen there. The edge of the ice is broken.
    pub fn ice(&self, planet: &Planet, x: i16, y: i16) -> bool {
        let floes = rough(f32::from(x), f32::from(y), 60.0, 4, 62, self.seed(planet)) * FLOES;
        let warmth = self.read(&planet.warmth, x, y);
        self.salt(x, y) && frozen(warmth + floes.clamp(-FLOES, FLOES))
    }

    pub fn seed(&self, planet: &Planet) -> u16 {
        seed_of(planet.seed, self.place)
    }

    /// How much the ground goes up and down around a cell, for each meter.
    fn slope(&self, x: i16, y: i16) -> f32 {
        let at = |dx: i16, dy: i16| {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            let own = self.ground.get(x, y).unwrap_or(0.0);
            self.ground.get(u, v).unwrap_or(own).max(0.0)
        };
        length(at(2, 0) - at(-2, 0), at(0, 2) - at(0, -2)) / (4.0 * self.size)
    }

    /// The biome of a cell, and the one it would have if the ground were better drained.
    pub fn biome(&self, planet: &Planet, x: i16, y: i16) -> (Region, Region) {
        if self.salt(x, y) {
            let ocean = Site::ocean(self.read(&planet.warmth, x, y));
            return (ocean, ocean);
        }
        let seed = self.seed(planet);
        let blur = chance(x, y, 4, seed).mul_add(4.0, -2.0);
        let (u, v) = (f32::from(x), f32::from(y));
        let height = self.ground.get(x, y).unwrap_or(0.0);
        let slope = self.slope(x, y);
        let far = |grid: &Grid<Shore>| grid.get(x, y).map_or(9_999.0, |s| s.far * self.size);
        let (fresh, sea) = (far(&self.shore), far(&self.coast));
        let salted = far(&self.salted);
        let water = self.shore.get(x, y).map_or(0.0, |s| s.height);
        // Only flat ground close to the height of the water next to it keeps its own.
        let damp = slope < 0.03
            && ((fresh < 260.0 && height - water < 2.5) || (sea < 400.0 && height < 3.0));
        // Water leaves the tops, gathers in the hollows, and keeps the ground wet beside it.
        let close =
            (1.0 - (height - water).max(0.0) / 12.0).max(0.0) * (1.0 - fresh / 500.0).max(0.0);
        let blur = if self.depth == 2 { blur } else { 0.0 };
        // Small hollows do not make up a whole patch of another biome.
        let hollow =
            hollow(&self.ground, x, y, self.size) * if self.depth == 1 { 0.35 } else { 1.0 };
        let soil = hollow.mul_add(-16.0, close.mul_add(-14.0, blur));
        let drain =
            (height.max(0.0) / LEVEL).mul_add(RUN, self.read(&planet.drainage, x, y)) + soil;
        let drain = slope.mul_add(120.0, drain);
        // Hollows also catch the rain that runs off the slopes.
        let gathered = hollow.mul_add(0.08, blur * 0.02);
        let close = (1.0 - fresh / 90.0).max(0.0);
        let site = Site {
            height: height / LEVEL,
            drainage: drain.max(if damp { 0.0 } else { 33.0 }),
            year: self
                .year(planet, x, y)
                .watered(close.mul_add(0.3, gathered)),
            salt: if self.lake.get(x, y) == Some(true) {
                self.brine.get(x, y).unwrap_or(Salt::Fresh)
            } else if salted < 400.0 {
                Salt::Salty
            } else {
                Salt::Fresh
            },
        };
        let sand = smooth(u, v, 40.0, 52, seed).mul_add(24.0, 22.0);
        let own = if self.lake.get(x, y) == Some(true) {
            site.lake()
        } else if slope > 0.9 {
            site.mountain()
        } else if sea <= sand && height < 5.0 && self.depth == 2 {
            Region::Beach
        } else {
            site.region()
        };
        let drained = Site {
            drainage: site.drainage.max(33.0),
            ..site
        };
        (own, if own.wetland() { drained.region() } else { own })
    }

    /// Lowest and highest dry ground, in meters, within some cells of a place.
    pub fn range(&self, (x, y): (i16, i16), reach: i16) -> (f32, f32) {
        let span = || (reach.saturating_neg()..=reach);
        let mut range = (f32::MAX, f32::MIN);
        for dy in span() {
            for dx in span() {
                if let Some(height) = self.ground.get(x.saturating_add(dx), y.saturating_add(dy)) {
                    range = (range.0.min(height.max(0.0)), range.1.max(height));
                }
            }
        }
        range
    }

    /// Cells of this view that the next one covers, on each side of its middle.
    pub fn reach(&self) -> i16 {
        256_i16.div_euclid(pick(ZOOMS, self.depth.saturating_add(1)).max(1))
    }

    /// Share of dry ground in the part of a view that the next one would show.
    pub fn dry(&self, (x, y): (i16, i16)) -> f32 {
        let reach = self.reach();
        let (mut dry, mut all) = (0.0_f32, 0.0_f32);
        for dy in reach.saturating_neg()..=reach {
            for dx in reach.saturating_neg()..=reach {
                let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                let is = |grid: &Grid<bool>| grid.get(u, v) == Some(true);
                all += 1.0;
                dry += f32::from(u8::from(
                    !is(&self.sea) && !is(&self.lake) && !is(&self.wet),
                ));
            }
        }
        dry / all
    }

    /// Whether there is enough ground around a place to live there.
    pub fn habitable(&self, place: (i16, i16)) -> bool {
        self.dry(place) > 0.35
    }

    /// A place with a river, some slopes, woods and open land, for those who do not want to choose.
    pub fn suggest(&self, planet: &Planet) -> (i16, i16) {
        let reach = self.reach();
        let score = |place: (i16, i16)| {
            let dry = self.dry(place);
            if dry <= 0.5 {
                return dry * 0.01;
            }
            let water = self.shore.get(place.0, place.1).map_or(999.0, |s| s.far);
            let away = water / f32::from(reach);
            // Out of the closer view, water is of no use.
            let water = if away > 0.9 { 0.05 } else { 1.0 } / away.mul_add(away, 0.4);
            let (low, high) = self.range(place, reach);
            // The slopes of a hill, not of a wall nor of a plain.
            let climb = (high - low) / (f32::from(reach) * self.size);
            let best = if self.depth == 0 { 0.05 } else { 0.08 };
            let climb = 1.0 - ((climb / best - 1.0).abs() * 0.95).min(0.95);
            let step = reach.div_euclid(2).max(1);
            let (mut woods, mut fields) = (0.05_f32, 0.05_f32);
            for (dx, dy) in AROUND {
                let (u, v) = (
                    place.0.saturating_add(dx.saturating_mul(step)),
                    place.1.saturating_add(dy.saturating_mul(step)),
                );
                let (region, _) = self.biome(planet, u, v);
                woods += f32::from(u8::from(region.woods()));
                fields += f32::from(u8::from(region.open_land()));
            }
            let mix = (woods.min(3.0) + 1.0) * (fields.min(3.0) + 1.0);
            let middle = length(f32::from(place.0), f32::from(place.1)) / 400.0;
            water * climb * mix * dry * (1.2 - middle)
        };
        let along = || (INNER.saturating_neg()..=INNER).filter(|v| v.rem_euclid(10) == 0);
        along()
            .flat_map(|y| along().map(move |x| (x, y)))
            .map(|place| (score(place), place))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            .map_or((0, 0), |(_, place)| place)
    }

    /// The closest view of a good place around a tile.
    #[cfg(test)]
    pub fn settle(planet: &Planet, tile: (i16, i16)) -> Self {
        Self::found(planet, tile, None, None)
    }

    /// The closest view of a place, or of a good one where nothing is asked for.
    pub fn found(
        planet: &Planet,
        tile: (i16, i16),
        region: Option<&(i16, i16)>,
        district: Option<&(i16, i16)>,
    ) -> Self {
        let inside = |spot: &(i16, i16)| {
            let along = |v: i16| v.clamp(INNER.saturating_neg(), INNER);
            (along(spot.0), along(spot.1))
        };
        let wide = Self::region(planet, tile);
        let close = wide.closer(planet, region.map_or_else(|| wide.suggest(planet), inside));
        close.closer(
            planet,
            district.map_or_else(|| close.suggest(planet), inside),
        )
    }

    /// The color of a cell on the map of a view, with its relief lit from the north-west.
    pub fn light(&self, x: i16, y: i16) -> f32 {
        let at = |dx: i16, dy: i16| {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            let own = self.ground.get(x, y).unwrap_or(0.0);
            self.ground.get(u, v).unwrap_or(own).max(0.0)
        };
        let slope = (at(1, 1) - at(-1, -1)) / (2.8 * self.size);
        (slope * pick([7.0, 2.2, 3.0], self.depth)).clamp(-0.42, 0.3)
    }
}

/// Every view has a seed of its own.
fn seed_of(planet: u16, place: Place) -> u16 {
    let mut seed = planet;
    for (x, y) in [place.tile, place.region, place.district] {
        let [a, b, ..] = hash(x, y, seed);
        seed = u16::from_le_bytes([a, b]);
    }
    seed
}

impl<'a> Draft<'a> {
    fn of(planet: &'a Planet, parent: Parent<'a>, depth: usize, size: f32, place: Place) -> Self {
        let bends = if depth == 0 {
            (1.0, 0.0)
        } else {
            bends(&parent, size)
        };
        Self {
            planet,
            parent,
            depth,
            size,
            seed: seed_of(planet.seed, place),
            bends,
        }
    }
}
