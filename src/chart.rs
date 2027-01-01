//! Maps of the planet and of a wide country, drawn from the ground itself and not from its tiles:
//! shaded relief, clear coasts and rivers, and one even color for each biome.

use crate::{
    ground::{mix, region_color, water_color},
    layers::{Scale, along},
    mapgen::{Course, Frame, LEVEL, Planet, Spot, TILE, column, soft},
    region::Salt,
};
use macroquad::prelude::Color;

const TROPICS: Scale = [0x5c_c0_c4, 0x3d_a4_ba, 0x2b_86_aa, 0x23_6c_92, 0x1c_54_7c];
/// The sea from the coast to the deep.
const DEPTHS: Scale = [0x45_98_ba, 0x35_84_ab, 0x2a_6f_9a, 0x22_5e_89, 0x1b_4d_76];
const ICE: u32 = 0xcf_e4_ee;
/// The line between the land and the water.
const SHORE: u32 = 0x1c_3c_4c;

/// The color of the sea. The deeper, the darker, and the warmer, the greener.
pub fn sea_color(height: f32, warmth: f32) -> Color {
    let depth = (height / -3_600.0).clamp(0.0, 1.0).sqrt();
    let warm = ((warmth - 14.0) / 10.0).clamp(0.0, 1.0);
    let (cool, warmer) = (along(DEPTHS, depth), along(TROPICS, depth));
    let blend = |from: f32, to: f32| (to - from).mul_add(warm, from);
    Color::new(
        blend(cool.r, warmer.r),
        blend(cool.g, warmer.g),
        blend(cool.b, warmer.b),
        1.0,
    )
}

pub fn lit(color: Color, light: f32) -> Color {
    let lit = |v: f32| (v * light).clamp(0.0, 1.0);
    Color::new(lit(color.r), lit(color.g), lit(color.b), 1.0)
}

/// Width of the maps that find the rivers of the Earth, in lengths of 80 km.
const COUNTRY: f32 = 32.0;
/// Points along the side of a map.
pub const SIDE: u16 = 1_024;

/// A square map. Each point has four bytes.
pub struct Chart {
    side: u16,
    frame: Frame,
    /// Meters from one point to the next.
    size: f32,
    spots: Vec<Spot>,
    colors: Vec<Color>,
}

impl Chart {
    /// The whole planet.
    pub fn planet(planet: &Planet) -> Self {
        let step = 512.0 / f32::from(SIDE);
        let frame = Frame {
            middle: (-0.5, -0.5),
            step: (step, step),
        };
        Self::of(planet, frame, TILE * step, &planet.land.courses)
    }

    /// The ground around a place, some lengths of 80 km wide.
    pub fn around(planet: &Planet, place: (f32, f32), wide: f32) -> Self {
        let near = |v: f32| column(v).unwrap_or(0);
        let tile = (near(place.0), near(place.1));
        let frame = Frame {
            middle: place,
            ..planet.frame(tile, f32::from(SIDE) / wide)
        };
        let size = TILE * wide / f32::from(SIDE);
        // The true valleys of the Earth are followed as far as a country.
        if planet.land.surveyed() && wide <= COUNTRY {
            return Self::of(planet, frame, size, &planet.rivers(tile));
        }
        Self::of(planet, frame, size, &planet.land.courses)
    }

    fn of(planet: &Planet, frame: Frame, size: f32, courses: &[Course]) -> Self {
        let mut chart = Self {
            side: SIDE,
            frame,
            size,
            spots: Vec::new(),
            colors: Vec::new(),
        };
        let finest = frame.step.0.max(frame.step.1) * 0.7;
        chart.spots = chart.each(|(x, y)| {
            let (u, v) = chart.place(x, y);
            planet.land.at(u, v, finest)
        });
        chart.colors = chart.each(|at| chart.color(planet, at));
        for course in courses {
            chart.river(course);
        }
        chart
    }

    /// Something for each point. The rows are shared between the cores.
    fn each<T: Send>(&self, make: impl Fn((u16, u16)) -> T + Sync) -> Vec<T> {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        let rows: Vec<u16> = (0..self.side).collect();
        let part = rows.len().div_ceil(cores).max(1);
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for rows in rows.chunks(part) {
                let make = &make;
                jobs.push(scope.spawn(move || {
                    rows.iter()
                        .flat_map(|y| (0..self.side).map(|x| make((x, *y))))
                        .collect::<Vec<T>>()
                }));
            }
            jobs.into_iter()
                .filter_map(|job| job.join().ok())
                .flatten()
                .collect()
        })
    }

    fn place(&self, x: u16, y: u16) -> (f32, f32) {
        let half = f32::from(self.side) * 0.5;
        self.frame.place(f32::from(x) - half, f32::from(y) - half)
    }

    fn slot(&self, x: u16, y: u16) -> Option<usize> {
        if x >= self.side || y >= self.side {
            return None;
        }
        usize::from(y)
            .checked_mul(usize::from(self.side))?
            .checked_add(usize::from(x))
    }

    fn spot(&self, x: u16, y: u16) -> Option<Spot> {
        self.spots.get(self.slot(x, y)?).copied()
    }

    /// How steep the ground is for each meter, along the light from the north-west and in all.
    fn slope(&self, (x, y): (u16, u16)) -> (f32, f32) {
        let own = self.spot(x, y).unwrap_or_default().height.max(0.0);
        let at = |x: u16, y: u16| self.spot(x, y).map_or(own, |s| s.height.max(0.0));
        let east = at(x.saturating_add(1), y) - at(x.saturating_sub(1), y);
        let south = at(x, y.saturating_add(1)) - at(x, y.saturating_sub(1));
        let wide = self.size * 2.0;
        (
            (east + south) * 0.7 / wide,
            east.mul_add(east, south * south).sqrt() / wide,
        )
    }

    fn color(&self, planet: &Planet, at: (u16, u16)) -> Color {
        let spot = self.spot(at.0, at.1).unwrap_or_default();
        let (u, v) = self.place(at.0, at.1);
        let side = |dx: u16, dy: u16| {
            self.spot(at.0.saturating_add(dx), at.1.saturating_add(dy))
                .is_some_and(|s| (s.sea || s.lake) != (spot.sea || spot.lake))
        };
        let edge = side(1, 0) || side(0, 1);
        let color = if spot.sea {
            let warmth = soft(&planet.warmth, u, v);
            if planet.icy(u, v) {
                return Color::from_hex(ICE);
            }
            sea_color(spot.height, warmth)
        } else if spot.lake {
            Color::from_hex(water_color(planet.salt_near(u, v)))
        } else {
            let (light, steep) = self.slope(at);
            let region = planet.biome_at((u, v), spot.height, steep);
            let province = planet.province_at(u, v);
            // A wide map makes slopes look flatter than they are.
            let much = (self.size / 400.0).clamp(6.0, 60.0);
            let shade = (light * much).clamp(-0.4, 0.3);
            // High ground is paler, so that ranges stand out.
            let high = (spot.height / LEVEL / 9.0).clamp(0.0, 0.35);
            let base = mix(region_color(region, province, 128), 0xe8_e0_d4, high);
            lit(Color::from_hex(base), 1.02 + shade)
        };
        if edge {
            blend(color, Color::from_hex(SHORE), 0.45)
        } else {
            color
        }
    }

    /// Draws a river, wider where it carries more water.
    fn river(&mut self, course: &Course) {
        // Small rivers stay off wide maps.
        let least = self.size * 0.03;
        if course.flow < least {
            return;
        }
        let wide = (course.flow / least)
            .sqrt()
            .sqrt()
            .mul_add(0.42, 0.12)
            .min(1.7);
        let half = f32::from(self.side) * 0.5;
        let cells: Vec<_> = course
            .points
            .iter()
            .map(|(x, y, _)| {
                let (x, y) = self.frame.cell((*x, *y));
                (x + half, y + half)
            })
            .collect();
        for (from, to) in cells.iter().zip(cells.iter().skip(1)) {
            let (dx, dy) = (to.0 - from.0, to.1 - from.1);
            let long = dx.mul_add(dx, dy * dy).max(1.0e-6);
            let span = |a: f32, b: f32| {
                let within = |v: u16| {
                    f32::from(v) >= a.min(b) - wide - 1.0 && f32::from(v) <= a.max(b) + wide + 1.0
                };
                let start = (0..self.side)
                    .step_by(32)
                    .take_while(|v| f32::from(v.saturating_add(32)) < a.min(b) - wide - 1.0);
                let start = start.last().unwrap_or(0);
                (start..self.side)
                    .skip_while(move |v| !within(*v))
                    .take_while(move |v| within(*v))
                    .collect::<Vec<_>>()
            };
            for y in span(from.1, to.1) {
                for x in span(from.0, to.0) {
                    let (u, v) = (f32::from(x) - from.0, f32::from(y) - from.1);
                    let share = (u.mul_add(dx, v * dy) / long).clamp(0.0, 1.0);
                    let (u, v) = (dx.mul_add(-share, u), dy.mul_add(-share, v));
                    let far = u.mul_add(u, v * v).sqrt();
                    let part = (wide + 0.5 - far).clamp(0.0, 1.0);
                    let wet = self.spot(x, y).is_none_or(|s| s.sea || s.lake);
                    let (Some(slot), true) = (self.slot(x, y), part > 0.0 && !wet) else {
                        continue;
                    };
                    if let Some(color) = self.colors.get_mut(slot) {
                        let water = water_color(Salt::Fresh);
                        *color = blend(
                            *color,
                            Color::from_hex(mix(water, 0x1f_5f_86, 0.5)),
                            part * 0.9,
                        );
                    }
                }
            }
        }
    }

    /// Left, top, right and bottom, in tiles of the planet.
    pub fn edges(&self) -> [f32; 4] {
        let half = f32::from(self.side) * 0.5;
        let (left, top) = self.frame.place(-half - 0.5, -half - 0.5);
        let (right, down) = self.frame.place(half - 0.5, half - 0.5);
        [left, top, right, down]
    }

    pub fn bytes(&self) -> Vec<u8> {
        let bytes = |color: &Color| -> [u8; 4] { (*color).into() };
        self.colors.iter().flat_map(bytes).collect()
    }
}

fn blend(from: Color, to: Color, share: f32) -> Color {
    let blend = |from: f32, to: f32| (to - from).mul_add(share, from);
    Color::new(
        blend(from.r, to.r),
        blend(from.g, to.g),
        blend(from.b, to.b),
        1.0,
    )
}
