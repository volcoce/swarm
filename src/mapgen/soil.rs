//! How easily the ground lets water go, from 0 where it stands to 100 where it sinks at once. It
//! follows from the rock, the slope, the water close by, the climate and the plants.

use super::{
    koppen::Year,
    noise::{Grid, disk},
};
use crate::world::Province;

/// What a place says about its soil.
pub struct Ground {
    pub rock: Province,
    /// How steep it is, from 0 in a plain to 1 in the mountains.
    pub slope: f32,
    /// Water that runs through it, from 0 to 1 for a great river.
    pub river: f32,
    /// Low ground next to the sea or to a lake.
    pub shore: bool,
    pub year: Year,
}

impl Ground {
    pub fn drainage(&self) -> f32 {
        // Lava and limestone are full of cracks. Granite turns to clay.
        let rock = match self.rock {
            Province::Basin => 50.0,
            Province::Belt => 47.0,
            Province::Lava => 63.0,
            Province::Shield => 41.0,
        };
        let flat = 1.0 - self.slope.clamp(0.0, 1.0);
        let wet = self.year.rain() / self.year.thirst().max(1.0);
        let climate = if wet < 1.0 {
            // Nothing holds the ground of a desert. The wind takes its sand down to the plains,
            // and leaves bare rock on the slopes.
            (1.0 - wet) * flat.mul_add(-46.0, 16.0)
        } else {
            // Where more falls than dries, flat ground stays soaked.
            (wet - 1.0).min(2.0) * flat * -8.0
        };
        // Water cannot sink into ground that never thaws.
        let frozen = (self.year.warmth / -7.0).clamp(0.0, 1.0) * -14.0;
        // Roots open the ground, and trees drink. They need water and a warm season.
        let plants = wet.clamp(0.0, 1.0) * (self.year.warmest() / 20.0).clamp(0.0, 1.0) * 9.0;
        let water = flat
            * self
                .river
                .mul_add(-16.0, if self.shore { -12.0 } else { 0.0 });
        let slope = self.slope.clamp(0.0, 1.5) * 24.0;
        (rock + slope + climate + frozen + plants + water).clamp(0.0, 100.0)
    }
}

/// How hollow the ground is around a cell: 1 at the bottom of a hollow, where water gathers, and
/// -1 on a top, which it leaves. `size` is the width of a cell in meters.
pub fn hollow(ground: &Grid<f32>, x: i16, y: i16, size: f32) -> f32 {
    let own = ground.get(x, y).unwrap_or(0.0).max(0.0);
    let (mut sum, mut count) = (0.0_f32, 0.0_f32);
    for (u, v, far) in disk(x, y, 4) {
        if far > 3.0 {
            sum += ground.get(u, v).unwrap_or(own).max(0.0);
            count += 1.0;
        }
    }
    let rise = (sum / count.max(1.0) - own) / (size * 4.0);
    (rise * 22.0).clamp(-1.0, 1.0)
}
