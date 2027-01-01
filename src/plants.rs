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

/// Something that a plant only shows for some months. They are those of the northern half.
#[derive(Clone, Copy, Debug)]
struct Months {
    from: u8,
    to: u8,
    color: u32,
}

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
    pub size: f32,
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
            size: 1.0,
            leaf,
            sheds: Sheds::Never,
            autumn: None,
            bloom: None,
            fruit: None,
            out: None,
            head: None,
            food: false,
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

    pub const fn common(self, share: f32, size: f32) -> Self {
        Self {
            share,
            size,
            ..self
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
            | Form::Reed => Layer::Herb,
            _ => Layer::Tree,
        }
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
fn moisture(year: &Year) -> f32 {
    (year.rain() / year.warmth.mul_add(20.0, 200.0).max(140.0)).min(8.5)
}

/// A plant, by its place in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Plant(u8);

const FIRST: &Species = {
    let [first, ..] = &SPECIES;
    first
};

impl Plant {
    pub fn all() -> impl Iterator<Item = Self> {
        (0..=u8::MAX)
            .take_while(|n| usize::from(*n) < SPECIES.len())
            .map(Self)
    }

    #[cfg(test)]
    pub fn named(name: &str) -> Option<Self> {
        Self::all().find(|p| p.name() == name)
    }

    pub const fn number(self) -> u8 {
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
    pub fn suited(year: &Year, homes: &[Home], fits: impl Fn(Self) -> bool) -> Vec<(Self, f32)> {
        let mut found: Vec<_> = Self::all()
            .filter(|p| fits(*p) && p.species().homes.iter().any(|h| homes.contains(h)))
            .map(|p| (p, p.species().thrives(year)))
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
