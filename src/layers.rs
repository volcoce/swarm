//! What the map of the planet can show: the biomes, or one of their causes at a time.

use crate::{
    flow::Field,
    mapgen::{Climate, Grid, LEVEL, Planet, Sheet, Wind, cooled, hash},
    plans::HEIGHTS,
    view::INK,
    world::Province,
};
use macroquad::prelude::Color;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Layer {
    Regions,
    Heights,
    Climate,
    Temperature,
    /// One day in the northern summer and in the northern winter.
    WindJuly,
    WindJanuary,
    /// Rain of these two seasons.
    July,
    January,
    Drainage,
    /// What the rivers have laid down over the ages.
    Deposits,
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
/// The height at the end of the scale, in meters.
const HIGHEST: f32 = 6_000.0;
const SOIL: Scale = [0x3a_6e_74, 0x6f_98_78, 0xb9_bd_86, 0xcf_a0_66, 0xa8_64_40];
const STREAM: Scale = [0x4a_9c_ec, 0x2c_5a_8c, 0x14_28_3c, 0x78_3a_38, 0xe8_6c_4c];
const MUD: Scale = [0xd9_d2_c0, 0xd8_b8_7c, 0xb8_88_4c, 0x80_5a_34, 0x4c_36_24];
/// Most mud on the scale, in meters.
const DEEPEST: f32 = 300.0;
/// Pressure of the air, from storms to calm weather.
const PRESSURE: Scale = [0x2a_2c_60, 0x26_54_70, 0x2e_60_52, 0x86_6a_30, 0x90_3e_28];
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
    pub const ALL: [Self; 13] = [
        Self::Regions,
        Self::Heights,
        Self::Climate,
        Self::Temperature,
        Self::WindJuly,
        Self::WindJanuary,
        Self::July,
        Self::January,
        Self::Drainage,
        Self::Deposits,
        Self::Currents,
        Self::Rock,
        Self::Plates,
    ];

    pub const fn next(self) -> Self {
        match self {
            Self::Regions => Self::Heights,
            Self::Heights => Self::Climate,
            Self::Climate => Self::Temperature,
            Self::Temperature => Self::WindJuly,
            Self::WindJuly => Self::WindJanuary,
            Self::WindJanuary => Self::July,
            Self::July => Self::January,
            Self::January => Self::Drainage,
            Self::Drainage => Self::Deposits,
            Self::Deposits => Self::Currents,
            Self::Currents => Self::Rock,
            Self::Rock => Self::Plates,
            Self::Plates => Self::Regions,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Regions => "Biomes",
            Self::Heights => "Heights",
            Self::Climate => "Köppen climates",
            Self::Temperature => "Temperature",
            Self::WindJuly => "Wind on a day in July",
            Self::WindJanuary => "Wind on a day in January",
            Self::July => "Rain in July",
            Self::January => "Rain in January",
            Self::Drainage => "Drainage",
            Self::Deposits => "River deposits",
            Self::Currents => "Sea currents",
            Self::Rock => "Rock",
            Self::Plates => "Plates",
        }
    }

    pub const fn legend(self) -> Legend {
        match self {
            Self::Regions => Legend::Note("Point at the map for a name"),
            Self::Heights => Legend::Scale(HEIGHTS, "0 m", "6000 m"),
            Self::Climate => Legend::Climates,
            Self::Temperature => Legend::Scale(HEAT, "-20 °C", "32 °C"),
            Self::WindJuly | Self::WindJanuary => Legend::Scale(PRESSURE, "Low", "High"),
            Self::July | Self::January => Legend::Scale(RAIN, "Dry", "Wet"),
            Self::Drainage => Legend::Scale(SOIL, "Soaked", "Drained"),
            Self::Deposits => Legend::Scale(MUD, "None", "300 m"),
            Self::Currents => Legend::Scale(STREAM, "Cold", "Warm"),
            Self::Rock => Legend::Kinds(ROCK),
            Self::Plates => Legend::Note("Mountains mark their edges"),
        }
    }

    /// The color of one tile.
    pub fn color(self, planet: &Planet, x: i16, y: i16) -> Color {
        let Some(tile) = planet.tile(x, y) else {
            return INK;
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
            Self::Heights | Self::Climate | Self::Drainage | Self::Deposits | Self::Rock
                if salt =>
            {
                Color::from_hex(0x24_3f_52)
            }
            // The square root tells the plains apart, where most of the land lies.
            Self::Heights => along(HEIGHTS, (tile.height * LEVEL / HIGHEST).max(0.0).sqrt()),
            Self::Climate => {
                let climate = planet.climate(x, y).unwrap_or(Climate::Tundra);
                Color::from_hex(climate.card().2)
            }
            Self::WindJuly | Self::WindJanuary => {
                let pressure = &self.day(planet).pressure;
                along(
                    PRESSURE,
                    pressure.at(f32::from(x), f32::from(y)).mul_add(0.36, 0.5),
                )
            }
            Self::July | Self::January => {
                let [july, january] = &planet.rains;
                let rain = if self == Self::July { july } else { january };
                // The square root tells apart the dry places, where a little rain matters more.
                along(RAIN, (number(rain.get(x, y)) / 320.0).max(0.0).sqrt())
            }
            Self::Drainage => along(SOIL, number(planet.drainage.get(x, y)) / 100.0),
            Self::Deposits => along(
                MUD,
                (number(planet.silt.get(x, y)) * LEVEL / DEEPEST).sqrt(),
            ),
            // No one sees the water move under the ice.
            Self::Currents if tile.ice => Color::from_hex(0x6c_84_94),
            Self::Currents if salt => {
                let heat = planet.air.sea.glow.at(f32::from(x), f32::from(y));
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

    fn day(self, planet: &Planet) -> &Wind {
        let [july, january] = &planet.air.days;
        if self == Self::WindJuly {
            july
        } else {
            january
        }
    }

    /// The movement of the air or of the water, if the layer shows it.
    pub fn field(self, planet: &Planet) -> Option<Field> {
        let grid = |value: &(dyn Fn(f32, f32) -> f32 + Sync)| {
            Grid::from_fn(|x, y| value(f32::from(x), f32::from(y)))
        };
        match self {
            Self::WindJuly | Self::WindJanuary => {
                let wind = self.day(planet);
                Some(Field {
                    east: grid(&|x, y| wind.east.at(x, y) * 0.26),
                    south: grid(&|x, y| wind.south.at(x, y) * 0.26),
                    fast: 0.75,
                })
            }
            Self::Currents => {
                let sea = &planet.air.sea;
                let open = |x: i16, y: i16| {
                    let tile = planet.tile(x, y);
                    f32::from(u8::from(tile.is_some_and(|t| t.region.ocean() && !t.ice)))
                };
                let flow = |sheet: &Sheet| {
                    Grid::from_fn(|x, y| sheet.at(f32::from(x), f32::from(y)) * 1.1 * open(x, y))
                };
                Some(Field {
                    east: flow(&sea.east),
                    south: flow(&sea.south),
                    fast: 0.4,
                })
            }
            _ => None,
        }
    }

    /// Where the plate goes at a place, east and south, on the map of the plates. The longest
    /// arrow has a length of 1.
    pub fn drift(self, planet: &Planet, x: i16, y: i16) -> Option<(f32, f32)> {
        let plate = usize::from(planet.plate.get(x, y).filter(|_| self == Self::Plates)?);
        let (east, south) = planet.drift.get(plate).copied()?;
        let whole = east.mul_add(east, south * south).sqrt();
        let scale = whole.max(1.0);
        (whole > 0.12).then_some((east / scale, south / scale))
    }
}
