//! Where the plants of a planet come from. They evolve apart from each other on a few pieces of
//! land, and spread from there. Seas, deserts, ice and high ranges hold them back, so that the same
//! climate has other plants on another continent.

use super::{
    noise::{Grid, columns, disk},
    planet::Planet,
};
use crate::plants::{Habitat, Layer, Plant, Soil, homes, lands};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Where the plants of the Earth come from. This is its history, as its relief is.
const EARTH: [((i16, i16), u8); 6] = [
    ((-142, -119), lands::NORTH),
    ((-83, 28), lands::SOUTH),
    ((71, -148), lands::EURASIA),
    ((31, 0), lands::AFRICA),
    ((145, -48), lands::INDIES),
    ((190, 71), lands::OCEANIA),
];
/// Tiles between two places where a climate is looked at.
const SAMPLE: i16 = 7;

/// How hard each tile is to cross for the plants.
fn walls(planet: &Planet) -> Grid<f32> {
    Grid::from_fn(|x, y| {
        if planet.sea.get(x, y) == Some(true) {
            return 7.0;
        }
        let year = planet.year(x, y);
        let high = planet.surface.get(x, y).unwrap_or(0.0);
        let range = (high - 3.0).clamp(0.0, 5.0) * 1.5;
        let dry = (1.0 - year.rain() / year.thirst()).clamp(0.0, 0.8) * 4.0;
        let cold = ((10.0 - year.warmest()) * 0.4).clamp(0.0, 4.0);
        1.0 + range + dry + cold
    })
}

/// How far each tile lies from the closest heart, and the number of that heart.
struct Spread<'a> {
    planet: &'a Planet,
    walls: Grid<f32>,
    far: Grid<f32>,
    heart: Grid<u8>,
}

impl Spread<'_> {
    /// Lets the plants of another heart spread as far as no others came first.
    fn add(&mut self, from: (i16, i16), heart: u8) {
        self.far.set(from.0, from.1, 0.0);
        self.heart.set(from.0, from.1, heart);
        // The bits of positive numbers are in the same order as the numbers.
        let mut frontier = BinaryHeap::from([Reverse((0.0_f32.to_bits(), from))]);
        while let Some(Reverse((bits, (x, y)))) = frontier.pop() {
            let own = f32::from_bits(bits);
            if self.far.get(x, y).is_some_and(|known| known < own) {
                continue;
            }
            let (across, down) = self.planet.stretch(y);
            for (u, v, _) in disk(x, y, 1) {
                let Some(wall) = self.walls.get(u, v) else {
                    continue;
                };
                let step = match (u == x, v == y) {
                    (true, _) => 1.0 / down,
                    (_, true) => 1.0 / across,
                    _ => super::length(1.0 / across, 1.0 / down),
                };
                let total = step.mul_add(wall, own);
                if self.far.get(u, v).is_some_and(|known| total < known) {
                    self.far.set(u, v, total);
                    self.heart.set(u, v, heart);
                    frontier.push(Reverse((total.to_bits(), (u, v))));
                }
            }
        }
    }
}

/// How well the plants of a part of the world would do at a tile.
fn promise(planet: &Planet, (x, y): (i16, i16), lands: u8) -> f32 {
    let Some(tile) = planet.tile(x, y) else {
        return 0.0;
    };
    let place = Habitat {
        year: planet.year(x, y),
        homes: homes(tile.region),
        lands,
        soil: Soil::Plain,
    };
    [Layer::Tree, Layer::Bush, Layer::Herb]
        .into_iter()
        .map(|layer| {
            let found = Plant::suited(&place, |p| p.species().layer() == layer);
            found.iter().map(|f| f.1).sum::<f32>().min(2.0)
        })
        .sum()
}

/// Every order of a list.
fn orders(list: &[u8]) -> Vec<Vec<u8>> {
    if list.is_empty() {
        return vec![Vec::new()];
    }
    let mut all = Vec::new();
    for first in list {
        let rest: Vec<_> = list.iter().copied().filter(|v| v != first).collect();
        for mut order in orders(&rest) {
            order.insert(0, *first);
            all.push(order);
        }
    }
    all
}

/// The part of the world that the plants of each tile come from.
pub fn draw(planet: &Planet) -> Grid<u8> {
    let mut spread = Spread {
        planet,
        walls: walls(planet),
        far: Grid::new(f32::MAX),
        heart: Grid::new(0),
    };
    if planet.real {
        for (from, heart) in EARTH {
            spread.add(from, heart);
        }
        return spread.heart;
    }
    let sampled = |v: i16| v.rem_euclid(SAMPLE) == 0;
    let good: Vec<_> = columns()
        .filter(|(x, y)| {
            sampled(*x)
                && sampled(*y)
                && planet.sea.get(*x, *y) != Some(true)
                && planet.year(*x, *y).warmest() > 8.0
        })
        .collect();
    for heart in 0..6_u8 {
        // Each one lies as far as possible from those before it.
        let from = good.iter().max_by(|a, b| {
            let far = |at: &(i16, i16)| spread.far.get(at.0, at.1).unwrap_or(0.0);
            far(a).total_cmp(&far(b)).then(b.cmp(a))
        });
        if let Some(from) = from {
            spread.add(*from, heart);
        }
    }
    // Plants of the warm lands come from the warm lands.
    let mut scores = [[0.0_f32; 6]; 6];
    for (x, y) in &good {
        let heart = spread.heart.get(*x, *y).unwrap_or(0);
        if let Some(line) = scores.get_mut(usize::from(heart)) {
            for (score, lands) in line.iter_mut().zip(lands::EACH) {
                *score += promise(planet, (*x, *y), lands);
            }
        }
    }
    let score = |order: &Vec<u8>| -> f32 {
        let pairs = scores.iter().zip(order);
        pairs
            .filter_map(|(line, lands)| {
                let place = lands::EACH.iter().position(|l| l == lands)?;
                line.get(place)
            })
            .sum()
    };
    let best = orders(&lands::EACH)
        .into_iter()
        .max_by(|a, b| score(a).total_cmp(&score(b)));
    let best = best.unwrap_or_default();
    Grid::from_fn(|x, y| {
        let heart = spread.heart.get(x, y).unwrap_or(0);
        best.get(usize::from(heart)).copied().unwrap_or(lands::ALL)
    })
}
