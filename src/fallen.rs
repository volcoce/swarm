//! Trunks that lie on the ground after a storm or at the end of a long life. Each column only knows
//! the piece that lies on it, where the foot of the tree was and where the trunk ends, so that a
//! trunk may lie across the border of two plots.

use crate::{
    canopy::bark,
    ground::{SNOW, mix},
    lay::Lay,
    mapgen::{column, length},
    plants::{Form, Plant},
    world::Direction,
};
use macroquad::prelude::{Color, Vec2, draw_circle, draw_line, draw_triangle, vec2};

/// Columns of the longest trunk. The top of a tall tree breaks to pieces when it falls.
const LONG: f32 = 8.0;
/// Height in meters from which a tree leaves a trunk.
pub const TALL: f32 = 6.0;
/// What is left of a trunk when seeds find enough soil in its wood.
pub const SOFT: f32 = 0.4;

/// The piece of a fallen trunk that lies on a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Log {
    pub plant: Plant,
    /// The ways from this column to where the tree stood, and to where the trunk ends.
    pub foot: Direction,
    pub tip: Direction,
    /// Its width at the foot, in meters.
    pub wide: f32,
    /// How much of its wood is left, from 1 down to 0.
    pub left: f32,
}

impl Log {
    /// Years until the wood is gone, where it is neither warm nor cold, and neither dry nor wet.
    /// Thick trunks last longer, and so do those full of resin.
    pub fn span(&self) -> f32 {
        let resin = matches!(
            self.plant.species().form,
            Form::Cone | Form::Pine | Form::Column
        );
        let years = self.wide.min(1.2).mul_add(45.0, 12.0);
        if resin { years * 1.4 } else { years }
    }

    /// The same piece after some years of weather, unless nothing is left of it.
    pub fn rotten(self, years: f32) -> Option<Self> {
        let left = self.left - years / self.span();
        (left > 0.0).then_some(Self { left, ..self })
    }

    /// How rotten it is, in words.
    pub fn state(&self) -> &'static str {
        match self.left {
            v if v > 0.8 => "",
            v if v > SOFT => ", with moss",
            _ => ", rotten",
        }
    }
}

/// The place some way from another one.
fn go(from: Vec2, way: Vec2, far: f32) -> Vec2 {
    vec2(way.x.mul_add(far, from.x), way.y.mul_add(far, from.y))
}

/// The part of a line that crosses the tile around the origin, as shares of its way.
fn inside(from: Vec2, way: Vec2) -> Option<(f32, f32)> {
    let mut part = (0.0_f32, 1.0_f32);
    for (start, step) in [(from.x, way.x), (from.y, way.y)] {
        if step.abs() < 1e-4 {
            if start.abs() > 0.5 {
                return None;
            }
            continue;
        }
        let (a, b) = ((-0.5 - start) / step, (0.5 - start) / step);
        part = (part.0.max(a.min(b)), part.1.min(a.max(b)));
    }
    (part.0 < part.1).then_some(part)
}

impl Log {
    /// The color of its bark. Moss covers it, and then it turns to earth.
    fn bark(&self, white: bool) -> u32 {
        let old = 1.0 - self.left;
        let bark = bark(self.plant.species().form);
        let bark = mix(bark, 0x4e_6a_34, (old * 1.6).min(0.6));
        let bark = mix(bark, 0x4a_38_2a, (old - 0.5).max(0.0));
        if white { mix(bark, SNOW, 0.7) } else { bark }
    }

    /// Draws the piece of a tile whose middle is given.
    pub fn draw(
        &self,
        at: Vec2,
        (scale, lay): (f32, Lay),
        white: bool,
        color: &dyn Fn(u32) -> Color,
    ) {
        // From the ground to the screen.
        let seen = |way: Vec2| Vec2::from(lay.flat((way.x, way.y)));
        let foot = vec2(f32::from(self.foot.0), f32::from(self.foot.1));
        let tip = vec2(f32::from(self.tip.0), f32::from(self.tip.1));
        let way = go(tip, foot, -1.0);
        let Some((from, to)) = inside(foot, way) else {
            return;
        };
        // The pieces overlap a little, or a thick trunk would show gaps at the corners of the tiles.
        let more = 0.15 / way.length().max(1.0);
        let (from, to) = ((from - more).max(0.0), (to + more).min(1.0));
        let bark = self.bark(white);
        // Old wood sinks into the ground.
        let full = (self.wide * 0.5).clamp(0.14, 0.95) * self.left.mul_add(0.35, 0.65);
        let along = way.normalize_or_zero();
        let across = vec2(-along.y, along.x);
        // A point of the trunk, from its foot to its tip and from one side to the other.
        let spot = |part: f32, side: f32| {
            let wide = full * part.mul_add(-0.6, 1.0) * 0.5;
            go(
                at,
                seen(go(go(foot, way, part), across, side * wide)),
                scale,
            )
        };
        let strip = |low: f32, high: f32, hex: u32| {
            let (a, b, c, d) = (
                spot(from, low),
                spot(from, high),
                spot(to, high),
                spot(to, low),
            );
            draw_triangle(a, b, c, color(hex));
            draw_triangle(a, c, d, color(hex));
        };
        // The light comes from above, so the lower side is dark.
        let down = if seen(across).y > 0.0 { 1.0 } else { -1.0 };
        strip(-1.0, 1.0, bark);
        strip(0.25 * down, down, mix(bark, 0x1c_1a_1c, 0.35));
        strip(-0.7 * down, -0.35 * down, mix(bark, 0xf0_e8_d0, 0.14));
        let middle = self.foot != (0, 0) && self.tip != (0, 0);
        if self.left > SOFT && middle {
            // The stump of a branch.
            let even = (self.foot.0 ^ self.foot.1) & 1 == 0;
            let side = if even { 1.0 } else { -1.0 };
            let near = spot(f32::midpoint(from, to), 0.0);
            let far = go(along, across, side);
            let far = go(near, seen(far), full.mul_add(0.6, 0.12) * scale);
            let hex = mix(bark, 0x1c_1a_1c, 0.2);
            draw_line(near.x, near.y, far.x, far.y, scale * 0.07, color(hex));
        }
        if self.foot == (0, 0) {
            let along = seen(along).normalize_or_zero();
            self.roots(at, full.mul_add(0.9, 0.1) * scale, along, color);
        }
    }

    /// The roots that the tree has torn out of the ground.
    fn roots(&self, at: Vec2, size: f32, along: Vec2, color: &dyn Fn(u32) -> Color) {
        let across = vec2(-along.y, along.x);
        for side in [-1.0, -0.5, 0.0, 0.5, 1.0_f32] {
            let back = side.abs().mul_add(0.5, -0.8);
            let to = go(go(at, across, side * size), along, back * size);
            draw_line(at.x, at.y, to.x, to.y, size * 0.16, color(0x5a_42_2e));
        }
        draw_circle(at.x, at.y, size * 0.62, color(0x4c_38_28));
        if self.left > SOFT {
            draw_circle(at.x, at.y, size * 0.3, color(0x8a_6a_48));
        }
    }
}

/// A tree that falls in a step.
#[derive(Clone, Copy)]
pub struct Fall {
    pub place: (i16, i16),
    pub plant: Plant,
    pub height: f32,
    pub wide: f32,
    /// Where it falls, east and south.
    pub way: (f32, f32),
}

/// The columns under a straight trunk, from its foot to its tip, without the foot.
fn under(tip: Direction) -> Vec<Direction> {
    let (x, y) = (f32::from(tip.0), f32::from(tip.1));
    let steps = tip.0.abs().max(tip.1.abs()).saturating_mul(8).max(1);
    let mut found: Vec<Direction> = Vec::new();
    for step in 1..=steps {
        let part = f32::from(step) / f32::from(steps);
        let near = |v: f32| column(v.mul_add(part, 0.5).floor()).unwrap_or(0);
        let at = (near(x), near(y));
        if at != (0, 0) && found.last() != Some(&at) {
            found.push(at);
        }
    }
    found
}

impl Fall {
    /// The pieces of its trunk, one for each column. It breaks in front of what it cannot lie on,
    /// and a tree that finds no room for two columns leaves nothing.
    pub fn pieces(&self, free: impl Fn(i16, i16) -> bool) -> Vec<((i16, i16), Log)> {
        let far = length(self.way.0, self.way.1).max(1e-3);
        let (x, y) = self.place;
        let long = (self.height * 0.3).min(LONG);
        let whole = (0..8_u8).map(|less| long - f32::from(less));
        let found = whole.take_while(|long| *long > 1.4).find_map(|long| {
            let end = |v: f32| column((v / far).mul_add(long, 0.5).floor()).unwrap_or(0);
            let tip = (end(self.way.0), end(self.way.1));
            let path = under(tip);
            let lies = |(dx, dy): &Direction| free(x.saturating_add(*dx), y.saturating_add(*dy));
            (path.len() > 1 && path.iter().all(lies)).then_some((tip, path))
        });
        found.map_or_else(Vec::new, |(tip, path)| {
            let all = std::iter::once((0, 0)).chain(path);
            all.map(|at| self.piece(at, tip)).collect()
        })
    }

    const fn piece(&self, (dx, dy): Direction, tip: Direction) -> ((i16, i16), Log) {
        let place = (
            self.place.0.saturating_add(dx),
            self.place.1.saturating_add(dy),
        );
        let log = Log {
            plant: self.plant,
            foot: (dx.saturating_neg(), dy.saturating_neg()),
            tip: (tip.0.saturating_sub(dx), tip.1.saturating_sub(dy)),
            wide: self.wide,
            left: 1.0,
        };
        (place, log)
    }
}
