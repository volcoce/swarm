//! Turns the closest view of the ground into levels: where water stands, how banks and cliffs rise
//! above it, and which biome covers each column.

use super::{
    geology,
    noise::{Anchor, Grid, columns, disk},
    planet::Planet,
    scene::{AREA, Scene, Shore, Stream, shores},
    springs,
    water::AROUND,
};
use crate::{
    region::{Region, Salt, Zone},
    swim::speed,
    world::{Province, STEP, Turn},
};

/// Depth of the sea, in meters, down to which its bed shows.
const SHELF: f32 = -9.0;
/// The furthest that a flood goes from its river, in columns.
const PLAIN: u8 = 24;
/// The highest level of a planet.
const SUMMIT: i16 = 5_000;

pub struct Relief {
    /// Ground level, or water level where there is water.
    pub level: Grid<i16>,
    pub water: Grid<bool>,
    pub region: Grid<Region>,
    /// The closest fresh water.
    pub shore: Grid<Shore>,
    pub province: Grid<Province>,
    /// The salt of the water, and the distance to the closest salt water of a river or a lake.
    pub salt: Grid<Salt>,
    pub spray: Grid<Shore>,
    /// Distance from the water of a column to the closest bank.
    pub bank: Grid<Shore>,
    pub stream: Grid<Option<Stream>>,
    /// The height of the closest river at which a column is flooded or runs dry.
    pub turn: Grid<Option<Turn>>,
    /// Sea that stays frozen, and sea whose bottom is close.
    pub ice: Grid<bool>,
    pub shallow: Grid<bool>,
    /// Level of the land as a whole.
    pub broad: Grid<i16>,
    /// Levels from the sea to level 0.
    pub datum: i16,
}

/// The level of a height in meters above the sea.
fn level_of(height: f32) -> i16 {
    let (mut low, mut high) = (0, SUMMIT);
    while low < high {
        let middle = low.saturating_add(high).saturating_add(1).div_euclid(2);
        if f32::from(middle) * AREA <= height {
            low = middle;
        } else {
            high = middle.saturating_sub(1);
        }
    }
    low
}

pub fn shape(planet: &Planet, scene: &Scene) -> Relief {
    let get = |grid: &Grid<f32>, x, y| grid.get(x, y).unwrap_or(0.0);
    let is = |grid: &Grid<bool>, x, y| grid.get(x, y) == Some(true);
    let lowest = columns()
        .map(|(x, y)| get(&scene.ground, x, y).max(0.0))
        .fold(f32::MAX, f32::min);
    let datum = level_of(lowest).div_euclid(STEP).saturating_mul(STEP);
    let mut water =
        Grid::from_fn(|x, y| is(&scene.sea, x, y) || is(&scene.lake, x, y) || is(&scene.wet, x, y));
    let mut level = Grid::from_fn(|x, y| {
        let own = get(&scene.ground, x, y).max(0.0);
        let shore = scene.shore.get(x, y);
        // Banks climb gently away from the water, and water lies as high as its river.
        let height = match shore {
            Some(shore) if is(&scene.wet, x, y) => own.min(shore.height),
            Some(shore) if shore.far < 7.0 && !is(&water, x, y) => own.min(
                shore
                    .far
                    .mul_add(AREA * 0.7, shore.height.max(own.min(shore.height))),
            ),
            _ => own,
        };
        level_of(height).saturating_sub(datum)
    });
    raise_banks(&mut level, &water);
    lower_banks(&mut level, &water, scene.anchor);
    let region = regions(planet, scene, &level);
    add_pools(&mut water, &level, &region, scene.anchor);
    let broad = Grid::from_fn(|x, y| level_of(get(&scene.broad, x, y)).saturating_sub(datum));
    let mut stream = scene.stream.clone();
    let fed = rills(planet, scene, (&level, &broad), (&mut water, &region));
    for rill in &fed {
        stream.set(rill.at.0, rill.at.1, Some(rill.stream()));
    }
    // The rills cut into ground that may lie lower beside them.
    raise_banks(&mut level, &water);
    let ice = Grid::from_fn(|x, y| scene.ice(planet, x, y));
    for (x, y) in columns().filter(|(x, y)| is(&ice, *x, *y)) {
        water.set(x, y, false);
    }
    let salt = Grid::from_fn(|x, y| {
        let own = scene.brine.get(x, y).unwrap_or(Salt::Fresh);
        let marsh = region.get(x, y).is_some_and(|r| r.wetland() && r.salty());
        match own {
            _ if !is(&water, x, y) => Salt::Fresh,
            // The tide and the rain mix in the pools of a salt marsh.
            Salt::Fresh if marsh => Salt::Brackish,
            own => own,
        }
    });
    let fresh = |x, y| salt.get(x, y) == Some(Salt::Fresh);
    let shore = shores(|x, y| is(&water, x, y) && fresh(x, y), &scene.ground);
    let spray = shores(
        |x, y| is(&water, x, y) && !fresh(x, y) && !is(&scene.sea, x, y),
        &scene.ground,
    );
    let bank = shores(|x, y| !is(&water, x, y), &scene.ground);
    // The closest water of any kind keeps a marsh wet.
    let wet = |x: i16, y: i16| {
        let far = |grid: &Grid<Shore>| grid.get(x, y).map_or(9_999.0, |s| s.far);
        far(&shore).min(far(&spray))
    };
    // A marsh without water is a meadow.
    let region = Grid::from_fn(|x, y| {
        let own = region
            .get(x, y)
            .unwrap_or(Region::Grassland(Zone::Temperate));
        let far = wet(x, y);
        if own.wetland() && far > 20.0 && scene.coast.get(x, y).is_none_or(|s| s.far > 20.0) {
            scene.biome(planet, x, y).1
        } else {
            own
        }
    });
    let mut turn = turns(scene, &level, &water, &salt);
    let mut shore = shore;
    sands(scene, (&level, &water, datum), &mut turn, &mut shore);
    sink(&mut turn, &fed, scene.anchor);
    Relief {
        turn,
        level,
        water,
        region,
        shore,
        spray,
        bank,
        salt,
        stream,
        province: scene.province.clone(),
        shallow: Grid::from_fn(|x, y| is(&scene.sea, x, y) && get(&scene.ground, x, y) > SHELF),
        ice,
        broad,
        datum,
    }
}

/// Ties the rills to the water table, below which they run dry.
fn sink(turn: &mut Grid<Option<Turn>>, fed: &[springs::Trickle], anchor: Anchor) {
    for rill in fed {
        let (x, y) = rill.at;
        // The lower end of a rill is the first to dry up, and some springs give out before others.
        let luck = anchor.smooth(f32::from(x), f32::from(y), 40.0, 173) * 0.2;
        let down = f32::from(rill.steps) * 0.02;
        let stage = -0.75 + luck + down;
        turn.set(
            x,
            y,
            Some(Turn {
                stage,
                flow: rill.stream().flow,
                spring: true,
                ..Turn::default()
            }),
        );
    }
}

/// Puts the springs of an area and their rills on the ground.
fn rills(
    planet: &Planet,
    scene: &Scene,
    (level, broad): (&Grid<i16>, &Grid<i16>),
    (water, region): (&mut Grid<bool>, &Grid<Region>),
) -> Vec<springs::Trickle> {
    let wet = shores(|x, y| water.get(x, y) == Some(true), &scene.ground);
    let far = Grid::from_fn(|x, y| wet.get(x, y).map_or(9_999.0, |shore| shore.far));
    let rock = |x: i16, y: i16, z: i16| {
        let own = level.get(x, y).unwrap_or(0);
        let middle = broad.get(x, y).unwrap_or(own);
        let province = scene.province.get(x, y).unwrap_or(Province::Basin);
        geology::layer(province, geology::cover(x, y, own, middle, scene.anchor), z)
    };
    let ground = springs::Ground {
        level,
        water,
        region,
        far: &far,
        rock: &rock,
        year: scene.year(planet, 0, 0),
        anchor: scene.anchor,
    };
    let found = ground.find();
    for rill in &found {
        water.set(rill.at.0, rill.at.1, true);
    }
    found
}

/// Floods cover all the low sand of an island, and the plants of the banks grow on it.
fn sands(
    scene: &Scene,
    (level, water, datum): (&Grid<i16>, &Grid<bool>, i16),
    turn: &mut Grid<Option<Turn>>,
    shore: &mut Grid<Shore>,
) {
    for (x, y) in columns() {
        let get = |grid: &Grid<f32>| grid.get(x, y).unwrap_or(0.0);
        let (low, flow) = (get(&scene.bars.low), get(&scene.bars.flow));
        let (Some(own), Some(ground)) = (shore.get(x, y), level.get(x, y)) else {
            continue;
        };
        let river = level_of(own.height).saturating_sub(datum);
        if low < 0.3 || flow <= 0.0 || river != ground || water.get(x, y) != Some(false) {
            continue;
        }
        let rise = 1.0 - low;
        let far = own.far.min(rise.mul_add(7.0, 0.5));
        shore.set(x, y, Shore { far, ..own });
        if turn.get(x, y).flatten().is_none() {
            let uneven = scene.anchor.smooth(f32::from(x), f32::from(y), 9.0, 46) * 0.4;
            let own = Turn {
                stage: rise.mul_add(1.6, 1.5 + uneven),
                flow,
                force: speed(flow, 1.0, 1.0) * 0.4,
                salt: Salt::Fresh,
                spring: false,
            };
            turn.set(x, y, Some(own));
        }
    }
}

/// Which columns a river leaves when it is low and covers when it is high. A flood spreads over the
/// ground that lies as low as the river, and goes no further than `PLAIN` columns from it.
fn turns(
    scene: &Scene,
    level: &Grid<i16>,
    water: &Grid<bool>,
    salt: &Grid<Salt>,
) -> Grid<Option<Turn>> {
    let stream = |x, y| {
        let stream = scene.stream.get(x, y).flatten();
        stream.filter(|_| water.get(x, y) == Some(true) && salt.get(x, y) != Some(Salt::Salty))
    };
    let mut turns = Grid::from_fn(|x, y| {
        let Stream { flow, middle, .. } = stream(x, y)?;
        // A large river is deep, and only leaves its banks.
        let deep = flow.max(0.01).sqrt().sqrt().mul_add(0.9, 1.0);
        let stage = middle.mul_add(-deep, -0.7);
        Some(Turn {
            stage,
            flow,
            force: speed(flow, 1.0, middle),
            salt: salt.get(x, y).unwrap_or(Salt::Fresh),
            spring: false,
        })
    });
    let mut edge: Vec<_> = columns()
        .filter(|(x, y)| turns.get(*x, *y).flatten().is_some())
        .collect();
    for far in 1..=PLAIN {
        let mut next = Vec::new();
        for (x, y) in edge {
            let Some(own) = turns.get(x, y).flatten() else {
                continue;
            };
            let Turn { flow, .. } = own;
            // Small rivers have little water to spread.
            let reach = flow.max(0.01).sqrt().mul_add(0.8, 3.0);
            let far = f32::from(far);
            if far > reach {
                continue;
            }
            for (dx, dy) in AROUND {
                let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
                let free = turns.get(u, v).is_some_and(|turn| turn.is_none());
                if free && water.get(u, v) == Some(false) && level.get(u, v) == level.get(x, y) {
                    let uneven = scene.anchor.smooth(f32::from(u), f32::from(v), 9.0, 46) * 0.4;
                    // The water slows down as it spreads.
                    let force = speed(flow, 1.0, 1.0) * (far / reach).mul_add(-0.8, 1.0);
                    let stage = (far / reach).mul_add(1.3, 1.1 + uneven);
                    turns.set(
                        u,
                        v,
                        Some(Turn {
                            stage,
                            force,
                            ..own
                        }),
                    );
                    next.push((u, v));
                }
            }
        }
        edge = next;
    }
    turns
}

fn regions(planet: &Planet, scene: &Scene, level: &Grid<i16>) -> Grid<Region> {
    let first = Grid::from_fn(|x, y| scene.biome(planet, x, y));
    // Scraps of wetland are too small to hold water.
    Grid::from_fn(|x, y| {
        let Some((own, drained)) = first.get(x, y) else {
            return Region::Grassland(Zone::Temperate);
        };
        if !own.wetland() {
            return own;
        }
        let (wet, all) = disk(x, y, 4).fold((0_u8, 0_u8), |(wet, all), (u, v, _)| {
            let same = first.get(u, v).is_some_and(|(r, _)| r.wetland())
                || scene.wet.get(u, v) == Some(true);
            (wet.saturating_add(u8::from(same)), all.saturating_add(1))
        });
        let own_level = level.get(x, y).unwrap_or(0);
        let level_ground = disk(x, y, 3)
            .filter_map(|(u, v, _)| level.get(u, v))
            .all(|z| z.abs_diff(own_level) <= 1);
        if !level_ground || f32::from(wet) < f32::from(all) * 0.6 {
            drained
        } else {
            own
        }
    })
}

/// Small pools in the marshes, on level ground. No part of a marsh is far from one.
fn add_pools(water: &mut Grid<bool>, level: &Grid<i16>, region: &Grid<Region>, anchor: Anchor) {
    let flat = |x: i16, y: i16| {
        region.get(x, y).is_some_and(Region::wetland)
            && AROUND.iter().all(|(dx, dy)| {
                level.get(x.saturating_add(*dx), y.saturating_add(*dy)) == level.get(x, y)
            })
    };
    for (x, y) in columns() {
        if anchor.smooth(f32::from(x), f32::from(y), 7.0, 8) > 0.36 && flat(x, y) {
            water.set(x, y, true);
        }
    }
    for (x, y) in columns() {
        if !flat(x, y) || disk(x, y, 14).any(|(u, v, _)| water.get(u, v) == Some(true)) {
            continue;
        }
        for (u, v, _) in disk(x, y, 1) {
            if flat(u, v) {
                water.set(u, v, true);
            }
        }
    }
}

/// Water would spill over ground lower than itself, so such ground is raised.
fn raise_banks(level: &mut Grid<i16>, water: &Grid<bool>) {
    for (x, y) in columns() {
        if water.get(x, y) != Some(true) {
            continue;
        }
        let Some(surface) = level.get(x, y) else {
            continue;
        };
        for (dx, dy) in AROUND {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if water.get(u, v) == Some(false) && level.get(u, v).is_some_and(|z| z < surface) {
                level.set(u, v, surface);
            }
        }
    }
}

/// In places the bank comes down to the water, so that it can be reached.
fn lower_banks(level: &mut Grid<i16>, water: &Grid<bool>, anchor: Anchor) {
    let banks = level.clone();
    for (x, y) in columns() {
        if water.get(x, y) != Some(false)
            || anchor.smooth(f32::from(x), f32::from(y), 11.0, 45) < 0.0
        {
            continue;
        }
        let close = disk(x, y, 2).filter(|(u, v, _)| water.get(*u, *v) == Some(true));
        let surface = close.filter_map(|(u, v, _)| banks.get(u, v)).max();
        let own = banks.get(x, y).unwrap_or(0);
        if let Some(surface) = surface.filter(|z| z.saturating_add(1) == own) {
            level.set(x, y, surface);
        }
    }
}
