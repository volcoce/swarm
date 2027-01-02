//! What the high water of a river leaves behind. The banks stay wet for some days, and the plants
//! count how long their roots had no air. All that depends only on the height of a bank above its
//! river, so that it is noted for some heights, and not for each column.

use crate::{
    frost::Nights,
    mapgen::{column, length},
    moist::{Kinds, Lie},
    world::Turn,
};

/// Heights that are followed, from the usual stage of the river up, and how many in a step of it.
const MARKS: usize = 25;
const EACH: f32 = 8.0;
/// Air temperature from which roots breathe. Plants that rest do not mind the water.
const AWAKE: f32 = 5.0;
/// Days that flood water takes to fill the first levels of a cave, and to leave them again.
const FILLS: f32 = 4.0;
const DRAINS: f32 = 45.0;
/// The mean sun of a day, as a share of one that always stands overhead, in which plants of the open
/// land have all the light they can use.
const BRIGHT: f32 = 0.29;

/// The height that is followed for a bank. It is never below it.
fn mark(stage: f32) -> Option<usize> {
    let mark = column((stage * EACH).ceil()).filter(|_| stage > 0.0)?;
    usize::try_from(mark).ok().filter(|mark| *mark < MARKS)
}

/// What was noted for the height of a bank, for small rivers and for great ones.
fn at([near, great]: &[[f32; MARKS]; 2], turn: Turn) -> f32 {
    let list = if turn.great() { great } else { near };
    let own = mark(turn.stage).and_then(|mark| list.get(mark));
    own.copied().unwrap_or(0.0)
}

/// The banks of a river. All times are real days.
#[derive(Clone, Copy, Debug)]
pub struct Tide {
    /// How much of the water the ground still holds, from 0 to 1.
    wet: [f32; MARKS],
    /// Days under water without a break while the plants grow, now and the most in the year.
    under: [f32; MARKS],
    most: [f32; MARKS],
    /// Floods in the year. One that comes back before the ground is half dry is still the same.
    times: [f32; MARKS],
    /// How far the water has gone into the ground behind, from 0 to 1.
    seep: [f32; MARKS],
}

impl Default for Tide {
    fn default() -> Self {
        Self {
            wet: [0.0; MARKS],
            under: [0.0; MARKS],
            most: [0.0; MARKS],
            times: [0.0; MARKS],
            seep: [0.0; MARKS],
        }
    }
}

impl Tide {
    /// Some days pass with the river at a stage.
    pub fn pass(&mut self, stage: f32, warmth: f32, days: f32) {
        // Two weeks dry the silt in spring, and one in summer. Frozen ground keeps its water.
        let dry = warmth.max(0.0).mul_add(0.005, 0.01) * days;
        let marks = self.wet.iter_mut().zip(&mut self.under).zip(&mut self.most);
        let marks = marks.zip(self.times.iter_mut().zip(&mut self.seep));
        let mut height = 0.0;
        for (((wet, under), most), (times, seep)) in marks {
            if stage >= height / EACH {
                if *wet < 0.5 {
                    *times += 1.0;
                }
                *wet = 1.0;
                *seep = (*seep + days / FILLS).min(1.0);
                if warmth > AWAKE {
                    *under += days;
                }
                *most = most.max(*under);
            } else {
                *wet = (*wet - dry).max(0.0);
                *under = 0.0;
                *seep = (*seep - days / DRAINS).max(0.0);
            }
            height += 1.0;
        }
    }

    /// How much water of the last flood the ground of a bank still holds, from 0 to 1.
    pub fn wet(&self, stage: f32) -> f32 {
        let wet = mark(stage).and_then(|mark| self.wet.get(mark));
        wet.copied().unwrap_or(0.0)
    }

    /// How much water has gone into a cave that opens on a bank, from 0 to 1.
    pub fn seep(&self, stage: f32) -> f32 {
        let seep = mark(stage).and_then(|mark| self.seep.get(mark));
        seep.copied().unwrap_or(0.0)
    }

    /// The longest floods of the year, which is over, and how many there were. One that still lasts
    /// goes on in the next year, and does not count again.
    const fn close(&mut self) -> ([f32; MARKS], [f32; MARKS]) {
        let times = std::mem::replace(&mut self.times, [0.0; MARKS]);
        (std::mem::replace(&mut self.most, self.under), times)
    }
}

/// What the plants remember of a year of weather.
#[derive(Clone, Debug, PartialEq)]
pub struct Ledger {
    /// The longest flood at each height, for small rivers and for great ones.
    floods: [[f32; MARKS]; 2],
    /// How many floods there were, at the same heights.
    times: [[f32; MARKS]; 2],
    /// The water in the ground while the plants grew, 1 for a usual year.
    pub water: f32,
    /// The same for each kind of ground, and how dry each one got, from 0 to 1.
    roots: Kinds,
    dry: Kinds,
    /// How high the water table stood, 1 for a usual year.
    pub table: f32,
    pub air: Air,
    /// The light of the days on which plants grow, 1 for all that they can use: on slopes that turn
    /// away from the sun, on flat ground, and on slopes that face it.
    sun: [f32; 3],
    pub nights: Nights,
}

/// What the wind, the warmth and the drought of a year came to. Winds blow east and south.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Air {
    /// The gust that was the most dangerous for the trees, and how full of water the ground was at
    /// that time, from 0 to 1.
    pub gale: (f32, f32),
    pub soaked: f32,
    /// The mean wind while the plants grow and carry seeds.
    pub breeze: (f32, f32),
    /// How dry the driest weeks were, from 0 to 1, and the wind of the dry weather.
    pub dry: f32,
    pub blaze: (f32, f32),
    /// How fast dead leaves and wood rot, 1 in a mild and damp climate.
    pub rot: f32,
    /// How full of water the air was while the plants grew, from 0 to 1.
    pub humid: f32,
}

impl Default for Air {
    /// A year without a wind of its own.
    fn default() -> Self {
        Self {
            gale: (USUAL_GALE, 0.0),
            soaked: 0.5,
            breeze: (0.0, 0.0),
            dry: 0.5,
            blaze: (0.0, 0.0),
            rot: 1.0,
            humid: 0.7,
        }
    }
}

/// How strong the worst gust of a usual year is.
const USUAL_GALE: f32 = 3.5;
/// Days of weather that make the ground dry enough to burn.
const PARCH: f32 = 20.0;

/// How much danger a gust brings. Roots hold less well in ground full of water.
fn danger((east, south): (f32, f32), soaked: f32) -> f32 {
    let force = length(east, south) / USUAL_GALE;
    force * force * soaked.mul_add(0.8, 0.6)
}

impl Air {
    /// How many times more trees the storms of the year bring down than those of a usual one.
    pub fn danger(&self) -> f32 {
        danger(self.gale, self.soaked).min(4.0)
    }
}

/// The weather of a year that is not over yet.
#[derive(Clone, Copy, Debug)]
pub struct Tally {
    /// The water in the ground while the plants grow: its sum, and the hours.
    store: (f32, f32),
    /// The same for each kind of ground, and how often it was looked at.
    roots: (Kinds, f32),
    /// How parched each kind is, and the most in the year.
    dries: (Kinds, Kinds),
    /// The water below the table: its sum, and the hours.
    table: (f32, f32),
    gale: (f32, f32),
    soaked: f32,
    breeze: (f32, f32),
    /// The hours of the year that were looked at, and those while the plants grow.
    hours: (f32, f32),
    /// How parched the ground is, and the most in the year.
    parched: f32,
    dry: f32,
    blaze: (f32, f32, f32),
    rot: f32,
    humid: f32,
    /// The sunlight on the three kinds of slopes while the plants grow, and the days.
    sun: ([f32; 3], f32),
}

/// How parched ground gets in some days of warm weather, from how full of water it is and how much
/// the air draws out of it.
fn parch(parched: f32, (warmth, draws): (f32, f32), full: f32, days: f32) -> f32 {
    let now = ((warmth - AWAKE) / 15.0).clamp(0.0, 1.0) * full.mul_add(-1.6, 1.0).max(0.0);
    // Dry air and wind dry the leaves and the grass too.
    let now = (now * draws).min(1.0);
    (now - parched).mul_add((days / PARCH).min(1.0), parched)
}

impl Default for Tally {
    fn default() -> Self {
        let none = Kinds::all(0.0);
        Self {
            store: (0.0, 0.0),
            roots: (none, 0.0),
            dries: (none, none),
            table: (0.0, 0.0),
            gale: (0.0, 0.0),
            soaked: 0.0,
            breeze: (0.0, 0.0),
            hours: (0.0, 0.0),
            parched: 0.0,
            dry: 0.0,
            blaze: (0.0, 0.0, 0.0),
            rot: 0.0,
            humid: 0.0,
            sun: ([0.0; 3], 0.0),
        }
    }
}

impl Tally {
    pub const fn parched(&self) -> f32 {
        self.parched
    }

    /// How full of water each kind of ground is, and how much lies below the table, for some days.
    pub fn soils(&mut self, (warmth, draws): (f32, f32), full: &Kinds, deep: f32, days: f32) {
        if warmth > AWAKE {
            self.roots.0.with(full, |sum, full| sum + full);
            self.roots.1 += 1.0;
        }
        let (now, most) = &mut self.dries;
        now.with(full, |parched, full| {
            parch(parched, (warmth, draws), full, days)
        });
        most.with(now, f32::max);
        self.table.0 += deep;
        self.table.1 += 1.0;
    }

    /// The mean water of each kind of ground while the plants grew, and that below the table.
    pub fn roots(&self) -> (Kinds, f32) {
        let (mut mean, hours) = self.roots;
        mean.with(&Kinds::all(hours.max(1.0)), |sum, hours| sum / hours);
        (mean, self.table.0 / self.table.1.max(1.0))
    }

    /// How dry each kind of ground got in the year, from 0 to 1.
    pub const fn dries(&self) -> Kinds {
        self.dries.1
    }

    /// The water in the ground in an hour.
    pub fn water(&mut self, warmth: f32, store: f32) {
        if warmth > AWAKE {
            self.store.0 += store;
            self.store.1 += 1.0;
        }
    }

    /// The wind, the temperature, how full of water the ground is, how much the air draws out of it
    /// and how humid it is, for some days.
    pub fn air(
        &mut self,
        wind: (f32, f32),
        warmth: f32,
        (full, draws, humid): (f32, f32, f32),
        days: f32,
    ) {
        if danger(wind, full) > danger(self.gale, self.soaked) {
            (self.gale, self.soaked) = (wind, full);
        }
        self.hours.0 += 1.0;
        if warmth > AWAKE {
            self.breeze = (self.breeze.0 + wind.0, self.breeze.1 + wind.1);
            self.hours.1 += 1.0;
            self.humid += humid;
        }
        self.parched = parch(self.parched, (warmth, draws), full, days);
        self.dry = self.dry.max(self.parched);
        // Most fires start in the driest days.
        let part = self.parched * self.parched * self.parched;
        self.blaze.0 += wind.0 * part;
        self.blaze.1 += wind.1 * part;
        self.blaze.2 += part;
        // Twice as fast for ten degrees more. It stops in the frost, and where all is dry. Without
        // air under water, it is slow again.
        if warmth > 0.0 {
            let damp = (full * 4.0).min(1.0).mul_add(0.9, 0.1);
            let choked = (full - 0.85).max(0.0).mul_add(-3.0, 1.0);
            self.rot += ((warmth - 11.0) * 0.07).exp() * damp * choked;
        }
    }

    /// The sunlight of a day on the three kinds of slopes.
    pub fn sun(&mut self, warmth: f32, doses: [f32; 3]) {
        if warmth > AWAKE {
            for (sum, dose) in self.sun.0.iter_mut().zip(doses) {
                *sum += dose;
            }
            self.sun.1 += 1.0;
        }
    }

    /// The light that the plants of the three kinds of slopes had in the year.
    pub fn light(&self) -> [f32; 3] {
        let (sums, days) = self.sun;
        if days <= 0.0 {
            return [1.0; 3];
        }
        sums.map(|sum| (sum / days / BRIGHT).clamp(0.4, 1.2))
    }

    /// The mean water in the ground while the plants grew.
    pub fn store(&self) -> f32 {
        self.store.0 / self.store.1.max(1.0)
    }

    /// The air of the year, which is over.
    pub fn close(&mut self) -> Air {
        let Self {
            gale,
            soaked,
            breeze,
            hours,
            dry,
            blaze,
            rot,
            parched,
            dries,
            humid,
            ..
        } = *self;
        *self = Self {
            parched,
            dries: (dries.0, Kinds::all(0.0)),
            ..Self::default()
        };
        let all = hours.1.max(1.0);
        let fires = blaze.2.max(1e-6);
        Air {
            gale,
            soaked,
            breeze: (breeze.0 / all, breeze.1 / all),
            dry,
            blaze: (blaze.0 / fires, blaze.1 / fires),
            rot: rot / hours.0.max(1.0),
            humid: humid / all,
        }
    }
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            floods: [[0.0; MARKS]; 2],
            times: [[0.0; MARKS]; 2],
            water: 1.0,
            roots: Kinds::all(1.0),
            dry: Kinds::all(1.0),
            table: 1.0,
            air: Air::default(),
            sun: [1.0; 3],
            nights: Nights::default(),
        }
    }
}

impl Ledger {
    pub fn of([near, great]: &mut [Tide; 2], water: f32) -> Self {
        let ((near, few), (great, many)) = (near.close(), great.close());
        Self {
            floods: [near, great],
            times: [few, many],
            water,
            roots: Kinds::all(water),
            ..Self::default()
        }
    }

    pub fn with(self, air: Air) -> Self {
        Self { air, ..self }
    }

    pub fn under_sun(self, sun: [f32; 3], nights: Nights) -> Self {
        Self {
            sun,
            nights,
            ..self
        }
    }

    /// The water of each kind of ground, how dry it got, and how high the water table stood.
    pub fn watered(self, roots: Kinds, dry: Kinds, table: f32) -> Self {
        Self {
            roots,
            dry,
            table,
            ..self
        }
    }

    /// The water that the roots of a place found in the year, 1 for a usual one. Where the water
    /// table is close, it makes up for the rain.
    pub fn drink(&self, lie: Lie, near: f32) -> f32 {
        let own = self.roots.at(lie);
        (self.table.max(own) - own).mul_add(near, own)
    }

    /// How dry the ground of a place got, 1 for flat ground that drains as most does, with as many
    /// trees over it.
    pub fn parched(&self, lie: Lie) -> f32 {
        let usual = self.dry.at(Lie {
            shade: lie.shade,
            ..Lie::default()
        });
        (self.dry.at(lie) / usual.max(0.05)).clamp(0.5, 1.5)
    }

    pub fn without_frost(self) -> Self {
        Self {
            nights: Nights::default(),
            ..self
        }
    }

    /// The light of the year on ground that faces the sun (1), lies flat or turns away (-1).
    pub const fn light(&self, facing: i8) -> f32 {
        let [shaded, flat, sunny] = self.sun;
        match facing {
            0 => flat,
            1.. => sunny,
            _ => shaded,
        }
    }

    /// A year with a flood of some days over all banks, and some water in the ground.
    #[cfg(test)]
    pub fn flood(days: f32, water: f32) -> Self {
        Self {
            floods: [[days; MARKS]; 2],
            times: [[if days > 0.0 { 1.0 } else { 0.0 }; MARKS]; 2],
            water,
            roots: Kinds::all(water),
            ..Self::default()
        }
    }

    /// Days that the longest flood of the year has covered a bank.
    pub fn under(&self, turn: Turn) -> f32 {
        at(&self.floods, turn)
    }

    /// How many floods have covered a bank in the year.
    pub fn times(&self, turn: Turn) -> f32 {
        at(&self.times, turn)
    }
}
