//! The calendar of an area, and the weather that passes over it. Temperature, rain and wind follow
//! the summer and the winter that the planet computed for the place. Snow, ice and plants answer to
//! the weather hour after hour, at every height.

use crate::{
    mapgen::{AREA, LAPSE, LEVEL, Planet, Scene, Year, chance, length},
    world::{BOTTOM, Terrain},
};
use std::f32::consts::TAU;

pub const HOURS: u32 = 24;
/// Days in a month and in a year. A real month passes in each of these short ones.
pub const DAYS: u32 = 8;
const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
/// Hours in a year.
const YEAR: u32 = 2_304;
/// Real days that pass in a day of the game.
const STRETCH: f32 = 3.8;
/// Seconds of play in an hour of the game: a day takes 20 minutes.
const HOUR: f32 = 50.0;
/// How many times faster the time runs at each press of a key. The last one shows a year in two
/// minutes.
const SPEEDS: [u16; 4] = [1, 60, 240, 960];
/// The day of the year, from 0 to 1, that is the hottest in the north.
const HOTTEST: f32 = 0.55;
/// Levels in a band of height. Each band has its own snow and its own plants.
const BAND: i16 = 10;
/// Ice thick enough to walk on, in centimeters.
const FIRM: f32 = 8.0;
/// Snow that hides all of the ground, in millimeters of water.
const DEEP: f32 = 25.0;
/// Rain of a month at which half of the days are wet.
const WET: f32 = 140.0;
/// Degrees that the day adds and the night takes, and how far a spell of weather goes.
const DAILY: f32 = 4.0;
const SPELL: f32 = 5.0;

/// What the weather does to the ground at one height.
#[derive(Clone, Copy, Debug, Default)]
pub struct Band {
    /// Millimeters of water held in the snow.
    pub snow: f32,
    /// Centimeters of ice on fresh water.
    pub ice: f32,
    /// Mean temperature of the last days.
    mild: f32,
    /// How green the grass is, from 0 to 1.
    pub green: f32,
    /// Leaves on the trees that lose them, from 0 to 1.
    pub leaf: f32,
    /// How yellow and red these leaves are.
    pub gold: f32,
    /// The greenest that the grass has been.
    peak: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    None,
    Rain,
    Snow,
}

/// The place that the weather passes over.
#[derive(Clone, Copy)]
pub struct Site {
    /// The year at level 0.
    pub year: Year,
    /// Wind of July and of January, east and south.
    pub winds: [(f32, f32); 2],
    pub south: bool,
    /// Sine of the latitude, from the equator to the north.
    pub north: f32,
    pub seed: u16,
}

impl Site {
    /// The place of an area, seen from the ground where the player starts.
    pub fn of(planet: &Planet, scene: &Scene, start: (i16, i16), level: i16) -> Self {
        let (x, y) = scene.place.tile;
        let year = scene.year(planet, start.0, start.1);
        let (u, v) = (f32::from(x), f32::from(y));
        Self {
            year: Year {
                warmth: (f32::from(level) * AREA / LEVEL).mul_add(LAPSE, year.warmth),
                ..year
            },
            winds: [0_usize, 1].map(|half| {
                let wind = planet.air.winds.get(half);
                wind.map_or((0.0, 0.0), |w| (w.east.at(u, v), w.south.at(u, v)))
            }),
            south: y > 0,
            north: (v * -TAU / 1024.0).sin(),
            seed: scene.seed(planet),
        }
    }
}

impl Default for Site {
    fn default() -> Self {
        Self {
            year: Year {
                warmth: 18.0,
                season: 0.0,
                summer: 90.0,
                winter: 90.0,
            },
            winds: [(0.0, 0.0); 2],
            south: false,
            north: 0.0,
            seed: 0,
        }
    }
}

pub struct Sky {
    site: Site,
    /// Hours since the first day of the first year.
    hours: u32,
    /// Part of the hour that has passed.
    part: f32,
    speed: usize,
    bands: Vec<Band>,
    /// Centimeters of ice on the sea.
    pack: f32,
}

impl Sky {
    /// The sky of a place on the first morning of spring, after a whole year of weather.
    pub fn over(site: Site) -> Self {
        let spring = if site.south { 8 } else { 2 };
        let start = YEAR
            .saturating_add(DAYS.saturating_mul(HOURS).saturating_mul(spring))
            .saturating_add(9);
        let mut sky = Self {
            site,
            hours: start.saturating_sub(YEAR),
            part: 0.0,
            speed: 0,
            bands: vec![Band::default(); 33],
            pack: 0.0,
        };
        while sky.hours < start {
            sky.pass();
        }
        // The first year was only for the snow and the ice.
        sky.hours = sky.hours.saturating_sub(YEAR);
        sky
    }

    pub fn hurry(&mut self) {
        self.speed = self
            .speed
            .saturating_add(1)
            .checked_rem(SPEEDS.len())
            .unwrap_or(0);
    }

    pub fn speed(&self) -> u16 {
        SPEEDS.get(self.speed).copied().unwrap_or(1)
    }

    /// Lets the time pass for some seconds of play.
    pub fn tick(&mut self, seconds: f32) {
        self.part += seconds * f32::from(self.speed()) / HOUR;
        loop {
            let left = self.part - 1.0;
            if left < 0.0 {
                break;
            }
            self.part = left;
            self.pass();
        }
    }

    /// Days since the first one.
    pub const fn day(&self) -> u32 {
        self.hours.div_euclid(HOURS)
    }

    /// The part of the year that has passed, from 0 to 1.
    pub fn date(&self) -> f32 {
        real(self.hours.rem_euclid(YEAR)) / real(YEAR)
    }

    /// 1 at the height of the summer, and -1 in the middle of the winter.
    fn summer(&self) -> f32 {
        let wave = ((self.date() - HOTTEST) * TAU).cos();
        if self.site.south { -wave } else { wave }
    }

    /// A number from 0 to 1 that stays the same for some hours.
    fn luck(&self, hours: u32, purpose: u8) -> f32 {
        let turn = self.hours.div_euclid(hours.max(1));
        let whole = |n: u32| i16::try_from(n.rem_euclid(30_000)).unwrap_or(0);
        chance(
            whole(turn),
            whole(turn.div_euclid(30_000)),
            purpose,
            self.site.seed,
        )
    }

    /// Mean temperature of the day at a height, without the hour.
    fn mean(&self, level: i16) -> f32 {
        let Site { year, .. } = self.site;
        // Spells of a few days, that go over from one to the next.
        let long = HOURS.saturating_mul(2);
        let next = self.hours.saturating_add(long);
        let share = real(self.hours.rem_euclid(long)) / real(long);
        let spell = |hours: u32| {
            Self {
                hours,
                bands: Vec::new(),
                ..*self
            }
            .luck(long, 70)
        };
        let (now, then) = (spell(self.hours), spell(next));
        let spell = (then - now).mul_add(share, now).mul_add(2.0, -1.0) * SPELL;
        let lapse = f32::from(level) * AREA / LEVEL * LAPSE;
        self.summer().mul_add(year.season, year.warmth) + spell - lapse
    }

    /// Light of the sun, from 0 at night to 1. Days are long in summer, and even more near the
    /// poles.
    pub fn light(&self) -> f32 {
        // The sun stands highest in the north ten days before the end of June.
        let tilt = ((self.date() - 0.47) * TAU).cos() * 0.4;
        let hour =
            ((real(self.hours.rem_euclid(HOURS)) + self.part - 12.0) / real(HOURS) * TAU).cos();
        let flat = self
            .site
            .north
            .mul_add(-self.site.north, 1.0)
            .max(0.0)
            .sqrt();
        let height = self
            .site
            .north
            .mul_add(tilt, flat * hour * tilt.mul_add(-tilt, 1.0).max(0.0).sqrt());
        ((height + 0.15) * 4.0).clamp(0.0, 1.0)
    }

    /// Temperature at a height, in degrees.
    pub fn warmth(&self, level: i16) -> f32 {
        // The afternoon is the warmest.
        let hour = (real(self.hours.rem_euclid(HOURS)) - 15.0) / real(HOURS);
        (hour * TAU).cos().mul_add(DAILY, self.mean(level))
    }

    /// Millimeters of rain in the present month.
    fn month(&self) -> f32 {
        let Site { year, .. } = self.site;
        let share = self.summer().mul_add(0.5, 0.5);
        (year.summer - year.winter)
            .mul_add(share, year.winter)
            .max(0.0)
    }

    /// Millimeters of water that fall in the present hour.
    pub fn shower(&self) -> f32 {
        let month = self.month();
        let often = month / (month + WET);
        // The weather holds for a quarter of a day.
        if often <= 0.0 || self.luck(6, 71) >= often {
            return 0.0;
        }
        month / (real(DAYS) * real(HOURS) * often)
    }

    /// What falls from the sky at a height.
    pub fn fall(&self, level: i16) -> Fall {
        if self.shower() <= 0.0 {
            Fall::None
        } else if self.warmth(level) < 1.0 {
            Fall::Snow
        } else {
            Fall::Rain
        }
    }

    /// The wind of the day, east and south, between that of the summer and that of the winter.
    pub fn wind(&self) -> (f32, f32) {
        let [july, january] = self.site.winds;
        let share = ((self.date() - HOTTEST) * TAU).cos().mul_add(0.5, 0.5);
        let blend = |a: f32, b: f32| (a - b).mul_add(share, b);
        // Each day has its own gusts.
        let gust = |purpose| self.luck(12, purpose).mul_add(1.2, -0.6);
        (
            blend(july.0, january.0) + gust(72),
            blend(july.1, january.1) + gust(73),
        )
    }

    /// One hour passes.
    fn pass(&mut self) {
        self.hours = self.hours.saturating_add(1);
        let water = self.shower();
        let cooling = {
            let ahead = ((self.date() + 0.02 - HOTTEST) * TAU).cos();
            let ahead = if self.site.south { -ahead } else { ahead };
            ahead < self.summer()
        };
        let days = STRETCH / real(HOURS);
        // Water that the plants would drink in a month at this temperature.
        let month = self.month();
        let mut bands = std::mem::take(&mut self.bands);
        for (index, band) in bands.iter_mut().enumerate() {
            let level = i16::try_from(index).unwrap_or(0).saturating_mul(BAND);
            let warmth = self.warmth(level);
            band.pass(warmth, water, month, cooling, days);
        }
        self.bands = bands;
        // Salt water freezes later, and the deep gives its heat back for a long time.
        self.pack = freeze(self.pack, self.mean(0) + 6.0, days);
    }

    /// The state of the ground at a level.
    pub fn band(&self, level: i16) -> Band {
        let index = level.max(0).div_euclid(BAND);
        let index = usize::try_from(index).unwrap_or(0);
        self.bands.get(index).copied().unwrap_or_default()
    }

    /// Whether water at a level carries somebody who walks on it.
    pub fn frozen(&self, level: i16, salty: bool) -> bool {
        let ice = if salty {
            self.pack
        } else {
            self.band(level).ice
        };
        level > BOTTOM && ice >= FIRM
    }

    pub fn season(&self) -> &'static str {
        let Site { year, .. } = self.site;
        // In the tropics of Köppen no month is cold, and only the rain changes.
        if year.season < 5.0 || year.warmth - year.season >= 18.0 {
            let (low, high) = (year.summer.min(year.winter), year.summer.max(year.winter));
            return if high < low * 1.5 {
                "No seasons"
            } else if self.month() > (low + high) * 0.5 {
                "Rainy season"
            } else {
                "Dry season"
            };
        }
        let quarter = (self.date() + if self.site.south { 0.5 } else { 0.0 }).fract();
        // From the first of March, June, September and December.
        match quarter {
            q if !(2.0 / 12.0..11.0 / 12.0).contains(&q) => "Winter",
            q if q < 5.0 / 12.0 => "Spring",
            q if q < 8.0 / 12.0 => "Summer",
            _ => "Autumn",
        }
    }

    /// The date and the hour, as they are read on the screen.
    pub fn calendar(&self) -> String {
        let day = self.hours.div_euclid(HOURS);
        let month = day.div_euclid(DAYS).rem_euclid(12);
        let name = usize::try_from(month).ok().and_then(|m| MONTHS.get(m));
        format!(
            "Year {}, {} {}, {:02}:00",
            self.hours.div_euclid(YEAR).saturating_add(1),
            name.copied().unwrap_or(""),
            day.rem_euclid(DAYS).saturating_add(1),
            self.hours.rem_euclid(HOURS)
        )
    }
}

impl Band {
    fn pass(&mut self, warmth: f32, water: f32, month: f32, cooling: bool, days: f32) {
        // Snow melts by 4 millimeters for each degree and day.
        if warmth < 1.0 {
            self.snow += water;
        }
        self.snow = (warmth.max(0.0) * 4.0).mul_add(-days, self.snow).max(0.0);
        self.ice = freeze(self.ice, warmth, days);
        let follow =
            |from: f32, to: f32, time: f32| (to - from).mul_add((days / time).min(1.0), from);
        self.mild = follow(self.mild, warmth, 9.0);
        // Grass needs warmth and rain.
        let warm = ((self.mild - 3.0) / 6.0).clamp(0.0, 1.0);
        let thirst = self.mild.max(0.0).mul_add(1.8, 8.0);
        let damp = (month / thirst).clamp(0.0, 1.0);
        self.green = follow(self.green, warm * damp, 14.0);
        self.peak = self.peak.max(self.green);
        // Trees drink from deeper than grass, and only shed in a real drought.
        let leaf = ((self.mild - 5.0) / 5.0).clamp(0.0, 1.0) * (damp * 5.0).min(1.0);
        self.leaf = follow(self.leaf, leaf, 7.0);
        let gold = if cooling {
            ((13.0 - self.mild) / 5.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let dry = (damp.mul_add(-4.0, 1.0)).max(0.0);
        self.gold = follow(self.gold, gold.max(dry), 7.0);
    }

    /// How far the grass is from its best color, from 0 to 1.
    pub fn faded(&self) -> f32 {
        1.0 - (self.green / self.peak.max(0.05)).min(1.0)
    }

    /// Whether snow hides a tile. It covers the ground in patches first.
    pub fn white(&self, luck: f32) -> bool {
        self.snow > luck.mul_add(DEEP, 1.0)
    }
}

/// Ice grows more and more slowly as it gets thicker, and melts from above.
fn freeze(ice: f32, warmth: f32, days: f32) -> f32 {
    if warmth < 0.0 {
        6.0f32
            .mul_add(-warmth * days / ice.max(1.0), ice)
            .min(200.0)
    } else {
        (warmth * 0.6).mul_add(-days, ice).max(0.0)
    }
}

fn real(n: u32) -> f32 {
    u16::try_from(n).map_or(f32::MAX, f32::from)
}

/// The name of the wind, from where it blows, and how strong it is.
pub fn wind_name((east, south): (f32, f32)) -> &'static str {
    let force = length(east, south);
    if force < 0.35 {
        return "Calm";
    }
    let names = [
        "Wind W", "Wind NW", "Wind N", "Wind NE", "Wind E", "Wind SE", "Wind S", "Wind SW",
    ];
    let turn = (south.atan2(east) / TAU).rem_euclid(1.0) * 8.0;
    let near = |i: f32| (turn - i).abs() <= 0.5;
    (0..8_u8)
        .find(|i| near(f32::from(*i)))
        .and_then(|i| names.get(usize::from(i)).copied())
        .unwrap_or("Wind W")
}

/// Trees that lose their leaves in the cold or in a dry season.
pub const fn sheds(kind: Terrain) -> bool {
    matches!(
        kind,
        Terrain::Oak | Terrain::Acacia | Terrain::Shrub | Terrain::Berries
    )
}
