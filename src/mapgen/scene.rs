//! A square piece of the planet, seen closer and closer: a region of 330 km, then a district of
//! 20 km, then the area of 1 km where the player lives. Each one takes its large forms and its
//! rivers from the one before, and adds what was too small to show there. Heights are in meters.

use super::{
    climate::{FLOES, Site, frozen},
    koppen::Year,
    land::{self, soft},
    noise::{Anchor, Grid, HIGH, LOW, blur, column, columns, disk, length},
    planet::{Planet, RUN},
    soil::hollow,
    survey::Frame,
    wander,
    water::{self, AROUND},
};
use crate::{
    region::{Region, Salt},
    world::Province,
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
const SPRINGS: [f32; 3] = [1.5, 0.25, 0.012];
/// Rivers of a region too small to be drawn on its map.
const THIN: f32 = 12.0;
/// Cells from the middle of a view to that of the next one, and the same for regions.
pub const NEXT: i16 = 256;
pub const PIECE: i16 = 384;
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
    /// Where its cells lie on the planet.
    pub frame: Frame,
    pub anchor: Anchor,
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
    /// The great rivers and their old arms, whose bends are the same in all views.
    beds: Vec<Bed>,
    /// The cells in the middle of these rivers.
    lined: Grid<bool>,
    /// The height of the land as a whole, without its hills.
    pub broad: Grid<f32>,
    /// How far the ground climbs for each meter, from 0 to about 1.
    pub steep: Grid<f32>,
    pub province: Grid<Province>,
    /// Distance to the closest fresh water and to the sea, in cells, and the height of that water.
    pub shore: Grid<Shore>,
    pub coast: Grid<Shore>,
    /// Distance to water that cannot be drunk, on land and in the sea.
    pub salted: Grid<Shore>,
}

/// A great river, or an old arm of one.
#[derive(Clone, Debug)]
pub struct Bed {
    /// The cells it goes through, and the height of its water.
    points: Vec<land::Point>,
    /// Cubic meters in a second. This gives the width of an old arm too.
    flow: f32,
    old: bool,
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

/// A wider view, and the cell that lies in its middle.
pub struct Part<'a> {
    pub ground: &'a Grid<f32>,
    pub sea: &'a Grid<bool>,
    pub lake: &'a Grid<bool>,
    pub river: &'a Grid<bool>,
    pub flow: &'a Grid<f32>,
    pub outlet: &'a Grid<(i16, i16)>,
    pub steep: &'a Grid<f32>,
    pub province: &'a Grid<Province>,
    pub broad: &'a Grid<f32>,
    pub beds: &'a [Bed],
    pub lined: Option<&'a Grid<bool>>,
    pub shift: (i16, i16),
    /// Whether the player has seen it. It then counts more than the others, up to its edges.
    pub home: bool,
}

impl Bed {
    /// The same river without its way.
    const fn clone_empty(&self) -> Self {
        Self {
            points: Vec::new(),
            flow: self.flow,
            old: self.old,
        }
    }
}

impl Part<'_> {
    /// How far from the middle of the view that the player has seen nothing else counts, and where
    /// it ends.
    pub const CORE: i16 = 200;
    const END: f32 = 245.0;

    /// How much it counts at a distance from its middle, in its own cells.
    fn share(&self, x: f32, y: f32) -> f32 {
        if self.home {
            let share = |v: f32| {
                let near = (Self::END - v.abs()) / (Self::END - f32::from(Self::CORE));
                let near = near.clamp(0.0, 1.0);
                near * near * near.mul_add(-2.0, 3.0)
            };
            return share(x) * share(y);
        }
        let wide = f32::from(NEXT);
        share_of(x / wide) * share_of(y / wide)
    }
}

type Kind<'a, T> = fn(&Part<'a>) -> &'a Grid<T>;

/// What the finer view is drawn from. Where two wider views share some ground, one goes over into
/// the other, so that no edge shows.
pub struct Parent<'a> {
    pub parts: Vec<Part<'a>>,
    /// The cell in the middle of the finer view, and how many of its cells one of these holds.
    pub spot: (i16, i16),
    pub zoom: i16,
}

/// The share of a view at a distance from its middle, counted in steps from one view to the next.
fn share_of(away: f32) -> f32 {
    let near = ((0.75 - away.abs()) * 2.0).clamp(0.0, 1.0);
    near * near * near.mul_add(-2.0, 3.0)
}

impl<'a> Parent<'a> {
    fn at(&self, x: i16, y: i16) -> (i16, i16) {
        let along = |spot: i16, v: i16| spot.saturating_mul(self.zoom).saturating_add(v);
        (along(self.spot.0, x), along(self.spot.1, y))
    }

    /// A smooth value at a cell of the finer view.
    fn read(&self, kind: Kind<'a, f32>, x: i16, y: i16) -> f32 {
        self.mix(x, y, |part, u, v| kind(part).near(u, v, self.zoom))
    }

    /// A value at a cell of the finer view, mixed from all the wider views that reach it.
    fn mix(&self, x: i16, y: i16, value: impl Fn(&Part<'a>, i16, i16) -> f32) -> f32 {
        let (x, y) = self.at(x, y);
        if let [part] = self.parts.as_slice() {
            return value(part, x, y);
        }
        let (mut total, mut left) = (0.0, 1.0);
        for part in &self.parts {
            let along = |v: i16, shift: i16| v.saturating_sub(shift.saturating_mul(self.zoom));
            let (u, v) = (along(x, part.shift.0), along(y, part.shift.1));
            let zoom = f32::from(self.zoom);
            let share = part.share(f32::from(u) / zoom, f32::from(v) / zoom) * left;
            if share > 0.0 {
                total = value(part, u, v).mul_add(share, total);
            }
            if part.home {
                left = 1.0 - share;
            }
            if left <= 0.0 {
                break;
            }
        }
        total
    }

    /// The cell that holds a cell of the finer view.
    fn cell(&self, x: i16, y: i16) -> (i16, i16) {
        let (x, y) = self.at(x, y);
        let half = self.zoom.div_euclid(2);
        let cell = |v: i16| v.saturating_add(half).div_euclid(self.zoom);
        (cell(x), cell(y))
    }

    /// The wider view whose middle is the closest to a cell, and the cell there.
    fn own(&self, (x, y): (i16, i16)) -> Option<(&Part<'a>, (i16, i16))> {
        self.parts.iter().find_map(|part| {
            let at = (
                x.saturating_sub(part.shift.0),
                y.saturating_sub(part.shift.1),
            );
            let half = if part.home {
                Part::CORE.saturating_add(20)
            } else {
                NEXT.div_euclid(2)
            };
            let inside = |v: i16| (half.saturating_neg()..half).contains(&v);
            (self.parts.len() == 1 || inside(at.0) && inside(at.1)).then_some((part, at))
        })
    }

    fn get<T: Copy + 'a>(&self, kind: Kind<'a, T>, cell: (i16, i16)) -> Option<T> {
        let (part, (x, y)) = self.own(cell)?;
        kind(part).get(x, y)
    }

    /// Whether a great river goes through a cell.
    fn lined(&self, cell: (i16, i16)) -> bool {
        let own = self.own(cell);
        own.is_some_and(|(part, (x, y))| part.lined.and_then(|l| l.get(x, y)) == Some(true))
    }

    /// The great rivers, in cells of the finer view. Each view gives the parts that are its own.
    fn beds(&self) -> Vec<Bed> {
        let zoom = f32::from(self.zoom);
        let mut beds = Vec::new();
        for part in &self.parts {
            let (east, south) = (
                f32::from(part.shift.0.saturating_sub(self.spot.0)),
                f32::from(part.shift.1.saturating_sub(self.spot.1)),
            );
            let wide =
                |(x, y, level): &land::Point| ((x + east) * zoom, (y + south) * zoom, *level);
            let own = |(x, y, _): &land::Point| {
                let cell = column(*x).zip(column(*y)).map(|(x, y)| {
                    (
                        x.saturating_add(part.shift.0),
                        y.saturating_add(part.shift.1),
                    )
                });
                let owner = cell.and_then(|cell| self.own(cell));
                owner.is_some_and(|(owner, _)| owner.shift == part.shift)
            };
            for bed in part.beds {
                let mut run: Vec<land::Point> = Vec::new();
                let mut before = None;
                let end = |run: &mut Vec<land::Point>, beds: &mut Vec<Bed>| {
                    let points = std::mem::take(run);
                    if points.len() > 1 {
                        beds.push(Bed {
                            points,
                            ..bed.clone_empty()
                        });
                    }
                };
                for point in &bed.points {
                    let placed = wide(point);
                    let close = placed.0.abs().max(placed.1.abs()) < 340.0;
                    if close && (self.parts.len() == 1 || own(point)) {
                        if let (true, Some(before)) = (run.is_empty(), before) {
                            run.push(before);
                        }
                        run.push(placed);
                    } else if !run.is_empty() {
                        run.push(placed);
                        end(&mut run, &mut beds);
                    }
                    before = Some(placed);
                }
                end(&mut run, &mut beds);
            }
        }
        beds
    }

    fn is(&self, kind: Kind<'a, bool>, cell: (i16, i16)) -> bool {
        self.get(kind, cell) == Some(true)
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
pub fn shores(water: impl Fn(i16, i16) -> bool + Sync, ground: &Grid<f32>) -> Grid<Shore> {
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
    beds: Vec<Bed>,
    /// Ground that a river has laid down, from 0 to 1.
    flat: Grid<f32>,
}

/// Half the width of a river, in cells.
fn half_width(flow: f32, size: f32) -> f32 {
    flow.sqrt() * 2.5 / size
}

/// A place along a river.
#[derive(Clone, Copy)]
struct Knot {
    x: f32,
    y: f32,
    level: f32,
    flow: f32,
    steep: f32,
}

impl Knot {
    /// A place on the way to another one.
    fn to(self, other: Self, share: f32) -> Self {
        let along = |a: f32, b: f32| (b - a).mul_add(share, a);
        Self {
            x: along(self.x, other.x),
            y: along(self.y, other.y),
            level: along(self.level, other.level),
            flow: along(self.flow, other.flow),
            steep: along(self.steep, other.steep),
        }
    }
}

/// The way of a river through a cell of the wider view.
struct Way {
    knots: Vec<Knot>,
    /// The part of its water that comes this way.
    own: f32,
    /// Whether it starts there, or leaves a lake.
    fed: bool,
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

/// What a river makes of the ground close to it.
#[derive(Clone, Copy)]
struct Reach {
    /// Cells from the bank, or less than zero under the water.
    away: f32,
    level: f32,
    stream: Stream,
}

struct Draft<'a> {
    planet: &'a Planet,
    parent: Parent<'a>,
    depth: usize,
    size: f32,
    anchor: Anchor,
    /// Where the cells lie on the planet.
    frame: Frame,
    /// The great rivers of the wider view.
    great: Vec<Bed>,
}

fn pick<T: Copy + Default>(list: [T; 3], depth: usize) -> T {
    list.get(depth).copied().unwrap_or_default()
}

impl Draft<'_> {
    /// Height before the water shapes it.
    fn raw(&self, x: i16, y: i16) -> f32 {
        let (parent, anchor) = (&self.parent, self.anchor);
        let (u, v) = (f32::from(x), f32::from(y));
        // Coasts and slopes bend a little inside the cells of the wider view.
        let zoom = f32::from(parent.zoom);
        let aside = |purpose| {
            let bend = anchor.rough(u, v, zoom * 1.3, 3, purpose) * zoom * 0.7;
            column(bend).unwrap_or(0)
        };
        let (near_x, near_y) = (x.saturating_add(aside(74)), y.saturating_add(aside(75)));
        let base = parent.read(|p| p.ground, near_x, near_y);
        let steep = parent.read(|p| p.steep, x, y);
        let wide = zoom * 1.6;
        let soft = anchor.rough(u, v, wide, 4, 60);
        // The zero lines of the widest noise become the ridges of steep ground, and smaller noise
        // breaks them. Lines at every size would make a maze.
        let ridges = anchor
            .rough(u, v, wide * 0.8, 2, 48)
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
    fn ways(&self) -> Vec<Way> {
        let parent = &self.parent;
        let reach = 256_i16.div_euclid(parent.zoom).saturating_add(3);
        let mut ways = Vec::new();
        for (x, y, _) in disk(
            parent.spot.0,
            parent.spot.1,
            reach.saturating_mul(3).div_euclid(2),
        ) {
            let Some((part, at)) = parent.own((x, y)) else {
                continue;
            };
            let river = |at: (i16, i16)| {
                part.river.get(at.0, at.1) == Some(true) && part.sea.get(at.0, at.1) != Some(true)
            };
            let Some(to) = part.outlet.get(at.0, at.1).filter(|to| *to != at) else {
                continue;
            };
            if !river(at) || parent.lined((x, y)) {
                continue;
            }
            let wide = |at: (i16, i16)| {
                let along = |v: i16, shift: i16| v.saturating_add(shift);
                (along(at.0, part.shift.0), along(at.1, part.shift.1))
            };
            let above: Vec<_> = AROUND
                .iter()
                .map(|(dx, dy)| (at.0.saturating_add(*dx), at.1.saturating_add(*dy)))
                .filter(|from| river(*from) && part.outlet.get(from.0, from.1) == Some(at))
                .collect();
            let next = self.met(wide(to));
            let flow = part.flow.get(at.0, at.1).unwrap_or(0.0);
            if above.is_empty() {
                // The brooks above the first cell of a river are too small to be drawn on the wider
                // view, but their water is there, and so is the one of a lake.
                ways.push(self.way(None, ((x, y), next), flow, true));
            }
            let water = |at: &(i16, i16)| part.flow.get(at.0, at.1).unwrap_or(0.0);
            let total: f32 = above.iter().map(water).sum();
            for from in above {
                let own = flow * water(&from) / total.max(0.001);
                let lake = part.lake.get(at.0, at.1) == Some(true);
                ways.push(self.way(Some(self.met(wide(from))), ((x, y), next), own, lake));
            }
        }
        ways
    }

    /// A river that leaves a wider view goes on in the next one, which may have drawn it a little
    /// further.
    fn met(&self, cell: (i16, i16)) -> (i16, i16) {
        let parent = &self.parent;
        if parent.parts.len() < 2 || parent.is(|p| p.river, cell) {
            return cell;
        }
        disk(cell.0, cell.1, 4)
            .filter(|(x, y, _)| parent.is(|p| p.river, (*x, *y)))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(cell, |(x, y, _)| (x, y))
    }

    /// The way of a river through a cell of the wider view, from the one before to the next one.
    fn way(
        &self,
        before: Option<(i16, i16)>,
        (from, to): ((i16, i16), (i16, i16)),
        own: f32,
        fed: bool,
    ) -> Way {
        let parent = &self.parent;
        let still = |at: (i16, i16)| parent.is(|p| p.lake, at) || parent.is(|p| p.sea, at);
        let knot = |at: (i16, i16)| {
            let (x, y) = parent.middle(at);
            let get = |kind| parent.get(kind, at).unwrap_or(0.0);
            Knot {
                x,
                y,
                level: get(|p| p.ground).max(0.0),
                flow: get(|p| p.flow),
                steep: get(|p| p.steep),
            }
        };
        let bend = knot(from);
        // The water of the cell above, until it has joined the others.
        let start = before.map_or(bend, |at| {
            let above = knot(at);
            Knot {
                flow: above.flow,
                ..above.to(bend, 0.5)
            }
        });
        // It goes on to the middle of a lake or of the sea.
        let next = knot(to);
        let next = Knot {
            level: next.level.min(bend.level),
            flow: bend.flow,
            ..next
        };
        // It joins a great river wherever that one really is.
        let joins = parent.lined(to);
        let next = if joins { self.joint(next) } else { next };
        let end = if joins || still(to) {
            next
        } else {
            bend.to(next, 0.5)
        };
        let start = Knot {
            level: start.level.max(bend.level),
            ..start
        };
        let knots = (0..=24_u8).map(|step| {
            let share = f32::from(step) / 24.0;
            let knot = start.to(bend, share).to(bend.to(end, share), share);
            let (x, y) = self.wind(&knot);
            if joins {
                // Its bends end there.
                let share = share * share * share;
                return Knot { x, y, ..knot }.to(knot, share);
            }
            Knot { x, y, ..knot }
        });
        Way {
            knots: knots.collect(),
            own,
            fed,
        }
    }

    /// The place of a great river that is the closest to another one.
    fn joint(&self, knot: Knot) -> Knot {
        let far = |x: f32, y: f32| length(x - knot.x, y - knot.y);
        let points = self.great.iter().filter(|bed| !bed.old);
        points
            .flat_map(|bed| bed.points.iter())
            .min_by(|a, b| far(a.0, a.1).total_cmp(&far(b.0, b.1)))
            .filter(|(x, y, _)| far(*x, *y) < f32::from(self.parent.zoom) * 4.0)
            .map_or(knot, |(x, y, level)| Knot {
                x: *x,
                y: *y,
                level: level.min(knot.level),
                ..knot
            })
    }

    /// Rivers wind around the straight line from one cell to the next.
    fn wind(&self, knot: &Knot) -> (f32, f32) {
        let Knot {
            x, y, flow, steep, ..
        } = *knot;
        let wide = f32::from(self.parent.zoom);
        // On flat ground a river makes bends eleven times as long as it is wide. In the mountains it
        // goes straight down. Each length of bend fades into the next as the river grows.
        let long = flow.sqrt() * 27.0 / self.size;
        let large = ((long / wide - 0.5) * 4.0).clamp(0.0, 1.0);
        let flat = 1.0 / steep.mul_add(14.0, 1.0);
        let aside = (long * 0.55 * flat).min(wide * 1.1) * large;
        let bend = |purpose: u8| {
            let fine = self.anchor.smooth(x, y, wide * 0.4, purpose) * 0.16;
            let own = self.anchor.smooth(x, y, wide * 1.1, purpose);
            let own = own.mul_add(0.42, fine) * wide;
            if aside <= 0.0 {
                return own;
            }
            let (mut total, mut scale) = (0.0, wide * 0.5);
            for step in 0..6_u8 {
                let ratio = long / scale;
                let share = (2.0 - ratio.max(1.0 / ratio)).max(0.0);
                if share > 0.0 {
                    let purpose = purpose.wrapping_add(11).wrapping_add(step.wrapping_mul(2));
                    total = self
                        .anchor
                        .smooth(x, y, scale, purpose)
                        .mul_add(share, total);
                }
                scale *= 2.0;
            }
            // The small ones would only tear the banks of a large river.
            let small = (wide / long).min(1.0);
            own.mul_add((small - 1.0).mul_add(large, 1.0), total * aside)
        };
        (x + bend(56), y + bend(57))
    }

    /// Rain that each cell leaves to the rivers, in the unit of the planet.
    fn runoff(&self, x: i16, y: i16) -> f32 {
        let (u, v) = self.frame.place(f32::from(x), f32::from(y));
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
        let placed = |course: &land::Course| -> Vec<land::Point> {
            let points = course.points.iter();
            points
                .map(|(x, y, level)| {
                    let (x, y) = place.frame.cell((*x, *y));
                    (x, y, *level)
                })
                .collect()
        };
        let close = known.iter().filter(|course| {
            let mut points = course.points.iter();
            points.any(|(x, y, _)| {
                let (x, y) = place.frame.cell((*x, *y));
                x.abs().max(y.abs()) < 300.0
            })
        });
        let bed = |course: &land::Course, old| Bed {
            points: placed(course),
            flow: course.flow,
            old,
        };
        let (mut courses, mut beds) = (Vec::new(), Vec::new());
        if planet.land.surveyed() {
            courses.extend(close.map(|c| trace(&placed(c), c.flow, c.spring, self.size)));
        } else {
            let close: Vec<_> = close.collect();
            let (rivers, arms) = wander::all(&close, planet.seed, |x, y| planet.land.free(x, y));
            beds.extend(arms.iter().map(|arm| bed(arm, true)));
            beds.extend(rivers.iter().map(|river| bed(river, false)));
        }
        courses.extend(self.traced(&beds));
        let mut levels = Grid::from_fn(|x, y| Some(get(x, y)).filter(|s| s.lake).map(|s| s.height));
        self.still_arms(&beds, &mut levels, |x, y| get(x, y).sea);
        Bare {
            courses,
            beds,
            raw: Grid::from_fn(|x, y| get(x, y).height),
            sea: Grid::from_fn(|x, y| get(x, y).sea),
            lake: Grid::from_fn(|x, y| levels.get(x, y).flatten().is_some()),
            levels,
            flat: Grid::from_fn(|x, y| get(x, y).flat),
        }
    }

    /// The courses of the great rivers.
    fn traced(&self, beds: &[Bed]) -> Vec<Course> {
        let rivers = beds.iter().filter(|bed| !bed.old);
        rivers
            .map(|bed| trace(&bed.points, bed.flow, false, self.size))
            .collect()
    }

    /// Fills the old arms of the rivers with still water, except where the river has come back.
    fn still_arms(
        &self,
        beds: &[Bed],
        levels: &mut Grid<Option<f32>>,
        sea: impl Fn(i16, i16) -> bool,
    ) {
        let arms = || beds.iter().filter(|bed| bed.old);
        if arms().next().is_none() {
            return;
        }
        let close = self.banks(beds.iter().filter(|bed| !bed.old), 2);
        let old = self.banks(arms(), 0);
        for (x, y) in columns() {
            let Some((_, reach)) = old.get(x, y).flatten() else {
                continue;
            };
            if reach.away <= 0.0 && close.get(x, y).flatten().is_none() && !sea(x, y) {
                levels.set(x, y, Some(reach.level.max(0.5)));
            }
        }
    }

    /// The ground under some rivers, and up to some cells from their banks.
    fn banks<'b>(
        &self,
        beds: impl Iterator<Item = &'b Bed>,
        reach: i16,
    ) -> Grid<Option<(f32, Reach)>> {
        let mut banks = Grid::new(None);
        for bed in beds {
            // Too thin for this view.
            if bed.old && half_width(bed.flow, self.size) < 0.7 {
                continue;
            }
            let knot = |(x, y, level): land::Point| Knot {
                x,
                y,
                level,
                flow: bed.flow,
                steep: 0.0,
            };
            let points = if self.depth == 2 {
                wander::eased(&wander::eased(&bed.points))
            } else {
                bed.points.clone()
            };
            for (from, to) in points.iter().zip(points.iter().skip(1)) {
                self.dig(&mut banks, (knot(*from), knot(*to)), reach);
            }
        }
        banks
    }

    /// The ground of the wider view, with shapes that were too small for it.
    fn refine(&self) -> Bare {
        let parent = &self.parent;
        let bare = Grid::from_fn(|x, y| self.raw(x, y));
        // The new shapes go up and down around the height of each cell of the wider view, and
        // never move it.
        let raw = self.settle(&bare);
        let beds = self.great.clone();
        let mut courses: Vec<Course> = if self.depth == 1 {
            let trace = |way: &Way| {
                let points: Vec<_> = way.knots.iter().map(|k| (k.x, k.y, k.level)).collect();
                trace(&points, way.own, way.fed, self.size)
            };
            self.ways().iter().map(trace).collect()
        } else {
            Vec::new()
        };
        if self.depth == 1 {
            courses.extend(self.traced(&beds));
        }
        let near_sea = |x: i16, y: i16| {
            let (u, v) = parent.cell(x, y);
            disk(u, v, 1).any(|(u, v, _)| parent.is(|p| p.sea, (u, v)))
        };
        let in_sea = |x: i16, y: i16| parent.is(|p| p.sea, parent.cell(x, y));
        let mut sea = Grid::new(false);
        let low = |x: i16, y: i16| raw.get(x, y).is_some_and(|h| h < 0.0);
        let mut frontier: Vec<_> = columns()
            .filter(|(x, y)| {
                // From very close, all low ground beside the sea is a part of it.
                let sea = if self.depth == 2 {
                    near_sea(*x, *y)
                } else {
                    in_sea(*x, *y)
                };
                sea && low(*x, *y)
            })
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
        let mut levels = self.lakes(&sea);
        self.still_arms(&beds, &mut levels, |x, y| sea.get(x, y) == Some(true));
        Bare {
            raw,
            sea,
            lake: Grid::from_fn(|x, y| levels.get(x, y).flatten().is_some()),
            levels,
            courses,
            beds,
            flat: Grid::new(0.0),
        }
    }

    /// Takes away from each cell of the wider view what the new shapes add to its mean.
    fn settle(&self, bare: &Grid<f32>) -> Grid<f32> {
        let parent = &self.parent;
        // The cells are counted from the middle of this view: counted from that of the wider one,
        // those next to its edge would lie outside of a grid.
        let cell = |x: i16, y: i16| {
            let (u, v) = parent.cell(x, y);
            let (i, j) = parent.spot;
            (u.saturating_sub(i), v.saturating_sub(j))
        };
        let mut sums = Grid::new((0.0_f32, 0.0_f32));
        for (x, y) in columns() {
            let (u, v) = cell(x, y);
            let known = parent.read(|p| p.ground, x, y);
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
            own - extra.near(x, y, parent.zoom).clamp(-most, most)
        })
    }

    fn draw(self, place: Place) -> Scene {
        let Bare {
            raw,
            sea,
            lake,
            levels,
            courses,
            beds,
            flat,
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
        if self.depth == 2 {
            return self.settled(place, [&raw, &height], [sea, lake], &still, beds);
        }
        self.carve(&mut height, &courses, &still);
        let runoff = Grid::from_fn(|x, y| self.runoff(x, y));
        // Plants hold the ground where it rains a lot, so that rain digs less than it could.
        let force = Grid::from_fn(|x, y| runoff.get(x, y).unwrap_or(0.0).sqrt() * 1.5);
        // Real valleys are already there.
        let height = if self.depth == 0 && self.planet.land.surveyed() {
            height
        } else {
            water::erode(height, &force, &still)
        };
        let mut height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if still.get(x, y) == Some(true) {
                return own;
            }
            if self.depth == 0 {
                // The map of the planet already holds these shapes.
                return own.max(0.3);
            }
            self.bump(x, y, own)
        });
        self.carve(&mut height, &courses, &still);
        let scoured = |x: i16, y: i16| {
            let (u, v) = self.frame.place(f32::from(x), f32::from(y));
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
        let (flow, outlet, lined) = self.led(&drain, &supply, &beds, &still);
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
        let large = |x, y| self.depth > 0 || flow.get(x, y).is_some_and(|f| f >= THIN);
        let shown = Grid::from_fn(|x, y| {
            river.get(x, y) == Some(true) && large(x, y) && lined.get(x, y) == Some(false)
        });
        let stream = self.widen(&shown, &flow, &outlet);
        let stream = self.flooded(&stream, &beds, &lined);
        let ground = Grid::from_fn(|x, y| {
            if sea.get(x, y) == Some(true) {
                raw.get(x, y).unwrap_or(0.0).min(-0.5)
            } else {
                drain.filled.get(x, y).unwrap_or(0.0)
            }
        });
        let ground = self.smoothed(ground, &beds, [&lined, &still], &outlet);
        self.finish(
            place,
            ground,
            [sea, lake, river],
            &stream,
            (flow, outlet),
            (beds, lined, flat),
        )
    }

    /// The great rivers, as wide as they are, on top of the others.
    fn flooded(
        &self,
        stream: &Grid<Option<Stream>>,
        beds: &[Bed],
        lined: &Grid<bool>,
    ) -> Grid<Option<Stream>> {
        let great = self.banks(beds.iter().filter(|bed| !bed.old), 0);
        Grid::from_fn(|x, y| {
            let own = great.get(x, y).flatten().map(|(_, reach)| reach);
            let wet = own.filter(|r| r.away <= 0.0 || lined.get(x, y) == Some(true));
            let wet = wet.filter(|r| self.depth > 0 || r.stream.flow >= THIN);
            wet.map(|r| r.stream).or_else(|| stream.get(x, y).flatten())
        })
    }

    /// The great rivers never climb, not even where the ground beside them would take their water.
    fn smoothed(
        &self,
        mut ground: Grid<f32>,
        beds: &[Bed],
        [lined, still]: [&Grid<bool>; 2],
        outlet: &Grid<(i16, i16)>,
    ) -> Grid<f32> {
        let mut rivers: Vec<_> = beds.iter().filter(|bed| !bed.old).collect();
        rivers.sort_by(|a, b| a.flow.total_cmp(&b.flow));
        for bed in rivers {
            for (x, y, _) in trace(&bed.points, bed.flow, false, self.size).cells {
                let next = outlet
                    .get(x, y)
                    .filter(|_| lined.get(x, y) == Some(true))
                    .filter(|(u, v)| still.get(*u, *v) == Some(false));
                let Some((u, v)) = next else {
                    continue;
                };
                if let (Some(own), Some(below)) = (ground.get(x, y), ground.get(u, v)) {
                    ground.set(u, v, below.min(own));
                }
            }
        }
        ground
    }

    /// The water of each cell, where it goes, and the cells of the great rivers. These keep to their
    /// bends, and all other water runs down until it meets one of them.
    fn led(
        &self,
        drain: &water::Drain,
        supply: &Grid<f32>,
        beds: &[Bed],
        still: &Grid<bool>,
    ) -> (Grid<f32>, Grid<(i16, i16)>, Grid<bool>) {
        let each = self.size * self.size * WATER;
        let mut next: Grid<Option<((i16, i16), f32)>> = Grid::new(None);
        let mut rivers: Vec<_> = beds.iter().filter(|bed| !bed.old).collect();
        rivers.sort_by(|a, b| b.flow.total_cmp(&a.flow));
        for bed in rivers {
            let cells = trace(&bed.points, bed.flow, false, self.size).cells;
            let mut to: Option<(i16, i16)> = None;
            for (x, y, _) in cells.into_iter().rev() {
                let here = (x, y);
                let beside = to.filter(|(u, v)| u.abs_diff(x).max(v.abs_diff(y)) == 1);
                to = Some(here);
                if still.get(x, y) == Some(true) {
                    continue;
                }
                // The larger river keeps its way where two of them meet.
                let known = next.get(x, y).flatten();
                if known.is_none_or(|(end, _)| end == here && beside.is_some()) {
                    let flow = known.map_or(bed.flow, |(_, flow)| flow.max(bed.flow));
                    next.set(x, y, Some((beside.unwrap_or(here), flow)));
                }
            }
        }
        let lined = Grid::from_fn(|x, y| next.get(x, y).flatten().is_some());
        let gathered = drain.gathered(supply, &lined);
        let flow = Grid::from_fn(|x, y| {
            let great = next.get(x, y).flatten().map(|(_, flow)| flow);
            great.unwrap_or_else(|| gathered.get(x, y).unwrap_or(0.0) * each)
        });
        let outlet = Grid::from_fn(|x, y| {
            let great = next.get(x, y).flatten().map(|(to, _)| to);
            great.or_else(|| drain.outlet.get(x, y)).unwrap_or((x, y))
        });
        (flow, outlet, lined)
    }

    /// Small humps on dry ground.
    fn bump(&self, x: i16, y: i16, own: f32) -> f32 {
        let steep = self.parent.read(|p| p.steep, x, y).clamp(0.02, 0.3);
        let noise = self.anchor.rough(f32::from(x), f32::from(y), 9.0, 2, 34);
        let much = if self.depth == 1 { 0.4 } else { 1.0 };
        let most = steep.mul_add(2.0, 0.05) * self.size * much;
        noise.mul_add(most, own).max(0.3)
    }

    /// The closest view, where the rivers come from the wider one. Nothing here depends on the
    /// edges of the view, so that the next one goes on with the same ground.
    fn settled(
        &self,
        place: Place,
        [raw, height]: [&Grid<f32>; 2],
        [sea, lake]: [Grid<bool>; 2],
        still: &Grid<bool>,
        beds: Vec<Bed>,
    ) -> Scene {
        let mut height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if sea.get(x, y) == Some(true) {
                raw.get(x, y).unwrap_or(0.0).min(-0.5)
            } else if still.get(x, y) == Some(true) {
                own
            } else {
                self.bump(x, y, own)
            }
        });
        let mut valley: Grid<Option<(f32, Reach)>> = Grid::new(None);
        for way in self.ways() {
            for (from, to) in way.knots.iter().zip(way.knots.iter().skip(1)) {
                self.dig(&mut valley, (*from, *to), pick(VALLEYS, self.depth));
            }
        }
        let great = self.banks(
            beds.iter().filter(|bed| !bed.old),
            pick(VALLEYS, self.depth),
        );
        for (x, y) in columns() {
            let Some(own) = great.get(x, y).flatten() else {
                continue;
            };
            let known = valley.get(x, y).flatten();
            if known.is_none_or(|known| own.0 < known.0) {
                valley.set(x, y, Some(own));
            }
        }
        let wide = f32::from(pick(VALLEYS, self.depth)) + 1.0;
        for (x, y) in columns().filter(|(x, y)| still.get(*x, *y) == Some(false)) {
            let (Some((_, reach)), Some(own)) = (valley.get(x, y).flatten(), height.get(x, y))
            else {
                continue;
            };
            let share = (reach.away / wide).clamp(0.0, 1.0);
            let share = share * share * share.mul_add(-2.0, 3.0);
            height.set(x, y, (own - reach.level).mul_add(share, reach.level));
        }
        let wet = |x: i16, y: i16| {
            let reach = valley.get(x, y).flatten().map(|(_, reach)| reach);
            reach.filter(|r| r.away <= 0.0 && still.get(x, y) == Some(false))
        };
        let stream = Grid::from_fn(|x, y| wet(x, y).map(|r| r.stream));
        let river = Grid::from_fn(|x, y| wet(x, y).is_some_and(|r| r.stream.middle > 0.5));
        let flow = Grid::from_fn(|x, y| wet(x, y).map_or(0.0, |r| r.stream.flow));
        let outlet = Grid::from_fn(|x, y| (x, y));
        let lined = Grid::new(false);
        let last = (beds, lined, Grid::new(0.0));
        self.finish(
            place,
            height,
            [sea, lake, river],
            &stream,
            (flow, outlet),
            last,
        )
    }

    /// Notes the valley of a short piece of a river: how far its bank is, and how its water runs.
    fn dig(&self, valley: &mut Grid<Option<(f32, Reach)>>, (from, to): (Knot, Knot), around: i16) {
        let (east, south) = (to.x - from.x, to.y - from.y);
        let long = length(east, south).max(0.001);
        let steps = column((long * 1.2).min(200.0)).unwrap_or(0).max(1);
        for step in 0..steps {
            let knot = from.to(to, f32::from(step) / f32::from(steps));
            // A brook is never thinner than a cell.
            let half = half_width(knot.flow, self.size).clamp(0.72, 44.0);
            let reach = column(half).unwrap_or(0).saturating_add(around);
            let limit = f32::from(reach) + 257.0;
            if knot.x.abs() > limit || knot.y.abs() > limit {
                continue;
            }
            let near = |v: f32| column(v.clamp(-256.0, 255.0)).unwrap_or(0);
            let (x, y) = (near(knot.x), near(knot.y));
            let beside = (f32::from(x) - knot.x)
                .abs()
                .max((f32::from(y) - knot.y).abs());
            let more = column(beside).unwrap_or(0).saturating_add(1);
            for (u, v, _) in disk(x, y, reach.saturating_add(more)) {
                let far = length(f32::from(u) - knot.x, f32::from(v) - knot.y);
                let away = far - half;
                if away > f32::from(around) + 1.0 {
                    continue;
                }
                // The middle of the closest river decides, and the larger one where two meet.
                let rank = if away <= 0.0 { far / half - 2.0 } else { away };
                if valley
                    .get(u, v)
                    .flatten()
                    .is_none_or(|(known, _)| rank < known)
                {
                    let stream = Stream {
                        flow: knot.flow,
                        middle: (1.0 - far / half).max(0.0),
                        way: (east / long, south / long),
                    };
                    let level = knot.level;
                    valley.set(
                        u,
                        v,
                        Some((
                            rank,
                            Reach {
                                away,
                                level,
                                stream,
                            },
                        )),
                    );
                }
            }
        }
    }

    /// The lakes of the wider view, and the height of their water.
    fn lakes(&self, sea: &Grid<bool>) -> Grid<Option<f32>> {
        let parent = &self.parent;
        Grid::from_fn(|x, y| {
            let share = parent.mix(x, y, |part, u, v| part.lake.part(u, v, parent.zoom));
            if share <= 0.0 || sea.get(x, y) == Some(true) {
                return None;
            }
            let wide = f32::from(parent.zoom);
            let edge = self.anchor.rough(f32::from(x), f32::from(y), wide, 3, 58) * 0.25;
            if share + edge <= 0.5 {
                return None;
            }
            let (u, v) = parent.cell(x, y);
            let full = disk(u, v, 1)
                .filter(|(u, v, _)| parent.is(|p| p.lake, (*u, *v)))
                .filter_map(|(u, v, _)| parent.get(|p| p.ground, (u, v)))
                .max_by(f32::total_cmp)?;
            Some(full.max(0.5))
        })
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
        (flow, outlet): (Grid<f32>, Grid<(i16, i16)>),
        (beds, lined, flat): (Vec<Bed>, Grid<bool>, Grid<f32>),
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
                let (u, v) = self.frame.place(f32::from(x), f32::from(y));
                parent.parts.first().map_or(0.0, |p| soft(p.steep, u, v))
            } else {
                parent.read(|p| p.steep, x, y)
            };
            // Mud has no hills.
            let mud = flat.get(x, y).unwrap_or(0.0).mul_add(-0.95, 1.0);
            slope.min(1.0).mul_add(0.3, own * 0.7 * mud)
        });
        let wide = f32::from(parent.zoom);
        let province = Grid::from_fn(|x, y| {
            let bend = |purpose| {
                let noise = self
                    .anchor
                    .smooth(f32::from(x), f32::from(y), wide * 0.7, purpose);
                column(noise * wide * 0.6).unwrap_or(0)
            };
            if self.depth == 0 {
                let (u, v) = self.frame.place(f32::from(x), f32::from(y));
                return self.planet.province_at(u, v);
            }
            let (u, v) = parent.cell(x.saturating_add(bend(54)), y.saturating_add(bend(55)));
            let own = parent.get(|p| p.province, (u, v));
            own.unwrap_or(Province::Basin)
        });
        let brine = Grid::from_fn(|x, y| {
            if is(&sea, x, y) {
                Salt::Salty
            } else if is(&lake, x, y) {
                self.salt_of_lake(x, y)
            } else {
                let height = ground.get(x, y).unwrap_or(0.0);
                stream
                    .get(x, y)
                    .flatten()
                    .map_or(Salt::Fresh, |s| self.salt_of_river((x, y), height, s.flow))
            }
        });
        let fresh = |x, y| brine.get(x, y) == Some(Salt::Fresh);
        let shore = shores(
            |x, y| fresh(x, y) && (is(&wet, x, y) || is(&lake, x, y)),
            &ground,
        );
        let salted = shores(|x, y| !fresh(x, y), &ground);
        let coast = shores(|x, y| is(&sea, x, y), &ground);
        let broad = if self.depth == 2 {
            Grid::from_fn(|x, y| parent.read(|p| p.broad, x, y))
        } else {
            blur(&ground, 12)
        };
        Scene {
            broad,
            depth: self.depth,
            place,
            frame: self.frame,
            anchor: self.anchor,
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
            beds,
            lined,
            stream,
            brine,
            salted,
        }
    }

    /// The tile of the planet that holds a cell.
    fn tile(&self, x: i16, y: i16) -> (i16, i16) {
        let (u, v) = self.frame.place(f32::from(x), f32::from(y));
        (column(u).unwrap_or(0), column(v).unwrap_or(0))
    }

    /// A lake has the salt of the one of the planet that it is a part of.
    fn salt_of_lake(&self, x: i16, y: i16) -> Salt {
        let (u, v) = self.tile(x, y);
        disk(u, v, 1)
            .filter(|(u, v, _)| self.planet.lake.get(*u, *v) == Some(true))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map_or(Salt::Fresh, |(u, v, _)| self.planet.salt(u, v))
    }

    /// The tide pushes salt up the last kilometers of a river. A strong one keeps it out.
    fn salt_of_river(&self, (x, y): (i16, i16), height: f32, flow: f32) -> Salt {
        let (u, v) = self.tile(x, y);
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

impl Scene {
    /// The region around a tile of the planet.
    pub fn region(planet: &Planet, tile: (i16, i16)) -> Self {
        Self::piece(planet, tile, (0, 0))
    }

    /// One of the regions that lie side by side around a tile.
    pub fn piece(planet: &Planet, tile: (i16, i16), step: (i16, i16)) -> Self {
        let sea = |x, y| planet.sea.get(x, y) == Some(true);
        let ground = Grid::from_fn(|x, y| {
            if sea(x, y) {
                let bed = planet.ground.get(x, y).unwrap_or(0.0);
                ((bed + 1.8) * LEVEL).min(-150.0)
            } else {
                meters(planet.surface.get(x, y).unwrap_or(0.0)).max(4.0)
            }
        });
        let slopes = Grid::from_fn(|x, y| {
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
        let part = Part {
            ground: &ground,
            sea: &planet.sea,
            lake: &planet.lake,
            river: &planet.river,
            flow: &flow,
            outlet: &planet.outlet,
            steep: &slopes,
            province: &planet.province,
            broad: &ground,
            beds: &[],
            lined: None,
            shift: (0, 0),
            home: false,
        };
        let wide = planet.frame(tile, f32::from(zoom));
        let cells = |step: i16| step.saturating_mul(PIECE);
        let (x, y) = (cells(step.0), cells(step.1));
        let middle = wide.place(f32::from(x), f32::from(y));
        let along = |v: f32| column(v).unwrap_or(0);
        let place = Place {
            tile: (along(middle.0), along(middle.1)),
            frame: Frame { middle, ..wide },
            ..Place::default()
        };
        let east = |tile: i16| i32::from(tile).saturating_mul(i32::from(zoom));
        let draft = Draft {
            planet,
            parent: Parent {
                parts: vec![part],
                spot: place.tile,
                zoom,
            },
            depth: 0,
            size: REGION,
            anchor: Anchor {
                east: east(tile.0).saturating_add(i32::from(x)),
                south: east(tile.1).saturating_add(i32::from(y)),
                seed: planet.seed,
            },
            frame: place.frame,
            great: Vec::new(),
        };
        draft.draw(place)
    }

    /// This view, as a part of what a finer one is drawn from.
    pub fn part(&self, shift: (i16, i16)) -> Part<'_> {
        Part {
            ground: &self.ground,
            sea: &self.sea,
            lake: &self.lake,
            river: &self.river,
            flow: &self.flow,
            outlet: &self.outlet,
            steep: &self.steep,
            province: &self.province,
            broad: &self.broad,
            beds: &self.beds,
            lined: Some(&self.lined),
            shift,
            home: false,
        }
    }

    /// A closer view of the ground around one of the cells of this one.
    pub fn closer(&self, planet: &Planet, spot: (i16, i16)) -> Self {
        let place = if self.depth == 0 {
            Place {
                region: spot,
                ..self.place
            }
        } else {
            Place {
                district: spot,
                ..self.place
            }
        };
        self.zoomed(planet, place, vec![self.part((0, 0))], spot)
    }

    /// A finer view, drawn from this one and from those beside it.
    pub fn zoomed(
        &self,
        planet: &Planet,
        place: Place,
        parts: Vec<Part>,
        spot: (i16, i16),
    ) -> Self {
        let depth = self.depth.saturating_add(1);
        let zoom = pick(ZOOMS, depth);
        let (across, down) = (f32::from(spot.0), f32::from(spot.1));
        let along = |from: i32, spot: i16| {
            from.saturating_add(i32::from(spot))
                .saturating_mul(i32::from(zoom))
        };
        let step = |step: f32| step / f32::from(zoom);
        let parent = Parent { parts, spot, zoom };
        let draft = Draft {
            planet,
            great: parent.beds(),
            parent,
            depth,
            size: self.size / f32::from(zoom),
            anchor: Anchor {
                east: along(self.anchor.east, spot.0),
                south: along(self.anchor.south, spot.1),
                seed: self.anchor.seed,
            },
            frame: Frame {
                middle: self.frame.place(across, down),
                step: (step(self.frame.step.0), step(self.frame.step.1)),
            },
        };
        draft.draw(place)
    }

    /// A value of the planet at a cell.
    pub fn read(&self, grid: &Grid<f32>, x: i16, y: i16) -> f32 {
        let (u, v) = self.spot(x, y);
        soft(grid, u, v)
    }

    /// The place of a cell on the planet, in tiles.
    fn spot(&self, x: i16, y: i16) -> (f32, f32) {
        self.frame.place(f32::from(x), f32::from(y))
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
        let floes = self.anchor.rough(f32::from(x), f32::from(y), 60.0, 4, 62) * FLOES;
        let warmth = self.read(&planet.warmth, x, y);
        self.salt(x, y) && frozen(warmth + floes.clamp(-FLOES, FLOES))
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
        let blur = self.anchor.chance(x, y, 4).mul_add(4.0, -2.0);
        let (u, v) = (f32::from(x), f32::from(y));
        let height = self.ground.get(x, y).unwrap_or(0.0);
        let slope = self.slope(x, y);
        let far = |grid: &Grid<Shore>| grid.get(x, y).map_or(9_999.0, |s| s.far * self.size);
        let (fresh, sea) = (far(&self.shore), far(&self.coast));
        let salted = far(&self.salted);
        let water = self.shore.get(x, y).map_or(0.0, |s| s.height);
        // From very close, only what is near counts, so that the next view finds the same biomes.
        let span = if self.depth == 2 { 0.36 } else { 1.0 };
        // Only flat ground close to the height of the water next to it keeps its own.
        let damp = slope < 0.03
            && ((fresh < 260.0 * span && height - water < 2.5)
                || (sea < 400.0 * span && height < 3.0));
        // Water leaves the tops, gathers in the hollows, and keeps the ground wet beside it.
        let close = (1.0 - (height - water).max(0.0) / 12.0).max(0.0)
            * (1.0 - fresh / (500.0 * span)).max(0.0);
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
            } else if salted < 400.0 * span {
                Salt::Salty
            } else {
                Salt::Fresh
            },
        };
        let sand = self.anchor.smooth(u, v, 40.0, 52).mul_add(24.0, 22.0);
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
        self.suggest_near(planet, (0, 0), INNER)
    }

    /// The same, no further than some cells from a place.
    pub fn suggest_near(&self, planet: &Planet, near: (i16, i16), around: i16) -> (i16, i16) {
        let reach = self.reach();
        let score = |place: (i16, i16)| {
            let dry = self.dry(place);
            if dry <= 0.5 {
                return dry * 0.01;
            }
            let water = self.shore.get(place.0, place.1).map_or(999.0, |s| s.far);
            let away = water / f32::from(reach);
            // Out of the first plot, water is of no use.
            let limit = if self.depth == 0 { 0.9 } else { 0.5 };
            let water = if away > limit { 0.05 } else { 1.0 } / away.mul_add(away, 0.4);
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
            let away = |v: i16, near: i16| f32::from(v.saturating_sub(near));
            let middle = length(away(place.0, near.0), away(place.1, near.1))
                / (f32::from(around.max(1)) * 2.0);
            water * climb * mix * dry * (1.2 - middle)
        };
        let step = around.div_euclid(20).max(1);
        let along = |near: i16| {
            (around.saturating_neg()..=around)
                .filter(move |v| v.rem_euclid(step) == 0)
                .map(move |v| near.saturating_add(v))
                .filter(|v| v.abs() <= INNER)
        };
        along(near.1)
            .flat_map(|y| along(near.0).map(move |x| (x, y)))
            .map(|place| (score(place), place))
            .max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1)))
            .map_or(near, |(_, place)| place)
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
