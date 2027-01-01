//! What the map around the player can show besides the ground itself: the biomes or the heights,
//! each with the words to read it.

use crate::{
    ground::{region_color, water_color},
    hud::panel,
    layers::{Scale, along},
    mapgen::AREA,
    view::{WHITE, dpi, label},
    world::{Block, HIGH, LOW, Region, TOP, Terrain, World},
};
use macroquad::prelude::{Color, draw_rectangle, screen_width};

/// From the lowest ground to the highest.
pub const HEIGHTS: Scale = [0x3f_7d_4e, 0xa9_bf_6a, 0xe6_d3_8c, 0xb0_7a_4c, 0xf4_f0_ea];
/// Meters between two lines of the same height, from which one is chosen.
const STEPS: [f32; 6] = [4.0, 10.0, 20.0, 50.0, 100.0, 200.0];
/// Lines on a map, at most.
const LINES: f32 = 12.0;
const MARGIN: f32 = 14.0;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Plan {
    #[default]
    Ground,
    Biomes,
    Heights,
}

/// How to read a map.
pub enum Key {
    None,
    /// The color and the name of each biome, and how many hundredths of the map it covers.
    Biomes(Vec<(u32, &'static str, u32)>),
    /// The lowest and the highest ground above the sea, and the meters between two lines.
    Heights(f32, f32, f32),
}

/// The ground of a column, as far as these maps show it.
struct Spot {
    height: f32,
    region: Region,
    /// The color of the biome, and that of the water if there is some.
    color: u32,
    water: Option<u32>,
}

fn spot(world: &World, x: i16, y: i16) -> Option<Spot> {
    let column = world.column(x, y)?;
    let (cell, block) = world.top(x, y, TOP)?;
    let wet = matches!(
        world.today(cell, block),
        Block::Floor(Terrain::Water | Terrain::Ford | Terrain::Ice)
    );
    Some(Spot {
        height: f32::from(column.ground.saturating_add(world.datum)) * AREA,
        region: column.region,
        color: region_color(column.region, column.province, 128),
        water: wet.then(|| water_color(column.salt)),
    })
}

impl Plan {
    pub const ALL: [(Self, &'static str); 3] = [
        (Self::Ground, "Ground"),
        (Self::Biomes, "Biomes"),
        (Self::Heights, "Heights"),
    ];

    pub const fn next(self) -> Self {
        match self {
            Self::Ground => Self::Biomes,
            Self::Biomes => Self::Heights,
            Self::Heights => Self::Ground,
        }
    }

    /// The colors of the biomes or of the heights, four bytes for each column, and their key.
    pub fn paint(self, world: &World) -> (Vec<u8>, Key) {
        let spots: Vec<_> = World::columns().map(|(x, y)| spot(world, x, y)).collect();
        let dry = || spots.iter().flatten().filter(|spot| spot.water.is_none());
        let low = dry().map(|s| s.height).fold(f32::MAX, f32::min);
        let high = dry()
            .map(|s| s.height)
            .fold(f32::MIN, f32::max)
            .max(low + AREA);
        let step = STEPS
            .into_iter()
            .find(|step| (high - low) / step <= LINES)
            .unwrap_or(500.0);
        let height = |x: i16, y: i16| {
            let column = world.column(x.clamp(LOW, HIGH), y.clamp(LOW, HIGH));
            column.map_or(0.0, |c| {
                f32::from(c.ground.saturating_add(world.datum)) * AREA
            })
        };
        let colors = World::columns()
            .zip(&spots)
            .flat_map(|((x, y), spot)| -> [u8; 4] {
                let Some(spot) = spot else {
                    return [0; 4];
                };
                if let Some(water) = spot.water {
                    return Color::from_hex(water).into();
                }
                let next = |by: i16| height(x.saturating_add(by), y.saturating_add(by));
                let slope = ((next(4) - next(-4)) / AREA).clamp(-8.0, 8.0);
                let (color, light) = if self == Self::Heights {
                    let color = along(HEIGHTS, (spot.height - low) / (high - low));
                    let band = |height: f32| (height / step).floor();
                    let line = [(1, 0), (0, 1)].into_iter().any(|(dx, dy)| {
                        let beside = height(x.saturating_add(dx), y.saturating_add(dy));
                        (band(beside) - band(spot.height)).abs() > 0.5
                    });
                    (color, if line { 0.62 } else { slope.mul_add(0.02, 1.0) })
                } else {
                    (Color::from_hex(spot.color), slope.mul_add(0.035, 1.0))
                };
                let lit = |v: f32| (v * light).clamp(0.0, 1.0);
                Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0).into()
            });
        let bytes = colors.collect();
        if self == Self::Heights {
            return (bytes, Key::Heights(low, high, step));
        }
        let all = u32::try_from(dry().count()).unwrap_or(1).max(1);
        let mut kinds: Vec<_> = Region::ALL
            .into_iter()
            .filter_map(|region| {
                let color = dry().find(|s| s.region == region)?.color;
                let count = dry().filter(|s| s.region == region).count();
                let share = u32::try_from(count).unwrap_or(0).saturating_mul(100);
                let share = share.saturating_add(all.div_euclid(2)).div_euclid(all);
                Some((color, region.name(), share.max(1)))
            })
            .collect();
        kinds.sort_by_key(|(_, _, share)| std::cmp::Reverse(*share));
        (bytes, Key::Biomes(kinds))
    }
}

impl Key {
    /// Writes it in the upper right corner.
    pub fn draw(&self) {
        let d = dpi();
        let right = screen_width() / d - MARGIN;
        match self {
            Self::None => {}
            Self::Biomes(kinds) => {
                let rows = f32::from(u8::try_from(kinds.len()).unwrap_or(u8::MAX));
                let x = right - 340.0;
                panel(x, MARGIN, 340.0, rows.mul_add(24.0, 16.0));
                let mut line = MARGIN + 26.0;
                for (color, name, share) in kinds {
                    let color = Color::from_hex(*color);
                    draw_rectangle((x + 12.0) * d, (line - 12.0) * d, 14.0 * d, 14.0 * d, color);
                    label(name, x + 36.0, line, WHITE);
                    label(&format!("{share:>3} %"), x + 282.0, line, WHITE);
                    line += 24.0;
                }
            }
            Self::Heights(low, high, step) => {
                let x = right - 200.0;
                panel(x, MARGIN, 200.0, 208.0);
                for row in 0..40_u8 {
                    let share = f32::from(row) / 39.0;
                    let y = share.mul_add(-136.0, MARGIN + 148.0);
                    let color = along(HEIGHTS, share);
                    draw_rectangle((x + 12.0) * d, y * d, 18.0 * d, 4.0 * d, color);
                }
                label(&format!("{high} m"), x + 42.0, MARGIN + 26.0, WHITE);
                label(&format!("{low} m"), x + 42.0, MARGIN + 152.0, WHITE);
                label("above the sea", x + 42.0, MARGIN + 90.0, WHITE);
                label(
                    &format!("A line every {step} m"),
                    x + 12.0,
                    MARGIN + 190.0,
                    WHITE,
                );
            }
        }
    }
}
