//! What the map of the planet can show: the biomes, or one of their causes at a time.

use crate::{
    mapgen::{Climate, Planet, cooled, hash},
    overview::tile_color,
    view::INK,
    world::Province,
};
use macroquad::prelude::Color;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Regions,
    Climate,
    Temperature,
    /// Rain and wind in the northern summer and in the northern winter.
    July,
    January,
    Drainage,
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
const SOIL: Scale = [0x3a_6e_74, 0x6f_98_78, 0xb9_bd_86, 0xcf_a0_66, 0xa8_64_40];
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
    /// The climates of the chosen area.
    Climates,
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
            Self::Regions => Self::Climate,
            Self::Climate => Self::Temperature,
            Self::Temperature => Self::July,
            Self::July => Self::January,
            Self::January => Self::Drainage,
            Self::Drainage => Self::Currents,
            Self::Currents => Self::Rock,
            Self::Rock => Self::Plates,
            Self::Plates => Self::Regions,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Regions => "Biomes",
            Self::Climate => "Köppen climates",
            Self::Temperature => "Temperature",
            Self::July => "Rain and wind in July",
            Self::January => "Rain and wind in January",
            Self::Drainage => "Drainage",
            Self::Currents => "Sea currents",
            Self::Rock => "Rock",
            Self::Plates => "Plates",
        }
    }

    pub const fn legend(self) -> Legend {
        match self {
            Self::Regions => Legend::Note("Press V to see the causes"),
            Self::Climate => Legend::Climates,
            Self::Temperature => Legend::Scale(HEAT, "-20 °C", "32 °C"),
            Self::July | Self::January => Legend::Scale(RAIN, "Dry", "Wet"),
            Self::Drainage => Legend::Scale(SOIL, "Soaked", "Drained"),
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
        let salt = tile.region.ocean();
        let number = |grid: Option<f32>| grid.unwrap_or(0.0);
        let beside =
            [(-1, 0), (0, -1)].map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy)));
        let coast = beside.iter().any(|(u, v)| {
            planet
                .tile(*u, *v)
                .is_some_and(|t| t.region.ocean() != salt)
        });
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
            Self::Climate | Self::Drainage | Self::Rock if salt => Color::from_hex(0x24_3f_52),
            Self::Climate => {
                let climate = planet.climate(x, y).unwrap_or(Climate::Tundra);
                Color::from_hex(climate.card().2)
            }
            Self::July | Self::January => {
                let [july, january] = &planet.rains;
                let rain = if self == Self::July { july } else { january };
                // The square root tells apart the dry places, where a little rain matters more.
                along(RAIN, (number(rain.get(x, y)) / 320.0).max(0.0).sqrt())
            }
            Self::Drainage => along(SOIL, number(planet.drainage.get(x, y)) / 100.0),
            Self::Currents if salt => {
                let heat = planet.air.sea.heat.at(f32::from(x), f32::from(y));
                along(STREAM, heat.mul_add(0.08, 0.5))
            }
            Self::Currents => Color::from_hex(0x9a_9c_8a),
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
                let place = usize::from(own.unwrap_or(0)).checked_rem(PLATES.len());
                let color = place
                    .and_then(|i| PLATES.get(i))
                    .map_or(INK, |c| Color::from_hex(*c));
                lit(color, if salt { 0.55 } else { 1.0 })
            }
        };
        let grain = f32::from(hash(x, y, planet.seed)[0]).mul_add(0.000_1, 0.987);
        lit(color, relief * grain * if coast { 0.6 } else { 1.0 })
    }

    /// Where the wind, the water or the plate goes at a place, east and south, if the layer shows
    /// it. The longest arrow has a length of 1.
    pub fn stream(self, planet: &Planet, x: i16, y: i16) -> Option<(f32, f32)> {
        let (u, v) = (f32::from(x), f32::from(y));
        let [july, january] = &planet.air.winds;
        let (east, south) = match self {
            Self::July => (july.east.at(u, v), july.south.at(u, v)),
            Self::January => (january.east.at(u, v), january.south.at(u, v)),
            Self::Currents if planet.tile(x, y)?.region.ocean() => {
                let sea = &planet.air.sea;
                (sea.east.at(u, v) * 1.6, sea.south.at(u, v) * 1.6)
            }
            Self::Plates => {
                let plate = usize::from(planet.plate.get(x, y)?);
                planet.drift.get(plate).copied()?
            }
            _ => return None,
        };
        let whole = east.mul_add(east, south * south).sqrt();
        let scale = whole.max(1.0);
        (whole > 0.12).then_some((east / scale, south / scale))
    }
}
