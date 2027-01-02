//! Repeatable randomness. Only exactly rounded operations are used, so that a seed gives
//! the same map on every computer.

use std::{
    panic::resume_unwind,
    thread::{self, ScopedJoinHandle},
};

/// First and last column, and first and last row, of a map.
pub const LOW: i16 = -256;
pub const HIGH: i16 = 255;

/// One value per column of the map.
#[derive(Clone)]
pub struct Grid<T>(Vec<T>);

const SIDE: usize = 512;

/// How many threads fill a map.
const SHARES: u16 = 4;

fn slot(x: i16, y: i16) -> Option<usize> {
    if !(LOW..=HIGH).contains(&x) || !(LOW..=HIGH).contains(&y) {
        return None;
    }
    usize::from(y.abs_diff(LOW))
        .checked_mul(SIDE)?
        .checked_add(usize::from(x.abs_diff(LOW)))
}

impl<T: Copy> Grid<T> {
    pub fn new(value: T) -> Self {
        Self(vec![value; SIDE.saturating_mul(SIDE)])
    }

    /// Every value, worked out on a few threads at once. None depends on another one, so the result
    /// is the same however many threads there are.
    pub fn from_fn(make: impl Fn(i16, i16) -> T + Sync) -> Self
    where
        T: Send,
    {
        let make = &make;
        let share = HIGH.abs_diff(LOW).saturating_add(1).div_ceil(SHARES);
        let values = thread::scope(|scope| {
            let mut jobs = Vec::new();
            for top in (LOW..=HIGH).step_by(usize::from(share)) {
                let rows = top..=top.saturating_add_unsigned(share.saturating_sub(1));
                let row = move |y| (LOW..=HIGH).map(move |x| make(x, y));
                jobs.push(scope.spawn(move || rows.flat_map(row).collect::<Vec<T>>()));
            }
            let done = jobs.into_iter().map(ScopedJoinHandle::join);
            done.flat_map(|part| part.unwrap_or_else(|panic| resume_unwind(panic)))
                .collect()
        });
        Self(values)
    }

    pub fn get(&self, x: i16, y: i16) -> Option<T> {
        self.0.get(slot(x, y)?).copied()
    }

    pub fn set(&mut self, x: i16, y: i16, value: T) {
        if let Some(place) = slot(x, y).and_then(|i| self.0.get_mut(i)) {
            *place = value;
        }
    }
}

impl<T: Copy + Default> Grid<T> {
    /// The value of a cell, or nothing outside of the map.
    pub fn of(&self, (x, y): (i16, i16)) -> T {
        self.get(x, y).unwrap_or_default()
    }

    pub fn put(&mut self, (x, y): (i16, i16), value: T) {
        self.set(x, y, value);
    }
}

impl Grid<f32> {
    /// Adds something to a cell.
    pub fn add(&mut self, at: (i16, i16), more: f32) {
        let own = self.of(at);
        self.put(at, own + more);
    }

    /// A smooth value between the points of a coarse grid. The place is given in steps, of which
    /// there are `step` from one point to the next.
    pub fn near(&self, x: i16, y: i16, step: i16) -> f32 {
        near(x, y, step, |u, v| self.get(u, v).unwrap_or(0.0))
    }
}

impl Grid<bool> {
    /// Like `near`, for the share of a yes.
    pub fn part(&self, x: i16, y: i16, step: i16) -> f32 {
        near(x, y, step, |u, v| {
            f32::from(u8::from(self.get(u, v) == Some(true)))
        })
    }
}

fn near(x: i16, y: i16, step: i16, get: impl Fn(i16, i16) -> f32) -> f32 {
    let half = step.div_euclid(2);
    let split = |v: i16| {
        let v = v.saturating_add(half);
        let rest = f32::from(v.rem_euclid(step)) / f32::from(step) - 0.5;
        let side = |d: f32| (d + 0.5) * (d + 0.5) * 0.5;
        let shares = [side(-rest), rest.mul_add(-rest, 0.75), side(rest)];
        (v.div_euclid(step), shares)
    };
    let ((x, across), (y, down)) = (split(x), split(y));
    let inside = |v: i16| v.clamp(LOW, HIGH);
    let mut total = 0.0;
    for (dy, b) in (-1..=1).zip(down) {
        for (dx, a) in (-1..=1).zip(across) {
            let (u, v) = (inside(x.saturating_add(dx)), inside(y.saturating_add(dy)));
            total = get(u, v).mul_add(a * b, total);
        }
    }
    total
}

/// The column that holds a place, if it is on the map.
pub fn column(place: f32) -> Option<i16> {
    if place < f32::from(LOW) - 0.5 || place >= f32::from(HIGH) + 0.5 {
        return None;
    }
    i16::try_from(whole(place)).ok()
}

/// The whole number closest to a place, up to four million on each side.
pub fn whole(place: f32) -> i32 {
    /// From there on, the last bits of a float count whole numbers.
    const MIDDLE: f32 = 12_582_912.0;
    let below = place.clamp(-4.0e6, 4.0e6).floor();
    let near = if place - below < 0.5 {
        below
    } else {
        below + 1.0
    };
    let bits = (near + MIDDLE).to_bits() & 0x7f_ffff;
    i32::try_from(bits).unwrap_or(0).saturating_sub(0x40_0000)
}

/// Every column, row by row.
pub fn columns() -> impl Iterator<Item = (i16, i16)> {
    (LOW..=HIGH).flat_map(|y| (LOW..=HIGH).map(move |x| (x, y)))
}

/// The columns of a disk, with their distance to its center.
pub fn disk(x: i16, y: i16, radius: i16) -> impl Iterator<Item = (i16, i16, f32)> {
    let span = radius.saturating_neg()..=radius;
    span.clone().flat_map(move |dy| {
        span.clone().filter_map(move |dx| {
            let far = length(f32::from(dx), f32::from(dy));
            (far <= f32::from(radius) + 0.5).then_some((
                x.saturating_add(dx),
                y.saturating_add(dy),
                far,
            ))
        })
    })
}

pub fn length(x: f32, y: f32) -> f32 {
    // The standard hypot may round differently from one system to another.
    x.mul_add(x, y * y).sqrt()
}

/// Stirs three numbers one after the other, so that neighbors have nothing in common.
const fn mix(a: u32, b: u32, salt: u32) -> u32 {
    stir(stir(stir(salt) ^ a) ^ b)
}

const fn stir(n: u32) -> u32 {
    let n = n.wrapping_add(0x9e37_79b9);
    let n = (n ^ (n >> 16)).wrapping_mul(0x85eb_ca6b);
    let n = (n ^ (n >> 13)).wrapping_mul(0xc2b2_ae35);
    n ^ (n >> 16)
}

/// Four random bytes that belong to a column.
pub fn hash(x: i16, y: i16, seed: u16) -> [u8; 4] {
    roll(x, y, 0, seed).to_le_bytes()
}

/// A random number that belongs to a column and a purpose.
pub fn roll(x: i16, y: i16, purpose: u8, seed: u16) -> u32 {
    let salt = u32::from(seed) | (u32::from(purpose) << 16);
    let bits = |v: i16| u32::from(u16::from_le_bytes(v.to_le_bytes()));
    mix(bits(x), bits(y), salt)
}

/// The place of a piece of ground on its planet, in its own cells. Two pieces that share some ground
/// draw the same noise there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchor {
    pub east: i32,
    pub south: i32,
    pub seed: u16,
}

/// A positive number in half the room, rounded toward zero.
pub fn narrow(value: f64) -> f32 {
    // Both kinds count the exponent from another origin.
    let bits = (value.to_bits() >> 29).saturating_sub(0x1_c000_0000);
    f32::from_bits(u32::try_from(bits).unwrap_or(0))
}

impl Anchor {
    /// The place of a cell, counted from the middle of the planet.
    pub fn at(&self, x: i16, y: i16) -> (i32, i32) {
        (
            self.east.saturating_add(i32::from(x)),
            self.south.saturating_add(i32::from(y)),
        )
    }

    /// The same piece of ground with other luck.
    pub const fn with(self, seed: u16) -> Self {
        Self { seed, ..self }
    }

    pub fn roll(&self, x: i16, y: i16, purpose: u8) -> u32 {
        let (x, y) = self.at(x, y);
        let bits = |v: i32| u32::from_le_bytes(v.to_le_bytes());
        let salt = u32::from(self.seed) | (u32::from(purpose) << 16) | (1 << 29);
        mix(bits(x), bits(y), salt)
    }

    pub fn chance(&self, x: i16, y: i16, purpose: u8) -> f32 {
        let [a, b, _, _] = self.roll(x, y, purpose).to_le_bytes();
        f32::from(u16::from_le_bytes([a, b])) / 65_535.0
    }

    /// Smooth noise, as the function of the same name.
    pub fn smooth(&self, x: f32, y: f32, scale: f32, purpose: u8) -> f32 {
        self.rough(x, y, scale, 1, purpose)
    }

    /// Several layers of noise, as the function of the same name.
    pub fn rough(&self, x: f32, y: f32, scale: f32, layers: u8, purpose: u8) -> f32 {
        let mut x = f64::from(self.east) + f64::from(x);
        let mut y = f64::from(self.south) + f64::from(y);
        let (mut total, mut scale, mut share) = (0.0, f64::from(scale), 1.0);
        for layer in 0..layers {
            let purpose = purpose.wrapping_add(layer.wrapping_mul(32));
            (x, y) = (x.mul_add(0.8, y * -0.6), x.mul_add(0.6, y * 0.8));
            total = self
                .patch(x / scale, y / scale, purpose)
                .mul_add(share, total);
            scale *= 0.5;
            share *= 0.5;
        }
        total
    }

    fn patch(&self, x: f64, y: f64, purpose: u8) -> f32 {
        let (x, y) = (x + 0.37, y + 0.61);
        let (left, top) = (x.floor(), y.floor());
        let (right, down) = (narrow(x - left), narrow(y - top));
        let salt = u32::from(self.seed) | (u32::from(purpose) << 16) | (3 << 29);
        let bits = |v: f64| {
            let bits = (v + 0.0).to_bits();
            // Both halves of the number count, and the result always fits.
            u32::try_from((bits ^ (bits >> 32)) & 0xffff_ffff).unwrap_or(0)
        };
        let (west, east, north, south) = (bits(left), bits(left + 1.0), bits(top), bits(top + 1.0));
        let corner = |column: u32, row: u32, dx: f32, dy: f32| lean(mix(column, row, salt), dx, dy);
        blend(
            (right, down),
            [
                corner(west, north, right, down),
                corner(east, north, right - 1.0, down),
                corner(west, south, right, down - 1.0),
                corner(east, south, right - 1.0, down - 1.0),
            ],
        )
    }
}

/// A random share from 0 to 1 that belongs to a column and a purpose.
pub fn chance(x: i16, y: i16, purpose: u8, seed: u16) -> f32 {
    let [a, b, _, _] = roll(x, y, purpose, seed).to_le_bytes();
    f32::from(u16::from_le_bytes([a, b])) / 65_535.0
}

/// Smooth noise, roughly from -1 to 1, with features as wide as the scale.
pub fn smooth(x: f32, y: f32, scale: f32, purpose: u8, seed: u16) -> f32 {
    // The offset keeps the lattice points, where noise is zero, off the middle of the map.
    let (x, y) = (x / scale + 0.37, y / scale + 0.61);
    let (left, top) = (x.floor(), y.floor());
    let salt = u32::from(seed) | (u32::from(purpose) << 16) | (1 << 30);
    let (right, down) = (x - left, y - top);
    let corner = |column: f32, row: f32| {
        // Adding zero turns -0 into 0, which has other bits.
        let bits = mix(
            (left + column + 0.0).to_bits(),
            (top + row + 0.0).to_bits(),
            salt,
        );
        let (dx, dy) = (right - column, down - row);
        lean(bits, dx, dy)
    };
    blend(
        (right, down),
        [
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(0.0, 1.0),
            corner(1.0, 1.0),
        ],
    )
}

/// The height of a slope through a point of the lattice, in one of eight directions.
fn lean(bits: u32, dx: f32, dy: f32) -> f32 {
    match bits >> 29 {
        0 => dx + dy,
        1 => dx - dy,
        2 => dy - dx,
        3 => -dx - dy,
        4 => dx * 1.4,
        5 => dx * -1.4,
        6 => dy * 1.4,
        _ => dy * -1.4,
    }
}

/// Goes smoothly from one corner of a square to the others.
fn blend((right, down): (f32, f32), [nw, ne, sw, se]: [f32; 4]) -> f32 {
    let soften = |t: f32| t * t * t * t.mul_add(t.mul_add(6.0, -15.0), 10.0);
    let blend = |from: f32, to: f32, share: f32| (to - from).mul_add(share, from);
    let (east, south) = (soften(right), soften(down));
    blend(blend(nw, ne, east), blend(sw, se, east), south)
}

/// Layers of smooth noise, each one twice as fine and half as strong.
pub fn rough(x: f32, y: f32, scale: f32, layers: u8, purpose: u8, seed: u16) -> f32 {
    let (mut x, mut y) = (x, y);
    let (mut total, mut scale, mut share) = (0.0, scale, 1.0);
    for layer in 0..layers {
        let purpose = purpose.wrapping_add(layer.wrapping_mul(32));
        // Each layer is turned, or their grids would line up and show as straight ridges.
        (x, y) = (x.mul_add(0.8, y * -0.6), x.mul_add(0.6, y * 0.8));
        total = smooth(x, y, scale, purpose, seed).mul_add(share, total);
        scale *= 0.5;
        share *= 0.5;
    }
    total
}

/// The average over a square around each column, taken along one axis and then the other.
pub fn blur(grid: &Grid<f32>, reach: i16) -> Grid<f32> {
    let along = |grid: &Grid<f32>, way: (i16, i16)| {
        Grid::from_fn(|x, y| {
            let mut sum = (0.0_f32, 0.0_f32);
            for i in reach.saturating_neg()..=reach {
                let at = (
                    x.saturating_add(way.0.saturating_mul(i)),
                    y.saturating_add(way.1.saturating_mul(i)),
                );
                if let Some(value) = grid.get(at.0, at.1) {
                    sum = (sum.0 + value, sum.1 + 1.0);
                }
            }
            sum.0 / sum.1.max(1.0)
        })
    };
    along(&along(grid, (1, 0)), (0, 1))
}
