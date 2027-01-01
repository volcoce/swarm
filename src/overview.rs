//! The ground around the player on one screen.

use crate::{
    chart::sea_color,
    foliage::crown_color,
    ground::{mix, region_color, water_color},
    mapgen::{Planet, Scene, disk},
    player::Player,
    region::Salt,
    view::{GOLD, INK, WHITE, age_of, dpi, label, look_of, surface_color},
    world::{Block, Cell, HIGH, LOW, Province, TOP, Terrain, World},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_circle, draw_rectangle,
    draw_texture_ex, screen_height, screen_width, vec2,
};

const SIDE: u16 = 960;

pub struct Overview(Texture2D);

/// The crown that covers each column as seen from above: its height and its color.
fn crowns(world: &World) -> Vec<(f32, u32)> {
    let side = usize::from(SIDE);
    let mut cover = vec![(0.0, 0); side.saturating_mul(side)];
    for (x, y) in World::columns() {
        let Some((cell, Block::Floor(Terrain::Plant(plant) | Terrain::Sapling(plant)))) =
            world.top(x, y, TOP)
        else {
            continue;
        };
        if !plant.tree() {
            continue;
        }
        let [shade, ..] = world.luck(x, y);
        let look = look_of(world, cell, plant, shade);
        let color = crown_color(&look, world.sky.band(cell.2).snow > 6.0);
        let species = plant.species();
        let height = species.height(age_of(world, cell));
        let crown = species.crown(height).max(0.4);
        // Bare branches hide little.
        let crown = if look.bare { crown * 0.6 } else { crown };
        for (u, v, far) in disk(x, y, 4) {
            let along = |v: i16| {
                let v = v.checked_sub(LOW).filter(|v| *v >= 0)?;
                Some(usize::from(v.unsigned_abs())).filter(|v| *v < side)
            };
            let slot = along(v)
                .zip(along(u))
                .and_then(|(v, u)| cover.get_mut(v.checked_mul(side)?.checked_add(u)?));
            if let Some(slot) = slot.filter(|s| far <= crown && s.0 < height) {
                // The edge of a crown lies in the shade of its top.
                let dark = far / crown * 0.3;
                *slot = (height, mix(color, 0x1c_30_20, dark));
            }
        }
    }
    cover
}

/// The colors of the map, four bytes for each column.
pub fn pixels(world: &World) -> Vec<u8> {
    let crowns = crowns(world);
    let height = |x: i16, y: i16| world.top(x, y, TOP).map_or(0, |(c, _)| c.2);
    World::columns()
        .zip(crowns)
        .flat_map(|((x, y), (tall, crown))| {
            let Some((cell, block)) = world.top(x, y, TOP) else {
                return [0; 4];
            };
            let block = world.today(cell, block);
            let [shade, ..] = world.luck(x, y);
            let color = Color::from_hex(match block {
                _ if tall > 0.0 => crown,
                Block::Floor(Terrain::Plant(plant)) => {
                    let look = look_of(world, cell, plant, shade);
                    let white = world.sky.band(cell.2).snow > 6.0;
                    let ground = surface_color(world, cell, block, shade);
                    // Low plants let the ground show between them.
                    let part = if look.hidden || white { 0.0 } else { 0.35 };
                    mix(ground, crown_color(&look, white), part)
                }
                Block::Floor(Terrain::Boulder) => 0x86_84_7a,
                // The way down into a tunnel.
                Block::Ramp(_) if world.column(x, y).is_some_and(|c| cell.2 < c.ground) => {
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

/// The place where the player started.
fn mark((x, y): (f32, f32)) {
    for (half, color) in [(5.0, INK), (3.0, WHITE)] {
        let half = half * dpi();
        draw_rectangle(x - half, y - half, half * 2.0, half * 2.0, color);
    }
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
        let near = |v: i16| (LOW..=HIGH).contains(&v);
        if near(world.start.0) && near(world.start.1) {
            mark(place(world.start));
        }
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
        label(&format!("Start {}", place.join(",")), 16.0, 31.0, GOLD);
        label(
            &format!(
                "{}  ·  {}  ·  2 km across  ·  T Faster  ·  Tab Close",
                world.sky.calendar(),
                world.sky.season(),
            ),
            330.0,
            31.0,
            WHITE,
        );
    }
}
