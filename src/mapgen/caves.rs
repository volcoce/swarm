//! Three floors of caves, and the sloped tunnels that join them to each other and to the surface.

use super::{
    links::{Zones, plain},
    noise::{chance, columns, roll, rough, smooth},
};
use crate::world::{Block, Cell, Direction, SIDES, TOP, Terrain, World};
use std::collections::HashSet;

/// The levels that hold caves.
pub const FLOORS: [i16; 3] = [-2, -5, -8];
/// Smaller caves are filled again.
const SMALL: u32 = 60;
/// How many levels of a tunnel to the surface lie open to the sky.
const TRENCH: i16 = 3;

pub fn hollow(world: &mut World) {
    let seed = world.seed;
    for (floor, purpose) in FLOORS.into_iter().zip([15, 16, 17]) {
        for (x, y) in columns() {
            let (u, v) = (f32::from(x), f32::from(y));
            // Galleries follow the zero line of the noise, and halls fill its high ground.
            // Caves grow wider with depth.
            let depth = f32::from(floor) * -0.006;
            let gallery = rough(u, v, 34.0, 2, purpose, seed).abs() < 0.05 + depth;
            let hall = || {
                let grain = smooth(u, v, 5.0, purpose, seed);
                let broad = smooth(u, v, 24.0, purpose.wrapping_add(4), seed);
                grain.mul_add(0.12, broad) > 0.56 - depth
            };
            let live = || smooth(u, v, 95.0, purpose.wrapping_add(8), seed) > -0.22 - depth;
            if live() && (gallery || hall()) {
                world.set(Cell(x, y, floor), Block::Floor(Terrain::Stone));
            }
        }
    }
    let mut zones = Zones::of(world);
    for floor in FLOORS {
        for (x, y) in columns() {
            let cell = Cell(x, y, floor);
            if world.open(cell) && zones.size(cell) < SMALL {
                let above = world.block(cell.offset((0, 0), 1));
                world.set(cell, above.unwrap_or(Block::Air));
            }
        }
    }
}

/// A straight tunnel, two tiles wide, climbing from a cave floor.
#[derive(Clone, Copy)]
struct Tunnel {
    foot: Cell,
    way: Direction,
    climb: i16,
    /// Whether it comes out on the surface.
    exit: bool,
}

impl Tunnel {
    const fn lanes(self) -> [Cell; 2] {
        let (dx, dy) = self.way;
        [self.foot, self.foot.offset((dy.abs(), dx.abs()), 0)]
    }

    /// The ramp of a lane that lies a number of levels above its foot.
    const fn ramp(self, lane: Cell, step: i16) -> Cell {
        let far = step.saturating_add(1);
        lane.offset(
            (
                self.way.0.saturating_mul(far),
                self.way.1.saturating_mul(far),
            ),
            step,
        )
    }

    const fn landing(self, lane: Cell) -> Cell {
        self.ramp(lane, self.climb)
    }

    fn columns(self) -> impl Iterator<Item = (i16, i16)> {
        self.lanes().into_iter().flat_map(move |lane| {
            (-1..=self.climb).map(move |step| {
                let cell = self.ramp(lane, step);
                (cell.0, cell.1)
            })
        })
    }

    fn fits(self, world: &World, used: &HashSet<(i16, i16)>) -> bool {
        let solid = |cell| world.block(cell).is_some_and(Block::solid);
        let top = self.foot.2.saturating_add(self.climb);
        self.lanes().into_iter().all(|lane| {
            let foot = world.block(lane);
            let end = self.landing(lane);
            let arrives = if self.exit {
                plain(world.block(end)) && flat_around(world, end)
            } else {
                world.block(end) == Some(Block::Floor(Terrain::Stone))
            };
            (foot == Some(Block::Floor(Terrain::Stone)) || (lane != self.foot && solid(lane)))
                && arrives
                && (0..self.climb).all(|step| {
                    let ramp = self.ramp(lane, step);
                    let last = step.saturating_add(1) == self.climb;
                    let above = ramp.offset((0, 0), 1);
                    let surface = world.top(ramp.0, ramp.1, TOP).map(|(c, _)| c.2);
                    let cover = if self.exit && step >= self.climb.saturating_sub(TRENCH) {
                        surface == Some(top)
                            && plain(world.block(Cell(ramp.0, ramp.1, top)))
                            && flat_around(world, Cell(ramp.0, ramp.1, top))
                    } else {
                        surface.is_some_and(|z| z > above.2)
                    };
                    cover
                        && solid(ramp)
                        && solid(ramp.offset(self.way, 0))
                        && (solid(above) || (last && world.open(above)))
                })
        }) && self.columns().all(|c| !used.contains(&c))
    }

    fn dig(self, world: &mut World, used: &mut HashSet<(i16, i16)>) {
        let top = self.foot.2.saturating_add(self.climb);
        for lane in self.lanes() {
            world.set(lane, Block::Floor(Terrain::Stone));
            for step in 0..self.climb {
                let ramp = self.ramp(lane, step);
                world.set(ramp, Block::Ramp(self.way));
                let sky = self.exit && step >= self.climb.saturating_sub(TRENCH);
                let above = ramp.2.saturating_add(1);
                for z in above..=(if sky { top } else { above }) {
                    world.set(Cell(ramp.0, ramp.1, z), Block::Air);
                }
            }
        }
        used.extend(self.columns());
    }
}

/// Whether the ground around stays on one level, without ramps.
fn flat_around(world: &World, cell: Cell) -> bool {
    (-1..=1).all(|dy| {
        (-1..=1).all(|dx| {
            world
                .top(cell.0.saturating_add(dx), cell.1.saturating_add(dy), TOP)
                .is_some_and(|(c, b)| c.2 == cell.2 && matches!(b, Block::Floor(_)))
        })
    })
}

/// Digs the tunnels and gives the places where they reach the surface.
pub fn link(world: &mut World, zones: &mut Zones) -> Vec<Cell> {
    let seed = world.seed;
    let mut used = HashSet::new();
    let mut mouths = Vec::new();
    // From the surface down, so that each floor of caves joins one that is already reached.
    let above = [None, Some(-2), Some(-5)];
    for ((floor, above), spacing) in FLOORS.into_iter().zip(above).zip([44, 52, 60]) {
        let mut tunnels = Vec::new();
        for (x, y) in columns() {
            let foot = Cell(x, y, floor);
            if !world.open(foot) {
                continue;
            }
            for way in SIDES {
                if !world.block(foot.offset(way, 0)).is_some_and(Block::solid) {
                    continue;
                }
                let climbs = above.map_or(2..=6, |z: i16| {
                    let climb = z.saturating_sub(floor);
                    climb..=climb
                });
                for climb in climbs {
                    let tunnel = Tunnel {
                        foot,
                        way,
                        climb,
                        exit: above.is_none(),
                    };
                    if tunnel.fits(world, &used) {
                        tunnels.push(tunnel);
                    }
                }
            }
        }
        tunnels.sort_by_key(|t| roll(t.foot.0, t.foot.1, 18, seed));
        let mut sectors = HashSet::new();
        for tunnel in tunnels {
            let end = tunnel.landing(tunnel.foot);
            let sector = (
                tunnel.foot.0.div_euclid(spacing),
                tunnel.foot.1.div_euclid(spacing),
            );
            let wanted = !sectors.contains(&sector) && chance(sector.0, sector.1, 19, seed) < 0.7;
            if (wanted || !zones.joined(tunnel.foot, end)) && tunnel.fits(world, &used) {
                tunnel.dig(world, &mut used);
                zones.join(tunnel.foot, end);
                sectors.insert(sector);
                if tunnel.exit {
                    mouths.push(end);
                }
            }
        }
    }
    mouths
}
