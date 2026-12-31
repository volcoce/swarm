//! Draws the map from above at a slight tilt: one level up shifts a tile up the screen.

use crate::{
    mapgen::hash,
    player::Player,
    world::{BOTTOM, Block, Cell, Direction, EDGE, TOP, Terrain, World},
};
use macroquad::prelude::{
    Color, Vec2, clear_background, draw_circle, draw_hexagon, draw_line, draw_rectangle, draw_text,
    draw_triangle, screen_height, screen_width, vec2,
};
const INK: Color = Color::from_hex(0x19_2d_31);
const GOLD: Color = Color::from_hex(0xff_da_79);
const WHITE: Color = Color::from_hex(0xff_fc_e5);

/// Height of one level on screen, in tiles.
const LIFT: f32 = 0.5;

pub struct View {
    pub grid: bool,
    pub help: bool,
    pub follow: bool,
    pub zoom: f32,
    pub blocked: f32,
    pub level: i16,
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
            center: (0.0, 0.0),
        }
    }
}

fn dpi() -> f32 {
    macroquad::miniquad::window::dpi_scale()
}
fn label(text: &str, x: f32, y: f32, color: Color) {
    let d = dpi();
    draw_text(text, x * d, y * d, 20.0 * d, color);
}

/// Lower levels fade into the distance.
fn tone(hex: u32, depth: i16) -> Color {
    let color = Color::from_hex(hex);
    let keep = 0.76_f32.powi(i32::from(depth.max(0)));
    let fade = |value: f32, far: f32| (value - far).mul_add(keep, far);
    Color::new(
        fade(color.r, 0.12),
        fade(color.g, 0.20),
        fade(color.b, 0.26),
        1.0,
    )
}

/// Height at which a block is seen from above. The cut through solid ground is a level higher.
fn roof(cell: Cell, block: Block) -> i16 {
    cell.2
        .saturating_add(i16::from(u8::from(block == Block::Solid)))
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

/// The cell seen at a point of the tilted plane. The southernmost column hides the others.
pub fn cell_at(world: &World, level: i16, x: f32, y: f32) -> Option<(Cell, Block)> {
    let column = (-EDGE..=EDGE).find(|c| (x - f32::from(*c)).abs() <= 0.5)?;
    (-EDGE..=EDGE).rev().find_map(|row| {
        let (cell, block) = world.top(column, row, level)?;
        let [nw, ne, _, _] = corners(cell, block);
        let north = (nw + ne).mul_add(-0.5 * LIFT, f32::from(row) - 0.5);
        let south = f32::from(foot(world, cell, level)).mul_add(-LIFT, f32::from(row) + 0.5);
        (north <= y && y <= south).then_some((cell, block))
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
struct Canvas {
    scale: f32,
    origin: (f32, f32),
    level: i16,
    grid: bool,
}

impl Canvas {
    fn point(&self, x: f32, y: f32, height: f32) -> Vec2 {
        vec2(
            x.mul_add(self.scale, self.origin.0),
            height.mul_add(-LIFT, y).mul_add(self.scale, self.origin.1),
        )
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
        let depth = self.level.saturating_sub(cell.2);
        let [shade, ..] = hash(cell.0, cell.1, world.seed);
        let color = match block {
            Block::Solid if cell.2 < 0 => 0x3b_3c_42,
            Block::Solid => 0x62_57_4a,
            Block::Ramp(_) if cell.2 < 0 => 0xa0_96_86,
            Block::Ramp(_) => 0xc6_b1_74,
            Block::Floor(Terrain::River | Terrain::Bridge) => 0x39_9e_ad,
            Block::Floor(_) if cell.2 < 0 && shade < 128 => 0x86_80_78,
            Block::Floor(_) if cell.2 < 0 => 0x80_7a_73,
            Block::Floor(Terrain::Pine) => 0x88_af_61,
            _ if shade < 85 => 0xa2_bf_68,
            _ if shade < 170 => 0xa9_c7_6e,
            _ => 0xa5_c2_6a,
        };
        let color = tone(color, depth);
        let [nw, ne, se, sw] = self.outline(cell, block);
        if matches!(block, Block::Ramp(_)) {
            draw_triangle(nw, ne, se, color);
            draw_triangle(nw, se, sw, color);
        } else {
            draw_rectangle(nw.x, nw.y, se.x - nw.x + 0.35, se.y - nw.y + 0.35, color);
        }
        self.south_face(world, cell, block);
        if self.grid {
            let line = Color::new(0.0, 0.0, 0.0, 0.13);
            draw_line(nw.x, nw.y, ne.x, ne.y, dpi(), line);
            draw_line(nw.x, nw.y, sw.x, sw.y, dpi(), line);
        }
        if let Block::Ramp(way) = block {
            self.chevrons(cell, way, depth);
        } else {
            self.ledges(world, cell, block, [nw, ne, se, sw]);
        }
    }

    /// The rock seen below a floor or a cut, down to the next column to the south.
    fn south_face(&self, world: &World, cell: Cell, block: Block) {
        let (x, y) = (f32::from(cell.0), f32::from(cell.1) + 0.5);
        for z in foot(world, cell, self.level)..roof(cell, block) {
            let depth = self.level.saturating_sub(z);
            let solid = world.block(Cell(cell.0, cell.1, z)) == Some(Block::Solid);
            let color = match (solid, z < 0) {
                (false, _) => 0x14_18_1c,
                (true, true) => 0x5d_5a_5b,
                (true, false) => 0x8d_78_5c,
            };
            let at = self.point(x - 0.5, y, f32::from(z) + 1.0);
            let high = LIFT * self.scale;
            draw_rectangle(
                at.x,
                at.y,
                self.scale + 0.35,
                high + 0.35,
                tone(color, depth),
            );
            if solid {
                let seam = if cell.0 & 1 == 0 { 0.38 } else { 0.62 };
                draw_rectangle(
                    at.x,
                    high.mul_add(seam, at.y),
                    self.scale,
                    high * 0.08,
                    Color::new(0.0, 0.0, 0.0, 0.16),
                );
            }
        }
        if let Block::Ramp((side, 0)) = block {
            let south = world.block(cell.offset((0, 1), 0));
            if !matches!(south, Some(Block::Solid | Block::Ramp(_))) {
                let base = f32::from(cell.2);
                let edge = f32::from(side).mul_add(0.5, x);
                draw_triangle(
                    self.point(x - 0.5, y, base),
                    self.point(x + 0.5, y, base),
                    self.point(edge, y, base + 1.0),
                    tone(0x8d_78_5c, self.level.saturating_sub(cell.2)),
                );
            }
        }
    }

    /// Marks every side where the ground drops, including those that hide their face.
    fn ledges(&self, world: &World, cell: Cell, block: Block, [nw, ne, se, sw]: [Vec2; 4]) {
        let own = roof(cell, block);
        let dark = Color::new(0.08, 0.12, 0.12, 0.6);
        for (way, a, b) in [
            ((0, -1), nw, ne),
            ((1, 0), ne, se),
            ((0, 1), sw, se),
            ((-1, 0), nw, sw),
        ] {
            let next = cell.offset(way, 0);
            let Some((other, kind)) = world.top(next.0, next.1, self.level) else {
                continue;
            };
            let joined = matches!(kind, Block::Ramp(_)) && world.step(cell, way) == Some(other);
            if roof(other, kind) < own && !joined {
                draw_line(a.x, a.y, b.x, b.y, (self.scale * 0.07).max(dpi()), dark);
            } else if way == (-1, 0) && roof(other, kind) > own {
                let shadow = Color::new(0.0, 0.0, 0.0, 0.18);
                draw_rectangle(a.x, a.y, self.scale * 0.18, b.y - a.y, shadow);
            }
        }
    }

    /// Two arrows pointing up the slope.
    fn chevrons(&self, cell: Cell, (dx, dy): Direction, depth: i16) {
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
                draw_line(tip.x, tip.y, end.x, end.y, width, tone(0x6b_55_38, depth));
            }
        }
    }
}

impl View {
    fn scale(&self) -> f32 {
        (screen_width() / 40.0).clamp(24.0 * dpi(), 40.0 * dpi()) * self.zoom
    }

    pub fn pan(&mut self, x: f32, y: f32) {
        self.follow = false;
        let edge = f32::from(EDGE);
        self.center.0 = (self.center.0 + x / self.scale()).clamp(-edge, edge);
        self.center.1 = (self.center.1 + y / self.scale()).clamp(-edge - 2.0, edge + 2.0);
    }

    /// Looks at another level while keeping the same columns under the camera.
    pub fn change_level(&mut self, by: i16) {
        let level = self.level.saturating_add(by).clamp(BOTTOM, TOP);
        let moved = f32::from(level.saturating_sub(self.level));
        self.center.1 = moved.mul_add(-LIFT, self.center.1);
        self.level = level;
        self.follow = false;
    }

    pub fn track(&mut self, world: &World, player: &Player, dt: f32) {
        self.blocked = (self.blocked - dt).max(0.0);
        if self.follow {
            self.level = player.cell.2;
            let (x, y, height) = player.position(world);
            let y = height.mul_add(-LIFT, y);
            let f = 1.0 - (-dt * 12.0).exp();
            self.center.0 = (x - self.center.0).mul_add(f, self.center.0);
            self.center.1 = (y - self.center.1).mul_add(f, self.center.1);
        }
    }

    pub fn pick(&self, world: &World, mouse: (f32, f32)) -> Option<(Cell, Block)> {
        let x = screen_width().mul_add(-0.5, mouse.0) / self.scale() + self.center.0;
        let y = screen_height().mul_add(-0.5, mouse.1) / self.scale() + self.center.1;
        cell_at(world, self.level, x, y)
    }

    pub fn draw(&self, world: &World, player: &Player, mouse: (f32, f32)) {
        clear_background(Color::from_hex(if self.level < 0 {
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
            level: self.level,
            grid: self.grid,
        };
        let columns: Vec<_> = (-EDGE..=EDGE)
            .filter(|x| (f32::from(*x) - self.center.0).abs() < half_width / scale + 1.0)
            .collect();
        let next = player.path.front().map_or(player.cell.1, |c| c.1);
        for y in -EDGE..=EDGE {
            // Raised and sunken tiles reach the screen from a few rows away.
            if (f32::from(y) - self.center.1).abs() > half_height / scale + 4.0 {
                continue;
            }
            let row: Vec<_> = columns
                .iter()
                .filter_map(|x| world.top(*x, y, self.level))
                .collect();
            for (cell, block) in &row {
                canvas.ground(world, *cell, *block);
            }
            for (cell, block) in &row {
                if let Block::Floor(kind) = block {
                    let at = canvas.middle(world, *cell);
                    let [shade, ..] = hash(cell.0, cell.1, world.seed);
                    let depth = self.level.saturating_sub(cell.2);
                    decoration(*kind, shade, depth, at, scale);
                }
            }
            if y == player.cell.1.max(next) && self.sees(world, player.cell) {
                let (x, y, height) = player.position(world);
                let at = canvas.point(x, y, height);
                let hop = if player.path.is_empty() {
                    0.0
                } else {
                    (player.progress * std::f32::consts::PI).sin() * scale * 0.07
                };
                explorer(at.x, at.y - hop, (scale / 32.0).max(0.82 * dpi()));
            }
        }
        let hover = self.pick(world, mouse);
        if let Some((cell, block)) = hover {
            let color = if block.open() {
                WHITE
            } else {
                Color::from_hex(0xf4_81_62)
            };
            canvas.ring(cell, block, 1.8, color);
        }
        let marker = |cell: Cell| {
            let alpha = if self.sees(world, cell) { 1.0 } else { 0.45 };
            Color::new(GOLD.r, GOLD.g, GOLD.b, alpha)
        };
        for node in &player.path {
            let at = canvas.middle(world, *node);
            draw_circle(at.x, at.y, (scale * 0.075).max(2.0 * dpi()), marker(*node));
        }
        if let Some(block) = world.block(player.cell) {
            canvas.ring(player.cell, block, 2.0, marker(player.cell));
        }
        self.hud(world.seed, player, hover);
    }

    /// Whether nothing covers this cell at the viewed level.
    fn sees(&self, world: &World, cell: Cell) -> bool {
        world
            .top(cell.0, cell.1, self.level)
            .is_some_and(|(top, _)| top == cell)
    }

    /// Every level from top to bottom, with the viewed one lit and the player's marked.
    fn ladder(&self, player: &Player) {
        let d = dpi();
        let x = screen_width() / d - 80.0;
        let rows = f32::from(TOP.saturating_sub(BOTTOM)) + 1.0;
        draw_rectangle(
            x * d,
            71.0 * d,
            66.0 * d,
            24.0f32.mul_add(rows, 12.0) * d,
            INK,
        );
        let mut y = 77.0;
        for z in (BOTTOM..=TOP).rev() {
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

    fn hud(&self, seed: u16, player: &Player, hover: Option<(Cell, Block)>) {
        let d = dpi();
        let bottom = screen_height() / d - 14.0;
        draw_rectangle(14.0 * d, 14.0 * d, 242.0 * d, 43.0 * d, INK);
        label("SWARM", 27.0, 41.0, GOLD);
        label(
            &format!("Map {seed:04}   {:.0} %", self.zoom * 100.0),
            105.0,
            41.0,
            WHITE,
        );
        draw_rectangle(14.0 * d, (bottom - 41.0) * d, 470.0 * d, 41.0 * d, INK);
        let Cell(col, row, level) = player.cell;
        let level = level_name(level);
        let terrain = hover.map_or("", |(_, block)| block.name());
        label(
            &format!(
                "{col}, {row}  ·  Level {level}  ·  {} steps  ·  {terrain}",
                player.steps
            ),
            26.0,
            bottom - 14.0,
            WHITE,
        );
        if screen_width() / d > 680.0 {
            let x = screen_width() / d - 303.0;
            draw_rectangle(x * d, 14.0 * d, 289.0 * d, 43.0 * d, INK);
            label("Arrows or click  ·  H Controls", x + 12.0, 41.0, WHITE);
        }
        self.ladder(player);
        if self.blocked > 0.0 {
            draw_rectangle(14.0 * d, (bottom - 88.0) * d, 134.0 * d, 41.0 * d, INK);
            label("Path blocked", 26.0, bottom - 61.0, GOLD);
        }
        if self.help {
            let x = (screen_width() / d).mul_add(0.5, -174.0);
            let y = (screen_height() / d).mul_add(0.5, -172.0);
            draw_rectangle(x * d, y * d, 348.0 * d, 344.0 * d, INK);
            let mut line = y + 32.0;
            for text in [
                "CONTROLS    ·    H to close",
                "Arrows    Tap to step or hold to walk",
                "Two arrows    Diagonal",
                "Left click    Choose a path",
                "R / F    View one level up / down",
                "Right drag    Pan the view",
                "Scroll or + / -    Zoom",
                "0    Reset zoom     Space    Recenter",
                "G    Grid     Esc    Stop",
                "N    New map and reset",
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

fn decoration(kind: Terrain, shade: u8, depth: i16, at: Vec2, s: f32) {
    let (x, y) = (at.x, at.y);
    let color = |hex| tone(hex, depth);
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(u.mul_add(s, x), v.mul_add(s, y), w * s, h * s, color(c));
    };
    match kind {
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
                    color(0x43_84_56),
                );
                draw_triangle(
                    vec2(x, base),
                    vec2(w.mul_add(s, x), base),
                    top,
                    color(0x23_5c_49),
                );
            }
        }
        Terrain::River => block(-0.18, -0.05, 0.37, 0.05, 0x77_c8_cb),
        Terrain::Bridge => {
            block(-0.51, -0.36, 1.02, 0.72, 0x70_46_2c);
            for i in 0_u8..6 {
                block(f32::from(i) / 6.0 - 0.5, -0.27, 0.14, 0.54, 0xd7_a0_59);
            }
        }
        Terrain::Grass if shade >= 48 => {}
        Terrain::Stone if shade >= 40 => {}
        Terrain::Stone => {
            block(-0.2, 0.08, 0.1, 0.06, 0x6a_66_62);
            block(0.12, -0.12, 0.07, 0.05, 0x6a_66_62);
        }
        Terrain::Grass => {
            block(-0.21, 0.07, 0.06, 0.11, 0x70_98_4b);
            block(-0.11, 0.03, 0.06, 0.13, 0x70_98_4b);
            if shade < 12 {
                block(-0.13, -0.02, 0.09, 0.09, 0xff_ed_b5);
            }
        }
        kind => {
            let tint = match kind {
                Terrain::Copper => 0xd6_76_43,
                Terrain::Iron => 0x85_a4_ba,
                Terrain::Coal => 0x44_46_4b,
                _ => 0xa2_ab_a3,
            };
            for (u, v, size) in [(-0.08, -0.03, 0.26), (0.19, 0.1, 0.15), (-0.26, 0.15, 0.12)] {
                draw_hexagon(
                    s.mul_add(u, x),
                    s.mul_add(v, y),
                    s * size,
                    s * 0.045,
                    true,
                    color(0x47_53_57),
                    color(tint),
                );
                block(u - 0.07, v - 0.08, 0.1, 0.05, 0xe6_dd_bc);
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
