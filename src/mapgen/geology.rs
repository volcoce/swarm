//! What lies under the ground: each province has its own stack of rock on a base of granite, and
//! each rock may hold its own ores.

use super::noise::smooth;
use crate::world::{Cell, Ore, Province, Rock, TOP, World};

/// The rock at a level. The layers wave, and they rise under the mountains.
pub fn layer(province: Province, cell: Cell, ground: i16, seed: u16) -> Rock {
    let wave = smooth(f32::from(cell.0), f32::from(cell.1), 60.0, 33, seed);
    let depth = f32::from(ground).mul_add(0.3, wave * 1.2) - f32::from(cell.2);
    let stack: &[(f32, Rock)] = match province {
        Province::Basin => &[(1.4, Rock::Sandstone), (6.0, Rock::Limestone)],
        Province::Belt => &[(2.6, Rock::Slate), (5.9, Rock::Gneiss)],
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
        (Rock::Earth | Rock::Sand | Rock::Ore(..), _) => None,
        _ => Some(Ore::Copper),
    }
}
