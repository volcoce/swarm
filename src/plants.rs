//! What a plant is, where it can live, and how it follows the seasons.

use crate::{
    flora::SPECIES,
    mapgen::Year,
    region::{Region, Salt},
    sky::Band,
};

/// What a plant looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    /// Trees with a round crown, on a trunk, on a white trunk, very tall, narrow, flat or hanging.
    Round,
    Birch,
    Giant,
    Column,
    Umbrella,
    Weeping,
    Eucalypt,
    Baobab,
    /// Trees with needles.
    Cone,
    Pine,
    /// Trees with leaves at the top only.
    Palm,
    Fronds,
    Joshua,
    /// A tree that stands on its roots in the tide.
    Stilts,
    /// Tall plants without leaves, or with many stems.
    Candelabra,
    Cane,
    /// Low plants that can be stepped over.
    Bush,
    Heath,
    Pads,
    Globe,
    Rosette,
    Fern,
    Flower,
    Mushroom,
    Moss,
    Tuft,
    Reed,
    /// Stalks with ears, and stems that creep or climb.
    Grain,
    Vine,
}

/// The three heights of the plants of a place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Layer {
    Tree,
    Bush,
    Herb,
}

/// The kinds of places where plants live.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Home {
    Leafy,
    Conifer,
    Taiga,
    Tundra,
    Alpine,
    /// Tropical forests: with needles, with a dry season, and always wet.
    TropPine,
    DryWoods,
    Rain,
    Grass,
    Savanna,
    Scrub,
    Dunes,
    Stony,
    Beach,
    /// Next to fresh water, whatever the biome.
    Bank,
    Marsh,
    Swamp,
    /// Salt marshes, and mud that the tide covers.
    Salt,
    Tide,
}

/// When a plant loses its leaves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sheds {
    Never,
    Winter,
    Drought,
}

/// How the seeds of a plant travel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seeds {
    /// Light ones, that fly.
    Wind,
    /// In fruit and nuts that birds and other beasts carry away.
    Beasts,
    /// Heavy ones, that drop at the foot of the plant.
    Fall,
    /// New stems that rise from its roots.
    Runners,
    /// Along the rivers and the coasts.
    Water,
}

impl Seeds {
    /// Columns that most of them cross at most.
    pub const fn reach(self) -> f32 {
        match self {
            Self::Wind | Self::Water => 7.0,
            Self::Beasts => 6.5,
            Self::Fall => 5.0,
            Self::Runners => 3.0,
        }
    }

    /// How many of them come from far beyond.
    pub const fn stray(self) -> f32 {
        match self {
            Self::Wind => 1.0,
            Self::Beasts | Self::Water => 0.5,
            Self::Fall | Self::Runners => 0.05,
        }
    }
}

/// The parts of the world where plants evolved apart from each other, one bit for each.
pub mod lands {
    pub const NORTH: u8 = 1;
    pub const SOUTH: u8 = 2;
    pub const EURASIA: u8 = 4;
    pub const AFRICA: u8 = 8;
    pub const INDIES: u8 = 16;
    pub const OCEANIA: u8 = 32;
    pub const ALL: u8 = 63;
    pub const EACH: [u8; 6] = [NORTH, SOUTH, EURASIA, AFRICA, INDIES, OCEANIA];
}

/// How much a plant of another part of the world is worth. It only counts where no other can live.
const STRANGER: f32 = 0.003;

/// Something that a plant only shows for some months. They are those of the northern half.
#[derive(Clone, Copy, Debug)]
struct Months {
    from: u8,
    to: u8,
    color: u32,
}

/// Width in meters from which a trunk fills two columns by two.
const BROAD: f32 = 2.6;

/// A kind of plant.
#[derive(Debug)]
pub struct Species {
    name: &'static str,
    pub form: Form,
    homes: &'static [Home],
    /// The temperature of the coldest and of the warmest month.
    cold: (f32, f32),
    heat: (f32, f32),
    /// The water that falls, for each part that dries.
    wet: (f32, f32),
    /// How common it is where all suits it.
    share: f32,
    /// Its height in meters once it is grown, and the years that it may live.
    high: f32,
    pub years: i16,
    /// The width of the trunk of an old one in meters. Without it, it follows from the height.
    girth: f32,
    /// The share of the daylight that it needs.
    pub light: f32,
    pub seeds: Seeds,
    /// Where it comes from.
    lands: u8,
    /// The acidity of the soil (pH) that it stands at all, the span that suits it best, and again the
    /// one that it stands.
    soil: [f32; 4],
    /// The acidity toward which its dead leaves and its roots push the soil, and how thick the leaves
    /// lie there, from 0 where worms take them at once to 1.
    pub litter: (f32, f32),
    /// Days that its roots stand under water while it grows, before it suffers.
    pub soak: f32,
    pub leaf: u32,
    sheds: Sheds,
    /// The color of its leaves before they fall.
    autumn: Option<u32>,
    bloom: Option<Months>,
    fruit: Option<Months>,
    /// The months when it comes out of the ground.
    out: Option<(u8, u8)>,
    /// The color of the head of a reed.
    pub head: Option<u32>,
    food: bool,
    /// Whether it leaves food in the soil, as beans and alders do with that of the air.
    pub feeds: bool,
}

impl Species {
    pub const fn new(name: &'static str, form: Form, homes: &'static [Home], leaf: u32) -> Self {
        Self {
            name,
            form,
            homes,
            cold: (0.0, 0.0),
            heat: (0.0, 0.0),
            wet: (0.0, 0.0),
            share: 1.0,
            high: 1.0,
            years: 10,
            girth: 0.0,
            light: 0.3,
            seeds: Seeds::Wind,
            lands: lands::ALL,
            soil: [4.5, 5.5, 7.0, 8.0],
            litter: (5.8, 0.2),
            soak: 14.0,
            leaf,
            sheds: Sheds::Never,
            autumn: None,
            bloom: None,
            fruit: None,
            out: None,
            head: None,
            food: false,
            feeds: false,
        }
    }

    pub const fn climate(self, cold: (f32, f32), heat: (f32, f32), wet: (f32, f32)) -> Self {
        Self {
            cold,
            heat,
            wet,
            ..self
        }
    }

    pub const fn common(self, share: f32) -> Self {
        Self { share, ..self }
    }

    /// Its height, the years that it may live and the light that it needs.
    pub const fn grows(self, high: f32, years: i16, light: f32) -> Self {
        Self {
            high,
            years,
            light,
            ..self
        }
    }

    /// The width in meters of the trunk of an old one.
    pub const fn stout(self, girth: f32) -> Self {
        Self { girth, ..self }
    }

    pub const fn sows(self, seeds: Seeds) -> Self {
        Self { seeds, ..self }
    }

    pub const fn native(self, lands: u8) -> Self {
        Self { lands, ..self }
    }

    /// The acidity that it stands and the one that it likes, from sour to limy.
    pub const fn soil(self, soil: [f32; 4]) -> Self {
        Self { soil, ..self }
    }

    /// The acidity that it brings to the soil, and how thick its dead leaves lie.
    pub const fn litter(self, acidity: f32, thick: f32) -> Self {
        Self {
            litter: (acidity, thick),
            ..self
        }
    }

    /// Days under water that it stands while it grows.
    pub const fn soak(self, soak: f32) -> Self {
        Self { soak, ..self }
    }

    /// How well it does in a soil of some acidity, from 0 to 1.
    pub fn suits(&self, acidity: f32) -> f32 {
        let [least, from, to, most] = self.soil;
        // It still lives at the ends of its span, and fades quickly beyond.
        let side = |near: f32, end: f32| {
            let part = (acidity - near) / (end - near);
            if part <= 1.0 {
                part.max(0.0).mul_add(-0.65, 1.0)
            } else {
                let beyond = (acidity - end).abs() * 2.5;
                0.35 / beyond.mul_add(beyond, 1.0)
            }
        };
        side(from, least).min(side(to, most))
    }

    /// Whether it lives where the water is salt.
    pub fn briny(&self) -> bool {
        let salt = |home: &Home| matches!(home, Home::Salt | Home::Tide | Home::Beach);
        self.homes.iter().any(salt)
    }

    /// The date on which it starts to flower, and for how much of the year. There is none for the
    /// kinds whose flowers do not mind a frost, or that nobody would see.
    pub fn flowers(&self) -> Option<(f32, f32)> {
        let Months { from, to, .. } = self.bloom?;
        // The flowers of needle trees and of those that open in winter are made for the cold.
        let hardy = matches!(self.form, Form::Cone | Form::Pine | Form::Mushroom) || from <= 2;
        let start = (f32::from(from) - 0.75) / 12.0;
        let long = f32::from(to) - f32::from(from) + 0.8;
        let long = if to < from { long + 12.0 } else { long };
        (!hardy).then_some((start, long / 12.0))
    }

    /// The share of its seeds that a thick layer of dead leaves keeps from the soil. The root of a
    /// nut goes through it, and mosses, mushrooms, ferns and heaths live in it.
    pub const fn smothered(&self) -> f32 {
        match (self.form, self.seeds) {
            (Form::Moss | Form::Mushroom | Form::Fern | Form::Heath, _) => 0.0,
            (_, Seeds::Fall | Seeds::Runners) => 0.2,
            (_, Seeds::Beasts) => 0.45,
            _ => 0.75,
        }
    }

    pub const fn sheds(self, sheds: Sheds) -> Self {
        Self { sheds, ..self }
    }

    pub const fn autumn(self, color: u32) -> Self {
        Self {
            autumn: Some(color),
            ..self
        }
    }

    pub const fn blooms(self, from: u8, to: u8, color: u32) -> Self {
        Self {
            bloom: Some(Months { from, to, color }),
            ..self
        }
    }

    pub const fn fruits(self, from: u8, to: u8, color: u32) -> Self {
        Self {
            fruit: Some(Months { from, to, color }),
            ..self
        }
    }

    pub const fn appears(self, from: u8, to: u8) -> Self {
        Self {
            out: Some((from, to)),
            ..self
        }
    }

    pub const fn heads(self, color: u32) -> Self {
        Self {
            head: Some(color),
            ..self
        }
    }

    pub const fn food(self) -> Self {
        Self { food: true, ..self }
    }

    pub const fn feeds(self) -> Self {
        Self {
            feeds: true,
            ..self
        }
    }

    /// How much water it takes, around 1. Those of dry lands save it.
    pub fn thirst(&self) -> f32 {
        self.wet.0.clamp(0.15, 2.0).sqrt()
    }

    /// How much food it takes from the soil, around 1. Those that grow fast need more, and those of
    /// sour soils make do with less.
    pub fn hunger(&self) -> f32 {
        let speed = match self.layer() {
            Layer::Tree => (self.high / self.grown() * 1.2).sqrt().clamp(0.5, 1.4),
            _ if self.years <= 2 => 1.2,
            _ => 0.8,
        };
        let [_, _, best, _] = self.soil;
        speed * if best < 6.0 { 0.75 } else { 1.0 }
    }

    pub const fn layer(&self) -> Layer {
        match self.form {
            Form::Bush | Form::Heath | Form::Pads => Layer::Bush,
            Form::Globe
            | Form::Rosette
            | Form::Fern
            | Form::Flower
            | Form::Mushroom
            | Form::Moss
            | Form::Tuft
            | Form::Reed
            | Form::Grain
            | Form::Vine => Layer::Herb,
            _ => Layer::Tree,
        }
    }

    pub fn tree(&self) -> bool {
        self.layer() == Layer::Tree
    }

    /// Years until it stops growing.
    pub fn grown(&self) -> f32 {
        (f32::from(self.years) * 0.3).clamp(1.0, 90.0)
    }

    /// Height in meters after some years. It grows fast at first.
    pub fn height(&self, age: f32) -> f32 {
        let left = 1.0 - (age / self.grown()).clamp(0.0, 1.0);
        (left.mul_add(-left, 1.0) * self.high).max((self.high * 0.1).min(0.3))
    }

    /// Width of the trunk of a tree in meters after some years. It goes on long after the tree has
    /// reached its height.
    pub fn trunk(&self, age: f32) -> f32 {
        let full = if self.girth > 0.0 {
            self.girth
        } else {
            self.high * 0.025
        };
        let part = age / (f32::from(self.years) * 0.4).max(1.0);
        full * part.clamp(0.0, 1.0).sqrt()
    }

    /// Whether its trunk needs two columns by two after some years.
    pub fn broad(&self, age: f32) -> bool {
        self.tree() && self.trunk(age) >= BROAD
    }

    /// Whether it is old enough to bear seeds.
    pub fn ripe(&self, age: f32) -> bool {
        age >= self.grown() * 0.3
    }

    /// Columns from the trunk of a tree of some height to the edge of its crown.
    pub fn crown(&self, height: f32) -> f32 {
        let share = match self.form {
            Form::Umbrella => 0.15,
            Form::Weeping => 0.11,
            Form::Round | Form::Fronds => 0.1,
            Form::Baobab => 0.09,
            Form::Joshua | Form::Stilts | Form::Giant => 0.07,
            Form::Birch | Form::Eucalypt | Form::Palm | Form::Cane => 0.06,
            Form::Pine => 0.065,
            Form::Cone => 0.055,
            _ => 0.025,
        };
        (height * share).min(4.0)
    }

    /// How well the climate suits it, from almost 0 to its usual share.
    fn thrives(&self, year: &Year) -> f32 {
        let fit = |value: f32, (low, high): (f32, f32), soft: f32| {
            let half = (high - low) * 0.5;
            let off = (value - low - half).abs();
            let beyond = (off - half).max(0.0) / soft;
            let inside = (off / half.max(0.01)).min(1.0);
            let kept = beyond.mul_add(beyond, 1.0);
            (inside * inside).mul_add(-0.5, 1.0) / (kept * kept)
        };
        self.share
            // Most plants of the tropics die in the first frost.
            * fit(
                year.coldest(),
                self.cold,
                if year.coldest() < self.cold.0 { 1.4 } else { 2.5 },
            )
            * fit(year.warmest(), self.heat, 2.0)
            * fit(moisture(year), self.wet, self.wet.0.mul_add(0.15, 0.06))
    }
}

/// The rain of a year for the water that would dry in it. It is 1 between a steppe and a forest.
pub fn moisture(year: &Year) -> f32 {
    (year.rain() / year.warmth.mul_add(20.0, 200.0).max(140.0)).min(8.5)
}

/// What a place offers to the plants.
#[derive(Clone, Copy, Debug)]
pub struct Habitat<'a> {
    pub year: Year,
    pub homes: &'a [Home],
    /// The parts of the world whose plants have reached it.
    pub lands: u8,
    /// The acidity of its soil (pH) before any plant has changed it.
    pub acidity: f32,
}

/// A plant, by its place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Plant(u16);

const FIRST: &Species = {
    let [first, ..] = &SPECIES;
    first
};

impl Plant {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..=u16::MAX)
            .take_while(|n| usize::from(*n) < SPECIES.len())
            .map(Self)
    }

    #[cfg(test)]
    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|p| p.name() == name)
    }

    pub const fn number(self) -> u16 {
        self.0
    }

    pub fn species(self) -> &'static Species {
        SPECIES.get(usize::from(self.0)).unwrap_or(FIRST)
    }

    pub fn name(self) -> &'static str {
        self.species().name
    }

    pub fn tree(self) -> bool {
        self.species().layer() == Layer::Tree
    }

    /// Whether it gives wood.
    pub fn wood(self) -> bool {
        self.tree()
            && !matches!(
                self.species().form,
                Form::Candelabra | Form::Joshua | Form::Fronds | Form::Cane | Form::Stilts
            )
    }

    /// Whether somebody lost in the wild can eat from it.
    pub fn food(self) -> bool {
        self.species().food
    }

    /// The plants of a layer that suit a place, with their shares. There is always one.
    pub fn suited(place: &Habitat, fits: impl Fn(Self) -> bool) -> Vec<(Self, f32)> {
        let mut found: Vec<_> = Self::all()
            .filter(|p| fits(*p))
            .filter(|p| p.species().homes.iter().any(|h| place.homes.contains(h)))
            .map(|p| {
                let species = p.species();
                let native = if species.lands & place.lands == 0 {
                    STRANGER
                } else {
                    1.0
                };
                // The plants change the soil a little, so those for which it may become right count.
                let soil = [-0.7, 0.0, 0.4]
                    .map(|change| species.suits(place.acidity + change))
                    .into_iter()
                    .fold(0.0, f32::max);
                (p, species.thrives(&place.year) * native * soil)
            })
            .collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        // A plant far from its climate only grows where nothing else does.
        let best = found.first().map_or(0.0, |f| f.1);
        found.retain(|(_, share)| *share >= best * 0.08);
        found
    }

    pub fn look(self, band: &Band, date: f32, luck: f32) -> Look {
        let species = self.species();
        let (gone, turned) = match species.sheds {
            Sheds::Never => (0.0, 0.0),
            Sheds::Winter => (1.0 - band.leaf, band.gold),
            Sheds::Drought => (
                1.0 - band.leaf.min(band.sap),
                (1.0 - band.sap).max(band.gold),
            ),
        };
        let herb = species.layer() == Layer::Herb;
        let alive = band.mild > 2.5;
        let shown = |months: &Months| within(date, months.from, months.to, luck);
        // Flowers of the open ground need the grass to be green too.
        let watered = !herb || !band.withered();
        let bloom = species.bloom.filter(|m| alive && watered && shown(m));
        let fruit = species.fruit.filter(|m| band.mild > -2.0 && shown(m));
        // Each one has its own days.
        let own = |share: f32| share.mul_add(1.6, -(luck * 0.6)).clamp(0.0, 1.0);
        let evergreen = species.sheds == Sheds::Never;
        Look {
            leaf: species.leaf,
            bare: gone > luck.mul_add(-0.5, 0.8),
            turned: match species.autumn {
                Some(color) => {
                    let share = if evergreen { band.gold } else { turned };
                    (color, own(share) * 0.9)
                }
                None if evergreen => (0, 0.0),
                None => (0xc8_a8_50, own(turned) * 0.8),
            },
            fresh: if evergreen { 0.0 } else { band.fresh },
            faded: if herb || species.form == Form::Heath {
                band.faded()
            } else {
                0.0
            },
            chill: band.chill(),
            bloom: bloom.map(|m| m.color),
            fruit: fruit.map(|m| m.color),
            nipped: false,
            hidden: species
                .out
                .is_some_and(|(from, to)| !alive || !within(date, from, to, luck)),
        }
    }
}

/// Whether a date falls between two months. Not all plants of a kind start on the same day.
fn within(date: f32, from: u8, to: u8, luck: f32) -> bool {
    let start = luck.mul_add(0.5, f32::from(from) - 1.0) / 12.0;
    let length = f32::from(to) - f32::from(from) + 0.8;
    let length = if to < from { length + 12.0 } else { length };
    (date - start).rem_euclid(1.0) < length / 12.0
}

/// How a plant stands on a day.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub leaf: u32,
    pub bare: bool,
    /// The color of the leaves that are about to fall, and how far they have turned.
    pub turned: (u32, f32),
    /// How new the leaves are.
    pub fresh: f32,
    /// How dry the plant is, and how much of it is because of the cold.
    pub faded: f32,
    pub chill: f32,
    pub bloom: Option<u32>,
    pub fruit: Option<u32>,
    /// Whether a frost has taken the fruit that it would bear now.
    pub nipped: bool,
    /// Whether it waits underground.
    pub hidden: bool,
}

impl Look {
    /// A few words about the season of the plant.
    pub const fn words(&self) -> &'static str {
        if self.hidden {
            ", underground"
        } else if self.fruit.is_some() {
            ", in fruit"
        } else if self.bloom.is_some() {
            ", in bloom"
        } else if self.nipped {
            ", fruit lost to a frost"
        } else if self.bare {
            ", without leaves"
        } else {
            ""
        }
    }
}

/// Where the plants of a biome come from.
pub const fn homes(region: Region) -> &'static [Home] {
    match region {
        Region::Mountain | Region::Snow => &[Home::Alpine],
        Region::Glacier | Region::Lake(..) | Region::Ocean(_) => &[],
        Region::Tundra => &[Home::Tundra],
        Region::Taiga => &[Home::Taiga],
        Region::Conifers(crate::region::Zone::Temperate) => &[Home::Conifer],
        Region::Conifers(crate::region::Zone::Tropical) => &[Home::TropPine],
        Region::Broadleaf => &[Home::Leafy],
        Region::DryBroadleaf => &[Home::DryWoods],
        Region::MoistBroadleaf => &[Home::Rain],
        Region::Grassland(_) => &[Home::Grass],
        Region::Savanna(_) => &[Home::Savanna],
        Region::Shrubland(_) => &[Home::Scrub],
        Region::Marsh(_, Salt::Salty) => &[Home::Salt],
        Region::Marsh(..) => &[Home::Marsh],
        Region::Swamp(_, Salt::Salty) => &[Home::Swamp, Home::Salt],
        Region::Swamp(..) => &[Home::Swamp],
        Region::Mangrove => &[Home::Tide],
        Region::SandDesert => &[Home::Dunes],
        Region::Wasteland | Region::Badlands => &[Home::Stony],
        Region::Beach => &[Home::Beach],
    }
}
