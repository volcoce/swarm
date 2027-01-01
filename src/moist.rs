//! The water that the ground holds where the roots live. Rain and melting snow bring it, the sun and
//! the plants take it, and the rest sinks to the water table. Rock, slope and shade change all that,
//! so that it is followed for some kinds of ground, and not for each column.

use crate::{region::Region, world::Rock};

/// Millimeters of snow water that melt in a day for each degree, half of them by the work of the sun.
const MELT: f32 = 4.0;
/// The share of the rain that stays on the leaves of a wood and dries there.
const CAUGHT: f32 = 0.15;
/// The share of the thirst of the air that is the work of the sun on the ground. The roots do the rest.
const SUN: f32 = 0.6;
/// The share of the sun that goes through a wood down to its ground.
const THROUGH: f32 = 0.35;
/// How much more the deep roots of trees drink than those of grass.
const DRINKS: f32 = 1.35;
/// Dead leaves from which a place is as shaded as a wood.
const WOODED: f32 = 0.45;

/// How fast the ground lets its water go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Drains {
    Slow,
    #[default]
    Fair,
    Fast,
}

impl Drains {
    const ALL: [Self; 3] = [Self::Slow, Self::Fair, Self::Fast];

    /// The ground over a rock. Limestone and lava are full of cracks, while granite and slate turn
    /// to clay and hold the water back.
    pub const fn of(region: Region, rock: Rock) -> Self {
        match (region, rock) {
            (Region::SandDesert | Region::Beach | Region::Badlands, _)
            | (_, Rock::Limestone | Rock::Basalt | Rock::Sand) => Self::Fast,
            (Region::Swamp(..) | Region::Marsh(..) | Region::Mangrove, _)
            | (_, Rock::Granite | Rock::Slate) => Self::Slow,
            _ => Self::Fair,
        }
    }

    /// Millimeters that the ground holds, how full it is when water starts to sink out of it, and the
    /// share of the rest that sinks in a day.
    const fn ground(self) -> (f32, f32, f32) {
        match self {
            Self::Slow => (150.0, 0.8, 0.06),
            Self::Fair => (120.0, 0.65, 0.25),
            Self::Fast => (80.0, 0.45, 0.7),
        }
    }

    /// How much softer than elsewhere the rain makes the ground.
    pub const fn soft(self) -> f32 {
        match self {
            Self::Slow => 1.15,
            Self::Fair => 1.0,
            Self::Fast => 0.55,
        }
    }

    pub const fn words(self) -> &'static str {
        match self {
            Self::Slow => "holds water",
            Self::Fair => "drains well",
            Self::Fast => "drains fast",
        }
    }
}

/// What makes two pieces of ground alike for the water.
#[derive(Clone, Copy, Debug, Default)]
pub struct Lie {
    /// 1 where a slope faces the sun, and -1 where it turns away from it.
    pub facing: i8,
    pub drains: Drains,
    /// From 0 in the open to 1 in a wood.
    pub shade: f32,
}

impl Lie {
    /// The dead leaves of a place tell how long trees have stood over it.
    pub fn new(facing: i8, drains: Drains, leaves: f32) -> Self {
        Self {
            facing,
            drains,
            shade: (leaves / WOODED).clamp(0.0, 1.0),
        }
    }
}

/// A number for each kind of ground: its slope, then how it drains, then in the open and in a wood.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kinds([[[f32; 2]; 3]; 3]);

impl Kinds {
    pub const fn all(value: f32) -> Self {
        Self([[[value; 2]; 3]; 3])
    }

    pub const fn at(&self, lie: Lie) -> f32 {
        let Self([shaded, flat, sunny]) = self;
        let [slow, fair, fast] = match lie.facing {
            0 => flat,
            1.. => sunny,
            _ => shaded,
        };
        let [open, wood] = match lie.drains {
            Drains::Slow => slow,
            Drains::Fair => fair,
            Drains::Fast => fast,
        };
        *open + (*wood - *open) * lie.shade
    }

    /// Changes each number with that of another list.
    pub fn with(&mut self, other: &Self, change: impl Fn(f32, f32) -> f32) {
        let pairs = self.0.iter_mut().flatten().flatten();
        for (own, other) in pairs.zip(other.0.iter().flatten().flatten()) {
            *own = change(*own, *other);
        }
    }
}

/// The water of all kinds of ground at one height.
#[derive(Clone, Copy, Debug)]
pub struct Soils {
    /// How full each one is, from 0 to 1.
    full: Kinds,
    /// Millimeters of water in the snow of the three kinds of slopes.
    snow: [f32; 3],
}

impl Default for Soils {
    fn default() -> Self {
        Self {
            full: Kinds::all(0.6),
            snow: [0.0; 3],
        }
    }
}

impl Soils {
    /// Some days pass, with the millimeters that fall in them and the sun on the three kinds of
    /// slopes, 1 for that on flat ground. Dry air and wind draw more water out of the ground.
    pub fn pass(&mut self, warmth: f32, water: f32, (suns, draws): ([f32; 3], f32), days: f32) {
        let warm = warmth.max(0.0);
        let thirst = warm.mul_add(0.16, 0.1) * draws * days;
        for ((row, snow), sun) in self.full.0.iter_mut().zip(&mut self.snow).zip(suns) {
            let melt = (warm * MELT * sun.mul_add(0.5, 0.5) * days).min(*snow);
            let (rain, fresh) = if warmth < 1.0 {
                (0.0, water)
            } else {
                (water, 0.0)
            };
            *snow += fresh - melt;
            for ([open, wood], drains) in row.iter_mut().zip(Drains::ALL) {
                let (holds, keeps, sinks) = drains.ground();
                let next = |full: f32, comes: f32, takes: f32| {
                    // The drier the ground, the harder it gives its water.
                    let takes = takes * thirst * (full * 1.6).min(1.0);
                    let leaves = (full - keeps).max(0.0) * (sinks * days).min(1.0);
                    ((comes - takes) / holds + full - leaves).clamp(0.0, 1.0)
                };
                // The sun dries the ground, and the roots drink almost as much again.
                *open = next(*open, rain + melt, sun.mul_add(SUN, 1.0 - SUN));
                let drunk = (1.0 - SUN) * DRINKS;
                *wood = next(
                    *wood,
                    rain.mul_add(1.0 - CAUGHT, melt),
                    (sun * THROUGH).mul_add(SUN, drunk),
                );
            }
        }
    }

    /// How full of water each kind of ground is, from 0 to 1.
    pub const fn full(&self) -> &Kinds {
        &self.full
    }
}

/// How moist the ground is where the water table comes close to it, from 0 to 1.
pub fn fed(full: f32, near: f32, table: f32) -> f32 {
    let below = table.mul_add(0.12, 0.8).clamp(0.3, 1.0);
    (below - full).max(0.0).mul_add(near, full)
}

/// The words for how moist the ground is.
pub const fn words(full: f32) -> &'static str {
    match full {
        v if v < 0.15 => "parched",
        v if v < 0.35 => "dry",
        v if v < 0.7 => "fresh",
        v if v < 0.9 => "moist",
        _ => "soaked",
    }
}
