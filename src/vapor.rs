//! The water in the air. Each place has a usual humidity for the season, rain adds to it and dry
//! days take from it. What the air can hold depends on its temperature, so that the same air is dry
//! in the afternoon, and leaves dew and fog on the ground before the morning.

/// How humid the air is while it rains.
const SOAKED: f32 = 0.95;
/// Hours that the air takes to get humid in the rain, and to dry again.
const WETS: f32 = 6.0;
const DRIES: f32 = 10.0;
/// Hours that the ground takes to cool down in a clear night, and to warm up.
const COOLS: f32 = 3.0;
/// Degrees of it that dry up in an hour of the morning.
const LIFTS: f32 = 0.25;
/// Degrees that the air over open ground has to fall below the point where it is full, before the
/// drops hang in it and not only on the grass.
const HANGS: f32 = 2.0;
/// How far water close by and trees bring that down.
const WATERS: f32 = 1.2;
const TREES: f32 = 0.6;

/// The water in the air of a place.
#[derive(Clone, Copy, Debug)]
pub struct Vapor {
    /// How full of water the air is at the mean temperature of the day, from 0 to 1.
    humid: f32,
    /// Degrees by which a clear night has cooled the ground below the air.
    chill: f32,
    /// How many degrees too cold the ground is for the water in the air. Above 0, it is covered with
    /// dew, or with white frost.
    pub dew: f32,
}

impl Default for Vapor {
    fn default() -> Self {
        Self {
            humid: 0.7,
            chill: 0.0,
            dew: 0.0,
        }
    }
}

/// How humid the air of a place usually is, from the millimeters of rain of a month, what the air
/// could take up at its temperature, and how close the sea is, from 0 to 1.
pub fn usual(rain: f32, warmth: f32, sea: f32) -> f32 {
    let thirst = warmth.max(0.0).mul_add(1.8, 8.0);
    let wet = rain / thirst;
    (wet / (wet + 0.5))
        .mul_add(0.8, sea.mul_add(0.08, 0.1))
        .clamp(0.24, 0.9)
}

/// The pressure of the water that fills the air at a temperature, in hectopascals (Magnus).
fn fills(warmth: f32) -> f32 {
    (17.62 * warmth / (243.12 + warmth)).exp() * 6.112
}

impl Vapor {
    /// An hour passes, from the mean temperature of the day and the present one. It rains for a share of the time, and the usual air of the season is the mean
    /// of the wet hours and of the dry ones.
    pub fn pass(
        &mut self,
        usual: f32,
        (rains, often): (bool, f32),
        (mean, now): (f32, f32),
        cool: f32,
    ) {
        let often = often.clamp(0.0, 0.8);
        // The air gets humid faster than it dries.
        let (wet, dry) = (often / WETS, (1.0 - often) / DRIES);
        let fair = wet.mul_add(usual - SOAKED, dry * usual) / dry;
        let (to, hours) = if rains {
            (SOAKED, WETS)
        } else {
            (fair.clamp(0.08, 0.9), DRIES)
        };
        self.humid += (to - self.humid) / hours;
        self.chill += (cool - self.chill) / COOLS;
        let falls = self.point(mean) - (now - self.chill);
        // The sun takes a few hours to lift it. Rain washes it away.
        self.dew = if rains {
            0.0
        } else {
            falls.max(self.dew - LIFTS).max(0.0)
        };
    }

    /// The temperature at which the air of a day would be full of water, from its mean one.
    pub fn point(self, mean: f32) -> f32 {
        let part = (self.humid * fills(mean) / 6.112).ln();
        243.12 * part / (17.62 - part)
    }

    /// How full of water the air is at the temperature of an hour, from 0 to 1.
    pub fn full(self, mean: f32, now: f32) -> f32 {
        (self.humid * fills(mean) / fills(now)).min(1.0)
    }
}

/// How thick the fog is, from 0 to 1, where water is close and trees stand over the ground. Wind
/// blows it away.
pub fn fog(drops: f32, wind: f32, water: f32, shade: f32) -> f32 {
    let needs = shade.mul_add(-TREES, water.mul_add(-WATERS, HANGS));
    let calm = (2.4 - wind).clamp(0.0, 1.0);
    ((drops - needs) * 0.6).clamp(0.0, 1.0) * calm
}

/// How much faster than usual the air dries the ground.
pub fn draws(full: f32, wind: f32) -> f32 {
    let dry = ((1.0 - full) / 0.25).sqrt();
    dry.clamp(0.4, 1.6) * wind.mul_add(0.1, 0.85).min(1.3)
}
