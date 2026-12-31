//! Plates that carry the continents and the sea of a planet. Where two of them meet, the ground
//! folds into a long mountain range. Where they part, a valley sinks. Lava rises over hot spots,
//! and leaves rows of islands in the sea. Ranges that stopped growing long ago are worn down to
//! round hills of granite.

use super::noise::{Grid, blur, chance, columns, length, rough, smooth};
use crate::world::{HIGH, LOW, Province};

/// Distance between the middles of two plates, in tiles of the planet, before chance moves them.
const SPAN: i16 = 100;
/// Half width of a young range, of an old one and of a sunken valley.
const RANGE: f32 = 15.0;
const WORN: f32 = 22.0;
const RIFT: f32 = 9.0;
/// Distance that lava covers around a hot spot.
const LAVA: f32 = 20.0;
/// Width over which the ground slopes from one plate down to a lower one.
const SLOPE: f32 = 34.0;
/// How low a plate of the sea lies, and how many of the plates do.
const OCEAN: f32 = -6.5;
const WET: f32 = 0.42;
/// Below this, a plate alone would put the ground under the sea.
const DROWNED: f32 = -2.3;
/// Width of the sea around the edge of the planet, and how deep it is there.
const RIM: f32 = 62.0;
const RIM_DEPTH: f32 = 14.0;
/// Volcanoes of a row of islands: their place in it, how wide and how high. The oldest have sunk.
const ISLE_STEP: f32 = 9.0;
const ISLES: [(f32, f32, f32); 5] = [
    (0.0, 8.0, 10.5),
    (1.0, 7.0, 9.2),
    (2.0, 6.0, 8.2),
    (3.0, 5.5, 7.4),
    (4.0, 5.0, 6.8),
];
/// How often an unsuitable set of plates is drawn again.
const DRAWS: i16 = 60;

struct Plate {
    x: f32,
    y: f32,
    /// Its movement, east and south.
    east: f32,
    south: f32,
    /// How high it floats, in levels. The plates of the sea are heavy and lie low.
    base: f32,
    ocean: bool,
}

/// What the plates do to one place. The shares go from 0 to 1.
#[derive(Clone, Copy, Default)]
struct Force {
    base: f32,
    young: f32,
    old: f32,
    rift: f32,
    lava: f32,
    /// Height of an island volcano, in levels.
    isle: f32,
    /// The plate that carries the place.
    plate: usize,
}

impl Force {
    fn province(self) -> Province {
        if self.lava > 0.12 || self.isle > 0.6 || self.rift > 0.3 {
            Province::Lava
        } else if self.young > 0.2 && self.young >= self.old {
            Province::Belt
        } else if self.old > 0.25 {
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
    /// The number of the plate below.
    pub plate: Grid<u8>,
}

/// From 1 at the middle to 0 at the given distance.
fn fade(far: f32, width: f32) -> f32 {
    let share = (far / width).min(1.0);
    let rest = share.mul_add(-share, 1.0);
    rest * rest
}

struct Draw {
    plates: Vec<Plate>,
    /// Hot spots under the land, and the volcanoes of the sea with their width and height.
    hot: Vec<(f32, f32)>,
    isles: Vec<(f32, f32, f32, f32)>,
    turn: i16,
    seed: u16,
}

impl Draw {
    fn new(turn: i16, seed: u16) -> Self {
        // Each draw reads other numbers of the same seed.
        let luck = |u: i16, v: i16, purpose| {
            chance(u.saturating_add(turn.saturating_mul(16)), v, purpose, seed)
        };
        let plates: Vec<_> = (-3..=3)
            .flat_map(|v| (-3..=3).map(move |u| (u, v)))
            .map(|(u, v)| {
                let place = |along: i16, purpose| {
                    let shift = luck(u, v, purpose).mul_add(0.9, -0.45);
                    (f32::from(along) + shift) * f32::from(SPAN)
                };
                let ocean = luck(u, v, 51) < WET;
                Plate {
                    x: place(u, 35),
                    y: place(v, 36),
                    east: luck(u, v, 41).mul_add(2.0, -1.0),
                    south: luck(u, v, 42).mul_add(2.0, -1.0),
                    base: luck(u, v, 43).mul_add(1.6, if ocean { OCEAN } else { -0.8 }),
                    ocean,
                }
            })
            .collect();
        // Islands trail behind a hot spot in the way that their plate moves.
        let isles = plates
            .iter()
            .filter(|p| p.ocean)
            .flat_map(|p| {
                let step = ISLE_STEP / length(p.east, p.south).max(0.1);
                ISLES.iter().map(move |(order, width, high)| {
                    let along = (order - 2.0) * step;
                    (
                        along.mul_add(p.east, p.x),
                        along.mul_add(p.south, p.y),
                        *width,
                        *high,
                    )
                })
            })
            .collect();
        let spot = |n, purpose| luck(n, 9, purpose).mul_add(380.0, -190.0);
        Self {
            plates,
            hot: (0..5).map(|n| (spot(n, 44), spot(n, 45))).collect(),
            isles,
            turn,
            seed,
        }
    }

    fn force(&self, x: i16, y: i16) -> Force {
        let seed = self.seed;
        let (u, v) = (f32::from(x), f32::from(y));
        let bend = |purpose| {
            let fine = smooth(u, v, 11.0, purpose, seed) * 5.0;
            smooth(u, v, 42.0, purpose, seed).mul_add(20.0, fine)
        };
        let edge = f32::from(HIGH) - u.abs().max(v.abs());
        // Halfway between a square and a disk, and as ragged as a coast.
        let round = f32::from(HIGH).mul_add(1.12, -length(u, v));
        let inlets = rough(u, v, 90.0, 3, 59, seed) * 60.0;
        let rim = (round.min(edge) + inlets).min(edge * 2.0);
        let rim = (1.0 - rim / RIM).max(0.0);
        let (u, v) = (u + bend(37), v + bend(38));
        let away = |p: &Plate| length(p.x - u, p.y - v);
        let nearest = self
            .plates
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| away(a).total_cmp(&away(b)));
        let Some((own, plate)) = nearest else {
            return Force::default();
        };
        let closest = |spots: &[(f32, f32)]| {
            let far = spots.iter().map(|(a, b)| length(a - u, b - v));
            far.fold(LAVA, f32::min)
        };
        let peak =
            |(a, b, width, high): &(f32, f32, f32, f32)| high * fade(length(a - u, b - v), *width);
        let mut force = Force {
            lava: fade(closest(&self.hot), LAVA),
            plate: own,
            isle: self.isles.iter().map(peak).fold(0.0, f32::max),
            ..Force::default()
        };
        // Heights of the plates around, by how close they are.
        let (mut heights, mut weights) = (plate.base, 1.0);
        for (index, other) in self.plates.iter().enumerate() {
            let (dx, dy) = (other.x - plate.x, other.y - plate.y);
            let gap = length(dx, dy);
            if index == own || gap > 320.0 {
                continue;
            }
            let far = away(other).mul_add(away(other), -(away(plate) * away(plate))) / (2.0 * gap);
            if far > SLOPE {
                continue;
            }
            let weight = fade(far.max(0.0), SLOPE);
            heights = other.base.mul_add(weight, heights);
            weights += weight;
            let closing =
                (plate.east - other.east).mul_add(dx, (plate.south - other.south) * dy) / gap;
            // Both sides of a border must agree on its age.
            let (low, high) = (index.min(own), index.max(own));
            let pair = low.saturating_mul(64).saturating_add(high);
            let old = chance(i16::try_from(pair).unwrap_or(0), self.turn, 46, seed) < 0.38;
            let push = ((closing.abs() - 0.15) * 1.7).clamp(0.0, 1.0);
            if closing < 0.0 {
                force.rift = force.rift.max(push * fade(far, RIFT));
            } else if old {
                force.old = force.old.max(push * fade(far, WORN));
            } else {
                force.young = force.young.max(push * fade(far, RANGE));
            }
        }
        force.base = (rim * rim).mul_add(-RIM_DEPTH, heights / weights);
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
        (460..=720).contains(&sea) && basin >= 130 && belt >= 40 && shield >= 30 && lava >= 25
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
        // Lava piles up into a low dome with a cone in the middle.
        let dome = force.lava.mul_add(1.8, force.lava.powi(6) * 3.2) + force.isle;
        let folds = force.old.mul_add(3.2, force.young * 5.0);
        lift.set(x, y, force.rift.mul_add(-3.4, force.base + dome + folds));
        sharp.set(x, y, force.young);
        plate.set(x, y, u8::try_from(force.plate).unwrap_or(0));
        province.set(x, y, force.province());
    }
    // Where three plates meet, their borders do not quite agree.
    Plates {
        lift: blur(&lift, 1),
        sharp: blur(&sharp, 1),
        province,
        plate,
    }
}
