//! What each column offers to the plants. The climate decides which ones can live there, then the
//! water in the ground, the sun on the slope, the rock below and the part of the world.

use super::{
    LEVEL,
    climate::LAPSE,
    geology,
    koppen::Year,
    noise::{Anchor, Grid, HIGH, LOW, columns},
    planet::Planet,
    relief::Relief,
    scene::{AREA, Scene, Shore},
    survey::Frame,
};
use crate::{
    growth::{Growth, Site, Spot},
    moist::Drains,
    plants::{Habitat, Home, Layer, Plant, homes, moisture},
    region::Region,
    tide::Ledger,
    world::{Province, Rock, Terrain},
};
use std::{collections::HashMap, sync::Arc};

/// Levels in a band of height that shares its plants.
const STEP: i16 = 40;
/// Kinds of plants in a layer of a place.
const KINDS: usize = 14;
/// Columns along a square that shares its climate.
const BLOCK: i16 = 160;
/// How the plants came before the game: steps, and years in each.
const PAST: (u8, i16) = (12, 10);
/// How much one step of damp changes the water that the plants get.
const DAMP: f32 = 0.22;
/// Degrees that the sun adds to a slope that faces it, and takes from the other side.
const SUN: f32 = 1.5;

/// The water next to a column.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    Dry,
    Fresh,
    Salt,
}

/// All that makes two columns alike for the plants.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Kind {
    block: (i16, i16),
    region: Region,
    edge: Edge,
    /// Band of height above the sea.
    band: i16,
    /// From -2 on dry tops to 2 where water gathers.
    damp: i8,
    /// 1 where a slope faces the sun, and -1 where it turns away from it.
    sun: i8,
    /// The rock that the soil comes from.
    rock: Rock,
}

pub struct Flora<'a> {
    planet: &'a Planet,
    frame: Frame,
    /// Levels from the sea to level 0.
    datum: i16,
    anchor: Anchor,
    /// How well each kind of plant has done around there.
    luck: Vec<f32>,
    /// The kinds of places, and the number of that of each column.
    pub sites: Arc<Vec<Site>>,
    pub site: Grid<u32>,
    pub boulder: Grid<bool>,
    /// 1 where a slope faces the sun, and -1 where it turns away from it.
    pub facing: Grid<i8>,
    /// The level from which the layers of rock of each column are counted.
    pub layers: Grid<i16>,
}

impl<'a> Flora<'a> {
    pub fn of(planet: &'a Planet, scene: &Scene, datum: i16) -> Self {
        Self {
            planet,
            frame: scene.frame,
            datum,
            anchor: scene.anchor,
            luck: Plant::all()
                .map(|plant| {
                    let [low, high] = plant.number().to_le_bytes();
                    let salt = u16::from(high).wrapping_mul(131).wrapping_add(977);
                    let wide = scene.anchor.with(scene.anchor.seed.wrapping_add(salt));
                    wide.smooth(0.0, 0.0, 6_000.0, low)
                        .mul_add(0.9, 0.5)
                        .clamp(0.0, 1.0)
                })
                .collect(),
            sites: Arc::default(),
            site: Grid::new(0),
            boulder: Grid::new(false),
            facing: Grid::new(0),
            layers: Grid::new(0),
        }
    }

    /// The square of a column, which all plots cut in the same way, and its middle on the planet.
    fn block(&self, x: i16, y: i16) -> (i16, i16) {
        let along = |v: i16, from: i32| {
            let inside = from
                .saturating_add(i32::from(v))
                .rem_euclid(i32::from(BLOCK));
            v.saturating_sub(i16::try_from(inside).unwrap_or(0))
        };
        (along(x, self.anchor.east), along(y, self.anchor.south))
    }

    /// The climate of a kind of place, and the parts of the world that its plants come from.
    fn year(&self, (x, y): (i16, i16), level: f32) -> (Year, u8) {
        let middle = |v: i16| f32::from(BLOCK).mul_add(0.5, f32::from(v));
        let (u, v) = self.frame.place(middle(x), middle(y));
        let year = self.planet.year_at(u, v, 0.0);
        let lands = self.planet.lands(u, v);
        let warmth = (level * AREA / LEVEL).mul_add(-LAPSE, year.warmth);
        (Year { warmth, ..year }, lands)
    }

    /// Whether the slope of a column faces the sun (1) or turns away from it (-1).
    fn leans(&self, relief: &Relief, (x, y): (i16, i16)) -> i8 {
        let own = relief.level.get(x, y).unwrap_or(0);
        let at = |v: i16| relief.level.get(x, v).unwrap_or(own);
        let south = at(y.saturating_add(3)).saturating_sub(at(y.saturating_sub(3)));
        // At the equator the sun stands too high to choose a side.
        let facing = f32::from(south) * self.frame.middle.1 / 90.0;
        i8::from(facing > 1.0).saturating_sub(i8::from(facing < -1.0))
    }

    /// The water in the ground.
    fn lie(relief: &Relief, (x, y): (i16, i16), rock: Rock, (sun, fresh): (i8, f32)) -> i8 {
        let own = relief.level.get(x, y).unwrap_or(0);
        let at = |dx: i16, dy: i16| {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            f32::from(relief.level.get(u, v).unwrap_or(own).saturating_sub(own))
        };
        // How high the ground around lies: water runs off the tops and gathers in the hollows.
        let ring = |far: i16| {
            let back = far.saturating_neg();
            let sides = at(far, 0) + at(back, 0) + at(0, far) + at(0, back);
            sides * 0.25
        };
        let hollow = ring(4)
            .clamp(-1.5, 1.5)
            .mul_add(0.4, ring(10).clamp(-3.0, 3.0) * 0.3);
        let (east, south) = (at(3, 0) - at(-3, 0), at(0, 3) - at(0, -3));
        let slope = (east.abs() + south.abs()).min(6.0) * 0.07;
        // Water sinks into the cracks of limestone and lava, and stays on granite.
        let rock = match rock {
            Rock::Limestone => -0.3,
            Rock::Sandstone | Rock::Basalt => -0.1,
            Rock::Granite => 0.1,
            _ => 0.0,
        };
        let bank = (1.0 - fresh / 14.0).max(0.0) * 1.2;
        let damp = f32::from(sun).mul_add(-0.3, hollow - slope + rock + bank);
        match damp {
            d if d < -0.75 => -2,
            d if d < -0.3 => -1,
            d if d < 0.3 => 0,
            d if d < 0.8 => 1,
            _ => 2,
        }
    }

    fn make(&self, kind: Kind) -> Site {
        let Kind {
            region, edge, sun, ..
        } = kind;
        let level = f32::from(STEP).mul_add(0.5, f32::from(kind.band.saturating_mul(STEP)));
        let (year, lands) = self.year(kind.block, level);
        let damp = f32::from(kind.damp);
        let year = Year {
            warmth: f32::from(sun).mul_add(SUN, year.warmth),
            ..year.watered(damp * DAMP)
        };
        let earth = earth(region, edge, kind.rock, &year);
        let homes = match edge {
            Edge::Dry => homes(region),
            Edge::Fresh => &[Home::Bank],
            // Mangroves stand where the salt water never gets cold.
            Edge::Salt if year.coldest() > 15.0 => &[Home::Tide],
            Edge::Salt => &[Home::Salt],
        };
        let place = Habitat {
            year,
            homes,
            lands,
            acidity: earth.0,
        };
        let found = [Layer::Tree, Layer::Bush, Layer::Herb].map(|layer| {
            let mut found = Plant::suited(&place, |p| p.species().layer() == layer);
            for (plant, share) in &mut found {
                let luck = self.luck.get(usize::from(plant.number())).copied();
                let luck = luck.unwrap_or(0.5);
                *share *= (luck * luck).mul_add(1.8, 0.2);
            }
            found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            found.truncate(KINDS);
            found
        });
        let burns = matches!(
            region,
            Region::Savanna(_) | Region::Shrubland(_) | Region::Grassland(_)
        );
        let room = room(region, edge, damp, &year);
        let rich = rich(region, edge);
        let near = match kind.damp {
            _ if edge == Edge::Fresh => 0.9,
            1 => 0.25,
            2 => 0.6,
            _ => 0.0,
        };
        Site::new(found, room, rich, earth, burns && damp < 2.0)
            .over(Drains::of(region, kind.rock), near)
    }

    /// Finds the kind of each column, and lets the plants settle there.
    /// The years before the game were like a usual one.
    pub fn cover(&mut self, relief: &Relief, usual: &Ledger, grown: impl Fn()) -> Growth {
        let side = HIGH.saturating_sub(LOW).saturating_add(1);
        let now = PAST.1.saturating_mul(i16::from(PAST.0));
        let mut growth = Growth::new(LOW, side, self.anchor, now.saturating_neg());
        growth.base = self.datum;
        let mut known: HashMap<Kind, u32> = HashMap::new();
        let mut sites = Vec::new();
        let mut spots = Vec::new();
        for (x, y) in columns() {
            let (Some(level), Some(region)) = (relief.level.get(x, y), relief.region.get(x, y))
            else {
                continue;
            };
            let middle = relief.broad.get(x, y).unwrap_or(level);
            let layers = geology::cover(x, y, level, middle, self.anchor);
            self.layers.set(x, y, layers);
            let sun = self.leans(relief, (x, y));
            self.facing.set(x, y, sun);
            let wet = |grid: &Grid<bool>| grid.get(x, y) == Some(true);
            if wet(&relief.water) || wet(&relief.ice) {
                continue;
            }
            if self.anchor.chance(x, y, 10) < boulders(x, y, region, self.anchor) {
                self.boulder.set(x, y, true);
                continue;
            }
            let far = |grid: &Grid<Shore>| grid.get(x, y).map_or(9_999.0, |s| s.far);
            let (fresh, salt) = (far(&relief.shore), far(&relief.spray));
            let province = relief.province.get(x, y).unwrap_or(Province::Basin);
            let rock = geology::layer(province, layers, level.saturating_sub(4));
            let damp = Self::lie(relief, (x, y), rock, (sun, fresh));
            let kind = Kind {
                block: self.block(x, y),
                region,
                edge: self.edge((x, y), region, (fresh, salt)),
                // The same bands of height in all plots.
                band: level.saturating_add(self.datum).div_euclid(STEP),
                damp,
                sun,
                rock,
            };
            let number = *known.entry(kind).or_insert_with(|| {
                sites.push(self.make(kind));
                u32::try_from(sites.len()).unwrap_or(1).saturating_sub(1)
            });
            self.site.set(x, y, number);
            spots.push(((x, y), number, level));
        }
        self.sites = Arc::new(sites);
        growth.list(&self.sites);
        for (place, site, level) in spots {
            let spot = Spot::Soil {
                site,
                trail: false,
                level,
            };
            growth.put(place, spot, None);
            growth.bank(place, relief.turn.get(place.0, place.1).flatten());
            growth.lean(place, self.facing.get(place.0, place.1).unwrap_or(0));
        }
        for (x, y) in columns() {
            if let Some(stream) = relief.stream.get(x, y).flatten() {
                growth.flow((x, y), stream.way);
            }
        }
        growth.live(usual);
        growth.scatter();
        for _ in 0..PAST.0 {
            growth.step(PAST.1);
            grown();
        }
        growth
    }

    /// Fresh water feeds its banks, even in a desert.
    fn edge(&self, (x, y): (i16, i16), region: Region, (fresh, salt): (f32, f32)) -> Edge {
        let frozen = homes(region).is_empty() || region.peak();
        let reach = self.anchor.chance(x, y, 12).mul_add(3.0, 1.5);
        if frozen || region.wetland() && region.salty() {
            Edge::Dry
        } else if fresh < reach {
            Edge::Fresh
        } else if salt < reach {
            Edge::Salt
        } else {
            Edge::Dry
        }
    }

    /// The wood and the food that suit a start best.
    pub fn essentials(&self, region: Region, level: i16) -> [Terrain; 2] {
        const ANY: &[Home] = &[
            Home::Leafy,
            Home::Conifer,
            Home::Taiga,
            Home::Alpine,
            Home::TropPine,
            Home::DryWoods,
            Home::Rain,
            Home::Savanna,
            Home::Scrub,
            Home::Bank,
            Home::Dunes,
            Home::Stony,
            Home::Tundra,
            Home::Swamp,
        ];
        let level = f32::from(level.saturating_add(self.datum));
        let (year, lands) = self.year(self.block(0, 0), level);
        let place = |homes| Habitat {
            year,
            homes,
            lands,
            acidity: 6.0,
        };
        let best = |fits: fn(Plant) -> bool| {
            let own = Plant::suited(&place(homes(region)), fits);
            let any = Plant::suited(&place(ANY), fits);
            let own = own.first().copied();
            // A plant of the biome comes first, unless the climate does not suit it at all.
            let any = any.first().copied();
            let kept = match (own, any) {
                (Some(own), Some(any)) if own.1 < any.1 * 0.1 => Some(any),
                (own, any) => own.or(any),
            };
            kept.map_or(Terrain::Ground, |(plant, _)| Terrain::Plant(plant))
        };
        [best(Plant::wood), best(Plant::food)]
    }
}

/// The acidity of the soil (pH) that the rock and the rain make, and how hard it is to change.
fn earth(region: Region, edge: Edge, rock: Rock, year: &Year) -> (f32, f32) {
    let wet = moisture(year);
    if edge == Edge::Salt || region.wetland() && region.salty() {
        return (7.7, 3.0);
    }
    if region.wetland() {
        // Dead plants turn into sour peat where the ground stays wet, above all in the cold.
        return (if year.warmest() < 20.0 { 4.4 } else { 5.3 }, 1.0);
    }
    if matches!(region, Region::Beach) {
        // Sand full of broken shells.
        return (7.4, 1.5);
    }
    let (own, hold): (f32, f32) = match rock {
        Rock::Limestone => (7.5, 3.0),
        Rock::Basalt => (6.6, 1.4),
        Rock::Slate => (6.0, 1.1),
        Rock::Sandstone => (5.5, 0.7),
        Rock::Gneiss => (5.6, 0.8),
        Rock::Granite => (5.5, 0.8),
        _ => (6.0, 1.0),
    };
    // Rain washes the lime out of the ground, and salts rise to the top where it is rare.
    let rain = if wet > 1.2 {
        ((wet - 1.2) * -0.3).max(-0.9)
    } else {
        (1.2 - wet) * 1.6
    };
    // The deep roots of grass bring lime back up.
    let grass = if matches!(region, Region::Grassland(_)) {
        0.4
    } else {
        0.0
    };
    let own = (own + grass + rain / hold.max(1.0)).min(8.4);
    match edge {
        // Rivers leave silt on their banks.
        Edge::Fresh => (own.max(6.4), hold.max(1.5)),
        _ => (own, hold),
    }
}

/// How much food the soil holds, 1 for a good one. Its acidity decides how much of that the plants get.
const fn rich(region: Region, edge: Edge) -> f32 {
    match (region, edge) {
        // Rivers leave silt on their banks.
        (_, Edge::Fresh) => 1.2,
        (Region::SandDesert | Region::Beach | Region::Snow | Region::Mountain, _) => 0.45,
        (Region::Wasteland | Region::Badlands | Region::Tundra, _) => 0.5,
        // Grass builds a deep soil.
        (Region::Grassland(_), _) => 1.15,
        // The warm rain washes the food out of the ground.
        (Region::MoistBroadleaf, _) => 0.8,
        _ => 1.0,
    }
}

/// How much of the ground trees, bushes and low plants can cover with the water of a place. Crowns
/// may overlap.
fn room(region: Region, edge: Edge, damp: f32, year: &Year) -> [f32; 3] {
    let wet = damp.max(0.0);
    let (trees, bushes, herbs): (f32, f32, f32) = match region {
        Region::Broadleaf | Region::Conifers(_) => (1.2, 0.07, 0.42),
        Region::MoistBroadleaf => (1.7, 0.12, 0.5),
        Region::Taiga => (0.9, 0.12, 0.4),
        Region::DryBroadleaf => (0.9, 0.08, 0.4),
        Region::Mangrove => (1.1, 0.01, 0.08),
        Region::Swamp(..) => (0.9, 0.06, 0.45),
        Region::Marsh(..) => (0.03, 0.03, 0.66),
        // Trees only find enough water in the hollows of the open lands.
        Region::Grassland(_) => (wet.mul_add(wet * 0.11, 0.015), 0.02, 0.72),
        Region::Savanna(_) => (wet.mul_add(wet * 0.08, 0.16), 0.03, 0.66),
        Region::Shrubland(_) => (wet.mul_add(wet * 0.07, 0.05), 0.24, 0.26),
        Region::SandDesert => (wet * wet * 0.03, 0.014, 0.025),
        Region::Wasteland => (wet.mul_add(wet * 0.03, 0.004), 0.03, 0.05),
        Region::Badlands => (wet.mul_add(wet * 0.03, 0.01), 0.03, 0.05),
        Region::Tundra => (0.0, 0.13, 0.6),
        Region::Mountain => (0.1, 0.04, 0.2),
        Region::Snow => (0.0, 0.0, 0.02),
        Region::Beach => (0.06, 0.02, 0.14),
        Region::Glacier | Region::Ocean(_) | Region::Lake(..) => (0.0, 0.0, 0.0),
    };
    let more = damp.mul_add(0.12, 1.0);
    let (trees, bushes, herbs) = match edge {
        Edge::Fresh if !region.wetland() => (trees.max(0.6), bushes.max(0.03), herbs.max(0.62)),
        Edge::Salt => (0.35, bushes, herbs.max(0.5)),
        _ => (trees * more, bushes * more, herbs * more),
    };
    // Woods get thin where the rain hardly feeds them, and stop where no summer is warm enough.
    let rain = (year.rain() / year.thirst())
        .mul_add(0.35, 0.3)
        .clamp(0.45, 1.0);
    let rain = if edge == Edge::Dry { rain } else { 1.0 };
    let warm = ((year.warmest() - 9.5) * 0.4).clamp(0.0, 1.0);
    let trees = if year.warmest() < 10.0 {
        0.0
    } else {
        trees * rain * warm
    };
    [trees, bushes, herbs.min(0.9)]
}

/// The share of the ground that bare rocks take, more in some places than in others.
fn boulders(x: i16, y: i16, region: Region, anchor: Anchor) -> f32 {
    let heap = anchor.rough(f32::from(x), f32::from(y), 14.0, 2, 9);
    let part = |low: f32| heap.mul_add(0.12, 0.05).clamp(low, 0.13);
    match region {
        Region::Broadleaf | Region::DryBroadleaf | Region::Glacier => 0.004,
        Region::Conifers(_) | Region::Shrubland(_) => 0.006,
        Region::Taiga => 0.01,
        Region::MoistBroadleaf => 0.002,
        Region::Grassland(_) | Region::Savanna(_) => 0.003,
        Region::SandDesert => 0.001,
        Region::Wasteland | Region::Mountain => part(0.012),
        Region::Badlands => 0.025,
        Region::Tundra => 0.02,
        Region::Snow => 0.03,
        Region::Beach => 0.005,
        Region::Mangrove
        | Region::Swamp(..)
        | Region::Marsh(..)
        | Region::Ocean(_)
        | Region::Lake(..) => 0.0,
    }
}
