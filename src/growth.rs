//! How plants live next to each other: they sow, grow up, take each other's light, age and die. One
//! step stands for some years. What happens to a column only depends on those close to it and on
//! its place on the planet, so that two pieces of ground that overlap agree about the plants there.

use crate::{
    mapgen::{Anchor, column},
    plants::{Layer, Plant},
};
use std::sync::Arc;

/// Years that the plants live through in a year of the game. Nobody would see a tree grow otherwise.
pub const PACE: i16 = 5;
/// Columns along a square that shares its water.
const SQUARE: i16 = 8;
const SQUARE_AREA: f32 = 64.0;
/// Columns along a square in which a storm or a fire may strike.
const WILD: i16 = 40;
/// The furthest that seeds fall and that crowns reach, in columns.
const FAR: i16 = 6;
const CROWN: i16 = 4;
/// Height in meters from which a tree blocks the way.
pub const TRUNK: f32 = 2.5;
/// New plants of each layer in a year, for each free column.
const BIRTHS: [f32; 3] = [0.03, 0.03, 0.2];
/// Close columns that may send a seed.
const DRAWS: u8 = 8;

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
    /// Whether it burns in the dry season.
    burns: bool,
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
    pub fn new(found: [Vec<(Plant, f32)>; 3], room: [f32; 3], burns: bool) -> Self {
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
            burns,
        }
    }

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
    /// Ground of a kind, by its number in the list. A way that is often walked stays free of trees.
    Soil { site: u32, trail: bool },
}

/// The plants of a square piece of ground.
pub struct Growth {
    /// First column and first row, and columns along a side.
    low: i16,
    side: i16,
    anchor: Anchor,
    /// The year, counted from the start of the game.
    now: i16,
    spots: Vec<Spot>,
    lives: Vec<Option<Life>>,
    sites: Vec<Arc<Vec<Site>>>,
    /// Number of the first kind of place in each of these lists.
    firsts: Vec<u32>,
}

/// What a storm or a fire strikes.
struct Blow {
    x: f32,
    y: f32,
    reach: f32,
}

/// What the trees do to the light and the water around them.
struct Shade {
    /// Height and crown of the tree of a column.
    trees: Vec<(f32, f32)>,
    dim: Vec<f32>,
    /// How much of each square the layers cover.
    squares: Vec<[f32; 3]>,
}

/// Random numbers that belong to a column in a year.
#[derive(Clone, Copy)]
struct Luck {
    anchor: Anchor,
    x: i16,
    y: i16,
}

impl Luck {
    fn share(self, purpose: u8) -> f32 {
        self.anchor.chance(self.x, self.y, purpose)
    }

    fn bytes(self, purpose: u8) -> [u8; 4] {
        self.anchor.roll(self.x, self.y, purpose).to_le_bytes()
    }
}

/// Light that is left under crowns.
fn light(dim: f32) -> f32 {
    1.0 / dim.mul_add(2.0, 1.0)
}

/// How much light a crown takes at a distance from its trunk.
fn taken(far: f32, crown: f32) -> f32 {
    let share = far / (crown + 0.7);
    share.mul_add(-share, 1.0).max(0.0) * 0.8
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
            spots: vec![Spot::Barred; area],
            lives: vec![None; area],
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
    }

    fn shade(&self, now: f32, crowns: &[(i16, i16, f32)]) -> Shade {
        let wide = self.squares_along();
        let mut shade = Shade {
            trees: vec![(0.0, 0.0); self.lives.len()],
            dim: vec![0.0; self.lives.len()],
            squares: vec![[0.0; 3]; wide.saturating_mul(wide)],
        };
        for ((x, y), life) in self.columns().zip(&self.lives) {
            let Some(life) = life else {
                continue;
            };
            let species = life.plant.species();
            let layer = species.layer();
            let mut part = 1.0;
            if layer == Layer::Tree {
                let height = life.height(now);
                let crown = species.crown(height);
                part = (crown * crown).mul_add(std::f32::consts::PI, 0.2);
                if let Some(slot) = self.slot(x, y).and_then(|s| shade.trees.get_mut(s)) {
                    *slot = (height, crown);
                }
                for (dx, dy, far) in crowns.iter().filter(|c| c.2 < crown + 0.7) {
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

    /// The storms and the fires of some years.
    fn blows(&self, anchor: Anchor, years: f32) -> Vec<Blow> {
        let start = |from: i32| {
            let first = from.saturating_add(i32::from(self.low));
            let back = i16::try_from(first.rem_euclid(i32::from(WILD))).unwrap_or(0);
            self.low.saturating_sub(back).saturating_sub(WILD)
        };
        let count = self.side.div_euclid(WILD).saturating_add(3);
        let corner = |from: i32, n: i16| start(from).saturating_add(n.saturating_mul(WILD));
        let mut blows = Vec::new();
        for (row, line) in (0..count).flat_map(|row| (0..count).map(move |line| (row, line))) {
            let luck = Luck {
                anchor,
                x: corner(anchor.east, line),
                y: corner(anchor.south, row),
            };
            if luck.share(160) < years / 180.0 {
                let [a, b, c, _] = luck.bytes(161).map(f32::from);
                blows.push(Blow {
                    x: a.mul_add(0.156, f32::from(luck.x)),
                    y: b.mul_add(0.156, f32::from(luck.y)),
                    reach: c.mul_add(0.03, 3.5),
                });
            }
        }
        blows
    }

    /// Lets some years pass.
    pub fn step(&mut self, years: i16) {
        self.now = self.now.saturating_add(years);
        let (now, years) = (f32::from(self.now), f32::from(years));
        let crowns = around(CROWN);
        let shade = self.shade(now, &crowns);
        // Other luck each year.
        let turn = u16::from_le_bytes(self.now.to_le_bytes()).wrapping_mul(977);
        let anchor = self
            .anchor
            .with(self.anchor.seed ^ turn.wrapping_add(4_421));
        let blows = self.blows(anchor, years);
        let mut next = self.lives.clone();
        for (slot, (x, y)) in self.columns().enumerate() {
            let Some(Spot::Soil { site, trail }) = self.spots.get(slot).copied() else {
                continue;
            };
            let Some(site) = self.site(site) else {
                continue;
            };
            let luck = Luck { anchor, x, y };
            let life = self.lives.get(slot).copied().flatten();
            let dim = shade.dim.get(slot).copied().unwrap_or(0.0);
            let full = shade.squares.get(self.square(x, y));
            let full = full.copied().unwrap_or_default();
            let struck = blows.iter().any(|blow| {
                let (dx, dy) = (f32::from(x) - blow.x, f32::from(y) - blow.y);
                dx.mul_add(dx, dy * dy) < blow.reach * blow.reach
            });
            let life = life.filter(|life| {
                let place = Place {
                    site,
                    shade: &shade,
                    crowns: &crowns,
                    dim,
                    crowded: full.first().copied().unwrap_or(0.0),
                    struck,
                    trail,
                };
                !self.dies(*life, luck, &place, (now, years))
            });
            let sown = self.sown(luck, site, life, (dim, full, trail), (now, years));
            if let Some(own) = next.get_mut(slot) {
                *own = sown.or(life);
            }
        }
        self.lives = next;
    }

    fn dies(&self, life: Life, luck: Luck, place: &Place, (now, years): (f32, f32)) -> bool {
        let species = life.plant.species();
        let (age, height) = (life.age(now), life.height(now));
        let tree = species.layer() == Layer::Tree;
        // Each one has its own old age.
        let own = self.anchor.chance(luck.x, luck.y, 153).mul_add(0.6, 0.6);
        let span = f32::from(species.years);
        if age > span * own || tree && place.trail {
            return true;
        }
        if place.struck {
            let falls = if place.site.burns {
                // A fire leaves the tallest trees, which have thick bark.
                !tree || height < 6.0 || luck.share(155) < 0.3
            } else {
                tree && height > 9.0 && luck.share(155) < 0.85
            };
            if falls {
                return true;
            }
        }
        let dim = if tree {
            self.over(luck, height, place)
        } else {
            place.dim
        };
        let dark = (1.0 - light(dim) / species.light.max(0.01)).max(0.0);
        let mut risk = dark.mul_add(if tree { 0.08 } else { 0.2 }, 0.2 / span);
        let room = place.site.room(Layer::Tree);
        if tree && place.crowded > room.mul_add(1.3, 0.1) {
            // Too little water for all of them.
            risk += 0.02;
        }
        luck.share(154) < risk * years
    }

    /// How much the taller trees around shade a tree.
    fn over(&self, luck: Luck, height: f32, place: &Place) -> f32 {
        let mut dim = 0.0;
        for (dx, dy, far) in place.crowns {
            let slot = self.slot(luck.x.saturating_add(*dx), luck.y.saturating_add(*dy));
            let tree = slot.and_then(|s| place.shade.trees.get(s));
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
        site: &Site,
        life: Option<Life>,
        (dim, full, trail): (f32, [f32; 3], bool),
        (now, years): (f32, f32),
    ) -> Option<Life> {
        let own = life.map_or(3, |life| rank(life.plant.species().layer()));
        for ((layer, births), full) in LAYERS.into_iter().zip(BIRTHS).zip(full) {
            let number = rank(layer);
            let room = site.room(layer);
            if number >= own || room <= 0.0 || trail && layer == Layer::Tree {
                continue;
            }
            // Some come up in the shade of the others, and wait for a gap.
            let free = (1.25 - full / room).clamp(0.0, 1.0);
            let purpose = u8::try_from(number).unwrap_or(0).saturating_mul(20);
            let pick = luck.share(purpose.saturating_add(170));
            if pick >= births * room.min(1.0) * free * years {
                continue;
            }
            let found = self.seed(luck, site, layer, (light(dim), now), purpose);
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
        site: &Site,
        layer: Layer,
        (light, now): (f32, f32),
        purpose: u8,
    ) -> Option<Plant> {
        // Where there is enough light, the plants that need more of it grow faster.
        let worth = |plant: Plant| {
            let need = plant.species().light;
            let lit = if light >= need { need + 0.15 } else { 0.004 };
            site.fit(plant) * lit * 2.0
        };
        let mut found = [(None, 0.0_f32); 10];
        let mut slots = found.iter_mut();
        for draw in 0..DRAWS {
            let number = purpose.saturating_add(171).saturating_add(draw);
            // Most seeds fall close by.
            let [right, left, down, up] = luck.bytes(number).map(|v| i16::from(v.rem_euclid(7)));
            let (dx, dy) = (right.saturating_sub(left), down.saturating_sub(up));
            debug_assert!(dx.abs() <= FAR && dy.abs() <= FAR);
            let life = self.get(luck.x.saturating_add(dx), luck.y.saturating_add(dy));
            let Some(life) = life else {
                continue;
            };
            let species = life.plant.species();
            let far = crate::mapgen::length(f32::from(dx), f32::from(dy));
            if species.layer() == layer
                && far <= species.seeds.reach()
                && species.ripe(life.age(now))
            {
                if let Some(slot) = slots.next() {
                    *slot = (Some(life.plant), worth(life.plant));
                }
            }
        }
        // Small seeds wait in the ground for years, those of trees do not.
        let few = if layer == Layer::Tree { 0.08 } else { 0.3 };
        for draw in [180_u8, 181] {
            let pick = luck.share(purpose.saturating_add(draw));
            if let Some((plant, slot)) = site.draw(layer, pick).zip(slots.next()) {
                let stray = plant.species().seeds.stray();
                *slot = (Some(plant), worth(plant) * stray * few);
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

/// What decides whether a plant lives on.
struct Place<'a> {
    site: &'a Site,
    shade: &'a Shade,
    crowns: &'a [(i16, i16, f32)],
    dim: f32,
    /// How much of the square the crowns cover.
    crowded: f32,
    struck: bool,
    trail: bool,
}
