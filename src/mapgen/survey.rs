//! Square pieces of the planet, drawn from its ground: the frame that holds them, and the rivers
//! of the Earth, which follow its true valleys.

use super::{
    land::{Course, Point, Spot, soft},
    noise::{Grid, column, columns, disk, smooth},
    planet::Planet,
    scene::{TILE, WATER},
    water::{self, AROUND},
};
use crate::region::Salt;

/// Cells of a wide view for each tile of the planet.
pub const WIDE: f32 = 16.0;
/// Cubic meters in a second that make a river worth following from one view to the next.
const RIVER: f32 = 60.0;
/// Cells between two measures of the water of a river.
const STRIDE: u8 = 6;

/// Where the cells of a view lie, in tiles of the planet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub middle: (f32, f32),
    /// Tiles from one cell to the next, across and down.
    pub step: (f32, f32),
}

impl Frame {
    pub fn place(&self, x: f32, y: f32) -> (f32, f32) {
        (
            x.mul_add(self.step.0, self.middle.0),
            y.mul_add(self.step.1, self.middle.1),
        )
    }

    /// The cell of a place.
    pub fn cell(&self, (x, y): (f32, f32)) -> (f32, f32) {
        (
            (x - self.middle.0) / self.step.0,
            (y - self.middle.1) / self.step.1,
        )
    }
}

impl Planet {
    /// Tiles of 80 km that the ground around a tile really covers, across and down. The map of the
    /// Earth is flat, and its tiles get narrow close to the poles.
    pub fn stretch(&self, y: i16) -> (f32, f32) {
        if !self.real {
            return (1.0, 1.0);
        }
        // The cosine of the latitude.
        let turn = (f32::from(y) + 0.5) * 0.006_135_923;
        let turn = turn * turn;
        let wide = turn.mul_add(
            turn.mul_add(turn.mul_add(-0.001_388_9, 0.041_666_7), -0.5),
            1.0,
        );
        // A tile is 78.3 km wide on the equator, and 39.1 km high.
        (TILE / 78_270.0 / wide.max(0.2), TILE / 39_090.0)
    }

    /// A square view around a tile, with some cells for each 80 km.
    pub fn frame(&self, tile: (i16, i16), cells: f32) -> Frame {
        let (across, down) = self.stretch(tile.1);
        Frame {
            middle: (f32::from(tile.0), f32::from(tile.1)),
            step: (across / cells, down / cells),
        }
    }

    /// The ground of a view. The water of each lake is level.
    pub fn survey(&self, frame: Frame, finest: f32) -> Grid<Spot> {
        let mut spots = Grid::from_fn(|x, y| {
            let (u, v) = frame.place(f32::from(x), f32::from(y));
            self.land.at(u, v, finest)
        });
        if self.land.surveyed() {
            let lake = Grid::from_fn(|x, y| spots.get(x, y).is_some_and(|s| s.lake));
            let mut seen = Grid::new(false);
            for place in columns() {
                let cells = water::patch(&lake, &mut seen, place);
                let height = |at: &(i16, i16)| spots.get(at.0, at.1).map(|s| s.height);
                let Some(level) = cells.iter().filter_map(height).min_by(f32::total_cmp) else {
                    continue;
                };
                for (x, y) in cells {
                    if let Some(spot) = spots.get(x, y) {
                        spots.set(
                            x,
                            y,
                            Spot {
                                height: level,
                                ..spot
                            },
                        );
                    }
                }
            }
        }
        spots
    }

    /// The rivers around a tile of the Earth, found from its true relief. The ground of other
    /// planets already holds its rivers.
    pub fn rivers(&self, tile: (i16, i16)) -> Vec<Course> {
        let frame = self.frame(tile, WIDE);
        let size = TILE / WIDE;
        let each = size * size * WATER;
        let spots = self.survey(frame, 1.0 / WIDE);
        let get = |x, y| spots.get(x, y).unwrap_or_default();
        let salty = |x: i16, y: i16| {
            let (u, v) = frame.place(f32::from(x), f32::from(y));
            let at = (column(u).unwrap_or(0), column(v).unwrap_or(0));
            self.lake.get(at.0, at.1) == Some(true) && self.salt(at.0, at.1) == Salt::Salty
        };
        let still = Grid::from_fn(|x, y| get(x, y).sea || (get(x, y).lake && salty(x, y)));
        let height = Grid::from_fn(|x, y| get(x, y).height.max(0.0));
        let mut supply = Grid::from_fn(|x, y| {
            let (u, v) = frame.place(f32::from(x), f32::from(y));
            soft(&self.runoff, u, v).max(0.05)
        });
        for course in &self.land.courses {
            let cells: Vec<_> = course
                .points
                .iter()
                .map(|(x, y, _)| frame.cell((*x, *y)))
                .collect();
            let inside = |(x, y): &(f32, f32)| x.abs() < 252.0 && y.abs() < 252.0;
            if cells.first().is_none_or(inside) {
                continue;
            }
            let Some((x, y)) = cells.iter().find(|cell| inside(cell)) else {
                continue;
            };
            // It comes in through the lowest ground close to there.
            let near = (-9..=9_i16).flat_map(|dy| (-9..=9_i16).map(move |dx| (dx, dy)));
            let (x, y) = (column(*x).unwrap_or(0), column(*y).unwrap_or(0));
            let gate = near
                .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy)))
                .filter(|(u, v)| (248..254).contains(&u.abs().max(v.abs())))
                .filter(|(u, v)| still.get(*u, *v) == Some(false))
                .filter_map(|(u, v)| Some((height.get(u, v)?, (u, v))))
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, (u, v))) = gate {
                let own = supply.get(u, v).unwrap_or(0.0);
                supply.set(u, v, course.flow.mul_add(50.0 / each, own));
            }
        }
        let drain = water::drain(&height, &supply, &still);
        let bed = drain.breach(&height);
        let flow = |at: (i16, i16)| drain.flow.get(at.0, at.1).unwrap_or(0.0) * each;
        let dry = |at: (i16, i16)| still.get(at.0, at.1) == Some(false) && !get(at.0, at.1).lake;
        let river = |at: (i16, i16)| dry(at) && flow(at) >= RIVER;
        let point = |at: (i16, i16)| {
            let level = bed.get(at.0, at.1).unwrap_or(0.0);
            let (x, y) = frame.place(f32::from(at.0), f32::from(at.1));
            // Where no valley holds it, a river winds.
            let relief = disk(at.0, at.1, 2)
                .filter_map(|(u, v, _)| height.get(u, v))
                .fold(0.0, |most: f32, h| most.max((h - level).abs()));
            let free = 1.0 / (relief * 0.04).mul_add(relief, 1.0);
            let aside = |purpose| {
                let fine = smooth(x, y, 0.22, purpose, self.seed) * 0.06;
                smooth(x, y, 0.6, purpose, self.seed).mul_add(0.12, fine) * free
            };
            (x + aside(56), y + aside(57), level)
        };
        let mut courses = Vec::new();
        for start in columns().filter(|at| river(*at)) {
            let above: Vec<_> = AROUND
                .iter()
                .map(|(dx, dy)| (start.0.saturating_add(*dx), start.1.saturating_add(*dy)))
                .filter(|at| drain.outlet.get(at.0, at.1) == Some(start) && *at != start)
                .collect();
            let joined = above.iter().filter(|at| river(**at)).count() != 1;
            let spring = above.iter().any(|at| !dry(*at));
            if !joined && !spring {
                continue;
            }
            // From a spring or from where two rivers meet, down to the next such place.
            let (mut here, mut points) = (start, vec![point(start)]);
            let (mut first, mut steps, mut water) = (spring, 0_u8, flow(start));
            while let Some(next) = drain.outlet.get(here.0, here.1).filter(|n| *n != here) {
                points.push(point(next));
                steps = steps.saturating_add(1);
                let others = AROUND
                    .iter()
                    .map(|(dx, dy)| (next.0.saturating_add(*dx), next.1.saturating_add(*dy)))
                    .filter(|at| *at != here && river(*at))
                    .any(|at| drain.outlet.get(at.0, at.1) == Some(next));
                let ends = others || !river(next);
                if ends || steps >= STRIDE {
                    let points = std::mem::replace(&mut points, vec![point(next)]);
                    courses.push(Course {
                        spring: first,
                        ..Course::new(eased(&points), water)
                    });
                    (first, steps, water) = (false, 0, flow(next));
                }
                if ends {
                    break;
                }
                here = next;
            }
        }
        courses
    }
}

/// The same way without the corners of the grid. Both ends stay.
fn eased(points: &[Point]) -> Vec<Point> {
    let mut way = points.to_vec();
    for _ in 0..2 {
        let middle = way.windows(3).filter_map(|three| {
            let [a, b, c] = three else {
                return None;
            };
            let mean = |a: f32, b: f32, c: f32| (a + c).mul_add(0.25, b * 0.5);
            Some((mean(a.0, b.0, c.0), mean(a.1, b.1, c.1), b.2))
        });
        let ends = (way.first().copied(), way.last().copied());
        let middle: Vec<_> = middle.collect();
        way = ends.0.into_iter().chain(middle).chain(ends.1).collect();
    }
    way
}
