//! Currents of the sea. The wind sets the water in motion, and the rotation of the planet and the
//! coasts close its way into circles, one or more for each ocean. This is the model of Stommel: it
//! gives the narrow and fast currents of the western side of the oceans by itself.

use super::{
    air::{Wind, north},
    coarse::{CELLS, Coarse, cells},
    noise::length,
};

/// How strongly the bed slows the water.
const DRAG: f32 = 1.7;
const ROUNDS: u8 = 220;
/// Rounds that carry the heat, and share of it that the air takes back in each.
const CARRY: u8 = 160;
const LOSS: f32 = 0.022;
/// Speed of the water for one unit of difference between two cells.
const SPEED: f32 = 1.5;
/// Degrees that water rising from the deep takes along a coast.
const UPWELLING: f32 = 5.0;

pub struct Currents {
    /// The way of the water, east and south.
    pub east: Coarse<f32>,
    pub south: Coarse<f32>,
    /// Degrees that the water brings or takes.
    pub heat: Coarse<f32>,
}

pub fn currents(land: &Coarse<f32>, wind: &Wind, open: &Coarse<f32>) -> Currents {
    let dry = |x, y| land.get(x, y) > 0.5;
    let spin = Coarse::from_fn(|x, y| wind.south.slope(x, y).0 - wind.east.slope(x, y).1);
    // The water goes along the lines of equal height of this field.
    let mut hill = Coarse::new(0.0_f32);
    for _ in 0..ROUNDS {
        for (x, y) in cells() {
            let x = CELLS.saturating_sub(1).saturating_sub(x);
            if dry(x, y) {
                continue;
            }
            let turn = north(y).mul_add(-north(y), 1.0).max(0.1);
            let beside = |dx: i16, dy: i16| {
                let v = y.saturating_add(dy);
                if (0..CELLS).contains(&v) {
                    hill.get(x.saturating_add(dx), v)
                } else {
                    0.0
                }
            };
            let around = beside(1, 0) + beside(-1, 0) + beside(0, 1) + beside(0, -1);
            let sum = around.mul_add(DRAG, beside(1, 0).mul_add(turn, spin.get(x, y)));
            hill.set(x, y, sum / DRAG.mul_add(4.0, turn));
        }
    }
    let flow = |x: i16, y: i16| {
        if dry(x, y) {
            return (0.0, 0.0);
        }
        let (across, down) = hill.slope(x, y);
        (down * SPEED, across * -SPEED)
    };
    let east = Coarse::from_fn(|x, y| flow(x, y).0);
    let south = Coarse::from_fn(|x, y| flow(x, y).1);
    let heat = heat(land, wind, open, (&east, &south));
    Currents { east, south, heat }
}

/// The water keeps the warmth of the place it comes from for a while.
fn heat(
    land: &Coarse<f32>,
    wind: &Wind,
    open: &Coarse<f32>,
    (east, south): (&Coarse<f32>, &Coarse<f32>),
) -> Coarse<f32> {
    let dry = |x, y| land.get(x, y) > 0.5;
    // The surface goes to the right of the wind in the north and to the left in the south. Where
    // it leaves a coast, cold water rises.
    let rise = Coarse::from_fn(|x: i16, y: i16| {
        let side = if north(y) < 0.0 { 1.0 } else { -1.0 };
        let away = (wind.south.get(x, y) * -side, wind.east.get(x, y) * side);
        let near = [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)].iter();
        let leaves = near
            .filter(|(dx, dy)| dry(x.saturating_add(*dx), y.saturating_add(*dy)))
            .map(|(dx, dy)| f32::from(*dx).mul_add(-away.0, f32::from(*dy) * -away.1));
        if dry(x, y) || north(y).abs() < 0.04 {
            0.0
        } else {
            leaves.fold(0.0, f32::max).min(1.0) * UPWELLING
        }
    });
    let mut water = open.clone();
    for _ in 0..CARRY {
        water = Coarse::from_fn(|x, y| {
            let own = water.get(x, y);
            if dry(x, y) {
                // Land takes the temperature of the water around it, so that it changes nothing.
                let around = [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| {
                    let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                    if dry(u, v) {
                        (0.0, 0.0)
                    } else {
                        (water.get(u, v), 1.0)
                    }
                });
                let sum = around
                    .iter()
                    .fold((0.0, 0.0), |s: (f32, f32), a| (s.0 + a.0, s.1 + a.1));
                return if sum.1 > 0.0 { sum.0 / sum.1 } else { own };
            }
            let (across, down) = (east.get(x, y), south.get(x, y));
            let speed = length(across, down).max(1.0);
            let come = water.upstream((x, y), (across / speed, down / speed));
            let rest = open.get(x, y) - rise.get(x, y);
            (rest - come).mul_add(LOSS, come)
        });
    }
    // Coasts share the temperature of their sea.
    let wet = |x, y| if dry(x, y) { 0.0 } else { 1.0 };
    let known = Coarse::from_fn(|x, y| (water.get(x, y) - open.get(x, y)) * wet(x, y)).soften(3);
    let weight = Coarse::from_fn(wet).soften(3);
    Coarse::from_fn(|x, y| {
        let near = weight.get(x, y);
        known.get(x, y) / near.max(0.05) * (near * 2.0).min(1.0)
    })
}
