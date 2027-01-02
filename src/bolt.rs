//! Lightning. It strikes what stands highest around a place, marks the tree or kills it, and sets
//! fire to dry ground. All of it depends on the hour and the place only, so that the same storm
//! does the same on every computer.

use crate::{
    fallen::{Fall, TALL},
    fire::Fire,
    growth::{Life, PACE, fuel},
    mapgen::{hash, narrow},
    sky::{HOUR, Storm},
    world::{Block, Cell, HIGH, LOW, World},
};
use std::{collections::BTreeMap, f32::consts::TAU};

/// Columns along a square that lightning may strike in an hour of thunder, and how often it does.
const SQUARE: i16 = 32;
const OFTEN: f32 = 0.6;
/// How far around the lightning looks for something high.
const AROUND: i16 = 6;
/// Meters of a level.
const METERS: f32 = 2.0;
/// The share of the trees that it kills, and that carry a mark for life. Most of them show nothing.
const DEADLY: f32 = 0.006;
const MARKED: f32 = 0.035;
/// How often it lights ground that is as dry as it can be.
const LIGHTS: f32 = 0.02;
/// How parched the ground has to be before lightning lights it.
const DRY: f32 = 0.3;
/// Hours that a fire takes to get to its end, and that a column burns.
const SPREADS: f64 = 3.0;
const BURNS: f64 = 0.8;
/// Plant years after which the marks of a fire no longer count.
const SHOWN: f32 = 5.0;

/// A place, counted from the middle of the planet.
type Place = (i32, i32);

/// What lightning has left somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Mark {
    /// A tree that lives on, with a strip of bark torn off.
    Scar,
    Dead,
    Burnt,
}

/// Lightning that strikes in the present hour.
#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub place: Place,
    /// When it strikes, in hours.
    at: f64,
    /// Decides whether it lights the ground, what becomes of the tree, and where that falls.
    spark: f32,
    fate: f32,
    way: f32,
    done: bool,
}

/// All that lightning has done.
#[derive(Clone, Debug, Default)]
pub struct Thunder {
    strikes: Vec<Strike>,
    /// The columns on fire, and when each one starts to burn.
    flames: BTreeMap<Place, (f64, bool)>,
    /// What is left of it, since which year of the plants, and the way a tree has fallen.
    marks: BTreeMap<(Place, Mark), (f32, f32)>,
}

fn share([high, low]: [u8; 2]) -> f32 {
    f32::from(u16::from_be_bytes([high, low])) / 65_536.0
}

/// Random numbers of an hour and a square.
fn rolls(square: Place, hour: u32, seed: u16) -> [[u8; 4]; 3] {
    let low = |v: i32| {
        let [a, b, ..] = v.to_le_bytes();
        i16::from_le_bytes([a, b])
    };
    let [first, second, salt, _] = hour.wrapping_mul(0x9e37_79b9).to_be_bytes();
    let seed = seed ^ u16::from_le_bytes([first, second]);
    [salt, salt ^ 0x5a, salt ^ 0xa7].map(|salt| {
        hash(
            low(square.0),
            low(square.1),
            seed.wrapping_add(u16::from(salt)),
        )
    })
}

impl World {
    /// Lets the time pass for some seconds of play, with the lightning of each hour.
    pub fn tick(&mut self, seconds: f32) {
        let mut left = seconds;
        loop {
            let hour = self.sky.hour();
            let step = left.min(self.sky.rest().max(1e-4));
            self.sky.tick(step);
            left -= step;
            if self.sky.hour() != hour {
                self.strike();
                self.thunder.strikes.clear();
                self.gather_strikes();
            }
            self.strike();
            self.burn();
            if left <= 0.0 {
                return;
            }
        }
    }

    /// Where a place lies in the ground that is loaded.
    fn near(&self, place: Place) -> Option<(i16, i16)> {
        let (east, south) = self.anchor.at(0, 0);
        let along = |v: i32, from: i32| i16::try_from(v.saturating_sub(from)).ok();
        let (x, y) = (along(place.0, east)?, along(place.1, south)?);
        self.column(x, y).map(|_| (x, y))
    }

    /// Finds the lightning of the hour that starts.
    fn gather_strikes(&mut self) {
        let level = self.start.2;
        if !self.sky.storm(level).is_some_and(Storm::flashes) {
            return;
        }
        let side = i32::from(SQUARE);
        let (from, to) = (self.anchor.at(LOW, LOW), self.anchor.at(HIGH, HIGH));
        let hour = self.sky.hour();
        let mut found = Vec::new();
        for y in from.1.div_euclid(side)..=to.1.div_euclid(side) {
            for x in from.0.div_euclid(side)..=to.0.div_euclid(side) {
                let [[high, low, across, down], [part, way, ..], last] =
                    rolls((x, y), hour, self.anchor.seed);
                let [spark, more, fate, rest] = last;
                let (spark, fate) = (share([spark, more]), share([fate, rest]));
                // Nobody sees the others when the time runs fast.
                let counts = spark < LIGHTS * 2.0 || fate < MARKED;
                if share([high, low]) >= OFTEN || !(counts || self.sky.speed() == 1) {
                    continue;
                }
                let inside = |v: i32, byte: u8| {
                    let more = i32::from(byte).rem_euclid(side);
                    v.saturating_mul(side).saturating_add(more)
                };
                let spot = self.near((inside(x, across), inside(y, down)));
                let Some((x, y)) = spot.and_then(|spot| self.highest(spot)) else {
                    continue;
                };
                found.push(Strike {
                    place: self.anchor.at(x, y),
                    at: f64::from(hour) + f64::from(part) / 260.0,
                    spark,
                    fate,
                    way: f32::from(way) / 256.0 * TAU,
                    done: false,
                });
            }
        }
        self.thunder.strikes = found;
    }

    /// Height in meters of the tree of a column, or 0.
    fn stands(&self, x: i16, y: i16) -> f32 {
        let tree = self.life(x, y).filter(|life| life.plant.tree());
        tree.map_or(0.0, |life| life.height(self.age()))
    }

    /// What lightning strikes around a column.
    fn highest(&self, (x, y): (i16, i16)) -> Option<(i16, i16)> {
        let way = || AROUND.saturating_neg()..=AROUND;
        let all = way().flat_map(|dy| way().map(move |dx| (dx, dy)));
        all.filter_map(|(dx, dy)| {
            let at = (x.saturating_add(dx), y.saturating_add(dy));
            let ground = f32::from(self.column(at.0, at.1)?.ground);
            Some((at, ground.mul_add(METERS, self.stands(at.0, at.1))))
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(at, _)| at)
    }

    /// What the lightning that has just struck does.
    fn strike(&mut self) {
        let now = self.sky.now();
        let due = |strike: &&mut Strike| !strike.done && strike.at <= now;
        let mut struck = Vec::new();
        for strike in self.thunder.strikes.iter_mut().filter(due) {
            strike.done = true;
            struck.push(*strike);
        }
        for strike in struck {
            let Some((x, y)) = self.near(strike.place) else {
                continue;
            };
            self.light((x, y), strike.at, strike.spark);
            if strike.fate >= MARKED || self.stands(x, y) < TALL {
                continue;
            }
            let dies = strike.fate < DEADLY;
            let mark = if dies { Mark::Dead } else { Mark::Scar };
            self.thunder
                .marks
                .insert((strike.place, mark), (self.age(), strike.way));
            if dies {
                self.fell((x, y), strike.way, self.age());
            }
        }
    }

    /// Lays a tree down, as high as it was in a year of the plants.
    fn fell(&mut self, (x, y): (i16, i16), angle: f32, now: f32) {
        let (Some(life), Some(column)) = (self.life(x, y), self.column(x, y)) else {
            return;
        };
        let fall = Fall {
            place: (x, y),
            plant: life.plant,
            height: life.height(now),
            wide: life.plant.species().trunk(life.age(now)),
            way: (angle.cos(), angle.sin()),
        };
        let free = |x: i16, y: i16| {
            let block = self.block(Cell(x, y, column.ground));
            matches!(block, Some(Block::Floor(kind)) if kind.soil() && !kind.tree())
                && self.column(x, y).is_some_and(|c| c.ground == column.ground)
        };
        let pieces = fall.pieces(free);
        self.sow((x, y), None, self.years.saturating_mul(PACE));
        for (at, log) in pieces {
            if let Some(column) = self.column(at.0, at.1) {
                self.sow(at, None, self.years.saturating_mul(PACE));
                self.lay(at, (column.humus, Some(log)));
            }
        }
    }

    /// How well a column burns today, from 0 to 1.
    fn tinder(&self, x: i16, y: i16) -> Option<f32> {
        let column = self.column(x, y)?;
        let cell = Cell(x, y, column.ground);
        let Some(Block::Floor(kind)) = self.block(cell).map(|block| self.today(cell, block)) else {
            return None;
        };
        if !kind.soil() || self.band(cell).snow > 2.0 {
            return None;
        }
        let (lie, near) = self.lie(cell)?;
        let logs = column.log.is_some();
        let fuel = fuel(self.burns(x, y), column.humus.leaves, self.life(x, y), logs);
        let wet = self.sky.moist(lie, cell.2);
        let fuel = fuel * wet.mul_add(-0.6, 1.1).min(1.0) * near.mul_add(-0.5, 1.0);
        (fuel > 0.2).then_some(fuel.min(1.0))
    }

    /// Sets fire to the ground where lightning strikes, if it is dry enough.
    fn light(&mut self, (x, y): (i16, i16), at: f64, luck: f32) {
        let dry = self.sky.parched() - DRY;
        let Some(fuel) = self.tinder(x, y).filter(|_| dry > 0.0) else {
            return;
        };
        let humid = self.sky.humidity(self.start.2);
        if luck >= dry.mul_add(1.5, 0.2).min(1.0) * fuel * (1.3 - humid) * LIGHTS {
            return;
        }
        let fire = Fire {
            start: (x, y),
            reach: dry.mul_add(8.0, 3.0),
            wind: self.sky.wind(),
        };
        for ((x, y), spent) in fire.burn(|x, y| self.tinder(x, y)) {
            let place = self.anchor.at(x, y);
            let start = f64::from(spent).mul_add(SPREADS, at);
            self.thunder.flames.entry(place).or_insert((start, false));
        }
    }

    /// Burns what is on fire.
    fn burn(&mut self) {
        if self.thunder.flames.is_empty() {
            return;
        }
        let now = self.sky.now();
        let mut burnt = Vec::new();
        for (place, (start, done)) in &mut self.thunder.flames {
            if !*done && BURNS.mul_add(0.5, *start) <= now {
                *done = true;
                burnt.push(*place);
            }
        }
        self.thunder
            .flames
            .retain(|_, (start, _)| *start + BURNS > now);
        let age = self.age();
        for place in burnt {
            if let Some(at) = self.near(place) {
                self.char(at, age);
            }
            self.thunder.marks.insert((place, Mark::Burnt), (age, 0.0));
        }
    }

    /// Leaves ash where a column has burnt. The tallest trees have thick bark.
    fn char(&mut self, (x, y): (i16, i16), now: f32) {
        let Some(column) = self.column(x, y) else {
            return;
        };
        let mut humus = column.humus;
        humus.burn();
        let log = column.log.and_then(|log| log.rotten(log.span() * 0.3));
        self.lay((x, y), (humus, log));
        let high = |life: Life| life.plant.tree() && life.height(now) >= TALL;
        if self.life(x, y).is_some_and(|life| !high(life)) {
            self.sow((x, y), None, self.years.saturating_mul(PACE));
        }
    }

    /// Does again what lightning has done on ground that was made without knowing of it. The test gets
    /// a column and the year of the plants when it was struck.
    pub fn mend(&mut self, unaware: impl Fn((i16, i16), f32) -> bool) {
        let now = self.age();
        let marks = &mut self.thunder.marks;
        marks.retain(|(_, mark), (age, _)| *mark != Mark::Burnt || now - *age < SHOWN);
        let mut marks: Vec<_> = self
            .thunder
            .marks
            .iter()
            .filter(|((_, mark), _)| *mark != Mark::Scar)
            .filter_map(|((place, mark), (age, way))| {
                Some((self.near(*place)?, (*mark, *age, *way)))
            })
            .filter(|(at, (_, age, _))| unaware(*at, *age))
            .collect();
        // In the order in which it happened, as one tree may fall over another.
        marks.sort_by(|a, b| a.1.1.total_cmp(&b.1.1));
        for (at, (mark, age, way)) in marks {
            // What has grown there later stays.
            let life = self.life(at.0, at.1);
            let old = life.is_some_and(|life| {
                f32::from(life.born) < age && (mark == Mark::Burnt || life.height(age) >= TALL)
            });
            match mark {
                Mark::Burnt if old || life.is_none() => self.char(at, age),
                Mark::Dead if old => self.fell(at, way, age),
                _ => {}
            }
        }
    }

    /// Whether a tree carries the mark of lightning.
    pub fn scarred(&self, foot: Cell) -> bool {
        let place = self.anchor.at(foot.0, foot.1);
        let mark = self.thunder.marks.get(&(place, Mark::Scar));
        mark.is_some_and(|(age, _)| {
            let life = self.life(foot.0, foot.1);
            life.is_some_and(|life| f32::from(life.born) < *age)
        })
    }

    /// How high the flames of a column are, from 0 to 1.
    pub fn flame(&self, cell: Cell) -> f32 {
        let flame = self.thunder.flames.get(&self.anchor.at(cell.0, cell.1));
        flame.map_or(0.0, |(start, _)| {
            let part = narrow((self.sky.now() - start) / BURNS);
            (part * (1.0 - part) * 5.0).clamp(0.0, 1.0)
        })
    }

    /// The lightning of the last second of play: where it strikes, how high above the ground in
    /// meters, and how long ago, in seconds.
    pub fn bolts(&self) -> impl Iterator<Item = (Cell, f32, f32)> + '_ {
        let now = self.sky.now();
        let struck = self.thunder.strikes.iter().filter(|strike| strike.done);
        struck.filter_map(move |strike| {
            let since = narrow(now - strike.at) * HOUR;
            let (x, y) = self.near(strike.place)?;
            let ground = self.column(x, y)?.ground;
            (0.0..1.0)
                .contains(&since)
                .then(|| (Cell(x, y, ground), self.stands(x, y), since))
        })
    }
}
