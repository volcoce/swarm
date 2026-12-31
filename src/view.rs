//! Draws the map from above at a slight tilt: one level up shifts a tile up the screen.

use crate::region::{Region, Salt, Water, Zone};
use crate::sky::{Fall, sheds, wind_name};
use crate::{
    mapgen::{AREA, hash},
    overview::Overview,
    player::Player,
    world::{
        BOTTOM, Block, Cell, Direction, Grade, HIGH, LOW, Ore, Province, Rock, TOP, Terrain, World,
    },
};
use macroquad::prelude::{
    Color, Vec2, clear_background, draw_circle, draw_hexagon, draw_line, draw_rectangle, draw_text,
    draw_triangle, screen_height, screen_width, vec2,
};
/// The color of rivers and lakes.
pub const FRESH: u32 = 0x39_9e_ad;
pub const INK: Color = Color::from_hex(0x19_2d_31);
pub const GOLD: Color = Color::from_hex(0xff_da_79);
pub const WHITE: Color = Color::from_hex(0xff_fc_e5);

/// Height of one level on screen, in tiles.
const LIFT: f32 = 0.5;
/// Levels listed above and below the viewed one.
const RUNGS: i16 = 7;
/// Opacity of the high ground that hides the player.
const VEIL: f32 = 0.3;

pub struct View {
    pub grid: bool,
    pub help: bool,
    pub follow: bool,
    pub zoom: f32,
    pub blocked: f32,
    pub level: i16,
    /// The whole map, while it is open.
    pub overview: Option<Overview>,
    /// The level chosen by hand, instead of the whole landscape.
    cut: Option<i16>,
    /// Seconds since the game started, for the rain and the snow.
    time: f32,
    /// Column and row at the middle of the screen, the row being shifted by its height.
    center: (f32, f32),
}

impl Default for View {
    fn default() -> Self {
        Self {
            grid: true,
            help: false,
            follow: true,
            zoom: 1.0,
            blocked: 0.0,
            level: 0,
            overview: None,
            cut: None,
            time: 0.0,
            center: (0.0, 0.0),
        }
    }
}

pub fn dpi() -> f32 {
    macroquad::miniquad::window::dpi_scale()
}
pub fn label(text: &str, x: f32, y: f32, color: Color) {
    let d = dpi();
    draw_text(text, x * d, y * d, 20.0 * d, color);
}

/// Lower levels fade into the distance and higher ones catch a little more light.
fn tone(hex: u32, depth: i16, clarity: f32) -> Color {
    let color = Color::from_hex(hex);
    let keep = clarity.powi(i32::from(depth.max(0))).max(0.45);
    let light = (0.012 * f32::from(depth.min(0).saturating_neg())).min(0.3);
    let fade = |value: f32, far: f32| {
        let value = (1.0 - value).mul_add(light, value);
        (value - far).mul_add(keep, far)
    };
    Color::new(
        fade(color.r, 0.12),
        fade(color.g, 0.20),
        fade(color.b, 0.26),
        1.0,
    )
}

/// Opacity of a column. It drops where high ground stands between the camera and the player.
pub fn veil(cell: Cell, block: Block, (x, y, height): (f32, f32, f32)) -> f32 {
    let row = f32::from(cell.1);
    if row <= y || f32::from(roof(cell, block)) <= height {
        return 1.0;
    }
    let tree = if matches!(block, Block::Floor(kind) if kind.tree()) {
        0.3
    } else {
        0.0
    };
    let edge = f32::from(roof(cell, block)).mul_add(-LIFT, row) - 0.5 - tree;
    let feet = height.mul_add(-LIFT, y) + 0.35;
    let aside = (f32::from(cell.0) - x).abs() - 1.0;
    let below = (edge - feet) * 2.0;
    (1.0 - VEIL).mul_add(aside.max(below).clamp(0.0, 1.0), VEIL)
}

/// Height at which a block is seen from above. The cut through solid ground is a level higher.
fn roof(cell: Cell, block: Block) -> i16 {
    cell.2.saturating_add(i16::from(u8::from(block.solid())))
}

/// Heights of the north-west, north-east, south-east and south-west corners.
fn corners(cell: Cell, block: Block) -> [f32; 4] {
    let base = f32::from(roof(cell, block));
    let rise = match block {
        Block::Ramp((0, -1)) => [1.0, 1.0, 0.0, 0.0],
        Block::Ramp((1, _)) => [0.0, 1.0, 1.0, 0.0],
        Block::Ramp((0, _)) => [0.0, 0.0, 1.0, 1.0],
        Block::Ramp(_) => [1.0, 0.0, 0.0, 1.0],
        _ => [0.0; 4],
    };
    rise.map(|h| base + h)
}

/// The cell seen at a point of the tilted plane. The southernmost column hides the others,
/// unless it is left out by the filter.
pub fn cell_at(
    world: &World,
    level: i16,
    (x, y): (f32, f32),
    shown: impl Fn(Cell, Block) -> bool,
) -> Option<(Cell, Block)> {
    let column = (LOW..=HIGH).find(|c| (x - f32::from(*c)).abs() <= 0.5)?;
    let rows = (LOW..=HIGH).rev();
    rows.into_iter().find_map(|row| {
        let (cell, block) = world.top(column, row, level)?;
        let [nw, ne, _, _] = corners(cell, block);
        let north = (nw + ne).mul_add(-0.5 * LIFT, f32::from(row) - 0.5);
        let south = f32::from(foot(world, cell, level)).mul_add(-LIFT, f32::from(row) + 0.5);
        (north <= y && y <= south && shown(cell, block)).then_some((cell, block))
    })
}

/// Height at which the south face of a column meets the next one.
fn foot(world: &World, cell: Cell, level: i16) -> i16 {
    let own = world.block(cell).map_or(0, |block| roof(cell, block));
    world
        .top(cell.0, cell.1.saturating_add(1), level)
        .map_or(0, |(c, b)| roof(c, b))
        .min(own)
}

/// Places the tilted plane on the screen.
#[derive(Clone, Copy)]
struct Canvas {
    scale: f32,
    origin: (f32, f32),
    /// Nothing above this level is drawn.
    ceiling: i16,
    /// The level that keeps its plain colors.
    level: i16,
    alpha: f32,
    /// Share of its color that a tile keeps for each level below.
    clarity: f32,
    /// Set where the next column to the south is transparent and shows this one's base.
    bared: bool,
    grid: bool,
}

impl Canvas {
    fn point(&self, x: f32, y: f32, height: f32) -> Vec2 {
        vec2(
            x.mul_add(self.scale, self.origin.0),
            height.mul_add(-LIFT, y).mul_add(self.scale, self.origin.1),
        )
    }

    fn tone(&self, hex: u32, z: i16) -> Color {
        Color {
            a: self.alpha,
            ..tone(hex, self.level.saturating_sub(z), self.clarity)
        }
    }

    fn shade(&self, opacity: f32) -> Color {
        Color::new(0.0, 0.0, 0.0, opacity * self.alpha)
    }

    fn middle(&self, world: &World, cell: Cell) -> Vec2 {
        self.point(f32::from(cell.0), f32::from(cell.1), world.footing(cell))
    }

    fn outline(&self, cell: Cell, block: Block) -> [Vec2; 4] {
        let (x, y) = (f32::from(cell.0), f32::from(cell.1));
        let [nw, ne, se, sw] = corners(cell, block);
        [
            self.point(x - 0.5, y - 0.5, nw),
            self.point(x + 0.5, y - 0.5, ne),
            self.point(x + 0.5, y + 0.5, se),
            self.point(x - 0.5, y + 0.5, sw),
        ]
    }

    fn ring(&self, cell: Cell, block: Block, width: f32, color: Color) {
        let [nw, ne, se, sw] = self.outline(cell, block);
        for (a, b) in [(nw, ne), (ne, se), (se, sw), (sw, nw)] {
            draw_line(a.x, a.y, b.x, b.y, width * dpi(), color);
        }
    }

    fn ground(&self, world: &World, cell: Cell, block: Block) {
        let [shade, ..] = hash(cell.0, cell.1, world.seed);
        let color = surface_color(world, cell, block, shade);
        let color = self.tone(color, cell.2);
        // Seams between see-through tiles would show, so only solid ones overlap.
        let overlap = if self.alpha < 1.0 { 0.0 } else { 0.35 };
        if self.alpha < 1.0 {
            // The ground on which this column stands, seen through it.
            let (x, y) = (f32::from(cell.0) - 0.5, f32::from(cell.1) - 0.5);
            let at = self.point(x, y, f32::from(self.level));
            let size = self.scale + 0.35;
            draw_rectangle(at.x, at.y, size, size, Color::from_hex(0x62_57_4a));
        }
        let [nw, ne, se, sw] = self.outline(cell, block);
        if matches!(block, Block::Ramp(_)) {
            draw_triangle(nw, ne, se, color);
            draw_triangle(nw, se, sw, color);
        } else {
            draw_rectangle(
                nw.x,
                nw.y,
                se.x - nw.x + overlap,
                se.y - nw.y + overlap,
                color,
            );
        }
        self.south_face(world, cell, block, overlap);
        if self.grid {
            let line = self.shade(0.13);
            draw_line(nw.x, nw.y, ne.x, ne.y, dpi(), line);
            draw_line(nw.x, nw.y, sw.x, sw.y, dpi(), line);
        }
        if let Block::Ramp(way) = block {
            self.chevrons(cell, way);
        } else {
            self.ledges(world, cell, block, [nw, ne, se, sw]);
        }
    }

    /// The rock seen below a floor or a cut, down to the next column to the south.
    fn south_face(&self, world: &World, cell: Cell, block: Block, overlap: f32) {
        let (x, y) = (f32::from(cell.0), f32::from(cell.1) + 0.5);
        let mut low = foot(world, cell, self.ceiling);
        let mut high = roof(cell, block);
        if self.bared {
            low = low.min(self.level);
            high = high.saturating_add(i16::from(u8::from(block == Block::Ramp((0, 1)))));
        }
        for z in low..high {
            let (solid, color) = match world.block(Cell(cell.0, cell.1, z)) {
                Some(Block::Solid(rock)) => (true, face_color(rock)),
                Some(Block::Ramp(_)) if z < 0 => (true, 0x5d_5a_5b),
                Some(Block::Ramp(_)) => (true, 0x8d_78_5c),
                _ => (false, 0x14_18_1c),
            };
            let at = self.point(x - 0.5, y, f32::from(z) + 1.0);
            let high = LIFT * self.scale;
            draw_rectangle(
                at.x,
                at.y,
                self.scale + overlap,
                high + overlap,
                self.tone(color, z),
            );
            if solid {
                let seam = if cell.0 & 1 == 0 { 0.38 } else { 0.62 };
                draw_rectangle(
                    at.x,
                    high.mul_add(seam, at.y),
                    self.scale,
                    high * 0.08,
                    self.shade(0.16),
                );
            }
        }
        if let Block::Ramp((side, 0)) = block {
            let south = world.block(cell.offset((0, 1), 0));
            if !matches!(south, Some(Block::Solid(_) | Block::Ramp(_))) {
                let base = f32::from(cell.2);
                let edge = f32::from(side).mul_add(0.5, x);
                draw_triangle(
                    self.point(x - 0.5, y, base),
                    self.point(x + 0.5, y, base),
                    self.point(edge, y, base + 1.0),
                    self.tone(0x8d_78_5c, cell.2),
                );
            }
        }
    }

    /// Marks every side where the ground drops, including those that hide their face.
    fn ledges(&self, world: &World, cell: Cell, block: Block, [nw, ne, se, sw]: [Vec2; 4]) {
        let own = roof(cell, block);
        let dark = Color::new(0.08, 0.12, 0.12, 0.6 * self.alpha);
        for (way, a, b) in [
            ((0, -1), nw, ne),
            ((1, 0), ne, se),
            ((0, 1), sw, se),
            ((-1, 0), nw, sw),
        ] {
            let next = cell.offset(way, 0);
            let Some((other, kind)) = world.top(next.0, next.1, self.ceiling) else {
                continue;
            };
            let joined = matches!(kind, Block::Ramp(_)) && world.step(cell, way) == Some(other);
            if roof(other, kind) < own && !joined {
                draw_line(a.x, a.y, b.x, b.y, (self.scale * 0.07).max(dpi()), dark);
            } else if way == (-1, 0) && roof(other, kind) > own {
                let shadow = self.shade(0.18);
                draw_rectangle(a.x, a.y, self.scale * 0.18, b.y - a.y, shadow);
            }
        }
    }

    /// Two arrows pointing up the slope.
    fn chevrons(&self, cell: Cell, (dx, dy): Direction) {
        let (x, y) = (f32::from(cell.0), f32::from(cell.1));
        let (dx, dy) = (f32::from(dx), f32::from(dy));
        let place = |along: f32, across: f32| {
            self.point(
                dy.mul_add(-across, dx.mul_add(along, x)),
                dx.mul_add(across, dy.mul_add(along, y)),
                f32::from(cell.2) + 0.5 + along,
            )
        };
        for start in [-0.3, 0.02] {
            let tip = place(start + 0.24, 0.0);
            for side in [-0.27, 0.27] {
                let end = place(start, side);
                let width = (self.scale * 0.08).max(dpi());
                draw_line(
                    tip.x,
                    tip.y,
                    end.x,
                    end.y,
                    width,
                    self.tone(0x6b_55_38, cell.2),
                );
            }
        }
    }
}

impl View {
    /// A view that already looks at the player.
    pub fn of(world: &World, player: &Player) -> Self {
        let (x, y, height) = player.position(world);
        Self {
            level: player.cell.2,
            center: (x, height.mul_add(-LIFT, y)),
            ..Self::default()
        }
    }

    fn scale(&self) -> f32 {
        (screen_width() / 40.0).clamp(24.0 * dpi(), 40.0 * dpi()) * self.zoom
    }

    pub fn pan(&mut self, x: f32, y: f32) {
        self.follow = false;
        let (low, high) = (f32::from(LOW), f32::from(HIGH));
        self.center.0 = (self.center.0 + x / self.scale()).clamp(low, high);
        self.center.1 = (self.center.1 + y / self.scale()).clamp(
            f32::from(TOP).mul_add(-LIFT, low),
            f32::from(BOTTOM).mul_add(-LIFT, high),
        );
    }

    /// Whether the whole landscape shows. Under a roof, or while looking at a chosen level,
    /// the ground is cut at that level instead.
    fn landscape(&self, world: &World, player: &Player) -> bool {
        self.cut.is_none() && world.outdoors(player.cell)
    }

    /// The highest level drawn.
    fn ceiling(&self, world: &World, player: &Player) -> i16 {
        if self.landscape(world, player) {
            TOP
        } else {
            self.level
        }
    }

    /// Cuts the ground at another level while keeping the same columns under the camera.
    pub fn change_level(&mut self, by: i16) {
        let level = self.level.saturating_add(by).clamp(BOTTOM, TOP);
        let moved = f32::from(level.saturating_sub(self.level));
        self.center.1 = moved.mul_add(-LIFT, self.center.1);
        self.level = level;
        self.cut = Some(level);
        self.follow = false;
    }

    pub fn track(&mut self, world: &World, player: &Player, dt: f32) {
        self.blocked = (self.blocked - dt).max(0.0);
        self.time = (self.time + dt) % 1_000.0;
        if self.follow {
            self.cut = None;
            self.level = player.cell.2;
            let (x, y, height) = player.position(world);
            let y = height.mul_add(-LIFT, y);
            let f = 1.0 - (-dt * 12.0).exp();
            self.center.0 = (x - self.center.0).mul_add(f, self.center.0);
            self.center.1 = (y - self.center.1).mul_add(f, self.center.1);
        }
    }

    /// The cell under the mouse, looking through the high ground that hides the player.
    pub fn pick(&self, world: &World, player: &Player, mouse: (f32, f32)) -> Option<(Cell, Block)> {
        let x = screen_width().mul_add(-0.5, mouse.0) / self.scale() + self.center.0;
        let y = screen_height().mul_add(-0.5, mouse.1) / self.scale() + self.center.1;
        let ceiling = self.ceiling(world, player);
        let position = player.position(world);
        cell_at(world, ceiling, (x, y), |cell, block| {
            veil(cell, block, position) > 0.65
        })
        .or_else(|| cell_at(world, ceiling, (x, y), |_, _| true))
    }

    pub fn draw(&self, world: &World, player: &Player, mouse: (f32, f32)) {
        if let Some(overview) = &self.overview {
            overview.draw(world, player);
            return;
        }
        let ceiling = self.ceiling(world, player);
        clear_background(Color::from_hex(if ceiling < 0 {
            0x1c_20_26
        } else {
            0x31_8c_a0
        }));
        let scale = self.scale();
        let (half_width, half_height) = (screen_width() * 0.5, screen_height() * 0.5);
        let canvas = Canvas {
            scale,
            origin: (
                self.center.0.mul_add(-scale, half_width),
                self.center.1.mul_add(-scale, half_height),
            ),
            ceiling,
            level: self.level,
            alpha: 1.0,
            bared: false,
            // The open landscape stays bright from a summit. A cut needs stronger depth.
            clarity: if self.landscape(world, player) {
                0.988
            } else {
                0.93
            },
            grid: self.grid,
        };
        let columns: Vec<_> = (LOW..=HIGH)
            .filter(|x| (f32::from(*x) - self.center.0).abs() < half_width / scale + 1.0)
            .collect();
        let position = player.position(world);
        let next = player.path.front().map_or(player.cell.1, |c| c.1);
        let sees = |cell: Cell| {
            world
                .top(cell.0, cell.1, ceiling)
                .is_some_and(|(top, _)| top == cell)
        };
        for y in LOW..=HIGH {
            let row: Vec<_> = columns
                .iter()
                .filter_map(|x| world.top(*x, y, ceiling))
                .filter(|(cell, block)| {
                    // High ground reaches the screen from far away, and so does the foot of a cliff.
                    let at = |z: i16| f32::from(z).mul_add(-LIFT, f32::from(y)) - self.center.1;
                    let reach = half_height / scale + 1.5;
                    at(roof(*cell, *block)) < reach && at(foot(world, *cell, ceiling)) > -reach
                })
                .map(|(cell, block)| {
                    let bared = world
                        .top(cell.0, cell.1.saturating_add(1), ceiling)
                        .is_some_and(|(next, kind)| veil(next, kind, position) < 1.0);
                    let alpha = veil(cell, block, position);
                    let canvas = Canvas {
                        alpha,
                        bared,
                        ..canvas
                    };
                    (canvas, cell, block)
                })
                .collect();
            for (canvas, cell, block) in &row {
                canvas.ground(world, *cell, *block);
            }
            for (canvas, cell, block) in &row {
                let [shade, ..] = hash(cell.0, cell.1, world.seed);
                if let Block::Solid(Rock::Ore(ore, grade)) = block {
                    let top = f32::from(roof(*cell, *block));
                    let at = canvas.point(f32::from(cell.0), f32::from(cell.1), top);
                    nuggets(ore_color(*ore), *grade, at, scale, |hex| {
                        canvas.tone(hex, cell.2)
                    });
                }
                if let Block::Floor(kind) = block {
                    let at = canvas.middle(world, *cell);
                    let dress = Dress::of(world, *cell, *kind, shade);
                    decoration(*kind, dress, at, scale, |hex| canvas.tone(hex, cell.2));
                }
            }
            if y == player.cell.1.max(next) && sees(player.cell) {
                let (x, y, height) = position;
                let at = canvas.point(x, y, height);
                let hop = if player.path.is_empty() {
                    0.0
                } else {
                    (player.progress * std::f32::consts::PI).sin() * scale * 0.07
                };
                explorer(at.x, at.y - hop, (scale / 32.0).max(0.82 * dpi()));
            }
        }
        if self.landscape(world, player) {
            air(world, player.cell.2, self.time);
        }
        self.marks(world, player, &canvas, self.pick(world, player, mouse));
    }

    /// The path, the player's tile and the tile under the mouse, then the panels.
    fn marks(&self, world: &World, player: &Player, canvas: &Canvas, hover: Option<(Cell, Block)>) {
        let (scale, ceiling) = (canvas.scale, canvas.ceiling);
        let sees = |cell: Cell| {
            world
                .top(cell.0, cell.1, ceiling)
                .is_some_and(|(top, _)| top == cell)
        };
        if let Some((cell, block)) = hover {
            let color = if block.open() {
                WHITE
            } else {
                Color::from_hex(0xf4_81_62)
            };
            canvas.ring(cell, block, 1.8, color);
        }
        let marker = |cell: Cell| {
            let alpha = if sees(cell) { 1.0 } else { 0.45 };
            Color::new(GOLD.r, GOLD.g, GOLD.b, alpha)
        };
        for node in &player.path {
            let at = canvas.middle(world, *node);
            draw_circle(at.x, at.y, (scale * 0.075).max(2.0 * dpi()), marker(*node));
        }
        if let Some(block) = world.block(player.cell) {
            canvas.ring(player.cell, block, 2.0, marker(player.cell));
        }
        self.hud(world, player, hover);
    }

    /// Every level from top to bottom, with the viewed one lit and the player's marked.
    fn ladder(&self, player: &Player) {
        let d = dpi();
        let x = screen_width() / d - 80.0;
        let shown = self.level.saturating_sub(RUNGS)..=self.level.saturating_add(RUNGS);
        let rows = f32::from(RUNGS).mul_add(2.0, 1.0);
        draw_rectangle(
            x * d,
            71.0 * d,
            66.0 * d,
            24.0f32.mul_add(rows, 12.0) * d,
            INK,
        );
        let mut y = 77.0;
        for z in shown.rev() {
            if !(BOTTOM..=TOP).contains(&z) {
                y += 24.0;
                continue;
            }
            let viewed = z == self.level;
            if viewed {
                draw_rectangle((x + 6.0) * d, y * d, 54.0 * d, 24.0 * d, GOLD);
            }
            let color = if viewed { INK } else { WHITE };
            label(&level_name(z), x + 14.0, y + 18.0, color);
            if z == player.cell.2 {
                draw_circle((x + 48.0) * d, (y + 12.0) * d, 4.0 * d, color);
            }
            y += 24.0;
        }
    }

    /// The date and the weather, under the name of the planet.
    fn weather(world: &World, player: &Player) {
        let (sky, level) = (&world.sky, player.cell.2);
        let fall = match sky.fall(level) {
            Fall::None => "Dry",
            Fall::Rain => "Rain",
            Fall::Snow => "Snow",
        };
        let speed = match sky.speed() {
            1 => "T  Faster".to_owned(),
            speed => format!("T  Time x{speed}"),
        };
        let text = format!(
            "{}  ·  {}  ·  {} °C  ·  {fall}  ·  {}  ·  {speed}",
            sky.calendar(),
            sky.season(),
            sky.warmth(level).round() + 0.0,
            wind_name(sky.wind()),
        );
        let letters = u8::try_from(text.chars().count()).unwrap_or(u8::MAX);
        let (d, width) = (dpi(), f32::from(letters).mul_add(9.0, 28.0));
        draw_rectangle(14.0 * d, 62.0 * d, width * d, 34.0 * d, INK);
        label(&text, 26.0, 84.0, WHITE);
    }

    fn hud(&self, world: &World, player: &Player, hover: Option<(Cell, Block)>) {
        let d = dpi();
        let bottom = screen_height() / d - 14.0;
        draw_rectangle(14.0 * d, 14.0 * d, 290.0 * d, 43.0 * d, INK);
        label("SWARM", 27.0, 41.0, GOLD);
        label(
            &format!("Planet {:05}   {:.0} %", world.planet, self.zoom * 100.0),
            105.0,
            41.0,
            WHITE,
        );
        Self::weather(world, player);
        let Cell(col, row, level) = player.cell;
        let meters = f32::from(level).mul_add(AREA, world.base);
        let terrain = hover.map_or_else(String::new, |(_, block)| block.name());
        let region = if world.outdoors(player.cell) {
            world.region(col, row).map_or("", Region::name)
        } else {
            "Underground"
        };
        let status = format!(
            "{col}, {row}  ·  {region}  ·  {meters} m above the sea  ·  {} steps  ·  {terrain}",
            player.steps
        );
        let letters = u8::try_from(status.chars().count()).unwrap_or(u8::MAX);
        let width = f32::from(letters).mul_add(9.0, 28.0).max(590.0);
        draw_rectangle(14.0 * d, (bottom - 41.0) * d, width * d, 41.0 * d, INK);
        label(&status, 26.0, bottom - 14.0, WHITE);
        if screen_width() / d > 700.0 {
            let x = screen_width() / d - 377.0;
            draw_rectangle(x * d, 14.0 * d, 363.0 * d, 43.0 * d, INK);
            label(
                "Tab  Map  ·  P  Planet  ·  H  Controls",
                x + 12.0,
                41.0,
                WHITE,
            );
        }
        self.ladder(player);
        if self.blocked > 0.0 {
            draw_rectangle(14.0 * d, (bottom - 88.0) * d, 134.0 * d, 41.0 * d, INK);
            label("Path blocked", 26.0, bottom - 61.0, GOLD);
        }
        if self.help {
            let x = (screen_width() / d).mul_add(0.5, -174.0);
            let y = (screen_height() / d).mul_add(0.5, -220.0);
            draw_rectangle(x * d, y * d, 348.0 * d, 440.0 * d, INK);
            let mut line = y + 32.0;
            for text in [
                "CONTROLS    ·    H to close",
                "Arrows    Tap to step or hold to walk",
                "Two arrows    Diagonal",
                "Left click    Choose a path",
                "R / F    Cut one level up / down",
                "Right drag    Pan the view",
                "Scroll or + / -    Zoom",
                "Tab    Map of the area",
                "Space    Recenter     0    Reset zoom",
                "G    Grid     Esc    Stop",
                "T    Time faster, then back to normal",
                "P    Planet, to choose another area",
                "N    New planet",
            ] {
                label(text, x + 17.0, line, WHITE);
                line += 32.0;
            }
        }
    }
}

fn level_name(level: i16) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// How the season changes what grows on a tile.
#[derive(Clone, Copy)]
struct Dress {
    shade: u8,
    /// Whether its leaves have fallen.
    bare: bool,
    /// How far its leaves have turned, from 0 to 1.
    gold: f32,
    /// Whether snow lies on it.
    white: bool,
    /// Whether the water is frozen.
    ice: bool,
}

impl Dress {
    fn of(world: &World, cell: Cell, kind: Terrain, shade: u8) -> Self {
        let outside = world.outdoors(cell);
        let band = world.sky.band(cell.2);
        // Each tree has its own days.
        let luck = f32::from(shade) / 256.0;
        let sheds = sheds(kind) && outside;
        Self {
            shade,
            bare: sheds && band.leaf < luck.mul_add(0.5, 0.2),
            gold: if sheds {
                (band.gold.mul_add(1.6, -(luck * 0.6))).clamp(0.0, 1.0)
            } else {
                0.0
            },
            white: outside && band.snow > 6.0,
            ice: matches!(kind, Terrain::Water | Terrain::Ford) && world.frozen(cell),
        }
    }

    /// The color of leaves.
    fn leaf(self, hex: u32) -> u32 {
        let autumn = match self.shade.rem_euclid(3) {
            0 => 0xd0_8a_2c,
            1 => 0xc4_5a_2e,
            _ => 0xd8_b0_3c,
        };
        let hex = mix(hex, autumn, self.gold * 0.8);
        if self.white { mix(hex, SNOW, 0.5) } else { hex }
    }
}

/// The color of a tree on the map of the area.
pub fn crown(world: &World, cell: Cell, kind: Terrain, shade: u8, hex: u32) -> u32 {
    let dress = Dress::of(world, cell, kind, shade);
    if dress.bare {
        mix(0x7a_66_4e, SNOW, if dress.white { 0.5 } else { 0.0 })
    } else {
        dress.leaf(hex)
    }
}

const SNOW: u32 = 0xee_f3_f7;

/// A color between two others.
fn mix(from: u32, to: u32, share: f32) -> u32 {
    let [_, red, green, blue] = from.to_be_bytes();
    let [_, more_red, more_green, more_blue] = to.to_be_bytes();
    let blend = |first: u8, second: u8| {
        let value = (f32::from(second) - f32::from(first)).mul_add(share, f32::from(first));
        (0..=255_u8)
            .rev()
            .find(|n| f32::from(*n) <= value + 0.5)
            .unwrap_or(0)
    };
    u32::from_be_bytes([
        0,
        blend(red, more_red),
        blend(green, more_green),
        blend(blue, more_blue),
    ])
}

/// The light of the hour, and the rain or the snow that falls.
fn air(world: &World, level: i16, time: f32) {
    let sky = &world.sky;
    let (width, height, d) = (screen_width(), screen_height(), dpi());
    // When the days pass too fast, the nights would only flicker.
    if sky.speed() <= 60 {
        let dark = (1.0 - sky.light()) * 0.45;
        draw_rectangle(0.0, 0.0, width, height, Color::new(0.03, 0.06, 0.2, dark));
    }
    let fall = sky.fall(level);
    if fall == Fall::None {
        return;
    }
    let (east, _) = sky.wind();
    let (speed, long, color) = if fall == Fall::Rain {
        (900.0, 15.0, Color::new(0.75, 0.87, 0.95, 0.5))
    } else {
        (110.0, 0.0, Color::new(1.0, 1.0, 1.0, 0.85))
    };
    let lean = (east * 0.25).clamp(-0.8, 0.8);
    for drop in 0..220_i16 {
        let [across, down, fine, more] = hash(drop, 0, 91).map(f32::from);
        let pace = fine.mul_add(0.002, 0.8);
        let y = more
            .mul_add(4.0, down.mul_add(256.0, time * speed * pace * d))
            .rem_euclid(height + 40.0);
        let sway = if fall == Fall::Snow {
            (time + down).sin() * 12.0
        } else {
            0.0
        };
        let share = (across.mul_add(256.0, fine) / 65_536.0).mul_add(1.4, -0.2);
        let x = share.mul_add(width, y.mul_add(lean, sway * d));
        if fall == Fall::Rain {
            draw_line(
                x,
                y,
                (long * lean).mul_add(-d, x),
                long.mul_add(-d, y),
                1.3 * d,
                color,
            );
        } else {
            let size = fine.mul_add(0.008, 2.0) * d;
            draw_rectangle(x, y, size, size, color);
        }
    }
}

fn tree(kind: Terrain, dress: Dress, at: Vec2, s: f32, color: impl Fn(u32) -> Color) {
    let shade = dress.shade;
    let (x, y) = (at.x, at.y);
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(u.mul_add(s, x), v.mul_add(s, y), w * s, h * s, color(c));
    };
    match kind {
        Terrain::Oak => {
            block(-0.06, -0.05, 0.13, 0.36, 0x6f_50_38);
            if dress.bare {
                let twig = color(if dress.white { 0xb5_a9_a0 } else { 0x7d_60_48 });
                for (left, top, right, end) in [
                    (0.0, 0.05, -0.24, -0.34),
                    (0.0, 0.05, 0.26, -0.3),
                    (0.0, 0.0, 0.04, -0.52),
                    (-0.12, -0.14, -0.3, -0.18),
                    (0.13, -0.12, 0.14, -0.4),
                    (0.02, -0.26, -0.12, -0.46),
                ] {
                    let place = |u: f32, v: f32| vec2(u.mul_add(s, x), v.mul_add(s, y));
                    let (from, to) = (place(left, top), place(right, end));
                    draw_line(from.x, from.y, to.x, to.y, s * 0.045, twig);
                }
                return;
            }
            for (u, v, r, c) in [
                (-0.18_f32, -0.22_f32, 0.2_f32, 0x3f_7a_3a),
                (0.19, -0.2, 0.2, 0x35_6b_34),
                (0.0, -0.4, 0.23, 0x57_94_45),
                (0.02, -0.16, 0.18, 0x49_86_3f),
            ] {
                let r = f32::from(shade).mul_add(0.000_2, r);
                draw_circle(
                    u.mul_add(s, x),
                    v.mul_add(s, y),
                    r * s,
                    color(dress.leaf(c)),
                );
            }
        }
        Terrain::Pine => {
            let height = 0.7 + f32::from(shade) / 1100.0;
            block(-0.06, 0.0, 0.13, 0.3, 0x76_51_3a);
            for (v, w) in [(0.17_f32, 0.38_f32), (-0.04, 0.31), (-0.24, 0.22)] {
                let base = v.mul_add(s, y);
                let top = vec2(x, (height * s).mul_add(-0.56, base));
                draw_triangle(
                    vec2(w.mul_add(-s, x), base),
                    vec2(x, base),
                    top,
                    color(dress.leaf(0x43_84_56)),
                );
                draw_triangle(
                    vec2(x, base),
                    vec2(w.mul_add(s, x), base),
                    top,
                    color(dress.leaf(0x23_5c_49)),
                );
            }
        }
        Terrain::Palm => {
            block(-0.05, -0.34, 0.1, 0.62, 0x8d_6a_45);
            for (u, v, w, h, c) in [
                (-0.42, -0.42, 0.4, 0.1, 0x26_63_3a),
                (0.02, -0.42, 0.4, 0.1, 0x1c_50_33),
                (-0.32, -0.6, 0.3, 0.1, 0x36_7d_45),
                (0.03, -0.6, 0.3, 0.1, 0x2a_69_3d),
                (-0.46, -0.34, 0.1, 0.16, 0x26_63_3a),
                (0.36, -0.34, 0.1, 0.16, 0x1c_50_33),
                (-0.12, -0.52, 0.24, 0.14, 0x36_7d_45),
            ] {
                block(u, v, w, h, c);
            }
        }
        Terrain::Acacia => {
            block(-0.05, -0.2, 0.1, 0.5, 0x7a_5a_3c);
            if dress.bare {
                block(-0.4, -0.28, 0.8, 0.05, 0x8a_6c_4c);
                block(-0.26, -0.38, 0.52, 0.04, 0x8a_6c_4c);
                return;
            }
            block(-0.46, -0.34, 0.92, 0.16, dress.leaf(0x7c_8a_3a));
            block(-0.32, -0.46, 0.64, 0.14, dress.leaf(0x93_a1_45));
        }
        Terrain::Mangrove => {
            for (u, h) in [(-0.2, 0.26), (-0.07, 0.34), (0.06, 0.34), (0.18, 0.26)] {
                block(u, -0.02, 0.05, h, 0x7c_5c_48);
            }
            block(-0.2, -0.06, 0.42, 0.07, 0x7c_5c_48);
            block(-0.4, -0.36, 0.8, 0.3, 0x2f_66_4a);
            block(-0.28, -0.5, 0.56, 0.2, 0x3e_7c_55);
        }
        Terrain::Cactus => {
            block(-0.08, -0.4, 0.16, 0.68, 0x4c_8a_52);
            block(-0.28, -0.2, 0.1, 0.24, 0x4c_8a_52);
            block(-0.28, -0.02, 0.22, 0.09, 0x4c_8a_52);
            block(0.18, -0.28, 0.1, 0.24, 0x3b_74_45);
            block(0.06, -0.1, 0.22, 0.09, 0x3b_74_45);
        }
        _ => {}
    }
}

fn decoration(kind: Terrain, dress: Dress, at: Vec2, s: f32, color: impl Fn(u32) -> Color) {
    let shade = dress.shade;
    let (x, y) = (at.x, at.y);
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(u.mul_add(s, x), v.mul_add(s, y), w * s, h * s, color(c));
    };
    match kind {
        Terrain::Water if dress.ice => {}
        Terrain::Ground if dress.white => {}
        Terrain::Water => block(-0.18, -0.05, 0.37, 0.05, 0x77_c8_cb),
        Terrain::Ford => {
            for (u, v, w) in [
                (-0.34, -0.26, 0.3),
                (0.06, -0.08, 0.32),
                (-0.26, 0.14, 0.34),
            ] {
                block(u, v + 0.05, w, 0.2, 0x5b_7f_80);
                block(u, v, w, 0.18, 0xb4_b5_a4);
            }
        }
        Terrain::Ground | Terrain::Stone | Terrain::Ice if shade >= 44 => {}
        Terrain::Ice => {
            block(-0.3, -0.08, 0.34, 0.04, 0xa9_cc_dc);
            block(0.0, -0.04, 0.04, 0.24, 0xa9_cc_dc);
        }
        Terrain::Stone => {
            block(-0.2, 0.08, 0.1, 0.06, 0x6a_66_62);
            block(0.12, -0.12, 0.07, 0.05, 0x6a_66_62);
        }
        Terrain::Ground => {
            block(-0.21, 0.07, 0.06, 0.11, 0x70_80_4b);
            block(-0.11, 0.03, 0.06, 0.13, 0x70_80_4b);
        }
        Terrain::Shrub => {
            let leaf = |hex| {
                if dress.bare {
                    mix(dress.leaf(hex), 0x8a_72_54, 0.7)
                } else {
                    dress.leaf(hex)
                }
            };
            block(-0.24, -0.02, 0.48, 0.22, leaf(0x6f_82_40));
            block(-0.14, -0.12, 0.3, 0.14, leaf(0x84_96_4c));
        }
        Terrain::Berries => {
            block(-0.28, -0.14, 0.56, 0.38, dress.leaf(0x2f_6b_3f));
            block(-0.2, -0.26, 0.4, 0.2, dress.leaf(0x3f_84_4b));
            if dress.bare {
                return;
            }
            for (u, v) in [(-0.16, -0.12), (0.08, -0.18), (0.14, 0.04), (-0.06, 0.08)] {
                block(u, v, 0.1, 0.1, 0xd8_3a_4e);
            }
        }
        Terrain::Reeds => {
            for (u, h) in [
                (-0.26_f32, 0.42_f32),
                (-0.1, 0.58),
                (0.06, 0.46),
                (0.2, 0.54),
            ] {
                block(u, 0.25 - h, 0.05, h, 0x9a_a3_4f);
                block(u - 0.02, 0.2 - h, 0.09, 0.15, 0x6e_4a_2e);
            }
        }
        Terrain::Clay => {
            block(-0.3, -0.18, 0.34, 0.14, 0xd0_95_78);
            block(0.0, 0.08, 0.3, 0.12, 0x9c_5f_47);
        }
        Terrain::Boulder => nuggets(0xa2_ab_a3, Grade::Rich, at, s, color),
        Terrain::Oak
        | Terrain::Pine
        | Terrain::Palm
        | Terrain::Acacia
        | Terrain::Cactus
        | Terrain::Mangrove => {
            tree(kind, dress, at, s, color);
        }
        Terrain::Deposit(ore, grade) => nuggets(ore_color(ore), grade, at, s, color),
    }
}

/// Pieces of ore. A richer deposit shows more of them.
fn nuggets(tint: u32, grade: Grade, at: Vec2, s: f32, color: impl Fn(u32) -> Color) {
    let count = match grade {
        Grade::Poor => 1,
        Grade::Fair => 2,
        Grade::Rich => 4,
    };
    let pieces = [
        (-0.08, -0.03, 0.26),
        (0.22, 0.12, 0.16),
        (-0.27, 0.19, 0.14),
        (0.25, -0.24, 0.14),
    ];
    for (u, v, size) in pieces.into_iter().take(count) {
        let size = if grade == Grade::Poor { 0.17 } else { size };
        draw_hexagon(
            s.mul_add(u, at.x),
            s.mul_add(v, at.y),
            s * size,
            s * 0.045,
            true,
            color(0x47_53_57),
            color(tint),
        );
        draw_rectangle(
            s.mul_add(u - 0.07, at.x),
            s.mul_add(v - 0.08, at.y),
            s * 0.1,
            s * 0.05,
            color(0xe6_dd_bc),
        );
    }
}

const fn ore_color(ore: Ore) -> u32 {
    match ore {
        Ore::Copper => 0xd6_76_43,
        Ore::Iron => 0x85_a4_ba,
        Ore::Coal => 0x34_36_3b,
        Ore::Gold => 0xf2_c1_3a,
    }
}

/// The rock seen from the side.
const fn face_color(rock: Rock) -> u32 {
    match rock {
        Rock::Earth => 0x8d_6e_4c,
        Rock::Sand => 0xc9_ad_72,
        Rock::Sandstone => 0xb0_8a_58,
        Rock::Limestone => 0xa3_9e_8c,
        Rock::Slate => 0x5d_6b_78,
        Rock::Gneiss => 0x6f_6c_7c,
        Rock::Basalt => 0x3f_41_47,
        Rock::Granite => 0x95_6c_65,
        Rock::Ore(ore, _) => ore_color(ore),
    }
}

const fn pick([a, b, c]: [u32; 3], shade: u8) -> u32 {
    match shade {
        0..85 => a,
        85..170 => b,
        _ => c,
    }
}

/// The color of the ground of a region. Bare ground has the color of the rock below.
pub const fn region_color(region: Region, province: Province, shade: u8) -> u32 {
    let base: u32 = match region {
        Region::Mountain => match province {
            Province::Belt => 0x8f_9a_a3,
            Province::Lava => 0x74_74_7a,
            Province::Shield => 0xb9_9a_92,
            Province::Basin => 0xc4_ac_7e,
        },
        Region::Snow => 0xe2_e8_ec,
        Region::Glacier => 0xd3_e8_f2,
        Region::Tundra => 0xa8_ab_8c,
        Region::Taiga => 0x6d_8f_72,
        Region::Conifers(Zone::Temperate) => 0x62_90_58,
        Region::Conifers(Zone::Tropical) => 0x72_9a_4a,
        Region::Broadleaf => 0x78_a5_52,
        Region::DryBroadleaf => 0x8c_a0_48,
        Region::MoistBroadleaf => 0x4a_8e_46,
        Region::Grassland(Zone::Temperate) => 0xa6_c4_6c,
        Region::Grassland(Zone::Tropical) => 0xc4_c4_66,
        Region::Savanna(Zone::Temperate) => 0xb4_bd_6c,
        Region::Savanna(Zone::Tropical) => 0xc8_b6_5a,
        Region::Shrubland(Zone::Temperate) => 0x99_a8_66,
        Region::Shrubland(Zone::Tropical) => 0xac_a4_52,
        Region::Marsh(Zone::Temperate, Salt::Salty) => 0x8e_97_78,
        Region::Marsh(Zone::Temperate, _) => 0x7e_90_62,
        Region::Marsh(Zone::Tropical, Salt::Salty) => 0x88_97_66,
        Region::Marsh(Zone::Tropical, _) => 0x76_94_4e,
        Region::Swamp(Zone::Temperate, Salt::Salty) => 0x6c_7c_5e,
        Region::Swamp(Zone::Temperate, _) => 0x64_76_4a,
        Region::Swamp(Zone::Tropical, Salt::Salty) => 0x58_78_54,
        Region::Swamp(Zone::Tropical, _) => 0x4e_74_40,
        Region::Mangrove => 0x4a_6c_52,
        Region::SandDesert => 0xe4_cc_8e,
        Region::Wasteland => 0xba_a8_8e,
        Region::Badlands => 0xc4_8a_60,
        Region::Beach => 0xea_db_ae,
        Region::Lake(_, Salt::Fresh) => return FRESH,
        Region::Lake(_, Salt::Brackish) => return 0x46_98_9c,
        Region::Lake(_, Salt::Salty) => return 0x58_9e_92,
        Region::Ocean(Water::Arctic) => return 0x35_5f_80,
        Region::Ocean(Water::Temperate) => return 0x25_66_92,
        Region::Ocean(Water::Tropical) => return 0x1f_7c_a4,
    };
    let [_, r, g, b] = base.to_be_bytes();
    let lighter = [
        0,
        r.saturating_add(7),
        g.saturating_add(7),
        b.saturating_add(6),
    ];
    let darker = [
        0,
        r.saturating_sub(7),
        g.saturating_sub(7),
        b.saturating_sub(6),
    ];
    pick(
        [
            base,
            u32::from_be_bytes(lighter),
            u32::from_be_bytes(darker),
        ],
        shade,
    )
}

/// The sea where its bottom is close.
const fn shallow_color(region: Region) -> u32 {
    match region {
        Region::Ocean(Water::Arctic) => 0x4a_78_96,
        Region::Ocean(Water::Tropical) => 0x3f_a6_b8,
        _ => 0x35_87_ae,
    }
}

/// The color of a block seen from above, on the present day.
pub fn surface_color(world: &World, cell: Cell, block: Block, shade: u8) -> u32 {
    let white = || {
        let [luck, ..] = hash(cell.0, cell.1, world.seed.wrapping_add(7));
        // Snow lies in drifts of a few tiles.
        let [drift, ..] = hash(cell.0.div_euclid(3), cell.1.div_euclid(3), world.seed);
        let luck = f32::from(luck).mul_add(0.4, f32::from(drift) * 0.6) / 256.0;
        world.sky.band(cell.2).white(luck) && world.outdoors(cell)
    };
    match block {
        Block::Floor(Terrain::Water | Terrain::Ford) if world.frozen(cell) => {
            let ice = pick([0xb4_d3_e0, 0xbd_da_e5, 0xab_cc_db], shade);
            if white() { mix(ice, SNOW, 0.6) } else { ice }
        }
        Block::Floor(Terrain::Water | Terrain::Ford) => bare_color(world, cell, block, shade),
        Block::Floor(_) if white() => pick([SNOW, 0xe6_ed_f3, 0xf5_f8_fa], shade),
        Block::Ramp(_) if white() => 0xd6_d9_d8,
        _ => bare_color(world, cell, block, shade),
    }
}

/// The color of a block without snow nor ice.
fn bare_color(world: &World, cell: Cell, block: Block, shade: u8) -> u32 {
    let pick = |colors| pick(colors, shade);
    match block {
        Block::Air => 0x14_18_1c,
        Block::Solid(Rock::Earth) => 0x5a_46_34,
        Block::Solid(Rock::Sand) => 0x7a_69_46,
        Block::Solid(Rock::Sandstone) => 0x5c_4c_36,
        Block::Solid(Rock::Limestone) => 0x50_4e_46,
        Block::Solid(Rock::Slate) => 0x32_3c_46,
        Block::Solid(Rock::Gneiss) => 0x3b_39_45,
        Block::Solid(Rock::Basalt) => 0x22_23_28,
        Block::Solid(Rock::Granite) => 0x4a_35_33,
        // Lighter than the rock around, so that coal shows too.
        Block::Solid(Rock::Ore(..)) => 0x75_71_6c,
        Block::Ramp(_) | Block::Floor(_) if cell.2 < 0 && !world.outdoors(cell) => {
            pick([0x86_80_78, 0x80_7a_73, 0x83_7d_75])
        }
        Block::Ramp(_) if cell.2 < 0 => 0xa0_96_86,
        Block::Ramp(_) => 0xc6_b1_74,
        Block::Floor(Terrain::Clay) => 0xb8_7a_5e,
        Block::Floor(kind) => {
            let region = world.region(cell.0, cell.1).unwrap_or(Region::Mountain);
            if kind == Terrain::Ice {
                return pick([0xcf_e4_ee, 0xd8_ea_f2, 0xc6_dd_e9]);
            }
            if region.ocean() && world.shallow(cell.0, cell.1) {
                return shallow_color(region);
            }
            let water = matches!(kind, Terrain::Water | Terrain::Ford);
            if water && !region.ocean() && !region.lake() {
                return FRESH;
            }
            let province = world.province(cell.0, cell.1).unwrap_or(Province::Basin);
            let color = region_color(region, province, shade);
            if region.woods() || region.open_land() || region.wetland() {
                mix(color, 0xb4_9c_68, world.sky.band(cell.2).faded() * 0.6)
            } else {
                color
            }
        }
    }
}

fn explorer(x: f32, y: f32, k: f32) {
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(
            u.mul_add(k, x),
            v.mul_add(k, y),
            w * k,
            h * k,
            Color::from_hex(c),
        );
    };
    block(-6.0, -11.0, 12.0, 16.0, 0x29_2c_35);
    block(-8.0, -10.0, 16.0, 8.0, 0x29_2c_35);
    block(-5.0, -13.0, 10.0, 5.0, 0x29_2c_35);
    block(-6.0, -9.0, 12.0, 6.0, 0xef_58_2c);
    block(-4.0, -12.0, 8.0, 4.0, 0xff_79_30);
    block(-4.0, -8.0, 8.0, 5.0, 0xff_df_a1);
    for a in [-3.0, 1.0] {
        block(a, -7.0, 2.0, 2.0, 0x28_29_38);
    }
    block(-5.0, -2.0, 10.0, 4.0, 0xd7_3b_29);
    block(-1.0, 3.0, 2.0, 2.0, 0x97_b9_65);
    draw_triangle(
        vec2(5.0f32.mul_add(-k, x), 21.0f32.mul_add(-k, y)),
        vec2(5.0f32.mul_add(k, x), 21.0f32.mul_add(-k, y)),
        vec2(x, 15.0f32.mul_add(-k, y)),
        GOLD,
    );
}
