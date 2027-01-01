//! Chooses what grows on each column. The climate of the place decides which plants can live
//! there, and each one keeps to its own patches.

use super::{
    LEVEL,
    climate::LAPSE,
    koppen::Year,
    noise::Anchor,
    planet::Planet,
    scene::{AREA, Scene},
};
use crate::{
    plants::{Home, Layer, Plant, homes},
    region::Region,
    world::Terrain,
};
use std::collections::HashMap;

/// Levels in a band of height that shares its plants.
const STEP: i16 = 40;
/// Kinds of plants in a layer of a place.
const KINDS: usize = 9;

/// The shares of ground that trees, boulders, bushes and low plants take.
struct Cover {
    trees: f32,
    boulders: f32,
    bushes: f32,
    herbs: f32,
}

/// The water next to a column.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Edge {
    Dry,
    Fresh,
    Salt,
}

type Palette = Vec<(Plant, f32)>;

pub struct Flora {
    /// The year of the plot at the sea, and the levels from there to level 0.
    year: Year,
    datum: i16,
    anchor: Anchor,
    /// How well each kind of plant does around there.
    luck: [f32; 256],
    known: HashMap<(Region, Edge, i16, Layer), Palette>,
}

impl Flora {
    pub fn of(planet: &Planet, scene: &Scene, datum: i16) -> Self {
        let (u, v) = scene.frame.middle;
        Self {
            year: planet.year_at(u, v, 0.0),
            datum,
            anchor: scene.anchor,
            luck: std::array::from_fn(|n| {
                let n = u8::try_from(n).unwrap_or(0);
                let wide = scene.anchor.with(scene.anchor.seed.wrapping_add(977));
                wide.smooth(0.0, 0.0, 6_000.0, n)
                    .mul_add(0.9, 0.5)
                    .clamp(0.0, 1.0)
            }),
            known: HashMap::new(),
        }
    }

    /// The year at a level.
    fn at(&self, level: i16) -> Year {
        let level = level.saturating_add(self.datum);
        Year {
            warmth: (f32::from(level) * AREA / LEVEL).mul_add(-LAPSE, self.year.warmth),
            ..self.year
        }
    }

    /// The plants of a layer at a place. No two areas share the same ones in the same numbers.
    fn palette(&mut self, region: Region, edge: Edge, level: i16, layer: Layer) -> &Palette {
        // The same bands of height in all plots.
        let height = level.saturating_add(self.datum).div_euclid(STEP);
        let year = self.at(height.saturating_mul(STEP).saturating_sub(self.datum));
        let luck = &self.luck;
        self.known
            .entry((region, edge, height, layer))
            .or_insert_with(|| {
                let homes = match edge {
                    Edge::Dry => homes(region),
                    Edge::Fresh => &[Home::Bank],
                    // Mangroves stand where the salt water never gets cold.
                    Edge::Salt if year.coldest() > 15.0 => &[Home::Tide],
                    Edge::Salt => &[Home::Salt],
                };
                let mut found = Plant::suited(&year, homes, |p| p.species().layer() == layer);
                for (plant, share) in &mut found {
                    let luck = luck
                        .get(usize::from(plant.number()))
                        .copied()
                        .unwrap_or(0.5);
                    *share *= (luck * luck).mul_add(1.8, 0.2);
                }
                found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
                found.truncate(KINDS);
                found
            })
    }

    /// One plant of a layer. Plants of a kind stand together.
    fn choose(&mut self, (x, y): (i16, i16), place: (Region, Edge, i16), layer: Layer) -> Terrain {
        let anchor = self.anchor;
        let (region, edge, level) = place;
        let scale = match layer {
            Layer::Tree => 26.0,
            Layer::Bush => 15.0,
            Layer::Herb => 11.0,
        };
        let palette = self.palette(region, edge, level, layer);
        let mut sum = 0.0;
        let mut shares = [0.0_f32; KINDS];
        for (slot, (plant, share)) in shares.iter_mut().zip(palette) {
            let anchor = anchor.with(anchor.seed.wrapping_add(977));
            let patch = anchor.smooth(f32::from(x), f32::from(y), scale, plant.number());
            let patch = (patch + 0.45).max(0.08);
            *slot = share * patch * patch * patch;
            sum += *slot;
        }
        let pick = anchor.chance(x, y, 11) * sum;
        let mut limit = 0.0;
        for (share, (plant, _)) in shares.iter().zip(palette) {
            limit += share;
            if pick <= limit {
                return Terrain::Plant(*plant);
            }
        }
        Terrain::Ground
    }

    /// What grows or lies on dry ground.
    pub fn grow(
        &mut self,
        x: i16,
        y: i16,
        level: i16,
        region: Region,
        water: (f32, f32),
    ) -> Terrain {
        let Cover {
            trees,
            boulders,
            bushes,
            herbs,
        } = cover(x, y, region, self.anchor);
        // Fresh water feeds its banks, even in a desert.
        let frozen = homes(region).is_empty() || region.peak();
        let reach = self.anchor.chance(x, y, 12).mul_add(3.0, 1.5);
        let edge = match water {
            _ if frozen || region.wetland() && region.salty() => Edge::Dry,
            (fresh, _) if fresh < reach => Edge::Fresh,
            (_, salt) if salt < reach => Edge::Salt,
            _ => Edge::Dry,
        };
        let (trees, herbs) = match edge {
            Edge::Fresh if !region.wetland() => (trees.max(0.07), herbs.max(0.62)),
            Edge::Salt => (0.07, herbs.max(0.5)),
            _ => (trees, herbs),
        };
        // Above the tree line, or north of it, no summer is warm enough.
        let trees = if self.at(level).warmest() < 10.0 {
            0.0
        } else {
            trees
        };
        let pick = self.anchor.chance(x, y, 10);
        let mut limit = 0.0;
        for (share, layer) in [
            (trees, Some(Layer::Tree)),
            (boulders, None),
            (bushes, Some(Layer::Bush)),
            (herbs, Some(Layer::Herb)),
        ] {
            limit += share;
            if pick < limit {
                return layer.map_or(Terrain::Boulder, |layer| {
                    self.choose((x, y), (region, edge, level), layer)
                });
            }
        }
        Terrain::Ground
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
        let year = self.at(level);
        let best = |fits: fn(Plant) -> bool| {
            let own = Plant::suited(&year, homes(region), fits);
            let any = Plant::suited(&year, ANY, fits);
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

/// How much grows in each biome, denser in some places than in others.
fn cover(x: i16, y: i16, region: Region, anchor: Anchor) -> Cover {
    let grove = anchor.rough(f32::from(x), f32::from(y), 14.0, 2, 9);
    let part = |by: f32, share: f32, low: f32, high: f32| grove.mul_add(by, share).clamp(low, high);
    // Denser woods would close every way through.
    let woods = part(0.3, 0.24, 0.03, 0.36);
    let (trees, boulders, bushes, herbs) = match region {
        Region::Broadleaf => (woods, 0.004, 0.06, 0.34),
        Region::Conifers(_) => (woods, 0.006, 0.06, 0.26),
        Region::Taiga => (woods * 0.8, 0.01, 0.11, 0.3),
        Region::DryBroadleaf => (woods * 0.7, 0.004, 0.07, 0.3),
        Region::MoistBroadleaf => (woods, 0.002, 0.1, 0.42),
        Region::Mangrove => (woods * 0.9, 0.0, 0.01, 0.08),
        Region::Swamp(..) => (woods * 0.75, 0.0, 0.05, 0.42),
        Region::Marsh(..) => (0.008, 0.0, 0.03, part(0.5, 0.55, 0.25, 0.8)),
        Region::Grassland(_) => (
            ((grove - 0.5) * 0.8).clamp(0.002, 0.2),
            0.003,
            0.015,
            part(-0.3, 0.66, 0.4, 0.85),
        ),
        Region::Savanna(_) => (
            part(0.05, 0.03, 0.004, 0.09),
            0.003,
            0.025,
            part(-0.3, 0.6, 0.35, 0.8),
        ),
        Region::Shrubland(_) => (
            part(0.03, 0.012, 0.002, 0.05),
            0.006,
            part(0.3, 0.2, 0.05, 0.36),
            0.24,
        ),
        Region::SandDesert => (
            part(0.02, 0.003, 0.0, 0.015),
            0.001,
            part(0.04, 0.004, 0.0, 0.03),
            part(0.06, 0.008, 0.0, 0.05),
        ),
        Region::Wasteland => (0.003, part(0.12, 0.05, 0.015, 0.12), 0.03, 0.05),
        Region::Badlands => (0.006, 0.025, 0.02, 0.03),
        Region::Tundra => (0.0, 0.02, 0.12, 0.56),
        Region::Glacier => (0.0, 0.004, 0.0, 0.0),
        Region::Mountain => (0.02, part(0.12, 0.05, 0.01, 0.13), 0.03, 0.14),
        Region::Snow => (0.0, 0.03, 0.0, 0.01),
        Region::Beach => (0.008, 0.005, 0.015, part(0.15, 0.06, 0.01, 0.2)),
        Region::Ocean(_) | Region::Lake(..) => (0.0, 0.0, 0.0, 0.0),
    };
    Cover {
        trees,
        boulders,
        bushes,
        herbs,
    }
}
