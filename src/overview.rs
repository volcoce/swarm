//! The ground around the player on one screen.

use crate::{
    chart::sea_color,
    foliage::crown_color,
    ground::{mix, region_color, water_color},
    hud::{panel, plate},
    keys::{Action, Keys},
    mapgen::{Planet, Scene, disk},
    plans::{Key, Plan},
    player::Player,
    region::Salt,
    scape::Scape,
    view::{GOLD, INK, WHITE, age_of, dpi, label, look_of, surface_color},
    world::{Block, Cell, HIGH, LOW, Province, TOP, Terrain, World},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_circle, draw_rectangle,
    draw_texture_ex, screen_height, screen_width, vec2,
};

const SIDE: u16 = 960;
const DARK_ICE: u32 = 0x4c_76_94;

pub struct Overview {
    texture: Texture2D,
    plan: Plan,
    key: Key,
}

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
        let look = look_of(&Scape::north(world), cell, plant, shade);
        let color = crown_color(&look, world.sky.band(cell.2).snow > 6.0);
        let species = plant.species();
        let height = species.height(age_of(&Scape::north(world), cell));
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
    let colors: Vec<(Option<u32>, bool)> = World::columns()
        .zip(crowns)
        .map(|((x, y), (tall, crown))| {
            let Some((cell, block)) = world.top(x, y, TOP) else {
                return (None, true);
            };
            let block = world.today(cell, block);
            let [shade, ..] = world.luck(x, y);
            let wet = matches!(
                block,
                Block::Floor(Terrain::Water | Terrain::Ford | Terrain::Ice)
            );
            let color = match block {
                // The ground shows a little between the crowns.
                _ if tall > 0.0 => mix(
                    crown,
                    surface_color(&Scape::north(world), cell, block, 128),
                    0.45,
                ),
                Block::Floor(Terrain::Plant(plant)) => {
                    let look = look_of(&Scape::north(world), cell, plant, shade);
                    let white = world.sky.band(cell.2).snow > 6.0;
                    let ground = surface_color(&Scape::north(world), cell, block, shade);
                    // Low plants let the ground show between them.
                    let part = if look.hidden || white { 0.0 } else { 0.35 };
                    mix(ground, crown_color(&look, white), part)
                }
                Block::Floor(Terrain::Boulder) => 0x86_84_7a,
                // Pale ice would draw the eye more than the land.
                _ if wet && world.frozen(cell) => mix(
                    surface_color(&Scape::north(world), cell, block, 128),
                    DARK_ICE,
                    0.5,
                ),
                // The way down into a tunnel is for the player to find.
                Block::Ramp(_) if world.column(x, y).is_some_and(|c| cell.2 < c.ground) => {
                    return (None, wet);
                }
                _ => surface_color(&Scape::north(world), cell, block, 128),
            };
            (Some(color), wet)
        })
        .collect();
    let even = even(&colors);
    World::columns()
        .zip(even)
        .flat_map(|((x, y), color)| -> [u8; 4] {
            // Light comes from the north-west, and shows the hills more than single steps.
            let side = |by: i16| {
                let (u, v) = (x.saturating_add(by), y.saturating_add(by));
                height(u.clamp(LOW, HIGH), v.clamp(LOW, HIGH))
            };
            let near = f32::from(side(2).saturating_sub(side(-2)).clamp(-5, 5));
            let wide = f32::from(side(9).saturating_sub(side(-9)).clamp(-12, 12));
            let light = near
                .mul_add(0.05, wide.mul_add(0.035, 0.97))
                .clamp(0.55, 1.35);
            let lit = |v: f32| (v * light).clamp(0.0, 1.0);
            Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0).into()
        })
        .collect()
}

/// Mixes each color with those around it, so that a wood is one surface and not a cloud of dots.
/// Water and land stay apart.
fn even(colors: &[(Option<u32>, bool)]) -> Vec<Color> {
    let side = i32::from(SIDE);
    let at = |x: i32, y: i32| {
        let inside = (0..side).contains(&x) && (0..side).contains(&y);
        let slot = y.checked_mul(side)?.checked_add(x)?;
        colors.get(usize::try_from(slot).ok()?).filter(|_| inside)
    };
    (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .map(|(x, y)| {
            let own = at(x, y).is_some_and(|c| c.1);
            let (mut sum, mut all) = ([0.0_f32; 3], 0.0_f32);
            for dy in -3..=3_i32 {
                for dx in -3..=3_i32 {
                    let near = at(x.saturating_add(dx), y.saturating_add(dy));
                    let Some(color) = near.filter(|c| c.1 == own).and_then(|c| c.0) else {
                        continue;
                    };
                    let color = Color::from_hex(color);
                    for (sum, part) in sum.iter_mut().zip([color.r, color.g, color.b]) {
                        *sum += part;
                    }
                    all += 1.0;
                }
            }
            let [r, g, b] = sum.map(|part| part / all.max(1.0));
            Color::new(r, g, b, 1.0)
        })
        .collect()
}

/// The color of a cell of a region or of a district.
pub fn scene_color(planet: &Planet, view: &Scene, (x, y): (i16, i16)) -> Color {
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
    let color = Color::from_hex(region_color(region, province, 128));
    if region.lake() {
        return color;
    }
    let light = 1.0 + view.light(x, y);
    let lit = |v: f32| (v * light).clamp(0.0, 1.0);
    Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0)
}

impl Overview {
    pub fn of(world: &World, plan: Plan) -> Self {
        let (colors, key) = if plan == Plan::Ground {
            (pixels(world), Key::None)
        } else {
            plan.paint(world)
        };
        let texture = Texture2D::from_rgba8(SIDE, SIDE, &colors);
        texture.set_filter(FilterMode::Linear);
        Self { texture, plan, key }
    }

    pub const fn plan(&self) -> Plan {
        self.plan
    }

    pub fn draw(&self, world: &World, player: &Player, keys: &Keys) {
        let d = dpi();
        clear_background(INK);
        let side = screen_height().min(screen_width()).max(1.0);
        let left = (screen_width() - side) * 0.5;
        let top = (screen_height() - side) * 0.5;
        let stretch = DrawTextureParams {
            dest_size: Some(vec2(side, side)),
            ..DrawTextureParams::default()
        };
        draw_texture_ex(
            &self.texture,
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
        let mut marks = vec![("You", player.cell, GOLD)];
        let (own, first) = (place(player.cell), place(world.start));
        // The names would cover each other.
        let apart = (own.0 - first.0).abs() > 60.0 * d || (own.1 - first.1).abs() > 32.0 * d;
        if apart && near(world.start.0) && near(world.start.1) {
            marks.insert(0, ("Start", world.start, WHITE));
        }
        for (name, cell, color) in marks {
            let (x, y) = place(cell);
            draw_circle(x, y, 7.0 * d, INK);
            draw_circle(x, y, 5.0 * d, color);
            plate(name, x / d + 11.0, y / d - 15.0, color);
        }
        let (left, down) = (left / d, (top + side) / d);
        // 500 m are 250 columns.
        let wide = side / d * 250.0 / span;
        panel(left + 14.0, down - 54.0, wide + 20.0, 40.0);
        label("500 m", left + 24.0, down - 34.0, WHITE);
        draw_rectangle(
            (left + 24.0) * d,
            (down - 26.0) * d,
            wide * d,
            3.0 * d,
            WHITE,
        );
        plate(&keys.hint(Action::Around, "Close"), 14.0, 14.0, WHITE);
        let turn = keys.name(Action::Next);
        let mut line = 52.0;
        for (plan, name) in Plan::ALL {
            let color = if plan == self.plan { GOLD } else { WHITE };
            let key = if plan == self.plan.next() { turn } else { " " };
            plate(&format!("{key}  {name}"), 14.0, line, color);
            line += 34.0;
        }
        self.key.draw();
    }
}
