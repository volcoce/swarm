//! The climates of Köppen, from the temperature and the rain of the summer and of the winter.

use std::f32::consts::PI;

/// Dryness of the season that lacks rain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Dry {
    Summer,
    Winter,
    Never,
}

/// How warm the summer is, from hot to very short. The last one also has a very cold winter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Summer {
    Hot,
    Warm,
    Short,
    Frozen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Climate {
    Rainforest,
    Monsoon,
    Savanna,
    /// Deserts and steppes, which are hot or cold.
    Desert(bool),
    Steppe(bool),
    Mild(Dry, Summer),
    Snowy(Dry, Summer),
    Tundra,
    IceCap,
}

/// The year of a place.
#[derive(Clone, Copy, Debug)]
pub struct Year {
    /// Mean temperature, and how much warmer the summer is.
    pub warmth: f32,
    pub season: f32,
    /// Rain of a month in the middle of the summer and of the winter, in millimeters.
    pub summer: f32,
    pub winter: f32,
}

impl Year {
    pub const fn warmest(&self) -> f32 {
        self.warmth + self.season
    }

    pub const fn coldest(&self) -> f32 {
        self.warmth - self.season
    }

    /// Rain of the whole year, in millimeters.
    pub fn rain(&self) -> f32 {
        (self.summer + self.winter) * 6.0
    }

    /// Rain of a year below which more water dries than falls. Rain in summer dries faster.
    pub fn thirst(&self) -> f32 {
        // Half of the year is the summer. This is the share of the rain that falls in it.
        let half = 2.0 / PI;
        let share = (self.summer - self.winter) / (self.summer + self.winter).max(0.1);
        let share = share.mul_add(half * 0.5, 0.5);
        let more = if share >= 0.7 {
            280.0
        } else if share >= 0.3 {
            140.0
        } else {
            0.0
        };
        self.warmth.mul_add(20.0, more).max(20.0)
    }

    /// The same year with some more water in the ground.
    pub fn watered(self, share: f32) -> Self {
        Self {
            summer: self.summer * (1.0 + share),
            winter: self.winter * (1.0 + share),
            ..self
        }
    }

    fn dry(&self) -> Dry {
        if self.summer < 40.0 && self.summer * 3.0 < self.winter {
            Dry::Summer
        } else if self.winter * 10.0 < self.summer {
            Dry::Winter
        } else {
            Dry::Never
        }
    }

    /// The order of the tests is the usual one: polar, dry, tropical, mild, snowy.
    pub fn climate(&self) -> Climate {
        let (warmest, coldest) = (self.warmest(), self.coldest());
        if warmest < 0.0 {
            return Climate::IceCap;
        }
        if warmest < 10.0 {
            return Climate::Tundra;
        }
        let (rain, thirst) = (self.rain(), self.thirst());
        let hot = self.warmth >= 18.0;
        if rain < thirst * 0.5 {
            return Climate::Desert(hot);
        }
        if rain < thirst {
            return Climate::Steppe(hot);
        }
        if coldest >= 18.0 {
            let least = self.summer.min(self.winter);
            return if least >= 60.0 {
                Climate::Rainforest
            } else if least >= rain.mul_add(-0.04, 100.0) {
                Climate::Monsoon
            } else {
                Climate::Savanna
            };
        }
        // Whether at least four months are over 10 degrees: two months away from the warmest one,
        // half of the season is gone.
        let summer = if warmest >= 22.0 {
            Summer::Hot
        } else if self.season.mul_add(0.5, self.warmth) >= 10.0 {
            Summer::Warm
        } else if coldest < -38.0 {
            Summer::Frozen
        } else {
            Summer::Short
        };
        if coldest > 0.0 {
            Climate::Mild(self.dry(), summer)
        } else {
            Climate::Snowy(self.dry(), summer)
        }
    }
}

use Dry::Never;
use Summer::{Frozen, Hot, Short, Warm};

impl Climate {
    pub const ALL: [Self; 30] = [
        Self::Rainforest,
        Self::Monsoon,
        Self::Savanna,
        Self::Desert(true),
        Self::Desert(false),
        Self::Steppe(true),
        Self::Steppe(false),
        Self::Mild(Dry::Summer, Hot),
        Self::Mild(Dry::Summer, Warm),
        Self::Mild(Dry::Summer, Short),
        Self::Mild(Dry::Winter, Hot),
        Self::Mild(Dry::Winter, Warm),
        Self::Mild(Dry::Winter, Short),
        Self::Mild(Never, Hot),
        Self::Mild(Never, Warm),
        Self::Mild(Never, Short),
        Self::Snowy(Dry::Summer, Hot),
        Self::Snowy(Dry::Summer, Warm),
        Self::Snowy(Dry::Summer, Short),
        Self::Snowy(Dry::Summer, Frozen),
        Self::Snowy(Dry::Winter, Hot),
        Self::Snowy(Dry::Winter, Warm),
        Self::Snowy(Dry::Winter, Short),
        Self::Snowy(Dry::Winter, Frozen),
        Self::Snowy(Never, Hot),
        Self::Snowy(Never, Warm),
        Self::Snowy(Never, Short),
        Self::Snowy(Never, Frozen),
        Self::Tundra,
        Self::IceCap,
    ];

    /// Its letters, its name and its usual color on a map.
    pub const fn card(self) -> (&'static str, &'static str, u32) {
        match self {
            Self::Rainforest => ("Af", "Tropical rainforest", 0x00_00_ff),
            Self::Monsoon => ("Am", "Tropical monsoon", 0x00_78_ff),
            Self::Savanna => ("Aw", "Tropical savanna", 0x46_aa_fa),
            Self::Desert(true) => ("BWh", "Hot desert", 0xff_00_00),
            Self::Desert(false) => ("BWk", "Cold desert", 0xff_96_96),
            Self::Steppe(true) => ("BSh", "Hot steppe", 0xf5_a5_00),
            Self::Steppe(false) => ("BSk", "Cold steppe", 0xff_dc_65),
            Self::Mild(Dry::Summer, Hot) => ("Csa", "Hot Mediterranean", 0xff_ff_00),
            Self::Mild(Dry::Summer, Warm) => ("Csb", "Warm Mediterranean", 0xc8_c8_00),
            Self::Mild(Dry::Summer, _) => ("Csc", "Cool Mediterranean", 0x96_96_00),
            Self::Mild(Dry::Winter, Hot) => ("Cwa", "Subtropical monsoon", 0x96_ff_96),
            Self::Mild(Dry::Winter, Warm) => ("Cwb", "Subtropical highland", 0x64_c8_65),
            Self::Mild(Dry::Winter, _) => ("Cwc", "Cool highland", 0x32_96_33),
            Self::Mild(Never, Hot) => ("Cfa", "Humid subtropical", 0xc8_ff_50),
            Self::Mild(Never, Warm) => ("Cfb", "Oceanic", 0x64_ff_50),
            Self::Mild(Never, _) => ("Cfc", "Subpolar oceanic", 0x32_c8_00),
            Self::Snowy(Dry::Summer, Hot) => ("Dsa", "Continental, dry hot summer", 0xff_00_ff),
            Self::Snowy(Dry::Summer, Warm) => ("Dsb", "Continental, dry warm summer", 0xc8_00_c8),
            Self::Snowy(Dry::Summer, Short) => ("Dsc", "Subarctic, dry summer", 0x96_32_96),
            Self::Snowy(Dry::Summer, Frozen) => ("Dsd", "Frozen winter, dry summer", 0x96_64_96),
            Self::Snowy(Dry::Winter, Hot) => ("Dwa", "Continental monsoon, hot", 0xaa_af_ff),
            Self::Snowy(Dry::Winter, Warm) => ("Dwb", "Continental monsoon, warm", 0x5a_78_dc),
            Self::Snowy(Dry::Winter, Short) => ("Dwc", "Subarctic monsoon", 0x4b_50_b4),
            Self::Snowy(Dry::Winter, Frozen) => ("Dwd", "Frozen winter, monsoon", 0x32_00_87),
            Self::Snowy(Never, Hot) => ("Dfa", "Continental, hot summer", 0x00_ff_ff),
            Self::Snowy(Never, Warm) => ("Dfb", "Continental, warm summer", 0x37_c8_ff),
            Self::Snowy(Never, Short) => ("Dfc", "Subarctic", 0x00_7d_7d),
            Self::Snowy(Never, Frozen) => ("Dfd", "Subarctic, frozen winter", 0x00_46_5f),
            Self::Tundra => ("ET", "Tundra", 0xb2_b2_b2),
            Self::IceCap => ("EF", "Ice cap", 0x66_66_66),
        }
    }
}
