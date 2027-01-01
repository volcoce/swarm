//! The bends of a great river. Water runs faster along the outside of a bend: it eats that bank and
//! leaves sand on the other one, so that each bend grows and moves downstream, until the river cuts
//! through its neck and leaves an old arm behind. The rates are those of Howard and Knutson (1984).

use super::{
    land::Course,
    noise::{chance, column, length},
    scene::TILE,
    water::AROUND,
};
use std::collections::BTreeMap;

/// Steps since the sea came up to where it is, 8000 years ago, of 50 years each.
const STEPS: u8 = 160;
/// Steps after which an old arm is full of mud.
const LASTS: u8 = 70;
/// How far a bank moves in a step where the bend is as tight as the river is wide, in widths.
const PACE: f32 = 0.27;
/// Widths of river over which the water still feels the bends above.
const FEELS: f32 = 1.5;
/// Widths that a river may leave its first way. Its valley ends there.
pub const BELT: f32 = 14.0;
/// Widths left of the neck of a bend when a flood breaks through it.
const NECK: f32 = 2.2;
/// Least meters between two points of a river.
const LEAST: f32 = 40.0;

/// A place along a river, in meters, and how far along its first way it was.
#[derive(Clone, Copy)]
struct Bead {
    x: f32,
    y: f32,
    along: f32,
}

/// A place along a river.
#[derive(Clone, Copy, Debug)]
pub struct Knot {
    pub x: f32,
    pub y: f32,
    pub level: f32,
    /// Cubic meters in a second. This gives its width.
    pub flow: f32,
    /// How freely its small bends go around it, from 0 to 1. They are too small to be here.
    pub loose: f32,
}

impl Knot {
    /// A place on the way to another one.
    pub fn to(self, other: Self, share: f32) -> Self {
        let along = |a: f32, b: f32| (b - a).mul_add(share, a);
        Self {
            x: along(self.x, other.x),
            y: along(self.y, other.y),
            level: along(self.level, other.level),
            flow: along(self.flow, other.flow),
            loose: along(self.loose, other.loose),
        }
    }

    pub fn far(self, other: Self) -> f32 {
        length(self.x - other.x, self.y - other.y)
    }
}

/// The way of a river, or of an old arm of one.
#[derive(Clone, Debug, Default)]
pub struct Bed {
    pub points: Vec<Knot>,
    /// The most water that it holds.
    pub flow: f32,
    /// No water runs in it. It is an old arm with still water, or an island.
    pub old: bool,
    /// The water of the river around it, for the ground of an island. Its own flow is that of a river
    /// as wide as it is.
    pub isle: Option<f32>,
}

/// A river after all these years, and how its ends meet the others.
struct Wandered {
    bed: Bed,
    leaves: bool,
    joins: bool,
    /// Old arms, that only hold still water. Their flow gives their width.
    arms: Vec<Bed>,
}

/// Width of a river in meters.
pub fn width(flow: f32) -> f32 {
    flow.sqrt() * 5.0
}

/// A value between those of a list.
fn between(list: &[f32], place: f32) -> f32 {
    let low = column(place - 0.5).unwrap_or(0).max(0);
    let get = |at: i16| usize::try_from(at).ok().and_then(|at| list.get(at));
    let Some(from) = get(low) else {
        return list.last().copied().unwrap_or(0.0);
    };
    let to = get(low.saturating_add(1)).unwrap_or(from);
    (to - from).mul_add((place - f32::from(low)).clamp(0.0, 1.0), *from)
}

fn between_places(list: &[(f32, f32)], place: f32) -> (f32, f32) {
    let low = column(place - 0.5).unwrap_or(0).max(0);
    let get = |at: i16| usize::try_from(at).ok().and_then(|at| list.get(at));
    let Some(from) = get(low) else {
        return list.last().copied().unwrap_or_default();
    };
    let to = get(low.saturating_add(1)).unwrap_or(from);
    let share = (place - f32::from(low)).clamp(0.0, 1.0);
    (
        (to.0 - from.0).mul_add(share, from.0),
        (to.1 - from.1).mul_add(share, from.1),
    )
}

/// Keeps the points of a river at about the same distance from each other.
fn spaced(beads: &[Bead], gap: f32) -> Vec<Bead> {
    let mut list: Vec<Bead> = Vec::with_capacity(beads.len().saturating_mul(2));
    for (place, bead) in beads.iter().enumerate() {
        let Some(end) = list.last().copied() else {
            list.push(*bead);
            continue;
        };
        let (east, south) = (bead.x - end.x, bead.y - end.y);
        let far = length(east, south);
        if far < gap * 0.5 && place.saturating_add(1) < beads.len() {
            continue;
        }
        let parts = column((far / gap).min(2_000.0)).unwrap_or(1).max(1);
        for part in 1..=parts {
            let share = f32::from(part) / f32::from(parts);
            list.push(Bead {
                x: east.mul_add(share, end.x),
                y: south.mul_add(share, end.y),
                along: (bead.along - end.along).mul_add(share, end.along),
            });
        }
    }
    list
}

/// Moves each place of a river by what the bends above it and its own do to the banks.
fn shift(beads: &mut [Bead], wide: f32, hold: f32, (free, first_way): (&[f32], &[(f32, f32)])) {
    let ends = beads.first().copied().zip(beads.last().copied());
    let Some((first, last)) = ends else {
        return;
    };
    let old = beads.to_vec();
    let (mut felt, mut weight) = (0.0_f32, 0.0_f32);
    for (three, bead) in old.windows(3).zip(beads.iter_mut().skip(1)) {
        let [a, b, c] = three else {
            return;
        };
        let (into, out) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y));
        let (near, far) = (length(into.0, into.1), length(out.0, out.1));
        let cross = into.0.mul_add(out.1, -(into.1 * out.0));
        let step = (near + far) * 0.5;
        // How much it turns over its own width.
        let turn = cross / (near * far * step).max(0.001) * wide;
        let turn = turn.clamp(-1.0, 1.0);
        let fades = 1.0 / (near / (wide * FEELS) + 1.0);
        felt = felt.mul_add(fades, turn * near);
        weight = weight.mul_add(fades, near);
        let push = (felt / weight.max(0.001)).mul_add(2.5, -turn);
        // Both ends stay, for the rivers that go on from there.
        let (start, end) = (
            length(b.x - first.x, b.y - first.y) / (wide * hold),
            length(b.x - last.x, b.y - last.y) / (wide * 6.0),
        );
        let eased = start.min(end).min(1.0);
        let much = push * PACE * wide * eased * between(free, b.along);
        let (east, south) = (c.x - a.x, c.y - a.y);
        let long = length(east, south).max(0.001);
        // The sides of the valley stop it.
        let from = between_places(first_way, b.along);
        let (aside, down) = (b.x - from.0, b.y - from.1);
        let outward = (south * aside).mul_add(much, -(east * down * much)) > 0.0;
        let gone = length(aside, down) / (wide * BELT);
        let much = if outward {
            much * gone.mul_add(-gone, 1.0).max(0.0)
        } else {
            much
        };
        let mean = |a: f32, b: f32, c: f32| (a + c).mul_add(0.5, -b) * 0.05 * eased;
        bead.x = (south / long).mul_add(much, b.x) + mean(a.x, b.x, c.x);
        bead.y = (east / long).mul_add(-much, b.y) + mean(a.y, b.y, c.y);
    }
}

/// Where a river comes back to itself, it cuts through. Gives the arms that it leaves.
fn cut(beads: &mut Vec<Bead>, wide: f32, gap: f32) -> Vec<Vec<Bead>> {
    let mut left = Vec::new();
    let mut kept: Vec<Bead> = Vec::with_capacity(beads.len());
    let skip = |meters: f32| {
        let count = column((meters / gap).min(2_000.0)).unwrap_or(1).max(1);
        usize::from(count.unsigned_abs())
    };
    let near = skip(wide * NECK * 3.0);
    let most = skip(wide * 80.0);
    let mut here = 0_usize;
    while let Some(bead) = beads.get(here).copied() {
        kept.push(bead);
        let mut ahead = here.saturating_add(near);
        let mut next = here.saturating_add(1);
        while ahead < here.saturating_add(most) {
            let Some(other) = beads.get(ahead) else {
                break;
            };
            let far = length(other.x - bead.x, other.y - bead.y);
            if far < wide * NECK {
                left.extend(beads.get(here..=ahead).map(<[Bead]>::to_vec));
                next = ahead;
                break;
            }
            // No place closer than this can have come back yet.
            ahead = ahead.saturating_add(skip(wide.mul_add(-NECK, far) * 0.6));
        }
        here = next;
    }
    *beads = kept;
    left
}

/// The same way without corners.
pub fn eased(points: &[Knot]) -> Vec<Knot> {
    let inner = points
        .windows(2)
        .filter_map(<[Knot]>::split_first)
        .filter_map(|(a, rest)| Some((a, rest.first()?)))
        .flat_map(|(a, b)| [a.to(*b, 0.25), a.to(*b, 0.75)]);
    let first = points.first().copied();
    let last = points.last().copied();
    first.into_iter().chain(inner).chain(last).collect()
}

/// Lets a river wander. `free` tells how little its valley holds it, from 0 to 1.
fn wander(course: &Course, seed: u16, free: impl Fn(f32, f32) -> f32) -> Wandered {
    let gap = (width(course.flow) * 0.8).max(LEAST);
    // Smaller bends would not show.
    let wide = gap / 0.8;
    let (east, south, _) = course.points.first().copied().unwrap_or_default();
    let levels: Vec<f32> = course.points.iter().map(|point| point.2).collect();
    let free: Vec<f32> = course.points.iter().map(|p| free(p.0, p.1)).collect();
    let mut along = -1.0_f32;
    let beads: Vec<_> = course
        .points
        .iter()
        .map(|(x, y, _)| {
            along += 1.0;
            Bead {
                x: (x - east) * TILE,
                y: (y - south) * TILE,
                along,
            }
        })
        .collect();
    let first_way: Vec<_> = beads.iter().map(|bead| (bead.x, bead.y)).collect();
    let mut beads = spaced(&beads, gap);
    // Small turns to begin with.
    let place = |v: f32| column(v * 64.0).unwrap_or(0);
    let key = place(east).wrapping_mul(31).wrapping_add(place(south));
    let inner = beads.len().saturating_sub(2);
    for (bead, number) in beads.iter_mut().skip(1).take(inner).zip(0_i16..) {
        let aside = |purpose| {
            (chance(number, key, purpose, seed) - 0.5) * wide * 0.5 * between(&free, bead.along)
        };
        bead.x += aside(84);
        bead.y += aside(85);
    }
    let knot = |bead: &Bead, flow: f32| Knot {
        x: bead.x / TILE + east,
        y: bead.y / TILE + south,
        level: between(&levels, bead.along),
        flow,
        loose: 0.0,
    };
    // An arm that leaves a river first has to get away from it.
    let hold = if course.leaves { 16.0 } else { 6.0 };
    let mut arms = Vec::new();
    for step in 0..STEPS {
        shift(&mut beads, wide, hold, (&free, &first_way));
        if step.rem_euclid(4) != 3 {
            continue;
        }
        // The banks move by less than a width in these years.
        beads = spaced(&beads, gap);
        let age = STEPS.saturating_sub(step);
        for arm in cut(&mut beads, wide, gap) {
            if age > LASTS {
                continue;
            }
            // Mud closes both ends first, and then the rest.
            let left = (f32::from(age) / f32::from(LASTS)).mul_add(-0.6, 1.0);
            let flow = course.flow * left * left;
            let inside = arm.len().saturating_sub(2);
            let points = arm.iter().skip(1).take(inside);
            arms.push(still(points.map(|bead| knot(bead, flow)).collect(), flow));
        }
    }
    // The water of the rivers that have just met only widens the bed little by little.
    let long = if course.from < course.flow * 0.1 {
        let pairs = beads.iter().zip(beads.iter().skip(1));
        pairs.map(|(a, b)| length(b.x - a.x, b.y - a.y)).sum()
    } else {
        width(course.flow.max(course.from)) * 12.0
    };
    let (mut gone, mut last) = (0.0, beads.first().copied());
    let points = beads.iter().map(|bead| {
        gone += last.map_or(0.0, |last| length(bead.x - last.x, bead.y - last.y));
        last = Some(*bead);
        let share = (gone / long.max(1.0)).min(1.0);
        knot(
            bead,
            (course.flow - course.from).mul_add(share, course.from),
        )
    });
    Wandered {
        bed: Bed {
            points: points.collect(),
            flow: course.flow.max(course.from),
            old: false,
            isle: None,
        },
        leaves: course.leaves,
        joins: course.joins,
        arms,
    }
}

/// An old arm. Its water is level.
fn still(points: Vec<Knot>, flow: f32) -> Bed {
    let level = points
        .iter()
        .map(|knot| knot.level)
        .fold(f32::MAX, f32::min);
    let points: Vec<_> = points
        .into_iter()
        .map(|knot| Knot { level, ..knot })
        .collect();
    Bed {
        points: eased(&points),
        flow,
        old: true,
        isle: None,
    }
}

/// Takes the corners away where a river goes on into the next part of it.
fn round(rivers: &mut [Wandered]) {
    /// Points that move on each side.
    const SIDE: usize = 9;
    for up in 0..rivers.len() {
        let Some(below) = next_part(rivers, up) else {
            continue;
        };
        let (Some(above), Some(own)) = (rivers.get(up), rivers.get(below)) else {
            continue;
        };
        let first = above.bed.points.len().saturating_sub(SIDE);
        let mut way: Vec<_> = above.bed.points.iter().skip(first).copied().collect();
        let joint = way.len();
        way.extend(own.bed.points.iter().skip(1).take(SIDE));
        for _ in 0..24 {
            let old = way.clone();
            for (three, knot) in old.windows(3).zip(way.iter_mut().skip(1)) {
                if let [a, b, c] = three {
                    let mean = a.to(*c, 0.5).to(*b, 0.5);
                    (knot.x, knot.y) = (mean.x, mean.y);
                }
            }
        }
        let rest = way.split_off(joint);
        let corner = way.last().copied();
        if let Some(above) = rivers.get_mut(up) {
            above.bed.points.truncate(first);
            above.bed.points.extend(way);
        }
        if let Some(own) = rivers.get_mut(below) {
            let moved = corner.into_iter().chain(rest);
            for (knot, to) in own.bed.points.iter_mut().zip(moved) {
                (knot.x, knot.y) = (to.x, to.y);
            }
        }
    }
}

/// Takes the corner away where a river has just cut through a bend.
fn worn(points: &mut [Knot]) {
    let sharp = |three: &[Knot]| {
        let [a, b, c] = three else {
            return false;
        };
        let (into, out) = ((b.x - a.x, b.y - a.y), (c.x - b.x, c.y - b.y));
        let along = into.0.mul_add(out.0, into.1 * out.1);
        along < length(into.0, into.1) * length(out.0, out.1) * 0.7
    };
    let corners: Vec<_> = points
        .windows(3)
        .enumerate()
        .filter_map(|(at, three)| sharp(three).then_some(at))
        .collect();
    for corner in corners {
        let first = corner.saturating_sub(5);
        for _ in 0..12 {
            let Some(part) = points.get_mut(first..) else {
                continue;
            };
            let old: Vec<_> = part.iter().take(13).copied().collect();
            for (three, knot) in old.windows(3).zip(part.iter_mut().skip(1)) {
                if let [a, b, c] = three {
                    let mean = a.to(*c, 0.5).to(*b, 0.5);
                    (knot.x, knot.y) = (mean.x, mean.y);
                }
            }
        }
    }
}

/// The part of a river that goes on from the end of another one.
fn next_part(rivers: &[Wandered], up: usize) -> Option<usize> {
    let own = rivers.get(up).filter(|river| !river.joins)?;
    let end = own.bed.points.last()?;
    let starts = |river: &Wandered| {
        let first = river.bed.points.first();
        !river.leaves && first.is_some_and(|knot| knot.far(*end) * TILE < 8.0)
    };
    rivers.iter().position(starts).filter(|down| *down != up)
}

/// Cuts the bends that come back from one part of a river to the next one.
fn knit(rivers: &mut [Wandered]) -> Vec<Bed> {
    let mut arms = Vec::new();
    let close = |a: &Knot, b: &Knot| a.far(*b) * TILE < 8.0;
    for up in 0..rivers.len() {
        let Some(down) = next_part(rivers, up) else {
            continue;
        };
        let (Some(above), Some(below)) = (rivers.get(up), rivers.get(down)) else {
            continue;
        };
        let Some(end) = above.bed.points.last().copied() else {
            continue;
        };
        let wide = width(above.bed.flow) / TILE;
        let near = |knot: &Knot| (wide * 4.0..wide * 90.0).contains(&knot.far(end));
        let found = above.bed.points.iter().enumerate().find_map(|(i, a)| {
            let back = |b: &Knot| a.far(*b) < wide * 1.6;
            let j = near(a).then(|| below.bed.points.iter().rposition(back))??;
            Some((i, j))
        });
        let Some((i, j)) = found.filter(|(i, j)| *i > 0 && *j > 0) else {
            continue;
        };
        let (mut tail, mut head) = (Vec::new(), Vec::new());
        if let Some(below) = rivers.get_mut(down) {
            let kept = below.bed.points.split_off(j);
            head = std::mem::replace(&mut below.bed.points, kept);
            head.extend(below.bed.points.first());
        }
        if let Some(above) = rivers.get_mut(up) {
            tail = above.bed.points.split_off(i);
            above.bed.points.extend(tail.first());
            above.bed.points.extend(head.last());
        }
        // The rivers that met there now run through what is left of the bend.
        let mut used = false;
        for river in rivers.iter_mut() {
            let own = river.bed.points.last().copied().filter(|_| river.joins);
            if let Some(own) = own.filter(|own| close(own, &end)) {
                let flow = own.flow;
                river
                    .bed
                    .points
                    .extend(head.iter().map(|k| Knot { flow, ..*k }));
                used = true;
            }
            let own = river.bed.points.first().copied().filter(|_| river.leaves);
            if let Some(own) = own.filter(|own| close(own, &end)) {
                let flow = own.flow;
                let rest = std::mem::take(&mut river.bed.points);
                let first = tail.iter().map(|k| Knot { flow, ..*k });
                river.bed.points = first.chain(rest).collect();
                used = true;
            }
        }
        if !used {
            let flow = end.flow * 0.8;
            let bend = tail.iter().chain(&head).map(|k| Knot { flow, ..*k });
            arms.push(still(bend.collect(), flow));
        }
    }
    arms
}

/// Squares for each tile, to find the rivers close to a place. None is as wide as one of them.
const SQUARES: f32 = 60.0;

/// Where rivers are, to find those close to a place.
pub struct Near {
    /// Squares for each length, and meters in it.
    fine: f32,
    meters: f32,
    squares: BTreeMap<(i16, i16), Vec<(usize, usize)>>,
}

impl Near {
    pub const fn new(fine: f32, meters: f32) -> Self {
        Self {
            fine,
            meters,
            squares: BTreeMap::new(),
        }
    }

    fn square(&self, knot: &Knot) -> (i16, i16) {
        let along = |v: f32| column(v * self.fine).unwrap_or(0);
        (along(knot.x), along(knot.y))
    }

    pub fn add(&mut self, number: usize, bed: &Bed) {
        for (at, knot) in bed.points.iter().enumerate() {
            let square = self.square(knot);
            self.squares.entry(square).or_default().push((number, at));
        }
    }

    /// The river whose water reaches the closest to that of a knot, if there is less than some
    /// meters of ground between them, and where.
    pub fn met(&self, beds: &[Bed], knot: &Knot, apart: f32) -> Option<(usize, usize)> {
        let (x, y) = self.square(knot);
        let own = width(knot.flow).mul_add(0.5, apart);
        AROUND
            .iter()
            .chain(&[(0, 0)])
            .filter_map(|(u, v)| {
                let at = (x.saturating_add(*u), y.saturating_add(*v));
                self.squares.get(&at)
            })
            .flatten()
            .filter_map(|(number, at)| {
                let other = beds.get(*number)?.points.get(*at)?;
                let wide = width(other.flow).mul_add(0.5, own);
                let gap = knot.far(*other).mul_add(self.meters, -wide);
                (gap <= 0.0).then_some((gap, (*number, *at)))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, at)| at)
    }
}

/// The rest of a river from one of its points, and always some of it.
pub fn onward(points: &[Knot], place: usize) -> &[Knot] {
    let last = points.len().saturating_sub(4);
    points.get(place.min(last)..).unwrap_or(&[])
}

/// Lets a river come into a larger one along its current. It touches it at one of its points.
/// `ahead` is the larger river from there on. Both are given against their current where the
/// river leaves the larger one instead.
pub fn tied(points: &[Knot], touch: usize, ahead: &[Knot], meters: f32, leaves: bool) -> Vec<Knot> {
    let (Some(own), Some(first)) = (points.get(touch).copied(), ahead.first().copied()) else {
        return points.to_vec();
    };
    let (large, small) = (width(first.flow) / meters, width(own.flow) / meters);
    // It starts to turn before they touch, and ends in the middle of the other one.
    let walked = |way: &mut dyn Iterator<Item = (usize, Knot)>, most: f32| {
        let (mut gone, mut last, mut at) = (0.0, None::<Knot>, 0);
        for (number, knot) in way {
            gone += last.map_or(0.0, |last| knot.far(last));
            last = Some(knot);
            at = number;
            if gone >= most {
                break;
            }
        }
        at
    };
    let mut back = points
        .iter()
        .copied()
        .enumerate()
        .take(touch.saturating_add(1))
        .rev();
    let from = walked(&mut back, large.mul_add(1.2, small * 2.5));
    let mut on = ahead.iter().copied().enumerate();
    let to = walked(&mut on, large.mul_add(0.9, small * 2.0)).max(1);
    let (Some(start), Some(end)) = (points.get(from).copied(), ahead.get(to).copied()) else {
        return points.to_vec();
    };
    let toward = |a: Option<&Knot>, b: Option<&Knot>| {
        let (a, b) = a.zip(b)?;
        let far = a.far(*b).max(1.0e-9);
        Some(((b.x - a.x) / far, (b.y - a.y) / far))
    };
    let before = from.saturating_sub(1);
    let first_way = toward(points.get(before), points.get(before.saturating_add(1)));
    let last_way = toward(ahead.get(to.saturating_sub(1)), ahead.get(to));
    let (Some(out), Some(into)) = (first_way, last_way) else {
        return points.to_vec();
    };
    let level = if leaves {
        end.level.max(start.level)
    } else {
        end.level.min(start.level)
    };
    let hand = start.far(end) * 0.4;
    let hands = (
        (out.0.mul_add(hand, start.x), out.1.mul_add(hand, start.y)),
        (into.0.mul_add(-hand, end.x), into.1.mul_add(-hand, end.y)),
    );
    let mut way: Vec<_> = points.iter().copied().take(from).collect();
    for step in 0..=12_u8 {
        let share = f32::from(step) / 12.0;
        let rest = 1.0 - share;
        let curve = |a: f32, b: f32, c: f32, d: f32| {
            let near = rest * rest * rest.mul_add(a, 3.0 * share * b);
            (share * share).mul_add(share.mul_add(d, 3.0 * rest * c), near)
        };
        way.push(Knot {
            x: curve(start.x, hands.0.0, hands.1.0, end.x),
            y: curve(start.y, hands.0.1, hands.1.1, end.y),
            level: (level - start.level).mul_add(share, start.level),
            flow: start.flow,
            loose: 0.0,
        });
    }
    way
}

/// Puts together the parts of each river that comes into a larger one, so that it can end anywhere
/// along its way.
fn gathered(mut rivers: Vec<Wandered>) -> Vec<Wandered> {
    let mut next: Vec<_> = (0..rivers.len()).map(|up| next_part(&rivers, up)).collect();
    let ends = |from: usize, next: &[Option<usize>]| {
        let mut last = from;
        for _ in 0..next.len() {
            match next.get(last).copied().flatten() {
                Some(down) => last = down,
                None => break,
            }
        }
        last
    };
    let tails: Vec<_> = (0..rivers.len()).map(|up| ends(up, &next)).collect();
    let joins: Vec<_> = rivers.iter().map(|river| river.joins).collect();
    for (down, tail) in next.iter_mut().zip(&tails) {
        *down = down.filter(|_| joins.get(*tail) == Some(&true));
    }
    let fed: Vec<_> = next.iter().flatten().copied().collect();
    for top in 0..rivers.len() {
        if fed.contains(&top) {
            continue;
        }
        let mut here = top;
        for _ in 0..next.len() {
            let Some(down) = next.get(here).copied().flatten() else {
                break;
            };
            let rest = rivers
                .get_mut(down)
                .map(|river| std::mem::take(&mut river.bed));
            if let (Some(own), Some(rest)) = (rivers.get_mut(top), rest) {
                own.bed.points.extend(rest.points.iter().skip(1));
                own.bed.flow = own.bed.flow.max(rest.flow);
                own.joins = true;
            }
            here = down;
        }
    }
    rivers.retain(|river| !river.bed.points.is_empty());
    rivers
}

/// Ends each river where it first meets a larger one, since both have moved, and starts the arms of
/// a delta where they last leave theirs.
fn join(rivers: Vec<Wandered>) -> (Vec<Bed>, Near) {
    let mut near = Near::new(SQUARES, TILE);
    let mut beds: Vec<Bed> = Vec::with_capacity(rivers.len());
    for Wandered {
        mut bed,
        leaves,
        joins,
        ..
    } in rivers
    {
        let met = |knot: &Knot, apart: f32| near.met(&beds, knot, apart);
        // The other one may have moved away from its end.
        let astray = |points: &[Knot]| {
            let last = points.last()?;
            let found = met(last, width(last.flow).mul_add(6.0, 200.0))?;
            Some((points.len().saturating_sub(1), found))
        };
        if joins {
            let mut way = bed.points.iter().enumerate().skip(1);
            let found = way.find_map(|(at, k)| Some((at, met(k, 0.0)?)));
            if let Some((at, (river, place))) = found.or_else(|| astray(&bed.points)) {
                let other = beds.get(river).map_or(&[][..], |bed| &bed.points);
                let ahead: Vec<_> = onward(other, place).to_vec();
                bed.points = tied(&bed.points, at, &ahead, TILE, false);
            }
        }
        if leaves {
            bed.points.reverse();
            let half = bed.points.len().div_euclid(2);
            let mut way = bed.points.iter().enumerate().skip(half);
            let found = way.find_map(|(at, k)| Some((at, met(k, 0.0)?)));
            if let Some((at, (river, place))) = found.or_else(|| astray(&bed.points)) {
                let other = beds.get(river).map_or(&[][..], |bed| &bed.points);
                // Against its current, and never from its very first point.
                let ahead = other.iter().take(place.max(3).saturating_add(1)).rev();
                let ahead: Vec<_> = ahead.copied().collect();
                bed.points = tied(&bed.points, at, &ahead, TILE, true);
            }
            bed.points.reverse();
        }
        near.add(beds.len(), &bed);
        beds.push(bed);
    }
    (beds, near)
}

/// Places along a river from one island to the next, at least.
const APART: u8 = 24;
/// Places along a river over which it widens where another one comes in.
const WIDENS: usize = 8;
/// Islands for each place along a river that leaves all its sand.
const MOST: f32 = 0.15;

/// Islands, as in the Seine: where the current slows down, the river leaves its sand in its middle
/// and goes around it. That is on flatter ground, and below the place where another river brings its
/// own sand. The smaller of the two ways around is a river of its own.
fn islands(beds: &mut Vec<Bed>, near: &Near, seed: u16, laid: impl Fn(f32, f32) -> f32) {
    let mut sides = Vec::new();
    for bed in beds.iter_mut().filter(|bed| !bed.old) {
        let mut free = 3_u8;
        for (at, knot) in bed.points.iter().enumerate() {
            free = free.saturating_sub(1);
            // Only the place counts, and not how much of the river is known.
            let key = |v: f32| column((v * 64.0).rem_euclid(1.0) * 250.0).unwrap_or(0);
            let (x, y) = (key(knot.x), key(knot.y));
            let luck = |purpose| chance(x, y, purpose, seed);
            if free > 0 {
                continue;
            }
            // Below a place where rivers meet, the bed widens.
            let ahead = bed.points.get(at.saturating_add(WIDENS)).unwrap_or(knot);
            let more = (ahead.flow / knot.flow.max(0.1) - 1.0).clamp(0.0, 0.5);
            let sand = more.mul_add(2.0, laid(knot.x, knot.y)).min(1.0);
            // Without sand there is no island. Chance only chooses the exact place.
            if luck(86) >= sand * MOST {
                continue;
            }
            let long = column(luck(87).mul_add(4.0, sand.mul_add(5.0, 6.0))).unwrap_or(7);
            let end = at.saturating_add(usize::from(long.unsigned_abs()));
            let side = around(bed, at..=end, (luck(89), luck(85)));
            if side.is_some() {
                free = APART;
            }
            sides.extend(side);
        }
    }
    for (side, isle) in sides {
        // No island reaches another river, nor the next bend.
        let long = side.points.len();
        let inner = side.points.iter().skip(long.div_euclid(4));
        let mut inner = inner.take(long.div_euclid(2));
        let apart = width(side.flow) * 0.3;
        if inner.all(|knot| near.met(beds, knot, apart).is_none()) {
            beds.push(side);
            beds.push(isle);
        }
    }
}

/// The smaller way around an island, and the island, if the river is straight enough there.
fn around(
    bed: &Bed,
    piece: std::ops::RangeInclusive<usize>,
    (size, share): (f32, f32),
) -> Option<(Bed, Bed)> {
    let points = bed.points.get(piece)?;
    let (first, last) = (points.first()?, points.last()?);
    let (east, south) = (last.x - first.x, last.y - first.y);
    let straight = length(east, south);
    let long: f32 = points
        .windows(2)
        .filter_map(|two| Some(two.first()?.far(*two.last()?)))
        .sum();
    if straight < long * 0.93 {
        return None;
    }
    // It lies on the outside of the bend.
    let middle = points.get(points.len().div_euclid(2))?;
    let aside = (middle.x - first.x).mul_add(south, -(middle.y - first.y) * east);
    let turn = if aside >= 0.0 { 1.0 } else { -1.0 };
    let part = share.mul_add(0.2, 0.35);
    let whole = first.flow.max(last.flow);
    let (wide, flow) = (width(whole) / TILE, whole * part * part);
    let most = size.mul_add(0.35, part.mul_add(0.5, 0.85)) * wide;
    let count = f32::from(u16::try_from(points.len()).ok()?) - 1.0;
    let (across, down) = (south / straight * turn, -(east / straight) * turn);
    let (mut way, mut isle) = (Vec::new(), Vec::new());
    for (knot, number) in points.iter().zip(0_u16..) {
        let along = f32::from(number) / count;
        let rise = (along.min(1.0 - along) * 3.0).min(1.0);
        let aside = rise * rise * rise.mul_add(-2.0, 3.0) * most;
        let placed = |aside: f32, flow: f32| Knot {
            x: across.mul_add(aside, knot.x),
            y: down.mul_add(aside, knot.y),
            flow,
            ..*knot
        };
        way.push(placed(aside, flow));
        // Its banks lie halfway into the two rivers.
        let land = aside * TILE / 5.0;
        isle.push(placed(aside * 0.5, land * land));
    }
    let bed = |points: &[Knot], flow: f32, isle: Option<f32>| Bed {
        points: eased(points),
        flow,
        old: isle.is_some(),
        isle,
    };
    let widest = most * TILE / 5.0;
    Some((
        bed(&way, flow, None),
        bed(&isle, widest * widest, Some(whole)),
    ))
}

/// Lets some rivers wander, each on its own, and then meet.
/// `free` and `laid` tell how freely a river wanders at a place, and how much sand it leaves there.
pub fn all(
    courses: &[&Course],
    seed: u16,
    free: impl Fn(f32, f32) -> f32 + Sync,
    laid: impl Fn(f32, f32) -> f32,
) -> Vec<Bed> {
    let free = &free;
    let part = courses.len().div_ceil(4).max(1);
    let mut rivers: Vec<Wandered> = Vec::new();
    std::thread::scope(|scope| {
        let mut threads = Vec::new();
        for some in courses.chunks(part) {
            threads.push(scope.spawn(move || {
                let each = some.iter().map(|course| wander(course, seed, free));
                each.collect::<Vec<_>>()
            }));
        }
        rivers.extend(threads.into_iter().filter_map(|t| t.join().ok()).flatten());
    });
    let mut arms = knit(&mut rivers);
    round(&mut rivers);
    for river in &mut rivers {
        worn(&mut river.bed.points);
    }
    arms.extend(
        rivers
            .iter_mut()
            .flat_map(|river| std::mem::take(&mut river.arms)),
    );
    let mut rivers = gathered(rivers);
    // The larger one keeps its way, and no river meets one that is not there yet.
    let last = |river: &Wandered| river.leaves || river.joins;
    rivers.sort_by(|a, b| {
        let flow = b.bed.flow.total_cmp(&a.bed.flow);
        flow.then(last(a).cmp(&last(b)))
    });
    let (mut beds, near) = join(rivers);
    islands(&mut beds, &near, seed, laid);
    beds.extend(arms);
    beds
}
