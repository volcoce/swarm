//! Where the sun stands, and how much of its light a piece of ground gets in a day. Nothing here
//! knows about the screen: the veil of the night follows the sun, and never the other way around.

use std::f32::consts::{PI, TAU};

/// The day of the year, from 0 to 1, when the sun stands highest in the north: ten days before the
/// end of June.
const SOLSTICE: f32 = 0.47;
/// Sine of the tilt of the planet.
const TILT: f32 = 0.4;
/// How steep the slopes are that count as facing the sun or as turned away from it, in radians.
const SLOPE: f32 = 0.26;

/// Sine of the height of the sun over the equator at noon, toward the north.
fn tilt(date: f32) -> f32 {
    ((date - SOLSTICE) * TAU).cos() * TILT
}

fn across(sine: f32) -> f32 {
    sine.mul_add(-sine, 1.0).max(0.0).sqrt()
}

/// Sine of the height of the sun above the horizon. The place is given by the sine of its latitude,
/// and the hour goes from 0 to 1 over the day.
pub fn height(north: f32, date: f32, hour: f32) -> f32 {
    let tilt = tilt(date);
    let turn = ((hour - 0.5) * TAU).cos();
    north.mul_add(tilt, across(north) * turn * across(tilt))
}

/// Half of the time that the sun is up, as an angle.
fn half(north: f32, tilt: f32) -> f32 {
    let noon = across(north) * across(tilt);
    (-north * tilt / noon.max(1e-4)).clamp(-1.0, 1.0).acos()
}

/// Hours between the rise and the fall of the sun.
pub fn hours(north: f32, date: f32) -> f32 {
    half(north, tilt(date)) * 24.0 / PI
}

/// The sunlight of a whole day on a piece of ground, as a share of that of a sun that always stands
/// overhead. A slope gets it as flat ground does closer to the equator if it faces the sun (1), or
/// closer to the pole if it turns away from it (-1).
pub fn dose(north: f32, date: f32, facing: i8) -> f32 {
    let tilt = tilt(date);
    let side = f32::from(facing) * SLOPE * if north < 0.0 { -1.0 } else { 1.0 };
    let leans = (north.clamp(-1.0, 1.0).asin() - side).clamp(-PI / 2.0, PI / 2.0);
    let (own, flat) = leans.sin_cos();
    // The slope sees the sun when it stands above the horizon, and in front of the slope.
    let long = half(north, tilt).min(half(own, tilt));
    let light = (long * own).mul_add(tilt, flat * across(tilt) * long.sin());
    (light / PI).max(0.0)
}
