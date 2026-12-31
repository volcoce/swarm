//! The history of the crust. Plates carry the continents for three ages. The crust of the sea is
//! born where plates part, grows heavy with time, and sinks under its neighbor where they meet.
//! Continents that meet fold into ranges. Each age breaks the crust along other lines, so that the
//! ranges of the ages before end up far from any border, and worn.

use super::{
    air::north,
    coarse::{CELLS, Coarse, cells},
    noise::{chance, length, rough},
};

/// Ages, and steps in each of them. A step stands for a few million years.
const AGES: i16 = 3;
const STEPS: i16 = 24;
/// Plates of an age, from west to east and from north to south.
const ACROSS: i16 = 4;
const DOWN: i16 = 3;
/// Slowest and fastest plate, in cells for each step.
const PACE: (f32, f32) = (0.3, 0.85);
/// Share of the planet that the continents cover at first.
const LAND: f32 = 0.6;
/// Rows next to the poles that continents do not enter.
const POLE: i16 = 14;
/// What is left of a range and of its volcanoes after each step.
const WEAR: f32 = 0.982;
const COOL: f32 = 0.93;
const SPOTS: i16 = 9;
/// Cells between two volcanoes of a row of islands, and steps until the sea covers them.
const ISLE_STEP: f32 = 2.3;
const ISLE_LIFE: f32 = 24.0;

#[derive(Clone, Copy, Default)]
pub struct Crust {
    pub plate: u8,
    pub land: bool,
    /// The step in which it was born, and the last one in which it folded.
    born: f32,
    grew: f32,
    /// How high it is folded, and how much lava rose through it. Both go from 0 to 1.
    pub fold: f32,
    pub melt: f32,
}

#[derive(Clone, Copy, Default)]
struct Plate {
    /// Its movement in a step, east and south.
    east: f32,
    south: f32,
    /// Part of the movement that is still too small to change cells.
    rest: (f32, f32),
}

/// A volcano over a hot spot, or one that its plate has carried away.
#[derive(Clone, Copy)]
pub struct Volcano {
    pub x: f32,
    pub y: f32,
    pub born: f32,
    pub land: bool,
}

pub struct History {
    pub crust: Coarse<Crust>,
    plates: Vec<Plate>,
    pub volcanoes: Vec<Volcano>,
    spots: Vec<(f32, f32)>,
    now: f32,
    turn: i16,
    seed: u16,
}

/// Noise that meets itself around the planet.
fn around(x: f32, y: f32, scale: f32, layers: u8, purpose: u8, seed: u16) -> f32 {
    let wide = f32::from(CELLS);
    let share = ((x / wide - 0.75) * 4.0).clamp(0.0, 1.0);
    let here = rough(x, y, scale, layers, purpose, seed);
    if share <= 0.0 {
        return here;
    }
    let there = rough(x - wide, y, scale, layers, purpose, seed);
    (there - here).mul_add(share, here)
}

/// The shorter way around the planet from one place to another.
fn across(from: f32, to: f32) -> f32 {
    let wide = f32::from(CELLS);
    let way = to - from;
    if way > wide * 0.5 {
        way - wide
    } else if way < wide * -0.5 {
        way + wide
    } else {
        way
    }
}

/// The cell that holds a place given in cells.
fn cell(x: f32, y: f32) -> Option<(i16, i16)> {
    let find = |place: f32| (0..CELLS).find(|v| place < f32::from(*v) + 1.0);
    Some((find(x)?, find(y)?)).filter(|_| x >= 0.0 && y >= 0.0)
}

impl History {
    pub fn new(turn: i16, seed: u16) -> Self {
        // Each draw reads other places of the same noise.
        let far = f32::from(turn) * 300.0;
        let ground = Coarse::from_fn(|x, y| {
            let high = around(f32::from(x), f32::from(y) + far, 34.0, 4, 70, seed);
            (north(y).abs() - 0.62).max(0.0).mul_add(-2.6, high)
        });
        let mut heights: Vec<f32> = cells().map(|(x, y)| ground.get(x, y)).collect();
        heights.sort_by(|a, b| b.total_cmp(a));
        let count = f32::from(CELLS) * f32::from(CELLS) * LAND;
        let limit = (0_u16..)
            .zip(&heights)
            .find(|(i, _)| f32::from(*i) >= count)
            .map_or(0.0, |(_, h)| *h);
        let crust = Coarse::from_fn(|x, y| {
            let land = ground.get(x, y) > limit;
            let old = around(f32::from(x), f32::from(y) + far, 26.0, 2, 71, seed).abs();
            Crust {
                land,
                born: -30.0,
                grew: -60.0,
                // Roots of ranges older than these ages.
                fold: if land {
                    old.mul_add(-6.0, 0.6).max(0.0)
                } else {
                    0.0
                },
                ..Crust::default()
            }
        });
        let spot = |n: i16, purpose| {
            let row = turn.saturating_mul(16).saturating_add(9);
            chance(n, row, purpose, seed)
        };
        let mut history = Self {
            crust,
            plates: Vec::new(),
            volcanoes: Vec::new(),
            spots: (0..SPOTS)
                .map(|n| (spot(n, 44) * 127.0, spot(n, 45).mul_add(84.0, 22.0)))
                .collect(),
            now: 0.0,
            turn,
            seed,
        };
        for age in 0..AGES {
            history.break_up(age);
            for step in 0..STEPS {
                history.step(step);
            }
        }
        history.crack();
        history
    }

    /// Breaks the crust into new plates.
    fn break_up(&mut self, age: i16) {
        let seed = self.seed;
        let start = self
            .turn
            .saturating_mul(16)
            .saturating_add(age.saturating_mul(4));
        let luck = |u: i16, v: i16, purpose| chance(u, v.saturating_add(start), purpose, seed);
        let span = |along: i16, count: i16, luck: f32| {
            (f32::from(along) + luck.mul_add(0.8, 0.1)) * f32::from(CELLS) / f32::from(count)
        };
        let middles: Vec<_> = (0..DOWN)
            .flat_map(|v| (0..ACROSS).map(move |u| (u, v)))
            .map(|(u, v)| {
                (
                    span(u, ACROSS, luck(u, v, 35)),
                    span(v, DOWN, luck(u, v, 36)),
                )
            })
            .collect();
        let shift = f32::from(start) * 40.0;
        self.crust = Coarse::from_fn(|x, y| {
            let mut own = self.crust.get(x, y);
            let (u, v) = (f32::from(x), f32::from(y));
            let bend = |purpose| around(u, v + shift, 24.0, 3, purpose, seed) * 13.0;
            let (u, v) = (u + bend(37), v + bend(38));
            let away = |place: &(f32, f32)| length(across(u, place.0), place.1 - v);
            own.plate = (0_u8..)
                .zip(&middles)
                .min_by(|(_, a), (_, b)| away(a).total_cmp(&away(b)))
                .map_or(0, |(i, _)| i);
            own
        });
        self.plates = (0..DOWN)
            .flat_map(|v| (0..ACROSS).map(move |u| (u, v)))
            .map(|(u, v)| {
                let way = (
                    luck(u, v, 41).mul_add(2.0, -1.0),
                    luck(u, v, 42).mul_add(2.0, -1.0),
                );
                let pace = (PACE.1 - PACE.0).mul_add(luck(u, v, 43), PACE.0);
                let whole = length(way.0, way.1).max(0.1);
                Plate {
                    east: way.0 / whole * pace,
                    south: way.1 / whole * pace,
                    rest: (0.0, 0.0),
                }
            })
            .collect();
    }

    fn plate(&self, index: u8) -> Plate {
        self.plates
            .get(usize::from(index))
            .copied()
            .unwrap_or_default()
    }

    /// Moves every plate once.
    fn step(&mut self, step: i16) {
        self.now += 1.0;
        let edge = CELLS.saturating_sub(POLE);
        for (x, y) in cells().filter(|(_, y)| *y < POLE || *y >= edge) {
            let own = self.crust.get(x, y);
            if let Some(plate) = self
                .plates
                .get_mut(usize::from(own.plate))
                .filter(|_| own.land)
            {
                plate.south = if y < POLE {
                    plate.south.max(0.05)
                } else {
                    plate.south.min(-0.05)
                };
            }
        }
        let whole = |rest: &mut f32| {
            let move_by = if *rest > 0.5 {
                1_i16
            } else if *rest < -0.5 {
                -1
            } else {
                0
            };
            *rest -= f32::from(move_by);
            move_by
        };
        let shifts: Vec<_> = self
            .plates
            .iter_mut()
            .map(|p| {
                p.rest = (p.rest.0 + p.east, p.rest.1 + p.south);
                (whole(&mut p.rest.0), whole(&mut p.rest.1))
            })
            .collect();
        self.meet(&shifts, step);
        self.erupt();
    }

    /// Puts every piece of crust in its new place, and settles what happens where two meet.
    fn meet(&mut self, shifts: &[(i16, i16)], step: i16) {
        let mut next: Coarse<Option<Crust>> = Coarse::new(None);
        let (mut push, mut melt) = (Coarse::new(0.0_f32), Coarse::new(0.0_f32));
        for (x, y) in cells() {
            let own = self.crust.get(x, y);
            let shift = shifts.get(usize::from(own.plate)).copied();
            let (dx, dy) = shift.unwrap_or_default();
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if !(0..CELLS).contains(&v) {
                continue;
            }
            let Some(other) = next.get(u, v) else {
                next.set(u, v, Some(own));
                continue;
            };
            let (stays, fold, lava) = match (own.land, other.land) {
                (true, true) => {
                    self.slow(own.plate, other.plate);
                    let own_stays = own.fold > other.fold;
                    (if own_stays { own } else { other }, 1.5, 0.0)
                }
                (true, false) => (own, 0.8, 0.8),
                (false, true) => (other, 0.8, 0.8),
                // The older crust is colder and heavier.
                (false, false) => (if own.born > other.born { own } else { other }, 0.0, 1.0),
            };
            push.set(u, v, push.get(u, v) + fold);
            melt.set(u, v, melt.get(u, v) + lava);
            next.set(u, v, Some(stays));
        }
        let (push, melt) = (push.soften(3), melt.soften(1));
        self.crust = Coarse::from_fn(|x, y| {
            let mut own = next.get(x, y).unwrap_or_else(|| self.newborn(x, y, step));
            let (push, melt) = (push.get(x, y), melt.get(x, y));
            if own.land && push > 0.02 {
                own.fold += push * 0.55 * (1.0 - own.fold).max(0.0);
                if push > 0.08 {
                    own.grew = self.now;
                }
            }
            own.fold *= WEAR;
            own.melt = (melt * 0.6).mul_add((1.0 - own.melt).max(0.0), own.melt) * COOL;
            own
        });
    }

    /// Lava fills the gap where two plates part, and hardens on both sides in turn.
    fn newborn(&self, x: i16, y: i16, step: i16) -> Crust {
        let left = self.crust.get(x, y).plate;
        let near = [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)].map(|(dx, dy)| {
            self.crust
                .get(x.saturating_add(dx), y.saturating_add(dy))
                .plate
        });
        let other = near.into_iter().find(|p| *p != left).unwrap_or(left);
        Crust {
            plate: if step.rem_euclid(2) == 0 { left } else { other },
            born: self.now,
            grew: -60.0,
            ..Crust::default()
        }
    }

    /// Continents that meet hold each other back.
    fn slow(&mut self, a: u8, b: u8) {
        let (one, two) = (self.plate(a), self.plate(b));
        let mean = ((one.east + two.east) * 0.5, (one.south + two.south) * 0.5);
        for index in [a, b] {
            if let Some(plate) = self.plates.get_mut(usize::from(index)) {
                plate.east = (mean.0 - plate.east).mul_add(0.012, plate.east);
                plate.south = (mean.1 - plate.south).mul_add(0.012, plate.south);
            }
        }
    }

    /// Hot spots stay in place while the plates move over them.
    fn erupt(&mut self) {
        let wide = f32::from(CELLS);
        let mut left = Vec::new();
        for volcano in &self.volcanoes {
            let Some((x, y)) = cell(volcano.x, volcano.y) else {
                continue;
            };
            let below = self.crust.get(x, y);
            let plate = self.plate(below.plate);
            let old = self.now - volcano.born > if volcano.land { 5.0 } else { ISLE_LIFE };
            // Volcanoes sink with their crust.
            if !old && below.land == volcano.land {
                left.push(Volcano {
                    x: (volcano.x + plate.east).rem_euclid(wide),
                    y: volcano.y + plate.south,
                    ..*volcano
                });
            }
        }
        for (x, y) in &self.spots {
            let far = |v: &Volcano| length(across(*x, v.x), v.y - y);
            if left.iter().all(|v| far(v) > ISLE_STEP) {
                let below = cell(*x, *y).map(|(u, v)| self.crust.get(u, v));
                left.push(Volcano {
                    x: *x,
                    y: *y,
                    born: self.now,
                    land: below.is_some_and(|c| c.land),
                });
            }
        }
        self.volcanoes = left;
    }

    /// The largest continent begins to break in two. The sea has not entered the crack yet.
    fn crack(&mut self) {
        let count = |plate: u8| {
            cells()
                .map(|(x, y)| self.crust.get(x, y))
                .filter(|c| c.land && c.plate == plate)
                .count()
        };
        let plates = u8::try_from(self.plates.len()).unwrap_or(0);
        let Some(largest) = (0..plates).max_by_key(|p| count(*p)) else {
            return;
        };
        // The middle of its land, measured from one of its cells.
        let own = |x, y| {
            let crust = self.crust.get(x, y);
            crust.land && crust.plate == largest
        };
        let Some(first) = cells().find(|(x, y)| own(*x, *y)) else {
            return;
        };
        let mut sum = (0.0_f32, 0.0_f32, 0.0_f32);
        for (x, y) in cells().filter(|(x, y)| own(*x, *y)) {
            let (dx, dy) = (across(f32::from(first.0), f32::from(x)), f32::from(y));
            sum = (sum.0 + dx, sum.1 + dy, sum.2 + 1.0);
        }
        let middle = (f32::from(first.0) + sum.0 / sum.2, sum.1 / sum.2);
        let plate = self.plate(largest);
        // The crack runs across the way of the plate.
        let whole = length(plate.east, plate.south).max(0.01);
        let way = (plate.east / whole, plate.south / whole);
        self.plates.push(Plate {
            east: way.0.mul_add(0.35, plate.east),
            south: way.1.mul_add(0.35, plate.south),
            ..plate
        });
        self.crust = Coarse::from_fn(|x, y| {
            let mut crust = self.crust.get(x, y);
            let (u, v) = (f32::from(x), f32::from(y));
            let bend = around(u, v, 18.0, 2, 72, self.seed) * 7.0;
            let ahead = across(middle.0, u).mul_add(way.0, (v - middle.1) * way.1) + bend;
            if crust.plate == largest && ahead > 0.0 {
                crust.plate = plates;
            }
            crust
        });
    }

    /// The movement of each plate.
    pub fn drift(&self) -> Vec<(f32, f32)> {
        self.plates.iter().map(|p| (p.east, p.south)).collect()
    }

    /// Steps since a piece of crust was born, and since it folded.
    pub fn age(&self, crust: Crust) -> f32 {
        self.now - crust.born
    }

    pub fn calm(&self, crust: Crust) -> f32 {
        self.now - crust.grew
    }

    /// What is left of a volcano, from 1 when it is new to 0 when the sea covers it.
    pub fn fresh(&self, volcano: Volcano) -> f32 {
        1.0 - (self.now - volcano.born) / ISLE_LIFE
    }

    /// How fast the land opens at a place, from 0 to 1.
    pub fn opening(&self, x: i16, y: i16) -> f32 {
        let own = self.crust.get(x, y);
        let plate = self.plate(own.plate);
        [(1_i16, 0_i16), (-1, 0), (0, 1), (0, -1)]
            .into_iter()
            .map(|(dx, dy)| {
                let other = self.crust.get(x.saturating_add(dx), y.saturating_add(dy));
                if other.plate == own.plate || !other.land || !own.land {
                    return 0.0;
                }
                let beside = self.plate(other.plate);
                (beside.east - plate.east)
                    .mul_add(f32::from(dx), (beside.south - plate.south) * f32::from(dy))
            })
            .fold(0.0, f32::max)
            .min(0.35)
            / 0.35
    }

    /// How many cells to turn the planet so that the edge of its map crosses as little land as
    /// possible.
    pub fn seam(&self) -> i16 {
        let land = |x: i16| {
            (-5..=5_i16)
                .flat_map(|dx| (0..CELLS).map(move |y| (dx, y)))
                .filter(|(dx, y)| self.crust.get(x.saturating_add(*dx), *y).land)
                .count()
        };
        (0..CELLS).min_by_key(|x| land(*x)).unwrap_or(0)
    }
}
