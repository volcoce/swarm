//! Plates that carry the land. Where two of them meet, the ground folds into a long mountain
//! range. Where they part, a valley sinks. Lava rises over a hot spot. Ranges that stopped
//! growing long ago are worn down to round hills of granite.

use super::noise::{Grid, chance, columns, length, smooth};
use crate::world::{HIGH, LOW, Province};

/// Distance between the middles of two plates, before chance moves them.
const SPAN: i16 = 176;
/// Half width of a young range, of an old one and of a sunken valley.
const RANGE: f32 = 40.0;
const WORN: f32 = 58.0;
const RIFT: f32 = 24.0;
/// Distance that lava covers around a hot spot.
const LAVA: f32 = 74.0;
/// How often an unsuitable set of plates is drawn again.
const DRAWS: i16 = 60;

struct Plate {
    x: f32,
    y: f32,
    /// Its movement, east and south.
    east: f32,
    south: f32,
    /// How high it floats, in levels.
    base: f32,
}

/// What the plates do to one column. The shares go from 0 to 1.
#[derive(Clone, Copy, Default)]
struct Force {
    base: f32,
    young: f32,
    old: f32,
    rift: f32,
    lava: f32,
}

impl Force {
    fn province(self) -> Province {
        if self.lava > 0.12 || self.rift > 0.3 {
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
}

/// From 1 at the middle to 0 at the given distance.
fn fade(far: f32, width: f32) -> f32 {
    let share = (far / width).min(1.0);
    let rest = share.mul_add(-share, 1.0);
    rest * rest
}

struct Draw {
    plates: Vec<Plate>,
    hot: (f32, f32),
    turn: i16,
    seed: u16,
}

impl Draw {
    fn new(turn: i16, seed: u16) -> Self {
        // Each draw reads other numbers of the same seed.
        let luck = |u: i16, v: i16, purpose| {
            chance(u.saturating_add(turn.saturating_mul(16)), v, purpose, seed)
        };
        let plates = (-1..=1)
            .flat_map(|v| (-1..=1).map(move |u| (u, v)))
            .map(|(u, v)| {
                let place = |along: i16, purpose| {
                    let shift = luck(u, v, purpose).mul_add(0.8, -0.4);
                    (f32::from(along) + shift) * f32::from(SPAN)
                };
                Plate {
                    x: place(u, 35),
                    y: place(v, 36),
                    east: luck(u, v, 41).mul_add(2.0, -1.0),
                    south: luck(u, v, 42).mul_add(2.0, -1.0),
                    base: luck(u, v, 43).mul_add(1.6, -0.8),
                }
            })
            .collect();
        let spot = |purpose| luck(9, 9, purpose).mul_add(360.0, -180.0);
        Self {
            plates,
            hot: (spot(44), spot(45)),
            turn,
            seed,
        }
    }

    fn force(&self, x: i16, y: i16) -> Force {
        let seed = self.seed;
        let (u, v) = (f32::from(x), f32::from(y));
        let bend = |purpose| {
            let fine = smooth(u, v, 24.0, purpose, seed) * 9.0;
            smooth(u, v, 80.0, purpose, seed).mul_add(34.0, fine)
        };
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
        let mut force = Force {
            base: plate.base,
            lava: fade(length(self.hot.0 - u, self.hot.1 - v), LAVA),
            ..Force::default()
        };
        for (index, other) in self.plates.iter().enumerate() {
            if index == own {
                continue;
            }
            let (dx, dy) = (other.x - plate.x, other.y - plate.y);
            let gap = length(dx, dy).max(1.0);
            let far = away(other).mul_add(away(other), -(away(plate) * away(plate))) / (2.0 * gap);
            let closing =
                (plate.east - other.east).mul_add(dx, (plate.south - other.south) * dy) / gap;
            // Both sides of a border must agree on its age.
            let pair = i16::try_from(
                index
                    .min(own)
                    .saturating_mul(9)
                    .saturating_add(index.max(own)),
            )
            .unwrap_or(0);
            let old = chance(pair, self.turn, 46, seed) < 0.4;
            let push = ((closing.abs() - 0.15) * 1.7).clamp(0.0, 1.0);
            if closing < 0.0 {
                force.rift = force.rift.max(push * fade(far, RIFT));
            } else if old {
                force.old = force.old.max(push * fade(far, WORN));
            } else {
                force.young = force.young.max(push * fade(far, RANGE));
            }
        }
        force
    }

    /// Whether this map would have enough of everything.
    fn suits(&self) -> bool {
        let mut counts = [0_u16; 5];
        let step = |v: &i16| v.rem_euclid(16) == 0;
        for (x, y) in (LOW..=HIGH)
            .filter(step)
            .flat_map(|y| (LOW..=HIGH).filter(step).map(move |x| (x, y)))
        {
            let force = self.force(x, y);
            let place = match force.province() {
                Province::Basin => 0,
                Province::Belt => 1,
                Province::Shield => 2,
                Province::Lava => 3,
            };
            for i in [Some(place), (force.rift > 0.4).then_some(4)] {
                if let Some(count) = i.and_then(|i| counts.get_mut(i)) {
                    *count = count.saturating_add(1);
                }
            }
        }
        // Out of 1024 places.
        let [basin, belt, shield, lava, rift] = counts;
        basin >= 330 && belt >= 110 && shield >= 70 && lava >= 70 && rift >= 12
    }
}

/// The average over a square around each column, taken along one axis and then the other.
fn blur(grid: &Grid<f32>, reach: i16) -> Grid<f32> {
    let along = |grid: &Grid<f32>, way: (i16, i16)| {
        Grid::from_fn(|x, y| {
            let mut sum = (0.0_f32, 0.0_f32);
            for i in reach.saturating_neg()..=reach {
                let at = (
                    x.saturating_add(way.0.saturating_mul(i)),
                    y.saturating_add(way.1.saturating_mul(i)),
                );
                if let Some(value) = grid.get(at.0, at.1) {
                    sum = (sum.0 + value, sum.1 + 1.0);
                }
            }
            sum.0 / sum.1.max(1.0)
        })
    };
    along(&along(grid, (1, 0)), (0, 1))
}

pub fn draw(seed: u16) -> Plates {
    // Like Dwarf Fortress, unsuitable worlds are thrown away.
    let draw = (0..DRAWS)
        .map(|turn| Draw::new(turn, seed))
        .find(Draw::suits)
        .unwrap_or_else(|| Draw::new(0, seed));
    let mut lift = Grid::new(0.0);
    let mut sharp = Grid::new(0.0);
    let mut province = Grid::new(Province::Basin);
    for (x, y) in columns() {
        let force = draw.force(x, y);
        // Lava piles up into a low dome with a cone in the middle.
        let dome = force.lava.mul_add(1.8, force.lava.powi(6) * 3.2);
        let folds = force.old.mul_add(3.2, force.young * 4.5);
        lift.set(x, y, force.rift.mul_add(-4.0, force.base + dome + folds));
        sharp.set(x, y, force.young);
        province.set(x, y, force.province());
    }
    // Where three plates meet, their borders do not quite agree.
    Plates {
        lift: blur(&lift, 5),
        sharp: blur(&sharp, 3),
        province,
    }
}
