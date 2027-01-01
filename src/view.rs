//! Draws the map from above at a slight tilt: one level up shifts a tile up the screen.

use crate::{
    canopy::{Canopy, Frame, part_at},
    foliage::{self, stature},
    ground::{SNOW, ground_color, mix, pick, shallow_color, water_color},
    growth::Humus,
    mapgen::{AREA, Stream, column, hash},
    overview::Overview,
    plants::{Look, Plant},
    player::Player,
    region::Salt,
    sky::{Fall, Storm, wind_name},
    timber,
    world::{
        BOTTOM, Block, Cell, Direction, Grade, HIGH, LOW, Ore, Province, Region, Rock, TOP,
        Terrain, World,
    },
};
use macroquad::prelude::{
    Color, Vec2, clear_background, draw_circle, draw_hexagon, draw_line, draw_rectangle, draw_text,
    draw_triangle, screen_height, screen_width, vec2,
};
use std::cell::RefCell;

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
    /// What the player is told for that time.
    pub notice: &'static str,
    pub level: i16,
    /// The whole map, while it is open.
    pub overview: Option<Overview>,
    /// The level chosen by hand, instead of the whole landscape.
    cut: Option<i16>,
    /// The trees in sight, kept from one image to the next.
    canopy: RefCell<Canopy>,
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
            notice: "",
            level: 0,
            overview: None,
            cut: None,
            canopy: RefCell::default(),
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
    let edge = f32::from(roof(cell, block)).mul_add(-LIFT, row) - 0.5;
    let feet = height.mul_add(-LIFT, y) + 0.35;
    let aside = (f32::from(cell.0) - x).abs() - 1.0;
    let below = (edge - feet) * 2.0;
    (1.0 - VEIL).mul_add(aside.max(below).clamp(0.0, 1.0), VEIL)
}

/// Opacity of a plant that is drawn some columns tall. It drops where its crown hides the player.
pub fn sheer(cell: Cell, tall: f32, (x, y, height): (f32, f32, f32)) -> f32 {
    let foot = f32::from(cell.2).mul_add(-LIFT, f32::from(cell.1));
    let feet = height.mul_add(-LIFT, y);
    let aside = (f32::from(cell.0) - x).abs();
    let hides = f32::from(cell.1) > y && foot - tall < feet && foot > feet - 1.0;
    if hides && aside < tall.mul_add(0.42, 0.4) {
        VEIL
    } else {
        1.0
    }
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
        let [shade, ..] = world.luck(cell.0, cell.1);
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
            let fall = block == Block::Floor(Terrain::Water)
                && !world.frozen(cell)
                && world
                    .top(cell.0, cell.1.saturating_add(1), self.ceiling)
                    .is_some_and(|(_, b)| b == Block::Floor(Terrain::Water));
            let (solid, color) = match world.block(Cell(cell.0, cell.1, z)) {
                _ if fall => {
                    let [luck, ..] = hash(cell.0, z, 5);
                    (false, pick([0x9c_d4_dc, 0xc4_e8_ec, 0x7c_c0_cc], luck))
                }
                Some(Block::Solid(rock)) => (true, face_color(rock)),
                Some(Block::Ramp(_)) if !world.outdoors(Cell(cell.0, cell.1, z)) => {
                    (true, 0x5d_5a_5b)
                }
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

    /// Follows the ground when it moves by some columns, rows and levels.
    pub fn shift(&mut self, Cell(x, y, z): Cell) {
        self.center.0 += f32::from(x);
        self.center.1 += f32::from(z).mul_add(-LIFT, f32::from(y));
        self.level = self.level.saturating_add(z);
        self.cut = self.cut.map(|level| level.saturating_add(z));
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

    /// The place under the mouse on the tilted plane.
    fn point(&self, mouse: (f32, f32)) -> (f32, f32) {
        let scale = self.scale();
        (
            screen_width().mul_add(-0.5, mouse.0) / scale + self.center.0,
            screen_height().mul_add(-0.5, mouse.1) / scale + self.center.1,
        )
    }

    /// The cell under the mouse, looking through the high ground that hides the player.
    pub fn pick(&self, world: &World, player: &Player, mouse: (f32, f32)) -> Option<(Cell, Block)> {
        let (x, y) = self.point(mouse);
        let ceiling = self.ceiling(world, player);
        let position = player.position(world);
        cell_at(world, ceiling, (x, y), |cell, block| {
            veil(cell, block, position) > 0.65
        })
        .or_else(|| cell_at(world, ceiling, (x, y), |_, _| true))
        .map(|(cell, block)| (cell, world.today(cell, block)))
    }

    pub fn draw(&self, world: &World, player: &Player, mouse: (f32, f32)) {
        if let Some(overview) = &self.overview {
            overview.draw(world, player);
            return;
        }
        let ceiling = self.ceiling(world, player);
        let landscape = self.landscape(world, player);
        clear_background(Color::from_hex(if landscape {
            0x31_8c_a0
        } else {
            0x1c_20_26
        }));
        let canvas = self.canvas(ceiling, landscape);
        let scale = canvas.scale;
        let (half_width, half_height) = (screen_width() * 0.5, screen_height() * 0.5);
        let columns: Vec<_> = (LOW..=HIGH)
            .filter(|x| (f32::from(*x) - self.center.0).abs() < half_width / scale + 1.0)
            .collect();
        let position = player.position(world);
        let frame = self.frame(
            &columns,
            half_height / scale,
            (position, landscape),
            &canvas,
        );
        let mut canopy = self.canopy.borrow_mut();
        canopy.look(world, &frame);
        let groves = canopy.seen(&frame);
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
                .map(|(cell, block)| (cell, world.today(cell, block)))
                .filter(|(cell, block)| {
                    // High ground reaches the screen from far away, and so does the foot of a cliff.
                    let at = |z: i16| f32::from(z).mul_add(-LIFT, f32::from(y)) - self.center.1;
                    let reach = half_height / scale + 2.5;
                    // The tallest trees reach the screen from further below.
                    at(roof(*cell, *block)) < reach + 4.0
                        && at(foot(world, *cell, ceiling)) > -reach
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
                let corner = canvas.point(
                    f32::from(cell.0) - 0.5,
                    f32::from(y) - 0.5,
                    f32::from(cell.2),
                );
                let spot = (cell.0, cell.1);
                if let Block::Floor(kind) = block {
                    canopy.floor(world, spot, (corner, scale), (canvas.alpha, kind.soil()));
                }
            }
            for (canvas, cell, block) in &row {
                let light = canopy.light((cell.0, cell.1));
                self.stand(world, canvas, (*cell, *block, light), position);
            }
            Canopy::row(
                &groves,
                y,
                &frame,
                &|x, y, height| canvas.point(x, y, height),
                &|hex, z| canvas.tone(hex, z),
            );
            if y == player.cell.1.max(next) && sees(player.cell) {
                walker(player, &canvas, position);
            }
        }
        if self.landscape(world, player) {
            air(world, player.cell.2, self.time);
        }
        let hover = self.pick(world, player, mouse);
        let words = self.words(world, (&canopy, &frame), mouse);
        let words = words.or_else(|| {
            hover.map(|(cell, block)| {
                let light = canopy.light((cell.0, cell.1));
                describe(world, cell, block, light)
            })
        });
        Self::marks(world, player, &canvas, hover);
        self.hud(world, player, &words.unwrap_or_default());
    }

    /// Where the ground lies on the screen.
    fn canvas(&self, ceiling: i16, landscape: bool) -> Canvas {
        let scale = self.scale();
        let (half_width, half_height) = (screen_width() * 0.5, screen_height() * 0.5);
        Canvas {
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
            clarity: if landscape { 0.988 } else { 0.93 },
            grid: self.grid,
        }
    }

    /// Draws what stands on a cell.
    fn stand(
        &self,
        world: &World,
        canvas: &Canvas,
        (cell, block, light): (Cell, Block, f32),
        position: (f32, f32, f32),
    ) {
        let scale = canvas.scale;
        let [shade, ..] = world.luck(cell.0, cell.1);
        if let Block::Solid(Rock::Ore(ore, grade)) = block {
            let top = f32::from(roof(cell, block));
            let at = canvas.point(f32::from(cell.0), f32::from(cell.1), top);
            nuggets(ore_color(ore), grade, at, scale, |hex| {
                canvas.tone(hex, cell.2)
            });
        }
        if let Block::Floor(kind) = block {
            let at = canvas.middle(world, cell);
            let mut dress = Dress::of(world, cell, kind, shade, self.time);
            if let Some((plant, height, _)) = &mut dress.look {
                *height *= crate::growth::stunted(plant.species(), light);
            }
            let tall = dress.look.map_or(0.0, |(_, height, _)| stature(height));
            let canvas = Canvas {
                alpha: canvas.alpha.min(sheer(cell, tall, position)),
                ..*canvas
            };
            decoration(kind, dress, at, scale, |hex| canvas.tone(hex, cell.2));
        }
    }

    /// The words for the tree under the mouse.
    fn words(
        &self,
        world: &World,
        (canopy, frame): (&Canopy, &Frame),
        mouse: (f32, f32),
    ) -> Option<String> {
        let point = self.point(mouse);
        if self.cut.is_some() || frame.player.is_none() {
            return self.part(world, point);
        }
        let foot = canopy.pick(frame, point)?;
        Some(describe(world, foot, world.block(foot)?, 1.0))
    }

    /// The part of a tree under the mouse, on the level where the ground is cut.
    fn part(&self, world: &World, (x, y): (f32, f32)) -> Option<String> {
        let row = (f32::from(self.level) + 0.5).mul_add(LIFT, y);
        let cell = Cell(column(x)?, column(row)?, self.level);
        let (plant, height, wood) = part_at(world, cell)?;
        Some(format!(
            "{}, {}, {height:.0} m tree",
            plant.name(),
            wood.name()
        ))
    }

    /// What the trees need to know about the screen.
    fn frame(
        &self,
        columns: &[i16],
        half: f32,
        (player, landscape): ((f32, f32, f32), bool),
        canvas: &Canvas,
    ) -> Frame {
        let (x, y, height) = player;
        Frame {
            columns: (
                columns.first().copied().unwrap_or(0),
                columns.last().copied().unwrap_or(0),
            ),
            rows: (self.center.1 - half, self.center.1 + half),
            ceiling: canvas.ceiling,
            player: landscape.then(|| (x, height.mul_add(-LIFT, y))),
            scale: canvas.scale,
            lift: LIFT,
        }
    }

    /// The path, the player's tile and the tile under the mouse, then the panels.
    fn marks(world: &World, player: &Player, canvas: &Canvas, hover: Option<(Cell, Block)>) {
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
    }

    /// Every level from top to bottom, with the viewed one lit and the player's marked.
    fn ladder(&self, world: &World, player: &Player) {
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
            label(&level_name(world.rung(z)), x + 14.0, y + 18.0, color);
            if z == player.cell.2 {
                draw_circle((x + 48.0) * d, (y + 12.0) * d, 4.0 * d, color);
            }
            y += 24.0;
        }
    }

    /// The date and the weather, under the name of the planet.
    fn weather(world: &World, player: &Player) {
        let (sky, level) = (&world.sky, player.cell.2);
        let fall = match (sky.storm(level), sky.fall(level)) {
            (Some(storm), _) => storm.name(),
            (None, Fall::None) => "Dry",
            (None, Fall::Rain) => "Rain",
            (None, Fall::Snow) => "Snow",
        };
        let river = match world.river(player.cell) {
            Some(stage) if stage >= 1.0 => "  ·  River in flood",
            Some(stage) if stage <= -1.0 => "  ·  River low",
            _ => "",
        };
        let speed = match sky.speed() {
            1 => "T  Faster".to_owned(),
            speed => format!("T  Time x{speed}"),
        };
        let text = format!(
            "{}  ·  {}  ·  {} °C  ·  {fall}  ·  {}{river}  ·  {speed}",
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

    fn hud(&self, world: &World, player: &Player, terrain: &str) {
        let d = dpi();
        let bottom = screen_height() / d - 14.0;
        draw_rectangle(14.0 * d, 14.0 * d, 290.0 * d, 43.0 * d, INK);
        label("SWARM", 27.0, 41.0, GOLD);
        label(
            &format!(
                "Planet {:05}   {:.0} %",
                world.anchor.seed,
                self.zoom * 100.0
            ),
            105.0,
            41.0,
            WHITE,
        );
        Self::weather(world, player);
        let Cell(col, row, level) = player.cell;
        let (east, south) = world.way(col, row);
        let meters = f32::from(level.saturating_add(world.datum)) * AREA;
        let region = if world.outdoors(player.cell) {
            world.region(col, row).map_or("", Region::name)
        } else {
            "Underground"
        };
        let status = format!(
            "{east}, {south}  ·  {region}  ·  {meters} m above the sea  ·  {} steps  ·  {terrain}",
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
        self.ladder(world, player);
        if self.blocked > 0.0 {
            let letters = f32::from(u8::try_from(self.notice.len()).unwrap_or(u8::MAX));
            let width = letters.mul_add(9.0, 26.0);
            draw_rectangle(14.0 * d, (bottom - 88.0) * d, width * d, 41.0 * d, INK);
            label(self.notice, 26.0, bottom - 61.0, GOLD);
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
                "Tab    Map of the ground around you",
                "Space    Recenter     0    Reset zoom",
                "G    Grid     Esc    Stop",
                "T    Time faster, then back to normal",
                "P    Planet, to start somewhere else",
                "N    New planet",
            ] {
                label(text, x + 17.0, line, WHITE);
                line += 32.0;
            }
        }
    }
}

/// The player, who hops a little while walking.
fn walker(player: &Player, canvas: &Canvas, position: (f32, f32, f32)) {
    let scale = canvas.scale;
    let (x, y, height) = position;
    let at = canvas.point(x, y, height);
    let hop = if player.path.is_empty() {
        0.0
    } else {
        (player.progress * std::f32::consts::PI).sin() * scale * 0.07
    };
    explorer(at.x, at.y - hop, (scale / 32.0).max(0.82 * dpi()));
}

fn level_name(level: i16) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// The height of a plant, and whether it is young or old.
fn size_of(plant: Plant, age: f32, light: f32) -> String {
    let species = plant.species();
    let part = crate::growth::stunted(species, light);
    let height = species.height(age) * part;
    let stage = if !species.ripe(age) {
        ", young"
    } else if part < 1.0 {
        ", small for lack of light"
    } else if age > f32::from(species.years) * 0.6 {
        ", old"
    } else {
        ""
    };
    if height < 1.0 {
        format!(", {:.0} cm{stage}", (height * 100.0).max(1.0))
    } else {
        format!(", {height:.0} m{stage}")
    }
}

/// What the rock and the plants have made of the soil of a cell.
fn soil_of(world: &World, cell: Cell, block: Block) -> String {
    let soil = matches!(block, Block::Floor(kind) if kind.soil());
    let Some(column) = world.column(cell.0, cell.1).filter(|_| soil) else {
        return String::new();
    };
    let Humus { acidity, leaves } = column.humus;
    let name = match acidity {
        v if v < 5.5 => "acid",
        v if v < 6.5 => "slightly acid",
        v if v < 7.4 => "neutral",
        _ => "limy",
    };
    let litter = match leaves {
        v if v > 0.55 => ", thick litter",
        v if v > 0.3 => ", thin litter",
        _ => "",
    };
    format!("  ·  {name} soil, pH {acidity:.1}{litter}")
}

/// What slows the player down on a cell.
fn underfoot(world: &World, cell: Cell) -> &'static str {
    let snow = world.sky.band(cell.2).snow;
    if snow > 10.0 && world.outdoors(cell) {
        return if snow > 50.0 { ", deep snow" } else { ", snow" };
    }
    match world.mud(cell) {
        mud if mud > 0.6 => ", deep mud",
        mud if mud > 0.25 => ", muddy",
        _ => "",
    }
}

/// The words for the block under the mouse, on the present day.
fn describe(world: &World, cell: Cell, block: Block, light: f32) -> String {
    let foot = world.foot(cell);
    if foot != cell {
        return world
            .block(foot)
            .map_or_else(String::new, |block| describe(world, foot, block, light));
    }
    let state = if let Block::Floor(Terrain::Plant(plant) | Terrain::Sapling(plant)) = block {
        let [shade, ..] = world.luck(cell.0, cell.1);
        let age = age_of(world, cell);
        let words = look_of(world, cell, plant, shade).words();
        format!("{}{words}", size_of(plant, age, light))
    } else {
        String::new()
    };
    let name = match block {
        Block::Floor(kind @ (Terrain::Water | Terrain::Ford)) => {
            let salt = match world.salt(cell.0, cell.1) {
                _ if world.flooded(cell) => "Deep flood water",
                Salt::Fresh => "Fresh water",
                Salt::Brackish => "Brackish water, not to drink",
                Salt::Salty => "Salt water, not to drink",
            };
            let shape = match kind {
                _ if world.frozen(cell) => ", frozen",
                Terrain::Ford => ", shallow",
                _ => "",
            };
            format!("{salt}{shape}")
        }
        _ => block.name(),
    };
    let flood = if state.is_empty() || !world.flooded(cell) {
        ""
    } else {
        ", in flood water"
    };
    format!(
        "{name}{state}{flood}{}{}",
        underfoot(world, cell),
        soil_of(world, cell, block)
    )
}

/// What the season does to a tile.
#[derive(Clone, Copy)]
struct Dress {
    shade: u8,
    /// The plant of the tile, its height and how it looks.
    look: Option<(Plant, f32, Look)>,
    /// Whether snow lies on it.
    white: bool,
    /// Whether the water is frozen.
    ice: bool,
    /// How the water runs, and whether it has just fallen from a higher level.
    stream: Option<Stream>,
    foam: bool,
    /// Seconds, for what moves.
    time: f32,
}

/// How a plant looks on the present day.
pub fn look_of(world: &World, cell: Cell, plant: Plant, shade: u8) -> Look {
    let date = world.sky.date() + if world.sky.south() { 0.5 } else { 0.0 };
    let luck = f32::from(shade) / 256.0;
    let look = plant.look(&world.sky.band(cell.2), date, luck);
    if plant.species().ripe(age_of(world, cell)) {
        return look;
    }
    // Young plants bear neither flowers nor fruit.
    Look {
        bloom: None,
        fruit: None,
        ..look
    }
}

/// The years that the plant of a cell has lived.
pub fn age_of(world: &World, cell: Cell) -> f32 {
    let born = world.column(cell.0, cell.1).map_or(0, |c| c.born);
    (world.age() - f32::from(born)).max(0.0)
}

impl Dress {
    fn of(world: &World, cell: Cell, kind: Terrain, shade: u8, time: f32) -> Self {
        let water = matches!(kind, Terrain::Water | Terrain::Ford);
        let column = Some(cell).filter(|_| water);
        let column = column.and_then(|c| world.column(c.0, c.1));
        Self {
            shade,
            time,
            stream: column.and_then(|c| c.stream),
            foam: water && falls(world, cell.offset((0, -1), 0), cell.2),
            look: match kind {
                Terrain::Plant(plant) | Terrain::Sapling(plant) => {
                    let age = age_of(world, cell);
                    let height = plant.species().height(age);
                    Some((plant, height, look_of(world, cell, plant, shade)))
                }
                _ => None,
            },
            white: world.sky.band(cell.2).snow > 6.0 && world.outdoors(cell),
            ice: water && world.frozen(cell),
        }
    }
}

/// Whether water stands in a column above a level.
fn falls(world: &World, cell: Cell, level: i16) -> bool {
    let top = world.top(cell.0, cell.1, TOP);
    top.is_some_and(|(c, b)| c.2 > level && b == Block::Floor(Terrain::Water))
}

/// The small lights on the water. They go with the current.
fn ripples(dress: Dress, block: impl Fn(f32, f32, f32, f32, u32), line: impl Fn([f32; 4])) {
    let luck = f32::from(dress.shade) / 256.0;
    if let Some(Stream { flow, middle, way }) = dress.stream {
        // A large river runs faster, and more so in its middle.
        let pace = flow.sqrt().sqrt().mul_add(0.16, 0.25) * middle.mul_add(0.7, 0.3);
        let along = dress.time.mul_add(pace, luck).fract();
        let (east, south) = way;
        let aside = (luck * 7.0).fract() - 0.5;
        let (u, v) = (
            (along - 0.5).mul_add(east, -(south * aside * 0.7)),
            (along - 0.5).mul_add(south, east * aside * 0.7),
        );
        if dress.shade < 150 {
            let end = |half: f32| (east.mul_add(half, u), south.mul_add(half, v));
            let (from, to) = (end(-0.16), end(0.16));
            line([from.0, from.1, to.0, to.1]);
        }
    } else if dress.shade < 90 {
        let sway = luck.mul_add(20.0, dress.time * 0.9).sin() * 0.08;
        block(sway - 0.18, -0.05, 0.37, 0.05, 0x77_c8_cb);
    }
    if dress.foam {
        for spot in [0.0_f32, 0.23, 0.46, 0.71] {
            let rise = (spot.mul_add(9.0, dress.time * 5.0) + luck).sin() * 0.05;
            block(spot - 0.48, rise - 0.46, 0.2, 0.16, 0xe4_f4_f4);
        }
    }
}

/// The light of the hour, and the rain or the snow that falls.
fn air(world: &World, level: i16, time: f32) {
    let sky = &world.sky;
    let (width, height) = (screen_width(), screen_height());
    let cover = |color: Color| draw_rectangle(0.0, 0.0, width, height, color);
    let storm = sky.storm(level);
    // When the days pass too fast, the nights and the storms would only flicker.
    if sky.speed() <= 60 {
        cover(Color::new(0.03, 0.06, 0.2, (1.0 - sky.light()) * 0.45));
        match storm {
            Some(Storm::Blizzard) => cover(Color::new(0.85, 0.9, 0.95, 0.3)),
            Some(Storm::Sand) => cover(Color::new(0.78, 0.58, 0.32, 0.42)),
            Some(_) => cover(Color::new(0.1, 0.13, 0.2, 0.3)),
            None => {}
        }
    }
    if storm.is_some_and(Storm::flashes) && sky.speed() == 1 {
        cover(Color::new(0.9, 0.93, 1.0, flash(time)));
    }
    let (east, _) = sky.wind();
    let drops = match (storm, sky.fall(level)) {
        (Some(Storm::Sand), _) => Drops {
            count: 420,
            speed: 130.0,
            lean: east.signum() * 7.0,
            long: 3.0,
            flake: false,
            color: Color::new(0.93, 0.78, 0.5, 0.5),
        },
        (_, Fall::None) => return,
        (_, Fall::Rain) => Drops {
            count: if storm.is_some() { 620 } else { 220 },
            speed: if storm.is_some() { 1_250.0 } else { 900.0 },
            lean: (east * 0.25).clamp(-0.8, 0.8),
            long: if storm.is_some() { 22.0 } else { 15.0 },
            flake: false,
            color: Color::new(0.75, 0.87, 0.95, 0.5),
        },
        (_, Fall::Snow) => Drops {
            count: if storm.is_some() { 900 } else { 220 },
            speed: if storm.is_some() { 260.0 } else { 110.0 },
            lean: if storm.is_some() {
                east.signum() * 2.2
            } else {
                (east * 0.25).clamp(-0.8, 0.8)
            },
            long: 0.0,
            flake: true,
            color: Color::new(1.0, 1.0, 1.0, 0.85),
        },
    };
    drops.draw(time);
}

/// Light of a distant lightning, which fades away softly. There are several seconds between two.
fn flash(time: f32) -> f32 {
    const EVERY: f32 = 7.0;
    let turn = (time / EVERY).floor();
    let [first, second, ..] = turn.to_bits().wrapping_mul(0x9e37_79b9).to_be_bytes();
    let since = time.rem_euclid(EVERY) - f32::from(first) / 60.0;
    if second < 90 || since < 0.0 {
        return 0.0;
    }
    (since / 0.5).mul_add(-1.0, 1.0).max(0.0) * 0.28
}

/// What falls over the screen.
struct Drops {
    count: i16,
    /// Points in a second, and how far each one goes aside on the way.
    speed: f32,
    lean: f32,
    long: f32,
    flake: bool,
    color: Color,
}

impl Drops {
    fn draw(&self, time: f32) {
        let (width, height, d) = (screen_width(), screen_height(), dpi());
        for drop in 0..self.count {
            let [across, down, fine, more] = hash(drop, 0, 91).map(f32::from);
            let pace = fine.mul_add(0.002, 0.8);
            let y = more
                .mul_add(4.0, down.mul_add(256.0, time * self.speed * pace * d))
                .rem_euclid(height + 40.0);
            let sway = if self.flake {
                (time + down).sin() * 12.0
            } else {
                0.0
            };
            let share = across.mul_add(256.0, fine) / 65_536.0;
            // What leaves on one side comes back on the other.
            let x = share
                .mul_add(width, y.mul_add(self.lean, sway * d))
                .rem_euclid(width + 40.0)
                - 20.0;
            if self.flake {
                let size = fine.mul_add(0.008, 2.0) * d;
                draw_rectangle(x, y, size, size, self.color);
            } else {
                draw_line(
                    x,
                    y,
                    (self.long * self.lean).mul_add(-d, x),
                    self.long.mul_add(-d, y),
                    1.3 * d,
                    self.color,
                );
            }
        }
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
        Terrain::Water => {
            ripples(dress, block, |[u, v, w, h]| {
                let (from, to) = (
                    (u.mul_add(s, x), v.mul_add(s, y)),
                    (w.mul_add(s, x), h.mul_add(s, y)),
                );
                draw_line(from.0, from.1, to.0, to.1, s * 0.05, color(0x8a_d4_d8));
            });
        }
        Terrain::Flood => ripples(dress, block, |_| {}),
        Terrain::Bed => {
            block(-0.28, -0.12, 0.2, 0.1, 0x8f_8a_7c);
            if shade < 120 {
                block(0.1, 0.12, 0.14, 0.08, 0xa9_a3_92);
            }
        }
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
        // The foot of the tree draws the whole trunk.
        Terrain::Trunk(..) => {}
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
        Terrain::Plant(_) | Terrain::Sapling(_) => {
            // The trees that fill several cells are drawn apart.
            let small =
                |(plant, height, _): &(Plant, f32, Look)| !timber::tall(plant.species(), *height);
            if let Some((plant, height, look)) = dress.look.filter(small) {
                foliage::draw((plant, height), &look, (shade, dress.white), at, s, &color);
            }
        }
        Terrain::Clay => {
            block(-0.3, -0.18, 0.34, 0.14, 0xd0_95_78);
            block(0.0, 0.08, 0.3, 0.12, 0x9c_5f_47);
        }
        Terrain::Boulder => nuggets(0xa2_ab_a3, Grade::Rich, at, s, color),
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

/// The color of a block seen from above, on the present day.
pub fn surface_color(world: &World, cell: Cell, block: Block, shade: u8) -> u32 {
    let white = || {
        let [luck, ..] = world.anchor.roll(cell.0, cell.1, 7).to_le_bytes();
        // Snow lies in drifts of a few tiles.
        let [drift, ..] = world.drift(cell.0, cell.1);
        let luck = f32::from(luck).mul_add(0.4, f32::from(drift) * 0.6) / 256.0;
        world.sky.band(cell.2).white(luck) && world.outdoors(cell)
    };
    match block {
        Block::Floor(_) if world.flooded(cell) => pick([0x7f_92_7a, 0x7a_8d_76, 0x85_97_7e], shade),
        Block::Floor(Terrain::Water | Terrain::Ford) if world.frozen(cell) => {
            let ice = pick([0xb4_d3_e0, 0xbd_da_e5, 0xab_cc_db], shade);
            if white() { mix(ice, SNOW, 0.6) } else { ice }
        }
        Block::Floor(Terrain::Water | Terrain::Ford) => {
            let color = bare_color(world, cell, block, shade);
            let turn = world.column(cell.0, cell.1).and_then(|column| column.turn);
            let high = turn.map_or(0.0, |turn| world.sky.stage(turn.flow));
            // A river that swells carries the earth of its banks.
            mix(color, 0x8a_86_5c, ((high - 0.5) * 0.4).clamp(0.0, 0.5))
        }
        Block::Floor(_) if white() => pick([SNOW, 0xe6_ed_f3, 0xf5_f8_fa], shade),
        Block::Ramp(_) if white() => 0xd6_d9_d8,
        _ => {
            let color = bare_color(world, cell, block, shade);
            mix(color, 0x5c_49_30, world.mud(cell) * 0.5)
        }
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
        Block::Floor(Terrain::Bed) => pick([0xb5_ab_92, 0xad_a3_8b, 0xbc_b3_9b]),
        Block::Floor(kind) => {
            let region = world.region(cell.0, cell.1).unwrap_or(Region::Mountain);
            if kind == Terrain::Ice {
                return pick([0xcf_e4_ee, 0xd8_ea_f2, 0xc6_dd_e9]);
            }
            if region.ocean() && world.shallow(cell.0, cell.1) {
                return shallow_color(region);
            }
            if matches!(kind, Terrain::Water | Terrain::Ford) && !region.ocean() {
                let (salt, bank) = world
                    .column(cell.0, cell.1)
                    .map_or((Salt::Fresh, 1.0), |c| (c.salt, c.bank));
                let color = water_color(salt);
                // The bed shows along the banks, and the middle is dark.
                let deep = ((bank - 1.0) / 7.0).clamp(0.0, 1.0);
                return if deep < 0.3 {
                    mix(0x9c_c0_a4, color, deep.mul_add(2.0, 0.4))
                } else {
                    mix(color, 0x10_40_60, (deep - 0.3) * 0.5)
                };
            }
            let province = world.province(cell.0, cell.1).unwrap_or(Province::Basin);
            ground_color(region, province, shade, &world.sky.band(cell.2))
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
