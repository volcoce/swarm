//! Repeatable randomness. Only exactly rounded operations are used, so that a seed gives
//! the same map on every computer.

use crate::world::{HIGH, LOW};

/// One value per column of the map.
#[derive(Clone)]
pub struct Grid<T>(Vec<T>);

const SIDE: usize = 512;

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

    pub fn from_fn(mut make: impl FnMut(i16, i16) -> T) -> Self {
        Self(columns().map(|(x, y)| make(x, y)).collect())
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

impl Grid<f32> {
    /// A smooth value between the points of a coarse grid. The place is given in steps, of which
    /// there are `step` from one point to the next.
    pub fn near(&self, x: i16, y: i16, step: i16) -> f32 {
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
                total = self.get(u, v).unwrap_or(0.0).mul_add(a * b, total);
            }
        }
        total
    }
}

/// The column that holds a place, if it is on the map.
pub fn column(place: f32) -> Option<i16> {
    let (mut from, mut to) = (LOW, HIGH);
    if place < f32::from(LOW) - 0.5 || place >= f32::from(HIGH) + 0.5 {
        return None;
    }
    while from < to {
        let middle = from.saturating_add(to).saturating_add(1).div_euclid(2);
        if f32::from(middle) - 0.5 <= place {
            from = middle;
        } else {
            to = middle.saturating_sub(1);
        }
    }
    Some(from)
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
    };
    let soften = |t: f32| t * t * t * t.mul_add(t.mul_add(6.0, -15.0), 10.0);
    let blend = |from: f32, to: f32, share: f32| (to - from).mul_add(share, from);
    let (east, south) = (soften(right), soften(down));
    blend(
        blend(corner(0.0, 0.0), corner(1.0, 0.0), east),
        blend(corner(0.0, 1.0), corner(1.0, 1.0), east),
        south,
    )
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
