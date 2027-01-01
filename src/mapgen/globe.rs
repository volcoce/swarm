//! The relief of the real Earth, for the maps that are closer than the one of the planet.
//!
//! Heights are means of ETOPO 2022 (NOAA, public domain) over two minutes of arc, which is 3.7 km
//! from north to south. Lakes come from Natural Earth (public domain). Each sheet covers 20
//! degrees, and two more cover the whole Earth with points of ten minutes.
//!
//! A sheet is a gray picture. It holds the differences between each point and its neighbors, at
//! three sizes, then the high bytes of the coarsest points, and then one bit for each point of a
//! lake. Heights are first written on a scale with fine steps close to the sea, and wide ones in
//! the mountains.

use super::noise::column;
use macroquad::prelude::Image;
use std::sync::OnceLock;

const PACK: &[u8] = include_bytes!("relief.bin");
/// Sheets along a parallel, in all, and with the two of the whole Earth.
const ACROSS: usize = 18;
const SHEETS: usize = 162;
const ALL: usize = 164;
/// Points along the side of a sheet, for both sizes, and the steps of their differences.
const SIDES: [usize; 2] = [600, 1_080];
const STEPS: [f32; 2] = [14.0, 8.0];
/// Halvings of a sheet.
const SIZES: u32 = 3;
/// Numbers for a step of the scale of heights.
const PART: f32 = 8.0;
/// Growth of the steps of this scale. The first one is 1.5 meters.
const GROWTH: f32 = 1.024_495_2;
const FIRST: f32 = 1.518_297;

struct Sheet {
    side: usize,
    /// Height on its own scale: below zero in the sea.
    points: Vec<f32>,
    lake: Vec<bool>,
}

pub struct Globe {
    sheets: Vec<OnceLock<Option<Sheet>>>,
    /// Meters for each step of the scale.
    scale: Vec<f32>,
}

/// What is known of a place.
pub struct Known {
    /// Meters above the sea, or below it.
    pub height: f32,
    pub sea: bool,
    /// Share of the ground that a lake covers.
    pub lake: f32,
    /// How far the closest points go up and down.
    pub relief: f32,
}

/// The picture of a sheet, or nothing where there is only the sea.
fn picture(number: usize) -> Option<&'static [u8]> {
    let size = |n: usize| -> Option<usize> {
        let bytes = PACK.get(n.checked_mul(4)?..)?.first_chunk::<4>()?;
        usize::try_from(u32::from_le_bytes(*bytes)).ok()
    };
    let mut start = ALL.checked_mul(4)?;
    for n in 0..number {
        start = start.checked_add(size(n)?)?;
    }
    let end = start.checked_add(size(number)?)?;
    PACK.get(start..end).filter(|picture| !picture.is_empty())
}

/// Puts a line back together from its means and its differences.
fn join(line: &[f32]) -> Vec<f32> {
    let (means, rest) = line.split_at(line.len().div_ceil(2));
    let at = |list: &[f32], i: usize| {
        let last = list.len().saturating_sub(1);
        list.get(i.min(last)).copied().unwrap_or(0.0)
    };
    let even: Vec<f32> = (0..means.len())
        .map(|i| {
            let around = at(rest, i.saturating_sub(1)) + at(rest, i);
            around.mul_add(-0.25, at(means, i))
        })
        .collect();
    (0..line.len())
        .map(|i| {
            let half = i.div_euclid(2);
            if i.rem_euclid(2) == 0 {
                at(&even, half)
            } else {
                let around = at(&even, half) + at(&even, half.saturating_add(1));
                around.mul_add(0.5, at(rest, half))
            }
        })
        .collect()
}

/// Turns rows into columns.
fn turned(points: &[f32], side: usize) -> Vec<f32> {
    (0..side)
        .flat_map(|x| points.iter().skip(x).step_by(side.max(1)).copied())
        .collect()
}

impl Sheet {
    fn read(number: usize) -> Option<Self> {
        let picture = Image::from_file_with_format(picture(number)?, None).ok()?;
        let whole = number >= SHEETS;
        let ([small, large], [fine, wide]) = (SIDES, STEPS);
        let (side, step) = if whole { (large, wide) } else { (small, fine) };
        // The picture comes with four equal bytes for each point.
        let bytes: Vec<u8> = picture.bytes.iter().step_by(4).copied().collect();
        let least = side.checked_shr(SIZES)?;
        let area = side.checked_mul(side)?;
        let coarse = least.checked_mul(least)?;
        let high = bytes.get(area..area.checked_add(coarse)?)?;
        let mut points: Vec<f32> = bytes
            .get(..area)?
            .iter()
            .map(|byte| f32::from(i8::from_le_bytes([*byte])) * step)
            .collect();
        for (row, highs) in high.chunks_exact(least).enumerate() {
            let start = row.checked_mul(side)?;
            for (place, top) in (start..).zip(highs) {
                let value = i16::from_le_bytes([*bytes.get(place)?, *top]);
                *points.get_mut(place)? = f32::from(value);
            }
        }
        for size in (0..SIZES).rev() {
            let part = side.checked_shr(size)?;
            // The columns first, and then the rows.
            for _ in 0..2 {
                points = turned(&points, side);
                for line in points.chunks_exact_mut(side).take(part) {
                    let whole = join(line.get(..part)?);
                    line.get_mut(..part)?.copy_from_slice(&whole);
                }
            }
        }
        let rows = coarse.div_ceil(side).checked_mul(side)?;
        let bits = bytes.get(area.checked_add(rows)?..)?;
        let lake = bits
            .iter()
            .flat_map(|byte| (0..8_u8).map(move |bit| byte & (128_u8 >> bit) != 0))
            .collect();
        Some(Self { side, points, lake })
    }
}

impl Globe {
    pub fn new() -> Self {
        let mut scale = vec![0.0_f32];
        for _ in 0..240 {
            let last = scale.last().copied().unwrap_or(0.0);
            scale.push(last.mul_add(GROWTH, FIRST));
        }
        Self {
            sheets: (0..ALL).map(|_| OnceLock::new()).collect(),
            scale,
        }
    }

    /// A point of the grid of ten or of two minutes: its height on the scale, and its lake.
    fn point(&self, x: i16, y: i16, close: bool) -> (f32, bool) {
        let open = (-30.0, false);
        let [small, large] = SIDES;
        let side = if close { small } else { large };
        let wide: i16 = if close { 10_800 } else { 2_160 };
        let high = wide.div_euclid(2).saturating_sub(1);
        let (Ok(x), Ok(y)) = (
            usize::try_from(x.rem_euclid(wide)),
            usize::try_from(y.clamp(0, high)),
        ) else {
            return open;
        };
        let number = if close {
            ACROSS
                .saturating_mul(y.div_euclid(side))
                .saturating_add(x.div_euclid(side))
        } else {
            SHEETS.saturating_add(x.div_euclid(side))
        };
        let Some(Some(sheet)) = self
            .sheets
            .get(number)
            .map(|sheet| sheet.get_or_init(|| Sheet::read(number)).as_ref())
        else {
            return open;
        };
        let place = sheet
            .side
            .saturating_mul(y.rem_euclid(side))
            .saturating_add(x.rem_euclid(side));
        (
            sheet.points.get(place).map_or(open.0, |p| p / PART),
            sheet.lake.get(place).copied().unwrap_or(false),
        )
    }

    /// The height in meters for a place on the scale.
    fn meters(&self, step: f32) -> f32 {
        if step < 0.0 {
            let root = (-step - 1.0).max(0.0) * 0.5;
            return -(root * root);
        }
        // The land starts at the first step.
        let step = (step - 1.0).max(0.0);
        let whole = step.floor();
        let at = |n: f32| {
            let place = column(n).and_then(|n| usize::try_from(n).ok());
            place.and_then(|n| self.scale.get(n)).copied()
        };
        let low = at(whole).unwrap_or(0.0);
        let next = at(whole + 1.0).unwrap_or(low);
        (next - low).mul_add(step - whole, low)
    }

    /// What is known of a place given in tiles of the planet, 512 of them around the Earth and as
    /// many from pole to pole. Maps of the whole Earth do not need all the points.
    pub fn at(&self, x: f32, y: f32, finest: f32) -> Known {
        let close = finest < 0.1;
        let many = if close { 10_800.0 } else { 2_160.0 };
        let split = |v: f32, many: f32| {
            let place = (v + 256.5).mul_add(many / 512.0, -0.5);
            let whole = place.floor();
            (whole_number(whole), place - whole)
        };
        let ((u, right), (v, down)) = (split(x, many), split(y, many * 0.5));
        // A curve through the four closest points of each line.
        let shares = |t: f32| {
            let (near, far) = (t, 1.0 - t);
            // Half way between one that meets the points and one that is smoother.
            let outer =
                |t: f32| t.mul_add(t.mul_add(t.mul_add(-1.0 / 3.0, 0.75), -0.5), 1.0 / 12.0);
            let inner = |t: f32| t.mul_add(t * t.mul_add(1.0, -1.75), 5.0 / 6.0);
            [outer(near), inner(near), inner(far), outer(far)]
        };
        let (across, along) = (shares(right), shares(down));
        let (mut step, mut lake) = (0.0_f32, 0.0_f32);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        for (dy, b) in (-1..=2_i16).zip(along) {
            for (dx, a) in (-1..=2_i16).zip(across) {
                let (own, wet) = self.point(u.saturating_add(dx), v.saturating_add(dy), close);
                step = own.mul_add(a * b, step);
                lake = f32::from(u8::from(wet)).mul_add(a * b, lake);
                low = low.min(own);
                high = high.max(own);
            }
        }
        // The curve may go too far beside a cliff.
        let step = step.clamp(low, high);
        Known {
            height: self.meters(step),
            sea: step < 0.0,
            lake,
            relief: self.meters(high).max(0.0) - self.meters(low).max(0.0),
        }
    }
}

/// A whole number of points.
fn whole_number(value: f32) -> i16 {
    let (mut from, mut to) = (-100_i16, 11_000_i16);
    while from < to {
        let middle = from.saturating_add(to).saturating_add(1).div_euclid(2);
        if f32::from(middle) <= value {
            from = middle;
        } else {
            to = middle.saturating_sub(1);
        }
    }
    from
}
