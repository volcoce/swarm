//! Builds hills, a river and connected caves from a seed.

use crate::world::{BOTTOM, Block, Cell, Direction, EDGE, SIDES, TOP, Terrain, World};
use std::collections::HashSet;

/// Level, center and radii of each cavern. They overlap so that ramps can join them.
const CAVERNS: [(i16, f32, f32, f32, f32); 3] = [
    (-1, 0.0, 15.0, 7.0, 6.0),
    (-2, -10.0, 18.0, 8.0, 6.0),
    (-3, -14.0, 10.0, 8.0, 6.0),
];

/// The ramps that link the surface to the caverns, and the side toward which each climbs.
const CAVE_RAMPS: [(Cell, Direction); 6] = [
    (Cell(-1, 7, -1), (0, -1)),
    (Cell(0, 7, -1), (0, -1)),
    (Cell(-5, 15, -2), (1, 0)),
    (Cell(-5, 16, -2), (1, 0)),
    (Cell(-12, 14, -3), (0, 1)),
    (Cell(-13, 14, -3), (0, 1)),
];

const PIT: (f32, f32) = (-0.5, 8.5);

pub fn hash(x: i16, y: i16, seed: u16) -> [u8; 4] {
    let [x_low, x_high] = x.to_le_bytes();
    let [y_low, y_high] = y.to_le_bytes();
    let n = u32::from_le_bytes([x_low, y_low, x_high, y_high])
        .wrapping_add(u32::from(seed))
        .wrapping_mul(2_654_435_761);
    (n ^ n.rotate_left(13)).to_le_bytes()
}

fn noise(cell: Cell, seed: u16) -> f32 {
    let [_, _, jitter, _] = hash(cell.0, cell.1, seed.wrapping_add_signed(cell.2));
    f32::from(jitter) / 255.0
}

fn phase(seed: u16) -> f32 {
    f32::from(seed % 97)
}

/// Distance to the river bank, negative in the water.
fn bank(x: f32, y: f32, seed: u16) -> f32 {
    let wave = y.mul_add(0.18, phase(seed)).sin();
    let middle = 2.4f32.mul_add(wave, 11.0) + (y * 0.07).sin();
    (x - middle).abs() - 0.45f32.mul_add((y * 0.4).sin(), 1.8)
}

/// Ground level of a column. The start, the pit, the river and its crossings stay at zero.
fn height(x: f32, y: f32, seed: u16) -> i16 {
    let start = phase(seed);
    let landmark = (x + 15.0).hypot(y + 9.0).mul_add(-0.42, 4.9);
    let hills = (x.mul_add(0.11, start).sin() + y.mul_add(0.13, -start).cos()).mul_add(1.9, -0.4);
    let road_x = (-x).max(x - 17.0).max(0.0);
    let road_y = (y / 24.0).round().mul_add(-24.0, y);
    let rise = [
        bank(x, y, seed) - 1.5,
        x.hypot(y) - 7.0,
        (x - PIT.0).hypot(y - PIT.1) - 5.0,
        road_x.hypot(road_y) - 1.0,
    ]
    .into_iter()
    .fold(landmark.max(hills), |rise, room| rise.min(room * 0.5));
    (1..=TOP).rev().find(|z| f32::from(*z) <= rise).unwrap_or(0)
}

fn surface(cell: Cell, seed: u16) -> Terrain {
    use Terrain::{Bridge, Coal, Copper, Grass, Iron, Pine, River, Rock};
    let (x, y) = (f32::from(cell.0), f32::from(cell.1));
    let start = phase(seed);
    let noise = noise(Cell(cell.0, cell.1, 0), seed);
    let grove = x.mul_add(0.32, start).sin()
        + y.mul_add(0.48, -start).cos()
        + x.mul_add(0.22, y * 0.31).sin();
    let near = |u: f32, v: f32| (x - u).hypot(y - v) < 1.25 + noise;
    let crossing = cell.1 % 24 == 0;
    if bank(x, y, seed) < 0.0 {
        if crossing { Bridge } else { River }
    } else if x.hypot(y) < 5.0
        || (x - PIT.0).hypot(y - PIT.1) < 4.0
        || (crossing && (0.0..=17.0).contains(&x))
    {
        Grass
    } else if near(-7.0, -4.0) {
        Iron
    } else if near(-9.0, 4.0) {
        Copper
    } else if near(5.5, 5.0) {
        Coal
    } else if near(4.0, -6.0) {
        Rock
    } else if grove + noise > 2.0 || near(-6.0, 0.0) {
        Pine
    } else if grove - noise < -2.96 {
        Rock
    } else {
        Grass
    }
}

/// The floor of a cavern at this cell, or nothing where the rock is solid.
fn cavern(cell: Cell, seed: u16) -> Option<Terrain> {
    let (x, y) = (f32::from(cell.0), f32::from(cell.1));
    let noise = noise(cell, seed);
    let wobble = x.mul_add(0.9, phase(seed)).sin() * (y * 0.8).cos();
    let inside = CAVERNS.iter().any(|(z, u, v, w, h)| {
        *z == cell.2 && ((x - u) / w).hypot((y - v) / h) < 0.12f32.mul_add(wobble, 1.0)
    });
    let pit = cell.2 == -1 && (-2..=1).contains(&cell.0) && (7..=10).contains(&cell.1);
    let near = |u: f32, v: f32| (x - u).hypot(y - v) < 1.25 + noise;
    (inside || pit).then(|| match cell.2 {
        -1 if near(4.0, 17.0) => Terrain::Coal,
        -2 if near(-14.0, 19.0) => Terrain::Copper,
        -2 if near(-8.0, 21.0) => Terrain::Iron,
        -3 if near(-18.0, 9.0) => Terrain::Iron,
        -3 if near(-10.0, 8.0) => Terrain::Coal,
        _ => Terrain::Stone,
    })
}

pub fn fill(world: &mut World) {
    let seed = world.seed;
    for y in -EDGE..=EDGE {
        for x in -EDGE..=EDGE {
            let ground = height(f32::from(x), f32::from(y), seed);
            for z in BOTTOM..=ground {
                let cell = Cell(x, y, z);
                let block = if z == ground {
                    Block::Floor(surface(cell, seed))
                } else {
                    cavern(cell, seed).map_or(Block::Solid, Block::Floor)
                };
                world.set(cell, block);
            }
        }
    }
    dig_entrances(world);
    cut_hill_ramps(world);
}

fn dig_entrances(world: &mut World) {
    for y in 7..=10 {
        for x in -2..=1 {
            world.set(Cell(x, y, 0), Block::Air);
        }
    }
    for (cell, way) in CAVE_RAMPS {
        world.set(cell, Block::Ramp(way));
        world.set(cell.offset((0, 0), 1), Block::Air);
        world.set(cell.offset(way, 0), Block::Solid);
        let landing = if cell.2 == -1 {
            Terrain::Grass
        } else {
            Terrain::Stone
        };
        world.set(cell.offset(way, 1), Block::Floor(landing));
        let back = (way.0.saturating_neg(), way.1.saturating_neg());
        world.set(cell.offset(back, 0), Block::Floor(Terrain::Stone));
    }
}

fn can_climb(world: &World, cell: Cell, way: Direction) -> bool {
    let back = (way.0.saturating_neg(), way.1.saturating_neg());
    world.block(cell) == Some(Block::Floor(Terrain::Grass))
        && world.block(cell.offset((0, 0), 1)) == Some(Block::Air)
        && world.block(cell.offset(way, 0)) == Some(Block::Solid)
        && world.open(cell.offset(way, 1))
        && world.open(cell.offset(back, 0))
}

/// Scatters ramps over the slopes, then adds one wherever a terrace is still cut off.
fn cut_hill_ramps(world: &mut World) {
    let mut slopes = Vec::new();
    for y in -EDGE..=EDGE {
        for x in -EDGE..=EDGE {
            let Some((cell, _)) = world.top(x, y, TOP) else {
                continue;
            };
            for way in SIDES {
                if can_climb(world, cell, way) {
                    slopes.push((cell, way));
                }
            }
        }
    }
    for (cell, way) in &slopes {
        let [_, pick, _, _] = hash(cell.0.div_euclid(3), cell.1.div_euclid(3), world.seed);
        if pick < 64 && can_climb(world, *cell, *way) {
            world.set(*cell, Block::Ramp(*way));
        }
    }
    let mut reached = HashSet::from([Cell::default()]);
    let mut frontier = vec![Cell::default()];
    loop {
        while let Some(cell) = frontier.pop() {
            for (other, _) in world.neighbors(cell) {
                if reached.insert(other) {
                    frontier.push(other);
                }
            }
        }
        let missing = slopes.iter().find(|(cell, way)| {
            reached.contains(cell) != reached.contains(&cell.offset(*way, 1))
                && can_climb(world, *cell, *way)
        });
        let Some((cell, way)) = missing else {
            break;
        };
        world.set(*cell, Block::Ramp(*way));
        for end in [*cell, cell.offset(*way, 1)] {
            if reached.contains(&end) {
                frontier.push(end);
            }
        }
    }
}
