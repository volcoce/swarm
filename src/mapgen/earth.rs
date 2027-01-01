//! The real Earth, to check that our rules give its winds, its rain and its climates. Only its
//! ground is given: the height of the land, the bed of the sea and the plates. All the rest comes
//! from the same rules as on every other planet.
//!
//! The picture holds one tile in each of its points. Red is the height, green is how rough the
//! ground is, and blue is the number of the plate. Heights are means of ETOPO1 (NOAA, public
//! domain), and plates are those of PB2002 (Bird, 2003).

use super::noise::LOW;
use super::{
    globe::Globe,
    noise::Grid,
    planet::Shape,
    plates::Plates,
    water::{SEA, unsettle},
};
use crate::world::Province;
use macroquad::prelude::{Color, Image};

const GROUND: &[u8] = include_bytes!("earth.png");
/// First number of the red that stands for land. Each one is 50 meters of land, or 150 of sea.
const COAST: f32 = 75.0;
/// Meters in a level. The ground loses about 5.5 degrees in a kilometer, and `LAPSE` in a level.
const LEVEL: f32 = 490.0;
/// The way of each plate, east and south, from its turning around the globe. 1 is 8 centimeters
/// in a year.
const DRIFT: &[(f32, f32)] = &[
    (0.12, 0.00),
    (-0.14, 0.02),
    (-0.71, -0.36),
    (0.26, -0.03),
    (0.28, -0.23),
    (0.42, -0.65),
    (-0.06, -0.14),
    (0.30, -0.19),
    (0.93, -0.10),
    (0.50, -0.51),
    (0.50, 0.03),
    (0.36, 0.21),
    (-0.46, -0.20),
    (0.41, -0.45),
    (0.19, 0.25),
    (0.05, -0.15),
    (0.14, -0.08),
    (0.60, -0.68),
    (0.45, 0.21),
    (-0.71, -0.18),
    (0.03, -0.14),
    (0.10, -0.19),
    (0.09, -0.13),
    (0.29, -0.27),
    (-1.01, -0.23),
    (0.37, -0.22),
    (-0.69, -0.45),
    (0.28, -0.57),
    (0.28, -0.76),
    (-0.07, -0.16),
    (0.20, -0.09),
    (0.08, 0.17),
    (-0.79, -0.34),
    (0.26, -0.07),
    (0.58, 0.52),
    (0.26, -0.59),
    (0.89, -0.22),
    (0.39, 0.02),
    (0.17, -0.18),
    (1.28, 0.25),
    (-0.52, -0.19),
    (0.19, -0.34),
    (0.15, -0.24),
    (-0.12, -0.34),
    (1.08, 0.14),
    (0.17, -0.87),
    (0.58, -0.73),
    (0.32, -0.75),
    (0.13, -0.01),
    (-0.18, -0.45),
    (0.65, -0.37),
    (-0.23, -0.40),
];

/// Nothing if the picture cannot be read.
pub fn shape() -> Option<Shape> {
    let picture = Image::from_file_with_format(GROUND, None).ok()?;
    let point = |x: i16, y: i16| -> Color {
        let place = |v: i16| u32::from(v.saturating_sub(LOW).unsigned_abs());
        picture.get_pixel(place(x), place(y))
    };
    let red = |x, y| point(x, y).r.mul_add(255.0, -COAST);
    let sea = Grid::from_fn(|x, y| red(x, y) < -0.5);
    let height = Grid::from_fn(|x, y| {
        let red = red(x, y);
        if red < -0.5 { SEA } else { red * 50.0 / LEVEL }
    });
    // Rough ground has young ridges.
    let sharp = Grid::from_fn(|x, y| (point(x, y).g * 255.0 / 12.0).min(1.0));
    let get = |grid: &Grid<f32>, x, y| grid.get(x, y).unwrap_or(0.0);
    let plates = Plates {
        lift: Grid::from_fn(|x, y| {
            if sea.get(x, y) == Some(true) {
                (red(x, y) + 1.0).mul_add(0.12, -2.7)
            } else {
                unsettle(get(&height, x, y))
            }
        }),
        // No map of the rocks is given, so they are guessed from the relief.
        province: Grid::from_fn(|x, y| {
            if get(&sharp, x, y) > 0.35 {
                Province::Belt
            } else if get(&height, x, y) > 0.7 {
                Province::Shield
            } else {
                Province::Basin
            }
        }),
        plate: Grid::from_fn(|x, y| {
            let blue = (point(x, y).b * 255.0).round().clamp(1.0, 255.0) - 1.0;
            let [number, ..] = super::noise::column(blue).unwrap_or(0).to_le_bytes();
            number
        }),
        sharp,
        drift: DRIFT.to_vec(),
    };
    Some(Shape {
        bed: plates.lift.clone(),
        plates,
        sea,
        height,
        globe: Some(Globe::new()),
    })
}
