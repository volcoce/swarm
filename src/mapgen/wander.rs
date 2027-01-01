//! The bends of a great river. Water runs faster along the outside of a bend: it eats that bank and
//! leaves sand on the other one, so that each bend grows and moves downstream, until the river cuts
//! through its neck and leaves an old arm behind. The rates are those of Howard and Knutson (1984).

use super::{
    land::{Course, Point},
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

/// The way of a river after all these years, and what it left behind.
struct Wandered {
    river: Course,
    /// Old arms, that only hold still water. Their flow gives their width.
    arms: Vec<Course>,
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
fn shift(beads: &mut [Bead], wide: f32, free: &[f32], first_way: &[(f32, f32)]) {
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
        let end = length(b.x - first.x, b.y - first.y).min(length(b.x - last.x, b.y - last.y));
        let held = (end / (wide * 6.0)).min(1.0);
        let much = push * PACE * wide * held * between(free, b.along);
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
        let mean = |a: f32, b: f32, c: f32| (a + c).mul_add(0.5, -b) * 0.05 * held;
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
pub fn eased(points: &[Point]) -> Vec<Point> {
    let along = |a: &Point, b: &Point, share: f32| {
        let mix = |a: f32, b: f32| (b - a).mul_add(share, a);
        (mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
    };
    let inner = points
        .windows(2)
        .filter_map(<[Point]>::split_first)
        .filter_map(|(a, rest)| Some((a, rest.first()?)))
        .flat_map(|(a, b)| [along(a, b, 0.25), along(a, b, 0.75)]);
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
    // The arms of a delta all start at the same place, and first have to part.
    let parted = |number: u8| {
        let share = (f32::from(number) / 7.0).min(1.0);
        if course.spring { share * share } else { 1.0 }
    };
    let free: Vec<f32> = course
        .points
        .iter()
        .zip(0_u8..)
        .map(|(point, number)| free(point.0, point.1) * parted(number))
        .collect();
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
    let point = |bead: &Bead| {
        (
            bead.x / TILE + east,
            bead.y / TILE + south,
            between(&levels, bead.along),
        )
    };
    let mut arms = Vec::new();
    for step in 0..STEPS {
        shift(&mut beads, wide, &free, &first_way);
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
            let inside = arm.len().saturating_sub(2);
            let points: Vec<_> = arm.iter().skip(1).take(inside).map(point).collect();
            let level = points.iter().map(|p| p.2).fold(f32::MAX, f32::min);
            arms.push(Course {
                points: eased(&points).iter().map(|p| (p.0, p.1, level)).collect(),
                flow: course.flow * left * left,
                spring: false,
            });
        }
    }
    let points: Vec<_> = beads.iter().map(point).collect();
    Wandered {
        river: Course {
            points,
            flow: course.flow,
            spring: course.spring,
        },
        arms,
    }
}

/// Squares for each tile, to find the rivers close to a place. None is as wide as one of them.
const SQUARES: f32 = 100.0;

/// Ends each river where it first meets a larger one, since both have moved.
fn join(rivers: &mut [Course]) {
    rivers.sort_by(|a, b| b.flow.total_cmp(&a.flow));
    let mut close: BTreeMap<(i16, i16), Vec<(f32, Point)>> = BTreeMap::new();
    let square = |(x, y, _): &Point| {
        let along = |v: f32| column(v * SQUARES).unwrap_or(0);
        (along(*x), along(*y))
    };
    for river in rivers {
        let met = |point: &Point| {
            let (x, y) = square(point);
            AROUND
                .iter()
                .chain(&[(0, 0)])
                .filter_map(|(u, v)| close.get(&(x.saturating_add(*u), y.saturating_add(*v))))
                .flatten()
                .map(|(half, place)| (length(place.0 - point.0, place.1 - point.1) - half, place))
                .filter(|(far, _)| *far <= 0.0)
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, place)| *place)
        };
        // The arms of a delta all start from a larger river, and go their own way.
        let mut points = river.points.iter().enumerate().skip(1);
        let met = points
            .find_map(|(at, point)| Some((at, point.2, met(point)?)))
            .filter(|_| !river.spring);
        if let Some((at, level, (x, y, other))) = met {
            river.points.truncate(at);
            river.points.push((x, y, level.min(other)));
        }
        let half = (width(river.flow) * 0.5).max(LEAST) / TILE;
        let half = half.min(1.0 / SQUARES);
        for point in &river.points {
            close.entry(square(point)).or_default().push((half, *point));
        }
        river.points = eased(&river.points);
    }
}

/// Lets some rivers wander, each on its own, and then meet.
pub fn all(
    courses: &[&Course],
    seed: u16,
    free: impl Fn(f32, f32) -> f32 + Sync,
) -> (Vec<Course>, Vec<Course>) {
    let free = &free;
    let part = courses.len().div_ceil(4).max(1);
    let (mut rivers, mut arms) = (Vec::new(), Vec::new());
    std::thread::scope(|scope| {
        let mut threads = Vec::new();
        for some in courses.chunks(part) {
            threads.push(scope.spawn(move || {
                let each = some.iter().map(|course| wander(course, seed, free));
                each.collect::<Vec<_>>()
            }));
        }
        for done in threads.into_iter().filter_map(|t| t.join().ok()).flatten() {
            rivers.push(done.river);
            arms.extend(done.arms);
        }
    });
    join(&mut rivers);
    (rivers, arms)
}
