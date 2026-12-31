//! A square piece of the planet, seen closer and closer: a region of 330 km, then a district of
//! 20 km, then the area of 1 km where the player lives. Each one takes its large forms and its
//! rivers from the one before, and adds what was too small to show there. Heights are in meters.

use super::{
    climate::{FLOES, Site, cooled, frozen},
    koppen::Year,
    noise::{Grid, chance, column, columns, disk, hash, length, rough, smooth},
    planet::{Planet, RUN},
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
const WATER: f32 = 5.2e-9;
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
/// Height that the rivers have worn down beside them, for the root of their water.
const BED: f32 = 0.35;

/// Where a view lies: the tile of the planet, then the cell of each view on the way.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub tile: (i16, i16),
    pub region: (i16, i16),
    pub district: (i16, i16),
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
    /// Cubic meters in a second.
    pub flow: Grid<f32>,
    pub outlet: Grid<(i16, i16)>,
    /// How far the ground climbs for each meter, from 0 to about 1.
    pub steep: Grid<f32>,
    pub province: Grid<Province>,
    /// Distance to the closest fresh water and to the sea, in cells, and the height of that water.
    pub shore: Grid<Shore>,
    pub coast: Grid<Shore>,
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
}

struct Draft<'a> {
    planet: &'a Planet,
    parent: Parent<'a>,
    depth: usize,
    size: f32,
    seed: u16,
}

fn pick<T: Copy + Default>(list: [T; 3], depth: usize) -> T {
    list.get(depth).copied().unwrap_or_default()
}

impl Draft<'_> {
    /// Height before the water shapes it.
    fn raw(&self, x: i16, y: i16) -> f32 {
        let (parent, seed) = (&self.parent, self.seed);
        let base = parent.read(parent.ground, x, y);
        let steep = parent.read(parent.steep, x, y);
        let (u, v) = (f32::from(x), f32::from(y));
        let wide = f32::from(parent.zoom) * 1.6;
        let layers = if self.depth == 0 { 7 } else { 4 };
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
        let climb = steep * calm * wide * self.size * 0.9;
        // Summits rarely stand more than a few kilometers above the ground around them.
        let height = shape.mul_add(climb * RELIEF / (climb + RELIEF), base);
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
                let level = |at: (i16, i16)| parent.ground.get(at.0, at.1).unwrap_or(0.0).max(0.0);
                let (high, low) = (level(from), level(to).min(level(from)));
                let (start, end) = (parent.middle(from), parent.middle(to));
                let mut cells: Vec<(i16, i16, f32)> = Vec::new();
                let steps = parent.zoom.saturating_mul(4);
                let mut outside = flag(parent.lake, from);
                for step in 0..=steps {
                    let share = f32::from(step) / f32::from(steps);
                    let along = |a: f32, b: f32| (b - a).mul_add(share, a);
                    let place = self.wind(along(start.0, end.0), along(start.1, end.1));
                    // A river leaves through the edge, but starts just inside of it. This keeps
                    // its water from turning back where the ground is flat.
                    let limit = if cells.is_empty() { 252.0 } else { 255.0 };
                    let inside = |v: f32| v.abs() < limit;
                    let cell = Some(place)
                        .filter(|(x, y)| inside(*x) && inside(*y))
                        .and_then(|(x, y)| Some((column(x)?, column(y)?)));
                    let Some((x, y)) = cell else {
                        outside |= cells.is_empty();
                        continue;
                    };
                    if cells.last().is_none_or(|(u, v, _)| (*u, *v) != (x, y)) {
                        cells.push((x, y, along(high, low)));
                    }
                }
                // The brooks above the first cell of a river are too small to be drawn on the wider
                // view, but their water is there.
                let head = self.depth > 0
                    && !AROUND.iter().any(|(dx, dy)| {
                        let above = (from.0.saturating_add(*dx), from.1.saturating_add(*dy));
                        (flag(parent.river, above) || flag(parent.lake, above))
                            && parent.outlet.get(above.0, above.1) == Some(from)
                    });
                let fed = if outside || head { flow } else { 0.0 };
                courses.push(Course { cells, fed });
            }
        }
        courses
    }

    /// Rivers wind around the straight line from one cell to the next.
    fn wind(&self, x: f32, y: f32) -> (f32, f32) {
        let wide = f32::from(self.parent.zoom);
        let bend = |purpose: u8| {
            let fine = smooth(x, y, wide * 0.4, purpose, self.seed) * 0.16;
            smooth(x, y, wide * 1.1, purpose, self.seed).mul_add(0.42, fine) * wide
        };
        (x + bend(56), y + bend(57))
    }

    /// Rain that each cell leaves to the rivers, in the unit of the planet.
    fn runoff(&self, place: Place, x: i16, y: i16) -> f32 {
        read_at(&self.planet.runoff, spot_of(place, self.depth, x, y)).max(0.05)
    }

    fn draw(self, place: Place) -> Scene {
        let parent = &self.parent;
        let raw = Grid::from_fn(|x, y| self.raw(x, y));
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
        let height = water::erode(height, &force, &still);
        let bump = self.size * 0.05;
        let mut height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if still.get(x, y) == Some(true) {
                return own;
            }
            let steep = parent.read(parent.steep, x, y).clamp(0.02, 0.3) * self.size * 2.0;
            let noise = rough(f32::from(x), f32::from(y), 9.0, 2, 34, self.seed);
            noise.mul_add(steep + bump, own).max(0.3)
        });
        self.carve(&mut height, &courses, &still);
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
        let drain = water::drain(&height, &supply, &still).tilted(self.size * TILT);
        let flow = Grid::from_fn(|x, y| drain.flow.get(x, y).unwrap_or(0.0) * each);
        let spring = pick(SPRINGS, self.depth);
        let river = Grid::from_fn(|x, y| {
            still.get(x, y) == Some(false) && flow.get(x, y).is_some_and(|f| f >= spring)
        });
        let pools = water::lakes(&height, &drain, &river, pick(LAKES, self.depth));
        let lake =
            Grid::from_fn(|x, y| lake.get(x, y) == Some(true) || pools.get(x, y) == Some(true));
        let wet = self.widen(&river, &flow);
        let ground = Grid::from_fn(|x, y| {
            if sea.get(x, y) == Some(true) {
                raw.get(x, y).unwrap_or(0.0).min(-0.5)
            } else {
                drain.filled.get(x, y).unwrap_or(0.0)
            }
        });
        self.finish(place, ground, [sea, lake, river, wet], flow, drain.outlet)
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
        let mut valley: Grid<Option<(f32, f32)>> = Grid::new(None);
        for (x, y, level) in courses.iter().flat_map(|course| &course.cells) {
            for (u, v, far) in disk(*x, *y, reach) {
                let known = valley.get(u, v).flatten();
                if known.is_none_or(|(near, low)| far < near || (far <= near && *level < low)) {
                    valley.set(u, v, Some((far, *level)));
                }
            }
        }
        for (x, y) in columns() {
            let (Some((far, river)), Some(own), Some(false)) = (
                valley.get(x, y).flatten(),
                height.get(x, y),
                still.get(x, y),
            ) else {
                continue;
            };
            let share = (far / (f32::from(reach) + 1.0)).min(1.0);
            let share = share * share * share.mul_add(-2.0, 3.0);
            // The bed lies below the banks.
            let bed = BED.mul_add(-self.size.min(4.0), river);
            let above = if far < 0.5 { bed } else { river };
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
    fn widen(&self, river: &Grid<bool>, flow: &Grid<f32>) -> Grid<bool> {
        let mut wet = river.clone();
        for (x, y) in columns().filter(|(x, y)| river.get(*x, *y) == Some(true)) {
            let half = flow.get(x, y).unwrap_or(0.0).sqrt() * 2.5 / self.size;
            let reach = (0..40_i16)
                .rev()
                .find(|r| f32::from(*r) <= half)
                .unwrap_or(0);
            for (u, v, far) in disk(x, y, reach) {
                if far <= half {
                    wet.set(u, v, true);
                }
            }
        }
        wet
    }

    fn finish(
        &self,
        place: Place,
        ground: Grid<f32>,
        [sea, lake, river, wet]: [Grid<bool>; 4],
        flow: Grid<f32>,
        outlet: Grid<(i16, i16)>,
    ) -> Scene {
        let parent = &self.parent;
        let is = |grid: &Grid<bool>, x, y| grid.get(x, y) == Some(true);
        let wet = Grid::from_fn(|x, y| is(&wet, x, y) && !is(&sea, x, y) && !is(&lake, x, y));
        let steep = Grid::from_fn(|x, y| {
            let at = |dx: i16, dy: i16| {
                let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                let own = ground.get(x, y).unwrap_or(0.0);
                ground.get(u, v).unwrap_or(own).max(0.0)
            };
            let slope = length(at(1, 0) - at(-1, 0), at(0, 1) - at(0, -1)) / (2.0 * self.size);
            // Flat ground stays flat when it is seen closer, and rough ground stays rough.
            let own = parent.read(parent.steep, x, y);
            slope.min(1.0).mul_add(0.3, own * 0.7)
        });
        let wide = f32::from(parent.zoom);
        let province = Grid::from_fn(|x, y| {
            let bend = |purpose| {
                let noise = smooth(f32::from(x), f32::from(y), wide * 0.7, purpose, self.seed);
                column(noise * wide * 0.6).unwrap_or(0)
            };
            let (u, v) = parent.cell(x.saturating_add(bend(54)), y.saturating_add(bend(55)));
            let own = parent.province.get(u, v);
            own.unwrap_or(Province::Basin)
        });
        let shore = shores(|x, y| is(&wet, x, y) || is(&lake, x, y), &ground);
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
        }
    }
}

/// Where a cell lies on the planet, in parts of a tile: 128 along its side.
fn spot_of(place: Place, depth: usize, x: i16, y: i16) -> (i16, i16) {
    let [tile, near, close] = ZOOMS;
    let along = |tile_at: i16, region: i16, district: i16, v: i16| {
        let whole = tile_at.saturating_mul(tile);
        let rest = match depth {
            0 => v,
            1 => region.saturating_add(v.div_euclid(near)),
            _ => region.saturating_add(
                district
                    .saturating_add(v.div_euclid(close))
                    .div_euclid(near),
            ),
        };
        whole.saturating_add(rest)
    };
    (
        along(place.tile.0, place.region.0, place.district.0, x),
        along(place.tile.1, place.region.1, place.district.1, y),
    )
}

fn read_at(grid: &Grid<f32>, (x, y): (i16, i16)) -> f32 {
    let [tile, ..] = ZOOMS;
    grid.near(x, y, tile)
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
        read_at(grid, spot_of(self.place, self.depth, x, y))
    }

    /// The year at a cell, at the height of its ground.
    pub fn year(&self, planet: &Planet, x: i16, y: i16) -> Year {
        let height = self.ground.get(x, y).unwrap_or(0.0).max(0.0) / LEVEL;
        // Climates never change along a straight line, and the cells of the wider view stay hidden.
        let seed = self.seed(planet);
        let bend = |purpose: u8| {
            let shift = rough(f32::from(x), f32::from(y), 70.0, 4, purpose, seed) * 34.0;
            let near = chance(x, y, purpose, seed).mul_add(16.0, -8.0);
            column(if self.depth == 0 { shift } else { shift + near }).unwrap_or(0)
        };
        let (x, y) = (x.saturating_add(bend(65)), y.saturating_add(bend(66)));
        let [summer, winter] = planet.halves(self.place.tile.1);
        Year {
            warmth: cooled(self.read(&planet.warmth, x, y), height),
            season: self.read(&planet.season, x, y),
            summer: self.read(summer, x, y),
            winter: self.read(winter, x, y),
        }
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
        let water = self.shore.get(x, y).map_or(0.0, |s| s.height);
        // Only flat ground close to the height of the water next to it keeps its own.
        let damp = slope < 0.03
            && ((fresh < 260.0 && height - water < 2.5) || (sea < 400.0 && height < 3.0));
        let soil = rough(u, v, 110.0, 3, 64, seed).mul_add(24.0, blur);
        let drain =
            (height.max(0.0) / LEVEL).mul_add(RUN, self.read(&planet.drainage, x, y)) + soil;
        let drain = slope.mul_add(120.0, drain);
        let clouds = blur.mul_add(0.02, rough(u, v, 95.0, 3, 61, seed) * 0.12);
        let close = (1.0 - fresh / 90.0).max(0.0);
        let site = Site {
            height: height / LEVEL,
            drainage: drain.max(if damp { 0.0 } else { 33.0 }),
            year: self.year(planet, x, y).watered(close.mul_add(0.3, clouds)),
            salt: if sea < 400.0 {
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
        (slope * if self.depth == 0 { 9.0 } else { 3.0 }).clamp(-0.42, 0.3)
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
        Self {
            planet,
            parent,
            depth,
            size,
            seed: seed_of(planet.seed, place),
        }
    }
}
