//! The ground that the history of the plates leaves: continents and sea beds, young ranges where
//! plates meet, worn ones far from their borders, valleys where a continent breaks, arcs of
//! volcanoes over sinking crust, and rows of islands behind the hot spots.

use super::noise::{HIGH, LOW};
use super::{
    coarse::{Coarse, STEP, Spot, cell},
    crust::{History, Volcano},
    noise::{Grid, blur, columns, length, rough, smooth},
};
use crate::world::Province;

/// Below this, a plate alone would put the ground under the sea.
const DROWNED: f32 = -2.3;
/// Height of new crust under the sea, how much it sinks as it cools, and the lowest it goes.
const RIDGE: f32 = -4.6;
const COOLING: f32 = 0.5;
const ABYSS: f32 = -7.2;
/// Width of the sea around the edge of the map, and how deep it is there.
const RIM: f32 = 44.0;
const RIM_DEPTH: f32 = 14.0;
/// Width and height of a new volcano over a hot spot, and of the oldest one that still stands.
const ISLE_WIDTH: (f32, f32) = (8.0, 5.0);
const ISLE_HEIGHT: (f32, f32) = (10.5, 5.5);
/// Distance that lava covers around a hot spot under the land.
const LAVA: f32 = 20.0;
/// Steps after which a range has lost its sharp ridges.
const YOUTH: f32 = 15.0;
/// How often an unsuitable planet is drawn again.
const DRAWS: i16 = 14;

/// What the plates do to one place. The shares go from 0 to 1.
#[derive(Clone, Copy, Default)]
struct Force {
    base: f32,
    young: f32,
    old: f32,
    rift: f32,
    /// Lava over a hot spot under the land, and over sinking crust.
    lava: f32,
    arc: f32,
    /// Height of an island volcano, in levels.
    isle: f32,
}

impl Force {
    fn province(self) -> Province {
        if self.lava > 0.12 || self.isle > 0.6 || self.rift > 0.3 || self.arc > 0.42 {
            Province::Lava
        } else if self.young > 0.2 && self.young >= self.old {
            Province::Belt
        } else if self.old > 0.15 {
            Province::Shield
        } else {
            Province::Basin
        }
    }
}

pub struct Plates {
    /// Height in levels that the plates give to the ground.
    pub lift: Grid<f32>,
    /// Share of young mountains, which have sharp ridges.
    pub sharp: Grid<f32>,
    pub province: Grid<Province>,
    /// The number of the plate below, and the way of each plate, east and south.
    pub plate: Grid<u8>,
    pub drift: Vec<(f32, f32)>,
}

/// From 1 at the middle to 0 at the given distance.
fn fade(far: f32, width: f32) -> f32 {
    let share = (far / width).min(1.0);
    let rest = share.mul_add(-share, 1.0);
    rest * rest
}

struct Draw {
    history: History,
    base: Coarse<f32>,
    young: Coarse<f32>,
    old: Coarse<f32>,
    rift: Coarse<f32>,
    arc: Coarse<f32>,
    plate: Coarse<u8>,
    /// Volcanoes, with their place in tiles.
    volcanoes: Vec<Volcano>,
    seed: u16,
}

impl Draw {
    fn new(turn: i16, seed: u16) -> Self {
        let history = History::new(turn, seed);
        let seam = history.seam();
        let turned = |x: i16| x.saturating_add(seam);
        let grid = |value: &dyn Fn(i16, i16) -> f32| Coarse::from_fn(|x, y| value(turned(x), y));
        let youth = |x, y| {
            let crust = history.crust.get(x, y);
            let calm = (history.calm(crust) - 4.0).max(0.0) / YOUTH;
            (crust.fold, (1.0 - calm).max(0.0))
        };
        let wide = f32::from(STEP);
        let volcanoes = history.volcanoes.iter().map(|v| Volcano {
            x: (v.x - f32::from(seam))
                .rem_euclid(128.0)
                .mul_add(wide, f32::from(LOW)),
            y: v.y.mul_add(wide, f32::from(LOW)),
            ..*v
        });
        Self {
            base: grid(&|x, y| {
                let crust = history.crust.get(x, y);
                if crust.land {
                    smooth(f32::from(x), f32::from(y), 17.0, 73, seed) * 0.8
                } else {
                    history
                        .age(crust)
                        .max(0.0)
                        .sqrt()
                        .mul_add(-COOLING, RIDGE)
                        .max(ABYSS)
                }
            })
            .soften(1),
            young: grid(&|x, y| {
                let (fold, youth) = youth(x, y);
                fold * youth
            }),
            old: grid(&|x, y| {
                let (fold, youth) = youth(x, y);
                fold * (1.0 - youth)
            }),
            rift: grid(&|x, y| history.opening(x, y)).soften(1),
            arc: grid(&|x, y| history.crust.get(x, y).melt),
            plate: Coarse::from_fn(|x, y| history.crust.get(turned(x), y).plate),
            volcanoes: volcanoes.collect(),
            history,
            seed,
        }
    }

    /// The borders of the coarse cells are bent, so that no straight line shows.
    fn bent(&self, x: i16, y: i16) -> (f32, f32) {
        let (u, v) = (f32::from(x), f32::from(y));
        let bend = |purpose| rough(u, v, 34.0, 3, purpose, self.seed) * 11.0;
        (u + bend(37), v + bend(38))
    }

    fn force(&self, x: i16, y: i16) -> Force {
        let (u, v) = (f32::from(x), f32::from(y));
        let edge = f32::from(HIGH) - u.abs().max(v.abs());
        // As ragged as a coast.
        let inlets = rough(u, v, 90.0, 3, 59, self.seed) * 70.0;
        let rim = (edge + inlets).min(edge * 2.0);
        let rim = (1.0 - rim / RIM).max(0.0);
        let (u, v) = self.bent(x, y);
        let spot = Spot::new(u, v);
        let mut force = Force {
            base: (rim * rim).mul_add(-RIM_DEPTH, self.base.within(&spot)),
            young: self.young.within(&spot),
            old: self.old.within(&spot),
            rift: (self.rift.within(&spot) * 1.8).min(1.0),
            arc: self.arc.within(&spot),
            ..Force::default()
        };
        for volcano in &self.volcanoes {
            let far = length(volcano.x - u, volcano.y - v);
            let fresh = self.history.fresh(*volcano);
            let blend = |(new, old): (f32, f32)| (new - old).mul_add(fresh, old);
            if volcano.land {
                force.lava = force.lava.max(fade(far, LAVA));
            } else {
                let isle = blend(ISLE_HEIGHT) * fade(far, blend(ISLE_WIDTH));
                force.isle = force.isle.max(isle);
            }
        }
        force
    }

    /// Whether this planet would have enough of everything.
    fn suits(&self) -> bool {
        let (mut land, mut sea) = ([0_u16; 4], 0_u16);
        let step = |v: &i16| v.rem_euclid(16) == 0;
        for (x, y) in (LOW..=HIGH)
            .filter(step)
            .flat_map(|y| (LOW..=HIGH).filter(step).map(move |x| (x, y)))
        {
            let force = self.force(x, y);
            if force.base < DROWNED {
                sea = sea.saturating_add(1);
                continue;
            }
            let place = match force.province() {
                Province::Basin => 0,
                Province::Belt => 1,
                Province::Shield => 2,
                Province::Lava => 3,
            };
            if let Some(count) = land.get_mut(place) {
                *count = count.saturating_add(1);
            }
        }
        // Out of 1024 places.
        let [basin, belt, shield, lava] = land;
        (620..=775).contains(&sea) && basin >= 130 && belt >= 30 && shield >= 22 && lava >= 12
    }
}

pub fn draw(seed: u16) -> Plates {
    // Like Dwarf Fortress, unsuitable worlds are thrown away.
    let draw = (0..DRAWS)
        .map(|turn| Draw::new(turn, seed))
        .find(Draw::suits)
        .unwrap_or_else(|| Draw::new(0, seed));
    let mut lift = Grid::new(0.0);
    let mut sharp = Grid::new(0.0);
    let mut plate = Grid::new(0);
    let mut province = Grid::new(Province::Basin);
    for (x, y) in columns() {
        let force = draw.force(x, y);
        // Lava piles up into a low dome with a cone in the middle. Volcanoes over sinking crust
        // stand apart from each other, and those of the sea become rows of islands.
        let apart = smooth(f32::from(x), f32::from(y), 13.0, 74, seed);
        let arc = force.arc * (apart - 0.05).max(0.0) * if force.base < -2.0 { 13.0 } else { 3.0 };
        let dome = force.lava.mul_add(1.8, force.lava.powi(6) * 3.2) + force.isle + arc;
        let folds = force.old.mul_add(4.6, force.young * 6.2);
        lift.set(x, y, force.rift.mul_add(-3.4, force.base + dome + folds));
        sharp.set(x, y, force.young);
        let (u, v) = draw.bent(x, y);
        let (u, v) = (
            super::noise::column(u).unwrap_or(x),
            super::noise::column(v).unwrap_or(y),
        );
        let (u, v) = cell(u, v);
        plate.set(x, y, draw.plate.get(u, v));
        province.set(x, y, force.province());
    }
    Plates {
        lift: blur(&lift, 1),
        sharp: blur(&sharp, 1),
        province,
        plate,
        drift: draw.history.drift(),
    }
}
