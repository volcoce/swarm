//! Currents of the sea. The wind sets the water in motion, and the rotation of the planet and the
//! coasts turn it into circles. The equation of the vorticity of the water is followed step by
//! step on a fine grid: narrow and fast currents form along the western side of the oceans, leave
//! the coast, bend and shed eddies, as they do on Earth. The water carries its heat along.

use super::{air::Wind, coarse::Coarse, sheet::Sheet};
use crate::progress::{Progress, Step};

/// Steps of the water, and the time in each.
const ROUNDS: u16 = 360;
const TIME: f32 = 0.5;
/// Steps of its heat, which is slower to settle, and the time in each.
const HEATING: u16 = 500;
const LEAP: f32 = 1.5;
/// How much the rotation changes from one row to the next at the equator.
const TURN: f32 = 0.1;
/// Friction of the bed, and friction between neighboring water.
const DRAG: f32 = 0.01;
/// How fast the surface of the sea becomes level again.
const LEAK: f32 = 0.014;
const ROUGH: f32 = 0.015;
const VISCOUS: f32 = 0.1;
/// How strongly the wind turns the water.
const PUSH: f32 = 0.0793;
const STRONGEST: f32 = 0.004;
/// One over the square of the distance over which the surface of the sea adjusts, in cells.
const STRETCH: f32 = 0.03;
/// Passes over the grid that find the flow from its vorticity, and how far each one goes.
const PASSES: u8 = 6;
const HASTE: f32 = 1.7;
/// Share of its heat that the water gives back in a step.
const LOSS: f32 = 0.003;
/// Degrees that water rising from the deep takes along a coast.
const UPWELLING: f32 = 5.5;

pub struct Currents {
    /// The water as it moves on one day, east and south, and the degrees that it brings or takes.
    pub east: Sheet,
    pub south: Sheet,
    pub glow: Sheet,
    /// Degrees that the water brings or takes over the year.
    pub heat: Coarse<f32>,
}

/// The place of a cell of the fine grid, in tiles from the middle of the planet.
fn tile(cell: i16) -> f32 {
    f32::from(cell).mul_add(2.0, -255.5)
}

/// The water in motion.
struct Sea {
    wet: Sheet,
    /// The turning that the wind gives.
    push: Sheet,
    /// The water flows along the lines of equal height of this field, with higher values on its
    /// right in the map.
    hill: Sheet,
    /// Vorticity with the part of it that lifts the surface, and how it changed in the last step.
    turning: Sheet,
    before: [Sheet; 2],
    /// Temperature, and the one that the air would give.
    warmth: Sheet,
    rest: Sheet,
}

/// The nine values around each cell of a row.
fn around<'a>([north, own, south]: [&'a [f32]; 3]) -> impl Iterator<Item = [[f32; 3]; 3]> + 'a {
    let three = |row: &'a [f32]| row.windows(3).filter_map(|w| <[f32; 3]>::try_from(w).ok());
    three(north)
        .zip(three(own))
        .zip(three(south))
        .map(|((n, o), s)| [n, o, s])
}

/// How much a flow changes the turning of the water at a cell by moving it. This is the form of
/// Arakawa, which neither creates nor destroys motion.
fn carried(p: [[f32; 3]; 3], q: [[f32; 3]; 3]) -> f32 {
    // Numbered like the keys of a keypad: 8 is north and 4 is west.
    let [[p7, p8, p9], [p4, _, p6], [p1, p2, p3]] = p;
    let [[q7, q8, q9], [q4, _, q6], [q1, q2, q3]] = q;
    let plain = (p6 - p4).mul_add(q2 - q8, (p8 - p2) * (q6 - q4));
    let across = p6.mul_add(q3 - q9, -p4 * (q1 - q7)) - p2.mul_add(q3 - q1, -p8 * (q9 - q7));
    let along = q2.mul_add(p3 - p1, -q8 * (p9 - p7)) - q6.mul_add(p3 - p9, -q4 * (p1 - p7));
    (plain + across + along) / 12.0
}

/// How far the four neighbours of a cell are above it, together.
fn uneven([north, south, west, east]: [f32; 4], own: f32) -> f32 {
    4.0_f32.mul_add(-own, north + south + west + east)
}

impl Sea {
    fn new(land: &dyn Fn(i16, i16) -> bool, wind: &Wind, open: &Coarse<f32>) -> Self {
        let wet = Sheet::from_fn(|x, y| if land(x, y) { 0.0 } else { 1.0 });
        // The push of the wind grows faster than its speed.
        let stress = |along: &Coarse<f32>| {
            Coarse::from_fn(|x, y| {
                let (east, south) = (wind.east.get(x, y), wind.south.get(x, y));
                along.get(x, y) * super::noise::length(east, south).mul_add(0.6, 0.4)
            })
        };
        let (east, south) = (stress(&wind.east), stress(&wind.south));
        let push = Sheet::from_fn(|x, y| {
            let (u, v) = (tile(x), tile(y));
            let turn = (south.at(u + 4.0, v) - south.at(u - 4.0, v))
                - (east.at(u, v + 4.0) - east.at(u, v - 4.0));
            (turn * PUSH * 0.25).clamp(-STRONGEST, STRONGEST)
        });
        let dry = |x: i16, y: i16| wet.get(x, y) < 0.5;
        // The surface goes to the right of the wind in the north and to the left in the south.
        // Where it leaves a coast, cold water rises.
        let rest = Sheet::from_fn(|x, y| {
            let (u, v) = (tile(x), tile(y));
            let warmth = open.at(u, v);
            let side = (v / -40.0).clamp(-1.0, 1.0);
            let away = (south.at(u, v) * -side, east.at(u, v) * side);
            let mut leaves = 0.0_f32;
            for reach in 1..=5_i16 {
                for (dx, dy) in [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)] {
                    let (a, b) = (dx.saturating_mul(reach), dy.saturating_mul(reach));
                    if dry(x.saturating_add(a), y.saturating_add(b)) {
                        let out = f32::from(dx).mul_add(-away.0, f32::from(dy) * -away.1);
                        leaves = leaves.max(out / f32::from(reach).mul_add(0.3, 0.7));
                    }
                }
            }
            leaves.min(1.0).mul_add(-UPWELLING, warmth)
        });
        Self {
            push,
            hill: Sheet::new(),
            turning: Sheet::new(),
            before: [Sheet::new(), Sheet::new()],
            warmth: rest.clone(),
            rest,
            wet,
        }
    }

    fn step(&mut self) {
        let Self {
            wet,
            push,
            hill,
            turning,
            before,
            ..
        } = self;
        let mut now = Sheet::new();
        now.change(|row, line| {
            let y = i16::try_from(row).unwrap_or(0);
            let latitude = tile(y) / 256.0;
            let turn = TURN * latitude.mul_add(-latitude, 1.0).max(0.05);
            let ice = (latitude.abs() - 0.8).max(0.0) * 0.2;
            let flows = around(hill.rows(row)).zip(around(turning.rows(row)));
            let given = push.row(row).iter().zip(wet.row(row));
            for ((now, (p, q)), (push, wet)) in line.iter_mut().zip(flows).zip(given) {
                let [[_, pn, _], [pw, p0, pe], [_, ps, _]] = p;
                let [[_, qn, _], [qw, q0, qe], [_, qs, _]] = q;
                let spin = STRETCH.mul_add(p0, q0);
                let rub =
                    STRETCH.mul_add(uneven([pn, ps, pw, pe], p0), uneven([qn, qs, qw, qe], q0));
                let change = (pe - pw).mul_add(-0.5 * turn, push - carried(p, q));
                // Fast water rubs harder, and so does water under ice.
                let speed = ((pe - pw).abs() + (ps - pn).abs()) * 0.5;
                let drag = speed.mul_add(ROUGH, DRAG + ice);
                *now = VISCOUS.mul_add(rub, LEAK.mul_add(-q0, drag.mul_add(-spin, change))) * wet;
            }
        });
        turning.change(|row, line| {
            let [last, older] = &*before;
            let past = last.row(row).iter().zip(older.row(row));
            for ((turning, now), (last, older)) in line.iter_mut().zip(now.row(row)).zip(past) {
                // The changes of three steps together keep the long waves from growing.
                let change = now.mul_add(23.0, last.mul_add(-16.0, 5.0 * older));
                *turning += TIME / 12.0 * change;
            }
        });
        before.swap(0, 1);
        let [last, _] = before;
        *last = now;
        let mut spare = Vec::new();
        for _ in 0..PASSES {
            hill.relax(&mut spare, turning, wet, (HASTE, STRETCH));
        }
    }

    /// Lets the water carry its heat for one step. The flow is given by `hill`.
    fn warm(&mut self) {
        let Self {
            wet,
            hill,
            warmth,
            rest,
            ..
        } = self;
        let old = warmth.clone();
        warmth.change(|row, line| {
            let near = around(hill.rows(row))
                .zip(around(old.rows(row)))
                .zip(around(wet.rows(row)));
            for ((warmth, ((p, t), wet)), rest) in line.iter_mut().zip(near).zip(rest.row(row)) {
                let [[_, pn, _], [pw, _, pe], [_, ps, _]] = p;
                let [[_, tn, _], [tw, t0, te], [_, ts, _]] = t;
                let [[_, n, _], [w, own, e], [_, s, _]] = wet;
                let (east, south) = ((pn - ps) * 0.5, (pe - pw) * 0.5);
                let slow = 0.95 / (LEAP * (east.abs() + south.abs())).max(0.95);
                let from = |there: f32, wet: f32| (there - t0) * wet;
                let across = if east > 0.0 { from(tw, w) } else { from(te, e) };
                let along = if south > 0.0 {
                    from(tn, n)
                } else {
                    from(ts, s)
                };
                let come = across.mul_add(east.abs(), along * south.abs());
                let mixed = (from(tn, n) + from(ts, s) + from(tw, w) + from(te, e)) * 0.02;
                let carried = come.mul_add(LEAP * slow, t0 + mixed);
                *warmth = if own > 0.5 {
                    (rest - carried).mul_add(LOSS, carried)
                } else {
                    *rest
                };
            }
        });
    }
}

pub fn currents(
    land: &dyn Fn(i16, i16) -> bool,
    wind: &Wind,
    open: &Coarse<f32>,
    progress: &Progress,
) -> Currents {
    let mut sea = Sea::new(land, wind, open);
    for _ in 0..10_u8 {
        for _ in 0..ROUNDS.div_euclid(10) {
            sea.step();
        }
        progress.tell(Step::Currents);
    }
    for _ in 0..HEATING {
        sea.warm();
    }
    progress.tell(Step::Heat);
    let hill = &sea.hill;
    let wet = |x, y| sea.wet.get(x, y) > 0.5;
    let near =
        |x: i16, y: i16, dx: i16, dy: i16| hill.get(x.saturating_add(dx), y.saturating_add(dy));
    // Coasts share the temperature of their sea.
    let own = |x: i16, y: i16, value: &dyn Fn(i16, i16) -> f32| {
        let mut sum = 0.0;
        for (dx, dy) in [(0_i16, 0_i16), (1, 0), (0, 1), (1, 1)] {
            let (u, v) = (
                x.saturating_mul(2).saturating_add(dx),
                y.saturating_mul(2).saturating_add(dy),
            );
            if wet(u, v) {
                sum += value(u, v);
            }
        }
        sum * 0.25
    };
    let gain = |x: i16, y: i16| sea.warmth.get(x, y) - open.at(tile(x), tile(y));
    let known = Coarse::from_fn(|x, y| own(x, y, &gain)).soften(2);
    let weight = Coarse::from_fn(|x, y| own(x, y, &|_, _| 1.0)).soften(2);
    let currents = Currents {
        east: Sheet::from_fn(|x, y| (near(x, y, 0, -1) - near(x, y, 0, 1)) * 0.5),
        south: Sheet::from_fn(|x, y| (near(x, y, 1, 0) - near(x, y, -1, 0)) * 0.5),
        glow: Sheet::from_fn(|x, y| sea.warmth.get(x, y) - open.at(tile(x), tile(y))),
        heat: Coarse::from_fn(|x, y| {
            let near = weight.get(x, y);
            known.get(x, y) / near.max(0.05) * (near * 2.0).min(1.0)
        }),
    };
    progress.tell(Step::Coasts);
    currents
}
