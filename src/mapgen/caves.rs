//! Floors of caves one above the other, and the sloped tunnels that join them to each other and to
//! the surface. On a hillside a cave may also open straight into the slope.

use super::{
    links::{Zones, plain},
    noise::{chance, columns, roll, rough, smooth},
};
use crate::world::{BOTTOM, Block, Cell, Direction, Province, SIDES, TOP, Terrain, World};
use std::collections::HashSet;

/// Levels from one floor to the next, and the level of the first one below the lowest ground.
const GAP: i16 = 10;
const FIRST: i16 = -4;
/// Smaller caves are filled again.
const SMALL: u32 = 60;
/// How many levels of a tunnel to the surface lie open to the sky.
const TRENCH: i16 = 3;
/// Longest way from a cave out through a hillside.
const GATE: i16 = 7;

/// The levels that may hold caves, from the highest.
pub fn floors(world: &World) -> Vec<i16> {
    let highest = columns()
        .filter_map(|(x, y)| Some(world.column(x, y)?.ground))
        .max()
        .unwrap_or(0);
    let mut floors: Vec<_> = (BOTTOM.saturating_add(1)..=highest)
        .filter(|z| z.saturating_sub(FIRST).rem_euclid(GAP) == 0)
        .collect();
    floors.reverse();
    floors
}

/// Water widens caves in limestone and sandstone. Lava leaves tunnels, and other rock has few.
const fn hollowness(province: Province) -> f32 {
    match province {
        Province::Basin => 0.012,
        Province::Lava => 0.0,
        Province::Belt => -0.008,
        Province::Shield => -0.016,
    }
}

pub fn hollow(world: &mut World, floors: &[i16]) {
    let seed = world.seed;
    for (floor, turn) in floors.iter().copied().zip((0..6_u8).cycle()) {
        let purpose = turn.wrapping_add(15);
        // Floors with the same purpose lie at another place of the noise.
        let shift = f32::from(floor) * 37.0;
        for (x, y) in columns() {
            let Some(column) = world.column(x, y) else {
                continue;
            };
            if column.ground < floor.saturating_add(3) {
                continue;
            }
            let (u, v) = (f32::from(x) + shift, f32::from(y));
            // Galleries follow the zero line of the noise, and halls fill its high ground.
            let ease = hollowness(column.province);
            let live = smooth(u, v, 95.0, purpose.wrapping_add(8), seed) > ease.mul_add(-8.0, -0.1);
            if !live {
                continue;
            }
            let gallery = rough(u, v, 38.0, 2, purpose, seed).abs() < 0.05 + ease;
            let hall = || {
                let grain = smooth(u, v, 5.0, purpose, seed);
                let broad = smooth(u, v, 30.0, purpose.wrapping_add(100), seed);
                grain.mul_add(0.12, broad) > 0.55 - ease
            };
            if gallery || hall() {
                world.set(Cell(x, y, floor), Block::Floor(Terrain::Stone));
            }
        }
    }
    let mut zones = Zones::of(world);
    for floor in floors {
        for (x, y) in columns() {
            let cell = Cell(x, y, *floor);
            if world.block(cell) == Some(Block::Floor(Terrain::Stone)) && zones.size(cell) < SMALL {
                let above = world.block(cell.offset((0, 0), 1));
                world.set(cell, above.unwrap_or(Block::Air));
            }
        }
    }
}

/// Digs straight out of the caves that come close to a slope.
fn open_hillsides(world: &mut World, zones: &mut Zones, floors: &[i16]) -> Vec<Cell> {
    let seed = world.seed;
    let mut mouths = Vec::new();
    let mut taken = HashSet::new();
    for floor in floors.iter().copied() {
        for (x, y) in columns() {
            let foot = Cell(x, y, floor);
            if world.block(foot) != Some(Block::Floor(Terrain::Stone))
                || roll(x, y, 38, seed) % 3 > 0
            {
                continue;
            }
            let sector = (x.div_euclid(40), y.div_euclid(40), floor);
            if taken.contains(&sector) {
                continue;
            }
            for way in SIDES {
                let along =
                    |by: i16| foot.offset((way.0.saturating_mul(by), way.1.saturating_mul(by)), 0);
                // The first cell that is not rock must be open ground under the sky.
                let end = (1..=GATE).find(|by| !world.block(along(*by)).is_some_and(Block::solid));
                let Some(end) = end.filter(|by| *by > 1) else {
                    continue;
                };
                let out = along(end);
                if !plain(world.block(out)) || !world.outdoors(out) {
                    continue;
                }
                for by in 1..end {
                    let cell = along(by);
                    // Where the roof would be thinner than a level, the way lies open to the sky.
                    let ground = world.top(cell.0, cell.1, TOP).map_or(floor, |(c, _)| c.2);
                    if ground <= floor.saturating_add(1) {
                        world.set(cell.offset((0, 0), 1), Block::Air);
                    }
                    world.set(cell, Block::Floor(Terrain::Stone));
                }
                zones.join(foot, out);
                mouths.push(out);
                taken.insert(sector);
                break;
            }
        }
    }
    mouths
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
pub fn link(world: &mut World, zones: &mut Zones, floors: &[i16]) -> Vec<Cell> {
    let seed = world.seed;
    let mut used = HashSet::new();
    let mut mouths = open_hillsides(world, zones, floors);
    // From the surface down, so that each floor of caves joins one that is already reached.
    for floor in floors.iter().copied() {
        let mut tunnels = Vec::new();
        for (x, y) in columns() {
            let foot = Cell(x, y, floor);
            if world.block(foot) != Some(Block::Floor(Terrain::Stone)) {
                continue;
            }
            let ground = world.column(x, y).map_or(0, |c| c.ground);
            for way in SIDES {
                if !world.block(foot.offset(way, 0)).is_some_and(Block::solid) {
                    continue;
                }
                let near = ground.saturating_sub(floor) <= 12;
                let exits = (2..=9_i16).filter(|_| near).map(|climb| (climb, true));
                for (climb, exit) in exits.chain([(GAP, false)]) {
                    let tunnel = Tunnel {
                        foot,
                        way,
                        climb,
                        exit,
                    };
                    if tunnel.fits(world, &used) {
                        tunnels.push(tunnel);
                    }
                }
            }
        }
        tunnels.sort_by_key(|t| (!t.exit, roll(t.foot.0, t.foot.1, 18, seed)));
        let mut sectors = HashSet::new();
        for tunnel in tunnels {
            let end = tunnel.landing(tunnel.foot);
            let spacing = if tunnel.exit { 60 } else { 52 };
            let sector = (
                tunnel.foot.0.div_euclid(spacing),
                tunnel.foot.1.div_euclid(spacing),
                tunnel.exit,
            );
            let wanted = !sectors.contains(&sector) && chance(sector.0, sector.1, 19, seed) < 0.6;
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
