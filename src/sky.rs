//! The calendar of an area, and the weather that passes over it. Temperature, rain and wind follow
//! the summer and the winter that the planet computed for the place. Snow, ice and plants answer to
//! the weather hour after hour, at every height.

use crate::{
    basin::Basin,
    frost::Nights,
    mapgen::{
        AREA, Climate, Dry, LAPSE, LEVEL, Planet, Year, chance, column, cooled, gale, length,
    },
    moist::{Kinds, Lie, Soils},
    sun,
    tide::{Ledger, Tally, Tide},
    vapor::{self, Vapor},
    world::{Province, Turn},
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
pub const HOUR: f32 = 50.0;
/// How many times faster the time runs at each press of a key. The last one shows a year in two
/// minutes.
const SPEEDS: [u16; 4] = [1, 60, 240, 960];
/// Seasons in which the plants start to grow again.
const FRESH: [&str; 6] = [
    "Spring",
    "Thaw",
    "Polar summer",
    "Rainy season",
    "Hot dry season",
    "Hot season",
];
/// The day of the year, from 0 to 1, that is the hottest in the north.
const HOTTEST: f32 = 0.55;
/// Levels in a band of height. Each band has its own snow and its own plants.
const BAND: i16 = 10;
/// As many as the highest summit of a planet needs.
const BANDS: usize = 480;
/// Ice thick enough to walk on, in centimeters.
const FIRM: f32 = 8.0;
/// The stage of a river at which its ice breaks, a little below the first floods.
const BREAKS: f32 = 0.7;
/// Snow that hides all of the ground, in millimeters of water.
const DEEP: f32 = 25.0;
/// Rain of a month at which half of the days are wet.
const WET: f32 = 140.0;
/// Millimeters of water that the top of the ground holds against its own weight, and the most that it
/// takes before the rest runs off.
const HOLD: f32 = 30.0;
const FULL: f32 = 50.0;
/// Years over which the usual water of the ground is measured.
const LONG: f32 = 10.0;
/// The share of the melting that the sun does, and not the warm air.
const MELTS: f32 = 0.5;
/// Days over which the temperature that the plants feel is measured.
const MEAN: f32 = 9.0;
/// How many degrees colder than the air the plants get in a clear and calm night, and the wind that
/// keeps the two alike.
const CLEAR: f32 = 3.0;
const BREEZE: f32 = 1.6;
/// Sine of the height of the sun at which the last light goes.
const DARK: f32 = -0.15;
/// Degrees that the day adds and the night takes, and how far a spell of weather goes.
const DAILY: f32 = 4.0;
const SPELL: f32 = 5.0;

/// Violent weather.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Storm {
    /// Wind and rain where cold air meets warm air.
    Gale,
    /// The same with snow.
    Blizzard,
    /// Clouds that piled up over warm ground since the morning.
    Thunder,
    /// A whirl born over a hot sea.
    Cyclone,
    /// Wind over bare and dry ground.
    Sand,
}

impl Storm {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Gale => "Storm",
            Self::Blizzard => "Blizzard",
            Self::Thunder => "Thunderstorm",
            Self::Cyclone => "Cyclone",
            Self::Sand => "Sandstorm",
        }
    }

    /// How many times more rain falls than in a usual hour of the month.
    const fn pour(self) -> f32 {
        match self {
            Self::Gale | Self::Thunder => 3.0,
            Self::Blizzard => 2.0,
            Self::Cyclone => 8.0,
            Self::Sand => 0.0,
        }
    }

    /// Strength of its wind.
    const fn blow(self) -> f32 {
        match self {
            Self::Thunder => 1.2,
            Self::Gale | Self::Blizzard => 2.2,
            Self::Sand => 2.6,
            Self::Cyclone => 4.5,
        }
    }

    /// Whether it brings lightning.
    pub const fn flashes(self) -> bool {
        matches!(self, Self::Thunder | Self::Cyclone)
    }
}

/// A kind of storm that may come at this time of the year.
struct Brew {
    storm: Storm,
    /// Chance that one comes in each span of some hours, and the share of each span that counts.
    chance: f32,
    span: u32,
    part: f32,
    purpose: u8,
}

/// Cubic meters of water in a second from which a river is a great one.
const GREAT: f32 = 300.0;

/// Whether a river has the floods of a great one.
pub const fn great_one(flow: f32) -> bool {
    flow >= GREAT
}

/// Hours between two looks at the wind for the memory of the plants, and at the water of the ground.
const LOOK: u32 = 4;
/// Bands that share the water of their ground, and how many of these groups there are.
const TIER: i16 = 4;
const TIERS: usize = 120;
/// How much of its water the country around a great river lets sink to the water table.
const COUNTRY: f32 = 0.5;
/// Hours of the afternoon in which thunder is heard.
const THUNDER: std::ops::Range<u32> = 14..20;

/// What the weather does to the ground at one height.
#[derive(Clone, Copy, Debug, Default)]
pub struct Band {
    /// Millimeters of water held in the snow.
    pub snow: f32,
    /// Centimeters of ice on fresh water.
    pub ice: f32,
    /// Millimeters of water in the top of the ground.
    damp: f32,
    /// The same two on the slopes that turn away from the sun, and on those that face it.
    sides: [(f32, f32); 2],
    /// Mean temperature of the last days.
    pub mild: f32,
    /// How green the grass is, from 0 to 1.
    pub green: f32,
    /// Leaves on the trees that lose them in the cold, from 0 to 1.
    pub leaf: f32,
    /// Leaves on the trees that lose them in a dry season.
    pub sap: f32,
    /// How new the leaves of the spring are.
    pub fresh: f32,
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
    /// The year at the height of the sea.
    pub year: Year,
    /// Wind of July and of January, east and south.
    pub winds: [(f32, f32); 2],
    pub south: bool,
    /// Sine of the latitude, from the equator to the north.
    pub north: f32,
    /// How stormy July and January are, from 0 to about 1.
    pub gales: [f32; 2],
    /// Temperature of the sea in its warm season, if it is close enough to send its storms.
    pub sea: Option<f32>,
    /// How much of the water of the ground its rock lets sink to the water table, from 0 to 1.
    pub rock: f32,
    /// How close the sea is, from 0 to 1.
    pub coast: f32,
    /// The year over all the ground that the great river of the place comes from.
    pub upstream: Year,
    pub seed: u16,
}

/// How much of the water of the ground the rock of a province lets sink to the water table.
pub const fn cracks(province: Province) -> f32 {
    match province {
        Province::Shield => 0.2,
        Province::Belt => 0.4,
        Province::Basin => 0.7,
        Province::Lava => 0.8,
    }
}

impl Site {
    /// A place on a planet.
    pub fn of(planet: &Planet, (u, v): (f32, f32)) -> Self {
        let year = planet.year_at(u, v, 0.0);
        let at = (column(u).unwrap_or(0), column(v).unwrap_or(0));
        let height = planet.surface.get(at.0, at.1).unwrap_or(0.0);
        Self {
            year,
            gales: [1.0, -1.0].map(|sun| gale(v / 256.0, sun)),
            sea: planet.hot_sea(at),
            upstream: planet
                .upstream(at)
                .unwrap_or_else(|| planet.year_at(u, v, height)),
            winds: [0_usize, 1].map(|half| {
                let wind = planet.air.winds.get(half);
                wind.map_or((0.0, 0.0), |w| (w.east.at(u, v), w.south.at(u, v)))
            }),
            coast: planet.coast(at),
            rock: cracks(planet.province_at(u, v)),
            south: column(v).is_some_and(|y| y > 0),
            north: (v * -TAU / 1024.0).sin(),
            seed: planet.seed,
        }
    }
}

impl Default for Site {
    fn default() -> Self {
        let year = Year {
            warmth: 18.0,
            season: 0.0,
            summer: 90.0,
            winter: 90.0,
        };
        Self {
            year,
            upstream: year,
            rock: 0.5,
            coast: 0.0,
            gales: [0.0; 2],
            sea: None,
            winds: [(0.0, 0.0); 2],
            south: false,
            north: 0.0,
            seed: 0,
        }
    }
}

pub struct Sky {
    site: Site,
    /// Levels from the sea to level 0 of the world.
    pub base: i16,
    /// Hours since the first day of the first year.
    hours: u32,
    /// The same when the game started.
    first: u32,
    /// Part of the hour that has passed.
    part: f32,
    speed: usize,
    bands: Vec<Band>,
    /// The water of all kinds of ground, at the heights of the planet and at that of the place.
    soils: Vec<Soils>,
    home: Soils,
    /// The water in the air.
    vapor: Vapor,
    /// Millimeters that have fallen since somebody last looked at them.
    fallen: f32,
    /// Centimeters of ice on the sea.
    pack: f32,
    /// What feeds the streams of the place, and its great river.
    basins: [Basin; 2],
    /// Centimeters of ice on these rivers, which a flood breaks and takes away.
    sheets: [f32; 2],
    /// What the floods of these rivers leave on their banks.
    tides: [Tide; 2],
    /// What the plants will remember of this year, and the mean water in the ground of the years so
    /// far.
    tally: Tally,
    mean: (f32, f32),
    /// The same for each kind of ground, and the usual water below the table.
    usual: (Kinds, f32),
    /// The nights of the last twelve months, and the mean temperature of the last days.
    nights: Nights,
    mild: f32,
    /// Each year of the game that is over.
    past: Vec<Ledger>,
}

impl Sky {
    /// The sky of a place on the first morning of its spring.
    pub fn over(site: Site, base: i16) -> Self {
        Self {
            base,
            ..Self::since(site, Self::spring(site))
        }
    }

    /// The first day of the spring of a place, counted from the first of January. Where there is no
    /// spring, the year starts again with the rains, or with the warm season.
    fn spring(site: Site) -> u32 {
        let mut sky = Self::idle(site);
        let mut starts = |day: u32| {
            sky.hours = DAYS
                .saturating_mul(12)
                .saturating_add(day)
                .saturating_mul(HOURS)
                .saturating_add(9);
            FRESH.contains(&sky.season())
        };
        // From the first of March, or of September in the south.
        let march = DAYS.saturating_mul(if site.south { 8 } else { 2 });
        let days = DAYS.saturating_mul(12);
        (0..days)
            .map(|turn| march.saturating_add(turn).rem_euclid(days))
            .find(|day| starts(*day) && !starts(day.saturating_add(days).saturating_sub(1)))
            .unwrap_or(march)
    }

    /// The sky of a place on the morning of a day of the year, after a whole year of weather.
    pub fn since(site: Site, day: u32) -> Self {
        let start = YEAR
            .saturating_add(HOURS.saturating_mul(day))
            .saturating_add(9);
        let first = start.saturating_sub(YEAR);
        let mut sky = Self {
            hours: first,
            first,
            bands: vec![Band::default(); BANDS],
            soils: vec![Soils::default(); TIERS],
            ..Self::idle(site)
        };
        sky.fill(start);
        sky.past.clear();
        while sky.hours < start {
            sky.pass();
        }
        // The first year was only for the snow and the ice.
        sky.hours = sky.hours.saturating_sub(YEAR);
        sky.past.clear();
        sky
    }

    /// Runs the rivers through a year, and goes back to its start. They start out empty.
    fn fill(&mut self, end: u32) {
        while self.hours < end {
            self.hours = self.hours.saturating_add(1);
            self.run(self.shower());
        }
        self.hours = end.saturating_sub(YEAR);
    }

    /// The floods and the droughts that are usual in a place, some levels above the sea.
    pub fn usual(site: Site, base: i16) -> Ledger {
        let mut sky = Self {
            base,
            bands: Vec::new(),
            ..Self::idle(site)
        };
        let start = YEAR
            .saturating_add(HOURS.saturating_mul(Self::spring(site)))
            .saturating_add(9);
        for _ in 0..2 {
            sky.hours = start.saturating_sub(YEAR);
            sky.first = sky.hours;
            sky.fill(start);
        }
        // A frost at the wrong time is bad luck, and not a part of the climate.
        sky.past.pop().unwrap_or_default().without_frost()
    }

    /// A sky without any past.
    fn idle(site: Site) -> Self {
        Self {
            site,
            base: 0,
            hours: 0,
            first: 0,
            part: 0.0,
            speed: 0,
            bands: Vec::new(),
            soils: Vec::new(),
            home: Soils::default(),
            vapor: Vapor::default(),
            fallen: 0.0,
            pack: 0.0,
            basins: [Basin::default(); 2],
            sheets: [0.0; 2],
            tides: [Tide::default(); 2],
            tally: Tally::default(),
            mean: (0.0, 0.0),
            usual: (Kinds::all(0.0), 0.0),
            nights: Nights::default(),
            mild: 0.0,
            past: Vec::new(),
        }
    }

    /// Follows the player to another climate. The snow and the leaves stay, and then change with
    /// the new weather.
    pub const fn travel(&mut self, site: Site) {
        self.site = site;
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

    /// Seconds of play until the next hour.
    pub fn rest(&self) -> f32 {
        (1.0 - self.part) * HOUR / f32::from(self.speed())
    }

    /// Hours since the first day, with the part of the present one.
    pub fn now(&self) -> f64 {
        f64::from(self.hours) + f64::from(self.part)
    }

    /// How parched open ground is by now, from 0 to 1.
    pub const fn parched(&self) -> f32 {
        self.tally.parched()
    }

    /// Hours since the first day.
    pub const fn hour(&self) -> u32 {
        self.hours
    }

    /// Days since the first one.
    pub const fn day(&self) -> u32 {
        self.hours.div_euclid(HOURS)
    }

    /// Years since the start of the game.
    pub fn years(&self) -> f32 {
        let hours = self.hours.saturating_sub(self.first);
        // Apart, or the hours of a long game would no longer be exact.
        real(hours.div_euclid(YEAR)) + real(hours.rem_euclid(YEAR)) / real(YEAR)
    }

    /// The part of the year that has passed, from 0 to 1.
    pub fn date(&self) -> f32 {
        real(self.hours.rem_euclid(YEAR)) / real(YEAR)
    }

    /// The same, counted so that the summer comes at the same date in both halves of the planet.
    pub fn season_date(&self) -> f32 {
        self.date() + if self.site.south { 0.5 } else { 0.0 }
    }

    /// 1 at the height of the summer, and -1 in the middle of the winter.
    fn summer(&self) -> f32 {
        let wave = ((self.date() - HOTTEST) * TAU).cos();
        if self.site.south { -wave } else { wave }
    }

    /// 1 in the middle of July, and 0 in the middle of January.
    fn july(&self) -> f32 {
        ((self.date() - HOTTEST) * TAU).cos().mul_add(0.5, 0.5)
    }

    /// A number from 0 to 1 that stays the same for some hours.
    fn luck(&self, hours: u32, purpose: u8) -> f32 {
        self.chance_at(self.hours, hours, purpose)
    }

    /// The same at another time.
    fn chance_at(&self, now: u32, hours: u32, purpose: u8) -> f32 {
        let turn = now.div_euclid(hours.max(1));
        let whole = |n: u32| i16::try_from(n.rem_euclid(30_000)).unwrap_or(0);
        chance(
            whole(turn),
            whole(turn.div_euclid(30_000)),
            purpose,
            self.site.seed,
        )
    }

    /// Mean temperature of the day at a level above the sea, without the hour.
    fn mean(&self, level: i16) -> f32 {
        let Site { year, .. } = self.site;
        // Spells of a few days, that go over from one to the next.
        let long = HOURS.saturating_mul(2);
        let next = self.hours.saturating_add(long);
        let share = real(self.hours.rem_euclid(long)) / real(long);
        let spell = |hours: u32| self.chance_at(hours, long, 70);
        let (now, then) = (spell(self.hours), spell(next));
        let spell = (then - now).mul_add(share, now).mul_add(2.0, -1.0) * SPELL;
        self.summer().mul_add(year.season, year.warmth) + spell - cooler(level)
    }

    /// Whether the night is dark, without clouds and with little wind, so that the ground loses its
    /// warmth to the sky.
    fn clear(&self) -> bool {
        let (east, south) = self.wind();
        // Whole hours only, or the frosts would change with the speed of time.
        self.sun(0.0) <= DARK && self.shower() <= 0.0 && length(east, south) < BREEZE
    }

    /// Sine of the height of the sun in a part of the present hour.
    fn sun(&self, part: f32) -> f32 {
        let hour = (real(self.hours.rem_euclid(HOURS)) + part) / real(HOURS);
        sun::height(self.site.north, self.date(), hour)
    }

    /// Light of the sun, from 0 at night to 1. Days are long in summer, and even more near the
    /// poles.
    pub fn light(&self) -> f32 {
        let height = self.sun(self.part);
        ((height - DARK) * 4.0).clamp(0.0, 1.0)
    }

    /// Hours between the rise and the fall of the sun.
    pub fn daylight(&self) -> f32 {
        sun::hours(self.site.north, self.date())
    }

    /// How much more sun the slopes get today than flat ground: those that turn away from it, and
    /// those that face it.
    fn slopes(&self) -> [f32; 2] {
        let dose = |facing| sun::dose(self.site.north, self.date(), facing);
        let flat = dose(0).max(0.02);
        [-1, 1].map(|facing| (dose(facing) / flat).min(2.5))
    }

    /// One hour of the air.
    fn breathe(&mut self, water: f32) {
        let month = self.month();
        let usual = vapor::usual(month, self.normal(), self.site.coast);
        let cool = if self.clear() { CLEAR } else { 0.0 };
        let often = month / (month + WET);
        let air = (self.mean(self.base), self.air(self.base));
        self.vapor.pass(usual, (water > 0.0, often), air, cool);
    }

    /// How full of water the air is at a level, from 0 to 1.
    pub fn humidity(&self, level: i16) -> f32 {
        let level = level.saturating_add(self.base);
        self.vapor.full(self.mean(level), self.air(level))
    }

    /// The temperature at which the air of a level is full.
    pub fn dew_point(&self, level: i16) -> f32 {
        self.vapor.point(self.mean(level.saturating_add(self.base)))
    }

    /// How many degrees too cold the ground is for the water in the air. Above 0, it is covered with
    /// dew, or with white frost.
    pub fn dew(&self) -> f32 {
        if self.shower() > 0.0 {
            0.0
        } else {
            self.vapor.dew
        }
    }

    /// How thick the fog is, from 0 to 1, where water is close and trees stand over the ground.
    pub fn fog(&self, water: f32, shade: f32) -> f32 {
        let (east, south) = self.wind();
        vapor::fog(self.dew(), length(east, south), water, shade)
    }

    /// How much faster than usual the air dries the ground, at a level above the sea.
    fn draws(&self, level: i16) -> f32 {
        let (east, south) = self.wind();
        let full = self.vapor.full(self.mean(level), self.air(level));
        vapor::draws(full, length(east, south))
    }

    /// Temperature at a height, in degrees.
    pub fn warmth(&self, level: i16) -> f32 {
        self.air(level.saturating_add(self.base))
    }

    /// The same, at a level above the sea.
    fn air(&self, level: i16) -> f32 {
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

    /// The storms of the season. A place only knows a few of them.
    fn brews(&self) -> [Brew; 4] {
        let Site { year, .. } = self.site;
        let july = self.july();
        let [north, south] = self.site.gales;
        let winter = self.summer().mul_add(-0.3, 0.7);
        let month = self.month();
        let often = month / (month + WET);
        let heat = ((self.normal() - 12.0) / 16.0).clamp(0.0, 1.0);
        // The sea is at its warmest two months after the land.
        let late = ((self.date() - HOTTEST - 0.1) * TAU).cos();
        let late = if self.site.south { -late } else { late }.max(0.0);
        let hot = self
            .site
            .sea
            .map_or(0.0, |sea| (sea - 25.0).clamp(0.0, 2.0) * 0.5);
        let bare = if month < 15.0 && year.rain() < year.thirst() * 0.5 {
            0.05
        } else {
            0.0
        };
        let brew = |storm, chance, span, part, purpose| Brew {
            storm,
            chance,
            span,
            part,
            purpose,
        };
        let gales = (north - south).mul_add(july, south) * winter * 0.16;
        [
            brew(Storm::Cyclone, hot * late * 0.06, 36, 1.0, 76),
            brew(Storm::Thunder, heat * often * 0.8, 24, 0.25, 75),
            brew(Storm::Gale, gales, 12, 1.0, 74),
            brew(Storm::Sand, bare, 12, 1.0, 77),
        ]
    }

    /// The storm that passes over the place, if any.
    fn tempest(&self) -> Option<Storm> {
        let hour = self.hours.rem_euclid(HOURS);
        self.brews()
            .into_iter()
            .filter(|brew| brew.chance > 0.0)
            .filter(|brew| brew.storm != Storm::Thunder || THUNDER.contains(&hour))
            .find(|brew| self.luck(brew.span, brew.purpose) < brew.chance)
            .map(|brew| brew.storm)
    }

    /// The same at a height, where the rain of a storm may be snow.
    pub fn storm(&self, level: i16) -> Option<Storm> {
        let storm = self.tempest()?;
        Some(if storm == Storm::Gale && self.warmth(level) < 1.0 {
            Storm::Blizzard
        } else {
            storm
        })
    }

    /// Millimeters of water that fall in the present hour.
    pub fn shower(&self) -> f32 {
        let month = self.month();
        let hours = real(DAYS) * real(HOURS);
        if let Some(storm) = self.tempest() {
            return month / hours * storm.pour();
        }
        let often = month / (month + WET);
        // The weather holds for a quarter of a day.
        if often <= 0.0 || self.luck(6, 71) >= often {
            return 0.0;
        }
        // The storms have taken their part of the time and of the rain.
        let (time, rain) = self.brews().iter().fold((1.0_f32, 1.0_f32), |sum, brew| {
            let share = brew.chance * brew.part;
            (sum.0 - share, share.mul_add(-brew.storm.pour(), sum.1))
        });
        month * rain.max(0.1) / (hours * often * time.max(0.1))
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
        let share = self.july();
        let blend = |a: f32, b: f32| (a - b).mul_add(share, b);
        // Each day has its own gusts.
        let gust = |purpose| self.luck(12, purpose).mul_add(1.2, -0.6);
        let (east, south) = (
            blend(july.0, january.0) + gust(72),
            blend(july.1, january.1) + gust(73),
        );
        let more = self.tempest().map_or(0.0, Storm::blow);
        let stretch = more / length(east, south).max(0.1) + 1.0;
        (east * stretch, south * stretch)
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
        let top = self.site.year.warmest();
        let (slopes, draws) = (self.slopes(), self.draws(self.base));
        let mut bands = std::mem::take(&mut self.bands);
        for (index, band) in bands.iter_mut().enumerate() {
            let level = i16::try_from(index).unwrap_or(0).saturating_mul(BAND);
            let warmth = self.air(level);
            let summer = f32::from(level).mul_add(-LAPSE * AREA / LEVEL, top);
            band.pass(
                warmth,
                (water, month),
                (cooling, summer),
                (slopes, draws),
                days,
            );
        }
        self.bands = bands;
        self.water(slopes, days);
        // Salt water freezes later, and the deep gives its heat back for a long time.
        self.pack = freeze(self.pack, self.mean(0) + 6.0, days);
        self.run(water);
    }

    /// Lets the rain of the last hours go into the ground at all heights.
    fn water(&mut self, [shaded, sunny]: [f32; 2], days: f32) {
        // The shower of this hour is not in the sum yet, and waits for the next time.
        if self.hours.rem_euclid(LOOK) != 0 {
            return;
        }
        let (fallen, days) = (self.fallen, days * real(LOOK));
        let draws = self.draws(self.base);
        let mut soils = std::mem::take(&mut self.soils);
        for (index, soil) in soils.iter_mut().enumerate() {
            let tier = i16::try_from(index).unwrap_or(0).saturating_mul(TIER);
            let level = tier.saturating_add(TIER / 2).saturating_mul(BAND);
            soil.pass(self.air(level), fallen, ([shaded, 1.0, sunny], draws), days);
        }
        self.soils = soils;
    }

    /// One hour of the rivers.
    fn run(&mut self, water: f32) {
        let days = STRETCH / real(HOURS);
        self.breathe(water);
        let draws = self.draws(self.base);
        // The streams answer to the weather of the place, and a great river to that of a whole
        // country, where rain falls somewhere every day.
        let own = self.mean(self.base.saturating_add(BAND));
        let Year {
            warmth,
            season,
            summer,
            winter,
        } = self.site.upstream;
        let wave = self.summer();
        let far = (summer - winter)
            .mul_add(wave.mul_add(0.5, 0.5), winter)
            .max(0.0);
        let air = self.air(self.base);
        let [near, great] = &mut self.basins;
        // A month of rain falls in the days of a short month.
        near.pass(own, water, days, self.site.rock);
        let mild = wave.mul_add(season, warmth);
        great.pass(mild, far * days / 30.4, days, COUNTRY);
        let stages = [near.stage(), great.stage()];
        for (tide, stage) in self.tides.iter_mut().zip(stages) {
            tide.pass(stage, own, days);
        }
        for (ice, stage) in self.sheets.iter_mut().zip(stages) {
            *ice = if stage >= BREAKS {
                0.0
            } else {
                freeze(*ice, air, days)
            };
        }
        self.tally.water(own, near.store());
        // No storm is over sooner.
        if self.hours.rem_euclid(LOOK) == 0 {
            let (full, deep) = (near.full(), near.deep());
            let air = self.humidity(0);
            self.tally
                .air(self.wind(), own, (full, draws, air), days * real(LOOK));
            let dose = |facing| sun::dose(self.site.north, self.date(), facing);
            self.tally.sun(own, [-1, 0, 1].map(dose));
            let days = days * real(LOOK);
            let [shaded, sunny] = self.slopes();
            let fallen = std::mem::take(&mut self.fallen);
            let suns = [shaded, 1.0, sunny];
            self.home.pass(own, fallen, (suns, draws), days);
            self.tally.soils((own, draws), self.home.full(), deep, days);
        }
        self.fallen += water;
        let sea = self.air(0);
        self.mild = (sea - self.mild).mul_add((days / MEAN).min(1.0), self.mild);
        let fresh = self.hours.rem_euclid(HOURS) == 0;
        let plants = sea - if self.clear() { CLEAR } else { 0.0 };
        self.nights
            .pass(self.season_date(), fresh, plants, self.mild);
        let since = self.hours.saturating_sub(self.first);
        if since > 0 && since.rem_euclid(YEAR) == 0 {
            self.close();
        }
    }

    /// Writes down the year that has passed.
    fn close(&mut self) {
        let own = self.tally.store();
        let (mean, years) = self.mean;
        let years = (years + 1.0).min(LONG);
        let mean = (own - mean).mul_add(1.0 / years, mean);
        self.mean = (mean, years);
        let water = if mean > 0.0 { own / mean } else { 1.0 };
        let (mut roots, deep) = self.tally.roots();
        let (usual, level) = &mut self.usual;
        usual.with(&roots, |mean, own| (own - mean).mul_add(1.0 / years, mean));
        *level = (deep - *level).mul_add(1.0 / years, *level);
        if years <= 1.0 {
            // The water below was still filling up.
            *level = self.basins.first().map_or(0.0, Basin::level);
        }
        let share = |own: f32, usual: f32| if usual > 0.0 { own / usual } else { 1.0 };
        roots.with(usual, share);
        let (dry, table) = (self.tally.dries(), share(deep, *level));
        let sun = self.tally.light();
        let air = self.tally.close();
        let year = Ledger::of(&mut self.tides, water).with(air);
        let year = year.watered(roots, dry, table);
        self.past.push(year.under_sun(sun, self.nights.clone()));
    }

    /// What the plants remember of a year of the game, once it is over.
    pub fn ledger(&self, year: i16) -> Option<&Ledger> {
        self.past.get(usize::try_from(year).ok()?)
    }

    /// How much water of its last flood a bank still holds, from 0 to 1.
    pub fn silt(&self, turn: Turn) -> f32 {
        let [near, great] = &self.tides;
        if turn.great() { great } else { near }.wet(turn.stage)
    }

    /// How deep the water of a flood has gone into a cave that opens on a bank, from 0 to 1.
    pub fn seep(&self, turn: Turn) -> f32 {
        let [near, great] = &self.tides;
        if turn.great() { great } else { near }.seep(turn.stage)
    }

    /// The share of the flowers that frosts have killed in the last twelve months, for plants that
    /// flower at some dates on a level.
    pub fn nipped(&self, (from, long): (f32, f32), level: i16) -> f32 {
        let colder = cooler(level.saturating_add(self.base));
        self.nights.nipped(from, long, colder)
    }

    /// How high the water of a river stands: 0 as usual, and each step twice or half as much water.
    /// Great rivers have their own floods.
    pub fn stage(&self, flow: f32) -> f32 {
        let [near, great] = &self.basins;
        if great_one(flow) { great } else { near }.stage()
    }

    /// How high the water that changes a column stands: that of its river, or the water table for a
    /// spring.
    pub fn height(&self, turn: Turn) -> f32 {
        if turn.spring {
            self.table()
        } else {
            self.stage(turn.flow)
        }
    }

    /// How high the water table of the place stands: 0 as usual, and each step twice or half as much
    /// water.
    pub fn table(&self) -> f32 {
        let [near, _] = &self.basins;
        near.table()
    }

    /// How full of water a kind of ground is at a level, from 0 to 1.
    pub fn moist(&self, lie: Lie, level: i16) -> f32 {
        let level = level.saturating_add(self.base).max(0);
        let index = level.div_euclid(BAND.saturating_mul(TIER));
        let soil = usize::try_from(index).ok().and_then(|i| self.soils.get(i));
        soil.map_or(0.5, |soil| soil.full().at(lie))
    }

    /// The state of the ground at a level.
    pub fn band(&self, level: i16) -> Band {
        let level = level.saturating_add(self.base);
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
        ice >= FIRM
    }

    /// Whether the ice of a river is whole. Water that rises lifts it, breaks it and carries it away,
    /// and then the river has to freeze again.
    pub fn icebound(&self, turn: Turn) -> bool {
        // Water from below is as warm as the year, and keeps its spring open.
        if turn.spring {
            return false;
        }
        let [near, great] = self.sheets;
        let ice = if turn.great() { great } else { near };
        ice >= FIRM
    }

    /// The mean temperature of the date, without the weather of the day.
    fn normal(&self) -> f32 {
        self.summer()
            .mul_add(self.site.year.season, self.site.year.warmth)
    }

    /// The name of the season. Each climate has its own.
    pub fn season(&self) -> &'static str {
        let Site { year, .. } = self.site;
        let normal = self.normal();
        let quarter = (self.date() + if self.site.south { 0.5 } else { 0.0 }).fract();
        let rising = (HOTTEST - 0.5..HOTTEST).contains(&quarter);
        let (low, high) = (year.summer.min(year.winter), year.summer.max(year.winter));
        match year.climate() {
            Climate::IceCap => {
                if self.summer() > 0.0 {
                    "Polar summer"
                } else {
                    "Polar winter"
                }
            }
            Climate::Tundra | Climate::Snowy(..) => self.cold_season(normal, rising),
            // In the tropics of Köppen no month is cold, and only the rain changes.
            _ if year.season < 5.0 || year.coldest() >= 18.0 => {
                if high < low * 1.5 {
                    "No seasons"
                } else if self.month() > (low + high) * 0.5 {
                    "Rainy season"
                } else {
                    "Dry season"
                }
            }
            // The ground heats up until the rains of the monsoon come.
            Climate::Mild(Dry::Winter, _) if year.warmth >= 16.0 => {
                if self.month() > (low + high) * 0.5 {
                    "Monsoon"
                } else if rising && normal > year.season.mul_add(-0.3, year.warmth) {
                    "Hot dry season"
                } else {
                    "Cool dry season"
                }
            }
            Climate::Mild(Dry::Summer, _) => match quarter {
                q if !(2.0 / 12.0..11.0 / 12.0).contains(&q) => "Wet winter",
                q if q < 5.0 / 12.0 => "Spring",
                q if q < 9.0 / 12.0 => "Dry summer",
                _ => "First rains",
            },
            Climate::Desert(true) => {
                if normal >= year.warmth {
                    "Hot season"
                } else {
                    "Cool season"
                }
            }
            _ if year.coldest() < 0.0 => self.cold_season(normal, rising),
            // From the first of March, June, September and December.
            _ => match quarter {
                q if !(2.0 / 12.0..11.0 / 12.0).contains(&q) => "Winter",
                q if q < 5.0 / 12.0 => "Spring",
                q if q < 8.0 / 12.0 => "Summer",
                _ => "Autumn",
            },
        }
    }

    /// Where the winter freezes, the seasons follow the temperature, and not the calendar.
    fn cold_season(&self, normal: f32, rising: bool) -> &'static str {
        let long = self.site.year.warmest() < 10.0;
        let warm = if long { 4.0 } else { 11.0 };
        match (normal, rising) {
            (t, _) if t < 0.0 && long => "Long winter",
            (t, _) if t < 0.0 => "Winter",
            (t, _) if t >= warm && long => "Short summer",
            (t, _) if t >= warm => "Summer",
            (_, true) if long => "Thaw",
            (_, true) => "Spring",
            _ => "Autumn",
        }
    }

    /// The climate of the place at a height.
    pub fn climate(&self, level: i16) -> Climate {
        let high = f32::from(level.saturating_add(self.base)) * AREA / LEVEL;
        Year {
            warmth: cooled(self.site.year.warmth, high.max(0.0)),
            ..self.site.year
        }
        .climate()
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
    /// One hour at a temperature. The height of the summer sets when the plants wake and rest.
    fn pass(
        &mut self,
        warmth: f32,
        (water, month): (f32, f32),
        (cooling, summer): (bool, f32),
        (slopes, draws): ([f32; 2], f32),
        days: f32,
    ) {
        let ground = |(snow, damp): (f32, f32), sun: f32| {
            // Snow melts by 4 millimeters for each degree and day. About half of that is the work of
            // the sun, which is not the same on all slopes.
            let snow = if warmth < 1.0 { snow + water } else { snow };
            let melt = warmth.max(0.0) * 4.0 * sun.mul_add(MELTS, 1.0 - MELTS) * days;
            let melt = melt.min(snow);
            // What the ground cannot hold sinks within a day or so. The sun and the roots take the
            // rest.
            let rain = if warmth < 1.0 { 0.0 } else { water };
            let damp = damp + rain + melt;
            // Deeper down the ground is still frozen when the snow melts, and nothing sinks through.
            let way = (self.mild / 6.0).clamp(0.15, 1.0);
            let sinks = (damp - HOLD).max(0.0) * (days * 0.7 * way).min(1.0);
            // Most of it sinks, so that humid air keeps the mud for a little longer only.
            let thirst = warmth.max(0.0).mul_add(0.16, 0.1)
                * (damp / HOLD).min(1.0)
                * draws.max(0.95)
                * days;
            (snow - melt, (damp - sinks - thirst).clamp(0.0, FULL))
        };
        let [shaded, sunny] = self.sides;
        let [less, more] = slopes;
        let sides = [ground(shaded, less), ground(sunny, more)];
        (self.snow, self.damp) = ground((self.snow, self.damp), 1.0);
        self.sides = sides;
        self.ice = freeze(self.ice, warmth, days);
        let follow =
            |from: f32, to: f32, time: f32| (to - from).mul_add((days / time).min(1.0), from);
        self.mild = follow(self.mild, warmth, MEAN);
        // Grass needs warmth and rain.
        let warm = ((self.mild + 1.0) / 8.0).clamp(0.0, 1.0);
        let thirst = self.mild.max(0.0).mul_add(1.8, 8.0);
        let damp = (month / thirst).clamp(0.0, 1.0);
        self.green = follow(self.green, warm * damp, 14.0);
        self.peak = self.peak.max(self.green);
        // Plants of the far north do with less warmth.
        let wake = ((summer - 5.0) * 0.45).clamp(0.0, 5.0);
        self.leaf = follow(self.leaf, ((self.mild - wake) / 5.0).clamp(0.0, 1.0), 7.0);
        // Trees drink from deeper than grass, and only shed in a real drought.
        self.sap = follow(self.sap, (damp * 2.5).min(1.0), 12.0);
        let fresh = if cooling || self.leaf < 0.15 {
            0.0
        } else {
            ((17.0 - self.mild) / 7.0).clamp(0.0, 1.0)
        };
        self.fresh = follow(self.fresh, fresh, 6.0);
        let gold = if cooling {
            (((summer - 3.0).min(13.0) - self.mild) / 5.0).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.gold = follow(self.gold, gold, 7.0);
    }

    /// The same place on a slope that faces the sun (1), or turns away from it (-1).
    pub const fn on(self, facing: i8) -> Self {
        let [shaded, sunny] = self.sides;
        let (snow, damp) = match facing {
            0 => return self,
            1.. => sunny,
            _ => shaded,
        };
        Self { snow, damp, ..self }
    }

    /// The same place with its own water in the ground. Grass fades where it finds none, and stays
    /// green where the water table feeds it.
    pub fn watered(self, full: f32, near: f32) -> Self {
        let warm = ((self.mild + 1.0) / 8.0).clamp(0.0, 1.0);
        let short = full.mul_add(2.5, 0.35).min(1.0);
        let fed = warm * self.peak * near * full;
        let green = (self.green * short).max(fed);
        Self { green, ..self }
    }

    /// How far the grass is from its best color, from 0 to 1.
    pub fn faded(&self) -> f32 {
        1.0 - (self.green / self.peak.max(0.05)).min(1.0)
    }

    /// How much of the fading comes from the cold, and not from a drought.
    pub fn chill(&self) -> f32 {
        ((7.0 - self.mild) / 8.0).clamp(0.0, 1.0)
    }

    /// How soft the rain and the melting snow have made the ground, from 0 to 1.
    pub fn mud(&self) -> f32 {
        ((self.damp - HOLD) / (FULL - HOLD) * 1.6).clamp(0.0, 1.0)
    }

    /// Whether the low plants have dried out.
    pub fn withered(&self) -> bool {
        self.green < self.peak * 0.45
    }

    /// Whether snow hides a tile. It covers the ground in patches first.
    pub fn white(&self, luck: f32) -> bool {
        self.snow > luck.mul_add(DEEP, 1.0)
    }
}

/// How many degrees colder a level is than the sea.
pub fn cooler(level: i16) -> f32 {
    f32::from(level) * AREA / LEVEL * LAPSE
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
    let part = |n: u32| u16::try_from(n).map_or(0.0, f32::from);
    part(n >> 16).mul_add(65_536.0, part(n & 0xffff))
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
