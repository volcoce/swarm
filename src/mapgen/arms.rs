//! The beds of the large rivers, and the work of their mud since the sea came up to where it is.
//! Mud raises a river with its banks until it breaks out toward a shorter way to the sea. The new arm
//! grows or closes, each mouth builds land in front of it, and the waves smooth the coast. Arms share
//! the same cells, so they can part and meet, but never cross.

use super::{
    noise::{Anchor, Grid, columns, disk, length},
    valley::{Cell, Country, SIZE, Way, around, beside, grade, key},
    water::patch,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet, BinaryHeap},
};

/// Water of a river that keeps a bed of its own, in cubic meters in a second.
pub const RIVER: f32 = 30.0;
/// Centuries since the sea came up.
const CENTURIES: u16 = 80;
/// Arms with less water than this close, and with less than this share of the largest river.
const LEAST: f32 = 20.0;
const SHARE: f32 = 0.04;
/// Height of the banks above the water.
const BANK: f32 = 1.0;
/// How much the mud keeps close to where the delta begins.
const SPREAD: f32 = 2.0;
/// Where it is this hard to build land, no mud stays.
const WALL: f32 = 36.0;
/// How many cells from a mouth its mud settles.
const REACH: f32 = 14.0;
/// No arm breaks out over ground higher than this.
const LOW: f32 = 8.0;

/// A place and what to do there.
type Front = BinaryHeap<Reverse<(u32, Cell)>>;

pub struct Arms {
    /// Cells under a large river.
    pub bed: Grid<bool>,
    /// The next cell of each.
    pub out: Grid<Cell>,
    /// A second way, and the share of the water that takes it.
    pub side: Grid<(Cell, f32)>,
    /// The water that comes in at each cell, and all of it.
    own: Grid<f32>,
    pub flow: Grid<f32>,
    /// Height of the water.
    pub level: Grid<f32>,
    /// Meters of mud left in all these years.
    pub laid: Grid<f32>,
    /// Cells of the sea that the country may fill, and meters of water there.
    pub sea: Grid<bool>,
    may: Grid<bool>,
    /// How hard it is to build land there. It gets harder toward the next country.
    edge: Grid<f32>,
    /// The least water of an arm.
    least: f32,
    /// Where the deltas begin.
    tops: Vec<Cell>,
    luck: Anchor,
}

impl Arms {
    /// The beds of the rivers as the ages have left them.
    pub fn open(country: &Country, way: &Way, sea: &Grid<bool>, may: Grid<bool>) -> Self {
        let flow = way.gather(country.supply.clone());
        let bed = Grid::from_fn(|x, y| {
            let at = (x, y);
            country.open.of(at) && !country.ends.of(at) && flow.of(at) >= RIVER
        });
        let mut own = flow.clone();
        for at in columns().filter(|at| bed.of(*at)) {
            let next = way.out.of(at);
            if next != at {
                own.add(next, -flow.of(at));
            }
        }
        let mut arms = Self {
            bed,
            out: way.out.clone(),
            side: Grid::new(((0, 0), 0.0)),
            own,
            flow,
            level: Grid::new(0.0),
            laid: Grid::new(0.0),
            sea: sea.clone(),
            may,
            edge: Grid::new(0.0),
            least: LEAST,
            tops: Vec::new(),
            luck: country.luck,
        };
        arms.fill(country, &arms.line());
        arms
    }

    /// Where the water of a cell goes, with its shares.
    pub fn ends(&self, at: Cell) -> impl Iterator<Item = (Cell, f32)> + use<> {
        let (out, (side, share)) = (self.out.of(at), self.side.of(at));
        let forks = share > 0.0 && side != out;
        let first = (out != at).then_some((out, if forks { 1.0 - share } else { 1.0 }));
        first.into_iter().chain(forks.then_some((side, share)))
    }

    /// Every cell of the beds, each one before those that it runs into.
    pub fn line(&self) -> Vec<Cell> {
        let mut above = Grid::new(0_u8);
        for at in columns().filter(|at| self.bed.of(*at)) {
            for (next, _) in self.ends(at) {
                above.put(next, above.of(next).saturating_add(1));
            }
        }
        let first = |at: &Cell| self.bed.of(*at) && above.of(*at) == 0;
        let mut line: Vec<_> = columns().filter(first).collect();
        let mut done = 0_usize;
        while let Some(at) = line.get(done).copied() {
            done = done.saturating_add(1);
            for (next, _) in self.ends(at) {
                let left = above.of(next).saturating_sub(1);
                above.put(next, left);
                if left == 0 && self.bed.of(next) {
                    line.push(next);
                }
            }
        }
        line
    }

    /// Lets the water run through all beds. Gives them in order.
    fn run(&mut self) -> Vec<Cell> {
        let line = self.line();
        let mut flow = self.own.clone();
        for at in &line {
            for (next, share) in self.ends(*at).filter(|(next, _)| self.bed.of(*next)) {
                flow.add(next, flow.of(*at) * share);
            }
        }
        self.flow = flow;
        line
    }

    /// The water stands a little below the banks, and always falls.
    fn fill(&mut self, country: &Country, line: &[Cell]) {
        for at in line.iter().rev() {
            let high = country.ground.of(*at) - BANK;
            // Where it forks, the higher arm counts.
            let below = self.below(country, *at, f32::max);
            self.level.put(*at, high.max(below + 0.004));
        }
    }

    /// The water that a cell runs into. Where it forks, `choose` takes one of the two.
    fn below(&self, country: &Country, at: Cell, choose: fn(f32, f32) -> f32) -> f32 {
        let next = self.ends(at).map(|(next, _)| {
            if self.bed.of(next) {
                self.level.of(next)
            } else {
                country.ground.of(next).max(0.0)
            }
        });
        next.reduce(choose).unwrap_or(0.0)
    }

    /// Lets the rivers work for 8000 years. `sizes` are the places where mud comes in, and how many
    /// cells of land it can build.
    pub fn build(&mut self, country: &mut Country, mouths: &[(Cell, f32)]) {
        let largest = mouths.iter().map(|(at, _)| self.flow.of(*at));
        self.least = (largest.fold(0.0, f32::max) * SHARE).max(LEAST);
        self.tops = mouths.iter().map(|(at, _)| *at).collect();
        // No delta may end along the straight line where the next country begins.
        self.edge = Grid::from_fn(|x, y| {
            let near = [4_i16, 8, 12, 16, 20, 24].into_iter().filter(|far| {
                let step = |v: i16| v.saturating_mul(*far);
                let mut sides =
                    around((0, 0)).map(|(side, _)| beside((x, y), (step(side.0), step(side.1))));
                sides.any(|side| !self.may.of(side))
            });
            let near = f32::from(u8::try_from(near.count()).unwrap_or(0));
            let luck = self.luck.rough(f32::from(x), f32::from(y), 14.0, 2, 110);
            let wall = if near >= 5.0 { 100.0 } else { 0.0 };
            luck.mul_add(36.0, near.mul_add(12.0, -24.0)).max(wall)
        });
        let whole: f32 = mouths.iter().map(|(_, size)| size).sum();
        let first = self.land();
        let mut deep = 12.0_f32;
        let mut left = CENTURIES;
        for century in 0..CENTURIES {
            let built = self.land() - first;
            let goal = (whole - built).max(0.0) / f32::from(left);
            left = left.saturating_sub(1);
            let mud = mouths.iter().map(|(at, size)| (*at, size / whole.max(1.0)));
            let mud: Vec<_> = mud.map(|(at, share)| (at, goal * share * deep)).collect();
            let given: f32 = mud.iter().map(|(_, mud)| mud).sum();
            self.century(country, &mud, century);
            // What it takes to build a cell of land there.
            let more = self.land() - first - built;
            if more > 1.0 {
                deep = (given / more).clamp(4.0, 80.0).mul_add(0.3, deep * 0.7);
            }
        }
    }

    fn land(&self) -> f32 {
        let dry = columns().filter(|at| self.may.of(*at) && !self.sea.of(*at));
        f32::from(u16::try_from(dry.count().div_euclid(8)).unwrap_or(u16::MAX)) * 8.0
    }

    fn century(&mut self, country: &mut Country, mud: &[(Cell, f32)], century: u16) {
        self.age(century);
        let line = self.run();
        self.fill(country, &line);
        let mut load = Grid::new(0.0_f32);
        for (at, mud) in mud {
            load.add(*at, *mud);
        }
        let mut mouths = Vec::new();
        for at in &line {
            let left = self.raise(country, *at, load.of(*at));
            for (next, share) in self.ends(*at) {
                if self.bed.of(next) {
                    load.add(next, left * share);
                } else {
                    mouths.push((*at, next, left * share));
                }
            }
        }
        self.starve(&line);
        for (from, to, mud) in mouths {
            if self.bed.of(from) {
                if self.sea.of(to) && mud > 0.0 {
                    self.lobe(country, (from, to), mud, century);
                }
                self.extend(country, (from, to), century, false);
            }
        }
        self.leave(country, century);
        self.waves(country, century);
    }

    /// Arms with hardly any water close, and the river keeps to the other one.
    fn starve(&mut self, line: &[Cell]) {
        let mut gone = Grid::new(false);
        for at in line.iter().filter(|at| self.flow.of(**at) < LEAST * 0.4) {
            gone.put(*at, true);
            self.bed.put(*at, false);
        }
        for at in line {
            let (out, (side, share)) = (self.out.of(*at), self.side.of(*at));
            if share <= 0.0 {
                continue;
            }
            if gone.of(out) {
                self.out.put(*at, side);
            }
            if gone.of(out) || gone.of(side) {
                self.side.put(*at, (*at, 0.0));
            }
        }
    }

    /// New arms take more and more of the water, or less and less.
    fn age(&mut self, century: u16) {
        let luck = self
            .luck
            .with(self.luck.seed.wrapping_add(century.div_euclid(15)));
        let long = self.long(&self.line());
        for at in columns() {
            let (to, share) = self.side.of(at);
            if share <= 0.0 {
                continue;
            }
            // The water falls faster on the shorter way to the sea, and digs it out.
            let odds = (long.of(self.out.of(at)) + 4.0) / (long.of(to) + 4.0) - 1.0;
            let grows = luck.chance(at.0, at.1, 101) < odds.mul_add(1.5, 0.45);
            let share = share * if grows { 1.02 } else { 0.965 };
            let small = share < 0.1 || self.flow.of(at) * share < self.least * 2.0;
            if !self.bed.of(at) || small || to == self.out.of(at) {
                self.side.put(at, (at, 0.0));
            } else if share > 0.9 {
                self.out.put(at, to);
                self.side.put(at, (at, 0.0));
            } else {
                self.side.put(at, (to, share));
            }
        }
    }

    /// Mud lifts a bed and its banks up to the slope that the river needs. Gives what is left.
    fn raise(&mut self, country: &mut Country, at: Cell, mud: f32) -> f32 {
        if mud <= 0.0 {
            return 0.0;
        }
        let goal = grade(self.flow.of(at)).mul_add(SIZE, self.below(country, at, f32::min)) + BANK;
        let more = (goal - country.ground.of(at)).clamp(0.0, mud * 0.2);
        country.ground.add(at, more * 0.6);
        self.laid.add(at, more);
        let mut left = mud - more;
        // Floods spread the rest over the plain.
        if country.ground.of(at) < LOW * 1.5 {
            let (bank, part) = (BANK.mul_add(0.9, self.level.of(at)), mud * 0.004);
            for (next, _) in around(at).filter(|(next, _)| country.open.of(*next)) {
                let more = (bank - country.ground.of(next)).min(part).max(0.0);
                country.ground.add(next, more);
                self.laid.add(next, more);
                left -= more;
            }
        }
        left.max(0.0)
    }

    /// The bed some cells upstream.
    fn above(&self, at: Cell, steps: u8) -> Cell {
        let mut here = at;
        for _ in 0..steps {
            let comes =
                |from: &Cell| self.bed.of(*from) && self.ends(*from).any(|(next, _)| next == here);
            let from = around(here)
                .map(|(from, _)| from)
                .filter(comes)
                .max_by(|a, b| self.flow.of(*a).total_cmp(&self.flow.of(*b)));
            let Some(from) = from else {
                break;
            };
            here = from;
        }
        here
    }

    /// Where the delta around a place begins.
    fn top(&self, at: Cell) -> Option<Cell> {
        let far = |top: &&Cell| {
            let (east, south) = between(**top, at);
            length(east, south)
        };
        let tops = self.tops.iter();
        tops.min_by(|a, b| far(a).total_cmp(&far(b))).copied()
    }

    /// The way that a river takes at a place, as a length of one. In a delta, it also keeps away
    /// from where that begins.
    fn ahead(&self, at: Cell) -> (f32, f32) {
        let own = unit(between(self.above(at, 6), at));
        let out = self
            .top(at)
            .map_or((0.0, 0.0), |top| unit(between(top, at)));
        unit((out.0.mul_add(1.5, own.0), out.1.mul_add(1.5, own.1)))
    }

    /// The mud spreads around a mouth. Waves and currents carry it along the coast, so it fills the
    /// shallow bays close to where the delta begins before it builds land further out.
    fn lobe(&mut self, country: &mut Country, (from, to): (Cell, Cell), mud: f32, century: u16) {
        let (way, luck) = (
            self.ahead(from),
            self.luck.with(self.luck.seed.wrapping_add(century)),
        );
        let top = self.top(from).unwrap_or(from);
        let away = |at: Cell| {
            let (east, south) = between(top, at);
            length(east, south)
        };
        let mut seen = Grid::new(false);
        let mut list = vec![to];
        seen.put(to, true);
        let mut done = 0_usize;
        while let Some(at) = list.get(done).copied() {
            done = done.saturating_add(1);
            for (next, _) in around(at) {
                let (east, south) = between(to, next);
                let close =
                    length(east, south) < luck.chance(next.0, next.1, 111).mul_add(4.0, REACH);
                if close && self.sea.of(next) && self.may.of(next) && !seen.of(next) {
                    seen.put(next, true);
                    list.push(next);
                }
            }
        }
        let cost = |at: Cell| {
            let (east, south) = between(to, at);
            let far = length(east, south);
            let ahead = east.mul_add(way.0, south * way.1) / far.max(0.1);
            let own = luck.chance(at.0, at.1, 102).mul_add(0.6, 0.7);
            let deep = (-country.ground.of(at)).clamp(0.0, 300.0);
            let near = far * ahead.mul_add(-0.35, 1.2) * own;
            (away(at) - away(to)).mul_add(SPREAD, deep.mul_add(0.05, near + self.edge.of(at)))
        };
        let inside = list.iter().filter(|at| self.edge.of(**at) < WALL);
        let mut order: Vec<_> = inside.map(|at| (cost(*at), *at)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut left = mud;
        for (cost, at) in order {
            // Currents take the rest away.
            if left <= 0.0 || cost > 40.0 {
                break;
            }
            let (east, south) = between(to, at);
            let aside = east.mul_add(way.1, -(south * way.0)).abs().min(3.0);
            let high = self
                .luck
                .chance(at.0, at.1, 7)
                .mul_add(0.5, aside.mul_add(0.25, 0.5));
            let more = (high - country.ground.of(at)).clamp(0.0, left);
            country.ground.add(at, more);
            self.laid.add(at, more);
            left = (left - more).max(0.0);
            if country.ground.of(at) > 0.05 {
                self.dry(country, at);
            }
        }
    }

    /// A cell of the sea becomes land.
    fn dry(&mut self, country: &mut Country, at: Cell) {
        self.sea.put(at, false);
        self.out.put(at, at);
        country.open.put(at, true);
        country.ends.put(at, false);
    }

    /// Whether the water of a bed comes to a place.
    fn feeds(&self, from: Cell, goal: Cell) -> bool {
        let mut seen = BTreeSet::new();
        let mut list = vec![from];
        while let Some(at) = list.pop() {
            if at == goal {
                return true;
            }
            if self.bed.of(at) && seen.insert(at) {
                list.extend(self.ends(at).map(|(next, _)| next));
            }
        }
        false
    }

    /// Whether a step between two cells would cross a river at a corner.
    fn crosses(&self, at: Cell, next: Cell) -> bool {
        next.0 != at.0
            && next.1 != at.1
            && self.bed.of((next.0, at.1))
            && self.bed.of((at.0, next.1))
    }

    /// Whether another river runs close by.
    fn crowded(&self, from: Cell, at: Cell) -> bool {
        let gap = from.0.abs_diff(at.0).max(from.1.abs_diff(at.1));
        [3, 7].into_iter().any(|far: i16| {
            let step = |v: i16| v.saturating_mul(far);
            let mut sides = around((0, 0)).map(|((x, y), _)| beside(at, (step(x), step(y))));
            gap > far.unsigned_abs() && sides.any(|side| self.bed.of(side))
        })
    }

    /// The way of an arm over low ground from a bed to the sea, or to a river that does not come from
    /// there.
    fn seek(
        &self,
        country: &Country,
        (from, first): (Cell, Cell),
        century: u16,
        (joins, most, top): (bool, f32, f32),
    ) -> Option<Vec<Cell>> {
        let (way, top_of) = (self.ahead(from), self.top(from));
        let luck = self
            .luck
            .with(self.luck.seed.wrapping_add(century.div_euclid(8)));
        let mut known: BTreeMap<Cell, (f32, Cell)> = BTreeMap::from([(first, (0.0, from))]);
        let mut front = Front::from([Reverse((key(0.0), first))]);
        while let Some(Reverse((_, at))) = front.pop() {
            let cost = known.get(&at)?.0;
            if cost > most {
                return None;
            }
            if self.sea.of(at) || self.bed.of(at) {
                let mut way = vec![at];
                let mut here = at;
                while here != first {
                    here = known.get(&here)?.1;
                    way.push(here);
                }
                way.reverse();
                return Some(way);
            }
            for (next, far) in around(at) {
                let low = self.sea.of(next) || (country.open.of(next) && !country.ends.of(next));
                let high = country.ground.of(next);
                // No arm joins a river that runs higher up.
                let over = self.level.of(next) > self.level.of(from).max(4.0) + 1.0;
                let taken = self.bed.of(next) && (!joins || over || self.feeds(next, first));
                if !low || high > top || taken || next == from || self.crosses(at, next) {
                    continue;
                }
                let (east, south) = between(from, next);
                let ahead = east.mul_add(way.0, south * way.1) / length(east, south).max(0.5);
                let own = luck.chance(next.0, next.1, 103).mul_add(0.6, 0.7);
                let wet = if self.bed.of(next) {
                    4.0
                } else if self.crowded(from, next) {
                    2.6
                } else {
                    1.0
                };
                let climb = high.max(0.0).mul_add(0.1, 1.0);
                // The plain falls away from where the delta begins.
                let back = top_of.map_or(1.0, |top| {
                    let (out, step) = (unit(between(top, at)), unit(between(at, next)));
                    out.0.mul_add(step.0, out.1 * step.1).mul_add(-0.8, 1.8)
                });
                let step = far * own * climb * ahead.mul_add(-0.3, 1.3) * wet * back;
                if known.get(&next).is_none_or(|(best, _)| cost + step < *best) {
                    known.insert(next, (cost + step, at));
                    front.push(Reverse((key(cost + step), next)));
                }
            }
        }
        None
    }

    fn lay(&mut self, way: &[Cell]) {
        for (at, next) in way.iter().zip(way.iter().skip(1)) {
            self.bed.put(*at, true);
            self.out.put(*at, *next);
            self.side.put(*at, (*at, 0.0));
            self.own.put(*at, 0.0);
        }
    }

    /// Leads a river on through the land that it has built.
    fn extend(&mut self, country: &Country, (from, to): (Cell, Cell), century: u16, far: bool) {
        if self.sea.of(to) || self.bed.of(to) || country.ends.of(to) {
            return;
        }
        // At the end, no river may stop before the sea.
        let most = if far {
            (true, 4_000.0, f32::MAX)
        } else {
            (true, 60.0, LOW)
        };
        let way = self.seek(country, (from, to), century, most);
        // Other beds may already end at one of these places.
        let back = |way: &Vec<Cell>| {
            let last = way.last().copied().unwrap_or(from);
            let mut inner = way.iter().take(way.len().saturating_sub(1));
            inner.any(|at| self.feeds(last, *at))
        };
        if let Some(way) = way.filter(|way| !back(way)) {
            self.lay(&way);
        } else if let Some((other, _)) = self.ends(from).find(|(next, _)| *next != to) {
            self.out.put(from, other);
            self.side.put(from, (from, 0.0));
        }
    }

    /// How far it is from each cell of the beds to the sea, in cells.
    fn long(&self, line: &[Cell]) -> Grid<f32> {
        let mut long = Grid::new(0.0_f32);
        for at in line.iter().rev() {
            let next = self.ends(*at).map(|(next, _)| long.of(next));
            long.put(*at, next.reduce(f32::min).unwrap_or(0.0) + 1.2);
        }
        long
    }

    /// A river breaks out of its banks where the way to the sea is much shorter.
    fn leave(&mut self, country: &Country, century: u16) {
        let luck = self.luck.with(self.luck.seed.wrapping_add(century));
        if luck.chance(0, 0, 104) > 0.7 {
            return;
        }
        let line = self.line();
        let long = self.long(&line);
        let may = |at: &&Cell| {
            let low = country.ground.of(**at) < LOW && self.level.of(**at) < LOW - 2.0;
            // Two forks are never close to each other.
            let mut near = disk(at.0, at.1, 9);
            let free =
                self.laid.of(**at) > 0.8 && near.all(|(x, y, _)| self.side.of((x, y)).1 <= 0.0);
            low && free && self.flow.of(**at) > self.least * 3.0 && long.of(**at) > 6.0
        };
        let order = |at: &Cell| luck.chance(at.0, at.1, 105) / (self.laid.of(*at) + 0.3).min(3.0);
        let mut tries: Vec<_> = line.iter().filter(may).map(|at| (order(at), *at)).collect();
        tries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, at) in tries.into_iter().take(10) {
            let onward = between(at, self.out.of(at));
            let ways = around(at).filter_map(|(next, _)| {
                let (east, south) = between(at, next);
                let back = east.mul_add(onward.0, south * onward.1) > 0.0;
                let taken = self.bed.of(next) || self.sea.of(next) || self.crosses(at, next);
                let high = country.ground.of(next) > LOW || !country.open.of(next);
                if back || taken || high || country.ends.of(next) {
                    return None;
                }
                self.seek(
                    country,
                    (at, next),
                    century,
                    (false, long.of(at) * 1.1, LOW),
                )
            });
            let Some(way) = ways.min_by_key(Vec::len) else {
                continue;
            };
            let far = f32::from(u16::try_from(way.len()).unwrap_or(u16::MAX));
            if let Some(first) = way.first().filter(|_| far < long.of(at) * 0.85) {
                self.side.put(at, (*first, 0.35));
                self.lay(&way);
                return;
            }
        }
    }

    /// The share of the sea around a cell.
    fn exposed(&self, at: Cell) -> f32 {
        let (mut wet, mut all) = (0.0, 0.0);
        for (x, y, _) in disk(at.0, at.1, 4) {
            all += 1.0;
            if self.sea.of((x, y)) {
                wet += 1.0;
            }
        }
        wet / all
    }

    /// The waves take the mud from the points of the coast and lay it in its bays.
    fn waves(&mut self, country: &mut Country, century: u16) {
        let luck = self.luck.with(self.luck.seed.wrapping_add(century));
        let coast = |arms: &Self, at: Cell, sea: bool| {
            around(at).take(4).any(|(next, _)| arms.sea.of(next) == sea)
        };
        let points: Vec<_> = columns()
            .filter(|at| !self.sea.of(*at) && self.may.of(*at) && self.laid.of(*at) >= 1.0)
            .filter(|at| country.ground.of(*at) < 4.0 && coast(self, *at, true))
            .filter(|at| {
                let share = (self.exposed(*at) - 0.6) * 5.0;
                luck.chance(at.0, at.1, 106) < share
            })
            .collect();
        for at in &points {
            self.drown(country, *at);
        }
        for at in points {
            let bay = disk(at.0, at.1, 9)
                .map(|(x, y, _)| (x, y))
                .filter(|to| self.sea.of(*to) && self.edge.of(*to) < WALL)
                .filter(|to| country.ground.of(*to) > -25.0 && coast(self, *to, false))
                .map(|to| (self.exposed(to), to))
                .filter(|(share, _)| *share < 0.5)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if let Some((_, to)) = bay {
                country.ground.add(to, 5.0);
                self.laid.add(to, 5.0);
                if country.ground.of(to) > 0.0 {
                    country.ground.put(to, 0.8);
                    self.dry(country, to);
                }
            }
        }
    }

    /// Closes an arm that other ones have shut in, up to the place where it has left its river.
    fn choke(&mut self, end: Cell) {
        let (mut list, mut gone, mut forks) = (vec![end], BTreeSet::new(), Vec::new());
        while let Some(at) = list.pop() {
            if !gone.insert(at) {
                continue;
            }
            let comes =
                |from: &Cell| self.bed.of(*from) && self.ends(*from).any(|(to, _)| to == at);
            for from in around(at).map(|(from, _)| from).filter(comes) {
                match self.ends(from).find(|(to, _)| *to != at) {
                    Some((other, _)) => forks.push((from, other)),
                    None => list.push(from),
                }
            }
        }
        // Without such a place, the river has to end there.
        if forks.is_empty() {
            return;
        }
        for at in &gone {
            self.bed.put(*at, false);
        }
        for (from, other) in forks {
            self.out.put(from, other);
            self.side.put(from, (from, 0.0));
        }
    }

    /// Mud fills most of the small pools that the land has shut in.
    fn silt(&mut self, country: &mut Country) {
        /// Cells of the largest one.
        const MOST: usize = 14;
        let pools = Grid::from_fn(|x, y| self.sea.of((x, y)));
        let mut known = Grid::new(false);
        for at in columns().filter(|at| pools.of(*at)) {
            let pool = patch(&pools, &mut known, at);
            let stays = pool.len() > 3 && self.luck.chance(at.0, at.1, 109) < 0.2;
            let inside = pool.iter().all(|at| self.may.of(*at));
            if pool.is_empty() || pool.len() > MOST || stays || !inside {
                continue;
            }
            for at in pool {
                country.ground.put(at, 0.8);
                self.laid.add(at, 3.0);
                self.dry(country, at);
            }
        }
    }

    /// Takes single cells of land and water off the coast that the mud has built.
    fn smooth(&mut self, country: &mut Country) {
        for _ in 0..3 {
            let wet = |at: Cell| around(at).filter(|(next, _)| self.sea.of(*next)).count();
            let odd = |at: &Cell| {
                let mine = self.edge.of(*at) < WALL;
                let shallow = country.ground.of(*at) > -60.0;
                let point = !self.bed.of(*at) && self.laid.of(*at) >= 1.0 && wet(*at) >= 5;
                let hole = shallow && wet(*at) <= 3 && self.muddy(*at);
                mine && if self.sea.of(*at) { hole } else { point }
            };
            let odd: Vec<_> = columns().filter(odd).collect();
            for at in odd {
                if self.sea.of(at) {
                    country.ground.put(at, 0.8);
                    self.laid.add(at, 3.0);
                    self.dry(country, at);
                } else {
                    self.drown(country, at);
                }
            }
        }
    }

    /// Whether the land beside a place is made of mud.
    fn muddy(&self, at: Cell) -> bool {
        around(at).any(|(next, _)| self.laid.of(next) >= 1.0 && !self.sea.of(next))
    }

    /// The sea takes a cell of land.
    fn drown(&mut self, country: &mut Country, at: Cell) {
        self.sea.put(at, true);
        self.bed.put(at, false);
        self.out.put(at, at);
        self.side.put(at, (at, 0.0));
        country.ground.put(at, -4.0);
        country.open.put(at, false);
        country.ends.put(at, true);
    }

    /// Brings every river to the sea, and lifts the plains beside those that have laid down mud.
    pub fn close(&mut self, country: &mut Country) {
        self.smooth(country);
        self.silt(country);
        for round in 0..3 {
            for at in self.line() {
                let ends: Vec<_> = self.ends(at).collect();
                for (next, _) in ends {
                    self.extend(country, (at, next), CENTURIES, round == 2);
                }
            }
        }
        let line = self.line();
        let stuck = |at: &&Cell| {
            let dry = |to: Cell| !self.bed.of(to) && !self.sea.of(to) && !country.ends.of(to);
            self.ends(**at).any(|(to, _)| dry(to))
        };
        let stuck: Vec<_> = line.iter().filter(stuck).copied().collect();
        for at in stuck {
            self.choke(at);
        }
        // No bed stays without water.
        let line = self.run();
        self.starve(&line);
        let line = self.run();
        self.fill(country, &line);
        for at in line.iter().filter(|at| self.laid.of(**at) > 0.0) {
            for (x, y, far) in disk(at.0, at.1, 4) {
                let to = (x, y);
                if country.open.of(to) && !country.ends.of(to) && !self.bed.of(to) {
                    let bank = far.mul_add(-0.12, self.level.of(*at) + BANK);
                    let own = country.ground.of(to);
                    country.ground.put(to, own.max(bank));
                }
            }
        }
    }
}

/// The same way with a length of one.
fn unit((east, south): (f32, f32)) -> (f32, f32) {
    let far = length(east, south).max(0.1);
    (east / far, south / far)
}

/// The steps from a cell to another one, east and south.
pub fn between(from: Cell, to: Cell) -> (f32, f32) {
    (
        f32::from(to.0.saturating_sub(from.0)),
        f32::from(to.1.saturating_sub(from.1)),
    )
}
