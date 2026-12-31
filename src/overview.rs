//! The whole map on one screen.

use crate::{
    mapgen::{columns, hash},
    player::Player,
    view::{GOLD, INK, WHITE, dpi, label, surface_color},
    world::{Block, Cell, HIGH, LOW, Ore, TOP, Terrain, World},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_circle, draw_rectangle,
    draw_texture_ex, screen_height, screen_width, vec2,
};

const SIDE: u16 = 512;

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
                Block::Floor(Terrain::Pine) => 0x2f_6a_4a,
                Block::Floor(Terrain::Boulder) => 0x86_84_7a,
                Block::Floor(Terrain::Deposit(Ore::Coal, _)) => 0x22_24_28,
                Block::Floor(Terrain::Deposit(Ore::Copper, _)) => 0xe2_6a_2c,
                Block::Floor(Terrain::Deposit(Ore::Iron, _)) => 0x3f_7f_c4,
                Block::Floor(Terrain::Deposit(Ore::Gold, _)) => 0xf2_c1_3a,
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
        label(&format!("World map {:05}", world.seed), 16.0, 31.0, GOLD);
        label(
            "Circle: you  ·  Square: start  ·  Tab to close",
            190.0,
            31.0,
            WHITE,
        );
    }
}
