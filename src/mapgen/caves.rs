//! Floors of caves one above the other, and the sloped tunnels that join them to each other. Few
//! caves open to the sky: most of those that do lie at the foot of a slope, in rock that water
//! dissolves, close to the river that they once fed.

use super::{
    deposits::walk,
    geology::layer_at,
    kept,
    links::{Zones, plain},
    noise::{Grid, HIGH, LOW, columns, disk},
    scene::Shore,
};
use crate::world::{
    Block, Cell, DEEP, Direction, Province, Rock, SEEPS, SIDES, TOP, Terrain, World,
};
use std::collections::HashSet;

/// Levels from one floor to the next, and the height of the first one above the sea.
const GAP: i16 = 10;
const FIRST: i16 = 6;
/// The deepest floor, in levels below the ground.
const DEEPEST: i16 = 60;
/// Smaller caves are filled again.
const SMALL: u32 = 60;
/// How many levels of a tunnel to the surface lie open to the sky.
const TRENCH: i16 = 3;
/// Longest way from a cave out through a hillside.
const GATE: i16 = 16;
/// Levels of a slope above an entrance from which it no longer counts as steeper.
const STEEP: f32 = 8.0;
/// Distance to a river from which it no longer helps, in columns.
const SPRING: f32 = 40.0;
/// How likely a plot is to have an entrance, for its best place and at the most.
const OPEN: f32 = 0.8;
const MOST: f32 = 0.5;
/// What an entrance is worth that the player cannot see, behind its own slope.
const HIDDEN: f32 = 0.7;

/// The levels that may hold caves, from the highest.
pub fn floors(world: &World) -> Vec<i16> {
    let highest = columns()
        .filter_map(|(x, y)| Some(world.column(x, y)?.ground))
        .max()
        .unwrap_or(0);
    let mut floors: Vec<_> = (DEEP.saturating_add(1)..=highest)
        .filter(|z| {
            let high = z.saturating_add(world.datum);
            high.saturating_sub(FIRST).rem_euclid(GAP) == 0
        })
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

/// Digs the caves. They only fill some parts of the ground, unless they are wanted `everywhere`.
pub fn hollow(world: &mut World, floors: &[i16], everywhere: bool) {
    let anchor = world.anchor;
    for floor in floors.iter().copied() {
        let high = floor.saturating_add(world.datum);
        let turn = high.div_euclid(GAP).rem_euclid(6);
        let purpose = u8::try_from(turn).unwrap_or(0).wrapping_add(15);
        // Floors with the same purpose lie at another place of the noise.
        let shift = f32::from(high) * 37.0;
        for (x, y) in columns() {
            let Some(column) = world.column(x, y) else {
                continue;
            };
            let deep = column.ground.saturating_sub(floor);
            if !(3..=DEEPEST).contains(&deep) {
                continue;
            }
            let (u, v) = (f32::from(x) + shift, f32::from(y));
            // Galleries follow the zero line of the noise, and halls fill its high ground.
            let ease = hollowness(column.province);
            let live = everywhere
                || anchor.smooth(u, v, 95.0, purpose.wrapping_add(8)) > ease.mul_add(-8.0, -0.1);
            if !live {
                continue;
            }
            let gallery = anchor.rough(u, v, 38.0, 2, purpose).abs() < 0.05 + ease;
            let hall = || {
                // The grain never makes up for more than this.
                let broad = anchor.smooth(u, v, 30.0, purpose.wrapping_add(100));
                broad > 0.3 - ease && {
                    let grain = anchor.smooth(u, v, 5.0, purpose);
                    grain.mul_add(0.12, broad) > 0.55 - ease
                }
            };
            // A wall is left toward the slopes, which only the entrances go through.
            if (gallery || hall()) && buried(world, Cell(x, y, floor), 2) {
                world.set(Cell(x, y, floor), Block::Floor(Terrain::Stone));
            }
        }
    }
    let mut zones = Zones::of(world, |cell| {
        (LOW..=HIGH).contains(&cell.0) && (LOW..=HIGH).contains(&cell.1)
    });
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

/// Whether the ground around a cell lies over its roof.
fn buried(world: &World, cell: Cell, around: i16) -> bool {
    let roof = cell.2.saturating_add(1);
    disk(cell.0, cell.1, around).all(|(x, y, _)| {
        let column = world.column(x, y);
        column.is_some_and(|column| column.ground > roof)
    })
}

/// How easily a rock lets water and lava leave a way out.
const fn softness(rock: Rock) -> f32 {
    match rock {
        Rock::Limestone => 1.0,
        // Tubes of lava break open.
        Rock::Basalt => 0.5,
        Rock::Sandstone => 0.35,
        Rock::Slate | Rock::Gneiss => 0.12,
        _ => 0.06,
    }
}

/// A place where a cave can open to the sky.
pub struct Opening {
    /// The end of the cave, and the first cell outdoors.
    pub foot: Cell,
    pub out: Cell,
    way: Way,
    /// How well the rock and the relief suit it, from 0 to 1.
    pub score: f32,
}

#[derive(Clone, Copy)]
enum Way {
    /// Straight out of a slope, over some cells.
    Side(Direction, i16),
    /// Down a hole in flat ground.
    Hole(Tunnel),
}

impl Opening {
    /// Digs the way out, and gives the blocks that were there.
    pub fn dig(&self, world: &mut World) -> Vec<(Cell, Block)> {
        let blocks = match self.way {
            Way::Side(way, far) => self.gate(world, way, far),
            Way::Hole(tunnel) => tunnel.blocks(),
        };
        lay(world, blocks)
    }

    pub fn seep(&self, world: &mut World) {
        soak(world, self.foot, self.out);
    }

    fn gate(&self, world: &World, way: Direction, far: i16) -> Vec<(Cell, Block)> {
        let mut blocks = Vec::new();
        for by in 1..far {
            let cell = along(self.foot, way, by);
            // Where the roof would be thinner than a level, the way lies open to the sky.
            let ground = world.top(cell.0, cell.1, TOP).map_or(cell.2, |(c, _)| c.2);
            if ground <= cell.2.saturating_add(1) {
                blocks.push((cell.offset((0, 0), 1), Block::Air));
            }
            blocks.push((cell, Block::Floor(Terrain::Stone)));
        }
        blocks
    }
}

/// Lets the floods into a cave, if its way out lies where a river comes. A cave behind a wall of rock
/// stays dry, however close the river is.
pub fn soak(world: &mut World, foot: Cell, out: Cell) {
    let bank = world.column(out.0, out.1);
    let bank = bank.filter(|column| column.ground == out.2);
    let Some(turn) = bank.and_then(|c| c.turn).filter(|turn| turn.stage > 0.0) else {
        return;
    };
    // No further than the edge of the plot, which the end of the cave is this far from.
    let inside = walk(world, foot, GATE.unsigned_abs());
    for (cell, far) in walk(world, out, SEEPS) {
        let under = world
            .column(cell.0, cell.1)
            .is_some_and(|c| c.ground > cell.2);
        if under && inside.contains_key(&cell) {
            world.drench(cell, far, turn);
        }
    }
}

/// Puts blocks in their places, and gives those that were there, to be put back in the same way.
pub fn lay(world: &mut World, blocks: Vec<(Cell, Block)>) -> Vec<(Cell, Block)> {
    let mut before = Vec::new();
    for (cell, block) in blocks {
        before.extend(world.block(cell).map(|old| (cell, old)));
        world.set(cell, block);
    }
    before.reverse();
    before
}

const fn along(from: Cell, way: Direction, by: i16) -> Cell {
    from.offset((way.0.saturating_mul(by), way.1.saturating_mul(by)), 0)
}

/// The longest way down to a cave, in levels, and on a plain that has no other.
pub const CLIMB: i16 = 9;
pub const LONG: i16 = 16;

/// Every place where a cave can open, the best first. No hole goes further down than `most` levels.
pub fn openings(world: &World, floors: &[i16], shore: &Grid<Shore>, most: i16) -> Vec<Opening> {
    let anchor = world.anchor;
    let mut found = Vec::new();
    for floor in floors.iter().copied() {
        for (x, y) in columns().filter(|(x, y)| kept(*x, *y, GATE.saturating_add(1))) {
            let foot = Cell(x, y, floor);
            if world.block(foot) != Some(Block::Floor(Terrain::Stone)) {
                continue;
            }
            let soft = softness(layer_at(world, foot));
            // A river that runs close by has drained the cave, and its valley has cut it open.
            let drained = |cell: Cell| {
                let far = shore.get(cell.0, cell.1).map_or(SPRING, |s| s.far);
                (far / SPRING).min(1.0).mul_add(-0.4, 1.0)
            };
            for way in SIDES {
                if let Some((out, far)) = slope(world, foot, way) {
                    let high = (-12..=-1).filter_map(|by| {
                        let Cell(u, v, _) = along(out, way, by);
                        Some(world.column(u, v)?.ground.saturating_sub(floor))
                    });
                    let seen = if way == (0, 1) { 1.0 } else { HIDDEN };
                    let rise = f32::from(high.max().unwrap_or(0)) / STEEP;
                    found.push(Opening {
                        foot,
                        out,
                        way: Way::Side(way, far),
                        score: soft * rise.min(1.0).mul_add(0.8, 0.2) * drained(out) * seen,
                    });
                }
                for climb in 2..=most {
                    let hole = Tunnel {
                        foot,
                        way,
                        climb,
                        exit: true,
                    };
                    if hole.fits(world, &HashSet::new()) {
                        let out = hole.landing(foot);
                        found.push(Opening {
                            foot,
                            out,
                            way: Way::Hole(hole),
                            score: soft * 0.25 * drained(out),
                        });
                    }
                }
            }
        }
    }
    found.sort_by(|a, b| {
        let luck = |o: &Opening| (anchor.roll(o.out.0, o.out.1, 38), o.foot);
        b.score
            .total_cmp(&a.score)
            .then_with(|| luck(a).cmp(&luck(b)))
    });
    found
}

/// Opens the best place of a plot, if it has one and some luck.
pub fn open(world: &mut World, openings: &[Opening]) {
    let luck = world.anchor.chance(0, 0, 39);
    if let Some(best) = openings
        .first()
        .filter(|o| luck < (o.score * OPEN).min(MOST))
    {
        best.dig(world);
        best.seep(world);
    }
}

/// The ground outside a cave behind a slope, and how far it lies.
fn slope(world: &World, foot: Cell, way: Direction) -> Option<(Cell, i16)> {
    // The first cell that is not rock must be open ground under the sky.
    let end = (1..=GATE).find(|by| !world.block(along(foot, way, *by)).is_some_and(Block::solid));
    let far = end.filter(|by| *by > 1)?;
    let out = along(foot, way, far);
    let whole = (1..far).all(|by| spares_ramps(world, along(foot, way, by)));
    (whole && plain(world.block(out)) && world.outdoors(out)).then_some((out, far))
}

/// Whether a passage can go under a place without taking away a ramp or what it leads to.
fn spares_ramps(world: &World, cell: Cell) -> bool {
    let Some((top, block)) = world.top(cell.0, cell.1, TOP) else {
        return false;
    };
    top.2 > cell.2.saturating_add(1)
        || plain(Some(block))
            && SIDES.iter().all(|way| {
                let beside = cell.offset(*way, 0);
                [beside, beside.offset((0, 0), 1)]
                    .iter()
                    .all(|c| !matches!(world.block(*c), Some(Block::Ramp(_))))
            })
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
                        surface.is_some_and(|z| z > above.2) && buried(world, ramp, 1)
                    };
                    cover
                        && solid(ramp)
                        && solid(ramp.offset(self.way, 0))
                        && (solid(above) || (last && world.open(above)))
                })
        }) && self
            .columns()
            .all(|c| !used.contains(&c) && kept(c.0, c.1, 1))
    }

    fn blocks(self) -> Vec<(Cell, Block)> {
        let top = self.foot.2.saturating_add(self.climb);
        let mut blocks = Vec::new();
        for lane in self.lanes() {
            blocks.push((lane, Block::Floor(Terrain::Stone)));
            for step in 0..self.climb {
                let ramp = self.ramp(lane, step);
                blocks.push((ramp, Block::Ramp(self.way)));
                let sky = self.exit && step >= self.climb.saturating_sub(TRENCH);
                let above = ramp.2.saturating_add(1);
                for z in above..=(if sky { top } else { above }) {
                    blocks.push((Cell(ramp.0, ramp.1, z), Block::Air));
                }
            }
        }
        blocks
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

/// Digs the tunnels from each floor of caves to the next one.
pub fn link(world: &mut World, zones: &mut Zones, floors: &[i16]) {
    let anchor = world.anchor;
    let mut used = HashSet::new();
    for floor in floors.iter().copied() {
        let mut tunnels = Vec::new();
        for (x, y) in columns() {
            let foot = Cell(x, y, floor);
            if !kept(x, y, 1) || world.block(foot) != Some(Block::Floor(Terrain::Stone)) {
                continue;
            }
            for way in SIDES {
                let tunnel = Tunnel {
                    foot,
                    way,
                    climb: GAP,
                    exit: false,
                };
                if tunnel.fits(world, &used) {
                    tunnels.push(tunnel);
                }
            }
        }
        tunnels.sort_by_key(|t| anchor.roll(t.foot.0, t.foot.1, 18));
        let mut sectors = HashSet::new();
        for tunnel in tunnels {
            let end = tunnel.landing(tunnel.foot);
            let sector = (tunnel.foot.0.div_euclid(52), tunnel.foot.1.div_euclid(52));
            let wanted = !sectors.contains(&sector) && anchor.chance(sector.0, sector.1, 19) < 0.6;
            if (wanted || !zones.joined(tunnel.foot, end)) && tunnel.fits(world, &used) {
                lay(world, tunnel.blocks());
                used.extend(tunnel.columns());
                zones.join(tunnel.foot, end);
                sectors.insert(sector);
            }
        }
    }
}
