//! Winds and currents in motion: thousands of light grains follow the flow over the map of the
//! planet and leave a trail that fades. Fast places are bright and slow ones are dark.

use crate::mapgen::{Grid, hash};
use macroquad::prelude::{FilterMode, Image, Texture2D};

/// Points along each side of the drawing, twice as fine as the tiles.
const SIDE: u16 = 1024;
const WIDE: f32 = 1024.0;
/// Grains, and the steps after which each one starts again somewhere else.
const GRAINS: i16 = 9_000;
const LIFE: u16 = 130;
/// Steps taken before the first picture.
const HEAD_START: u8 = 110;
/// Steps in a second.
const RATE: f32 = 60.0;
/// Share of the light of a trail that is left after each step.
const FADE: f32 = 0.968;

struct Grain {
    x: f32,
    y: f32,
    age: u16,
    lives: u16,
}

/// The flow to draw, in tiles for each step, east and south.
pub struct Field {
    pub east: Grid<f32>,
    pub south: Grid<f32>,
    /// Speed that gives the brightest trail.
    pub fast: f32,
}

pub struct Flow {
    field: Field,
    grains: Vec<Grain>,
    image: Image,
    pub texture: Texture2D,
    /// What is left of each amount of light after a step.
    faded: Vec<u8>,
    /// Part of a step still to take.
    rest: f32,
}

/// A whole number close to a small positive one.
fn whole(value: f32) -> u32 {
    // Over 2^23, the last bits of a number are its units.
    (value.clamp(0.0, 4_000_000.0) + 8_388_608.0).to_bits() & 0x007f_ffff
}

fn byte(value: f32) -> u8 {
    u8::try_from(whole(value)).unwrap_or(u8::MAX)
}

/// The tile at a point of the drawing.
fn tile(point: f32) -> i16 {
    let tile = whole(point.mul_add(0.5, -0.5));
    i16::try_from(tile).unwrap_or(0).saturating_sub(256)
}

impl Grain {
    /// Puts the grain somewhere else.
    fn scatter(&mut self, index: i16) {
        let lives = i16::try_from(self.lives % 30_000).unwrap_or(0);
        let [a, b, c, d] = hash(index, lives, 77);
        let place = |bytes| f32::from(u16::from_le_bytes(bytes)) / 65_536.0 * WIDE;
        self.x = place([a, b]);
        self.y = place([c, d]);
        self.lives = self.lives.wrapping_add(1);
    }
}

impl Flow {
    pub fn new(field: Field) -> Self {
        let grains = (0..GRAINS).map(|index| {
            let mut grain = Grain {
                x: 0.0,
                y: 0.0,
                age: index.unsigned_abs() % LIFE,
                lives: 0,
            };
            grain.scatter(index);
            grain
        });
        let light = Image {
            bytes: [255, 255, 255, 0].repeat(usize::from(SIDE).saturating_mul(usize::from(SIDE))),
            width: SIDE,
            height: SIDE,
        };
        let texture = Texture2D::from_image(&light);
        texture.set_filter(FilterMode::Linear);
        let mut flow = Self {
            field,
            grains: grains.collect(),
            image: light,
            texture,
            faded: (0..=u8::MAX)
                .map(|light| byte(f32::from(light).mul_add(FADE, -0.6)))
                .collect(),
            rest: 0.0,
        };
        for _ in 0..HEAD_START {
            flow.step();
        }
        flow.texture.update(&flow.image);
        flow
    }

    pub fn tick(&mut self, dt: f32) {
        self.rest = dt.mul_add(RATE, self.rest).min(3.0);
        if self.rest < 1.0 {
            return;
        }
        for _ in 0..whole(self.rest.floor()) {
            self.step();
        }
        self.rest = self.rest.fract();
        self.texture.update(&self.image);
    }

    fn step(&mut self) {
        for point in self.image.bytes.chunks_exact_mut(4) {
            if let [_, _, _, light] = point {
                *light = self.faded.get(usize::from(*light)).copied().unwrap_or(0);
            }
        }
        for (index, grain) in (0_i16..).zip(&mut self.grains) {
            let (x, y) = (tile(grain.x), tile(grain.y));
            let east = self.field.east.get(x, y).unwrap_or(0.0);
            let south = self.field.south.get(x, y).unwrap_or(0.0);
            let speed = east.mul_add(east, south * south).sqrt();
            grain.age = grain.age.saturating_add(1);
            if grain.age > LIFE || speed < self.field.fast * 0.02 {
                grain.age = 0;
                grain.scatter(index);
                continue;
            }
            // The east of the map meets its west.
            grain.x = east.mul_add(2.0, grain.x).rem_euclid(WIDE);
            grain.y = south.mul_add(2.0, grain.y).clamp(0.0, WIDE - 1.0);
            // New grains light up slowly.
            let young = (f32::from(grain.age) / 14.0).min(1.0);
            let light = (speed / self.field.fast).min(1.0).sqrt() * young * 235.0;
            glow(&mut self.image, (grain.x, grain.y), light);
        }
    }
}

/// Shares light among the four points around a place.
fn glow(image: &mut Image, (x, y): (f32, f32), light: f32) {
    let (left, top) = (x.floor(), y.floor());
    let (east, south) = (x - left, y - top);
    for (column, across) in [(left, 1.0 - east), (left + 1.0, east)] {
        for (row, down) in [(top, 1.0 - south), (top + 1.0, south)] {
            let place = row.mul_add(WIDE, column.min(WIDE - 1.0));
            let place = usize::try_from(whole(place)).unwrap_or(0);
            let point = place.saturating_mul(4).saturating_add(3);
            if let Some(old) = image.bytes.get_mut(point) {
                *old = (*old).max(byte(light * (across * down).sqrt()));
            }
        }
    }
}
