//! Draws the map from above at a slight tilt: one level up shifts a tile up the screen.

use crate::{
    canopy::{Canopy, Frame, part_at},
    foliage::{self, stature},
    ground::{SNOW, ground_color, mix, pick, shallow_color, water_color},
    growth::Humus,
    hud::{Hud, Sight},
    keys::Keys,
    mapgen::{Anchor, Stream, column, hash, length},
    moist,
    overview::Overview,
    plants::{Look, Plant},
    player::Player,
    region::Salt,
    scape::{Facing, Scape},
    sky::{Fall, Storm},
    timber,
    world::{
        BOTTOM, Block, Cell, Grade, HIGH, LOW, Ore, Province, Region, Rock, TOP, Terrain, World,
    },
};
use macroquad::prelude::{
    Color, Mesh, Vec2, Vertex, clear_background, draw_circle, draw_ellipse_lines, draw_hexagon,
    draw_line, draw_mesh, draw_rectangle, draw_text, draw_triangle, screen_height, screen_width,
    vec2,
};
use std::cell::RefCell;

pub const INK: Color = Color::from_hex(0x19_2d_31);
pub const GOLD: Color = Color::from_hex(0xff_da_79);
pub const WHITE: Color = Color::from_hex(0xff_fc_e5);
const FOAM: Color = Color::new(0.78, 0.93, 0.93, 1.0);

/// Height of one level on screen, in tiles.
const LIFT: f32 = 0.5;
/// Opacity of the high ground that hides the player.
const VEIL: f32 = 0.3;

pub struct View {
    pub grid: bool,
    pub follow: bool,
    pub zoom: f32,
    pub hud: Hud,
    pub level: i16,
    /// Where the camera looks.
    pub facing: Facing,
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
            grid: false,
            follow: true,
            zoom: 1.0,
            hud: Hud::default(),
            level: 0,
            facing: Facing::North,
            overview: None,
            cut: None,
            canopy: RefCell::default(),
            time: 0.0,
            center: (0.0, 0.0),
        }
    }
}

/// How large the words and the panels are drawn. Macroquad already counts in points of the same size
/// on all screens, Retina or not. They only get smaller where a small window would cut them.
pub fn dpi() -> f32 {
    (screen_height() / 680.0)
        .min(screen_width() / 1_000.0)
        .clamp(0.5, 1.0)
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
    world: &Scape,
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

/// Whether a ramp is cut into the ground.
fn sunken(world: &Scape, cell: Cell) -> bool {
    world
        .column(cell.0, cell.1)
        .is_some_and(|column| cell.2 < column.ground)
}

/// The color of a slope in the light, which comes from the north-west.
fn lit(color: u32, block: Block) -> u32 {
    match block {
        Block::Ramp((0, 1)) => mix(color, 0xff_ff_ff, 0.2),
        Block::Ramp((1, _)) => mix(color, 0xff_ff_ff, 0.13),
        Block::Ramp((0, _)) => mix(color, 0x10_18_20, 0.16),
        Block::Ramp(_) => mix(color, 0x10_18_20, 0.22),
        _ => color,
    }
}

/// Whether the side of a ramp that rises to the east or to the west shows above the next block to the
/// south. A ramp that rises away from it, or toward its other end, leaves a part of it in sight. So
/// does any ground that is transparent because it hides the player.
pub const fn flank_shows(side: i16, south: Option<Block>, bared: bool) -> bool {
    match south {
        _ if bared => true,
        Some(Block::Solid(_) | Block::Ramp((0, -1))) => false,
        Some(Block::Ramp((way, _))) => way != side,
        _ => true,
    }
}

/// Height at which the south face of a column meets the next one.
fn foot(world: &Scape, cell: Cell, level: i16) -> i16 {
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

    fn middle(&self, world: &Scape, cell: Cell) -> Vec2 {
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

    fn ground(&self, world: &Scape, cell: Cell, block: Block) {
        let [shade, ..] = world.luck(cell.0, cell.1);
        let color = lit(surface_color(world, cell, block, shade), block);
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
        if !matches!(block, Block::Ramp(_)) {
            self.ledges(world, cell, block, [nw, ne, se, sw]);
        }
    }

    /// The ground of a cell, with the shade and the old leaves of the trees on it.
    fn covered(&self, world: &Scape, canopy: &Canopy, cell: Cell, block: Block) {
        self.ground(world, cell, block);
        let spot = (cell.0, cell.1);
        if let Block::Floor(kind) = block {
            let corner = self.point(
                f32::from(cell.0) - 0.5,
                f32::from(cell.1) - 0.5,
                f32::from(cell.2),
            );
            // Dead leaves and ash lie around the boulders too.
            let soil = kind.soil() || kind == Terrain::Boulder;
            canopy.floor(world, spot, (corner, self.scale), (self.alpha, soil));
        } else if matches!(block, Block::Ramp(_)) && world.outdoors(cell) {
            let part = (self.alpha, !sunken(world, cell));
            canopy.slope(world, spot, self.outline(cell, block), part);
        }
    }

    /// The rock seen below a floor or a cut, down to the next column to the south.
    fn south_face(&self, world: &Scape, cell: Cell, block: Block, overlap: f32) {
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
                Some(Block::Ramp(_)) => (true, face_color(Rock::Earth)),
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
            if flank_shows(side, world.block(cell.offset((0, 1), 0)), self.bared) {
                let base = f32::from(cell.2);
                let edge = f32::from(side).mul_add(0.5, x);
                draw_triangle(
                    self.point(x - 0.5, y, base),
                    self.point(x + 0.5, y, base),
                    self.point(edge, y, base + 1.0),
                    self.tone(face_color(Rock::Earth), cell.2),
                );
            }
        }
    }

    /// Marks every side where the ground drops, including those that hide their face.
    fn ledges(&self, world: &Scape, cell: Cell, block: Block, [nw, ne, se, sw]: [Vec2; 4]) {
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
        let (x, y) = self.facing.way((x, y));
        self.center.0 += f32::from(x);
        self.center.1 += f32::from(z).mul_add(-LIFT, f32::from(y));
        self.level = self.level.saturating_add(z);
        self.cut = self.cut.map(|level| level.saturating_add(z));
    }

    /// Turns the camera by a quarter around the middle of the screen.
    pub fn turn(&mut self, to: Facing) {
        let lift = f32::from(self.level) * LIFT;
        let middle = self.facing.ground((self.center.0, self.center.1 + lift));
        let (x, y) = to.point(middle);
        self.center = (x, y - lift);
        self.facing = to;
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
        self.time = (self.time + dt) % 1_000.0;
        if self.follow {
            self.cut = None;
            self.level = player.cell.2;
            let (x, y, height) = self.position(world, player);
            let y = height.mul_add(-LIFT, y);
            let f = 1.0 - (-dt * 12.0).exp();
            self.center.0 = (x - self.center.0).mul_add(f, self.center.0);
            self.center.1 = (y - self.center.1).mul_add(f, self.center.1);
        }
    }

    /// Where the player is seen: column, row and height.
    fn position(&self, world: &World, player: &Player) -> (f32, f32, f32) {
        let (x, y, height) = player.position(world);
        let (x, y) = self.facing.point((x, y));
        (x, y, height)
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
    pub fn pick(&self, world: &World, player: &Player, mouse: (f32, f32)) -> Option<Cell> {
        let (cell, _) = self.under(world, player, mouse)?;
        Some(self.facing.cell_back(cell))
    }

    /// The same cell where it is seen, and what it holds.
    fn under(&self, world: &World, player: &Player, mouse: (f32, f32)) -> Option<(Cell, Block)> {
        let (x, y) = self.point(mouse);
        let ceiling = self.ceiling(world, player);
        let position = self.position(world, player);
        let world = &Scape::new(world, self.facing);
        cell_at(world, ceiling, (x, y), |cell, block| {
            veil(cell, block, position) > 0.65
        })
        .or_else(|| cell_at(world, ceiling, (x, y), |_, _| true))
        .map(|(cell, block)| (cell, world.today(cell, block)))
    }

    pub fn draw(&self, world: &World, player: &Player, mouse: (f32, f32), keys: &Keys) {
        if let Some(overview) = &self.overview {
            overview.draw(world, player, keys);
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
        let position = self.position(world, player);
        let (land, turned) = (world, Scape::new(world, self.facing));
        let (own, shown) = (player, self.facing.player(player));
        let hover = self.under(land, own, mouse);
        let (world, player) = (&turned, &shown);
        let frame = self.frame(
            &columns,
            half_height / scale,
            (position, landscape),
            &canvas,
        );
        let mut canopy = self.canopy.borrow_mut();
        canopy.look(world, &frame);
        let groves = canopy.seen(&frame);
        // A swimmer may float over the row below.
        let line = row_of(player, position);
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
                canvas.covered(world, &canopy, *cell, *block);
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
            for (canvas, cell, _) in &row {
                self.marked(world, canvas, *cell);
            }
            if y == line && sees(player.cell) {
                walker(world, player, (&canvas, self.time), position);
            }
        }
        if landscape {
            bolts(world, &canvas);
            self.fog(world, &canvas, (&columns, half_height / scale));
            air(world, player.cell.2, self.time);
        }
        let words = self.words(world, (&canopy, &frame), mouse);
        let words = words.or_else(|| {
            hover.map(|(cell, block)| {
                let light = canopy.light((cell.0, cell.1));
                describe(world, cell, block, light)
            })
        });
        Self::marks(world, player, &canvas, hover);
        let hover = hover.map(|(cell, _)| self.facing.cell_back(cell));
        self.write((land, own, keys), hover, &words.unwrap_or_default());
    }

    fn write(
        &self,
        (world, player, keys): (&World, &Player, &Keys),
        cell: Option<Cell>,
        words: &str,
    ) {
        self.hud.draw(
            world,
            player,
            &Sight {
                zoom: self.zoom,
                level: self.level,
                cut: self.cut.is_some(),
                words,
                cell,
                facing: self.facing,
                keys,
            },
        );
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

    /// The fog, which thins out from one place to the next and drifts with the wind.
    fn fog(&self, world: &Scape, canvas: &Canvas, (columns, half): (&[i16], f32)) {
        const STEP: i16 = 2;
        let sky = world.sky;
        // When the days pass too fast, it would only flicker. Nowhere is it thicker than over water.
        if sky.speed() > 60 || sky.fog(1.0, 1.0) <= 0.0 {
            return;
        }
        let (Some(first), Some(last)) = (columns.first(), columns.last()) else {
            return;
        };
        let (east, south) = world.facing.stream(sky.wind());
        let drift = (east * self.time * 0.4, south * self.time * 0.4);
        let corner = |x: i16, y: i16| {
            let cell = world.top(x, y, canvas.ceiling)?.0;
            let (u, v) = (f32::from(x), f32::from(y));
            let uneven = Anchor::default().smooth(u - drift.0, v - drift.1, 9.0, 181);
            let thick = world.fog(cell) * uneven.mul_add(0.35, 0.75);
            let at = canvas.point(u, v, f32::from(cell.2) + 0.5);
            let color = Color::new(0.87, 0.9, 0.92, thick.clamp(0.0, 1.0) * 0.62);
            Some(Vertex::new(at.x, at.y, 0.0, 0.0, 0.0, color))
        };
        let even = |v: i16| v.saturating_sub(v.rem_euclid(STEP));
        let line = |y: i16| -> Vec<Vertex> {
            let across = (even(*first)..=last.saturating_add(STEP))
                .step_by(usize::from(STEP.unsigned_abs()));
            across.filter_map(|x| corner(x, y)).collect()
        };
        // High ground reaches the screen from far below.
        let top = column(self.center.1 - half)
            .unwrap_or(LOW)
            .saturating_sub(STEP);
        let low = column(self.center.1 + half)
            .unwrap_or(HIGH)
            .saturating_add(24);
        let mut above = line(even(top));
        let mut y = even(top).saturating_add(STEP);
        while y <= low {
            let below = line(y);
            strip(&above, &below);
            above = below;
            y = y.saturating_add(STEP);
        }
    }

    /// Draws what stands on a cell.
    fn stand(
        &self,
        world: &Scape,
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
            if let Some(log) = world.log(cell).filter(|_| kind.soil()) {
                let white = world.band(cell).white(0.5);
                log.draw(at, scale, white, &|hex| canvas.tone(hex, cell.2));
            }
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

    /// What lightning leaves on a cell: the strip of bark that it tears off a trunk, or a fire.
    fn marked(&self, world: &Scape, canvas: &Canvas, cell: Cell) {
        if world.scarred(cell) {
            scar(canvas, cell);
        }
        let strong = world.flame(cell);
        if strong > 0.0 {
            let at = canvas.middle(world, cell);
            let luck = world.luck(cell.0, cell.1).map(f32::from);
            fire((at, canvas.scale), luck, strong, self.time);
        }
    }

    /// The words for the tree under the mouse.
    fn words(
        &self,
        world: &Scape,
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
    fn part(&self, world: &Scape, (x, y): (f32, f32)) -> Option<String> {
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
    fn marks(world: &Scape, player: &Player, canvas: &Canvas, hover: Option<(Cell, Block)>) {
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
}

/// The row with which the player is drawn. A swimmer may float over the next one.
fn row_of(player: &Player, position: (f32, f32, f32)) -> i16 {
    let Cell(_, row, _) = player.cell;
    let over = position.1 - f32::from(row) > 0.3;
    let next = player.path.front().map_or(row, |next| next.1);
    row.saturating_add(i16::from(over)).max(next)
}

/// The player, who hops a little while walking.
fn walker(
    world: &Scape,
    player: &Player,
    (canvas, time): (&Canvas, f32),
    position: (f32, f32, f32),
) {
    let scale = canvas.scale;
    let (x, y, height) = position;
    let at = canvas.point(x, y, height);
    let k = (scale / 32.0).max(0.82 * dpi());
    if world.afloat(player.cell) {
        swimmer(at.x, (time * 2.6).sin().mul_add(0.8 * k, at.y), k, time);
        return;
    }
    let hop = if player.path.is_empty() {
        0.0
    } else {
        (player.progress * std::f32::consts::PI).sin() * scale * 0.07
    };
    explorer(at.x, at.y - hop, k);
    let depth = world.depth(player.cell);
    if depth > 0.0 {
        // The feet are under water.
        let high = (depth * 5.0).clamp(2.0, 6.0);
        let (wide, top) = (16.0 * k, (5.0 - high).mul_add(k, at.y));
        let water = Color::new(0.3, 0.55, 0.6, 1.0);
        draw_rectangle(8.0f32.mul_add(-k, at.x), top, wide, (high + 0.5) * k, water);
        draw_rectangle(8.0f32.mul_add(-k, at.x), top, wide, k, FOAM);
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
pub fn soil_of(world: &World, cell: Cell) -> String {
    let cell = world.foot(cell);
    let soil = matches!(world.block(cell), Some(Block::Floor(kind)) if kind.soil());
    let Some(column) = world.column(cell.0, cell.1).filter(|_| soil) else {
        return String::new();
    };
    let Humus {
        acidity,
        leaves,
        ash,
        food,
        silt,
        salt,
    } = column.humus;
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
    let ash = if ash > 0.1 { ", ash" } else { "" };
    let mud = if silt > 0.1 { ", river silt" } else { "" };
    let brine = match salt {
        v if v > 0.35 => ", salty",
        v if v > 0.1 => ", a little salt",
        _ => "",
    };
    let food = (food - 0.1) * 100.0;
    format!("{name}, pH {acidity:.1}{litter}{ash}{mud}{brine}, {food:+.0} % food from rot")
}

/// How much water the soil of a cell holds.
pub fn moisture_of(world: &World, cell: Cell) -> String {
    let cell = world.foot(cell);
    let (Some((full, near)), Some((lie, _))) = (world.moisture(cell), world.lie(cell)) else {
        return String::new();
    };
    let table = if near > 0.5 {
        ", water table close"
    } else {
        ""
    };
    let (words, drains) = (moist::words(full), lie.drains.words());
    format!("{words} ({:.0} % full), {drains}{table}", full * 100.0)
}

/// What slows the player down on a cell.
fn underfoot(world: &Scape, cell: Cell) -> &'static str {
    if world.flame(cell) > 0.0 {
        return ", on fire";
    }
    let snow = world.band(cell).snow;
    if snow > 10.0 && world.outdoors(cell) {
        return if snow > 50.0 { ", deep snow" } else { ", snow" };
    }
    if world.damp(cell) > 0.1 {
        return ", wet from the flood";
    }
    let dew = world.sky.dew() > 1.0 && world.outdoors(cell);
    match world.mud(cell) {
        mud if mud > 0.6 => ", deep mud",
        mud if mud > 0.25 => ", muddy",
        _ if dew && world.sky.warmth(cell.2) < 2.0 => ", white frost",
        _ if dew => ", dew",
        _ => "",
    }
}

/// The words for the block under the mouse, on the present day.
fn describe(world: &Scape, cell: Cell, block: Block, light: f32) -> String {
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
        let struck = if world.scarred(cell) {
            ", struck by lightning"
        } else {
            ""
        };
        format!("{}{words}{struck}", size_of(plant, age, light))
    } else {
        String::new()
    };
    let log = world.log(cell).map(|log| {
        let name = log.plant.name();
        format!("Fallen trunk, {name}{}", log.state())
    });
    let name = match block {
        Block::Floor(kind) if log.is_some() && kind.soil() => log.unwrap_or_default(),
        Block::Floor(Terrain::Water) => {
            let salt = match world.salt(cell.0, cell.1) {
                _ if world.flooded(cell) => "Deep flood water",
                _ if world.spring(cell) => "Spring water",
                Salt::Fresh => "Fresh water",
                Salt::Brackish => "Brackish water, not to drink",
                Salt::Salty => "Salt water, not to drink",
            };
            let (east, south) = world.current(cell);
            let shape = match length(east, south) {
                _ if world.frozen(cell) => ", frozen",
                speed if speed > 1.5 => ", very strong current",
                speed if speed > 0.8 => ", strong current",
                _ if !world.afloat(cell) => ", shallow",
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
    format!("{name}{state}{flood}{}", underfoot(world, cell))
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
    /// Tiles that the lights on the water go in a second.
    pace: f32,
    foam: bool,
    /// Seconds, for what moves.
    time: f32,
}

/// How a plant looks on the present day.
pub fn look_of(world: &Scape, cell: Cell, plant: Plant, shade: u8) -> Look {
    let date = world.sky.season_date();
    let luck = f32::from(shade) / 256.0;
    let look = plant.look(&world.band(cell), date, luck);
    if plant.species().ripe(age_of(world, cell)) {
        // The fruit of a frozen flower is missing, for as many plants as the seeds that are.
        let flowers = plant.species().flowers().filter(|_| look.fruit.is_some());
        let lost = flowers.map_or(0.0, |dates| world.sky.nipped(dates, cell.2));
        let nipped = luck.mul_add(7.0, 0.3).fract() < lost;
        return Look {
            fruit: look.fruit.filter(|_| !nipped),
            nipped,
            ..look
        };
    }
    // Young plants bear neither flowers nor fruit.
    Look {
        bloom: None,
        fruit: None,
        ..look
    }
}

/// The years that the plant of a cell has lived.
pub fn age_of(world: &Scape, cell: Cell) -> f32 {
    let born = world.column(cell.0, cell.1).map_or(0, |c| c.born);
    (world.age() - f32::from(born)).max(0.0)
}

impl Dress {
    fn of(world: &Scape, cell: Cell, kind: Terrain, shade: u8, time: f32) -> Self {
        let water = kind == Terrain::Water;
        let column = Some(cell).filter(|_| water);
        let column = column.and_then(|c| world.column(c.0, c.1));
        Self {
            shade,
            time,
            stream: column.and_then(|c| c.stream),
            pace: if water {
                let (east, south) = world.current(cell);
                length(east, south).mul_add(1.6, 0.1).min(3.0)
            } else {
                0.0
            },
            foam: water && falls(world, cell.offset((0, -1), 0), cell.2),
            look: match kind {
                Terrain::Plant(plant) | Terrain::Sapling(plant) => {
                    let age = age_of(world, cell);
                    let height = plant.species().height(age);
                    Some((plant, height, look_of(world, cell, plant, shade)))
                }
                _ => None,
            },
            white: world.band(cell).snow > 6.0 && world.outdoors(cell),
            ice: water && world.frozen(cell),
        }
    }
}

/// Whether water stands in a column above a level.
fn falls(world: &Scape, cell: Cell, level: i16) -> bool {
    let top = world.top(cell.0, cell.1, TOP);
    top.is_some_and(|(c, b)| c.2 > level && b == Block::Floor(Terrain::Water))
}

/// The small lights on the water. They go with the current.
fn ripples(dress: Dress, block: impl Fn(f32, f32, f32, f32, u32), line: impl Fn([f32; 4])) {
    let luck = f32::from(dress.shade) / 256.0;
    if let Some(Stream { way, .. }) = dress.stream {
        // Large rivers, their middle and above all floods run faster.
        let along = dress.time.mul_add(dress.pace, luck).fract();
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

/// Fills the space between two lines of points, whose colors run into each other.
fn strip(above: &[Vertex], below: &[Vertex]) {
    if above.len() != below.len() {
        return;
    }
    let quads = above.windows(2).zip(below.windows(2));
    let (mut vertices, mut indices) = (Vec::new(), Vec::new());
    for (above, below) in quads {
        let corners = above.iter().chain(below);
        if corners.clone().all(|corner| corner.color[3] == 0) {
            continue;
        }
        let Ok(first) = u16::try_from(vertices.len()) else {
            break;
        };
        vertices.extend(corners.copied());
        indices.extend([0, 1, 2, 1, 3, 2].map(|n: u16| first.saturating_add(n)));
    }
    if !vertices.is_empty() {
        draw_mesh(&Mesh {
            vertices,
            indices,
            texture: None,
        });
    }
}

/// The light of the hour, and the rain or the snow that falls.
fn air(world: &Scape, level: i16, time: f32) {
    let sky = world.sky;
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
    let (east, _) = world.facing.stream(sky.wind());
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

/// The strip of bark that lightning has torn off a trunk.
fn scar(canvas: &Canvas, cell: Cell) {
    let spot = |(up, side): (f32, f32)| {
        let (x, y) = (f32::from(cell.0), f32::from(cell.1));
        canvas.point(side.mul_add(0.05, x), y, up + f32::from(cell.2))
    };
    let turns = [(0.0, 1.0), (0.5, -1.0), (1.0, 1.0), (1.5, -1.0), (2.1, 0.5)].map(spot);
    for (from, to) in turns.iter().zip(turns.iter().skip(1)) {
        for (wide, hex) in [(0.09, 0x2c_20_1c), (0.045, 0xe6_cf_a0)] {
            let color = canvas.tone(hex, cell.2);
            draw_line(from.x, from.y, to.x, to.y, canvas.scale * wide, color);
        }
    }
}

/// The flames of a tile and their smoke. They sway slowly, and do not flash.
fn fire((at, scale): (Vec2, f32), lucks: [f32; 4], strong: f32, time: f32) {
    let sides = [-0.25, 0.22, 0.0];
    let glow = Color::new(0.95, 0.5, 0.15, 0.16 * strong);
    draw_circle(at.x, at.y, scale * 0.95, glow);
    for (luck, side) in lucks.into_iter().zip(sides) {
        let sway = time.mul_add(2.2, luck).sin();
        let high = strong * sway.mul_add(0.12, luck.mul_add(0.0015, 0.7)) * scale;
        let foot = vec2(scale.mul_add(side, at.x), scale.mul_add(0.25, at.y));
        for (part, hex) in [(1.0, 0xd8_5a_22), (0.55, 0xf4_b8_42)] {
            let wide = scale * 0.23 * part * strong;
            draw_triangle(
                vec2(foot.x - wide, foot.y),
                vec2(foot.x + wide, foot.y),
                vec2(
                    sway.mul_add(scale * 0.05, foot.x),
                    high.mul_add(-part, foot.y),
                ),
                Color {
                    a: 0.9,
                    ..Color::from_hex(hex)
                },
            );
        }
    }
    // The smoke rises and thins out.
    let [luck, ..] = lucks;
    let part = time.mul_add(0.25, luck / 256.0).fract();
    draw_circle(
        scale.mul_add(part * 0.4, at.x),
        scale.mul_add(part.mul_add(-1.8, -0.3), at.y),
        part.mul_add(0.35, 0.15) * scale,
        Color::new(0.35, 0.34, 0.34, (1.0 - part) * 0.3 * strong),
    );
}

/// The lightning of the last second. When the time runs fast, it would only flicker.
fn bolts(world: &Scape, canvas: &Canvas) {
    if world.sky.speed() == 1 {
        for (cell, high, since) in world.bolts() {
            bolt(canvas, cell, high, since);
        }
    }
}

/// Lightning that comes down on what stands on a cell, and fades away softly.
fn bolt(canvas: &Canvas, cell: Cell, high: f32, since: f32) {
    let (x, y) = (f32::from(cell.0), f32::from(cell.1));
    let end = canvas.point(x, y, high.mul_add(0.5, f32::from(cell.2)));
    let inside = |v: f32, size: f32| v > 0.0 && v < size;
    if !inside(end.x, screen_width()) || !inside(end.y, screen_height() * 1.3) {
        return;
    }
    let alpha = (since / 0.9).mul_add(-1.0, 1.0).clamp(0.0, 1.0);
    let light = |strength: f32| Color::new(0.88, 0.92, 1.0, alpha * strength);
    let size = canvas.scale.max(12.0);
    let mut at = end;
    for step in 0..60 {
        if at.y < -size {
            break;
        }
        let [aside, up, fork, lean] = hash(cell.0, cell.1, step).map(f32::from);
        let next = vec2(
            (aside / 255.0 - 0.5).mul_add(size * 1.5, at.x),
            (up / 255.0).mul_add(-size, size.mul_add(-0.6, at.y)),
        );
        draw_line(at.x, at.y, next.x, next.y, size * 0.34, light(0.16));
        draw_line(at.x, at.y, next.x, next.y, size * 0.1, light(0.95));
        if fork < 70.0 {
            let way = if lean < 128.0 { -1.0 } else { 1.0 };
            let tip = vec2((way * size).mul_add(1.1, next.x), size.mul_add(1.2, next.y));
            draw_line(next.x, next.y, tip.x, tip.y, size * 0.05, light(0.6));
        }
        at = next;
    }
    draw_circle(end.x, end.y, size * 0.9, light(0.14));
    draw_circle(end.x, end.y, size * 0.35, light(0.4));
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
pub fn surface_color(world: &Scape, cell: Cell, block: Block, shade: u8) -> u32 {
    let white = || {
        let luck = world.flake(cell.0, cell.1);
        // Snow lies in drifts of a few tiles.
        let [drift, ..] = world.drift(cell.0, cell.1);
        let luck = f32::from(luck).mul_add(0.4, f32::from(drift) * 0.6) / 256.0;
        world.band(cell).white(luck) && world.outdoors(cell)
    };
    match block {
        Block::Floor(_) if world.flooded(cell) => pick([0x7f_92_7a, 0x7a_8d_76, 0x85_97_7e], shade),
        Block::Floor(Terrain::Water) if world.frozen(cell) => {
            let ice = pick([0xb4_d3_e0, 0xbd_da_e5, 0xab_cc_db], shade);
            if white() { mix(ice, SNOW, 0.6) } else { ice }
        }
        Block::Floor(Terrain::Water) => {
            let color = bare_color(world, cell, block, shade);
            let turn = world.column(cell.0, cell.1).and_then(|column| column.turn);
            let turn = turn.filter(|turn| !turn.spring);
            let high = turn.map_or(0.0, |turn| world.sky.stage(turn.flow));
            // A river that swells carries the earth of its banks.
            mix(color, 0x8a_86_5c, ((high - 0.5) * 0.4).clamp(0.0, 0.5))
        }
        Block::Ramp(_) | Block::Floor(_) if white() => pick([SNOW, 0xe6_ed_f3, 0xf5_f8_fa], shade),
        _ => {
            let color = bare_color(world, cell, block, shade);
            let color = mix(color, 0x3c_4a_52, world.damp(cell) * 0.55);
            let color = mix(color, 0x5c_49_30, world.mud(cell) * 0.5);
            let dew = (world.sky.dew() * 0.3).min(1.0);
            if dew <= 0.0 || !world.outdoors(cell) {
                color
            } else if world.sky.warmth(cell.2) < 2.0 {
                // White frost.
                mix(color, 0xe2_ea_ee, dew * 0.45)
            } else {
                mix(color, 0xb4_cc_c6, dew * 0.18)
            }
        }
    }
}

/// The color of a block without snow nor ice.
fn bare_color(world: &Scape, cell: Cell, block: Block, shade: u8) -> u32 {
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
        Block::Ramp(_) | Block::Floor(_) if !world.outdoors(cell) => {
            pick([0x86_80_78, 0x80_7a_73, 0x83_7d_75])
        }
        // A ramp cut into the ground shows the earth, and the others are covered like the land.
        Block::Ramp(_) if sunken(world, cell) => pick([0x8d_6e_4c, 0x87_69_48, 0x93_74_51]),
        Block::Ramp(_) => {
            let region = world.region(cell.0, cell.1).unwrap_or(Region::Mountain);
            let province = world.province(cell.0, cell.1).unwrap_or(Province::Basin);
            ground_color(region, province, shade, &world.band(cell))
        }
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
            if kind == Terrain::Water && !region.ocean() {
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
            ground_color(region, province, shade, &world.band(cell))
        }
    }
}

/// The head of somebody who swims, and the rings that they leave on the water.
fn swimmer(x: f32, y: f32, k: f32, time: f32) {
    let block = |u: f32, v: f32, w: f32, h: f32, c| {
        draw_rectangle(
            u.mul_add(k, x),
            v.mul_add(k, y),
            w * k,
            h * k,
            Color::from_hex(c),
        );
    };
    for shift in [0.0, 0.5] {
        let age = time.mul_add(0.7, shift).fract();
        let size = age.mul_add(9.0, 7.0) * k;
        let ring = Color {
            a: (1.0 - age) * 0.6,
            ..FOAM
        };
        let middle = 1.0f32.mul_add(k, y);
        draw_ellipse_lines(x, middle, size, size * 0.45, 0.0, 1.2 * k, ring);
    }
    block(-6.0, -9.0, 12.0, 10.0, 0x29_2c_35);
    block(-5.0, -11.0, 10.0, 4.0, 0x29_2c_35);
    block(-5.0, -8.0, 10.0, 5.0, 0xef_58_2c);
    block(-4.0, -10.0, 8.0, 3.0, 0xff_79_30);
    block(-4.0, -6.0, 8.0, 5.0, 0xff_df_a1);
    for a in [-3.0, 1.0] {
        block(a, -5.0, 2.0, 2.0, 0x28_29_38);
    }
    // The arms, one after the other.
    let reach = (time * 5.0).sin() * 2.0;
    block(-10.0, reach - 1.0, 4.0, 2.0, 0xff_df_a1);
    block(6.0, -reach - 1.0, 4.0, 2.0, 0xff_df_a1);
    draw_triangle(
        vec2(5.0f32.mul_add(-k, x), 19.0f32.mul_add(-k, y)),
        vec2(5.0f32.mul_add(k, x), 19.0f32.mul_add(-k, y)),
        vec2(x, 13.0f32.mul_add(-k, y)),
        GOLD,
    );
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
