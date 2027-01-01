//! Draws the plants. Each form has its own drawing, and the season changes its colors.

use crate::{
    ground::{SNOW, mix},
    plants::{Form, Layer, Look, Plant},
};
use macroquad::prelude::{
    Color, Vec2, draw_circle, draw_line, draw_rectangle, draw_triangle, vec2,
};

/// Pixels in a tile below which small plants are only a spot.
const FAR: f32 = 13.0;
/// Columns that a plant of one meter covers on the screen, from its foot to its top. Taller ones
/// are drawn smaller than they are, or a single tree would hide the whole view.
const TALL: f32 = 0.6;
/// The same for a drawing of size 1, for trees, bushes and low plants.
const DRAWN: [f32; 3] = [0.88, 0.5, 0.45];
/// Low plants smaller than this could not be seen.
const LEAST: f32 = 0.55;
const BARK: u32 = 0x6f_52_3a;
const STRAW: u32 = 0xc8_ac_68;
const WITHERED: u32 = 0x94_7c_58;

/// The colors of a plant on a day.
#[derive(Clone, Copy)]
struct Paint {
    leaf: u32,
    light: u32,
    dark: u32,
    bark: u32,
}

/// The color of the leaves on a day, under snow or not.
pub fn leaf_color(look: &Look, white: bool) -> u32 {
    let color = mix(look.leaf, 0xb8_e0_60, look.fresh * 0.35);
    let color = mix(color, look.turned.0, look.turned.1);
    let color = mix(color, mix(STRAW, WITHERED, look.chill), look.faded * 0.85);
    if white { mix(color, SNOW, 0.55) } else { color }
}

/// The color of a plant seen from far above.
pub fn crown_color(look: &Look, white: bool) -> u32 {
    if look.bare {
        return mix(0x7c_68_50, SNOW, if white { 0.5 } else { 0.0 });
    }
    let leaf = leaf_color(look, white);
    look.bloom.map_or(leaf, |bloom| mix(leaf, bloom, 0.55))
}

/// How tall a plant of some height in meters is drawn, in columns.
pub fn stature(height: f32) -> f32 {
    height.max(0.0).sqrt() * TALL
}

/// Draws around the foot of a plant, in shares of a tile.
struct Brush<'a> {
    at: Vec2,
    s: f32,
    size: f32,
    color: &'a dyn Fn(u32) -> Color,
}

/// Height of the foot of a plant below the middle of its tile.
const FOOT: f32 = 0.28;

impl Brush<'_> {
    fn point(&self, u: f32, v: f32) -> Vec2 {
        vec2(
            (u * self.size).mul_add(self.s, self.at.x),
            (v - FOOT)
                .mul_add(self.size, FOOT)
                .mul_add(self.s, self.at.y),
        )
    }

    fn rect(&self, (u, v): (f32, f32), (wide, high): (f32, f32), hex: u32) {
        let from = self.point(u, v);
        let scale = self.size * self.s;
        draw_rectangle(
            from.x,
            from.y,
            wide * scale,
            high * scale,
            (self.color)(hex),
        );
    }

    fn dot(&self, u: f32, v: f32, radius: f32, hex: u32) {
        let middle = self.point(u, v);
        let radius = radius * self.size * self.s;
        draw_circle(middle.x, middle.y, radius, (self.color)(hex));
    }

    fn line(&self, from: (f32, f32), to: (f32, f32), wide: f32, hex: u32) {
        let (from, to) = (self.point(from.0, from.1), self.point(to.0, to.1));
        let wide = wide * self.size * self.s;
        draw_line(from.x, from.y, to.x, to.y, wide, (self.color)(hex));
    }

    fn wedge(&self, left: (f32, f32), right: (f32, f32), top: (f32, f32), hex: u32) {
        draw_triangle(
            self.point(left.0, left.1),
            self.point(right.0, right.1),
            self.point(top.0, top.1),
            (self.color)(hex),
        );
    }

    /// Small spots of color: flowers or fruit.
    fn spots(&self, places: &[(f32, f32)], side: f32, hex: u32) {
        for (u, v) in places {
            self.rect((u - side * 0.5, v - side * 0.5), (side, side), hex);
        }
    }
}

const CROWN: [(f32, f32); 8] = [
    (-0.22, -0.26),
    (0.16, -0.18),
    (0.02, -0.46),
    (-0.06, -0.14),
    (0.26, -0.3),
    (-0.14, -0.42),
    (0.1, -0.32),
    (-0.3, -0.14),
];
const LOW: [(f32, f32); 6] = [
    (-0.18, 0.0),
    (0.08, -0.08),
    (0.18, 0.08),
    (-0.06, 0.1),
    (-0.04, -0.1),
    (-0.24, 0.12),
];

/// Draws a plant on its tile.
pub fn draw(
    (plant, height): (Plant, f32),
    look: &Look,
    (shade, white): (u8, bool),
    at: Vec2,
    s: f32,
    color: &dyn Fn(u32) -> Color,
) {
    if look.hidden {
        return;
    }
    let species = plant.species();
    let luck = f32::from(shade) / 256.0;
    let tree = plant.tree();
    // Low plants do not stand in rows.
    let shift = if tree { 0.12 } else { 0.3 };
    let turn = f32::from(shade.wrapping_mul(37)) / 256.0;
    let at = vec2(
        ((luck - 0.5) * shift).mul_add(s, at.x),
        ((turn - 0.5) * shift).mul_add(s, at.y),
    );
    let [tall, middling, low] = DRAWN;
    let size = match species.layer() {
        Layer::Tree => stature(height) / tall,
        Layer::Bush => stature(height) / middling,
        Layer::Herb => (stature(height) / low).max(LEAST),
    };
    let brush = Brush {
        at,
        s,
        size: size * luck.mul_add(0.16, 0.92),
        color,
    };
    let leaf = leaf_color(look, white);
    let paint = Paint {
        leaf,
        light: mix(leaf, 0xff_ff_d8, 0.17),
        dark: mix(leaf, 0x0c_22_1c, 0.24),
        bark: mix(BARK, SNOW, if white { 0.3 } else { 0.0 }),
    };
    if s < FAR {
        far(&brush, tree, crown_color(look, white));
        return;
    }
    if tree {
        trees(&brush, species.form, look, paint);
    } else if matches!(species.form, Form::Bush | Form::Heath | Form::Pads) {
        bushes(&brush, species.form, look, paint);
    } else if white && !matches!(species.form, Form::Reed | Form::Tuft | Form::Grain) {
        // The snow covers the smallest ones.
    } else {
        herbs(&brush, species.form, look, paint, species.head);
    }
}

fn far(brush: &Brush, tree: bool, hex: u32) {
    if tree {
        brush.rect((-0.05, -0.1), (0.1, 0.38), BARK);
        brush.rect((-0.34, -0.4), (0.68, 0.42), hex);
    } else {
        brush.rect((-0.2, -0.06), (0.4, 0.26), hex);
    }
}

fn trees(brush: &Brush, form: Form, look: &Look, paint: Paint) {
    if look.bare {
        bare(brush, form, paint);
    } else {
        match form {
            Form::Cone | Form::Pine | Form::Column | Form::Candelabra | Form::Cane => {
                narrow(brush, form, paint);
            }
            Form::Palm | Form::Fronds | Form::Joshua | Form::Baobab | Form::Stilts => {
                odd(brush, form, paint);
            }
            _ => leafy(brush, form, paint),
        }
    }
    // The flowers of a cactus stand at its top.
    let places: &[(f32, f32)] = match form {
        Form::Candelabra | Form::Joshua => &[(0.0, -0.56), (-0.24, -0.3), (0.24, -0.38)],
        Form::Palm | Form::Fronds => &[(-0.08, -0.32), (0.07, -0.34), (0.0, -0.27)],
        _ => &CROWN,
    };
    if let Some(hex) = look.bloom {
        brush.spots(places, 0.1, hex);
    }
    if let Some(hex) = look.fruit {
        let few = places.get(..places.len().min(5)).unwrap_or(places);
        brush.spots(few, 0.075, hex);
    }
}

/// The branches of a tree that has lost its leaves.
fn bare(brush: &Brush, form: Form, paint: Paint) {
    let trunk = match form {
        Form::Birch => 0xdc_d8_cc,
        _ => paint.bark,
    };
    let twig = mix(trunk, 0x9a_84_6c, 0.35);
    let (wide, spread) = match form {
        Form::Baobab => (0.28, 0.9),
        Form::Column => (0.1, 0.35),
        Form::Umbrella => (0.1, 1.35),
        Form::Cone => (0.08, 0.7),
        _ => (0.12, 1.0),
    };
    brush.rect((wide * -0.5, -0.12), (wide, 0.4), trunk);
    for (from, to) in [
        ((0.0, 0.0), (-0.24, -0.36)),
        ((0.0, 0.0), (0.26, -0.32)),
        ((0.0, -0.05), (0.04, -0.54)),
        ((-0.12, -0.18), (-0.32, -0.2)),
        ((0.13, -0.16), (0.14, -0.44)),
        ((0.02, -0.28), (-0.12, -0.48)),
    ] {
        let wider = |(u, v): (f32, f32)| (u * spread, v);
        brush.line(wider(from), wider(to), 0.042, twig);
    }
}

/// Trees with broad leaves.
fn leafy(brush: &Brush, form: Form, paint: Paint) {
    let Paint {
        leaf,
        light,
        dark,
        bark,
    } = paint;
    match form {
        Form::Birch | Form::Eucalypt => {
            let trunk = if form == Form::Birch {
                0xe4_e0_d4
            } else {
                0xcb_b4_9c
            };
            brush.rect((-0.045, -0.3), (0.09, 0.58), trunk);
            brush.rect((-0.045, 0.05), (0.05, 0.03), 0x4a_44_3e);
            brush.rect((-0.01, -0.06), (0.05, 0.03), 0x4a_44_3e);
            for (u, v, r, c) in [
                (-0.13, -0.24, 0.15, dark),
                (0.13, -0.28, 0.15, leaf),
                (0.0, -0.44, 0.17, light),
            ] {
                brush.dot(u, v, r, c);
            }
        }
        Form::Umbrella => {
            brush.rect((-0.05, -0.24), (0.1, 0.52), bark);
            brush.line((0.0, -0.1), (-0.26, -0.3), 0.04, bark);
            brush.line((0.0, -0.1), (0.26, -0.3), 0.04, bark);
            brush.rect((-0.48, -0.36), (0.96, 0.13), dark);
            brush.rect((-0.42, -0.42), (0.84, 0.1), leaf);
            brush.rect((-0.28, -0.48), (0.56, 0.08), light);
        }
        Form::Weeping => {
            brush.rect((-0.06, -0.1), (0.12, 0.38), bark);
            brush.dot(0.0, -0.3, 0.26, dark);
            for (u, v, high, c) in [
                (-0.36, -0.24, 0.36, leaf),
                (-0.24, -0.34, 0.5, light),
                (-0.1, -0.36, 0.4, leaf),
                (0.05, -0.36, 0.42, light),
                (0.17, -0.34, 0.5, leaf),
                (0.28, -0.24, 0.36, dark),
            ] {
                brush.rect((u, v), (0.08, high), c);
            }
        }
        Form::Giant => {
            brush.rect((-0.07, -0.4), (0.14, 0.68), 0x9a_8c_78);
            brush.wedge((-0.2, 0.28), (0.2, 0.28), (0.0, -0.05), 0x8a_7c_68);
            for (u, v, r, c) in [
                (-0.28, -0.42, 0.18, dark),
                (0.28, -0.4, 0.18, dark),
                (-0.12, -0.52, 0.19, leaf),
                (0.15, -0.54, 0.19, light),
            ] {
                brush.dot(u, v, r, c);
            }
        }
        _ => {
            brush.rect((-0.065, -0.05), (0.13, 0.33), bark);
            for (u, v, r, c) in [
                (-0.19, -0.2, 0.2, dark),
                (0.19, -0.19, 0.2, dark),
                (0.02, -0.15, 0.19, leaf),
                (-0.05, -0.38, 0.22, light),
                (0.12, -0.34, 0.17, leaf),
            ] {
                brush.dot(u, v, r, c);
            }
        }
    }
}

/// Trees with needles, and other tall and narrow plants.
fn narrow(brush: &Brush, form: Form, paint: Paint) {
    let Paint {
        leaf,
        light,
        dark,
        bark,
    } = paint;
    match form {
        Form::Cone => {
            brush.rect((-0.05, 0.05), (0.1, 0.23), bark);
            for (v, w) in [(0.14, 0.34), (-0.06, 0.27), (-0.26, 0.19)] {
                let top = (0.0, v - 0.36);
                brush.wedge((-w, v), (0.0, v), top, light);
                brush.wedge((0.0, v), (w, v), top, dark);
            }
        }
        Form::Pine => {
            brush.rect((-0.05, -0.3), (0.1, 0.58), 0x9a_62_40);
            for (u, v, wide, c) in [
                (-0.34, -0.14, 0.36, dark),
                (0.0, -0.22, 0.34, leaf),
                (-0.3, -0.34, 0.56, leaf),
                (-0.18, -0.48, 0.38, light),
            ] {
                brush.rect((u, v), (wide, 0.12), c);
            }
        }
        Form::Column => {
            brush.rect((-0.04, 0.1), (0.08, 0.18), bark);
            brush.rect((-0.13, -0.38), (0.13, 0.52), light);
            brush.rect((0.0, -0.38), (0.13, 0.52), dark);
            brush.wedge((-0.13, -0.38), (0.13, -0.38), (0.0, -0.64), leaf);
        }
        Form::Cane => {
            for (u, high, c) in [
                (-0.24, 0.62, dark),
                (-0.12, 0.8, leaf),
                (0.0, 0.7, light),
                (0.12, 0.84, leaf),
                (0.22, 0.6, dark),
            ] {
                brush.rect((u, FOOT - high), (0.05, high), c);
                brush.rect((u - 0.08, FOOT - high), (0.2, 0.06), light);
                brush.rect((u - 0.05, high.mul_add(-0.6, FOOT)), (0.16, 0.05), leaf);
            }
        }
        _ => {
            brush.rect((-0.08, -0.52), (0.16, 0.8), leaf);
            brush.rect((-0.03, -0.52), (0.03, 0.8), light);
            brush.rect((-0.29, -0.28), (0.1, 0.26), leaf);
            brush.rect((-0.29, -0.08), (0.22, 0.09), leaf);
            brush.rect((0.19, -0.36), (0.1, 0.28), dark);
            brush.rect((0.07, -0.15), (0.22, 0.09), dark);
        }
    }
}

/// Trees that look like no other.
fn odd(brush: &Brush, form: Form, paint: Paint) {
    let Paint {
        leaf,
        light,
        dark,
        bark,
    } = paint;
    match form {
        Form::Palm => {
            brush.line((0.0, FOOT), (0.03, -0.36), 0.09, 0x94_74_50);
            for (to, c) in [
                ((-0.44, -0.24), dark),
                ((0.48, -0.24), dark),
                ((-0.36, -0.5), leaf),
                ((0.42, -0.5), leaf),
                ((-0.14, -0.64), light),
                ((0.22, -0.62), light),
            ] {
                brush.line((0.03, -0.38), to, 0.09, c);
            }
        }
        Form::Fronds => {
            brush.rect((-0.05, -0.1), (0.1, 0.38), mix(bark, leaf, 0.4));
            for (to, c) in [
                ((-0.4, -0.12), dark),
                ((0.4, -0.12), dark),
                ((-0.34, -0.42), leaf),
                ((0.34, -0.42), light),
                ((0.0, -0.54), leaf),
            ] {
                brush.line((0.0, -0.14), to, 0.15, c);
            }
        }
        Form::Joshua => {
            brush.rect((-0.06, -0.2), (0.12, 0.48), 0x8a_74_58);
            brush.line((0.0, -0.05), (-0.24, -0.26), 0.08, 0x8a_74_58);
            brush.line((0.0, -0.1), (0.24, -0.32), 0.08, 0x8a_74_58);
            for (u, v, c) in [
                (-0.25, -0.3, dark),
                (0.25, -0.38, leaf),
                (0.0, -0.36, light),
            ] {
                brush.dot(u, v, 0.13, c);
            }
        }
        Form::Baobab => {
            brush.rect((-0.17, -0.2), (0.34, 0.48), 0xa4_8c_78);
            brush.rect((0.05, -0.2), (0.12, 0.48), 0x8c_76_65);
            for (u, v, r, c) in [
                (-0.28, -0.3, 0.12, dark),
                (0.28, -0.3, 0.12, dark),
                (-0.1, -0.38, 0.14, leaf),
                (0.12, -0.38, 0.14, light),
            ] {
                brush.dot(u, v, r, c);
            }
        }
        _ => {
            for (u, high) in [(-0.22, 0.24), (-0.08, 0.32), (0.05, 0.32), (0.18, 0.24)] {
                brush.rect((u, FOOT - high), (0.045, high), 0x7c_5c_48);
            }
            brush.rect((-0.22, -0.08), (0.45, 0.07), 0x7c_5c_48);
            brush.dot(-0.2, -0.22, 0.19, dark);
            brush.dot(0.2, -0.22, 0.19, leaf);
            brush.dot(0.0, -0.34, 0.2, light);
        }
    }
}

fn bushes(brush: &Brush, form: Form, look: &Look, paint: Paint) {
    let Paint {
        leaf, light, dark, ..
    } = paint;
    match form {
        Form::Pads => {
            for (u, v, r, c) in [
                (0.0, 0.1, 0.15, dark),
                (-0.17, -0.08, 0.13, leaf),
                (0.14, -0.1, 0.14, light),
                (-0.02, -0.24, 0.11, leaf),
            ] {
                brush.dot(u, v, r, c);
            }
        }
        _ if look.bare => {
            let twig = mix(paint.bark, 0xa0_84_68, 0.5);
            for to in [(-0.24, -0.1), (-0.1, -0.22), (0.06, -0.24), (0.22, -0.12)] {
                brush.line((0.0, 0.24), to, 0.045, twig);
            }
        }
        Form::Heath => {
            brush.rect((-0.32, 0.06), (0.64, 0.16), dark);
            brush.rect((-0.24, -0.02), (0.26, 0.14), leaf);
            brush.rect((0.03, 0.0), (0.22, 0.12), light);
        }
        _ => {
            brush.dot(-0.15, 0.07, 0.17, dark);
            brush.dot(0.15, 0.07, 0.17, dark);
            brush.dot(0.0, -0.05, 0.19, leaf);
            brush.dot(-0.05, -0.1, 0.11, light);
        }
    }
    for (color, side) in [(look.bloom, 0.095), (look.fruit, 0.08)] {
        if let Some(hex) = color {
            brush.spots(&LOW, side, hex);
        }
    }
}

/// Thin leaves and stalks: where they stand, how far they lean, and their height.
fn stems(brush: &Brush, list: &[(f32, f32, f32)], paint: Paint) {
    for (index, (u, lean, high)) in list.iter().enumerate() {
        let hues = [paint.leaf, paint.light, paint.dark];
        let hex = hues.get(index.rem_euclid(3)).copied();
        let hex = hex.unwrap_or(paint.leaf);
        brush.line((*u, 0.22), (u + lean, 0.22 - high), 0.055, hex);
    }
}

/// Stalks with ears, and stems that creep.
fn crops(brush: &Brush, form: Form, look: &Look, paint: Paint) {
    let Paint {
        leaf, light, dark, ..
    } = paint;
    if form == Form::Grain {
        let list = [
            (-0.18, -0.07, 0.44),
            (-0.07, -0.02, 0.56),
            (0.04, 0.03, 0.5),
            (0.15, 0.09, 0.42),
        ];
        stems(brush, &list, paint);
        // The ears are green until they ripen.
        let ear = look.fruit.unwrap_or(light);
        for (u, lean, high) in list {
            let top = (u + lean, 0.24 - high);
            brush.line(top, (lean.mul_add(0.6, top.0), top.1 - 0.15), 0.085, ear);
        }
        return;
    }
    brush.line((-0.3, 0.16), (-0.04, 0.02), 0.035, dark);
    brush.line((-0.04, 0.02), (0.3, 0.1), 0.035, dark);
    for (u, v, c) in [
        (-0.27, 0.07, dark),
        (-0.15, 0.17, leaf),
        (-0.1, -0.04, light),
        (0.05, 0.13, dark),
        (0.13, -0.03, leaf),
        (0.27, 0.05, light),
    ] {
        brush.dot(u, v, 0.085, c);
    }
    for (color, side) in [(look.bloom, 0.08), (look.fruit, 0.13)] {
        if let Some(hex) = color {
            brush.spots(&[(-0.2, 0.12), (0.02, 0.03), (0.2, 0.13)], side, hex);
        }
    }
}

fn herbs(brush: &Brush, form: Form, look: &Look, paint: Paint, head: Option<u32>) {
    let Paint {
        leaf, light, dark, ..
    } = paint;
    let blades = |list: &[(f32, f32, f32)]| stems(brush, list, paint);
    match form {
        Form::Tuft => {
            let list = [
                (-0.12, -0.14, 0.3),
                (-0.05, -0.04, 0.4),
                (0.02, 0.04, 0.36),
                (0.08, 0.14, 0.32),
                (0.13, 0.22, 0.2),
            ];
            blades(&list);
            if let Some(hex) = look.bloom {
                brush.spots(&[(-0.09, -0.2), (0.06, -0.16), (0.22, -0.1)], 0.08, hex);
            }
        }
        Form::Reed => {
            let list = [
                (-0.24, 0.0, 0.46),
                (-0.1, -0.02, 0.6),
                (0.05, 0.02, 0.5),
                (0.19, 0.03, 0.56),
            ];
            blades(&list);
            if let Some(hex) = head {
                for (u, lean, high) in list {
                    brush.rect((u + lean - 0.04, 0.2 - high), (0.08, 0.15), hex);
                }
            }
        }
        Form::Grain | Form::Vine => crops(brush, form, look, paint),
        Form::Fern | Form::Rosette => {
            let wide = if form == Form::Fern { 0.06 } else { 0.09 };
            for (to, c) in [
                ((-0.3, 0.06), dark),
                ((0.3, 0.06), dark),
                ((-0.22, -0.14), leaf),
                ((0.22, -0.14), light),
                ((0.0, -0.22), leaf),
            ] {
                brush.line((0.0, 0.18), to, wide, c);
            }
            if let Some(hex) = look.bloom {
                brush.line((0.0, 0.1), (0.02, -0.34), 0.04, leaf);
                brush.rect((-0.04, -0.42), (0.12, 0.18), hex);
            }
        }
        Form::Globe => {
            brush.dot(0.0, 0.08, 0.17, dark);
            brush.dot(-0.04, 0.05, 0.12, leaf);
            brush.dot(0.0, -0.08, 0.05, look.bloom.unwrap_or(light));
        }
        Form::Mushroom => {
            for (u, v, size) in [(-0.1, 0.02, 1.0_f32), (0.14, 0.12, 0.7)] {
                brush.rect(
                    (size.mul_add(-0.04, u), v),
                    (0.08 * size, 0.16 * size),
                    0xee_e4_d0,
                );
                brush.rect(
                    (size.mul_add(-0.12, u), size.mul_add(-0.1, v)),
                    (0.24 * size, 0.12 * size),
                    leaf,
                );
                brush.rect((u - 0.04, size.mul_add(-0.08, v)), (0.04, 0.03), light);
            }
        }
        Form::Moss => {
            brush.rect((-0.3, -0.02), (0.36, 0.2), leaf);
            brush.rect((-0.08, 0.06), (0.36, 0.18), dark);
            brush.rect((-0.16, -0.06), (0.26, 0.12), light);
        }
        _ => {
            for (u, lean, high) in [(-0.14, -0.05, 0.22), (0.02, 0.01, 0.32), (0.16, 0.06, 0.24)] {
                brush.line((u, 0.22), (u + lean, 0.22 - high), 0.035, dark);
                brush.rect((u - 0.07, 0.1), (0.14, 0.09), leaf);
                if let Some(hex) = look.bloom {
                    let (left, top) = (u + lean - 0.055, 0.16 - high);
                    brush.rect((left, top), (0.11, 0.11), hex);
                    brush.rect(
                        (left + 0.035, top + 0.035),
                        (0.04, 0.04),
                        mix(hex, 0xf0_c0_30, 0.6),
                    );
                }
                if let Some(hex) = look.fruit {
                    brush.rect((u + lean - 0.04, 0.17 - high), (0.08, 0.08), hex);
                }
            }
        }
    }
}
