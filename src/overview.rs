//! The whole map on one screen.

use crate::{
    layers::{Scale, along},
    mapgen::{Planet, columns, hash},
    player::Player,
    view::{FRESH, GOLD, INK, WHITE, dpi, label, region_color, surface_color},
    world::{Block, Cell, HIGH, LOW, TOP, Terrain, World},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_circle, draw_rectangle,
    draw_texture_ex, screen_height, screen_width, vec2,
};

const SIDE: u16 = 512;
const TROPICS: Scale = [0x5c_c0_c4, 0x3d_a4_ba, 0x2b_86_aa, 0x23_6c_92, 0x1c_54_7c];
/// The sea from the coast to the deep.
const DEPTHS: Scale = [0x45_98_ba, 0x35_84_ab, 0x2a_6f_9a, 0x22_5e_89, 0x1b_4d_76];

pub struct Overview(Texture2D);

/// The colors of the map, four bytes for each column.
pub fn pixels(world: &World) -> Vec<u8> {
    let height = |x: i16, y: i16| world.top(x, y, TOP).map_or(0, |(c, _)| c.2);
    columns()
        .flat_map(|(x, y)| {
            let Some((cell, block)) = world.top(x, y, TOP) else {
                return [0; 4];
            };
            let [shade, ..] = hash(x, y, world.seed);
            let color = Color::from_hex(match block {
                Block::Floor(Terrain::Oak) => 0x4a_7a_3a,
                Block::Floor(Terrain::Pine) => 0x2f_6a_4a,
                Block::Floor(Terrain::Palm) => 0x1f_66_38,
                Block::Floor(Terrain::Acacia) => 0x86_8f_3f,
                Block::Floor(Terrain::Cactus) => 0x5d_8f_58,
                Block::Floor(Terrain::Mangrove) => 0x2c_5c_44,
                Block::Floor(Terrain::Boulder) => 0x86_84_7a,
                Block::Ramp(_)
                    if cell.2 < 0 || world.block(Cell(x, y, cell.2)) == Some(Block::Air) =>
                {
                    0x14_18_1c
                }
                _ => surface_color(world, cell, block, shade),
            });
            // Light comes from the north-west, and high ground is brighter.
            let slope = cell
                .2
                .saturating_sub(height(x.saturating_sub(1), y.saturating_sub(1)));
            let light =
                f32::from(slope.clamp(-2, 2)).mul_add(0.13, f32::from(cell.2).mul_add(0.035, 0.84));
            let lit = |v: f32| (v * light).clamp(0.0, 1.0);
            Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0).into()
        })
        .collect()
}

/// The color of one tile of a planet.
pub fn tile_color(planet: &Planet, x: i16, y: i16) -> Color {
    let height = |x, y| planet.tile(x, y).map_or(0.0, |t| t.height);
    let Some(tile) = planet.tile(x, y) else {
        return INK;
    };
    if tile.ice {
        return Color::from_hex(0xcf_e4_ee);
    }
    if tile.region.ocean() {
        // The deeper, the darker, and the warmer, the greener.
        let ground = planet.ground.get(x, y).unwrap_or(0.0);
        let depth = (ground + 2.0) / -7.0;
        let warm = (planet.warmth.get(x, y).unwrap_or(0.0) - 14.0) / 10.0;
        let warm = warm.clamp(0.0, 1.0);
        let (cool, warmer) = (along(DEPTHS, depth), along(TROPICS, depth));
        let blend = |from: f32, to: f32| (to - from).mul_add(warm, from);
        return Color::new(
            blend(cool.r, warmer.r),
            blend(cool.g, warmer.g),
            blend(cool.b, warmer.b),
            1.0,
        );
    }
    if tile.lake {
        return Color::from_hex(region_color(tile.region, tile.province, 0));
    }
    if tile.river {
        return Color::from_hex(FRESH);
    }
    let [shade, ..] = hash(x, y, planet.seed);
    let color = Color::from_hex(region_color(tile.region, tile.province, shade));
    // Light comes from the north-west.
    let slope = tile.height - height(x.saturating_sub(1), y.saturating_sub(1));
    let light = slope
        .clamp(-1.5, 1.5)
        .mul_add(0.18, tile.height.mul_add(0.02, 0.92));
    let lit = |v: f32| (v * light).clamp(0.0, 1.0);
    Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0)
}

impl Overview {
    pub fn of(world: &World) -> Self {
        let texture = Texture2D::from_rgba8(SIDE, SIDE, &pixels(world));
        texture.set_filter(FilterMode::Linear);
        Self(texture)
    }

    pub fn draw(&self, world: &World, player: &Player) {
        let d = dpi();
        clear_background(INK);
        let side = 56.0f32
            .mul_add(-d, screen_height())
            .min(screen_width())
            .max(1.0);
        let left = (screen_width() - side) * 0.5;
        let top = 48.0 * d;
        let stretch = DrawTextureParams {
            dest_size: Some(vec2(side, side)),
            ..DrawTextureParams::default()
        };
        draw_texture_ex(
            &self.0,
            left,
            top,
            macroquad::prelude::Color::new(1.0, 1.0, 1.0, 1.0),
            stretch,
        );
        let span = f32::from(HIGH) - f32::from(LOW) + 1.0;
        let place = |cell: Cell| {
            let along = |v: i16| (f32::from(v) - f32::from(LOW) + 0.5) / span;
            (
                along(cell.0).mul_add(side, left),
                along(cell.1).mul_add(side, top),
            )
        };
        let (x, y) = place(world.start);
        draw_rectangle(
            5.0f32.mul_add(-d, x),
            5.0f32.mul_add(-d, y),
            10.0 * d,
            10.0 * d,
            INK,
        );
        draw_rectangle(
            3.0f32.mul_add(-d, x),
            3.0f32.mul_add(-d, y),
            6.0 * d,
            6.0 * d,
            WHITE,
        );
        let (x, y) = place(player.cell);
        draw_circle(x, y, 7.0 * d, INK);
        draw_circle(x, y, 5.0 * d, GOLD);
        let (x, y) = world.spot;
        label(&format!("Area {x}, {y}"), 16.0, 31.0, GOLD);
        label(
            "Circle: you  ·  Square: start  ·  Tab to close",
            190.0,
            31.0,
            WHITE,
        );
    }
}
