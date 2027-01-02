//! How a fire spreads from one column to the next. It needs something dry to burn, runs with the
//! wind, and never crosses water or bare rock.

use crate::{mapgen::length, world::Direction};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BinaryHeap},
};

/// Columns from its start that no fire ever leaves, so that the ground close by is enough to know it.
const LIMIT: i16 = 16;
/// How much a wind stretches a fire, and the strongest one that still makes a difference.
const LEAN: f32 = 0.4;
const STRONG: f32 = 2.5;

const WAYS: [Direction; 8] = [
    (1, 0),
    (0, 1),
    (-1, 0),
    (0, -1),
    (1, 1),
    (-1, 1),
    (-1, -1),
    (1, -1),
];

/// A fire that starts somewhere.
pub struct Fire {
    pub start: (i16, i16),
    /// How far it goes over usual ground without wind, in columns.
    pub reach: f32,
    /// Where the wind blows, east and south.
    pub wind: (f32, f32),
}

impl Fire {
    /// How many times faster it runs one way than without wind.
    fn push(&self, (dx, dy): Direction, far: f32) -> f32 {
        let (east, south) = self.wind;
        let force = length(east, south);
        let part = force.min(STRONG) / force.max(1e-3) * LEAN;
        let along = f32::from(dx).mul_add(east, f32::from(dy) * south) / far;
        (along * part).exp()
    }

    /// The columns that burn. The ground tells how well each one burns, 1 for dry grass, and nothing
    /// where it does not burn at all. Each comes with the time when it starts to burn, from 0 to 1.
    pub fn burn(&self, fuel: impl Fn(i16, i16) -> Option<f32>) -> Vec<((i16, i16), f32)> {
        let (x, y) = self.start;
        let at = |(dx, dy): Direction| fuel(x.saturating_add(dx), y.saturating_add(dy));
        // A strong wind makes it longer, and not wider. It burns out before it gets to the limit.
        let most = (length(self.wind.0, self.wind.1).min(STRONG) * LEAN).exp();
        let reach = self.reach.min((f32::from(LIMIT) - 1.0) / most);
        let mut done: BTreeMap<Direction, f32> = BTreeMap::new();
        let mut front = BinaryHeap::new();
        if at((0, 0)).is_some() {
            front.push(Reverse((0_u32, (0_i16, 0_i16))));
        }
        // Positive numbers keep their order as bits.
        while let Some(Reverse((spent, place))) = front.pop() {
            if done.contains_key(&place) {
                continue;
            }
            let part = f32::from_bits(spent) / reach.max(0.1);
            done.insert(place, part);
            for way in WAYS {
                let next = (place.0.saturating_add(way.0), place.1.saturating_add(way.1));
                let inside = next.0.abs() <= LIMIT && next.1.abs() <= LIMIT;
                if !inside || done.contains_key(&next) {
                    continue;
                }
                let Some(dry) = at(next) else {
                    continue;
                };
                // It does not slip between two columns of water.
                let sides = [(next.0, place.1), (place.0, next.1)];
                if way.0 != 0 && way.1 != 0 && sides.into_iter().all(|side| at(side).is_none()) {
                    continue;
                }
                let far = length(f32::from(way.0), f32::from(way.1));
                let cost = far / (dry.max(0.05) * self.push(way, far));
                let spent = f32::from_bits(spent) + cost;
                if spent <= reach {
                    front.push(Reverse((spent.to_bits(), next)));
                }
            }
        }
        done.into_iter()
            .map(|((dx, dy), part)| ((x.saturating_add(dx), y.saturating_add(dy)), part))
            .collect()
    }
}
