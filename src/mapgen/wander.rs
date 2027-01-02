//! The bends of a great river. Water runs faster along the outside of a bend: it eats that bank and
//! leaves sand on the other one, so that each bend grows and moves downstream, until the river cuts
//! through its neck and leaves an old arm behind. The rates are those of Howard and Knutson (1984).

use super::{
    land::Course,
    noise::{chance, column, length, narrow, whole},
    scene::TILE,
};
use std::collections::{BTreeMap, HashMap};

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
    /// Its first way, or nothing once it is back there.
    first: Vec<Knot>,
    /// Old arms, that only hold still water. Their flow gives their width.
    arms: Vec<Bed>,
}

/// Width of a river in meters.
pub fn width(flow: f32) -> f32 {
    flow.sqrt() * 5.0
}

/// The two values of a list around a place, and the share of the second one.
fn among<T: Copy>(list: &[T], place: f32) -> Option<(T, T, f32)> {
    let low = whole(place - 0.5).max(0);
    let at = usize::try_from(low).ok()?;
    let Some(from) = list.get(at) else {
        return list.last().map(|last| (*last, *last, 0.0));
    };
    let to = list.get(at.saturating_add(1)).unwrap_or(from);
    let share = f64::from(place) - f64::from(low);
    Some((*from, *to, narrow(share.clamp(0.0, 1.0))))
}

/// A value between those of a list.
fn between(list: &[f32], place: f32) -> f32 {
    among(list, place).map_or(0.0, |(from, to, share)| (to - from).mul_add(share, from))
}

fn between_places(list: &[(f32, f32)], place: f32) -> (f32, f32) {
    among(list, place).map_or((0.0, 0.0), |(from, to, share)| {
        (
            (to.0 - from.0).mul_add(share, from.0),
            (to.1 - from.1).mul_add(share, from.1),
        )
    })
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
        let parts = u16::try_from(whole(far / gap)).unwrap_or(1).max(1);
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
fn shift(
    beads: &mut [Bead],
    (wide, hold): (f32, f32),
    (free, first_way): (&[f32], &[(f32, f32)]),
    mine: impl Fn(f32, f32) -> bool,
) {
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
        let new = (
            (south / long).mul_add(much, b.x) + mean(a.x, b.x, c.x),
            (east / long).mul_add(-much, b.y) + mean(a.y, b.y, c.y),
        );
        // It never comes into the belt of another river, with its banks.
        let bank = (south / long * wide, east / long * wide);
        let room = |at: (f32, f32)| {
            let clear = || mine(at.0 + bank.0, at.1 - bank.1) && mine(at.0 - bank.0, at.1 + bank.1);
            if mine(at.0, at.1) {
                u8::from(clear()).saturating_add(1)
            } else {
                0
            }
        };
        let most = room(new);
        if most == 2 || (most == 1 && room((b.x, b.y)) < 2) {
            (bead.x, bead.y) = new;
        }
    }
}

/// Where a river comes back to itself, it cuts through. Gives the arms that it leaves.
fn cut(beads: &mut Vec<Bead>, wide: f32, gap: f32) -> Vec<Vec<Bead>> {
    let mut left = Vec::new();
    let mut kept: Vec<Bead> = Vec::with_capacity(beads.len());
    let skip = |meters: f32| usize::try_from(whole(meters / gap)).unwrap_or(1).max(1);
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
/// `mine` tells whether a place belongs to it, and not to another river.
fn wander(
    course: &Course,
    seed: u16,
    free: impl Fn(f32, f32) -> f32,
    mine: impl Fn(f32, f32) -> bool,
) -> Wandered {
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
    let start = spaced(&beads, gap);
    let mut beads = start.clone();
    // Small turns to begin with.
    let place = |v: f32| column(v * 64.0).unwrap_or(0);
    let key = place(east).wrapping_mul(31).wrapping_add(place(south));
    let inner = beads.len().saturating_sub(2);
    for (bead, number) in beads.iter_mut().skip(1).take(inner).zip(0_i16..) {
        let aside = |purpose| {
            (chance(number, key, purpose, seed) - 0.5) * wide * 0.5 * between(&free, bead.along)
        };
        let at = (bead.x + aside(84), bead.y + aside(85));
        if mine(at.0 / TILE + east, at.1 / TILE + south) {
            (bead.x, bead.y) = at;
        }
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
        shift(&mut beads, (wide, hold), (&free, &first_way), |x, y| {
            mine(x / TILE + east, y / TILE + south)
        });
        if step.rem_euclid(4) != 3 {
            continue;
        }
        // The banks move by less than a width in these years.
        beads = spaced(&beads, gap);
        let age = STEPS.saturating_sub(step);
        for arm in cut(&mut beads, wide, gap) {
            // Short ones are only puddles, and soon full of mud.
            if age > LASTS || arm.len() < 12 {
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
    Wandered {
        bed: Bed {
            points: filled(course, &beads, knot),
            flow: course.flow.max(course.from),
            old: false,
            isle: None,
        },
        leaves: course.leaves,
        joins: course.joins,
        first: filled(course, &start, knot),
        arms,
    }
}

/// The places of a river with their water. That of the rivers that have just met only widens the bed
/// little by little.
fn filled(course: &Course, beads: &[Bead], knot: impl Fn(&Bead, f32) -> Knot) -> Vec<Knot> {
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
    let mut points: Vec<_> = points.collect();
    // It comes to the sea.
    if course
        .points
        .last()
        .is_some_and(|(.., level)| *level <= 0.0)
    {
        widen(&mut points);
    }
    // Rivers that meet there have the very same place.
    let end = points.last_mut().zip(course.points.last());
    if let Some((knot, (x, y, _))) = end {
        (knot.x, knot.y) = (*x, *y);
    }
    points
}

/// The tides make the mouth of a river wider.
fn widen(points: &mut [Knot]) {
    let (mut gone, mut last) = (0.0, points.last().copied());
    for knot in points.iter_mut().rev() {
        gone += last.map_or(0.0, |last| knot.far(last)) * TILE;
        last = Some(*knot);
        let share = 1.0 - gone / width(knot.flow).mul_add(10.0, 600.0);
        if share <= 0.0 {
            break;
        }
        knot.flow *= (share * share).mul_add(2.5, 1.0);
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

/// Squares for each tile, to find the rivers close to a place.
const SQUARES: f32 = 240.0;
/// Widest rivers of each list, in meters. Small rivers are only looked for close by.
const WIDEST: [f32; 3] = [80.0, 320.0, f32::MAX];

type Squares = HashMap<(i32, i32), Vec<(usize, usize)>>;

/// Where rivers are, to find those close to a place.
pub struct Near {
    /// Squares for each length, and meters in it.
    fine: f32,
    meters: f32,
    /// The rivers of each width, and the widest of them.
    lists: [(f32, Squares); 3],
}

impl Near {
    pub fn new(fine: f32, meters: f32) -> Self {
        Self {
            fine,
            meters,
            lists: Default::default(),
        }
    }

    fn square(&self, knot: &Knot) -> (i32, i32) {
        let along = |v: f32| whole(v * self.fine);
        (along(knot.x), along(knot.y))
    }

    pub fn add(&mut self, number: usize, bed: &Bed) {
        for (at, knot) in bed.points.iter().enumerate() {
            let square = self.square(knot);
            let wide = width(knot.flow);
            let mut lists = self.lists.iter_mut().zip(WIDEST);
            if let Some(((most, squares), _)) = lists.find(|(_, widest)| wide <= *widest) {
                *most = most.max(wide);
                squares.entry(square).or_default().push((number, at));
            }
        }
    }

    /// The river whose water reaches the closest to that of a knot, if there is less than some
    /// meters of ground between them, and where.
    pub fn met(&self, beds: &[Bed], knot: &Knot, apart: f32) -> Option<(usize, usize)> {
        let (x, y) = self.square(knot);
        let own = width(knot.flow).mul_add(0.5, apart);
        let lists = self.lists.iter().filter(|(_, squares)| !squares.is_empty());
        lists
            .flat_map(|(most, squares)| {
                let far = most.mul_add(0.5, own).max(0.0) * self.fine / self.meters;
                let reach = whole(far + 0.5).max(1);
                let span = reach.saturating_neg()..=reach;
                span.clone()
                    .flat_map(move |v| span.clone().map(move |u| (u, v)))
                    .filter_map(move |(u, v)| {
                        squares.get(&(x.saturating_add(u), y.saturating_add(v)))
                    })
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

/// A straight piece of a river.
#[derive(Clone, Copy)]
struct Piece {
    river: usize,
    place: usize,
    from: Knot,
    to: Knot,
}

/// The straight pieces of some rivers, to tell whether another one crosses them.
pub struct Web {
    /// Squares for each unit of the map.
    squares: f32,
    pieces: HashMap<(i32, i32), Vec<Piece>>,
}

impl Web {
    pub fn new(squares: f32) -> Self {
        Self {
            squares,
            pieces: HashMap::new(),
        }
    }

    fn squares(&self, a: &Knot, b: &Knot) -> impl Iterator<Item = (i32, i32)> + use<> {
        let along = |a: f32, b: f32| {
            let square = |v: f32| whole(v * self.squares);
            square(a.min(b))..=square(a.max(b))
        };
        let (wide, high) = (along(a.x, b.x), along(a.y, b.y));
        high.flat_map(move |y| wide.clone().map(move |x| (x, y)))
    }

    fn pieces(river: usize, points: &[Knot]) -> impl Iterator<Item = Piece> + '_ {
        let pairs = points.iter().zip(points.iter().skip(1)).enumerate();
        pairs.map(move |(place, (from, to))| Piece {
            river,
            place,
            from: *from,
            to: *to,
        })
    }

    pub fn add(&mut self, river: usize, points: &[Knot]) {
        for piece in Self::pieces(river, points) {
            for square in self.squares(&piece.from, &piece.to) {
                self.pieces.entry(square).or_default().push(piece);
            }
        }
    }

    fn take(&mut self, river: usize, points: &[Knot]) {
        for piece in Self::pieces(river, points) {
            for square in self.squares(&piece.from, &piece.to) {
                if let Some(list) = self.pieces.get_mut(&square) {
                    list.retain(|other| other.river != river);
                }
            }
        }
    }

    /// The first place where a way crosses a river, and it may be itself. Some do not count.
    fn first(&self, river: usize, points: &[Knot], but: &[usize]) -> Option<(Piece, Piece)> {
        Self::pieces(river, points).find_map(|own| {
            let close = self.squares(&own.from, &own.to);
            let close = close.filter_map(|square| self.pieces.get(&square));
            let mut others = close.flatten().filter(|other| {
                let same = other.river == river && other.place.abs_diff(own.place) < 2;
                !same && !but.contains(&other.river)
            });
            let found = others.find(|other| {
                let (a, b, c, d) = (&own.from, &own.to, &other.from, &other.to);
                side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
            });
            found.map(|other| (own, *other))
        })
    }

    fn crossed(&self, river: usize, points: &[Knot], but: &[usize]) -> Option<usize> {
        let (_, other) = self.first(river, points, but)?;
        Some(other.river)
    }

    /// Where a way first crosses another river: the number of the last point before that, and the
    /// place itself.
    pub fn touch(&self, river: usize, points: &[Knot]) -> Option<(usize, Knot)> {
        let (own, mut other) = self.first(river, points, &[river])?;
        let mut knot = own.to;
        // The closest one counts, where a long piece crosses several.
        for _ in 0..6 {
            let before = side(&other.from, &other.to, &own.from);
            let after = side(&other.from, &other.to, &knot);
            knot = own.from.to(knot, before / (before - after));
            let Some((_, next)) = self.first(river, &[own.from, knot], &[river, other.river])
            else {
                break;
            };
            other = next;
        }
        let level = knot.level.min(own.from.level);
        Some((own.place, Knot { level, ..knot }))
    }
}

/// Takes away the loops where a way crosses itself.
pub fn unlooped(points: &mut Vec<Knot>) {
    for _ in 0..8 {
        let mut web = Web::new(1.0);
        web.add(0, points);
        let Some((own, other)) = web.first(0, points, &[]) else {
            return;
        };
        let (first, last) = (own.place.min(other.place), own.place.max(other.place));
        points.drain(first.saturating_add(1)..=last);
    }
}

/// On which side of the line from `a` to `b` a place lies.
fn side(a: &Knot, b: &Knot, c: &Knot) -> f32 {
    (b.x - a.x).mul_add(c.y - a.y, -((b.y - a.y) * (c.x - a.x)))
}

/// A place where rivers meet or part.
#[derive(Default)]
struct Meet {
    /// Every river that ends or starts there.
    all: Vec<usize>,
    /// The one that goes on, before that place and after it.
    above: Option<usize>,
    below: Option<usize>,
    /// Those that come into it, and those that leave it.
    sides: Vec<(usize, bool)>,
}

/// Finds where the parts of the rivers meet. They all have the same place there.
fn meets(rivers: &[Wandered]) -> Vec<Meet> {
    let mut found: BTreeMap<(u32, u32), Meet> = BTreeMap::new();
    let key = |knot: &Knot| (knot.x.to_bits(), knot.y.to_bits());
    for (number, river) in rivers.iter().enumerate() {
        let points = &river.bed.points;
        let (Some(first), Some(last)) = (points.first(), points.last()) else {
            continue;
        };
        let meet = found.entry(key(first)).or_default();
        meet.all.push(number);
        if river.leaves {
            meet.sides.push((number, true));
        } else {
            meet.below = Some(number);
        }
        let meet = found.entry(key(last)).or_default();
        meet.all.push(number);
        if river.joins {
            meet.sides.push((number, false));
        } else {
            meet.above = Some(number);
        }
    }
    found.into_values().collect()
}

/// Takes the corner away where a river goes on into the next part of it.
fn round(rivers: &mut [Wandered], meet: &Meet) {
    /// Points that move on each side.
    const SIDE: usize = 9;
    let (Some(up), Some(down)) = (meet.above, meet.below) else {
        return;
    };
    let (Some(above), Some(below)) = (rivers.get(up), rivers.get(down)) else {
        return;
    };
    let first = above.bed.points.len().saturating_sub(SIDE);
    let mut way: Vec<_> = above.bed.points.iter().skip(first).copied().collect();
    let joint = way.len();
    way.extend(below.bed.points.iter().skip(1).take(SIDE));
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
    if let Some(below) = rivers.get_mut(down) {
        let moved = corner.into_iter().chain(rest);
        for (knot, to) in below.bed.points.iter_mut().zip(moved) {
            (knot.x, knot.y) = (to.x, to.y);
        }
    }
}

/// Leads the smaller rivers of a meeting into the larger one along its current.
fn tie(rivers: &mut [Wandered], meet: &Meet) {
    /// Points of the larger river on each side that count.
    const SIDE: usize = 60;
    let part = |number: Option<usize>| {
        let river = number.and_then(|number| rivers.get(number));
        river.map_or(&[][..], |river| &river.bed.points)
    };
    let (above, below) = (part(meet.above), part(meet.below));
    let first = above.len().saturating_sub(SIDE);
    let skip = usize::from(!above.is_empty());
    let line = above.iter().skip(first);
    let mut line: Vec<_> = line
        .chain(below.iter().skip(skip).take(SIDE))
        .copied()
        .collect();
    let mut sides = meet.sides.clone();
    sides.sort_by_key(|(_, leaves)| *leaves);
    let mut turned = false;
    for (number, leaves) in sides {
        let Some(own) = rivers.get_mut(number) else {
            continue;
        };
        if leaves != turned {
            line.reverse();
            turned = leaves;
        }
        let points = &mut own.bed.points;
        if leaves {
            points.reverse();
        }
        if let Some(way) = led(points, &line, leaves) {
            *points = way;
        }
        if leaves {
            points.reverse();
        }
    }
}

/// The way of a river into another one.
fn led(points: &[Knot], line: &[Knot], leaves: bool) -> Option<Vec<Knot>> {
    let gap = |a: &Knot, b: &Knot| {
        let wide = width(a.flow).mul_add(0.5, width(b.flow) * 0.5);
        a.far(*b).mul_add(TILE, -wide)
    };
    let closest = |knot: &Knot| {
        let all = line.iter().enumerate();
        let all = all.map(|(place, other)| (gap(knot, other), place));
        all.min_by(|a, b| a.0.total_cmp(&b.0))
    };
    let end = points.last()?;
    let widest = line.iter().map(|knot| width(knot.flow)).fold(0.0, f32::max);
    let close = points
        .iter()
        .enumerate()
        .skip(1)
        .filter(|(_, knot)| knot.far(*end) * TILE < widest.mul_add(20.0, 2_000.0));
    // It may touch the other one before its end, since both have moved.
    let touch = close
        .filter_map(|(at, knot)| Some((at, closest(knot)?)))
        .find_map(|(at, (gap, place))| (gap <= 0.0).then_some((at, place)));
    let last = points.len().saturating_sub(1);
    let (at, place) = match touch {
        Some(touch) => touch,
        None => (last, closest(end)?.1),
    };
    Some(tied(points, at, onward(line, place), TILE, leaves))
}

/// Eases the corners of a meeting, if no river crosses another one then.
fn ease(rivers: &mut [Wandered], meet: &Meet, web: &mut Web) {
    /// Places over which a smaller river comes into the larger one.
    const LAST: usize = 13;
    if meet.all.len() < 2 {
        return;
    }
    let all = meet.all.iter();
    let ways = all.filter_map(|number| Some((*number, rivers.get(*number)?.bed.points.clone())));
    let before: Vec<_> = ways.collect();
    round(rivers, meet);
    tie(rivers, meet);
    for (number, old) in &before {
        web.take(*number, old);
        if let Some(river) = rivers.get(*number) {
            web.add(*number, &river.bed.points);
        }
    }
    let main: Vec<_> = meet.above.into_iter().chain(meet.below).collect();
    let fails = meet.all.iter().any(|number| {
        let Some(river) = rivers.get(*number) else {
            return false;
        };
        let points = &river.bed.points;
        let side = meet.sides.iter().find(|(side, _)| side == number);
        let long = points.len();
        let (free, last) = match side {
            Some((_, true)) => {
                let (last, free) = points.split_at(LAST.min(long));
                (free, last)
            }
            Some((_, false)) => points.split_at(long.saturating_sub(LAST)),
            None => points.split_at(long),
        };
        // What the larger river does to the smaller one counts when that one is looked at.
        let sides: Vec<_> = meet.sides.iter().map(|(side, _)| *side).collect();
        let but = if side.is_some() { &[][..] } else { &sides[..] };
        web.crossed(*number, free, but).is_some() || web.crossed(*number, last, &main).is_some()
    });
    if !fails {
        return;
    }
    for (number, old) in before {
        if let Some(river) = rivers.get_mut(number) {
            web.take(number, &river.bed.points);
            web.add(number, &old);
            river.bed.points = old;
        }
    }
}

/// Where two rivers cross after all these years, or one crosses itself, the smaller one goes back
/// to its first way.
fn untangle(rivers: &mut [Wandered], web: &mut Web) {
    for _ in 0..4 {
        let mut back = Vec::new();
        for (number, river) in rivers.iter().enumerate() {
            if let Some(other) = web.crossed(number, &river.bed.points, &[]) {
                // The larger ones come first.
                let small = number.max(other);
                let still = rivers
                    .get(small)
                    .is_some_and(|river| river.first.is_empty());
                back.push(if still { number.min(other) } else { small });
            }
        }
        for number in back {
            let Some(river) = rivers.get_mut(number).filter(|r| !r.first.is_empty()) else {
                continue;
            };
            web.take(number, &river.bed.points);
            river.bed.points = std::mem::take(&mut river.first);
            river.arms.clear();
            web.add(number, &river.bed.points);
        }
    }
}

/// Places along a river from one island to the next, at least.
const APART: u8 = 24;
/// Places along a river over which it widens where another one comes in.
const WIDENS: usize = 8;
/// Islands for each place along a river that leaves all its sand.
const MOST: f32 = 0.1;

/// Islands, as in the Seine: where the current slows down, the river leaves its sand in its middle
/// and goes around it. That is on flatter ground, and below the place where another river brings its
/// own sand. The smaller of the two ways around is a river of its own.
fn islands(
    beds: &mut Vec<Bed>,
    (near, web): (&Near, &mut Web),
    seed: u16,
    laid: impl Fn(f32, f32) -> f32,
) {
    let mut sides = Vec::new();
    for (number, bed) in beds.iter().enumerate() {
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
            // Small rivers carry little of it.
            let rare = (knot.flow / 1_500.0).clamp(0.25, 1.0);
            if luck(86) >= sand * MOST * rare {
                continue;
            }
            let size = luck(89);
            let long = luck(87).mul_add(6.0, size.mul_add(7.0, 5.0));
            let long = column(sand.mul_add(4.0, long)).unwrap_or(7);
            let end = at.saturating_add(usize::from(long.unsigned_abs()));
            let form = Form {
                size,
                share: luck(85),
                peak: luck(95),
                blunt: luck(96),
            };
            if let Some(side) = around(bed, at..=end, &form) {
                free = APART;
                sides.push((number, at, side));
            }
        }
    }
    for (number, at, (side, isle, left)) in sides {
        // No island reaches another river, nor the next bend.
        let long = side.points.len();
        let inner = side.points.iter().skip(long.div_euclid(4));
        let mut inner = inner.take(long.div_euclid(2));
        let apart = width(side.flow) * 0.3;
        let alone = inner.all(|knot| near.met(beds, knot, apart).is_none());
        if alone && web.crossed(beds.len(), &side.points, &[number]).is_none() {
            web.add(beds.len(), &side.points);
            beds.push(side);
            beds.push(isle);
            // The water of the other way is missing in this one.
            let river = beds.get_mut(number);
            let river = river.and_then(|bed| bed.points.get_mut(at..));
            for (knot, left) in river.into_iter().flatten().zip(left) {
                knot.flow *= left;
            }
        }
    }
}

/// What makes an island unlike the next one. All of them go from 0 to 1.
struct Form {
    size: f32,
    /// How much of the water goes around it.
    share: f32,
    /// Whether it is widest at its upper end or at its lower one.
    peak: f32,
    /// Whether its ends are blunt or long and thin.
    blunt: f32,
}

/// The smaller way around an island, and the island, if the river is straight enough there. Then
/// how much of the water stays in the other way, for each place.
fn around(
    bed: &Bed,
    piece: std::ops::RangeInclusive<usize>,
    form: &Form,
) -> Option<(Bed, Bed, Vec<f32>)> {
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
    let part = form.share.mul_add(0.4, 0.28);
    let whole = first.flow.max(last.flow);
    let (wide, flow) = (width(whole) / TILE, whole * part * part);
    // Both rivers have to fit, and the land between them is a part of its length.
    let most = part
        .mul_add(0.5, 0.55)
        .mul_add(wide, straight * form.size.mul_add(0.2, 0.1));
    let (peak, blunt) = (form.peak.mul_add(0.5, 0.25), form.blunt.mul_add(1.6, 2.1));
    let count = f32::from(u16::try_from(points.len()).ok()?) - 1.0;
    let (across, down) = (south / straight * turn, -(east / straight) * turn);
    let (mut way, mut isle, mut left) = (Vec::new(), Vec::new(), Vec::new());
    for (knot, number) in points.iter().zip(0_u16..) {
        let along = f32::from(number) / count;
        let near = (along / peak).min((1.0 - along) / (1.0 - peak));
        let rise = (near * 0.5 * blunt).min(1.0);
        let rise = rise * rise * rise.mul_add(-2.0, 3.0);
        let aside = rise * most;
        left.push((part * part).mul_add(-rise, 1.0));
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
        left,
    ))
}

/// Lets some rivers wander, each on its own, and then meet.
/// `free` and `laid` tell how freely a river wanders at a place, and how much sand it leaves there,
/// and `mine` whether a place belongs to a river.
pub fn all(
    courses: &[&Course],
    seed: u16,
    (free, mine): (
        impl Fn(f32, f32) -> f32 + Sync,
        impl Fn(usize, f32, f32) -> bool + Sync,
    ),
    laid: impl Fn(f32, f32) -> f32,
) -> Vec<Bed> {
    let (free, mine) = (&free, &mine);
    let part = courses.len().div_ceil(4).max(1);
    let mut rivers: Vec<Wandered> = Vec::new();
    std::thread::scope(|scope| {
        let mut threads = Vec::new();
        for (some, place) in courses.chunks(part).zip(0_usize..) {
            let first = place.saturating_mul(part);
            threads.push(scope.spawn(move || {
                let each = some
                    .iter()
                    .zip(first..)
                    .map(|(course, number)| wander(course, seed, free, |x, y| mine(number, x, y)));
                each.collect::<Vec<_>>()
            }));
        }
        rivers.extend(threads.into_iter().filter_map(|t| t.join().ok()).flatten());
    });
    // The larger one keeps its way.
    rivers.sort_by(|a, b| b.bed.flow.total_cmp(&a.bed.flow));
    let mut web = Web::new(SQUARES);
    for (number, river) in rivers.iter().enumerate() {
        web.add(number, &river.bed.points);
    }
    untangle(&mut rivers, &mut web);
    for (number, river) in rivers.iter_mut().enumerate() {
        let mut points = river.bed.points.clone();
        worn(&mut points);
        web.take(number, &river.bed.points);
        web.add(number, &points);
        if web.crossed(number, &points, &[]).is_some() {
            web.take(number, &points);
            web.add(number, &river.bed.points);
        } else {
            river.bed.points = points;
        }
    }
    for meet in meets(&rivers) {
        ease(&mut rivers, &meet, &mut web);
    }
    let (mut beds, mut arms) = (Vec::new(), Vec::new());
    let (mut near, mut web) = (Near::new(SQUARES, TILE), Web::new(SQUARES));
    for (number, river) in rivers.into_iter().enumerate() {
        near.add(number, &river.bed);
        web.add(number, &river.bed.points);
        beds.push(river.bed);
        arms.extend(river.arms);
    }
    islands(&mut beds, (&near, &mut web), seed, laid);
    beds.extend(arms);
    beds
}
