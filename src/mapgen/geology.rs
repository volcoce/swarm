//! What lies under the ground: each province has its own stack of rock on a base of granite, and
//! each rock may hold its own ores. The common ones come first, and the others lie deeper.

use super::noise::Anchor;
use crate::world::{Cell, Ore, Province, Rock, World};

/// Depth in levels down to which each layer goes. Below the last one lies granite.
const fn stack(province: Province) -> &'static [(i16, Rock)] {
    match province {
        Province::Basin => &[(13, Rock::Sandstone), (40, Rock::Limestone)],
        Province::Belt => &[(16, Rock::Slate), (42, Rock::Gneiss)],
        Province::Lava => &[(17, Rock::Basalt), (36, Rock::Sandstone)],
        Province::Shield => &[],
    }
}

/// The level from which the layers of a column are counted. They wave, and rise only a little
/// under the hills, so that valleys cut into the older ones.
pub fn cover(x: i16, y: i16, ground: i16, middle: i16, anchor: Anchor) -> i16 {
    let (u, v) = (f32::from(x), f32::from(y));
    let wave = anchor
        .smooth(u, v, 150.0, 33)
        .mul_add(9.0, anchor.smooth(u, v, 47.0, 37) * 3.0);
    let rise = f32::from(ground.saturating_sub(middle)) * 0.35;
    let shift = (-200..=200_i16).find(|z| f32::from(*z) >= wave + rise);
    middle.saturating_add(shift.unwrap_or(0))
}

/// The rock at a level of a column.
pub fn layer(province: Province, cover: i16, z: i16) -> Rock {
    let depth = cover.saturating_sub(z);
    stack(province)
        .iter()
        .find(|(limit, _)| depth < *limit)
        .map_or(Rock::Granite, |(_, rock)| *rock)
}

/// The rock of a layer, also where a cave has emptied it.
pub fn layer_at(world: &World, cell: Cell) -> Rock {
    match world.column(cell.0, cell.1) {
        Some(column) if cell.2 < column.ground => layer(column.province, column.cover, cell.2),
        _ => Rock::Earth,
    }
}

/// The ore that a kind of rock may hold at a depth below the ground. Coal needs rock laid down by
/// water. Copper comes close to the surface, iron lies deeper, and gold only in deep granite.
pub const fn ore_in(rock: Rock, depth: i16, luck: u32) -> Option<Ore> {
    let ore = match (rock, luck % 10) {
        (Rock::Limestone, 0..=4) | (Rock::Sandstone, 0..=5) => Ore::Coal,
        (Rock::Limestone, 5..=8)
        | (Rock::Sandstone, 6..=7)
        | (Rock::Basalt, 0..=4)
        | (Rock::Slate | Rock::Gneiss | Rock::Granite, 0..=1) => Ore::Iron,
        (Rock::Granite, 2..=3) => Ore::Gold,
        // Most of the granite holds nothing.
        (Rock::Granite, 5..=9) | (Rock::Earth | Rock::Sand | Rock::Ore(..), _) => return None,
        _ => Ore::Copper,
    };
    let least = match ore {
        Ore::Copper => 2,
        Ore::Coal => 6,
        Ore::Iron => 12,
        Ore::Gold => 30,
    };
    if depth >= least { Some(ore) } else { None }
}
