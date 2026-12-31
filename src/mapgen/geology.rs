//! What lies under the ground: large provinces, each with its own stack of rock on a base of
//! granite, and the ores that each rock may hold.
//!
//! A province follows from the land above it. Folded rock carries the mountains, old seabeds fill
//! the lowlands, and the country between is either worn granite or an old field of lava.

use super::noise::{Grid, chance, columns, length, roll, smooth};
use crate::world::{Cell, HIGH, LOW, Ore, Province, Rock, TOP, World};

/// Distance between the middles of two provinces.
const SPAN: i16 = 128;

/// The province of every column.
pub fn provinces(level: &Grid<i16>, seed: u16) -> Grid<Province> {
    let places = || LOW.div_euclid(SPAN)..=HIGH.div_euclid(SPAN);
    let middle = |place: i16, purpose: u8, other: i16| {
        let shift = chance(place, other, purpose, seed).mul_add(0.6, 0.2);
        (f32::from(place) + shift) * f32::from(SPAN)
    };
    let mut sites: Vec<(f32, f32, f32, i16, i16)> = places()
        .flat_map(|v| places().map(move |u| (u, v)))
        .map(|(u, v)| (0.0, middle(u, 35, v), middle(v, 36, u), u, v))
        .collect();
    let owner = |x: i16, y: i16, sites: &[(f32, f32, f32, i16, i16)]| {
        let (u, v) = (f32::from(x), f32::from(y));
        let bend = |purpose| smooth(u, v, 50.0, purpose, seed) * 22.0;
        let (u, v) = (u + bend(37), v + bend(38));
        sites
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| length(a.1 - u, a.2 - v).total_cmp(&length(b.1 - u, b.2 - v)))
            .map_or(0, |(i, _)| i)
    };
    let owners = Grid::from_fn(|x, y| owner(x, y, &sites));
    let mut sums = vec![(0.0_f32, 0.0_f32); sites.len()];
    for (x, y) in columns() {
        let sum = owners.get(x, y).and_then(|i| sums.get_mut(i));
        if let (Some(sum), Some(level)) = (sum, level.get(x, y)) {
            *sum = (sum.0 + f32::from(level), sum.1 + 1.0);
        }
    }
    for (site, (total, count)) in sites.iter_mut().zip(sums) {
        site.0 = total / count.max(1.0);
    }
    // From the lowest land to the highest. Every map gets all four.
    let mut order: Vec<_> = (0..sites.len()).zip(&sites).collect();
    order.sort_by(|a, b| a.1.0.total_cmp(&b.1.0));
    let count = order.len();
    let basins = count.saturating_mul(3).div_euclid(8);
    let belts = count.saturating_mul(3).div_euclid(4);
    let mut between: Vec<_> = order
        .iter()
        .take(belts)
        .skip(basins)
        .map(|(i, site)| (roll(site.3, site.4, 39, seed), *i))
        .collect();
    between.sort_unstable();
    let shields = between.len().div_euclid(2);
    let mut kinds = vec![Province::Basin; count];
    for (i, _) in order.iter().skip(belts) {
        if let Some(kind) = kinds.get_mut(*i) {
            *kind = Province::Belt;
        }
    }
    for (rank, (_, i)) in between.into_iter().enumerate() {
        if let Some(kind) = kinds.get_mut(i) {
            *kind = if rank < shields {
                Province::Shield
            } else {
                Province::Lava
            };
        }
    }
    Grid::from_fn(|x, y| {
        owners
            .get(x, y)
            .and_then(|i| kinds.get(i))
            .copied()
            .unwrap_or(Province::Basin)
    })
}

/// The rock at a level. The layers wave, and they rise under the mountains.
pub fn layer(province: Province, cell: Cell, ground: i16, seed: u16) -> Rock {
    let wave = smooth(f32::from(cell.0), f32::from(cell.1), 60.0, 33, seed);
    let depth = f32::from(ground).mul_add(0.3, wave * 1.2) - f32::from(cell.2);
    let stack: &[(f32, Rock)] = match province {
        Province::Basin => &[(1.4, Rock::Sandstone), (6.0, Rock::Limestone)],
        Province::Belt => &[(2.6, Rock::Slate), (6.2, Rock::Gneiss)],
        Province::Lava => &[(2.8, Rock::Basalt), (5.6, Rock::Sandstone)],
        Province::Shield => &[],
    };
    stack
        .iter()
        .find(|(limit, _)| depth < *limit)
        .map_or(Rock::Granite, |(_, rock)| *rock)
}

/// The rock of a layer, also where a cave has emptied it.
pub fn layer_at(world: &World, cell: Cell) -> Rock {
    let ground = world
        .top(cell.0, cell.1, TOP)
        .map_or(0, |(c, _)| c.2.max(0));
    match world.province(cell.0, cell.1) {
        Some(province) if cell.2 < ground => layer(province, cell, ground, world.seed),
        _ => Rock::Earth,
    }
}

/// The ore that a kind of rock may hold. Coal needs rock laid down by water, and gold granite.
pub const fn ore_in(rock: Rock, luck: u32) -> Option<Ore> {
    match (rock, luck % 10) {
        (Rock::Limestone, 0..=4) | (Rock::Sandstone, 0..=5) => Some(Ore::Coal),
        (Rock::Limestone, 5..=8)
        | (Rock::Sandstone, 6..=7)
        | (Rock::Basalt, 0..=4)
        | (Rock::Slate | Rock::Gneiss, 0..=1)
        | (Rock::Granite, 0..=2) => Some(Ore::Iron),
        (Rock::Granite, 3..=7) => Some(Ore::Gold),
        (Rock::Earth | Rock::Ore(..), _) => None,
        _ => Some(Ore::Copper),
    }
}
