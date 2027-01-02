//! The small rivers of a region, as lines. They are found once, from the ground of the whole
//! region, and all closer views draw these same lines. So none of them stops at the edge of a view,
//! and each one runs until it reaches still water, a larger river or the end of the region.

use super::{
    noise::{Anchor, Grid, columns},
    scene::REGION,
    wander::{Bed, Knot, Near, Web, onward, tied, unlooped},
    water::AROUND,
};

/// Water in a second that makes a stream.
const SPRING: f32 = 0.25;

/// The most meters from an old arm to its river.
const FAR: f32 = REGION * 2.5;

type Cell = (i16, i16);

/// A region with its great rivers, and how the water runs over it.
pub struct Streams<'a> {
    pub flow: &'a Grid<f32>,
    pub outlet: &'a Grid<Cell>,
    pub level: &'a Grid<f32>,
    /// Lakes and the sea.
    pub still: &'a Grid<bool>,
    /// The ground that the great rivers cover, and a little more.
    pub great: &'a Grid<bool>,
    pub steep: &'a Grid<f32>,
    pub anchor: Anchor,
}

impl Streams<'_> {
    fn is(&self, at: Cell) -> bool {
        self.flow.get(at.0, at.1).is_some_and(|flow| flow >= SPRING)
            && self.still.get(at.0, at.1) == Some(false)
            && self.great.get(at.0, at.1) == Some(false)
    }

    fn next(&self, at: Cell) -> Option<Cell> {
        self.outlet.get(at.0, at.1).filter(|to| *to != at)
    }

    fn water(&self, at: Cell) -> f32 {
        self.flow.get(at.0, at.1).unwrap_or(0.0)
    }

    fn height(&self, at: Cell) -> f32 {
        self.level.get(at.0, at.1).unwrap_or(0.0).max(0.0)
    }

    /// The largest stream that comes into a cell, and whether there are others.
    fn above(&self, at: Cell) -> (Option<Cell>, bool) {
        let all = AROUND
            .iter()
            .map(|(dx, dy)| (at.0.saturating_add(*dx), at.1.saturating_add(*dy)))
            .filter(|from| self.is(*from) && self.next(*from) == Some(at));
        let main = all.clone().max_by(|a, b| {
            let water = self.water(*a).total_cmp(&self.water(*b));
            water.then(a.cmp(b))
        });
        (main, all.count() > 1)
    }

    /// A place in a cell. The steps of the grid do not show.
    fn knot(&self, at: Cell) -> Knot {
        let own = |(x, y): Cell| (f32::from(x), f32::from(y));
        let here = own(at);
        let (x, y) = if self.is(at) {
            let before = self.above(at).0.map_or(here, own);
            let after = self.next(at).map_or(here, own);
            let mean = |a: f32, b: f32, c: f32| (a + c).mul_add(0.25, b * 0.5);
            (
                mean(before.0, here.0, after.0),
                mean(before.1, here.1, after.1),
            )
        } else {
            here
        };
        let steep = self.steep.get(at.0, at.1).unwrap_or(0.0);
        Knot {
            x,
            y,
            level: self.height(at),
            flow: self.water(at),
            loose: 1.0 / steep.mul_add(14.0, 1.0),
        }
    }

    /// From the middle of the way to a cell up to the middle of the way out of it.
    fn through(before: Knot, here: Knot, after: Knot, share: f32) -> Knot {
        let (from, to) = (before.to(here, 0.5), here.to(after, 0.5));
        let bent = from.to(here, share).to(here.to(to, share), share);
        // The water of the rivers that meet there only comes in from its middle.
        let (level, flow) = if share < 0.5 {
            let (from, part) = (from.level.max(here.level), share * 2.0);
            ((here.level - from).mul_add(part, from), before.flow)
        } else {
            let part = share.mul_add(2.0, -1.0);
            (
                (to.level.min(here.level) - here.level).mul_add(part, here.level),
                (here.flow - before.flow).mul_add(part, before.flow),
            )
        };
        Knot {
            level,
            flow,
            ..bent
        }
    }

    /// The end of a stream that comes into a larger one in the middle of a cell, along its current.
    fn meeting(&self, last: Knot, at: Cell, main: Cell) -> Vec<Knot> {
        let (here, above) = (self.knot(at), self.knot(main));
        let after = self.next(at).map_or(here, |next| self.knot(next));
        let joint = Self::through(above, here, after, 0.5);
        let (from, to) = (above.to(here, 0.5), here.to(after, 0.5));
        let far = from.far(to).max(0.001);
        let way = ((to.x - from.x) / far, (to.y - from.y) / far);
        let start = last.to(here, 0.5);
        let hand = start.far(joint) * 0.45;
        let bend = Knot {
            x: way.0.mul_add(-hand, joint.x),
            y: way.1.mul_add(-hand, joint.y),
            ..joint
        };
        let first = start.to(here, 0.5);
        (1..=6_u8)
            .map(|step| {
                let share = f32::from(step) / 6.0;
                let (a, b, c) = (
                    start.to(first, share),
                    first.to(bend, share),
                    bend.to(joint, share),
                );
                let level = start.level.max(joint.level);
                Knot {
                    level: (joint.level - level).mul_add(share, level),
                    flow: last.flow,
                    ..a.to(b, share).to(b.to(c, share), share)
                }
            })
            .collect()
    }

    /// The way of a stream from its spring. Where it comes to a great river, tells how many meters
    /// away that may lie.
    fn follow(&self, spring: Cell) -> (Vec<Knot>, Option<f32>) {
        let first = self.knot(spring);
        let mut before = Knot {
            flow: first.flow * 0.3,
            ..first
        };
        let (mut here, mut points) = (spring, Vec::new());
        loop {
            let own = self.knot(here);
            let Some(next) = self.next(here) else {
                points.push(own);
                return (points, None);
            };
            let after = self.knot(next);
            let meets = self.above(here).1;
            for step in 0..4_u8 {
                let share = f32::from(step) / 4.0;
                let knot = Self::through(before, own, after, share);
                let loose = if meets && step == 2 { 0.0 } else { knot.loose };
                points.push(Knot { loose, ..knot });
            }
            if !self.is(next) {
                let level = after.level.min(own.level);
                let end = Knot {
                    level,
                    flow: own.flow,
                    ..after
                };
                points.extend([own.to(end, 0.5), end]);
                let joins = self.great.get(next.0, next.1) == Some(true);
                return (points, joins.then_some(FAR));
            }
            if let Some(main) = self.above(next).0.filter(|main| *main != here) {
                points.extend(self.meeting(own, next, main));
                if let Some(last) = points.last_mut() {
                    last.loose = 0.0;
                }
                // The other one may come into a great river before that.
                let soon = (0..3).try_fold(next, |at, _| self.next(at).filter(|at| self.is(*at)));
                let joins = soon.is_none();
                return (points, joins.then_some(REGION * 1.5));
            }
            (before, here) = (own, next);
        }
    }

    /// Streams wind a little everywhere, in the same way for all those that meet.
    fn wound(&self, knot: Knot) -> Knot {
        let aside = |purpose: u8| {
            let fine = self
                .anchor
                .smooth(knot.x, knot.y, 0.9, purpose.wrapping_add(2))
                * 0.12;
            self.anchor
                .smooth(knot.x, knot.y, 2.3, purpose)
                .mul_add(0.4, fine)
        };
        Knot {
            x: knot.x + aside(56),
            y: knot.y + aside(57),
            ..knot
        }
    }

    /// All of them. They end in the great rivers that are given.
    pub fn lines(&self, great: &[Bed]) -> Vec<Bed> {
        let mut near = Near::new(0.4, REGION);
        for (number, bed) in great.iter().enumerate().filter(|(_, bed)| !bed.old) {
            near.add(number, bed);
        }
        let mut old = Near::new(0.4, REGION);
        for (number, bed) in great
            .iter()
            .enumerate()
            .filter(|(_, bed)| bed.old && bed.isle.is_none())
        {
            old.add(number, bed);
        }
        let mut ways: Vec<_> = columns()
            .filter(|at| self.is(*at) && self.above(*at).0.is_none())
            .map(|spring| {
                let (points, joins) = self.follow(spring);
                let mut points: Vec<_> = points.into_iter().map(|k| self.wound(k)).collect();
                fed(&mut points, great);
                (points, joins)
            })
            .collect();
        // What an old arm takes in does not go on behind it.
        let mut dry = Vec::new();
        for (points, joins) in &mut ways {
            if let Some(way) = emptied(points, great, &near, &old) {
                let before = std::mem::replace(points, way);
                dry.push(Dry {
                    before,
                    now: points.clone(),
                    joins: *joins,
                });
            } else if let Some(reach) = *joins {
                *points = enter(std::mem::take(points), great, &near, reach);
            }
        }
        for (points, _) in &mut ways {
            let Some(Dry { joins, .. }) = go_on(points, &dry) else {
                continue;
            };
            if let Some(way) = emptied(points, great, &near, &old) {
                *points = way;
            } else if let Some(reach) = *joins {
                *points = enter(std::mem::take(points), great, &near, reach);
            }
        }
        let ways = ways.into_iter().map(|(points, _)| points).collect();
        met(ways, great)
            .into_iter()
            .map(|mut points| {
                calm(&mut points);
                let flow = points.iter().map(|k| k.flow).fold(0.0, f32::max);
                Bed {
                    points,
                    flow,
                    old: false,
                    isle: None,
                }
            })
            .collect()
    }
}

/// No stream runs over a larger one: it ends there. What lies behind that place goes on as another
/// stream, since others may come into it. A short rest is left out.
fn met(mut ways: Vec<Vec<Knot>>, great: &[Bed]) -> Vec<Vec<Knot>> {
    /// Cells that may be missing from its end.
    const MOST: f32 = 8.0;
    let large = |way: &[Knot]| way.iter().map(|knot| knot.flow).fold(0.0, f32::max);
    // The largest is the last one.
    ways.sort_by(|a, b| large(a).total_cmp(&large(b)));
    let mut web = Web::new(1.0);
    for bed in great.iter().filter(|bed| !bed.old) {
        web.add(0, &bed.points);
    }
    let mut done = Vec::new();
    while let Some(mut way) = ways.pop() {
        unlooped(&mut way);
        let number = done.len().saturating_add(1);
        if let Some((place, end)) = web.touch(number, &way) {
            let rest = way.split_off(place.saturating_add(1));
            way.push(end);
            let long: f32 = rest
                .iter()
                .zip(rest.iter().skip(1))
                .map(|(a, b)| a.far(*b))
                .sum();
            if long >= MOST {
                ways.push(rest);
            }
        }
        web.add(number, &way);
        done.push(way);
    }
    done
}

/// Some rivers go on as a stream in the next country. That one starts where the river ends.
fn fed(points: &mut Vec<Knot>, great: &[Bed]) {
    /// Water of a stream that does not come from a spring.
    const LARGE: f32 = 5.0;
    let Some(first) = points.first().copied() else {
        return;
    };
    if points.get(8).is_none_or(|knot| knot.flow < LARGE) {
        return;
    }
    let ends = great.iter().filter(|bed| !bed.old);
    let ends = ends.filter_map(|bed| bed.points.last());
    let close = ends.map(|end| (end.far(first), *end));
    let close = close.min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, end)) = close.filter(|(far, _)| *far < 4.0) {
        let rest = points.split_off(2.min(points.len()));
        let level = rest.first().map_or(0.0, |next| next.level);
        *points = vec![Knot {
            flow: first.flow,
            level: end.level.max(level),
            ..end
        }];
        points.extend(rest);
    }
}

/// A stream that an old arm has taken in, with the way that it had before.
struct Dry {
    before: Vec<Knot>,
    now: Vec<Knot>,
    /// How far away the great river was that it came to then.
    joins: Option<f32>,
}

/// A stream that comes to an old arm of a river ends in it. The arm gives its water to the river at
/// the end that lies the closest to it.
fn emptied(points: &[Knot], great: &[Bed], near: &Near, old: &Near) -> Option<Vec<Knot>> {
    let mut all = points.iter().enumerate();
    let (at, (arm, place)) = all.find_map(|(at, k)| Some((at, old.met(great, k, 0.0)?)))?;
    let arm = &great.get(arm)?.points;
    let gap = |end: Option<&Knot>| {
        let end = end?;
        let (river, place) = near.met(great, end, FAR)?;
        Some(great.get(river)?.points.get(place)?.far(*end))
    };
    let (start, end) = (gap(arm.first()), gap(arm.last()));
    start.or(end)?;
    let back = start.unwrap_or(f32::MAX) < end.unwrap_or(f32::MAX);
    let ahead: Vec<_> = if back {
        arm.iter()
            .take(place.saturating_add(1))
            .rev()
            .copied()
            .collect()
    } else {
        arm.iter().skip(place).copied().collect()
    };
    let flow = points.iter().map(|knot| knot.flow).fold(0.0, f32::max);
    let level = ahead.first()?.level;
    let mut way: Vec<_> = points.iter().take(at.saturating_add(1)).copied().collect();
    for knot in &mut way {
        knot.level = knot.level.max(level);
    }
    way.extend(ahead.into_iter().map(|knot| Knot {
        flow,
        loose: 0.0,
        ..knot
    }));
    Some(enter(way, great, near, FAR))
}

/// A stream that came into one that is dry there now takes its bed. Gives that one.
fn go_on<'a>(points: &mut Vec<Knot>, dry: &'a [Dry]) -> Option<&'a Dry> {
    let end = points.last().copied()?;
    let place = |bed: &[Knot]| bed.iter().position(|knot| knot.far(end) < 0.05);
    let (rest, other) = dry.iter().find_map(|bed| {
        let at = place(&bed.before).filter(|_| place(&bed.now).is_none())?;
        Some((bed.before.get(at.saturating_add(1)..)?, bed))
    })?;
    points.extend(rest.iter().map(|knot| Knot {
        flow: end.flow,
        level: knot.level.min(end.level),
        ..*knot
    }));
    Some(other)
}

/// The small bends of a stream die out before it meets another one.
fn calm(points: &mut [Knot]) {
    let mut last = 1.0_f32;
    for knot in points.iter_mut() {
        knot.loose = knot.loose.min(last + 0.3);
        last = knot.loose;
    }
    last = 1.0;
    for knot in points.iter_mut().rev() {
        knot.loose = knot.loose.min(last + 0.3);
        last = knot.loose;
    }
}

/// Brings a stream into the great river beside its end, if there is one within some meters.
fn enter(mut points: Vec<Knot>, great: &[Bed], near: &Near, reach: f32) -> Vec<Knot> {
    let met = |knot: &Knot, apart: f32| near.met(great, knot, apart);
    let start = points.len().saturating_sub(16);
    let mut last = points.iter().enumerate().skip(start);
    let touch = last.find_map(|(at, knot)| Some((at, met(knot, 0.0)?)));
    let found = touch.or_else(|| {
        // The great river runs a little further.
        let place = met(points.last()?, reach)?;
        let other = great.get(place.0)?.points.get(place.1)?;
        let flow = points.last()?.flow;
        points.push(Knot { flow, ..*other });
        Some((points.len().saturating_sub(1), place))
    });
    let Some((at, (river, place))) = found else {
        return points;
    };
    let ahead = great.get(river).map_or(&[][..], |bed| &bed.points);
    let mut way = tied(&points, at, onward(ahead, place), REGION, false);
    if let Some(last) = way.last_mut() {
        last.loose = 0.0;
    }
    // Its water never lies below the one that it comes to.
    let low = way.last().map_or(0.0, |knot| knot.level);
    for knot in &mut way {
        knot.level = knot.level.max(low);
    }
    way
}
