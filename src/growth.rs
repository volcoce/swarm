//! How plants live next to each other: they sow, grow up, take each other's light, age and die. One
//! step stands for some years. What happens to a column only depends on those close to it and on
//! its place on the planet, so that two pieces of ground that overlap agree about the plants there.
//!
//! A plant needs light, water and food from the soil, and the scarcest of the three decides how fast
//! it grows and whether it lives on. Crowns take the light of those below, and roots the water and
//! the food of those around.

use crate::{
    fallen::{self, Fall, Log},
    fire::Fire,
    mapgen::{Anchor, column, length},
    moist::{Drains, Lie},
    plants::{Layer, Plant, Seeds, Species},
    region::Salt,
    sky::cooler,
    tide::Ledger,
    world::{Direction, Turn},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

/// Years that the plants live through in a year of the game. Nobody would see a tree grow otherwise.
pub const PACE: i16 = 5;
/// Levels that share their frosts.
const HEIGHT: i16 = 5;
/// Columns along a square that shares its water.
const SQUARE: i16 = 8;
const SQUARE_AREA: f32 = 64.0;
/// Columns along a square in which a storm or a fire may strike.
const WILD: i16 = 40;
/// The furthest that seeds fall and that crowns reach, in columns.
const FAR: i16 = 6;
pub const CROWN: i16 = 4;
/// The furthest that roots reach, in columns. They go a little beyond the crown.
const ROOT: i16 = 5;
/// Height in meters from which a tree blocks the way.
pub const TRUNK: f32 = 2.5;
/// New plants of each layer in a year, for each free column.
const BIRTHS: [f32; 3] = [0.03, 0.03, 0.25];
/// Years that a stand of plants lasts at least. Those that live for a year or two come up again from
/// their own seeds at the same place.
const STAND: i16 = 12;
/// The furthest that a flood carries seeds down a river, in columns, and how far from the water it
/// takes them and leaves them.
const AFLOAT: u8 = 16;
const SHORE: i16 = 4;
/// Close columns that may send a seed.
const DRAWS: u8 = 8;

/// The other columns of a trunk that fills two columns by two, from its foot.
pub const BESIDE: [Direction; 3] = [(1, 0), (0, 1), (1, 1)];

/// What the plants have made of the soil of a column.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Humus {
    /// As a pH: 4 is sour, 7 is neutral and 8 is limy.
    pub acidity: f32,
    /// How thick the dead leaves lie, from 0 to 1.
    pub leaves: f32,
    /// The food that rotten leaves and wood have given back, as a share of that of the soil.
    pub food: f32,
    /// How much ash a fire has left, from 0 to 1.
    pub ash: f32,
    /// How much of what the floods have left is still there, silt and salt, from 0 to 1.
    pub silt: f32,
    pub salt: f32,
}

impl Humus {
    pub const BARE: Self = Self {
        acidity: 6.0,
        leaves: 0.0,
        food: 0.1,
        ash: 0.0,
        silt: 0.0,
        salt: 0.0,
    };

    /// Lets what has rotted feed the soil. It never gives back more than a part of it.
    fn feed(&mut self, more: f32) {
        self.food = (self.food + more).clamp(0.0, MOST_FOOD);
    }

    /// The soil after the floods of a year. Slow water leaves more silt than a strong current, and
    /// fresh water takes away the salt that other floods have brought.
    fn soak(&mut self, turn: Turn, times: f32) {
        let calm = turn.force.mul_add(-0.6, 1.0).clamp(0.1, 1.0);
        let brine = match turn.salt {
            Salt::Fresh => 0.0,
            Salt::Brackish => 0.45,
            Salt::Salty => 1.0,
        };
        // The next ones find the ground as the first ones have left it.
        let times = times.min(2.0);
        self.silt = (calm * times).mul_add(SILT, self.silt).min(1.0);
        self.salt = (brine - self.salt).mul_add(1.0 - 0.5_f32.powf(times), self.salt);
    }

    /// The food of a soil that holds some of it on its own. What counts as a rich bank already is
    /// made of the silt of old floods, and gains little from new ones.
    fn rich(&self, own: f32) -> f32 {
        if self.silt <= 0.0 {
            return own;
        }
        (own * self.silt.mul_add(0.3, 1.0)).min(own.max(RICHEST))
    }

    /// How well the roots of a plant do with the salt, from 0 to 1.
    fn brine(&self, species: &Species) -> f32 {
        if self.salt <= 0.0 || species.briny() {
            1.0
        } else {
            self.salt.mul_add(-1.4, 1.0).clamp(0.05, 1.0)
        }
    }

    /// The soil after a fire. The ash holds some of the food of the leaves, and a little lime.
    fn burn(&mut self) {
        self.feed(self.leaves * 0.1);
        self.acidity = (self.acidity + 0.3).min(8.0);
        self.leaves *= 0.15;
        self.ash = 1.0;
    }
}

/// The share of its own food that rotten leaves can add to a soil at most, and that of a soil
/// without them.
const MOST_FOOD: f32 = 0.3;
const PLAIN: f32 = 0.9;
/// Years in which the plants and the rain take that food away, and the wind and the rain the ash.
const TAKEN: f32 = 10.0;
const ASH: f32 = 4.0;
/// The silt that a flood of calm water leaves, and the most that it makes of a soil.
const SILT: f32 = 0.35;
const RICHEST: f32 = 1.25;
/// Years in which a usual amount of rain washes the salt out of the soil.
const RINSE: f32 = 5.0;

/// Years in which the soil goes most of the way to what its plants make of it, and in which a layer
/// of dead leaves comes or goes in a mild and damp climate.
const TURN: f32 = 60.0;
const ROT: f32 = 12.0;

/// A plant and the year when it came up. The game starts in year 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Life {
    pub plant: Plant,
    pub born: i16,
}

impl Life {
    pub fn age(self, now: f32) -> f32 {
        (now - f32::from(self.born)).max(0.0)
    }

    pub fn height(self, now: f32) -> f32 {
        self.plant.species().height(self.age(now))
    }
}

/// What a kind of place offers to each plant.
#[derive(Debug, Default)]
pub struct Site {
    /// How well each plant does there, from 0 to 255, by its number.
    fit: Vec<u8>,
    /// The plants of each layer whose seeds come from afar, with their running shares up to 1.
    seeds: [Vec<(Plant, f32)>; 3],
    /// How much of the ground the water lets each layer cover. Crowns may overlap.
    room: [f32; 3],
    /// How rich the soil is, 1 for a good one.
    rich: f32,
    /// Its acidity without plants, and how hard it is to change.
    earth: (f32, f32),
    /// Whether it burns in the dry season.
    burns: bool,
    /// How its ground lets the water go, and how close the water table is to the roots, from 0 to 1.
    pub drains: Drains,
    pub near: f32,
}

const LAYERS: [Layer; 3] = [Layer::Tree, Layer::Bush, Layer::Herb];

const fn rank(layer: Layer) -> usize {
    match layer {
        Layer::Tree => 0,
        Layer::Bush => 1,
        Layer::Herb => 2,
    }
}

impl Site {
    /// The plants of the three layers that suit a place, with their shares.
    pub fn new(
        found: [Vec<(Plant, f32)>; 3],
        room: [f32; 3],
        rich: f32,
        earth: (f32, f32),
        burns: bool,
    ) -> Self {
        let mut fit = vec![0; Plant::all().count()];
        for list in &found {
            let best = list.iter().map(|f| f.1).fold(0.0, f32::max).max(1e-6);
            for (plant, share) in list {
                let value = column((share / best).sqrt() * 255.0).unwrap_or(0);
                if let Some(slot) = fit.get_mut(usize::from(plant.number())) {
                    *slot = u8::try_from(value.max(1)).unwrap_or(u8::MAX);
                }
            }
        }
        let seeds = found.map(|list| {
            let all = list.iter().map(|f| f.1).sum::<f32>().max(1e-6);
            let mut sum = 0.0;
            list.into_iter()
                .map(|(plant, share)| {
                    sum += share / all;
                    (plant, sum)
                })
                .collect()
        });
        Self {
            fit,
            seeds,
            room,
            rich,
            earth,
            burns,
            ..Self::default()
        }
    }

    /// The same place over a kind of ground, with the water table at a distance.
    pub fn over(self, drains: Drains, near: f32) -> Self {
        Self {
            drains,
            near,
            ..self
        }
    }

    #[inline]
    fn fit(&self, plant: Plant) -> f32 {
        let fit = self.fit.get(usize::from(plant.number()));
        f32::from(fit.copied().unwrap_or(0)) / 255.0
    }

    fn room(&self, layer: Layer) -> f32 {
        self.room.get(rank(layer)).copied().unwrap_or(0.0)
    }

    /// One of the plants of a layer, more often a common one.
    fn draw(&self, layer: Layer, luck: f32) -> Option<Plant> {
        let list = self.seeds.get(rank(layer))?;
        let found = list.iter().find(|(_, sum)| luck <= *sum);
        found.or_else(|| list.last()).map(|f| f.0)
    }
}

/// What a column is to the plants.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Water or bare rock.
    Barred,
    /// Ground of a kind, by its number in the list, and its level. A way that is often walked stays
    /// free of trees.
    Soil { site: u32, trail: bool, level: i16 },
}

/// The plants of a square piece of ground.
pub struct Growth {
    /// First column and first row, and columns along a side.
    low: i16,
    side: i16,
    anchor: Anchor,
    /// The year, counted from the start of the game.
    now: i16,
    /// Levels from the sea to level 0.
    pub base: i16,
    spots: Vec<Spot>,
    lives: Vec<Option<Life>>,
    humus: Vec<Humus>,
    /// How each column answers to the height of a river.
    banks: Vec<Option<Turn>>,
    /// 1 where a slope faces the sun, and -1 where it turns away from it.
    faces: Vec<i8>,
    /// The share of the flowers that the frosts of the year have killed, for each kind and height.
    frosts: HashMap<(Plant, i16), f32>,
    /// The weather that the plants live through.
    year: Ledger,
    /// The pieces of the fallen trunks.
    logs: Vec<Option<Log>>,
    /// Where the rivers run, east and south.
    flows: Vec<Option<(f32, f32)>>,
    /// The columns that a broad trunk fills besides its foot, and the way to that foot.
    trunks: BTreeMap<(i16, i16), (Plant, Direction)>,
    sites: Vec<Arc<Vec<Site>>>,
    /// Number of the first kind of place in each of these lists.
    firsts: Vec<u32>,
}

/// What a storm strikes, and where it throws the trees.
struct Blow {
    x: f32,
    y: f32,
    reach: f32,
    way: (f32, f32),
}

/// The storms and the fires of a step.
struct Harm {
    blows: Vec<Blow>,
    /// Whether each column burns. There is nothing in the list without a fire.
    burnt: Vec<bool>,
}

/// What becomes of a plant in a step.
enum Fate {
    Lives(Life),
    Gone,
    /// A tree that leaves its trunk on the ground, and where it falls.
    Falls((f32, f32)),
}

/// A way turned by an angle.
fn turned((x, y): (f32, f32), angle: f32) -> (f32, f32) {
    let (sin, cos) = angle.sin_cos();
    (x.mul_add(cos, -y * sin), x.mul_add(sin, y * cos))
}

/// What the trees do to the light and the water around them.
struct Shade {
    /// Height and crown of the tree of a column.
    trees: Vec<(f32, f32)>,
    dim: Vec<f32>,
    /// The water and the food that the roots of the others take in each column. Food is below zero
    /// where they leave more than they take.
    roots: Vec<(f32, f32)>,
    /// How much of each square the layers cover.
    squares: Vec<[f32; 3]>,
}

/// The share of its needs that a plant finds in a column, from 0 to 1.
#[derive(Clone, Copy, Debug)]
pub struct Needs {
    pub light: f32,
    pub water: f32,
    pub food: f32,
    /// How well the acidity and the salt of the soil suit it.
    pub soil: f32,
}

impl Needs {
    /// What a plant finds where others stand around.
    fn of(species: &Species, ground: &Ground, light: f32, (drunk, eaten): (f32, f32)) -> Self {
        let Ground { site, humus, .. } = *ground;
        let share = |left: f32, need: f32| (left / need.max(0.01)).clamp(0.0, 1.0);
        let (thirst, hunger) = (species.thirst(), species.hunger());
        // The water that carries the trees of a place. Low plants drink the rain before it sinks.
        // Wet places have more than enough, and there the trees fight for light.
        let room = site.room(Layer::Tree);
        let water = room.mul_add(room.mul_add(0.8, 1.3), 0.15) * ground.water;
        let water = match species.layer() {
            Layer::Tree => water - drunk,
            _ => drunk.mul_add(-0.5, water + 0.2),
        };
        Self {
            light: share(light, species.light),
            water: share(water, thirst * 0.3),
            food: share(
                (humus.rich(site.rich) * given(humus.acidity) * (humus.food + PLAIN))
                    .mul_add(2.0, -eaten),
                hunger * 0.5,
            ),
            soil: species.suits(humus.acidity) * humus.brine(species),
        }
    }

    /// The scarcest of what the roots find.
    #[inline]
    const fn roots(self) -> f32 {
        self.water.min(self.food).min(self.soil)
    }

    /// How fast a plant grows, from 0 to 1. Light that only keeps it alive does not make it tall.
    fn speed(self) -> f32 {
        let bright = self.light.mul_add(1.25, -0.25).max(0.0);
        bright.min(self.roots())
    }
}

/// What a column is made of, and what the water did there in the year.
#[derive(Clone, Copy)]
struct Ground<'a> {
    site: &'a Site,
    humus: Humus,
    /// The water that the soil held, 1 for a usual year.
    water: f32,
    /// Days under water.
    under: f32,
}

impl Ground<'_> {
    /// How many times longer than a plant stands it the roots had no air.
    fn drowned(&self, species: &Species) -> f32 {
        self.under / species.soak.max(1.0)
    }
}

/// How fast leaves and wood rot on a column in a year. Ground without air keeps them.
fn rotting(year: &Ledger, bank: Option<Turn>) -> f32 {
    let under = bank.map_or(0.0, |turn| year.under(turn));
    year.air.rot.clamp(0.1, 4.0) * (under / 30.0).min(1.0).mul_add(-0.6, 1.0)
}

/// Chance that a flood kills a plant, from how much longer it lasted than the plant stands.
fn drowns(spell: f32) -> f32 {
    ((spell - 1.0) * 0.35).clamp(0.0, 0.8)
}

/// The share of its food that a soil of some acidity gives to the roots. Lime binds some of it, and
/// a sour soil more.
fn given(acidity: f32) -> f32 {
    let sour = (5.8 - acidity).max(0.0) * 0.25;
    let limy = (acidity - 7.3).max(0.0) * 0.15;
    (1.0 - sour - limy).max(0.5)
}

/// The step of height that a level belongs to.
const fn heights(level: i16) -> i16 {
    level.div_euclid(HEIGHT)
}

/// Random numbers that belong to a column in a year.
#[derive(Clone, Copy)]
struct Luck {
    anchor: Anchor,
    x: i16,
    y: i16,
}

impl Luck {
    #[inline]
    fn share(self, purpose: u8) -> f32 {
        self.anchor.chance(self.x, self.y, purpose)
    }

    fn bytes(self, purpose: u8) -> [u8; 4] {
        self.anchor.roll(self.x, self.y, purpose).to_le_bytes()
    }
}

/// Light that is left under crowns.
pub fn light(dim: f32) -> f32 {
    1.0 / dim.mul_add(2.0, 1.0)
}

/// The share of its usual height that a low plant reaches with some light. The leaves of bushes and
/// trees need years instead, and those lose some of them.
pub fn stunted(species: &Species, light: f32) -> f32 {
    if species.layer() == Layer::Herb {
        (light / species.light.max(0.01))
            .clamp(0.0, 1.0)
            .mul_add(0.7, 0.3)
    } else {
        1.0
    }
}

/// How much light a crown takes at a distance from its trunk.
#[inline]
pub fn taken(far: f32, crown: f32) -> f32 {
    let share = far / (crown + 0.7);
    share.mul_add(-share, 1.0).max(0.0) * 0.8
}

/// How much of a column the roots of a plant use, from the reach of its crown and the distance.
fn pull(far: f32, crown: f32) -> f32 {
    let reach = crown + 1.0;
    let share = far / reach;
    // All columns together add up to the ground that the crown covers.
    let most = 2.0 * crown * crown / (reach * reach);
    share.mul_add(-share, 1.0).max(0.0) * most
}

/// The columns around one, with their distance.
fn around(reach: i16) -> Vec<(i16, i16, f32)> {
    crate::mapgen::disk(0, 0, reach)
        .filter(|(x, y, _)| (*x, *y) != (0, 0))
        .collect()
}

impl Growth {
    pub fn new(low: i16, side: i16, anchor: Anchor, now: i16) -> Self {
        let area = usize::from(side.unsigned_abs()).saturating_pow(2);
        Self {
            low,
            side,
            anchor,
            now,
            base: 0,
            spots: vec![Spot::Barred; area],
            lives: vec![None; area],
            humus: vec![Humus::BARE; area],
            banks: vec![None; area],
            faces: vec![0; area],
            frosts: HashMap::new(),
            year: Ledger::default(),
            logs: vec![None; area],
            flows: vec![None; area],
            trunks: BTreeMap::new(),
            sites: Vec::new(),
            firsts: Vec::new(),
        }
    }

    pub const fn now(&self) -> i16 {
        self.now
    }

    /// Adds a list of kinds of places, unless it is known, and gives the number of its first one.
    pub fn list(&mut self, sites: &Arc<Vec<Site>>) -> u32 {
        let known = self.sites.iter().position(|s| Arc::ptr_eq(s, sites));
        if let Some(first) = known.and_then(|n| self.firsts.get(n)) {
            return *first;
        }
        let count = |s: &Arc<Vec<Site>>| u32::try_from(s.len()).unwrap_or(0);
        let first = self
            .firsts
            .last()
            .zip(self.sites.last())
            .map_or(0, |(first, last)| first.saturating_add(count(last)));
        self.sites.push(Arc::clone(sites));
        self.firsts.push(first);
        first
    }

    #[inline]
    fn slot(&self, x: i16, y: i16) -> Option<usize> {
        let along = |v: i16| {
            let v = v.checked_sub(self.low)?;
            (0..self.side)
                .contains(&v)
                .then(|| usize::from(v.unsigned_abs()))
        };
        let side = usize::from(self.side.unsigned_abs());
        along(y)?.checked_mul(side)?.checked_add(along(x)?)
    }

    /// Every column, row by row.
    pub fn columns(&self) -> impl Iterator<Item = (i16, i16)> + use<> {
        let (low, high) = (self.low, self.low.saturating_add(self.side));
        (low..high).flat_map(move |y| (low..high).map(move |x| (x, y)))
    }

    pub fn get(&self, x: i16, y: i16) -> Option<Life> {
        self.lives.get(self.slot(x, y)?).copied().flatten()
    }

    pub fn put(&mut self, (x, y): (i16, i16), spot: Spot, life: Option<Life>) {
        let Some(place) = self.slot(x, y) else {
            return;
        };
        if let Some(own) = self.spots.get_mut(place) {
            *own = spot;
        }
        if let Some(own) = self.lives.get_mut(place) {
            *own = life;
        }
    }

    /// The broad tree that fills a column besides its foot, and the way to that foot.
    pub fn trunk(&self, x: i16, y: i16) -> Option<(Plant, Direction)> {
        self.trunks.get(&(x, y)).copied()
    }

    pub fn humus(&self, x: i16, y: i16) -> Humus {
        let slot = self.slot(x, y).and_then(|slot| self.humus.get(slot));
        slot.copied().unwrap_or(Humus::BARE)
    }

    /// Tells what the soil of a column has become so far.
    pub fn lay(&mut self, (x, y): (i16, i16), humus: Humus) {
        let slot = self.slot(x, y);
        if let Some(own) = slot.and_then(|slot| self.humus.get_mut(slot)) {
            *own = humus;
        }
    }

    /// Tells how a column answers to the height of a river.
    pub fn bank(&mut self, (x, y): (i16, i16), turn: Option<Turn>) {
        let slot = self.slot(x, y);
        if let Some(own) = slot.and_then(|slot| self.banks.get_mut(slot)) {
            *own = turn;
        }
    }

    /// Tells whether the slope of a column faces the sun (1) or turns away from it (-1).
    pub fn lean(&mut self, (x, y): (i16, i16), facing: i8) {
        let slot = self.slot(x, y);
        if let Some(own) = slot.and_then(|slot| self.faces.get_mut(slot)) {
            *own = facing;
        }
    }

    /// The piece of a fallen trunk that lies on a column.
    pub fn log(&self, x: i16, y: i16) -> Option<Log> {
        *self.logs.get(self.slot(x, y)?)?
    }

    /// Notes a piece of a trunk that already lies on a column.
    pub fn drop(&mut self, (x, y): (i16, i16), log: Option<Log>) {
        let slot = self.slot(x, y);
        if let Some(own) = slot.and_then(|slot| self.logs.get_mut(slot)) {
            *own = log;
        }
    }

    /// Tells where the water of a column runs.
    pub fn flow(&mut self, place: (i16, i16), way: (f32, f32)) {
        let slot = self.slot(place.0, place.1);
        if let Some(own) = slot.and_then(|slot| self.flows.get_mut(slot)) {
            *own = Some(way);
        }
    }

    /// Where the water of a column runs, if it is in a river.
    fn stream(&self, (x, y): (i16, i16)) -> Option<(f32, f32)> {
        *self.flows.get(self.slot(x, y)?)?
    }

    /// Sets the weather of the next steps. Its floods strike once in each of them, however many years
    /// of the plants it stands for.
    pub fn live(&mut self, year: &Ledger) {
        self.year = year.clone();
    }

    /// Lets the plants change the soil where their leaves fall. Each kind pulls it toward an acidity
    /// of its own, against the rock below.
    fn rot(&mut self, now: f32, years: f32, crowns: &[(i16, i16, f32)]) {
        // How much falls on each column, and what it brings, weighed by that.
        let mut fallen = vec![(0.0_f32, 0.0, 0.0); self.lives.len()];
        for ((x, y), life) in self.columns().zip(&self.lives) {
            let Some(life) = life else {
                continue;
            };
            let species = life.plant.species();
            let (acidity, thick) = species.litter;
            let height = life.height(now);
            let crown = match species.layer() {
                Layer::Tree => species.crown(height),
                _ => 0.0,
            };
            let own = match species.layer() {
                Layer::Tree => (height * 0.2).min(1.0),
                Layer::Bush => 0.7,
                Layer::Herb => 0.35,
            };
            let around = crowns.iter().filter(|c| c.2 < crown + 0.7 && crown > 0.0);
            let around = around.map(|(dx, dy, far)| (*dx, *dy, taken(*far, crown)));
            for (dx, dy, part) in std::iter::once((0, 0, own)).chain(around) {
                let slot = self.slot(x.saturating_add(dx), y.saturating_add(dy));
                if let Some(sum) = slot.and_then(|slot| fallen.get_mut(slot)) {
                    sum.0 += part;
                    sum.1 += part * acidity;
                    sum.2 += part * thick;
                }
            }
        }
        let gone = |long: f32| 1.0 - (-years / long).exp();
        let rain = self.year.water.clamp(0.4, 1.3);
        let speeds = |bank: Option<Turn>| {
            let fast = rotting(&self.year, bank);
            (fast, fast.powf(-0.3), gone(ROT / fast))
        };
        let dry = speeds(None);
        let kept = |long: f32| (-years / long).exp();
        let (ash, mud, brine) = (kept(ASH), kept(TAKEN), kept(RINSE / rain));
        let (turned, taken_up) = (gone(TURN), gone(TAKEN));
        for (slot, (all, acidity, thick)) in fallen.into_iter().enumerate() {
            let Some(Spot::Soil { site, .. }) = self.spots.get(slot) else {
                continue;
            };
            let Some((earth, hold)) = self.site(*site).map(|site| site.earth) else {
                continue;
            };
            let bank = self.banks.get(slot).copied().flatten();
            let Some(own) = self.humus.get_mut(slot) else {
                continue;
            };
            // Most of the ground is never flooded, and all of it rots alike.
            let (fast, slowed, leaf) = match bank {
                Some(_) => speeds(bank),
                None => dry,
            };
            // Crowns above each other do not count twice.
            let most = all.max(1.0);
            let end = earth.mul_add(hold, acidity / most) / (hold + all / most);
            // Worms leave a sour soil, and the leaves stay.
            let slow = (6.0 - own.acidity).mul_add(0.25, 1.0).clamp(0.6, 1.4);
            let leaves = (thick / most * slow * slowed).min(1.0);
            // A part of what rots in a year feeds the soil, and the roots and the rain take it away.
            let food = (own.leaves * fast / ROT * TAKEN * 0.3).min(MOST_FOOD);
            *own = Humus {
                acidity: (end - own.acidity).mul_add(turned, own.acidity),
                leaves: (leaves - own.leaves).mul_add(leaf, own.leaves),
                food: (food - own.food).mul_add(taken_up, own.food),
                ash: own.ash * ash,
                silt: own.silt * mud,
                salt: own.salt * brine,
            };
            // Each flood leaves something once, however many years the step stands for.
            let covered = bank.map(|turn| (turn, self.year.times(turn)));
            if let Some((turn, times)) = covered.filter(|(_, times)| *times > 0.0) {
                own.soak(turn, times);
            }
        }
    }

    /// Lets the old trunks rot, and lays down the new ones. They crush what grows below.
    fn litter(&mut self, falls: &[Fall], years: f32, next: &mut [Option<Life>]) {
        let pieces = self.logs.iter_mut().zip(&mut self.humus);
        for ((log, humus), bank) in pieces.zip(&self.banks) {
            if let Some(old) = *log {
                *log = old.rotten(years * rotting(&self.year, *bank));
                let gone = old.left - log.map_or(0.0, |log| log.left);
                humus.feed(gone * old.wide.min(1.0) * 0.15);
            }
        }
        let now = f32::from(self.now);
        let mut fresh: BTreeMap<(i16, i16), Log> = BTreeMap::new();
        for fall in falls {
            let level = |x: i16, y: i16| {
                let slot = self.slot(x, y)?;
                let stands = next.get(slot).copied().flatten();
                let stands = stands.is_some_and(|l| l.plant.tree() && l.height(now) >= TRUNK);
                match self.spots.get(slot) {
                    Some(Spot::Soil { trail, level, .. }) if !trail && !stands => Some(*level),
                    _ => None,
                }
            };
            let own = self.slot(fall.place.0, fall.place.1);
            let own = own.and_then(|slot| match self.spots.get(slot) {
                Some(Spot::Soil { level, .. }) => Some(*level),
                _ => None,
            });
            for (place, log) in fall.pieces(|x, y| own.is_some() && level(x, y) == own) {
                // Where two of them cross, the one that stood closer lies on top.
                let key = |log: &Log| {
                    let (x, y) = log.foot;
                    (x.abs().max(y.abs()), y, x)
                };
                fresh
                    .entry(place)
                    .and_modify(|old| {
                        if key(&log) < key(old) {
                            *old = log;
                        }
                    })
                    .or_insert(log);
            }
        }
        for (place, log) in fresh {
            self.drop(place, Some(log));
            let slot = self.slot(place.0, place.1);
            if let Some(own) = slot.and_then(|slot| next.get_mut(slot)) {
                *own = None;
            }
        }
    }

    /// Notes a column that a broad trunk already fills.
    pub fn fill(&mut self, place: (i16, i16), plant: Plant, foot: Direction) {
        self.trunks.insert(place, (plant, foot));
    }

    /// The tree of a column, if it is thick enough for four columns and finds them free and level.
    fn stout(&self, x: i16, y: i16) -> Option<Life> {
        let life = self.get(x, y)?;
        let wide = life.plant.species().broad(life.age(f32::from(self.now)));
        let level = |(dx, dy): Direction| {
            let slot = self.slot(x.saturating_add(dx), y.saturating_add(dy))?;
            match self.spots.get(slot) {
                Some(Spot::Soil {
                    trail: false,
                    level,
                    ..
                }) => Some(*level),
                _ => None,
            }
        };
        let own = Some(level((0, 0))?).filter(|_| wide)?;
        BESIDE
            .iter()
            .all(|way| level(*way) == Some(own))
            .then_some(life)
    }

    /// Gives the broad trunks their columns. Whatever grew there makes way. Where two of them want
    /// the same column, the older one has it.
    fn widen(&mut self) {
        let mut trunks = BTreeMap::new();
        for (x, y) in self.columns() {
            let Some(life) = self.stout(x, y) else {
                continue;
            };
            let older = crate::mapgen::disk(0, 0, 2)
                .filter(|(dx, dy, _)| dx.abs() <= 1 && dy.abs() <= 1 && (*dx, *dy) != (0, 0))
                .any(|(dx, dy, _)| {
                    self.stout(x.saturating_add(dx), y.saturating_add(dy))
                        .is_some_and(|other| (other.born, dy, dx) < (life.born, 0, 0))
                });
            if older {
                continue;
            }
            for (dx, dy) in BESIDE {
                let place = (x.saturating_add(dx), y.saturating_add(dy));
                let foot = (dx.saturating_neg(), dy.saturating_neg());
                trunks.insert(place, (life.plant, foot));
            }
        }
        for (x, y) in trunks.keys() {
            let slot = self.slot(*x, *y);
            if let Some(own) = slot.and_then(|slot| self.lives.get_mut(slot)) {
                *own = None;
            }
        }
        self.trunks = trunks;
    }

    #[inline]
    fn site(&self, number: u32) -> Option<&Site> {
        let list = self.firsts.partition_point(|first| *first <= number);
        let list = list.checked_sub(1)?;
        let inside = number.checked_sub(*self.firsts.get(list)?)?;
        self.sites.get(list)?.get(usize::try_from(inside).ok()?)
    }

    /// The square of a column, by its number. All pieces of ground cut the planet in the same way.
    fn square(&self, x: i16, y: i16) -> usize {
        let along = |v: i16, from: i32| {
            let first = from.saturating_add(i32::from(self.low));
            let whole = |v: i32| v.div_euclid(i32::from(SQUARE));
            let number = whole(from.saturating_add(i32::from(v))).saturating_sub(whole(first));
            usize::try_from(number).unwrap_or(0)
        };
        let wide = self.squares_along();
        along(y, self.anchor.south)
            .saturating_mul(wide)
            .saturating_add(along(x, self.anchor.east))
    }

    fn squares_along(&self) -> usize {
        usize::from(self.side.div_euclid(SQUARE).unsigned_abs()).saturating_add(2)
    }

    /// Covers the ground with plants of all ages, as if they had come by chance.
    pub fn scatter(&mut self) {
        for (x, y) in self.columns() {
            let Some(slot) = self.slot(x, y) else {
                continue;
            };
            let Some(Spot::Soil { site, .. }) = self.spots.get(slot).copied() else {
                continue;
            };
            let Some(site) = self.site(site) else {
                continue;
            };
            let luck = Luck {
                anchor: self.anchor,
                x,
                y,
            };
            let pick = luck.share(150);
            let mut limit = 0.0;
            let layer = LAYERS.into_iter().find(|layer| {
                let part = if *layer == Layer::Tree { 0.16 } else { 0.9 };
                limit += site.room(*layer) * part;
                pick < limit
            });
            let life = layer
                .and_then(|layer| site.draw(layer, luck.share(151)))
                .map(|plant| {
                    let age = f32::from(plant.species().years) * 0.8 * luck.share(152);
                    let age = column(age).unwrap_or(0);
                    Life {
                        plant,
                        born: self.now.saturating_sub(age),
                    }
                });
            if let Some(own) = self.lives.get_mut(slot) {
                *own = life;
            }
        }
        self.widen();
        // The same kinds of plants have stood there for a long time.
        self.rot(f32::from(self.now), 300.0, &around(CROWN));
    }

    fn shade(&self, now: f32, around: &[(i16, i16, f32)]) -> Shade {
        let wide = self.squares_along();
        let mut shade = Shade {
            trees: vec![(0.0, 0.0); self.lives.len()],
            dim: vec![0.0; self.lives.len()],
            roots: vec![(0.0, 0.0); self.lives.len()],
            squares: vec![[0.0; 3]; wide.saturating_mul(wide)],
        };
        for ((x, y), life) in self.columns().zip(&self.lives) {
            let Some(life) = life else {
                continue;
            };
            let species = life.plant.species();
            let layer = species.layer();
            let mut part = 1.0;
            let height = life.height(now);
            let crown = species.crown(height);
            if layer != Layer::Herb || species.feeds {
                let wide = match layer {
                    Layer::Tree => crown,
                    Layer::Bush => (height * 0.3).min(1.0),
                    Layer::Herb => 0.5,
                };
                // Those that feed the soil, such as beans and alders, take their own from the air.
                let eaten = if species.feeds {
                    -0.5
                } else {
                    species.hunger()
                };
                for (dx, dy, far) in around.iter().filter(|c| c.2 < wide + 1.0) {
                    let slot = self.slot(x.saturating_add(*dx), y.saturating_add(*dy));
                    if let Some(roots) = slot.and_then(|s| shade.roots.get_mut(s)) {
                        let pull = pull(*far, wide);
                        roots.0 += pull * species.thirst();
                        roots.1 += pull * eaten;
                    }
                }
            }
            if layer == Layer::Tree {
                part = (crown * crown).mul_add(std::f32::consts::PI, 0.2);
                if let Some(slot) = self.slot(x, y).and_then(|s| shade.trees.get_mut(s)) {
                    *slot = (height, crown);
                }
                for (dx, dy, far) in around.iter().filter(|c| c.2 < crown + 0.7) {
                    let slot = self.slot(x.saturating_add(*dx), y.saturating_add(*dy));
                    if let Some(dim) = slot.and_then(|s| shade.dim.get_mut(s)) {
                        *dim += taken(*far, crown);
                    }
                }
            }
            let square = shade.squares.get_mut(self.square(x, y));
            if let Some(sum) = square.and_then(|s| s.get_mut(rank(layer))) {
                *sum += part / SQUARE_AREA;
            }
        }
        shade
    }

    /// The corners of the squares in which a storm or a fire may strike, with their luck.
    fn wilds(&self, anchor: Anchor) -> Vec<Luck> {
        let start = |from: i32| {
            let first = from.saturating_add(i32::from(self.low));
            let back = i16::try_from(first.rem_euclid(i32::from(WILD))).unwrap_or(0);
            self.low.saturating_sub(back).saturating_sub(WILD)
        };
        let count = self.side.div_euclid(WILD).saturating_add(3);
        let corner = |from: i32, n: i16| start(from).saturating_add(n.saturating_mul(WILD));
        let all = (0..count).flat_map(|row| (0..count).map(move |line| (row, line)));
        all.map(|(row, line)| Luck {
            anchor,
            x: corner(anchor.east, line),
            y: corner(anchor.south, row),
        })
        .collect()
    }

    /// The storms of some years. The worst gust of the year decides how many trees they strike, and
    /// where these fall.
    fn blows(&self, wilds: &[Luck], years: f32) -> Vec<Blow> {
        let air = self.year.air;
        let chance = years / 180.0 * air.danger();
        let struck = wilds.iter().filter(|luck| luck.share(160) < chance);
        struck
            .map(|luck| {
                let [a, b, c, turn] = luck.bytes(161).map(f32::from);
                Blow {
                    x: a.mul_add(0.156, f32::from(luck.x)),
                    y: b.mul_add(0.156, f32::from(luck.y)),
                    reach: c.mul_add(0.03, 3.5),
                    way: turned(air.gale, turn.mul_add(0.003, -0.38)),
                }
            })
            .collect()
    }

    /// The kind of ground of a column, for the water in it.
    fn lie(&self, slot: usize, site: &Site) -> Lie {
        let facing = self.faces.get(slot).copied().unwrap_or(0);
        let leaves = self.humus.get(slot).map_or(0.0, |humus| humus.leaves);
        Lie::new(facing, site.drains, leaves)
    }

    /// How well a column burns, 1 for dry grass.
    fn fuel(&self, x: i16, y: i16) -> Option<f32> {
        let slot = self.slot(x, y)?;
        let Some(Spot::Soil { site, .. }) = self.spots.get(slot) else {
            return None;
        };
        let site = self.site(*site)?;
        let burns = site.burns;
        let leaves = self.humus.get(slot).map_or(0.0, |humus| humus.leaves);
        let grass = match self.lives.get(slot).copied().flatten() {
            _ if !burns => 0.0,
            Some(life) if life.plant.tree() => 0.6,
            Some(_) => 0.9,
            None => 0.45,
        };
        let wood = self.logs.get(slot).copied().flatten().map_or(0.0, |_| 0.3);
        let fuel = leaves.mul_add(0.9, wood).max(grass);
        // Ground that the river has covered stays damp.
        let bank = self.banks.get(slot).copied().flatten();
        let wet = bank.is_some_and(|turn| self.year.under(turn) > 5.0);
        let fuel = if wet { fuel * 0.4 } else { fuel };
        // So does shaded ground, and that which the water table feeds.
        let dry = self.year.parched(self.lie(slot, site));
        let fuel = fuel * dry.mul_add(0.5, 0.5) * site.near.mul_add(-0.5, 1.0);
        (fuel > 0.2).then_some(fuel.min(1.0))
    }

    /// The columns that burn in some years. A square has one fire at most.
    fn fires(&self, wilds: &[Luck], years: f32) -> Vec<bool> {
        let air = self.year.air;
        let mut burnt = Vec::new();
        for luck in wilds {
            let [a, b, c, _] = luck.bytes(165).map(f32::from);
            let inside = |v: f32| column(v * 0.156).unwrap_or(0);
            let start = (
                luck.x.saturating_add(inside(a)),
                luck.y.saturating_add(inside(b)),
            );
            let Some(fuel) = self.fuel(start.0, start.1) else {
                continue;
            };
            // Leaves under trees only catch fire in a drought.
            let grass = self.slot(start.0, start.1).and_then(|slot| {
                let Some(Spot::Soil { site, .. }) = self.spots.get(slot) else {
                    return None;
                };
                self.site(*site).map(|site| site.burns)
            });
            let ready = if grass == Some(true) {
                (air.dry * 2.0).min(1.6)
            } else {
                (air.dry - 0.6).max(0.0) * 3.0
            };
            let chance = years / 90.0 * ready * fuel * fuel;
            if luck.share(164) >= chance {
                continue;
            }
            let fire = Fire {
                start,
                reach: c.mul_add(0.03, 3.5) * air.dry.mul_add(0.8, 0.6),
                wind: air.blaze,
            };
            if burnt.is_empty() {
                burnt = vec![false; self.lives.len()];
            }
            for (x, y) in fire.burn(|x, y| self.fuel(x, y)) {
                let slot = self.slot(x, y);
                if let Some(own) = slot.and_then(|slot| burnt.get_mut(slot)) {
                    *own = true;
                }
            }
        }
        burnt
    }

    /// Works out how many flowers the frosts of the year have killed.
    fn freeze(&mut self) {
        self.frosts.clear();
        let worst = self.year.nights.worst();
        // Nothing freezes even on the highest summit of a planet.
        if worst > 50.0 {
            return;
        }
        let tops = self.spots.iter().filter_map(|spot| match spot {
            Spot::Soil { level, .. } => Some(heights(*level)),
            Spot::Barred => None,
        });
        let heights: BTreeSet<i16> = tops.collect();
        let top = heights.last().copied().unwrap_or(0);
        let colder = |height: i16| cooler(self.base.saturating_add(height.saturating_mul(HEIGHT)));
        if worst - colder(top) > 0.0 {
            return;
        }
        let kinds: BTreeSet<Plant> = self.lives.iter().flatten().map(|life| life.plant).collect();
        for plant in kinds {
            let Some((from, long)) = plant.species().flowers() else {
                continue;
            };
            for height in &heights {
                let lost = self.year.nights.nipped(from, long, colder(*height));
                if lost > 0.0 {
                    self.frosts.insert((plant, *height), lost);
                }
            }
        }
    }

    /// The share of its usual seeds that a plant of a column has made in the year.
    pub fn fruitful(&self, plant: Plant, (x, y): (i16, i16)) -> f32 {
        // Runners do without flowers.
        if self.frosts.is_empty() || plant.species().seeds == Seeds::Runners {
            return 1.0;
        }
        let spot = self.slot(x, y).and_then(|slot| self.spots.get(slot));
        let Some(Spot::Soil { level, .. }) = spot else {
            return 1.0;
        };
        let lost = self.frosts.get(&(plant, heights(*level)));
        1.0 - lost.copied().unwrap_or(0.0)
    }

    /// Lets some years pass.
    pub fn step(&mut self, years: i16) {
        self.now = self.now.saturating_add(years);
        let (now, years) = (f32::from(self.now), f32::from(years));
        let crowns = around(CROWN);
        let shade = self.shade(now, &around(ROOT));
        // Other luck each year.
        let turn = u16::from_le_bytes(self.now.to_le_bytes()).wrapping_mul(977);
        let anchor = self
            .anchor
            .with(self.anchor.seed ^ turn.wrapping_add(4_421));
        self.freeze();
        let wilds = self.wilds(anchor);
        let harm = Harm {
            blows: self.blows(&wilds, years),
            burnt: self.fires(&wilds, years),
        };
        let mut next = self.lives.clone();
        let mut falls = Vec::new();
        for (slot, (x, y)) in self.columns().enumerate() {
            let Some(Spot::Soil { site, trail, .. }) = self.spots.get(slot).copied() else {
                continue;
            };
            let Some(site) = self.site(site) else {
                continue;
            };
            let luck = Luck { anchor, x, y };
            let life = self.lives.get(slot).copied().flatten();
            let bank = self.banks.get(slot).copied().flatten();
            let full = shade.squares.get(self.square(x, y));
            let sun = self.year.light(self.faces.get(slot).copied().unwrap_or(0));
            let place = Place {
                ground: Ground {
                    site,
                    humus: self.humus.get(slot).copied().unwrap_or(Humus::BARE),
                    water: self
                        .year
                        .drink(self.lie(slot, site), site.near)
                        .clamp(0.4, 1.3),
                    under: bank.map_or(0.0, |turn| self.year.under(turn)),
                },
                light: sun * light(shade.dim.get(slot).copied().unwrap_or(0.0)),
                roots: shade.roots.get(slot).copied().unwrap_or_default(),
                full: full.copied().unwrap_or_default(),
                trail,
                burnt: harm.burnt.get(slot) == Some(&true),
            };
            let life = life.and_then(|life| {
                let light = if life.plant.tree() {
                    sun * light(self.over(luck, life.height(now), &shade, &crowns))
                } else {
                    place.light
                };
                match self.fate(life, luck, &(&place, light, &harm), (now, years)) {
                    Fate::Lives(life) => Some(life),
                    Fate::Gone => None,
                    Fate::Falls(way) => {
                        let species = life.plant.species();
                        falls.push(Fall {
                            place: (x, y),
                            plant: life.plant,
                            height: life.height(now),
                            wide: species.trunk(life.age(now)),
                            way,
                        });
                        None
                    }
                }
            });
            // Nothing finds soil below a trunk before its wood is soft.
            let log = self.logs.get(slot).copied().flatten();
            let fresh = log.is_some_and(|log| log.left > fallen::SOFT);
            let sown = if fresh {
                None
            } else {
                self.sown(luck, &place, life, (now, years))
            };
            if let Some(own) = next.get_mut(slot) {
                *own = sown.or(life);
            }
        }
        self.litter(&falls, years, &mut next);
        self.rot(now, years, &crowns);
        for (humus, burnt) in self.humus.iter_mut().zip(harm.burnt) {
            if burnt {
                humus.burn();
            }
        }
        self.lives = next;
        self.widen();
    }

    /// What becomes of a plant, with the light that it gets.
    fn fate(
        &self,
        life: Life,
        luck: Luck,
        (place, light, harm): &(&Place, f32, &Harm),
        (now, years): (f32, f32),
    ) -> Fate {
        let species = life.plant.species();
        let (tree, height) = (species.tree(), life.height(now));
        let ground = &place.ground;
        // Each tree falls a little aside.
        let [turn, rest, ..] = luck.bytes(167).map(f32::from);
        if tree && height > 9.0 {
            let (x, y) = (f32::from(luck.x), f32::from(luck.y));
            let blow = harm.blows.iter().find(|blow| {
                let (dx, dy) = (x - blow.x, y - blow.y);
                dx.mul_add(dx, dy * dy) < blow.reach * blow.reach
            });
            // Roots hold less well in ground full of water.
            let wet = self.year.air.soaked.max((ground.under / 10.0).min(1.0));
            let falls = blow.filter(|_| luck.share(155) < wet.mul_add(0.5, 0.6));
            if let Some(blow) = falls {
                return Fate::Falls(turned(blow.way, turn.mul_add(0.002, -0.25)));
            }
        }
        // A fire leaves the tallest trees, which have thick bark.
        if place.burnt && (!tree || height < 6.0 || luck.share(155) < 0.3) {
            return Fate::Gone;
        }
        let needs = Needs::of(species, ground, *light, place.roots);
        let spell = ground.drowned(species);
        let drowned = luck.share(163) < drowns(spell);
        if place.trail && tree {
            return Fate::Gone;
        }
        if drowned || self.dies(life, luck, needs, (now, years)) {
            // Many dead trees fall to pieces while they stand.
            return if tree && height > fallen::TALL && rest < 150.0 {
                Fate::Falls(turned((1.0, 0.0), turn * std::f32::consts::TAU / 256.0))
            } else {
                Fate::Gone
            };
        }
        let born = life
            .born
            .saturating_add(lost(life, luck, (needs, spell), (now, years)));
        // Short-lived plants stand for their children too.
        let born = if species.years < STAND {
            born.max(self.now.saturating_sub(species.years))
        } else {
            born
        };
        Fate::Lives(Life { born, ..life })
    }

    fn dies(&self, life: Life, luck: Luck, needs: Needs, (now, years): (f32, f32)) -> bool {
        // Each one has its own old age.
        let own = self.anchor.chance(luck.x, luck.y, 153).mul_add(0.6, 0.6);
        let span = f32::from(life.plant.species().years.max(STAND));
        if life.age(now) > span * own {
            return true;
        }
        let tree = life.plant.tree();
        let dark = (1.0 - needs.light) * if tree { 0.08 } else { 0.2 };
        let poor = (1.0 - needs.roots()) * 0.04;
        // Each year, a stand of short-lived plants has to start again from its seeds.
        let weak = if life.plant.species().years < STAND {
            0.05
        } else {
            0.0
        };
        luck.share(154) < (0.2 / span + weak + dark + poor) * years
    }

    /// How much the taller trees around shade a tree.
    fn over(&self, luck: Luck, height: f32, shade: &Shade, crowns: &[(i16, i16, f32)]) -> f32 {
        let mut dim = 0.0;
        for (dx, dy, far) in crowns {
            let slot = self.slot(luck.x.saturating_add(*dx), luck.y.saturating_add(*dy));
            let tree = slot.and_then(|s| shade.trees.get(s));
            if let Some((_, crown)) = tree.filter(|t| t.0 > height * 1.1) {
                dim += taken(*far, *crown);
            }
        }
        dim
    }

    /// The plant that comes up on a column, if any. Bushes cover herbs, and trees cover both.
    fn sown(
        &self,
        luck: Luck,
        place: &Place,
        life: Option<Life>,
        (now, years): (f32, f32),
    ) -> Option<Life> {
        let own = life.map_or(3, |life| rank(life.plant.species().layer()));
        for ((layer, births), full) in LAYERS.into_iter().zip(BIRTHS).zip(place.full) {
            let number = rank(layer);
            let room = place.ground.site.room(layer);
            if number >= own || room <= 0.0 || place.trail && layer == Layer::Tree {
                continue;
            }
            // Some come up in the shade of the others, and wait for a gap.
            let free = (1.25 - full / room).clamp(0.0, 1.0);
            let purpose = u8::try_from(number).unwrap_or(0).saturating_mul(20);
            let pick = luck.share(purpose.saturating_add(170));
            if pick >= births * room.min(1.0) * free * years {
                continue;
            }
            let found = self.seed(luck, place, (layer, now), purpose);
            if let Some(plant) = found {
                // It came up at some time during these years.
                let since = column(luck.share(156) * years).unwrap_or(0);
                return Some(Life {
                    plant,
                    born: self.now.saturating_sub(since),
                });
            }
        }
        None
    }

    /// A seed of a layer that falls on a column and takes root.
    fn seed(
        &self,
        luck: Luck,
        place: &Place,
        (layer, now): (Layer, f32),
        purpose: u8,
    ) -> Option<Plant> {
        // Where there is enough light, the plants that need more of it grow faster.
        let worth = |plant: Plant| {
            let fit = place.ground.site.fit(plant);
            if fit <= 0.0 {
                return 0.0;
            }
            let species = plant.species();
            let needs = Needs::of(species, &place.ground, place.light, place.roots);
            // A seed dries out in a thick layer of dead leaves before it finds the soil.
            let bed = place.ground.humus.leaves.mul_add(-species.smothered(), 1.0);
            // Young plants drown first.
            let air = 1.0 / place.ground.drowned(species).max(1.0).powi(2);
            let lit = if needs.light >= 1.0 {
                species.light + 0.15
            } else {
                0.004
            };
            fit * lit * 2.0 * needs.roots().mul_add(0.9, 0.1) * bed * air
        };
        // Most of the neighbors are of a few kinds.
        let mut known: Option<(Plant, f32)> = None;
        let mut found = [(None, 0.0_f32); 12];
        let mut slots = found.iter_mut();
        for draw in 0..DRAWS {
            let number = purpose.saturating_add(171).saturating_add(draw);
            // Most seeds fall close by.
            let [right, left, down, up] = luck.bytes(number).map(|v| i16::from(v.rem_euclid(7)));
            let (dx, dy) = (right.saturating_sub(left), down.saturating_sub(up));
            debug_assert!(dx.abs() <= FAR && dy.abs() <= FAR);
            let parent = (luck.x.saturating_add(dx), luck.y.saturating_add(dy));
            let Some(life) = self.get(parent.0, parent.1) else {
                continue;
            };
            let species = life.plant.species();
            let far = crate::mapgen::length(f32::from(dx), f32::from(dy));
            if species.layer() == layer
                && far <= species.seeds.reach()
                && species.ripe(life.age(now))
            {
                // The wind carries light seeds away from their parent, and not further than others.
                let (east, south) = self.year.air.breeze;
                let along = f32::from(dx).mul_add(east, f32::from(dy) * south) / far.max(1.0);
                let blown = if species.seeds == Seeds::Wind {
                    (along * -0.8).clamp(-0.9, 0.9) + 1.0
                } else {
                    1.0
                };
                if let Some(slot) = slots.next() {
                    let seeds = self.fruitful(life.plant, parent);
                    let same = known.filter(|(plant, _)| *plant == life.plant);
                    let worth = same.map_or_else(|| worth(life.plant), |(_, worth)| worth);
                    known = Some((life.plant, worth));
                    *slot = (Some(life.plant), worth * blown * seeds);
                }
            }
        }
        // Small seeds wait in the ground for years, those of trees do not.
        let few = if layer == Layer::Tree { 0.08 } else { 0.3 };
        for draw in [180_u8, 181] {
            let pick = luck.share(purpose.saturating_add(draw));
            if let Some((plant, slot)) = place.ground.site.draw(layer, pick).zip(slots.next()) {
                let stray = plant.species().seeds.stray();
                *slot = (Some(plant), worth(plant) * stray * few);
            }
        }
        // A flood leaves the seeds that the river has carried.
        for draw in [183_u8, 184] {
            let bytes = luck.bytes(purpose.saturating_add(draw));
            let sent = Some(bytes).filter(|_| place.ground.under > 0.0);
            let plant = sent.and_then(|bytes| self.afloat(luck, (layer, now), bytes));
            if let Some(((plant, seeds), slot)) = plant.zip(slots.next()) {
                *slot = (Some(plant), worth(plant) * seeds * 1.5);
            }
        }
        // Where a plant is common, so are the pests that feed on its seedlings. This leaves room for
        // the others.
        let crowd = found.map(|(plant, _)| {
            let same = found.iter().filter(|f| f.0 == plant).count();
            f32::from(u8::try_from(same).unwrap_or(1))
        });
        for (slot, same) in found.iter_mut().zip(crowd) {
            slot.1 /= same;
        }
        let all: f32 = found.iter().map(|f| f.1).sum();
        // Few seeds rarely make a plant.
        let mut pick = luck.share(purpose.saturating_add(182)) * all.max(0.7);
        found.into_iter().find_map(|(plant, worth)| {
            pick -= worth;
            plant.filter(|_| pick < 0.0)
        })
    }
}

impl Growth {
    /// A plant up the river whose seeds float to a bank, and how many of them it has made.
    fn afloat(
        &self,
        luck: Luck,
        (layer, now): (Layer, f32),
        [long, pick, ..]: [u8; 4],
    ) -> Option<(Plant, f32)> {
        let long = long.rem_euclid(AFLOAT.saturating_sub(2)).saturating_add(3);
        let (x, y) = self.upstream((luck.x, luck.y), long)?;
        let sends = |(x, y, _): (i16, i16, f32)| {
            let life = self.get(x, y)?;
            let species = life.plant.species();
            let sends = species.seeds == Seeds::Water && species.layer() == layer;
            (sends && species.ripe(life.age(now))).then_some(life.plant)
        };
        let mut found: Vec<_> = crate::mapgen::disk(x, y, SHORE)
            .filter_map(|at| Some(((at.0, at.1), sends(at)?)))
            .collect();
        if found.is_empty() {
            return None;
        }
        // Another river may run close by, behind a ridge.
        let bed = self.bed((x, y));
        found.retain(|(at, _)| {
            let water = self.water_by(*at, SHORE);
            water.is_some_and(|water| bed.contains(&water))
        });
        let pick = usize::from(pick).checked_rem(found.len())?;
        let (at, plant) = found.get(pick)?;
        Some((*plant, self.fruitful(*plant, *at)))
    }

    /// The closest running water to a column.
    fn water_by(&self, (x, y): (i16, i16), reach: i16) -> Option<(i16, i16)> {
        crate::mapgen::disk(x, y, reach)
            .filter(|(u, v, _)| self.stream((*u, *v)).is_some())
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(u, v, _)| (u, v))
    }

    /// The water of the same river around a part of its bed.
    fn bed(&self, from: (i16, i16)) -> Vec<(i16, i16)> {
        // Each column of the square around it, row by row. Plants ask for this very often.
        const MOST: i16 = SHORE.saturating_mul(2);
        const WIDE: usize = 17;
        const { assert!(MOST == 8, "the square reaches this far on both sides") };
        let mut seen = [[false; WIDE]; WIDE];
        let mut mark = |(x, y): (i16, i16)| {
            let along = |v: i16, from: i16| {
                let v = v.saturating_sub(from).saturating_add(MOST);
                usize::try_from(v).ok()
            };
            let row = along(y, from.1).and_then(|row| seen.get_mut(row));
            let own = row.and_then(|row| row.get_mut(along(x, from.0)?));
            own.is_some_and(|own| !std::mem::replace(own, true))
        };
        mark(from);
        let mut bed = vec![from];
        let mut open = bed.clone();
        while let Some((x, y)) = open.pop() {
            for (u, v, _) in crate::mapgen::disk(x, y, 1) {
                if self.stream((u, v)).is_some() && mark((u, v)) {
                    bed.push((u, v));
                    open.push((u, v));
                }
            }
        }
        bed
    }

    /// The water some columns up the river from a bank. It only follows the bed, so that no hill is
    /// ever crossed.
    fn upstream(&self, (x, y): (i16, i16), long: u8) -> Option<(i16, i16)> {
        let mut at = self.water_by((x, y), SHORE)?;
        let mut exact = (f32::from(at.0), f32::from(at.1));
        for _ in 0..long {
            let (east, south) = self.stream(at)?;
            let force = length(east, south).max(1e-3);
            exact = (exact.0 - east / force, exact.1 - south / force);
            let near = (column(exact.0.round())?, column(exact.1.round())?);
            let next = self.water_by(near, 1)?;
            if next != near {
                exact = (f32::from(next.0), f32::from(next.1));
            }
            at = next;
        }
        Some(at)
    }
}

/// What a column offers to the seeds that fall there.
struct Place<'a> {
    ground: Ground<'a>,
    light: f32,
    /// The water and the food that the roots of the others take.
    roots: (f32, f32),
    /// How much of the square around each layer covers.
    full: [f32; 3],
    trail: bool,
    burnt: bool,
}

/// Years of growth that a tree or a bush loses when it lacks something. It stays small meanwhile,
/// and grows on once there is a gap.
fn lost(life: Life, luck: Luck, (needs, spell): (Needs, f32), (now, years): (f32, f32)) -> i16 {
    let species = life.plant.species();
    if species.layer() == Layer::Herb || life.age(now) >= species.grown() {
        return 0;
    }
    // A long flood costs a part of one year, and not of all those of the step.
    let flood = (spell - 0.5).clamp(0.0, 1.0);
    let lost = (1.0 - needs.speed()).mul_add(years, flood);
    column((lost + luck.share(157)).floor().min(years)).unwrap_or(0)
}
