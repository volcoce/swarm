//! The whole map on one screen.

use crate::{
    chart::sea_color,
    foliage::crown_color,
    ground::{mix, region_color, water_color},
    mapgen::{Planet, Scene, columns, hash},
    player::Player,
    region::Salt,
    view::{GOLD, INK, WHITE, dpi, label, look_of, surface_color},
    world::{Block, Cell, HIGH, LOW, Province, TOP, Terrain, World},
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
                Block::Floor(Terrain::Plant(plant)) => {
                    let look = look_of(world, cell, plant, shade);
                    let white = world.sky.band(cell.2).snow > 6.0;
                    let ground = surface_color(world, cell, block, shade);
                    // Low plants let the ground show between them.
                    let part = if plant.tree() {
                        1.0
                    } else if look.hidden || white {
                        0.0
                    } else {
                        0.35
                    };
                    mix(ground, crown_color(&look, white), part)
                }
                Block::Floor(Terrain::Boulder) => 0x86_84_7a,
                Block::Ramp(_)
                    if cell.2 < 0 || world.block(Cell(x, y, cell.2)) == Some(Block::Air) =>
                {
                    0x14_18_1c
                }
                _ => surface_color(world, cell, block, shade),
            });
            // Light comes from the north-west, and high ground is brighter.
            let slope = height(x.saturating_add(2), y.saturating_add(2))
                .saturating_sub(height(x.saturating_sub(2), y.saturating_sub(2)));
            let light = f32::from(slope.clamp(-5, 5)).mul_add(0.07, 0.94);
            let lit = |v: f32| (v * light).clamp(0.0, 1.0);
            Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0).into()
        })
        .collect()
}

/// The color of a cell of a region or of a district.
pub fn scene_color(planet: &Planet, view: &Scene, (x, y): (i16, i16), shade: u8) -> Color {
    if view.salt(x, y) {
        if view.ice(planet, x, y) {
            return Color::from_hex(0xcf_e4_ee);
        }
        let ground = view.ground.get(x, y).unwrap_or(0.0);
        return sea_color(ground, view.read(&planet.warmth, x, y));
    }
    if view.wet.get(x, y) == Some(true) {
        let salt = view.brine.get(x, y).unwrap_or(Salt::Fresh);
        return Color::from_hex(water_color(salt));
    }
    let province = view.province.get(x, y).unwrap_or(Province::Basin);
    let (region, _) = view.biome(planet, x, y);
    let color = Color::from_hex(region_color(region, province, shade));
    if region.lake() {
        return color;
    }
    let light = 1.0 + view.light(x, y);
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
        let crate::mapgen::Place {
            tile,
            region,
            district,
            ..
        } = world.place;
        let place = [tile, region, district].map(|(x, y)| format!("{x},{y}"));
        label(&format!("Area {}", place.join(",")), 16.0, 31.0, GOLD);
        label(
            &format!(
                "{}  ·  {}  ·  1 km across  ·  T Faster  ·  Tab Close",
                world.sky.calendar(),
                world.sky.season(),
            ),
            330.0,
            31.0,
            WHITE,
        );
    }
}
