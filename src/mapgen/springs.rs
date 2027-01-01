//! Where the water of the ground comes out again. It sinks through rock full of cracks until tight
//! rock stops it, and leaves the hill there, or in a hollow at its foot. From there a rill runs down
//! to the next water, if it is close.

use super::{
    koppen::Year,
    noise::{Anchor, Grid, HIGH, LOW, columns},
    scene::Stream,
    water::AROUND,
};
use crate::{moist::Drains, region::Region, world::Rock};
use std::collections::BTreeMap;

/// Columns along a square that has one spring at most. With the hill and the rill of a spring, it has
/// to fit into the margin of a plot.
const SQUARE: i16 = 56;
/// How far a hill may stand from its spring, and the levels that it rises above it.
const HILL: i16 = 12;
const RISE: i16 = 3;
/// Columns that a rill runs at most before it sinks away.
const LONG: u8 = 24;
/// Columns of level ground in a row after which the water has sunk away.
const FLAT: u8 = 9;
/// Columns to the closest other water.
const APART: f32 = 7.0;
/// Cubic meters in a second of a rill.
const TRICKLE: f32 = 0.006;
const SIDES: [(i16, i16); 4] = [(0, 1), (1, 0), (0, -1), (-1, 0)];

/// What the springs need to know about the ground.
pub struct Ground<'a> {
    pub level: &'a Grid<i16>,
    pub water: &'a Grid<bool>,
    pub region: &'a Grid<Region>,
    /// Distance to the closest water.
    pub far: &'a Grid<f32>,
    /// The rock at a level of a column.
    pub rock: &'a dyn Fn(i16, i16, i16) -> Rock,
    pub year: Year,
    pub anchor: Anchor,
}

/// A column that the water of a spring runs through.
#[derive(Clone, Copy, Debug)]
pub struct Trickle {
    pub at: (i16, i16),
    /// Where it goes, east and south, and how many steps it has come from the spring.
    pub way: (f32, f32),
    pub steps: u8,
}

impl Ground<'_> {
    fn level(&self, x: i16, y: i16) -> Option<i16> {
        self.level.get(x, y)
    }

    fn drains(&self, (x, y): (i16, i16), level: i16) -> Drains {
        let region = self.region.get(x, y).unwrap_or(Region::Mountain);
        Drains::of(region, (self.rock)(x, y, level))
    }

    /// How likely the water comes out in a column, or nothing where it cannot.
    fn odds(&self, x: i16, y: i16) -> Option<f32> {
        let own = self.level(x, y)?;
        let region = self.region.get(x, y)?;
        let barred = region.wetland()
            || region.peak()
            || matches!(region, Region::Beach | Region::Glacier | Region::Ocean(_));
        if barred || self.water.get(x, y)? || self.far.get(x, y)? < APART {
            return None;
        }
        // The water must not run off on all sides.
        let beside = |(dx, dy): (i16, i16)| {
            self.level(x.saturating_add(dx), y.saturating_add(dy))
                .unwrap_or(own)
        };
        let lower = AROUND.iter().filter(|way| beside(**way) < own).count();
        if lower > 2 {
            return None;
        }
        // A hill stands above it.
        let hill = SIDES.into_iter().find_map(|(dx, dy)| {
            let at = (
                x.saturating_add(dx.saturating_mul(HILL)),
                y.saturating_add(dy.saturating_mul(HILL)),
            );
            let high = self.level(at.0, at.1)?;
            (high >= own.saturating_add(RISE)).then_some((at, high))
        })?;
        let above = self.drains(hill.0, hill.1.saturating_sub(4));
        let below = self.drains((x, y), own.saturating_sub(4));
        let contact = match (above, below) {
            (Drains::Fast, Drains::Slow | Drains::Fair) | (Drains::Fair, Drains::Slow) => 1.0,
            (Drains::Fast, Drains::Fast) => 0.6,
            (Drains::Fair, _) => 0.5,
            (Drains::Slow, _) => 0.3,
        };
        Some(contact)
    }

    /// The way down from a spring to the next water. Without one close by, the water sinks away at
    /// the end.
    fn run(&self, from: (i16, i16)) -> Vec<Trickle> {
        let mut rill = Vec::<Trickle>::new();
        let mut at = from;
        let mut flat = 0_u8;
        for steps in 0..LONG {
            let Some(own) = self.level(at.0, at.1) else {
                break;
            };
            let next = SIDES
                .into_iter()
                .map(|way| {
                    (
                        way,
                        (at.0.saturating_add(way.0), at.1.saturating_add(way.1)),
                    )
                })
                .filter(|(_, next)| {
                    // It never folds back on itself.
                    let apart = |old: (i16, i16)| {
                        old.0
                            .abs_diff(next.0)
                            .saturating_add(old.1.abs_diff(next.1))
                            > 1
                    };
                    rill.iter().all(|old| apart(old.at))
                })
                .filter_map(|(way, next)| {
                    let level = self.level(next.0, next.1)?;
                    let far = self.far.get(next.0, next.1)?.min(f32::from(LONG));
                    // The closest water lies where the ground goes down.
                    (level <= own).then_some((way, next, f32::from(level).mul_add(6.0, far)))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2));
            let Some((way, next, _)) = next.filter(|_| flat < FLAT) else {
                rill.push(Trickle {
                    at,
                    way: (0.0, 0.0),
                    steps,
                });
                break;
            };
            rill.push(Trickle {
                at,
                way: (f32::from(way.0), f32::from(way.1)),
                steps,
            });
            if self.water.get(next.0, next.1) == Some(true) {
                break;
            }
            let falls = self.level(next.0, next.1).is_some_and(|level| level < own);
            flat = if falls { 0 } else { flat.saturating_add(1) };
            at = next;
        }
        rill
    }

    /// The springs of an area, each with its rill. They stand where they do in the next plot.
    pub fn find(&self) -> Vec<Trickle> {
        let wet = self.year.rain() / self.year.thirst().max(1.0);
        // Water below ground that never thaws stays there.
        if self.year.warmth < 0.0 {
            return Vec::new();
        }
        let often = wet.mul_add(0.35, 0.05).min(0.5);
        let mut best: BTreeMap<(i32, i32), (f32, (i16, i16))> = BTreeMap::new();
        for (x, y) in columns() {
            let inside = |v: i16| v > LOW + HILL && v < HIGH - HILL;
            if !inside(x) || !inside(y) {
                continue;
            }
            let Some(odds) = self.odds(x, y) else {
                continue;
            };
            let (east, south) = self.anchor.at(x, y);
            let side = i32::from(SQUARE);
            let square = (east.div_euclid(side), south.div_euclid(side));
            let value = self.anchor.chance(x, y, 171).mul_add(0.3, odds);
            let own = best.entry(square).or_insert((0.0, (x, y)));
            if value > own.0 {
                *own = (value, (x, y));
            }
        }
        best.into_values()
            .filter(|(value, (x, y))| self.anchor.chance(*x, *y, 172) < often * value.min(1.0))
            .flat_map(|(_, at)| self.run(at))
            .collect()
    }
}

impl Trickle {
    /// The water of the rill there.
    pub const fn stream(&self) -> Stream {
        Stream {
            flow: TRICKLE,
            middle: 1.0,
            way: self.way,
        }
    }
}
