//! What the map of the planet can show: the regions, or one of their causes at a time.

use crate::{
    mapgen::{Planet, cooled, hash, wind},
    overview::tile_color,
    view::INK,
    world::{Province, Region},
};
use macroquad::prelude::Color;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Regions,
    Temperature,
    Rain,
    Currents,
    Rock,
    Plates,
}

/// Colors at even steps from the least to the most.
pub type Scale = [u32; 5];

const HEAT: Scale = [0x2b_3f_8c, 0x5a_9b_d4, 0xe8_e6_d0, 0xf0_a0_4b, 0xb8_32_2e];
/// Temperatures at both ends of the scale.
const HEAT_RANGE: (f32, f32) = (-20.0, 32.0);
const RAIN: Scale = [0xdc_bf_82, 0xc6_cf_8e, 0x6f_b5_8c, 0x2f_82_a8, 0x22_46_8a];
const STREAM: Scale = [0x4f_a3_f0, 0x3a_6f_9e, 0x2a_48_5c, 0x96_54_4c, 0xf0_74_50];
const ROCK: [(Province, u32, &str); 4] = [
    (Province::Basin, 0xc9_b0_7c, "Sandstone"),
    (Province::Belt, 0x7c_8f_a8, "Slate"),
    (Province::Lava, 0x5c_4f_5e, "Basalt"),
    (Province::Shield, 0xc4_85_7a, "Granite"),
];
const PLATES: [u32; 7] = [
    0xb5_7a_6a, 0x6a_94_b5, 0xa8_a3_5c, 0x86_70_a6, 0x5f_a0_82, 0xc0_98_5a, 0x8b_8f_98,
];

/// How to read the colors of a layer.
pub enum Legend {
    Scale(Scale, &'static str, &'static str),
    Kinds([(Province, u32, &'static str); 4]),
    Note(&'static str),
}

/// A color between those of a scale, for a share from 0 to 1.
pub fn along(scale: Scale, share: f32) -> Color {
    let place = share.clamp(0.0, 1.0) * 4.0;
    let mut color = Color::from_hex(scale[0]);
    for (step, next) in (0_u8..).zip(scale.into_iter().skip(1)) {
        let part = (place - f32::from(step)).clamp(0.0, 1.0);
        let next = Color::from_hex(next);
        let blend = |from: f32, to: f32| (to - from).mul_add(part, from);
        color = Color::new(
            blend(color.r, next.r),
            blend(color.g, next.g),
            blend(color.b, next.b),
            1.0,
        );
    }
    color
}

fn lit(color: Color, light: f32) -> Color {
    let lit = |v: f32| (v * light).clamp(0.0, 1.0);
    Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0)
}

impl Layer {
    pub const fn next(self) -> Self {
        match self {
            Self::Regions => Self::Temperature,
            Self::Temperature => Self::Rain,
            Self::Rain => Self::Currents,
            Self::Currents => Self::Rock,
            Self::Rock => Self::Plates,
            Self::Plates => Self::Regions,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Regions => "Regions",
            Self::Temperature => "Temperature",
            Self::Rain => "Rain and wind",
            Self::Currents => "Sea currents",
            Self::Rock => "Rock",
            Self::Plates => "Plates",
        }
    }

    pub const fn legend(self) -> Legend {
        match self {
            Self::Regions => Legend::Note("Press V to see the causes"),
            Self::Temperature => Legend::Scale(HEAT, "-20 °C", "32 °C"),
            Self::Rain => Legend::Scale(RAIN, "Dry", "Wet"),
            Self::Currents => Legend::Scale(STREAM, "Cold", "Warm"),
            Self::Rock => Legend::Kinds(ROCK),
            Self::Plates => Legend::Note("Mountains rise where they meet"),
        }
    }

    /// The color of one tile.
    pub fn color(self, planet: &Planet, x: i16, y: i16) -> Color {
        let Some(tile) = planet.tile(x, y).filter(|_| self != Self::Regions) else {
            return tile_color(planet, x, y);
        };
        let salt = tile.region.salt();
        let number = |grid: Option<f32>| grid.unwrap_or(0.0);
        let beside =
            [(-1, 0), (0, -1)].map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy)));
        let coast = beside
            .iter()
            .any(|(u, v)| planet.tile(*u, *v).is_some_and(|t| t.region.salt() != salt));
        // Light comes from the north-west, so that the mountains still show.
        let slope = planet
            .tile(x.saturating_sub(1), y.saturating_sub(1))
            .map_or(0.0, |t| tile.height - t.height);
        let relief = if salt {
            1.0
        } else {
            slope.clamp(-1.5, 1.5).mul_add(0.12, 1.0)
        };
        let color = match self {
            Self::Regions => INK,
            Self::Temperature => {
                let warmth = cooled(number(planet.warmth.get(x, y)), tile.height);
                let (low, high) = HEAT_RANGE;
                along(HEAT, (warmth - low) / (high - low))
            }
            Self::Rain => along(RAIN, number(planet.rain.get(x, y)) / 100.0),
            Self::Currents if salt => {
                along(STREAM, number(planet.current.get(x, y)).mul_add(0.8, 0.5))
            }
            Self::Currents => Color::from_hex(0x9a_9c_8a),
            Self::Rock if salt => Color::from_hex(0x24_3f_52),
            Self::Rock => ROCK
                .iter()
                .find(|(province, ..)| *province == tile.province)
                .map_or(INK, |(_, color, _)| Color::from_hex(*color)),
            Self::Plates => {
                let own = planet.plate.get(x, y);
                let edge = beside
                    .iter()
                    .any(|(u, v)| planet.plate.get(*u, *v).is_some_and(|p| Some(p) != own));
                if edge {
                    return Color::from_hex(0xff_f3_d0);
                }
                // There are seven plates in a row. Each row starts with another color.
                let own = usize::from(own.unwrap_or(0));
                let place = own
                    .saturating_add(own.div_euclid(7).saturating_mul(2))
                    .checked_rem(PLATES.len());
                let color = place
                    .and_then(|i| PLATES.get(i))
                    .map_or(INK, |c| Color::from_hex(*c));
                lit(color, if salt { 0.55 } else { 1.0 })
            }
        };
        let grain = f32::from(hash(x, y, planet.seed)[0]).mul_add(0.000_1, 0.987);
        lit(color, relief * grain * if coast { 0.6 } else { 1.0 })
    }

    /// Where the wind or the water goes at a place, east and south, if the layer shows it.
    pub fn stream(self, planet: &Planet, x: i16, y: i16) -> Option<(f32, f32)> {
        let pole = if y < 0 { -1.0 } else { 1.0 };
        let wind = wind(y);
        match self {
            // The air of the tropics and of the poles goes back to the equator, and the rest away.
            Self::Rain => Some((wind, wind * 0.4 * pole)),
            Self::Currents => {
                let sea = matches!(planet.tile(x, y)?.region, Region::Sea | Region::Shallows);
                let along = (planet.current.get(x, y)? * 1.8).clamp(-1.0, 1.0);
                // Warm water leaves the equator along the coasts, and cold water comes to it.
                sea.then_some(((1.0 - along.abs()) * wind, along * pole))
            }
            _ => None,
        }
        .filter(|(east, south)| east.abs() + south.abs() > 0.3)
    }
}
