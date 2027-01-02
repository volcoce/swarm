//! The countries that a planet is cut into. Each one is as large as some tiles, and its rivers are
//! worked out once, in one piece, whatever part of it a map shows. Two of them only share the gates
//! where a river goes from one to the other. Their borders follow the watersheds of the planet.

use super::{
    land::{Course, Land, Point},
    noise::{Anchor, Grid, chance, column, columns, disk, length},
    planet::Planet,
    scene::{TILE, WATER},
    valley::{Cell, Country, SIZE, Way, around},
};
use std::collections::{BTreeMap, BTreeSet};

/// Cells in a tile.
pub const CELLS: f32 = 128.0;
/// Tiles along a country.
const SIDE: i16 = 3;
/// How far the valley of a great river reaches, in cells.
const VALLEY: i16 = 26;
/// Meters that the cells of a river lie below its valley.
const BED: f32 = 1.0;
/// Smallest delta, in square kilometers.
const LEAST: f32 = 40.0;

/// Which country each tile belongs to. A country goes by its middle tile.
pub struct Basins {
    home: Grid<Cell>,
    /// The tile that each one gives its water to, and that water, before the deltas.
    outlet: Grid<Cell>,
    flow: Grid<f32>,
    river: Grid<bool>,
    sea: Grid<bool>,
    /// The mouths that build a delta, and its square kilometers.
    mouths: Vec<(Cell, f32)>,
}

/// The tiles that the countries are made from.
pub struct Sources<'a> {
    pub outlet: &'a Grid<Cell>,
    pub flow: &'a Grid<f32>,
    pub river: &'a Grid<bool>,
    pub sea: &'a Grid<bool>,
    pub delta: &'a Grid<f32>,
}

impl Basins {
    pub fn of(from: &Sources) -> Self {
        let middle = |v: i16| {
            v.div_euclid(SIDE)
                .saturating_mul(SIDE)
                .saturating_add(SIDE.div_euclid(2))
        };
        let mut home = Grid::from_fn(|x, y| (middle(x), middle(y)));
        // The land of a delta lies in one country, with the sea before it.
        let mut mouths: Vec<_> = columns()
            .filter(|at| from.river.of(*at) && !from.sea.of(*at))
            .filter(|at| from.sea.of(from.outlet.of(*at)) && from.delta.of(*at) >= LEAST)
            .map(|at| (at, from.delta.of(at)))
            .collect();
        mouths.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        let mut taken = Grid::new(false);
        for (at, _) in &mouths {
            let middle = from.outlet.of(*at);
            if taken.of(*at) || taken.of(middle) {
                continue;
            }
            for dy in -1..=1_i16 {
                for dx in -1..=1_i16 {
                    let tile = (middle.0.saturating_add(dx), middle.1.saturating_add(dy));
                    if !taken.of(tile) {
                        taken.put(tile, true);
                        home.put(tile, middle);
                    }
                }
            }
        }
        Self {
            home,
            outlet: from.outlet.clone(),
            flow: from.flow.clone(),
            river: from.river.clone(),
            sea: from.sea.clone(),
            mouths,
        }
    }

    /// The countries that reach a square of tiles.
    pub fn close(&self, tile: Cell, reach: i16) -> Vec<Cell> {
        let span = reach.saturating_neg()..=reach;
        let mut all: Vec<_> = span
            .clone()
            .flat_map(|dy| span.clone().map(move |dx| (dx, dy)))
            .filter_map(|(dx, dy)| {
                self.home
                    .get(tile.0.saturating_add(dx), tile.1.saturating_add(dy))
            })
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }
}

/// A river that comes into a country or leaves it.
#[derive(Clone, Copy, Debug)]
pub struct Gate {
    /// The last cell on this side of it, or the first one.
    pub at: Cell,
    /// The cell on the other side.
    pub beyond: Cell,
    pub level: f32,
    /// Cubic meters in a second that the map of the planet gives it.
    pub flow: f32,
    /// Whether it comes in.
    pub comes: bool,
}

/// A mouth that builds a delta.
#[derive(Clone, Copy, Debug)]
pub struct Mouth {
    /// A place on its river some way before the sea.
    pub above: Cell,
    /// Cells of land to build.
    pub size: f32,
}

/// A country before its rivers.
pub struct Site {
    pub country: Country,
    pub own: Grid<bool>,
    pub sea: Grid<bool>,
    /// The water of the great lakes.
    pub lake: Grid<bool>,
    pub gates: Vec<Gate>,
    pub mouths: Vec<Mouth>,
}

/// Where a place lies among the cells of a country.
pub fn cell_of(middle: Cell, (x, y): (f32, f32)) -> Cell {
    let along = |v: f32, from: i16| {
        let before = v < f32::from(from);
        column((v - f32::from(from)) * CELLS).unwrap_or(if before { i16::MIN } else { i16::MAX })
    };
    (along(x, middle.0), along(y, middle.1))
}

/// The middle of a cell on the planet.
pub fn place_of(middle: Cell, (x, y): Cell) -> (f32, f32) {
    let along = |v: i16, from: i16| f32::from(v) / CELLS + f32::from(from);
    (along(x, middle.0), along(y, middle.1))
}

pub fn anchor(middle: Cell, seed: u16) -> Anchor {
    let along = |v: i16| i32::from(v).saturating_mul(128);
    Anchor {
        east: along(middle.0),
        south: along(middle.1),
        seed,
    }
}

impl Land {
    /// The country that a place belongs to.
    fn owner(&self, x: f32, y: f32) -> Cell {
        let (u, v) = self.stray(x, y);
        let along = |v: f32| column(v.clamp(-256.0, 255.0)).unwrap_or(0);
        let (u, v) = (along(u), along(v));
        self.basins.home.of((u, v))
    }

    /// The way of the water from each tile into the next one, near a country. Rivers keep the way
    /// that the map of the planet shows. They come first, with their number.
    fn lines(&self, middle: Cell) -> (Vec<Course>, usize) {
        let close = |x: f32, y: f32| {
            let reach = f32::from(SIDE).mul_add(0.5, 1.0);
            (x - f32::from(middle.0))
                .abs()
                .max((y - f32::from(middle.1)).abs())
                < reach
        };
        let rivers = self.courses.iter();
        let mut lines: Vec<_> = rivers
            .filter(|course| course.points.iter().any(|p| close(p.0, p.1)))
            .map(|course| Course::new(course.points.clone(), course.flow))
            .collect();
        let rivers = lines.len();
        let mut small = Vec::new();
        let basins = &self.basins;
        for (x, y, _) in disk(middle.0, middle.1, SIDE) {
            let (at, to) = ((x, y), basins.outlet.of((x, y)));
            let known = basins.river.of(at) || basins.sea.of(at) || at == to;
            if known || basins.home.of(at) == basins.home.of(to) {
                continue;
            }
            let place = |at: Cell| {
                let aside = |purpose| (chance(at.0, at.1, purpose, self.seed) - 0.5) * 0.5;
                (f32::from(at.0) + aside(82), f32::from(at.1) + aside(83))
            };
            let (from, end) = (place(at), place(to));
            let level = |p: (f32, f32)| self.bare(p.0, p.1, 0.1).height.max(1.0) * 0.8;
            let (high, low) = (level(from), level(end));
            let flow = basins.flow.of(at) * TILE * TILE * WATER;
            let points = [(from.0, from.1, high), (end.0, end.1, high.min(low))];
            small.push((at, Course::new(points.to_vec(), flow)));
        }
        // Both countries look at them in the same order.
        small.sort_by_key(|(at, _)| *at);
        lines.extend(small.into_iter().map(|(_, line)| line));
        (lines, rivers)
    }
}

/// Places along a line, half a cell from each other.
fn steps(points: &[Point]) -> impl Iterator<Item = Point> + '_ {
    points.iter().zip(points.iter().skip(1)).flat_map(|(a, b)| {
        let far = length(b.0 - a.0, b.1 - a.1) * CELLS * 2.0;
        let count = column(far.min(250.0)).unwrap_or(0).max(1);
        (0..=count).map(move |step| {
            let share = f32::from(step) / f32::from(count);
            let along = |a: f32, b: f32| (b - a).mul_add(share, a);
            (along(a.0, b.0), along(a.1, b.1), along(a.2, b.2))
        })
    })
}

/// The bottom of the valleys of the great rivers: how far it is, and its height.
fn valleys<'a>(
    middle: Cell,
    lines: impl Iterator<Item = &'a Course>,
    sea: &Grid<bool>,
) -> Grid<Option<(f32, f32)>> {
    let mut valley: Grid<Option<(f32, f32)>> = Grid::new(None);
    for line in lines {
        let mut last = None;
        for (x, y, level) in steps(&line.points) {
            let at = cell_of(middle, (x, y));
            let near = |(u, v): Cell| u.abs_diff(at.0).max(v.abs_diff(at.1)) < 3;
            if last.is_some_and(near) || at.0 == i16::MIN || at.1 == i16::MIN {
                continue;
            }
            last = Some(at);
            for (u, v, far) in disk(at.0, at.1, VALLEY) {
                let known = valley.get(u, v).flatten();
                if !sea.of((u, v)) && known.is_none_or(|(near, _)| far < near) {
                    valley.set(u, v, Some((far, level)));
                }
            }
        }
    }
    valley
}

impl Site {
    /// Makes as much water leave at each gate as the next country takes in there.
    pub fn share(&mut self, way: &Way) {
        let supply = &mut self.country.supply;
        let flow = way.gather(supply.clone());
        // The water from other countries stays as it is.
        let mut given = Grid::new(0.0);
        for gate in self.gates.iter().filter(|gate| gate.comes) {
            given.add(gate.at, gate.flow);
        }
        let given = way.gather(given);
        let mut much = Grid::new(1.0);
        for gate in self.gates.iter().filter(|gate| !gate.comes) {
            let (known, all) = (given.of(gate.at), flow.of(gate.at));
            let own = (gate.flow - known) / (all - known).max(0.01);
            much.put(gate.at, own.clamp(0.002, 400.0));
        }
        for at in &way.order {
            let next = way.out.of(*at);
            // A corner of the country that has no way out keeps its rain in the ground.
            let lost = next == *at && !self.country.ends.of(next);
            much.put(*at, if lost { 1.0e-4 } else { much.of(next) });
        }
        for gate in self.gates.iter().filter(|gate| gate.comes) {
            supply.add(gate.at, -gate.flow);
        }
        for at in &way.order {
            supply.put(*at, supply.of(*at) * much.of(*at));
        }
        for gate in self.gates.iter().filter(|gate| gate.comes) {
            supply.add(gate.at, gate.flow);
        }
    }

    /// The ground of a country, with the wide valleys that the map of the planet shows.
    pub fn of(planet: &Planet, middle: Cell) -> Self {
        let land = &planet.land;
        let spots = Grid::from_fn(|x, y| {
            let (u, v) = place_of(middle, (x, y));
            land.bare(u, v, 1.0 / CELLS)
        });
        let sea = Grid::from_fn(|x, y| spots.of((x, y)).sea);
        let own = Grid::from_fn(|x, y| {
            let (u, v) = place_of(middle, (x, y));
            land.owner(u, v) == middle
        });
        let (lines, rivers) = land.lines(middle);
        let great = lines.iter().take(rivers);
        let valley = valleys(middle, great, &sea);
        let luck = anchor(middle, planet.seed);
        let mut ground = Grid::from_fn(|x, y| {
            let spot = spots.of((x, y));
            if spot.sea {
                return spot.height;
            }
            let high = spot.height;
            let rough = luck.rough(f32::from(x), f32::from(y), 20.0, 5, 91);
            let fine = luck.chance(x, y, 92) - 0.5;
            let bumps = rough.mul_add(high.mul_add(0.12, 4.0), fine * high.mul_add(0.02, 1.0));
            if spot.lake {
                return high;
            }
            let high = high + bumps.max(high * -0.5);
            let Some((far, level)) = valley.get(x, y).flatten() else {
                return high;
            };
            let share = (1.0 - far / f32::from(VALLEY)).clamp(0.0, 1.0);
            let share = share * share * share.mul_add(-2.0, 3.0);
            let bottom = fine.mul_add(0.6, far.mul_add(0.3, level) + 0.5);
            (bottom - high).mul_add(share, high).max(0.5)
        });
        let open = Grid::from_fn(|x, y| own.of((x, y)) && !sea.of((x, y)));
        // A great lake takes in all its rivers, and gives its water to the one that leaves it.
        let mut ends = Grid::from_fn(|x, y| sea.of((x, y)) || spots.of((x, y)).lake);
        let mut supply = Grid::from_fn(|x, y| {
            let (u, v) = place_of(middle, (x, y));
            let rain = super::soft(&planet.runoff, u, v).max(0.05);
            if open.of((x, y)) {
                rain * SIZE * SIZE * WATER
            } else {
                0.0
            }
        });
        let lake = Grid::from_fn(|x, y| spots.of((x, y)).lake);
        let gates = gates(land, middle, (&lines, rivers), [&sea, &lake], &ground);
        for gate in &gates {
            if gate.comes {
                supply.add(gate.at, gate.flow);
                let own = ground.of(gate.at);
                ground.put(gate.at, own.max(gate.level));
            } else {
                ends.put(gate.at, true);
                ground.put(gate.at, gate.level - BED);
            }
        }
        // The great rivers keep to the way that the map of the planet shows.
        let mut still: Grid<bool> = Grid::new(false);
        let mut banks = Vec::new();
        for line in lines.iter().take(rivers) {
            for (at, _, level) in under(land, middle, line) {
                if open.of(at) && !ends.of(at) {
                    ground.put(at, ground.of(at).min(level - BED));
                    still.put(at, true);
                    banks.extend(around(at).map(|(side, _)| (side, level)));
                }
            }
        }
        // Their water does not find another way out.
        for (at, level) in banks {
            if open.of(at) && !ends.of(at) && !still.of(at) {
                ground.put(at, ground.of(at).max(level));
            }
        }
        let floor = Grid::from_fn(|x, y| {
            let close = valley.get(x, y).flatten().filter(|(far, _)| *far < 20.0);
            close.map_or(0.0, |(_, level)| level)
        });
        let iced = Grid::from_fn(|x, y| {
            let (u, v) = place_of(middle, (x, y));
            planet.scoured(u, v)
        });
        let mouths = mouths(land, middle, &sea);
        Self {
            lake,
            country: Country {
                ground,
                open,
                ends,
                supply,
                floor,
                still,
                iced,
                luck,
            },
            own,
            sea,
            gates,
            mouths,
        }
    }
}

/// The cells under a line, each one with its country and the height of the line there.
fn under(land: &Land, middle: Cell, line: &Course) -> Vec<(Cell, Cell, f32)> {
    let mut cells: Vec<(Cell, Cell, f32)> = Vec::new();
    for (x, y, level) in steps(&line.points) {
        let at = cell_of(middle, (x, y));
        if at.0.unsigned_abs() > 400 || at.1.unsigned_abs() > 400 {
            continue;
        }
        if cells.last().is_none_or(|(cell, ..)| *cell != at) {
            // The owner of a cell counts, and not that of the place in it.
            let (u, v) = place_of(middle, at);
            cells.push((at, land.owner(u, v), level));
        }
    }
    cells
}

/// Finds where the small waters go over from one country to the next.
struct Passes<'a> {
    land: &'a Land,
    middle: Cell,
    ground: &'a Grid<f32>,
    /// The first place on each side of the ways that were found before.
    known: Vec<(Cell, Cell)>,
}

impl Passes<'_> {
    /// The lowest way close by, as a pass between hills. Another water may take the same one, but
    /// never the other way around. `free` tells where there is none.
    fn find(&mut self, (from, to): (Cell, Cell), free: impl Fn(Cell) -> bool) -> (Cell, Cell) {
        /// Cells to look at on each side.
        const WIDE: i16 = 24;
        let owner = |at: Cell| {
            let (x, y) = place_of(self.middle, at);
            self.land.owner(x, y)
        };
        let (own, other) = (owner(from), owner(to));
        let back = |at: Cell, end: Cell| {
            let ways = self.known.iter();
            let far = |a: Cell, b: Cell| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1));
            let mut ways = ways.map(|(start, goal)| far(*goal, at).min(far(*start, end)));
            ways.any(|far| far < 5)
        };
        let near = disk(from.0, from.1, WIDE).map(|(x, y, far)| ((x, y), far));
        let near = near.filter(|(at, _)| free(*at));
        let near: BTreeMap<_, _> = near.map(|(at, far)| (at, (owner(at), far))).collect();
        let mut best = (f32::MAX, (from, to));
        for (at, (_, far)) in near.iter().filter(|(_, (home, _))| *home == own) {
            let next = around(*at).take(4).map(|(next, _)| next);
            let over = |next: &Cell| near.get(next).is_some_and(|(home, _)| *home == other);
            for next in next.filter(over) {
                let high = self.ground.of(*at).max(self.ground.of(next));
                let high = far.mul_add(0.3, high);
                if high < best.0 && !back(*at, next) {
                    best = (high, (*at, next));
                }
            }
        }
        self.known.push(best.1);
        best.1
    }
}

/// Where the rivers come into a country and leave it. Both sides find the same places.
fn gates(
    land: &Land,
    middle: Cell,
    (lines, rivers): (&[Course], usize),
    [sea, lake]: [&Grid<bool>; 2],
    ground: &Grid<f32>,
) -> Vec<Gate> {
    let close = |a: Cell, b: Cell| a.0.abs_diff(b.0).max(a.1.abs_diff(b.1)) < 2;
    // A river may come in and leave at the same cell.
    let mut found: BTreeMap<(Cell, bool), Gate> = BTreeMap::new();
    let mut great = BTreeSet::new();
    let inside = |at: Cell| {
        let (u, v) = place_of(middle, at);
        land.owner(u, v) == middle
    };
    let mut passes = Passes {
        land,
        middle,
        ground,
        known: Vec::new(),
    };
    for (line, number) in lines.iter().zip(0_usize..) {
        let mut cells = under(land, middle, line);
        if number < rivers {
            great.extend(cells.iter().map(|(at, ..)| *at));
        } else {
            // The small waters end in the first river that they come to.
            let meets = |(at, ..): &(Cell, Cell, f32)| {
                disk(at.0, at.1, 2).any(|(x, y, _)| great.contains(&(x, y)))
            };
            let end = cells.iter().position(meets);
            cells.truncate(end.unwrap_or(cells.len()));
        }
        let mut steps: Vec<(Cell, Cell, f32)> = Vec::new();
        for (before, after) in cells.iter().zip(cells.iter().skip(1)) {
            let leaves = lake.of(before.0) && !lake.of(after.0);
            if leaves && number < rivers {
                steps.push((before.0, after.0, after.2));
            }
            if before.1 == after.1 || lake.of(before.0) || lake.of(after.0) {
                continue;
            }
            // Where it only touches the other country, it stays in its own.
            let back = steps
                .last()
                .filter(|(from, _, _)| !lake.of(*from))
                .is_some_and(|(from, _, _)| close(*from, after.0));
            if back {
                steps.pop();
            } else {
                steps.push((before.0, after.0, after.2));
            }
        }
        if number >= rivers {
            // They only go over to the country of the next tile.
            steps.drain(..steps.len().saturating_sub(1));
        }
        for (mut from, mut to, mut level) in steps {
            if number >= rivers && (inside(from) || inside(to)) {
                let free = |at: Cell| {
                    let wet = sea.of(at) || lake.of(at);
                    !wet && !disk(at.0, at.1, 4).any(|(x, y, _)| great.contains(&(x, y)))
                };
                (from, to) = passes.find((from, to), free);
                level = ground.of(to);
            }
            if sea.of(from) || sea.of(to) {
                continue;
            }
            let (at, beyond, comes) = match (inside(from) && !lake.of(from), inside(to)) {
                (false, true) => (to, from, true),
                (true, false) => (from, to, false),
                _ => continue,
            };
            let gate = found.entry((at, comes)).or_insert(Gate {
                at,
                beyond,
                level,
                flow: 0.0,
                comes,
            });
            (gate.beyond, gate.level) = (beyond, level);
            gate.flow += line.flow;
        }
    }
    found.into_values().collect()
}

/// The mouths of a country that build land.
fn mouths(land: &Land, middle: Cell, sea: &Grid<bool>) -> Vec<Mouth> {
    let basins = &land.basins;
    let own = basins.mouths.iter().filter(|(tile, _)| {
        let to = basins.outlet.of(*tile);
        basins.home.of(*tile) == middle && basins.home.of(to) == middle
    });
    own.filter_map(|(tile, size)| {
        let near = |p: &Point| {
            let far = (p.0 - f32::from(tile.0))
                .abs()
                .max((p.1 - f32::from(tile.1)).abs());
            far < 0.9
        };
        let course = land
            .courses
            .iter()
            .filter(|c| c.points.first().is_some_and(near))
            .filter(|c| c.points.iter().any(|p| sea.of(cell_of(middle, (p.0, p.1)))))
            .max_by(|a, b| a.flow.total_cmp(&b.flow))?;
        let dry = course
            .points
            .iter()
            .take_while(|p| !sea.of(cell_of(middle, (p.0, p.1))));
        let dry: Vec<_> = dry.collect();
        let above = dry.get(dry.len().div_euclid(2))?;
        Some(Mouth {
            above: cell_of(middle, (above.0, above.1)),
            size: size * 1.0e6 / (SIZE * SIZE),
        })
    })
    .collect()
}
