//! How far a long piece of work has come. The work tells each step that it has finished, from
//! whatever thread it runs on, and a bar on the screen follows.

use std::{
    sync::atomic::{AtomicU32, Ordering},
    thread,
};

/// Plots around the first one, which are made side by side.
const AROUND: u32 = 8;

/// A step of the work. Work that takes longer needs a new step here, with the time it takes, and a
/// place in one of the lists below. A test checks that all steps of the lists are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The plates, the heights and the sea of a planet.
    Shape,
    /// A quarter of the work for the wind of a season.
    Wind,
    /// A tenth of the work for the currents of the sea.
    Currents,
    /// The warmth that the currents carry, and then what it does to the coasts.
    Heat,
    Coasts,
    Rain,
    Rivers,
    /// The ground that all maps read, and the climates and biomes on it.
    Biomes,
    /// The map of the planet.
    Map,
    /// The country around the start.
    Country,
    /// The heights and the water of a plot.
    Relief,
    /// A few years in the life of the plants of a plot.
    Plants,
    /// The ground of a plot, put down block by block.
    Blocks,
    /// The caves and the ores of a plot.
    Caves,
}

/// What a planet takes, and how many times.
const PLANET: [(Step, u32); 9] = [
    (Step::Shape, 1),
    (Step::Wind, 24),
    (Step::Currents, 10),
    (Step::Heat, 1),
    (Step::Coasts, 1),
    (Step::Rain, 2),
    (Step::Rivers, 1),
    (Step::Biomes, 1),
    (Step::Map, 1),
];

/// What a plot takes, and how many times.
const PLOT: [(Step, u32); 4] = [
    (Step::Relief, 1),
    (Step::Plants, 12),
    (Step::Blocks, 1),
    (Step::Caves, 1),
];

impl Step {
    /// About how long it takes, in milliseconds. Only the shares count.
    const fn cost(self) -> u32 {
        match self {
            Self::Shape => 400,
            Self::Wind => 53,
            Self::Currents => 97,
            Self::Heat => 250,
            Self::Coasts => 720,
            Self::Rain => 210,
            Self::Rivers => 360,
            Self::Biomes => 410,
            Self::Map => 900,
            Self::Country => 1_400,
            Self::Relief => 500,
            Self::Plants => 130,
            Self::Blocks => 700,
            Self::Caves => 800,
        }
    }
}

fn sum(steps: &[(Step, u32)]) -> u32 {
    steps
        .iter()
        .map(|(step, times)| step.cost().saturating_mul(*times))
        .fold(0, u32::saturating_add)
}

#[derive(Default)]
pub struct Progress {
    done: AtomicU32,
    total: u32,
    /// How much longer a step takes when it has nothing beside it: the other cores then wait.
    alone: u32,
}

impl Progress {
    /// The work for a planet and its map.
    pub fn planet() -> Self {
        Self {
            total: sum(&PLANET),
            alone: 1,
            ..Self::default()
        }
    }

    /// The work for the ground around a start: the first plot, then those around it all at once.
    pub fn ground() -> Self {
        Self::plots(AROUND)
    }

    /// The same for a saved game, which may be far from its start and needs all its plots then.
    pub fn whole_ground() -> Self {
        Self::plots(AROUND.saturating_add(1))
    }

    fn plots(around: u32) -> Self {
        let cores = thread::available_parallelism().map_or(1, usize::from);
        let alone = u32::try_from(cores).unwrap_or(AROUND).min(AROUND);
        let first = Step::Country.cost().saturating_add(sum(&PLOT));
        Self {
            total: first
                .saturating_mul(alone)
                .saturating_add(sum(&PLOT).saturating_mul(around)),
            alone,
            ..Self::default()
        }
    }

    /// A step is finished.
    pub fn tell(&self, step: Step) {
        self.done.fetch_add(step.cost(), Ordering::Relaxed);
    }

    /// A step is finished that had nothing beside it.
    pub fn tell_alone(&self, step: Step) {
        let cost = step.cost().saturating_mul(self.alone);
        self.done.fetch_add(cost, Ordering::Relaxed);
    }

    /// The share that is done, from 0 to 1.
    pub fn share(&self) -> f32 {
        // Steps are counted in tenths of a percent, which is finer than the bar on the screen.
        let parts = self.done.load(Ordering::Relaxed).saturating_mul(1_000);
        let parts = parts.checked_div(self.total).unwrap_or(0).min(1_000);
        f32::from(u16::try_from(parts).unwrap_or(1_000)) / 1_000.0
    }

    /// Whether the work has told its steps exactly.
    #[cfg(test)]
    pub fn whole(&self) -> bool {
        self.done.load(Ordering::Relaxed) == self.total
    }
}
