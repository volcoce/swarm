//! How water spreads and runs. The planet and an area of it follow the same rules.

use super::noise::{Grid, columns};
use super::noise::{HIGH, LOW};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Height, in levels, from which the land counts as mountain. Rivers rise above it.
pub const MOUNTAIN: f32 = 3.4;
/// How many times the rivers wear the land down before it takes its final shape.
const EROSION: u8 = 4;
/// Height of the sea before and after the lowlands are flattened. The sea counts as level 0.
pub const SEA_BED: f32 = -1.6;
pub const SEA: f32 = -0.64;

pub const AROUND: [(i16, i16); 8] = [
    (0, -1),
    (1, 0),
    (0, 1),
    (-1, 0),
    (-1, -1),
    (1, -1),
    (1, 1),
    (-1, 1),
];

/// Flattens the lowlands, which keeps the lakes small, and rounds off the summits.
pub fn settle(height: f32) -> f32 {
    if height < 0.0 {
        height * 0.4
    } else if height > 5.0 {
        (height - 5.0).mul_add(0.6, 5.0)
    } else {
        height
    }
}

/// The height that settles to the given one.
pub fn unsettle(height: f32) -> f32 {
    if height < 0.0 {
        height / 0.4
    } else if height > 5.0 {
        (height - 5.0) / 0.6 + 5.0
    } else {
        height
    }
}

/// The sea spreads from the open water over all the low ground that it can reach.
pub fn flood(height: &Grid<f32>, open: impl Fn(i16, i16) -> bool) -> Grid<bool> {
    let mut sea = Grid::new(false);
    let below = |x, y, limit: f32| height.get(x, y).is_some_and(|h| h < limit);
    let mut frontier: Vec<_> = columns().filter(|(x, y)| open(*x, *y)).collect();
    while let Some((x, y)) = frontier.pop() {
        if below(x, y, SEA_BED) && sea.get(x, y) == Some(false) {
            sea.set(x, y, true);
            frontier.extend(
                AROUND
                    .iter()
                    .map(|(dx, dy)| (x.saturating_add(*dx), y.saturating_add(*dy))),
            );
        }
    }
    sea
}

/// The way that water takes to the sea or to the edge of the map.
pub struct Drain {
    /// Height once every hollow is full.
    pub filled: Grid<f32>,
    /// Rain gathered from upstream.
    pub flow: Grid<f32>,
    /// The next column downstream, or the column itself where the water leaves.
    pub outlet: Grid<(i16, i16)>,
    /// Every column, each one after the one it flows into.
    order: Vec<(i16, i16)>,
}

pub fn drain(height: &Grid<f32>, rain: &Grid<f32>, still: &Grid<bool>) -> Drain {
    let mut filled = Grid::new(-1.0_f32);
    let mut flow = Grid::new(0.0_f32);
    let mut outlet = Grid::new((0_i16, 0_i16));
    let mut order = Vec::new();
    let mut shore = BinaryHeap::new();
    // Positive floats sort like their bits.
    let raised = |x, y| height.get(x, y).map(|h| h + 64.0);
    for (x, y) in columns() {
        let inside = AROUND.iter().all(|(dx, dy)| {
            height
                .get(x.saturating_add(*dx), y.saturating_add(*dy))
                .is_some()
        }) && still.get(x, y) == Some(false);
        if let (false, Some(h)) = (inside, raised(x, y)) {
            filled.set(x, y, h);
            outlet.set(x, y, (x, y));
            shore.push(Reverse((h.to_bits(), h.to_bits(), x, y)));
        }
    }
    while let Some(Reverse((bits, _, x, y))) = shore.pop() {
        order.push((x, y));
        for (dx, dy) in AROUND {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if filled.get(u, v).is_some_and(|f| f < 0.0) {
                let bare = raised(u, v).unwrap_or(0.0);
                let h = bare.max(f32::from_bits(bits));
                filled.set(u, v, h);
                outlet.set(u, v, (x, y));
                // Across a filled hollow, the river keeps to the lowest ground.
                shore.push(Reverse((h.to_bits(), bare.to_bits(), u, v)));
            }
        }
    }
    for (x, y) in order.iter().rev().copied() {
        let fallen = rain.get(x, y).unwrap_or(0.0) / 50.0;
        let total = flow.get(x, y).unwrap_or(0.0) + fallen;
        flow.set(x, y, total);
        if let Some((u, v)) = outlet.get(x, y).filter(|o| *o != (x, y)) {
            flow.set(u, v, flow.get(u, v).unwrap_or(0.0) + total);
        }
    }
    Drain {
        filled: Grid::from_fn(|x, y| filled.get(x, y).unwrap_or(64.0) - 64.0),
        flow,
        outlet,
        order,
    }
}

impl Drain {
    /// The way of water that is known already. `filled` is its height everywhere.
    pub fn known(filled: Grid<f32>, outlet: Grid<(i16, i16)>) -> Self {
        let mut above = Grid::new(0_u8);
        let next = |at: (i16, i16)| Some(outlet.of(at)).filter(|to| *to != at);
        for to in columns().filter_map(next) {
            above.put(to, above.of(to).saturating_add(1));
        }
        let mut order: Vec<_> = columns().filter(|at| above.of(*at) == 0).collect();
        let mut done = 0_usize;
        while let Some(at) = order.get(done).copied() {
            done = done.saturating_add(1);
            if let Some(to) = next(at) {
                let left = above.of(to).saturating_sub(1);
                above.put(to, left);
                if left == 0 {
                    order.push(to);
                }
            }
        }
        order.reverse();
        Self {
            filled,
            flow: Grid::new(0.0),
            outlet,
            order,
        }
    }

    /// Every column, each one after the one it flows into.
    pub fn order(&self) -> impl DoubleEndedIterator<Item = (i16, i16)> + '_ {
        self.order.iter().copied()
    }

    /// Rain gathered from upstream, where some cells keep all the water that comes to them.
    pub fn gathered(&self, rain: &Grid<f32>, keeps: &Grid<bool>) -> Grid<f32> {
        let mut flow = Grid::new(0.0_f32);
        for (x, y) in self.order.iter().rev().copied() {
            let fallen = rain.get(x, y).unwrap_or(0.0) / 50.0;
            let total = flow.get(x, y).unwrap_or(0.0) + fallen;
            flow.set(x, y, total);
            let to = self.outlet.get(x, y).filter(|to| *to != (x, y));
            if let Some((u, v)) = to.filter(|_| keeps.get(x, y) != Some(true)) {
                flow.set(u, v, flow.get(u, v).unwrap_or(0.0) + total);
            }
        }
        flow
    }

    /// Water never slips through between two cells of a river that only touch at a corner.
    pub fn held(&self, river: &Grid<bool>) -> Grid<(i16, i16)> {
        Grid::from_fn(|x, y| {
            let (u, v) = self.outlet.get(x, y).unwrap_or((x, y));
            let corner = u != x && v != y && river.get(x, y) != Some(true);
            let sides = [(u, y), (x, v)];
            if corner && sides.iter().all(|(a, b)| river.get(*a, *b) == Some(true)) {
                (u, y)
            } else {
                (u, v)
            }
        })
    }

    /// The bed of every river, which cuts through what closes its valley instead of filling it.
    pub fn breach(&self, height: &Grid<f32>) -> Grid<f32> {
        let mut bed = height.clone();
        for (x, y) in self.order.iter().rev().copied() {
            if let (Some(own), Some((u, v))) = (bed.get(x, y), self.outlet.get(x, y)) {
                let below = bed.get(u, v).unwrap_or(own);
                bed.set(u, v, below.min(own));
            }
        }
        bed
    }

    /// Gives flat water a slope toward its outlet.
    pub fn tilted(mut self, step: f32) -> Self {
        for (x, y) in self.order.iter().copied() {
            let Some((u, v)) = self.outlet.get(x, y).filter(|o| *o != (x, y)) else {
                continue;
            };
            if let (Some(own), Some(below)) = (self.filled.get(x, y), self.filled.get(u, v)) {
                self.filled.set(x, y, own.max(below + step));
            }
        }
        self
    }
}

/// Running water digs, and digs more where there is more of it. This opens valleys through the
/// mountains and lets most hollows drain.
pub fn erode(mut height: Grid<f32>, rain: &Grid<f32>, still: &Grid<bool>) -> Grid<f32> {
    for _ in 0..EROSION {
        let drain = drain(&height, rain, still);
        for (x, y) in drain.order {
            let (Some(own), Some((u, v)), Some(flow)) = (
                height.get(x, y),
                drain.outlet.get(x, y),
                drain.flow.get(x, y),
            ) else {
                continue;
            };
            let below = height.get(u, v).unwrap_or(own);
            if own > below {
                let force = flow.sqrt() * 0.01;
                height.set(x, y, force.mul_add(below, own) / (1.0 + force));
            }
        }
        // Loose ground slides into the new valleys.
        height = Grid::from_fn(|x, y| {
            let own = height.get(x, y).unwrap_or(0.0);
            if still.get(x, y) == Some(true) {
                return own;
            }
            let near = |(dx, dy): (i16, i16)| {
                height
                    .get(x.saturating_add(dx), y.saturating_add(dy))
                    .unwrap_or(own)
            };
            let mean = AROUND.into_iter().map(near).sum::<f32>() / 8.0;
            (mean - own).mul_add(0.4, own)
        });
    }
    height
}

/// No ground stands higher than the given climb above the cell next to it.
pub fn slide(height: &mut Grid<f32>, climb: f32) {
    let mut look = |x: i16, y: i16, sides: [(i16, i16); 4]| {
        let Some(own) = height.get(x, y) else {
            return;
        };
        let most = sides.iter().filter_map(|(dx, dy)| {
            let far = if *dx != 0 && *dy != 0 { 1.414 } else { 1.0 };
            let next = height.get(x.saturating_add(*dx), y.saturating_add(*dy))?;
            Some(climb.mul_add(far, next.max(0.0)))
        });
        let most = most.fold(own, f32::min);
        height.set(x, y, most);
    };
    for (x, y) in columns() {
        look(x, y, [(-1, 0), (-1, -1), (0, -1), (1, -1)]);
    }
    for y in (LOW..=HIGH).rev() {
        for x in (LOW..=HIGH).rev() {
            look(x, y, [(1, 0), (1, 1), (0, 1), (-1, 1)]);
        }
    }
}

/// The great rivers of a planet. Each one gathers enough water, and rises on high ground, even if
/// most of its water joins it in the plains.
pub fn great_rivers(drain: &Drain, spring: f32, highland: f32) -> Grid<bool> {
    // The highest ground that each place gets water from.
    let mut top = drain.filled.clone();
    for (x, y) in drain.order.iter().rev().copied() {
        if let (Some(own), Some((u, v))) = (top.get(x, y), drain.outlet.get(x, y)) {
            let below = top.get(u, v).unwrap_or(own);
            top.set(u, v, below.max(own));
        }
    }
    let high = |grid: &Grid<f32>, x, y| grid.get(x, y).is_some_and(|h| h >= highland);
    let mut river =
        Grid::from_fn(|x, y| high(&top, x, y) && drain.flow.get(x, y).is_some_and(|f| f >= spring));
    // From where it is large enough, each river is followed up to its spring.
    for start in drain.order.iter().copied() {
        let mut here = start;
        while river.get(here.0, here.1) == Some(true) && !high(&drain.filled, here.0, here.1) {
            let above = |(dx, dy): (i16, i16)| {
                let place = (here.0.saturating_add(dx), here.1.saturating_add(dy));
                let joins = place != here && drain.outlet.get(place.0, place.1) == Some(here);
                joins.then_some(place)
            };
            let height = |place: &(i16, i16)| top.get(place.0, place.1).unwrap_or(0.0);
            let next = AROUND
                .into_iter()
                .filter_map(above)
                .max_by(|a, b| height(a).total_cmp(&height(b)));
            let wet = AROUND
                .into_iter()
                .filter_map(above)
                .any(|(u, v)| river.get(u, v) == Some(true));
            match next {
                Some((u, v)) if !wet => {
                    river.set(u, v, true);
                    here = (u, v);
                }
                _ => break,
            }
        }
    }
    river
}

/// The hollows that a river fills on its way. The others stay dry, and so do
/// those shallower than the given depth, in levels.
pub fn lakes(height: &Grid<f32>, drain: &Drain, river: &Grid<bool>, least: f32) -> Grid<bool> {
    let deep = |x, y| match (height.get(x, y), drain.filled.get(x, y)) {
        (Some(bare), Some(full)) => full - bare > least,
        _ => false,
    };
    let mut lake = Grid::new(false);
    for (x, y) in columns().filter(|(x, y)| river.get(*x, *y) == Some(true)) {
        let mut frontier = vec![(x, y)];
        while let Some((u, v)) = frontier.pop() {
            if deep(u, v) && lake.get(u, v) == Some(false) {
                lake.set(u, v, true);
                frontier.extend(
                    AROUND
                        .iter()
                        .map(|(dx, dy)| (u.saturating_add(*dx), v.saturating_add(*dy))),
                );
            }
        }
    }
    lake
}

/// The rivers and the lakes of a planet.
pub struct Waters {
    pub drain: Drain,
    pub river: Grid<bool>,
    pub lake: Grid<bool>,
    /// Lakes that no river leaves. The sun takes all their water, and the salt stays.
    pub closed: Grid<bool>,
}

/// Follows the rain to the sea, or to a lake that dries as fast as it fills.
pub fn gather(
    mut height: Grid<f32>,
    rain: &Grid<f32>,
    loss: &Grid<f32>,
    sea: &Grid<bool>,
    find: impl Fn(&Grid<f32>, &Drain) -> (Grid<bool>, Grid<bool>),
) -> Waters {
    let mut closed = Grid::new(false);
    let is = |grid: &Grid<bool>, x, y| grid.get(x, y) == Some(true);
    loop {
        let still = Grid::from_fn(|x, y| is(sea, x, y) || is(&closed, x, y));
        let drain = drain(&height, rain, &still);
        let (river, lake) = find(&height, &drain);
        let mut seen = closed.clone();
        let mut dried = false;
        for place in columns() {
            let cells = patch(&lake, &mut seen, place);
            // The lake runs over if more comes in than the air takes.
            let fed = cells
                .iter()
                .filter_map(|(x, y)| drain.flow.get(*x, *y))
                .fold(0.0, f32::max)
                * 50.0;
            let taking = |(x, y): &(i16, i16)| loss.get(*x, *y).unwrap_or(0.0);
            if cells.is_empty() || cells.iter().map(taking).sum::<f32>() <= fed {
                continue;
            }
            dried = true;
            // It shrinks to the lowest ground, until the air takes just what comes in.
            let mut cells: Vec<_> = cells
                .into_iter()
                .map(|cell| (height.get(cell.0, cell.1).unwrap_or(0.0), cell))
                .collect();
            cells.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut gone = 0.0;
            let kept: Vec<_> = cells
                .into_iter()
                .take_while(|(_, cell)| {
                    // The lowest cell always stays, even if hardly any water comes.
                    let room = gone <= 0.0 || gone < fed;
                    gone += taking(cell);
                    room
                })
                .collect();
            let surface = kept.last().map_or(0.0, |(h, _)| *h);
            for (_, (x, y)) in kept {
                height.set(x, y, surface);
                closed.set(x, y, true);
            }
        }
        // Each turn closes a lake at least, and there are not many.
        if !dried {
            return Waters {
                drain,
                river,
                lake: Grid::from_fn(|x, y| is(&lake, x, y) || is(&closed, x, y)),
                closed,
            };
        }
    }
}

/// The cells of a lake that hold together, from one of them. Each lake is given once.
pub fn patch(lake: &Grid<bool>, seen: &mut Grid<bool>, place: (i16, i16)) -> Vec<(i16, i16)> {
    let mut found = Vec::new();
    let mut frontier = vec![place];
    while let Some((x, y)) = frontier.pop() {
        if lake.get(x, y) == Some(true) && seen.get(x, y) == Some(false) {
            seen.set(x, y, true);
            found.push((x, y));
            let around = AROUND.iter();
            frontier.extend(around.map(|(u, v)| (x.saturating_add(*u), y.saturating_add(*v))));
        }
    }
    found
}
