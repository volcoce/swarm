//! Draws the trees cell by cell, between the rows of the ground, and what lies under them.

use crate::{
    foliage::leaf_color,
    ground::{SNOW, mix},
    growth::{CROWN, light, taken},
    lay::Lay,
    plants::{Form, Look, Plant},
    scape::{Facing, Scape},
    timber::{self, Bit, DEPTH, LOFTY, SPREAD, Tree, Wood},
    view::{age_of, look_of},
    world::{Block, Cell, HIGH, LOW, Terrain},
};
use macroquad::prelude::{
    Color, Vec2, draw_circle, draw_line, draw_poly, draw_rectangle, draw_triangle, vec2,
};
use std::collections::HashMap;

/// Pixels in a tile below which only the top of the crowns is drawn.
const FAR: f32 = 16.0;
/// Columns around the player where the crowns open, and over which they close again.
const GAP: f32 = 6.5;
const EDGE: f32 = 2.5;
/// Columns along a square whose trees are made together.
const SIDE: i16 = 24;

/// The columns of a square, by its number.
fn square((u, v): (i16, i16)) -> impl Iterator<Item = (i16, i16)> {
    let (x, y) = (u.saturating_mul(SIDE), v.saturating_mul(SIDE));
    (0..SIDE)
        .flat_map(move |dy| (0..SIDE).map(move |dx| (x.saturating_add(dx), y.saturating_add(dy))))
}

/// What of the world is on the screen.
pub struct Frame {
    /// First and last column, and first and last row of the tilted plane.
    pub columns: (i16, i16),
    pub rows: (f32, f32),
    /// Nothing above this level is drawn.
    pub ceiling: i16,
    /// Where the player stands on the tilted plane, unless the ground is cut.
    pub player: Option<(f32, f32)>,
    /// Pixels in a tile.
    pub scale: f32,
    pub lay: Lay,
}

impl Frame {
    /// How much of a crown shows at a place. It opens around the player.
    fn open(&self, (x, row): (f32, f32)) -> f32 {
        self.player.map_or(1.0, |(u, v)| {
            let far = crate::mapgen::length(x - u, row - v);
            ((far - GAP) / EDGE).clamp(0.0, 1.0)
        })
    }
}

/// The colors of a tree on a day.
#[derive(Clone, Copy)]
struct Paint {
    leaf: u32,
    bark: u32,
    bloom: Option<u32>,
    fruit: Option<u32>,
    white: bool,
    /// Width of the trunk at the ground, in tiles, and the levels of the tree.
    wide: f32,
    high: f32,
    /// The first column and row of a trunk that fills two columns by two, from the foot.
    broad: Option<(i16, i16)>,
    /// Set for a tree with needles that hang in skirts, and how wide the lowest one is.
    skirt: Option<f32>,
}

/// One cell to draw.
struct Piece {
    cell: Cell,
    foot: Cell,
    bit: Bit,
    leaves: bool,
    /// Whether nothing of the tree covers it, and whether the cut goes through it.
    roof: bool,
    cut: bool,
    paint: Paint,
}

/// What a tree does to the ground below it.
#[derive(Clone, Copy, Default)]
struct Under {
    shade: bool,
    /// How much of the light the crowns take over the years, and the color of their old leaves.
    dim: f32,
    mould: Option<u32>,
    litter: Option<u32>,
}

/// The trees that stand on a square of ground, ready to be drawn.
pub struct Grove {
    /// Highest and lowest place of the ground on the tilted plane.
    span: (f32, f32),
    /// The day of its colors, and the year of its plants. It has none before it is first seen.
    day: Option<(u32, i16)>,
    rows: HashMap<i16, Vec<Piece>>,
    under: HashMap<(i16, i16), Under>,
}

/// What the trees in sight were made for.
type Made = (((i16, i16), Facing), i16, bool, Lay);

/// All the trees that were seen lately.
#[derive(Default)]
pub struct Canopy {
    groves: HashMap<(i16, i16), Grove>,
    /// The middle of the world, the cut and the detail for which they were made.
    made: Option<Made>,
}

/// A tree that is high enough to fill several cells.
struct Stand {
    foot: Cell,
    plant: Plant,
    height: f32,
    /// The width in tiles of a trunk that fills two columns by two.
    broad: Option<f32>,
    facing: Facing,
}

impl Stand {
    fn cells(&self, luck: [u8; 4]) -> Tree {
        let tree = timber::tree(self.plant.species(), self.height, luck);
        let tree = if self.broad.is_some() {
            timber::widened(&tree)
        } else {
            tree
        };
        timber::turned(tree, self.facing)
    }

    /// The first column and row of a broad trunk, which lies to the east and south of its foot.
    fn corner(&self) -> Option<(i16, i16)> {
        let (x, y) = self.facing.way((1, 1));
        self.broad.map(|_| (x.min(0), y.min(0)))
    }
}

/// The tree that stands on a column, if it is high enough to fill several cells.
fn standing(world: &Scape, x: i16, y: i16) -> Option<Stand> {
    let ground = world.column(x, y)?.ground;
    let cell = Cell(x, y, ground);
    let Some(Block::Floor(Terrain::Plant(plant))) = world.block(cell) else {
        return None;
    };
    if !plant.tree() {
        return None;
    }
    let (species, age) = (plant.species(), age_of(world, cell));
    let height = species.height(age);
    timber::tall(species, height).then(|| Stand {
        foot: cell,
        plant,
        height,
        facing: world.facing,
        broad: Some((species.trunk(age) * 0.5).clamp(1.3, 1.9)).filter(|_| world.broad(cell)),
    })
}

/// The tree that fills a cell, and its part there.
pub fn part_at(world: &Scape, cell: Cell) -> Option<(Plant, f32, Wood)> {
    crate::mapgen::disk(cell.0, cell.1, SPREAD).find_map(|(x, y, _)| {
        let found = standing(world, x, y)?;
        let tree = found.cells(world.luck(x, y));
        let at = (
            cell.2.checked_sub(found.foot.2)?,
            cell.1.checked_sub(y)?,
            cell.0.checked_sub(x)?,
        );
        Some((found.plant, found.height, tree.get(&at)?.wood))
    })
}

pub const fn bark(form: Form) -> u32 {
    match form {
        Form::Birch => 0xe0_dc_d0,
        Form::Eucalypt => 0xcb_b4_9c,
        Form::Pine => 0x9a_62_40,
        Form::Giant => 0x94_86_72,
        Form::Baobab => 0xa0_88_74,
        Form::Palm => 0x94_74_50,
        Form::Joshua => 0x8a_74_58,
        Form::Cane => 0x9a_a8_50,
        _ => 0x6f_52_3a,
    }
}

impl Paint {
    fn of(stand: &Stand, look: &Look, (white, luck): (bool, u8)) -> Self {
        let (plant, height) = (stand.plant, stand.height);
        let form = plant.species().form;
        // No two trees have quite the same green.
        let own = (f32::from(luck) / 256.0 - 0.5) * 0.3;
        let leaf = leaf_color(look, white);
        let leaf = if own > 0.0 {
            mix(leaf, 0xe8_e0_70, own)
        } else {
            mix(leaf, 0x10_40_38, -own)
        };
        let bark = match form {
            Form::Candelabra => leaf,
            _ => bark(form),
        };
        let stout = match form {
            Form::Baobab => 0.05,
            Form::Candelabra => 0.03,
            Form::Giant => 0.018,
            Form::Palm | Form::Cane | Form::Birch => 0.01,
            _ => 0.014,
        };
        Self {
            leaf,
            bark: if white { mix(bark, SNOW, 0.2) } else { bark },
            bloom: look.bloom,
            fruit: look.fruit,
            white,
            wide: stand
                .broad
                .unwrap_or_else(|| height.mul_add(stout, 0.14).min(0.95)),
            high: (height * 0.5).max(1.0),
            broad: stand.corner(),
            skirt: Some(plant.species().crown(height)).filter(|_| form == Form::Cone),
        }
    }
}

impl Canopy {
    /// Makes the trees that come into sight. Those already there change their colors a few at a
    /// time when a day has passed.
    pub fn look(&mut self, world: &Scape, frame: &Frame) {
        let made = (world.made(), frame.ceiling, frame.scale < FAR, frame.lay);
        if self.made != Some(made) {
            self.groves.clear();
            self.made = Some(made);
        }
        let day = (world.sky.day(), world.years());
        let mut late = 2_u8;
        for at in Self::around(frame) {
            let grove = self
                .groves
                .entry(at)
                .or_insert_with(|| Grove::of(world, at, frame.lay));
            if !grove.near(frame) || grove.day == Some(day) {
                continue;
            }
            if grove.day.is_some() {
                let Some(left) = late.checked_sub(1) else {
                    continue;
                };
                late = left;
            }
            grove.fill(world, frame, at);
            grove.day = Some(day);
        }
    }

    /// The squares of ground under the columns of the screen.
    fn around(frame: &Frame) -> impl Iterator<Item = (i16, i16)> + use<> {
        let square = |v: i16| v.clamp(LOW, HIGH).div_euclid(SIDE);
        let from = square(frame.columns.0.saturating_sub(SPREAD));
        let to = square(frame.columns.1.saturating_add(SPREAD));
        let lay = frame.lay;
        let (from, to) = match lay {
            Lay::Square => (from, to),
            Lay::Diamond => (square(LOW), square(HIGH)),
        };
        // From a corner, the columns of the screen cross the ground aslant.
        let edge = f32::from(SPREAD) * 2.0;
        let screen = (
            f32::from(frame.columns.0) - edge,
            f32::from(frame.columns.1) + edge,
        );
        let side = f32::from(SIDE);
        let crossed = move |(u, v): (i16, i16)| {
            let middle = (f32::from(u) - f32::from(v)) * side;
            lay == Lay::Square || middle + side > screen.0 && middle - side < screen.1
        };
        (square(LOW)..=square(HIGH))
            .flat_map(move |v| (from..=to).map(move |u| (u, v)))
            .filter(move |at| crossed(*at))
    }

    /// The squares whose trees may be on the screen.
    pub fn seen(&self, frame: &Frame) -> Vec<&Grove> {
        Self::around(frame)
            .filter_map(|at| self.groves.get(&at))
            .filter(|grove| grove.near(frame))
            .collect()
    }
}

impl Grove {
    fn of(world: &Scape, at: (i16, i16), lay: Lay) -> Self {
        let mut span = (f32::MAX, f32::MIN);
        for (x, y) in square(at) {
            if let Some(column) = world.column(x, y) {
                let (_, row) = lay.cell(Cell(x, y, column.ground));
                span = (span.0.min(row), span.1.max(row));
            }
        }
        Self {
            span,
            day: None,
            rows: HashMap::new(),
            under: HashMap::new(),
        }
    }

    /// Whether its trees may reach the screen.
    fn near(&self, frame: &Frame) -> bool {
        let edge = f32::from(SPREAD) + 1.0;
        let tall = f32::from(LOFTY) * frame.lay.lift();
        self.span.1 >= frame.rows.0 - edge && self.span.0 <= frame.rows.1 + edge + tall
    }

    fn fill(&mut self, world: &Scape, frame: &Frame, at: (i16, i16)) {
        self.rows.clear();
        self.under.clear();
        for (x, y) in square(at) {
            let found = standing(world, x, y);
            let found = found.filter(|f| f.foot.2.saturating_sub(DEPTH) <= frame.ceiling);
            if let Some(stand) = found {
                self.add(world, frame, &stand);
            }
        }
        for row in self.rows.values_mut() {
            row.sort_by_key(|piece| (piece.cell.2, piece.cell.0));
        }
    }

    /// The light that a tree takes from the ground, and the old leaves that lie there.
    fn dim(&mut self, stand: &Stand) {
        let species = stand.plant.species();
        let crown = species.crown(stand.height);
        let needles = matches!(species.form, Form::Cone | Form::Pine);
        let mould = if needles { 0x7c_5c_40 } else { 0x6e_5a_3c };
        for (x, y, far) in crate::mapgen::disk(stand.foot.0, stand.foot.1, CROWN) {
            if far < crown + 0.7 {
                let under = self.under.entry((x, y)).or_default();
                under.dim += taken(far, crown);
                under.mould = under.mould.or(Some(mould));
            }
        }
    }

    fn add(&mut self, world: &Scape, frame: &Frame, stand: &Stand) {
        let (foot, plant) = (stand.foot, stand.plant);
        // The column of a broad trunk that is the closest to the eye, on the left.
        let front = stand.corner().map(|(x, y)| (x, y.saturating_add(1)));
        let luck = world.luck(foot.0, foot.1);
        let look = look_of(world, foot, plant, luck[0]);
        let white = world.band(foot).snow > 6.0;
        let paint = Paint::of(stand, &look, (white, luck[1]));
        let tree = stand.cells(luck);
        self.dim(stand);
        let shown = |z: i16| foot.2.saturating_add(z) <= frame.ceiling;
        let leaves = |at: (i16, i16, i16)| {
            !look.bare && shown(at.0) && tree.get(&at).is_some_and(|bit| bit.leafy)
        };
        let falling = Some(look.turned).filter(|(_, part)| *part > 0.45 && !white);
        for ((z, v, u), bit) in &tree {
            let cell = foot.offset((*u, *v), *z);
            // A broad trunk is drawn once, from its front.
            let aside = front.is_some_and(|front| front != (*u, *v));
            let wood = if aside && bit.wood == Wood::Trunk {
                Wood::Twig
            } else {
                bit.wood
            };
            if bit.leafy {
                let under = self.under.entry((cell.0, cell.1)).or_default();
                under.shade |= !look.bare;
                under.litter = under.litter.or_else(|| falling.map(|f| f.0));
            }
            let cut = cell.2 == frame.ceiling;
            if !shown(*z) || wood == Wood::Root && !cut {
                continue;
            }
            let own = leaves((*z, *v, *u));
            if !own && wood == Wood::Twig {
                continue;
            }
            let roof = !leaves((z.saturating_add(1), *v, *u));
            let mut fronts = frame.lay.fronts().iter();
            let front =
                fronts.any(|(du, dv)| !leaves((*z, v.saturating_add(*dv), u.saturating_add(*du))));
            let small = frame.scale < FAR && !roof;
            let skirt = paint.skirt.is_some() && !cut;
            // The skirts of a fir cover its branches.
            if skirt && own && wood != Wood::Trunk {
                continue;
            }
            if own && !roof && !front && !skirt || own && small && !skirt {
                continue;
            }
            // A crown may reach into the slope of a hill.
            let ground = world.column(cell.0, cell.1).map_or(0, |c| c.ground);
            if *z > 0 && ground >= cell.2 {
                continue;
            }
            let depth = frame.lay.depth(cell.0, cell.1);
            self.rows.entry(depth).or_default().push(Piece {
                cell,
                foot,
                bit: Bit { wood, ..*bit },
                leaves: own,
                roof,
                cut,
                paint,
            });
        }
    }
}

impl Canopy {
    /// The foot of the tree whose crown is seen at a point of the tilted plane.
    pub fn pick(&self, frame: &Frame, (x, y): (f32, f32)) -> Option<Cell> {
        let groves = self.seen(frame);
        let pieces = groves
            .iter()
            .flat_map(|grove| grove.rows.values().flatten());
        pieces
            .filter(|piece| {
                let (own, row) = frame.lay.cell(piece.cell);
                let middle = frame.lay.lift().mul_add(-0.5, row);
                let near = (own - x).abs() <= 0.5 && (middle - y).abs() < 0.5;
                near && piece.leaves && frame.open((own, row)) > 0.5
            })
            .max_by_key(|piece| {
                let Cell(x, y, z) = piece.cell;
                (frame.lay.depth(x, y), z)
            })
            .map(|piece| piece.foot)
    }

    /// The share of the light that the crowns leave to a tile over the years.
    pub fn light(&self, spot: (i16, i16)) -> f32 {
        light(self.under(spot).dim)
    }

    /// What all the trees around do to a tile.
    fn under(&self, (x, y): (i16, i16)) -> Under {
        let mut under = Under::default();
        // The crowns of the next squares reach over the edge.
        let near = |v: i16| {
            let side = |by: i16| v.saturating_add(by).div_euclid(SIDE);
            side(SPREAD.saturating_neg())..=side(SPREAD)
        };
        for at in near(y).flat_map(|v| near(x).map(move |u| (u, v))) {
            let grove = self.groves.get(&at);
            if let Some(found) = grove.and_then(|grove| grove.under.get(&(x, y))) {
                under.shade |= found.shade;
                under.litter = under.litter.or(found.litter);
                under.dim += found.dim;
                under.mould = under.mould.or(found.mould);
            }
        }
        under
    }

    /// The colors laid over a tile: old leaves in the place of the grass, where the crowns let little
    /// light through to the soil, then the shade.
    fn cover(
        under: &Under,
        world: &Scape,
        (x, y): (i16, i16),
        (alpha, soil): (f32, bool),
    ) -> [Option<Color>; 3] {
        let column = world
            .column(x, y)
            .filter(|c| soil && world.band(Cell(x, y, c.ground)).snow <= 6.0);
        let mould = column.map(|column| {
            let dark = ((0.62 - light(under.dim)) / 0.38).clamp(0.0, 1.0);
            // The leaves lie there for some years after the tree is gone.
            let bare = dark.max((column.humus.leaves - 0.15) * 1.3).min(1.0);
            let [luck, ..] = world.luck(x, y);
            Color {
                // No two tiles hold as much.
                a: bare * f32::from(luck).mul_add(0.001, 0.62) * alpha,
                ..Color::from_hex(under.mould.unwrap_or(0x6e_5a_3c))
            }
        });
        // Ash and burnt stems hide the soil for a year or two.
        let ash = column.filter(|column| column.humus.ash > 0.1);
        let ash = ash.map(|column| {
            let [_, luck, ..] = world.luck(x, y);
            Color {
                a: column.humus.ash * f32::from(luck).mul_add(0.0012, 0.5) * alpha,
                ..Color::from_hex(0x24_20_20)
            }
        });
        let shade = under
            .shade
            .then(|| Color::new(0.02, 0.08, 0.08, 0.16 * alpha));
        [mould, ash, shade]
    }

    /// The same colors as on the floors around, on a ramp whose corners are given.
    pub fn slope(
        &self,
        world: &Scape,
        spot: (i16, i16),
        [nw, ne, se, sw]: [Vec2; 4],
        part: (f32, bool),
    ) {
        for color in Self::cover(&self.under(spot), world, spot, part)
            .into_iter()
            .flatten()
        {
            draw_triangle(nw, ne, se, color);
            draw_triangle(nw, se, sw, color);
        }
    }

    /// The shade and the fallen leaves on a tile, whose corner is given.
    pub fn floor(
        &self,
        world: &Scape,
        spot: (i16, i16),
        (corners, scale, lay): ([Vec2; 4], f32, Lay),
        (alpha, soil): (f32, bool),
    ) {
        let under = self.under(spot);
        let [at, ..] = corners;
        if lay == Lay::Diamond {
            self.slope(world, spot, corners, (alpha, soil));
        } else {
            for color in Self::cover(&under, world, spot, (alpha, soil))
                .into_iter()
                .flatten()
            {
                draw_rectangle(at.x, at.y, scale, scale, color);
            }
        }
        if let Some(hex) = under.litter {
            let luck = world.luck(spot.0, spot.1).map(|v| f32::from(v) / 256.0);
            let color = Color {
                a: 0.8 * alpha,
                ..Color::from_hex(mix(hex, 0x6a_4a_30, 0.25))
            };
            for (across, down) in luck.iter().zip(luck.iter().cycle().skip(1)) {
                let side = scale * 0.13;
                let (u, v) = lay.flat((across * 0.87, down * 0.87));
                draw_rectangle(
                    u.mul_add(scale, at.x),
                    v.mul_add(scale, at.y),
                    side,
                    side,
                    color,
                );
            }
        }
    }

    /// Draws the trees of a row, or of a slanted one from a corner. The ground gives the point of a place and its colors.
    pub fn row(
        groves: &[&Grove],
        y: i16,
        frame: &Frame,
        point: &dyn Fn(f32, f32, f32) -> Vec2,
        tone: &dyn Fn(u32, i16) -> Color,
    ) {
        let pieces = groves
            .iter()
            .filter_map(|grove| grove.rows.get(&y))
            .flatten();
        for piece in pieces {
            let Cell(_, _, z) = piece.cell;
            let (x, row) = frame.lay.cell(piece.cell);
            let inside = x > f32::from(frame.columns.0) - 1.5
                && x < f32::from(frame.columns.1) + 1.5
                && row > frame.rows.0 - 1.5
                && row < frame.rows.1 + 1.5;
            if !inside {
                continue;
            }
            let open = frame.open((x, row));
            let low = z.saturating_sub(piece.foot.2);
            let wood = match low {
                // The foot of a tree always shows, as it blocks the way.
                ..=1 => 1.0,
                2 => open.max(0.5),
                _ => open,
            };
            let color = |hex: u32, alpha: f32| {
                // A tree keeps the light of the ground where it stands.
                let color = tone(hex, piece.foot.2);
                Color {
                    a: color.a * alpha,
                    ..color
                }
            };
            if wood > 0.02 {
                piece.wood(frame, point, &|hex| color(hex, wood));
            }
            if piece.leaves && open > 0.02 {
                piece.leaf(frame, point, &|hex| color(hex, open));
            }
        }
    }
}

impl Piece {
    fn wood(
        &self,
        frame: &Frame,
        place: &dyn Fn(f32, f32, f32) -> Vec2,
        color: &dyn Fn(u32) -> Color,
    ) {
        let (s, paint) = (frame.scale * frame.lay.girth(), self.paint);
        let Cell(x, y, z) = self.cell;
        let (x, y, z) = (f32::from(x), f32::from(y), f32::from(z));
        let near = frame.lay.near();
        let dark = mix(paint.bark, 0x1c_1a_1c, 0.28);
        match self.bit.wood {
            Wood::Twig => {}
            Wood::Root => {
                let at = place(x, y, z + 1.0);
                for (u, v) in [(-0.35_f32, 0.2), (0.3, 0.3), (0.05, -0.38_f32)] {
                    let (to, wide) = (vec2(u.mul_add(s, at.x), v.mul_add(s, at.y)), s * 0.1);
                    draw_line(at.x, at.y, to.x, to.y, wide, color(0x94_76_54));
                }
                draw_circle(at.x, at.y, s * 0.11, color(0x94_76_54));
            }
            Wood::Trunk => {
                let low = self.cell.2.saturating_sub(self.foot.2);
                let part = (f32::from(low) / paint.high).mul_add(-0.55, 1.0);
                let wide = (paint.wide * part).max(0.1) * s;
                // A broad one stands in the middle of its four columns.
                let (x, y, back) = match (paint.broad, frame.lay) {
                    (None, _) => (x, y, 0.0),
                    (Some(_), Lay::Square) => (x + 0.5, y, s * 0.5),
                    (Some(_), Lay::Diamond) => (x + 0.5, y - 0.5, 0.0),
                };
                // The foot of the tree stands a little in front of the middle of its tile.
                let (x, y) = (x + near.0, y + near.1);
                let (foot, top) = (place(x, y, z), place(x, y, z + 1.0));
                let high = foot.y - top.y;
                draw_rectangle(
                    wide.mul_add(-0.5, foot.x),
                    top.y,
                    wide,
                    high + 0.5,
                    color(paint.bark),
                );
                draw_rectangle(
                    wide.mul_add(0.12, foot.x),
                    top.y,
                    wide * 0.38,
                    high + 0.5,
                    color(dark),
                );
                if self.paint.broad.is_some() {
                    // The folds of thick bark.
                    for side in [-0.36, -0.14, 0.02_f32] {
                        let fold = wide.mul_add(side, foot.x);
                        draw_rectangle(fold, top.y, s * 0.05, high + 0.5, color(dark));
                    }
                }
                if low == 0 {
                    draw_rectangle(
                        wide.mul_add(-0.68, foot.x),
                        s.mul_add(-0.1, foot.y),
                        wide * 1.36,
                        s * 0.12,
                        color(dark),
                    );
                }
                if self.cut {
                    // The rings of the wood.
                    let top = vec2(top.x, top.y - back);
                    draw_circle(top.x, top.y, wide.mul_add(0.5, s * 0.05), color(dark));
                    draw_circle(top.x, top.y, wide * 0.5, color(0xd8_b4_80));
                    draw_circle(top.x, top.y, wide * 0.25, color(0xb8_90_5c));
                }
            }
            Wood::Bough(from) | Wood::Branch(from) => {
                let thick = matches!(self.bit.wood, Wood::Bough(_));
                let share = if thick { 0.45_f32 } else { 0.25 };
                let wide = share.mul_add(paint.wide.min(1.0), 0.03);
                let start = self.foot.offset((from.0, from.1), from.2);
                let middle = |cell: Cell| {
                    place(
                        f32::from(cell.0) + near.0,
                        f32::from(cell.1) + near.1,
                        f32::from(cell.2) + 0.6,
                    )
                };
                let (from, to) = (middle(start), middle(self.cell));
                draw_line(from.x, from.y, to.x, to.y, wide * s, color(paint.bark));
                if !thick {
                    // Thin twigs spread from it, which show in winter.
                    let (across, up) = ((to.y - from.y) * 0.4, s * 0.38);
                    for side in [-0.5, 0.1, 0.55] {
                        draw_line(
                            to.x,
                            to.y,
                            s.mul_add(side * 0.8, to.x) + across,
                            to.y - up,
                            s * 0.035,
                            color(mix(paint.bark, 0x9a_84_6c, 0.3)),
                        );
                    }
                }
            }
        }
    }

    fn leaf(
        &self,
        frame: &Frame,
        place: &dyn Fn(f32, f32, f32) -> Vec2,
        color: &dyn Fn(u32) -> Color,
    ) {
        let (s, paint) = (frame.scale, self.paint);
        let Cell(x, y, z) = self.cell;
        let (across, down, up) = (
            x.saturating_sub(self.foot.0),
            y.saturating_sub(self.foot.1),
            z.saturating_sub(self.foot.2),
        );
        let [luck, turn, spot, _] = crate::mapgen::hash(x, y.wrapping_mul(7).wrapping_add(up), 77);
        let luck = f32::from(luck) / 256.0;
        let high = f32::from(up) / paint.high;
        if let Some(wide) = paint.skirt.filter(|_| !self.cut) {
            let front = self
                .paint
                .broad
                .map_or((0, 0), |(x, y)| (x, y.saturating_add(1)));
            if (across, down) == front {
                self.skirt(frame, place, color, wide * (1.0 - high).max(0.0));
            }
            return;
        }
        // The light comes from the north-west and from above. The rim of a crown lies lower.
        let middle = self.paint.broad.map_or((0.0, 0.0), |(x, y)| {
            (f32::from(x) + 0.5, f32::from(y) + 0.5)
        });
        let (across, down) = (f32::from(across) - middle.0, f32::from(down) - middle.1);
        let far = crate::mapgen::length(across, down);
        let side = (across + down).mul_add(0.05, far * 0.07);
        let light = luck.mul_add(0.16, high.mul_add(0.9, -0.68)) - side;
        let light = if self.roof {
            light + 0.12
        } else {
            light - 0.16
        };
        let hex = if light > 0.0 {
            mix(paint.leaf, 0xf0_f8_b0, light.min(0.3))
        } else {
            mix(paint.leaf, 0x0a_24_22, (-light).min(0.6))
        };
        let hex = if paint.white && self.roof {
            mix(hex, SNOW, 0.5)
        } else {
            hex
        };
        let at = place(
            (luck - 0.5).mul_add(0.25, f32::from(x)),
            f32::from(y),
            f32::from(z) + 0.5,
        );
        if s < FAR {
            let corner = s.mul_add(-0.6, at.x);
            draw_rectangle(corner, s.mul_add(-0.6, at.y), s * 1.2, s * 1.2, color(hex));
            return;
        }
        let round = luck.mul_add(0.12, 0.62) * s * frame.lay.girth().sqrt();
        draw_poly(at.x, at.y, 11, round, f32::from(turn), color(hex));
        if self.roof && turn > 90 {
            // A few leaves catch the light.
            let shift = (luck.mul_add(0.3, -0.3), luck.mul_add(-0.2, -0.1));
            let bright = mix(hex, 0xf4_ff_c0, 0.07);
            draw_poly(
                s.mul_add(shift.0, at.x),
                s.mul_add(shift.1, at.y),
                9,
                round * 0.4,
                0.0,
                color(bright),
            );
        }
        for (hex, share) in [(paint.bloom, 120), (paint.fruit, 70)] {
            if let Some(hex) = hex.filter(|_| spot < share) {
                let side = s * 0.13;
                for spot in [(-0.25, -0.1), (0.15, 0.12), (0.08, -0.32_f32)] {
                    draw_rectangle(
                        s.mul_add(spot.0, at.x),
                        s.mul_add(spot.1, at.y),
                        side,
                        side,
                        color(hex),
                    );
                }
            }
        }
    }

    /// One level of the needles of a fir.
    fn skirt(
        &self,
        frame: &Frame,
        place: &dyn Fn(f32, f32, f32) -> Vec2,
        color: &dyn Fn(u32) -> Color,
        wide: f32,
    ) {
        let (s, leaf) = (frame.scale, self.paint.leaf);
        let Cell(x, y, z) = self.cell;
        let more = if self.paint.broad.is_some() { 0.5 } else { 0.0 };
        let near = frame.lay.near();
        let back = if frame.lay == Lay::Diamond { more } else { 0.0 };
        let middle = place(
            f32::from(x) + more + near.0,
            f32::from(y) - back + near.1,
            f32::from(z),
        );
        // Each skirt covers the foot of the one above it.
        let half = (more.mul_add(0.8, wide) + 0.28) * s * frame.lay.girth();
        let rise = s * 2.3 * frame.lay.lift();
        let odd = z.rem_euclid(2) == 0;
        let (half, dim) = if odd {
            (half, 0.0)
        } else {
            (half * 0.86, 0.12)
        };
        let light = mix(mix(leaf, 0xf0_f8_b0, 0.14), 0x0a_24_22, dim);
        let dark = mix(leaf, 0x0a_24_22, 0.24 + dim);
        let light = if self.paint.white {
            mix(light, SNOW, 0.4)
        } else {
            light
        };
        let (top, low) = (
            vec2(middle.x, middle.y - rise),
            match frame.lay {
                Lay::Square => vec2(middle.x, s.mul_add(0.16, middle.y)),
                Lay::Diamond => vec2(middle.x, half.mul_add(0.3, middle.y)),
            },
        );
        draw_triangle(vec2(middle.x - half, middle.y), low, top, color(light));
        draw_triangle(low, vec2(middle.x + half, middle.y), top, color(dark));
    }
}
