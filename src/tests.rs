use crate::{
    basin::Basin,
    camera::Camera,
    chart::{Chart, SIDE},
    fallen::Log,
    fire::Fire,
    frost::Nights,
    ground::{ground_color, region_color},
    growth::{BESIDE, Growth, Life, PACE, Site as Kind, Spot, TRUNK, stunted},
    keys::{Action, Keys, Layout},
    lay::{DEEP, LIFT, Lay},
    mapgen::{
        AREA, Anchor, Atlas, Bed, Climate, Course, Dry, Ground, INNER, Knot, LIMIT, Planet, Scene,
        Stream, Summer, TILE, Tile, WIDE, Year, column, columns, disk, length, soak, wandering,
    },
    moist::{Drains, Lie, Soils},
    plans::{Key, Plan},
    plants::{Habitat, Home, Layer, Look, Plant, homes, lands},
    player::Player,
    progress::{Progress, Step as Part},
    region::{Salt, Zone},
    scape::{Facing, Scape},
    sheets::{district_of, region_of, settle},
    sky::{Fall, Site, Sky},
    sun,
    tide::{Air, Ledger, Tide},
    timber::{self, DEPTH, SPREAD, Wood},
    view::{View, cell_at, flank_shows, veil},
    world::{
        BOTTOM, Block, Cell, Column, Direction, Grade, HIGH, LOW, Ore, PLOT, Province, Region,
        Rock, SIDES, TOP, Terrain, Turn, World,
    },
};
use macroquad::prelude::KeyCode;
use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::Entry},
    sync::{Arc, OnceLock},
};

const SEEDS: [u16; 6] = [0, 7, 42, 263, 701, u16::MAX];
const HOME: Cell = Cell(0, 0, 0);

/// Planets, and the area suggested on each of them, shared by all tests.
fn pairs() -> &'static [(Arc<Planet>, World)] {
    static PAIRS: OnceLock<Vec<(Arc<Planet>, World)>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for seed in SEEDS {
                jobs.push(scope.spawn(move || {
                    let planet = Arc::new(Planet::new(seed, &Progress::default()));
                    let world = settled(&planet, planet.suggest());
                    (planet, world)
                }));
            }
            jobs.into_iter().filter_map(|job| job.join().ok()).collect()
        })
    })
}

/// The area suggested around a tile.
fn settled(planet: &Arc<Planet>, tile: (i16, i16)) -> World {
    World::new(&Atlas::found(
        Arc::clone(planet),
        tile,
        None,
        None,
        Arc::default(),
    ))
}

/// Only the plot where the player would start, which is enough to look at the ground.
fn plot(planet: &Arc<Planet>, tile: (i16, i16)) -> World {
    let atlas = Atlas::found(Arc::clone(planet), tile, None, None, Arc::default());
    World::with(&atlas, std::iter::once((0, 0)))
}

fn planets() -> impl Iterator<Item = &'static Arc<Planet>> {
    pairs().iter().map(|(planet, _)| planet)
}

fn worlds() -> impl Iterator<Item = &'static World> {
    pairs().iter().map(|(_, world)| world)
}

/// Somewhere to live with as much as possible of one thing.
fn common_place(planet: &Planet, wanted: impl Fn(&Tile) -> bool) -> (i16, i16) {
    columns()
        .filter(|(x, y)| x.rem_euclid(12) == 0 && y.rem_euclid(12) == 0)
        .filter(|(x, y)| x.abs() <= LIMIT && y.abs() <= LIMIT)
        .filter(|place| planet.habitable(*place))
        .max_by_key(|place| planet.area(*place).filter(&wanted).count())
        .unwrap_or_default()
}

/// Every tile of a planet.
fn tiles(planet: &Planet) -> impl Iterator<Item = (i16, Tile)> + '_ {
    columns().filter_map(|(x, y)| Some((y, planet.tile(x, y)?)))
}

fn salt(world: &World, x: i16, y: i16) -> bool {
    world.region(x, y).is_some_and(Region::ocean)
}

fn plant(name: &str) -> Terrain {
    Plant::named(name).map_or(Terrain::Ground, Terrain::Plant)
}

/// A plain with a tree to the west, a hill to the north-west and a cave to the south.
fn sample() -> World {
    let mut world = World::empty(0);
    for y in -20..=20 {
        for x in -20..=20 {
            let hill = (-17..=-13).contains(&x) && (-11..=-7).contains(&y);
            let ground = if hill { 2 } else { 0 };
            for z in BOTTOM..ground {
                world.set(Cell(x, y, z), Block::Solid(Rock::Limestone));
            }
            world.set(Cell(x, y, ground), Block::Floor(Terrain::Ground));
            if (-3..=3).contains(&x) && (9..=15).contains(&y) {
                world.set(Cell(x, y, -1), Block::Floor(Terrain::Stone));
            }
        }
    }
    world.set(Cell(-6, 0, 0), Block::Floor(plant("Scots pine")));
    world.set(Cell(0, 8, 0), Block::Air);
    world.set(Cell(0, 8, -1), Block::Ramp((0, -1)));
    world
}

/// Every block of the map, without the parts that are all rock or all air.
fn blocks(world: &World) -> impl Iterator<Item = (Cell, Block)> + '_ {
    World::columns().flat_map(|(x, y)| world.detail(x, y))
}

/// The ground of every column, or what stands there.
fn tops(world: &World) -> impl Iterator<Item = (Cell, Block)> + '_ {
    World::columns().filter_map(|(x, y)| world.top(x, y, TOP))
}

/// Every cell that can be reached from the start, with its number of steps.
fn reach(world: &World) -> HashMap<Cell, u32> {
    let mut steps = HashMap::from([(world.start, 0_u32)]);
    let mut frontier = VecDeque::from([world.start]);
    while let Some(cell) = frontier.pop_front() {
        let next = steps.get(&cell).copied().unwrap_or(0).saturating_add(1);
        for (other, _) in world.neighbors(cell) {
            if let Entry::Vacant(slot) = steps.entry(other) {
                slot.insert(next);
                frontier.push_back(other);
            }
        }
    }
    steps
}

fn share(part: usize, whole: usize) -> f64 {
    let count = |n: usize| u32::try_from(n).map_or(f64::INFINITY, f64::from);
    count(part) / count(whole)
}

/// A number that changes with any block of the map.
fn print_of(world: &World) -> u64 {
    blocks(world).fold(0xcbf2_9ce4_8422_2325, |sum: u64, (_, block)| {
        let kind = match block {
            Block::Air => 1,
            Block::Solid(Rock::Earth) => 2,
            Block::Solid(Rock::Limestone) => 3,
            Block::Solid(Rock::Gneiss) => 4,
            Block::Solid(Rock::Granite) => 11,
            Block::Solid(Rock::Sandstone) => 12,
            Block::Solid(Rock::Slate) => 13,
            Block::Solid(Rock::Basalt) => 14,
            Block::Solid(Rock::Ore(..)) => 5,
            Block::Solid(Rock::Sand) => 15,
            Block::Ramp(_) => 6,
            Block::Floor(Terrain::Water) => 7,
            Block::Floor(Terrain::Deposit(..)) => 9,
            Block::Floor(Terrain::Ice) => 19,
            Block::Floor(Terrain::Plant(plant)) => u64::from(plant.number()).saturating_add(100),
            Block::Floor(Terrain::Trunk(plant, _)) => {
                u64::from(plant.number()).saturating_add(2_000)
            }
            Block::Floor(Terrain::Sapling(plant)) => {
                u64::from(plant.number()).saturating_add(1_000)
            }
            Block::Floor(_) => 10,
        };
        (sum ^ kind).wrapping_mul(0x0100_0000_01b3)
    })
}

fn walk(world: &World, player: &mut Player, way: (i16, i16), ticks: u8) {
    for _ in 0..ticks {
        player.tick(world, 0.1, Some(way), None);
    }
    for _ in 0..3 {
        player.tick(world, 0.1, None, None);
    }
}

#[test]
fn a_seed_always_gives_the_same_map() {
    let planet = Arc::new(Planet::new(263, &Progress::default()));
    let again = settled(&planet, planet.suggest());
    let known = worlds().find(|w| w.anchor.seed == 263);
    assert_eq!(known.map(print_of), Some(print_of(&again)));
    assert_eq!(known.map(|w| w.start), Some(again.start));
    let prints: HashSet<_> = worlds().map(print_of).collect();
    assert_eq!(prints.len(), SEEDS.len());
    // The same on every computer. Update this number when the generator changes.
    assert_eq!(print_of(&again), 2_854_653_466_802_001_812);
}

/// Each plot is drawn with a margin that belongs to its neighbors. They must agree on it, near the
/// start as well as far away.
#[test]
fn plots_go_on_where_the_others_end() {
    for planet in planets().take(2) {
        let atlas = Atlas::found(
            Arc::clone(planet),
            planet.suggest(),
            None,
            None,
            Arc::default(),
        );
        // The last one lies where the district of the start ends.
        let edge = 250_i16.saturating_sub(atlas.place().district.0);
        for at in [(0, 0), (13, -12), (edge.div_euclid(16), 1)] {
            let (own, next) = (
                atlas.draw(at, Some((0, 0))),
                atlas.draw((at.0 + 1, at.1), Some((0, 0))),
            );
            let level = |world: &World, x, y| {
                let column = world.column(x, y)?;
                Some((
                    column.ground.saturating_add(world.datum),
                    column.cover.saturating_add(world.datum),
                    column.region,
                    column
                        .turn
                        .map(|turn| (turn.flow.to_bits(), turn.salt, turn.spring)),
                    column.province,
                    column.salt,
                    column.stream.map(|s| s.flow.to_bits()),
                ))
            };
            for (x, y) in columns().filter(|(x, y)| (130..190).contains(x) && y.abs() <= 190) {
                let there = level(&next, x.saturating_sub(PLOT), y);
                assert_eq!(level(&own, x, y), there, "{} {at:?}: {x}, {y}", planet.seed);
                // The two count from other places, which changes the last digits.
                let turn = |world: &World, x, y| {
                    let turn = world.column(x, y).and_then(|column| column.turn);
                    turn.map_or((0.0, 0.0), |turn| (turn.stage, turn.force))
                };
                let (here, there) = (turn(&own, x, y), turn(&next, x.saturating_sub(PLOT), y));
                let apart = (here.0 - there.0).abs().max((here.1 - there.1).abs());
                assert!(apart < 1.0e-3, "{} {at:?}: {x}, {y}, {apart}", planet.seed);
            }
        }
    }
}

/// The ground left behind is the same when the player comes back.
#[test]
fn the_world_moves_along_and_comes_back() {
    let Some((planet, known)) = pairs().get(1) else {
        return;
    };
    let atlas = Atlas::found(
        Arc::clone(planet),
        planet.suggest(),
        None,
        None,
        Arc::default(),
    );
    let mut world = World::new(&atlas);
    assert_eq!(print_of(known), print_of(&world));
    let mut player = Player::at(world.start);
    for middle in [(1, 0), (2, 1), (9, 9), (1, 1), (0, 0)] {
        let plots = atlas.plots(world.missing(middle).into_iter(), &[]);
        player.shift(world.gather(&atlas, middle, &plots));
        assert_eq!(world.middle, middle);
        assert_eq!(player.cell, world.start);
        // What stood at the start still does.
        let near = middle.0.max(middle.1) <= 1;
        let before = known.block(known.start).filter(|_| near);
        assert_eq!(world.block(player.cell), before, "{middle:?}");
        assert!(World::columns().all(|(x, y)| world.top(x, y, TOP).is_some()));
    }
    assert_eq!(world.start, known.start);
    assert_eq!(print_of(known), print_of(&world));
}

#[test]
fn every_step_can_be_walked_back() {
    for world in worlds() {
        for cell in blocks(world).map(|(c, _)| c).filter(|c| world.open(*c)) {
            for (other, _) in world.neighbors(cell) {
                assert!(world.open(other));
                assert!(
                    world.neighbors(other).any(|(back, _)| back == cell),
                    "seed {}: {cell:?} to {other:?} is one way",
                    world.anchor.seed
                );
            }
        }
    }
}

#[test]
fn every_ramp_joins_two_levels() {
    for world in worlds() {
        for (cell, block) in blocks(world) {
            if let Block::Ramp(way) = block {
                let top = cell.offset(way, 1);
                assert_eq!(
                    world.step(cell, way),
                    Some(top),
                    "seed {}",
                    world.anchor.seed
                );
                assert_eq!(world.block(cell.offset((0, 0), 1)), Some(Block::Air));
            }
        }
    }
}

#[test]
fn columns_have_a_bottom_and_open_air_ends_on_a_floor() {
    for world in worlds() {
        for (cell, _) in blocks(world).filter(|(_, b)| *b == Block::Air) {
            let below = world.block(cell.offset((0, 0), -1));
            assert!(
                matches!(below, Some(Block::Air | Block::Floor(_) | Block::Ramp(_))),
                "seed {}: {cell:?}",
                world.anchor.seed
            );
        }
    }
}

#[test]
fn water_never_stands_above_its_banks() {
    for world in worlds() {
        for (cell, block) in tops(world) {
            if block != Block::Floor(Terrain::Water) {
                continue;
            }
            for (dx, dy) in SIDES {
                let next = world.top(cell.0.saturating_add(dx), cell.1.saturating_add(dy), TOP);
                if let Some((other, Block::Floor(kind))) = next {
                    let wet = kind == Terrain::Water;
                    assert!(
                        wet || other.2 >= cell.2,
                        "seed {}: {cell:?}",
                        world.anchor.seed
                    );
                }
            }
        }
    }
}

/// The columns of the land where the player starts, without the islands.
fn mainland(world: &World) -> HashSet<(i16, i16)> {
    let first = (world.start.0, world.start.1);
    let mut land = HashSet::from([first]);
    let mut frontier = vec![first];
    while let Some((x, y)) = frontier.pop() {
        for (dx, dy) in SIDES {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            if world.region(u, v).is_some_and(|r| !r.ocean()) && land.insert((u, v)) {
                frontier.push((u, v));
            }
        }
    }
    land
}

#[test]
fn almost_everything_on_the_mainland_can_be_reached_on_foot() {
    for world in worlds() {
        let (reached, land) = (reach(world), mainland(world));
        let open: Vec<_> = blocks(world)
            .filter(|(cell, block)| {
                block.open() && land.contains(&(cell.0, cell.1)) && world.outdoors(*cell)
            })
            .map(|(cell, _)| cell)
            .collect();
        let known = open.iter().filter(|c| reached.contains_key(c)).count();
        let part = share(known, open.len());
        assert!(open.len() > 2_000, "seed {}", world.anchor.seed);
        assert!(part > 0.9, "seed {}: {part:.3}", world.anchor.seed);
    }
}

/// Places of the plot in the middle where a step leads under a roof, those of one entrance
/// together.
fn entrances(world: &World) -> usize {
    let inside = |v: i16| v.saturating_mul(2).abs() < PLOT;
    let mut doors: Vec<_> = tops(world)
        .map(|(cell, _)| cell)
        .filter(|c| inside(c.0) && inside(c.1) && world.open(*c))
        .filter(|c| world.neighbors(*c).any(|(other, _)| !world.outdoors(other)))
        .collect();
    let mut count = 0_usize;
    while let Some(door) = doors.pop() {
        count = count.saturating_add(1);
        doors.retain(|c| c.0.abs_diff(door.0) > 3 || c.1.abs_diff(door.1) > 3);
    }
    count
}

/// The start has one way into the caves, and most of the ground has none.
#[test]
fn caves_seldom_open_to_the_sky() {
    for (planet, home) in pairs().iter().take(3) {
        let atlas = Atlas::found(
            Arc::clone(planet),
            planet.suggest(),
            None,
            None,
            Arc::default(),
        );
        let found = |at| entrances(&atlas.draw(at, Some((0, 0))));
        assert_eq!(entrances(home), 1, "{}", planet.seed);
        let others = [(3, 2), (-6, 5)].map(found);
        assert!(
            others.iter().all(|n| *n <= 1),
            "{}: {others:?}",
            planet.seed
        );
    }
}

/// Everything missing around the start of a map, where the cave may lie some steps further.
fn missing(world: &World, further: u32) -> Vec<String> {
    let steps = reach(world);
    let within = |limit: u32| steps.iter().filter(move |(_, n)| **n <= limit);
    let beside = |limit, fits: fn(Terrain) -> bool| {
        within(limit).any(|(c, _)| {
            SIDES.iter().any(|way| {
                // A river in flood brings its water closer.
                let other = c.offset(*way, 0);
                let block = world.block(other).map(|block| world.today(other, block));
                matches!(block, Some(Block::Floor(kind)) if fits(kind))
            })
        })
    };
    let mut found = Vec::new();
    // Only copper: iron, coal and gold lie deeper, where the rock has them.
    let copper = within(further.saturating_add(90)).any(|(c, _)| {
        let block = world.block(*c);
        matches!(block, Some(Block::Floor(Terrain::Deposit(Ore::Copper, _))))
    });
    found.push(("copper".to_owned(), copper));
    let water = beside(60, |kind| kind == Terrain::Water);
    found.push(("water".to_owned(), water));
    let food = beside(60, |kind| matches!(kind, Terrain::Plant(p) if p.food()));
    found.push(("food".to_owned(), food));
    let tree = beside(32, |kind| matches!(kind, Terrain::Plant(p) if p.wood()));
    found.push(("tree".to_owned(), tree));
    found.push((
        "cave".to_owned(),
        within(further.saturating_add(60)).any(|(c, _)| !world.outdoors(*c)),
    ));
    let free = world.neighbors(world.start).count() == 8;
    found.push(("open start".to_owned(), free));
    found
        .into_iter()
        .filter(|(_, seen)| !seen)
        .map(|(name, _)| format!("planet {}: no {name}", world.anchor.seed))
        .collect()
}

#[test]
fn the_essentials_are_close_to_every_start() {
    let missing: Vec<_> = worlds().flat_map(|world| missing(world, 0)).collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
#[ignore = "slow: many more maps, to run after a change to the generator"]
fn the_essentials_are_close_to_the_start_of_many_maps() {
    let missing: Vec<_> = std::thread::scope(|scope| {
        let mut jobs = Vec::new();
        for part in 0..4_u16 {
            jobs.push(scope.spawn(move || {
                (0..5_u16)
                    .map(|n| n.wrapping_mul(13_000).wrapping_add(part.wrapping_mul(331)))
                    .flat_map(|seed| {
                        let planet = Arc::new(Planet::new(seed, &Progress::default()));
                        // On a few maps no cave lies close to water.
                        missing(&plot(&planet, planet.suggest()), 80)
                    })
                    .collect::<Vec<_>>()
            }));
        }
        jobs.into_iter()
            .flat_map(|job| {
                job.join()
                    .unwrap_or_else(|_| vec!["a planet could not be made".to_owned()])
            })
            .collect()
    });
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn deposits_get_richer_away_from_the_start() {
    for world in worlds() {
        let (mut near, mut far) = ((0_usize, 0_usize), (0_usize, 0_usize));
        for (cell, block) in blocks(world) {
            let Block::Solid(Rock::Ore(_, grade)) = block else {
                continue;
            };
            let away = cell
                .0
                .abs_diff(world.start.0)
                .max(cell.1.abs_diff(world.start.1));
            let count = if away < 80 { &mut near } else { &mut far };
            count.0 = count.0.saturating_add(usize::from(grade == Grade::Rich));
            count.1 = count.1.saturating_add(1);
        }
        let (near, far) = (share(near.0, near.1), share(far.0, far.1));
        assert!(
            far > 0.15 && near < far * 0.7,
            "seed {}: {near} {far}",
            world.anchor.seed
        );
    }
}

#[test]
fn ore_never_lies_on_the_surface() {
    for world in worlds() {
        for (cell, block) in blocks(world) {
            if matches!(block, Block::Floor(Terrain::Deposit(..))) {
                assert!(!world.outdoors(cell), "seed {}", world.anchor.seed);
            }
        }
    }
}

#[test]
fn marshes_are_low_and_flat_and_next_to_water() {
    for world in worlds() {
        let marsh = |c: Cell| world.region(c.0, c.1).is_some_and(Region::wetland);
        // The water next to the edge may lie beyond it.
        let seen = |c: Cell| c.0.abs().max(c.1.abs()) < HIGH - 24;
        for (cell, _) in tops(world).filter(|(c, _)| seen(*c) && marsh(*c)) {
            // The mouth of a tunnel lies lower than the ground.
            let ground = world.column(cell.0, cell.1).map_or(0, |c| c.ground);
            let around = |reach: i16| {
                (-reach..=reach).flat_map(move |dy| {
                    (-reach..=reach)
                        .map(move |dx| (cell.0.saturating_add(dx), cell.1.saturating_add(dy)))
                })
            };
            // Two levels are 4 meters.
            assert!(
                around(2)
                    .filter_map(|(x, y)| world.column(x, y))
                    .all(|c| c.ground.abs_diff(ground) <= 2),
                "seed {}: {cell:?}",
                world.anchor.seed
            );
            let wet = around(24)
                .filter_map(|(x, y)| world.top(x, y, TOP))
                .any(|(c, b)| b == Block::Floor(Terrain::Water) && c.2.saturating_add(4) > cell.2);
            assert!(
                wet,
                "seed {} {:?}: {cell:?}",
                world.anchor.seed, world.place
            );
        }
    }
}

#[test]
fn granite_is_at_the_bottom_of_everything() {
    for world in worlds() {
        for (x, y) in World::columns() {
            let block = world.block(Cell(x, y, BOTTOM));
            // Or a vein or a cave in it. Under low ground the layers above it end higher.
            assert!(matches!(
                block,
                Some(
                    Block::Solid(Rock::Granite | Rock::Ore(..)) | Block::Floor(_) | Block::Ramp(_)
                )
            ));
        }
    }
}

#[test]
fn every_planet_has_land_and_sea_and_every_kind_of_region() {
    for planet in planets() {
        let sea = tiles(planet).filter(|(_, t)| t.region.ocean()).count();
        let part = share(sea, tiles(planet).count());
        assert!(part > 0.5 && part < 0.8, "{}: {part}", planet.seed);
        let found: HashSet<_> = tiles(planet).map(|(_, t)| t.region).collect();
        assert!(found.len() > 24, "{}: {found:?}", planet.seed);
        let mean = |province| {
            let heights =
                tiles(planet).filter(|(_, t)| !t.region.ocean() && t.province == province);
            let (sum, count) = heights.fold((0.0, 0.0), |(sum, count), (_, t)| {
                (sum + f64::from(t.height), count + 1.0)
            });
            assert!(count > 1_000.0, "{}: {province:?} {count}", planet.seed);
            sum / count
        };
        // Mountains rise where plates fold the ground, and the plains lie in between.
        let plain = mean(Province::Basin);
        assert!(mean(Province::Belt) > plain + 1.0);
        assert!(mean(Province::Shield) > plain && mean(Province::Lava) > 0.0);
    }
}

#[test]
fn every_biome_exists_somewhere() {
    let mut found: HashSet<_> = planets()
        .flat_map(|p| tiles(p))
        .map(|(_, t)| t.region)
        .collect();
    assert!(found.iter().any(|r| r.lake()));
    // Beaches are too narrow for the planet, and lakes too rare to be of every kind on so few.
    found.insert(Region::Beach);
    let missing: Vec<_> = Region::ALL
        .into_iter()
        .filter(|r| !r.lake() && !found.contains(r))
        .collect();
    assert!(missing.is_empty(), "{missing:?}");
}

#[test]
fn it_is_cold_near_the_poles_and_hot_near_the_equator() {
    for planet in planets() {
        for (y, tile) in tiles(planet) {
            match tile.region {
                Region::MoistBroadleaf | Region::Mangrove | Region::Savanna(Zone::Tropical) => {
                    assert!(y.abs() < 130, "{}: {tile:?} {y}", planet.seed);
                }
                Region::Taiga | Region::Tundra => {
                    assert!(y.abs() > 100 || tile.height > 1.0);
                }
                _ => {}
            }
        }
    }
}

#[test]
fn the_climates_of_real_cities_are_right() {
    // Mean temperature, how much warmer the summer is, and rain of a summer and a winter month.
    for (name, year, climate) in [
        ("Singapore", (27.5, 0.8, 160.0, 230.0), "Af"),
        ("Darwin", (27.5, 2.5, 400.0, 1.0), "Aw"),
        ("Cairo", (22.0, 7.0, 0.0, 4.0), "BWh"),
        ("Denver", (10.0, 12.0, 40.0, 12.0), "BSk"),
        ("Rome", (16.0, 8.5, 20.0, 90.0), "Csa"),
        ("Paris", (12.0, 8.0, 55.0, 50.0), "Cfb"),
        ("Tokyo", (16.0, 10.5, 160.0, 60.0), "Cfa"),
        ("Reykjavik", (5.6, 5.3, 50.0, 80.0), "Cfc"),
        ("Beijing", (13.0, 15.5, 180.0, 3.0), "Dwa"),
        ("Moscow", (5.8, 13.0, 85.0, 45.0), "Dfb"),
        ("Yakutsk", (-8.8, 29.5, 35.0, 9.0), "Dfd"),
        ("Barrow", (-11.0, 15.5, 25.0, 4.0), "ET"),
        ("Vostok", (-55.0, 20.0, 1.0, 1.0), "EF"),
    ] {
        let (warmth, season, summer, winter) = year;
        let year = Year {
            warmth,
            season,
            summer,
            winter,
        };
        assert_eq!(year.climate().card().0, climate, "{name}");
    }
    let letters: HashSet<_> = Climate::ALL.iter().map(|c| c.card().0).collect();
    let colors: HashSet<_> = Climate::ALL.iter().map(|c| c.card().2).collect();
    assert_eq!((letters.len(), colors.len()), (30, 30));
}

#[test]
fn biomes_never_contradict_the_climate() {
    for planet in planets() {
        for (x, y) in columns() {
            let (Some(tile), Some(climate)) = (planet.tile(x, y), planet.climate(x, y)) else {
                continue;
            };
            let region = tile.region;
            if region.ocean() || region.lake() || region.peak() {
                continue;
            }
            let desert = [Region::SandDesert, Region::Wasteland, Region::Badlands];
            let fits = match climate {
                Climate::Tundra | Climate::IceCap => {
                    matches!(region, Region::Tundra | Region::Glacier)
                }
                Climate::Desert(_) => desert.contains(&region),
                Climate::Steppe(hot) => match region {
                    Region::Grassland(zone) => !hot || zone == Zone::Tropical,
                    _ => false,
                },
                Climate::Rainforest | Climate::Monsoon | Climate::Savanna => {
                    region.wetland()
                        || matches!(
                            region,
                            Region::MoistBroadleaf
                                | Region::DryBroadleaf
                                | Region::Conifers(Zone::Tropical)
                                | Region::Savanna(Zone::Tropical)
                                | Region::Shrubland(Zone::Tropical)
                        )
                }
                Climate::Snowy(_, Summer::Short | Summer::Frozen) => {
                    region.wetland()
                        || matches!(
                            region,
                            Region::Taiga
                                | Region::Savanna(Zone::Temperate)
                                | Region::Shrubland(Zone::Temperate)
                        )
                }
                Climate::Mild(Dry::Summer, _) => {
                    !desert.contains(&region) && region != Region::MoistBroadleaf
                }
                _ => {
                    !desert.contains(&region) && !matches!(region, Region::Tundra | Region::Glacier)
                }
            };
            assert!(fits, "{}: {climate:?} {region:?}", planet.seed);
        }
    }
}

#[test]
fn winds_follow_the_belts_and_the_rain_follows_the_sun() {
    for planet in planets() {
        let [july, january] = &planet.air.winds;
        let east = |rows: std::ops::Range<i16>| {
            let places = columns().filter(|(x, y)| rows.contains(&y.abs()) && x.rem_euclid(8) == 0);
            let (mut sum, mut count) = (0.0_f32, 0.0_f32);
            for (x, y) in places {
                let at = |wind: &crate::mapgen::Wind| wind.east.at(f32::from(x), f32::from(y));
                sum += at(july) + at(january);
                count += 2.0;
            }
            sum / count
        };
        // Trade winds, westerlies and polar winds.
        let belts = [east(20..60), east(105..150), east(200..230)];
        assert!(
            belts[0] < -0.1 && belts[1] > 0.2 && belts[2] < -0.05,
            "{}: {belts:?}",
            planet.seed
        );
        let rain = |rain: &crate::mapgen::Grid<f32>, rows: std::ops::Range<i16>| {
            let places = columns().filter(|(_, y)| rows.contains(y));
            places.filter_map(|(x, y)| rain.get(x, y)).sum::<f32>()
        };
        let [july, january] = &planet.rains;
        assert!(rain(july, -60..-20) > rain(january, -60..-20) * 1.5);
        assert!(rain(january, 20..60) > rain(july, 20..60) * 1.5);
    }
}

#[test]
fn old_ranges_lie_far_from_the_borders_of_the_plates() {
    // Mean distance to a border, over all the planets.
    let away = |province| {
        let (mut sum, mut count) = (0_u64, 0_u64);
        for planet in planets() {
            let places = columns().filter(|(x, y)| x.rem_euclid(5) == 0 && y.rem_euclid(5) == 0);
            for (x, y) in places {
                let Some(tile) = planet.tile(x, y).filter(|t| !t.region.ocean()) else {
                    continue;
                };
                if tile.province != province {
                    continue;
                }
                let own = planet.plate.get(x, y);
                let far = (1..60_i16).find(|r| {
                    let r = *r;
                    [(r, 0), (-r, 0), (0, r), (0, -r)].iter().any(|(dx, dy)| {
                        let other = planet
                            .plate
                            .get(x.saturating_add(*dx), y.saturating_add(*dy));
                        other.is_some() && other != own
                    })
                });
                sum = sum.saturating_add(u64::from(far.unwrap_or(60).unsigned_abs()));
                count = count.saturating_add(1);
            }
        }
        sum.checked_div(count).unwrap_or(0)
    };
    let (young, old) = (away(Province::Belt), away(Province::Shield));
    assert!(young.saturating_add(5) < old, "{young} {old}");
}

#[test]
fn currents_warm_one_side_of_the_sea_and_cool_the_other() {
    // Mean temperature and rain on the coasts of a band of latitudes, west and east of the land.
    let coasts = |band: std::ops::Range<u16>, eastern: bool| {
        let mut sum = (0.0, 0.0, 0.0);
        for planet in planets() {
            let salt = |x, y| planet.sea.get(x, y) == Some(true);
            for (x, y) in columns().filter(|(_, y)| band.contains(&y.unsigned_abs())) {
                let out =
                    |by: i16| x.saturating_add(if eastern { by } else { by.saturating_neg() });
                if salt(x, y) || !(1..=30).all(|by| salt(out(by), y)) || salt(out(-6), y) {
                    continue;
                }
                if let (Some(warmth), Some(rain)) =
                    (planet.warmth.get(x, y), Some(planet.year(x, y).rain()))
                {
                    sum = (sum.0 + warmth, sum.1 + rain, sum.2 + 1.0_f32);
                }
            }
        }
        assert!(sum.2 > 100.0, "{band:?} {}", sum.2);
        (sum.0 / sum.2, sum.1 / sum.2)
    };
    let (west, east) = (coasts(30..90, false), coasts(30..90, true));
    assert!(
        west.0 + 0.6 < east.0 && west.1 * 1.1 < east.1,
        "{west:?} {east:?}"
    );
    let (west, east) = (coasts(150..200, false), coasts(150..200, true));
    assert!(west.0 > east.0 + 2.0, "{west:?} {east:?}");
}

#[test]
fn the_sea_freezes_only_near_the_poles() {
    for planet in planets() {
        let ice = tiles(planet).filter(|(_, t)| t.ice);
        let least = ice.map(|(y, _)| y.abs()).min();
        assert!(least.is_some_and(|y| y > 165), "{}: {least:?}", planet.seed);
    }
}

#[test]
fn trees_need_a_warm_summer() {
    for planet in planets() {
        for (x, y) in columns() {
            let summer = planet.year(x, y).warmest();
            match planet.tile(x, y).map(|t| t.region) {
                Some(Region::Glacier | Region::Tundra) => assert!(summer < 10.0),
                Some(region) if region.woods() => assert!(summer >= 10.0),
                _ => {}
            }
        }
    }
}

#[test]
fn less_rain_reaches_the_rivers_of_hot_and_dry_land() {
    for planet in planets() {
        let share = |region| {
            let mut sum = (0.0_f32, 0.0_f32);
            for (x, y) in columns() {
                if planet.tile(x, y).is_some_and(|t| t.region == region) {
                    sum.0 += planet.runoff.get(x, y).unwrap_or(0.0);
                    sum.1 += planet.year(x, y).rain();
                }
            }
            sum.0 / sum.1
        };
        assert!(share(Region::SandDesert) * 2.0 < share(Region::Broadleaf));
    }
}

#[test]
fn seasons_are_strong_far_from_the_sea_and_the_equator() {
    for planet in planets() {
        for (x, y) in columns().filter(|(x, y)| planet.sea.get(*x, *y) == Some(false)) {
            let season = planet.season.get(x, y).unwrap_or(-1.0);
            assert!((0.0..=32.0).contains(&season));
            assert!(y.abs() > 20 || season < 4.0);
        }
    }
}

/// Each closer view shows the same ground as the one before, with more detail.
#[test]
fn closer_views_show_the_same_ground() {
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let district = region.closer(planet, region.suggest(planet));
        let area = district.closer(planet, district.suggest(planet));
        for (wide, spot, close, zoom) in [
            (&region, district.place.region, &district, 16_i16),
            (&district, area.place.district, &area, 20),
        ] {
            let (mut gap, mut all, mut wet) = (0.0_f32, 0.0_f32, [0.0_f32; 2]);
            for (x, y) in
                columns().filter(|(x, y)| x.rem_euclid(zoom) == 0 && y.rem_euclid(zoom) == 0)
            {
                let (u, v) = (
                    spot.0.saturating_add(x.div_euclid(zoom)),
                    spot.1.saturating_add(y.div_euclid(zoom)),
                );
                let ground = |scene: &Scene, x, y| scene.ground.get(x, y).unwrap_or(0.0).max(0.0);
                gap += (ground(wide, u, v) - ground(close, x, y)).abs();
                all += 1.0;
                for (sum, is) in wet.iter_mut().zip([
                    wide.sea.get(u, v) == Some(true) || wide.lake.get(u, v) == Some(true),
                    close.sea.get(x, y) == Some(true) || close.lake.get(x, y) == Some(true),
                ]) {
                    *sum += f32::from(u8::from(is));
                }
            }
            let (low, high) = wide.range(spot, wide.reach());
            let gap = gap / all;
            assert!(
                gap < (high - low).mul_add(0.25, 6.0),
                "{}: {gap}",
                planet.seed
            );
            let [far, near] = wet;
            assert!(
                (far - near).abs() / all < 0.2,
                "{}: {far} {near}",
                planet.seed
            );
        }
    }
}

/// Heights are true to the size of a column.
#[test]
fn levels_follow_the_real_height_of_the_ground() {
    for (planet, world) in pairs() {
        let atlas = Atlas::found(
            Arc::clone(planet),
            planet.suggest(),
            None,
            None,
            Arc::default(),
        );
        let scene = atlas.scene((0, 0));
        assert_eq!(scene.place, world.place);
        let half = PLOT / 2;
        let inside = columns().filter(|(x, y)| x.abs() < half && y.abs() < half);
        let gaps = inside.filter_map(|(x, y)| {
            let height = scene.ground.get(x, y)?.max(0.0);
            let level = world.column(x, y)?.ground.saturating_add(world.datum);
            Some(f32::from(level).mul_add(AREA, -height).abs())
        });
        let far = gaps.filter(|gap| *gap > 2.5 * AREA).count();
        assert!(share(far, 320 * 320) < 0.03, "{}: {far}", planet.seed);
    }
}

#[test]
fn every_view_can_be_entered_near_its_edge() {
    let Some(planet) = planets().next() else {
        return;
    };
    let region = Scene::region(planet, planet.suggest());
    for spot in [(INNER, INNER), (INNER.saturating_neg(), INNER)] {
        let district = region.closer(planet, spot);
        let area = district.closer(planet, spot);
        assert_eq!((area.place.region, area.place.district), (spot, spot));
        assert!(columns().all(|(x, y)| area.ground.get(x, y).is_some_and(f32::is_finite)));
    }
}

#[test]
fn the_player_can_start_in_every_kind_of_region() {
    // Each on the planet that has the most of it, a few at a time to spare the memory.
    let common = |region| {
        let count = |p: &&Arc<Planet>| tiles(p).filter(|(_, t)| t.region == region).count();
        planets().max_by_key(count)
    };
    for regions in Region::ALL.chunks(4) {
        std::thread::scope(|scope| {
            for region in regions.iter().copied() {
                scope.spawn(move || {
                    let Some(planet) = common(region) else {
                        return;
                    };
                    let place = common_place(planet, |t| t.region == region);
                    let world = plot(planet, place);
                    let ground = world.neighbors(world.start).count();
                    assert_eq!(ground, 8, "{region:?} at {place:?}");
                    assert!(world.outdoors(world.start));
                    let steps = reach(&world).len();
                    assert!(steps > 20_000, "{region:?} at {place:?}: {steps}");
                });
            }
        });
    }
}

#[test]
fn the_sea_lies_at_level_zero() {
    let mut coast = 0_u32;
    for planet in planets() {
        // A shore, seen closer and closer.
        let shore = |scene: &Scene| {
            columns()
                .filter(|(x, y)| x.abs() <= INNER && y.abs() <= INNER)
                .filter(|(x, y)| scene.salt(*x, *y))
                .find(|(x, y)| scene.dry((*x, *y)) > 0.4)
        };
        let Some(world) = columns()
            .filter(|(x, y)| x.rem_euclid(8) == 0 && y.rem_euclid(8) == 0)
            .filter(|(x, y)| x.abs() <= LIMIT && y.abs() <= 150)
            .filter(|(x, y)| planet.sea.get(*x, *y) == Some(true))
            .filter(|place| planet.habitable(*place))
            .take(6)
            .find_map(|tile| {
                let region = Scene::region(planet, tile);
                let district = region.closer(planet, shore(&region)?);
                let spot = shore(&district)?;
                let planet = Arc::clone(planet);
                let atlas = Atlas::new(planet, region, district, spot, Arc::default());
                Some(World::with(&atlas, std::iter::once((0, 0))))
            })
        else {
            continue;
        };
        for (x, y) in columns().filter(|(x, y)| salt(&world, *x, *y)) {
            let top = world.top(x, y, TOP);
            let sea = world.datum.saturating_neg();
            let cover =
                [Terrain::Ice, Terrain::Water].map(|t| Some((Cell(x, y, sea), Block::Floor(t))));
            assert!(cover.contains(&top), "{top:?}");
            coast = coast.saturating_add(1);
        }
    }
    assert!(coast > 5_000, "{coast}");
}

#[test]
fn each_province_has_its_own_ores() {
    let mut found: HashMap<(Province, Ore), u32> = HashMap::new();
    let Some(planet) = planets().next() else {
        return;
    };
    for rock in [
        Province::Basin,
        Province::Belt,
        Province::Lava,
        Province::Shield,
    ] {
        let place = common_place(planet, |t| t.province == rock && !t.region.ocean());
        let world = plot(planet, place);
        for (cell, block) in blocks(&world) {
            if let (Block::Solid(Rock::Ore(ore, _)), Some(province)) =
                (block, world.province(cell.0, cell.1))
            {
                let count = found.entry((province, ore)).or_default();
                *count = count.saturating_add(1);
            }
        }
    }
    let count = |province, ore| found.get(&(province, ore)).copied().unwrap_or(0);
    // Folded rock and granite never held the plants that turn into coal.
    assert_eq!(count(Province::Belt, Ore::Coal), 0);
    assert_eq!(count(Province::Shield, Ore::Coal), 0);
    assert!(count(Province::Basin, Ore::Coal) > count(Province::Basin, Ore::Copper));
    assert!(count(Province::Belt, Ore::Copper) > count(Province::Belt, Ore::Iron));
    // The deep granite of the shields lies close to the surface, and gold with it.
    let gold =
        |province| f64::from(count(province, Ore::Gold)) / f64::from(count(province, Ore::Copper));
    assert!(gold(Province::Shield) > gold(Province::Belt));
    assert!(count(Province::Lava, Ore::Iron) > 0 && count(Province::Lava, Ore::Copper) > 0);
}

/// A river that enters an area crosses it, and does not turn back.
#[test]
fn a_river_of_a_district_is_there_in_its_areas() {
    let (mut kept, mut all) = (0_usize, 0_usize);
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let district = region.closer(planet, region.suggest(planet));
        let rivers = columns().filter(|(x, y)| {
            x.abs() <= INNER
                && y.abs() <= INNER
                && district.flow.get(*x, *y).is_some_and(|f| f > 2.0)
        });
        for spot in rivers.step_by(150).take(5) {
            let area = district.closer(planet, spot);
            let near = |(x, y): &(i16, i16)| x.abs() < 60 && y.abs() < 60;
            let wet = columns().filter(near).any(|(x, y)| {
                area.wet.get(x, y) == Some(true) || area.lake.get(x, y) == Some(true)
            });
            all = all.saturating_add(1);
            kept = kept.saturating_add(usize::from(wet));
        }
    }
    assert!(all > 5 && share(kept, all) > 0.9, "{kept} of {all}");
}

/// Meters from a place to the middle of a river, less half its width.
fn ashore(scene: &Scene, bed: &Bed, at: &Knot) -> f32 {
    let parts = bed.points.iter().zip(bed.points.iter().skip(1));
    let away = parts.map(|(a, b)| {
        let (east, south) = (b.x - a.x, b.y - a.y);
        let along = (at.x - a.x).mul_add(east, (at.y - a.y) * south);
        let long = east.mul_add(east, south * south).max(1.0e-9);
        let close = a.to(*b, (along / long).clamp(0.0, 1.0));
        close.flow.sqrt().mul_add(-2.5, close.far(*at) * scene.size)
    });
    away.fold(f32::MAX, f32::min)
}

/// Every river ends in the sea, in a lake, in another river or outside, and its water never climbs.
/// The arms of a delta and those around an island also start in another river.
#[test]
fn rivers_run_down_and_never_stop() {
    let (mut lost, mut all) = (0_usize, 0_usize);
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let rivers: Vec<_> = region.beds.iter().filter(|bed| !bed.old).collect();
        let still = |knot: &Knot| {
            let cell = (column(knot.x).unwrap_or(0), column(knot.y).unwrap_or(0));
            knot.x.abs().max(knot.y.abs()) > 245.0
                || disk(cell.0, cell.1, 1)
                    .any(|(x, y, _)| region.salt(x, y) || region.lake.get(x, y) == Some(true))
        };
        for (number, bed) in rivers.iter().enumerate() {
            let inside = |knot: &&Knot| {
                let others = rivers.iter().enumerate().filter(|(i, _)| *i != number);
                !still(knot)
                    && !others
                        .into_iter()
                        .any(|(_, b)| ashore(&region, b, knot) < 5.0)
            };
            all = all.saturating_add(1);
            let end = bed.points.last().filter(inside).is_some();
            let start = bed.points.first().filter(|knot| knot.flow > 60.0);
            let start = start.filter(inside).is_some();
            lost = lost.saturating_add(usize::from(end || start));
            for (a, b) in bed.points.iter().zip(bed.points.iter().skip(1)) {
                assert!(b.level <= a.level + 0.01, "{}: {a:?} {b:?}", planet.seed);
            }
        }
    }
    assert!(
        all > 500 && lost.saturating_mul(200) < all,
        "{lost} of {all}"
    );
}

/// Whether two pieces of a river cross each other.
fn cross(one: (&Knot, &Knot), other: (&Knot, &Knot)) -> bool {
    let side = |(a, b): (&Knot, &Knot), c: &Knot| {
        (b.x - a.x).mul_add(c.y - a.y, -((b.y - a.y) * (c.x - a.x)))
    };
    let parts = |line, (a, b)| side(line, a) * side(line, b) < 0.0;
    parts(one, other) && parts(other, one)
}

/// Rivers meet and part, and never run over each other. Once in the sea, none comes back to land.
/// That also holds for the many arms of a great delta.
#[test]
fn no_river_crosses_another_one_or_the_coast() {
    let delta = Planet::new(54_118, &Progress::default());
    let places = planets().map(|planet| (&**planet, planet.suggest()));
    let (mut all, mut crossed, mut back) = (0_usize, Vec::new(), Vec::new());
    for (planet, tile) in places.chain([(&delta, (-126, 37))]) {
        let region = Scene::region(planet, tile);
        let rivers: Vec<_> = region.beds.iter().filter(|bed| !bed.old).collect();
        let mut pieces: HashMap<(i16, i16), Vec<_>> = HashMap::new();
        for (number, bed) in rivers.iter().enumerate() {
            let pairs = bed.points.iter().zip(bed.points.iter().skip(1));
            for (place, (from, to)) in pairs.enumerate() {
                let along =
                    |a: f32, b: f32| column(a.min(b)).unwrap_or(0)..=column(a.max(b)).unwrap_or(0);
                for x in along(from.x, to.x) {
                    for y in along(from.y, to.y) {
                        let list = pieces.entry((x, y)).or_default();
                        list.push((number, place, (from, to)));
                    }
                }
            }
            // The tides only come up to a cell or two into the land.
            let wet = |knot: &Knot, far: i16, all: bool| {
                let at = (column(knot.x).unwrap_or(0), column(knot.y).unwrap_or(0));
                let mut near = disk(at.0, at.1, far);
                let sea = |(x, y, _)| region.sea.get(x, y) == Some(true);
                if all { near.all(sea) } else { near.any(sea) }
            };
            let inside = |knot: &Knot| knot.x.abs().max(knot.y.abs()) < 250.0;
            let mut knots = bed.points.iter();
            let sea = knots.position(|knot| inside(knot) && wet(knot, 1, true));
            let after = bed.points.iter().skip(sea.unwrap_or(usize::MAX));
            back.extend(
                after
                    .copied()
                    .find(|knot| inside(knot) && !wet(knot, 1, false)),
            );
        }
        all = all.saturating_add(rivers.len());
        // Where rivers meet, their waters are one.
        let meets = |number: usize, at: &Knot| {
            let bed = rivers.get(number);
            let ends = bed
                .into_iter()
                .flat_map(|bed| [bed.points.first(), bed.points.last()]);
            ends.flatten()
                .any(|end| end.far(*at) * region.size < end.flow.sqrt().mul_add(10.0, 450.0))
        };
        for list in pieces.values() {
            for (number, (river, place, one)) in list.iter().enumerate() {
                for (other, far, two) in list.iter().skip(number.saturating_add(1)) {
                    let next = river == other && place.abs_diff(*far) < 2;
                    let close = |knot: &Knot| meets(*river, knot) || meets(*other, knot);
                    if next || !cross(*one, *two) || close(one.0) || close(one.1) {
                        continue;
                    }
                    crossed.push((planet.seed, *one.0, *two.0));
                }
            }
        }
    }
    assert!(all > 2_000, "{all}");
    assert!(crossed.is_empty(), "{crossed:?}");
    assert!(back.is_empty(), "{back:?}");
}

/// A stream that comes to an old arm of a river ends in it, and the arm runs into the river.
#[test]
fn streams_do_not_run_through_old_arms() {
    let (mut through, mut all) = (0_usize, 0_usize);
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let arms: Vec<_> = region.beds.iter().filter(|bed| bed.old).collect();
        let large = arms.iter().map(|bed| bed.flow).fold(0.0, f32::max);
        for bed in region
            .beds
            .iter()
            .filter(|b| !b.old && b.flow < large.min(300.0) * 0.1)
        {
            for arm in &arms {
                let inside = |knot: &Knot| ashore(&region, arm, knot) < 0.0;
                let Some(last) = bed.points.iter().rposition(inside) else {
                    continue;
                };
                let rest = bed.points.iter().skip(last);
                let long: f32 = rest.clone().zip(rest.skip(1)).map(|(a, b)| a.far(*b)).sum();
                all = all.saturating_add(1);
                through = through.saturating_add(usize::from(long > 4.0));
            }
        }
    }
    assert!(
        all > 5 && through.saturating_mul(20) < all,
        "{through} {all}"
    );
}

/// The rivers of a district go on in the one beside it.
#[test]
fn rivers_go_on_from_one_district_to_the_next() {
    let (mut same, mut all) = (0_usize, 0_usize);
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let (x, y) = region.suggest(planet);
        let x = x.clamp(-150, 150);
        let here = region.closer(planet, (x, y));
        // 24 cells of a region, 384 cells of a district.
        let next = region.closer(planet, (x.saturating_add(24), y));
        let wet = |scene: &Scene, x, y| {
            scene.wet.get(x, y) == Some(true) || scene.lake.get(x, y) == Some(true)
        };
        for (x, y) in columns().filter(|(x, y)| (140..244).contains(x) && y.abs() < 240) {
            if here.wet.get(x, y) == Some(true) {
                all = all.saturating_add(1);
                let found = disk(x.saturating_sub(384), y, 1).any(|(u, v, _)| wet(&next, u, v));
                same = same.saturating_add(usize::from(found));
            }
        }
    }
    assert!(all > 500 && share(same, all) > 0.98, "{same} of {all}");
}

/// On even ground, rivers do not follow the lines of the grid.
#[test]
fn rivers_do_not_run_in_straight_lines() {
    let (mut straight, mut all) = (0_usize, 0_usize);
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        for bed in region
            .beds
            .iter()
            .filter(|bed| !bed.old && bed.flow < 300.0)
        {
            // Pieces of about 10 km.
            for piece in bed.points.chunks_exact(64) {
                let (Some(first), Some(last)) = (piece.first(), piece.last()) else {
                    continue;
                };
                let steps = piece.iter().zip(piece.iter().skip(1));
                let long: f32 = steps.map(|(a, b)| a.far(*b)).sum();
                all = all.saturating_add(1);
                straight = straight.saturating_add(usize::from(first.far(*last) > long * 0.97));
            }
        }
    }
    assert!(
        all > 200 && share(straight, all) < 0.1,
        "{straight} of {all}"
    );
}

/// The great rivers have built land out into the sea. It is low, and a river goes through it.
#[test]
fn great_rivers_build_low_land_at_their_mouths() {
    let (mut built, mut crossed) = (0_usize, 0_usize);
    for planet in planets() {
        for (x, y) in columns() {
            let inside = planet.land.delta(f32::from(x), f32::from(y)) > 0.5;
            if !inside || planet.sea.get(x, y) == Some(true) {
                continue;
            }
            let spot = planet.land.at(f32::from(x), f32::from(y), 0.01);
            if spot.sea || spot.lake {
                continue;
            }
            built = built.saturating_add(1);
            crossed = crossed.saturating_add(usize::from(planet.river.get(x, y) == Some(true)));
            assert!(spot.height < 60.0, "{}: {x}, {y}", planet.seed);
        }
    }
    assert!(built > 20 && crossed > 5, "{built} {crossed}");
}

/// The bends of a great river are the same in two regions that share some ground.
#[test]
fn bends_go_on_from_one_region_to_the_next() {
    const PIECE: i16 = 384;
    let (mut same, mut all) = (0_usize, 0_usize);
    for planet in planets().take(3) {
        let tile = planet.suggest();
        let (here, next) = (
            Scene::piece(planet, tile, (0, 0)),
            Scene::piece(planet, tile, (1, 0)),
        );
        let great = |scene: &Scene, x, y| scene.flow.get(x, y).is_some_and(|f| f > 900.0);
        for (x, y) in columns().filter(|(x, y)| (160..224).contains(x) && y.abs() < 240) {
            if great(&here, x, y) {
                all = all.saturating_add(1);
                let u = x.saturating_sub(PIECE);
                let found = (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| great(&next, u.saturating_add(dx), y.saturating_add(dy)))
                });
                same = same.saturating_add(usize::from(found));
            }
        }
    }
    assert!(all > 50 && share(same, all) > 0.95, "{same} of {all}");
}

/// Salt stays where the sun takes all the water, and a river that leaves a lake takes it along.
#[test]
fn only_lakes_without_a_river_out_are_salty() {
    let mut salty = 0_usize;
    for planet in planets() {
        let lake = |x, y| planet.lake.get(x, y) == Some(true);
        for (x, y) in columns().filter(|(x, y)| lake(*x, *y)) {
            let end = planet.outlet.get(x, y);
            let next = end.filter(|o| *o != (x, y) && !lake(o.0, o.1));
            if planet.salt(x, y) == Salt::Salty {
                salty = salty.saturating_add(1);
                assert_eq!(next, None, "{}: {x}, {y}", planet.seed);
            }
        }
    }
    assert!(salty > 0);
}

#[test]
fn the_caspian_is_salty_and_the_great_lakes_are_fresh() {
    let earth =
        Planet::earth(&Progress::default()).unwrap_or_else(|| Planet::new(0, &Progress::default()));
    let lakes = [
        ("Caspian", (45.0, 56.0), (36.0, 47.0), Salt::Salty),
        ("Great Lakes", (-93.0, -76.0), (41.0, 49.0), Salt::Fresh),
        ("Victoria", (31.0, 35.0), (-3.0, 1.0), Salt::Fresh),
    ];
    for (name, (west, east), (south, north), salt) in lakes {
        let inside = |x: i16, y: i16| {
            let (across, up) = (f32::from(x) * 0.703_125, f32::from(y) * -0.351_562_5);
            (west..east).contains(&across) && (south..north).contains(&up)
        };
        let found: Vec<_> = columns()
            .filter(|(x, y)| inside(*x, *y) && earth.lake.get(*x, *y) == Some(true))
            .map(|(x, y)| earth.salt(x, y))
            .collect();
        let right = found.iter().filter(|s| **s == salt).count();
        assert!(
            !found.is_empty() && share(right, found.len()) > 0.8,
            "{name}: {right} of {}",
            found.len()
        );
    }
}

/// The sea climbs into the mouth of a river, and no further.
#[test]
fn rivers_are_salty_at_their_mouth_and_fresh_above() {
    let (mut mixed, mut fresh) = (0_usize, 0_usize);
    for planet in planets() {
        let mouth = columns().find(|(x, y)| {
            let end = planet.outlet.get(*x, *y);
            x.abs() < LIMIT
                && y.abs() < LIMIT
                && planet.river.get(*x, *y) == Some(true)
                && planet.sea.get(*x, *y) == Some(false)
                && end.is_some_and(|(u, v)| planet.sea.get(u, v) == Some(true))
        });
        let Some(mouth) = mouth else {
            continue;
        };
        let region = Scene::region(planet, mouth);
        for (x, y) in columns().filter(|(x, y)| region.wet.get(*x, *y) == Some(true)) {
            let height = region.ground.get(x, y).unwrap_or(0.0);
            if region.brine.get(x, y) == Some(Salt::Fresh) {
                fresh = fresh.saturating_add(1);
            } else {
                mixed = mixed.saturating_add(1);
                assert!(height < 1.5, "{}: {x}, {y}: {height}", planet.seed);
            }
        }
    }
    assert!(mixed > 20 && fresh > mixed, "{mixed} {fresh}");
}

/// A river is deeper and faster in its middle, and flows somewhere.
#[test]
fn rivers_have_banks_and_a_current() {
    let mut banks = false;
    for world in worlds() {
        let streams: Vec<_> = World::columns()
            .filter_map(|(x, y)| world.column(x, y)?.stream)
            .collect();
        assert!(streams.len() > 100, "{}", world.anchor.seed);
        let moving = streams.iter().filter(|s| length(s.way.0, s.way.1) > 0.5);
        assert!(share(moving.count(), streams.len()) > 0.95);
        assert!(streams.iter().any(|s| s.middle > 0.5));
        // A narrow stream has no room for banks.
        banks |= streams.iter().any(|s| s.middle < 0.5);
    }
    assert!(banks);
}

#[test]
fn snow_stays_on_high_or_cold_ground() {
    for planet in planets() {
        let land = tiles(planet).filter(|(_, t)| !t.region.ocean()).count();
        let snow: Vec<_> = tiles(planet)
            .filter(|(_, t)| t.region == Region::Snow)
            .collect();
        assert!(share(snow.len(), land) < 0.08, "{}", planet.seed);
        for (y, tile) in snow {
            assert!(tile.height > 3.0 && (y.abs() > 60 || tile.height > 5.0));
        }
    }
}

/// The first cell of a river on the map of a district is also a river on the ground.
#[test]
fn rivers_keep_their_water_from_the_source() {
    for planet in planets() {
        let region = Scene::region(planet, planet.suggest());
        let place = region.suggest(planet);
        let district = region.closer(planet, place);
        let spot = (f32::from(place.0), f32::from(place.1));
        let source = region.beds.iter().filter(|bed| !bed.old).find_map(|bed| {
            let first = bed.points.first()?;
            let (x, y) = ((first.x - spot.0) * 16.0, (first.y - spot.1) * 16.0);
            let most = f32::from(INNER);
            let source = (column(x)?, column(y)?);
            let still = district.lake.get(source.0, source.1) == Some(true)
                || district.salt(source.0, source.1);
            (x.abs() < most && y.abs() < most && !still).then_some(source)
        });
        let Some(source) = source else {
            continue;
        };
        let area = district.closer(planet, source);
        let wet = columns().filter(|(x, y)| area.wet.get(*x, *y) == Some(true));
        assert!(wet.count() > 100, "planet {}: {source:?}", planet.seed);
    }
}

#[test]
fn the_suggested_area_has_slopes_and_water() {
    for world in worlds() {
        let count =
            |test: &dyn Fn(Cell, Block) -> bool| tops(world).filter(|(c, b)| test(*c, *b)).count();
        let water = count(&|_, b| b == Block::Floor(Terrain::Water));
        assert!(water > 300, "{}: {water}", world.anchor.seed);
        let highest = tops(world).map(|(c, _)| c.2).max().unwrap_or(0);
        assert!(highest >= 8, "{}: {highest}", world.anchor.seed);
        assert!(count(&|_, b| b.open()) > 280_000, "{}", world.anchor.seed);
    }
}

#[test]
fn the_map_has_an_edge() {
    let world = sample();
    for cell in [
        Cell(LOW - 1, 0, 0),
        Cell(0, HIGH + 1, 0),
        Cell(0, 0, TOP + 1),
    ] {
        assert_eq!(world.block(cell), None);
        assert!(world.path(HOME, cell).is_none());
    }
}

#[test]
fn the_search_gives_up_on_a_closed_clearing() {
    let mut world = sample();
    for way in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
        world.set(
            Cell(8, 0, 0).offset(way, 0),
            Block::Floor(plant("Scots pine")),
        );
    }
    assert!(world.path(HOME, Cell(8, 0, 0)).is_none());
    assert!(world.path(HOME, Cell(12, 0, 0)).is_some());
}

#[test]
fn arrows_walk_down_a_ramp_and_back_up() {
    let world = sample();
    let mut p = Player::at(Cell(0, 6, 0));
    walk(&world, &mut p, (0, 1), 6);
    assert_eq!((p.cell.0, p.cell.2), (0, -1));
    assert!(p.cell.1 > 8);
    walk(&world, &mut p, (0, -1), 12);
    assert_eq!((p.cell.0, p.cell.2), (0, 0));
}

#[test]
fn routes_change_level_by_ramps() {
    let world = sample();
    let (above, below) = (Cell(0, 13, 0), Cell(0, 13, -1));
    let route = world.path(above, below).unwrap_or_default();
    assert!(route.len() > 6);
    assert!(route.contains(&Cell(0, 8, -1)));
}

#[test]
fn cannot_walk_into_trees_or_cliffs() {
    let world = sample();
    let mut p = Player::default();
    assert!(!p.go_to(&world, Cell(-6, 0, 0)));
    walk(&world, &mut p, (-1, 0), 20);
    assert_eq!(p.cell, Cell(-5, 0, 0));
    assert!(!p.go_to(&world, Cell(-15, -9, 2)));
}

#[test]
fn the_mouse_finds_tiles_on_the_viewed_level() {
    let world = sample();
    let pick = |level, x, y, height: f32| {
        let at = Lay::Square.at(x, y, height);
        cell_at(&Scape::north(&world), Lay::Square, level, at, |_, _| true).map(|(cell, _)| cell)
    };
    assert_eq!(pick(0, 3.2, 0.3, 0.0), Some(Cell(3, 0, 0)));
    // The same column shows the surface or the cave below it.
    assert_eq!(pick(0, 0.0, 13.0, 0.0), Some(Cell(0, 13, 0)));
    assert_eq!(pick(-1, 0.0, 13.0, -1.0), Some(Cell(0, 13, -1)));
    // The hill is a wall at ground level and a floor from its summit.
    assert_eq!(
        cell_at(
            &Scape::north(&world),
            Lay::Square,
            0,
            Lay::Square.at(-15.0, -9.0, 1.0),
            |_, _| true
        ),
        Some((Cell(-15, -9, 0), Block::Solid(Rock::Limestone)))
    );
    assert_eq!(pick(TOP, -15.0, -9.0, 2.0), Some(Cell(-15, -9, 2)));
}

#[test]
fn only_a_roof_ends_the_outdoors() {
    let world = sample();
    for cell in [HOME, Cell(0, 8, -1), Cell(-15, -9, 2)] {
        assert!(world.open(cell) && world.outdoors(cell), "{cell:?}");
    }
    let cave = Cell(0, 13, -1);
    assert!(world.open(cave) && !world.outdoors(cave));
}

#[test]
fn keys_support_chords_and_opposing_directions() {
    let keys = Keys::default();
    let way = |held: &[KeyCode]| keys.way(|key| held.contains(&key));
    assert_eq!(way(&[KeyCode::A, KeyCode::W]), Some((-1, -1)));
    assert_eq!(way(&[KeyCode::A, KeyCode::D]), None);
    assert_eq!(way(&[KeyCode::Left, KeyCode::Up]), None);
}

#[test]
fn a_key_never_does_two_things_at_once() {
    let mut keys = Keys::default();
    let clear = |keys: &Keys| {
        Action::ALL
            .iter()
            .all(|a| keys.key(*a).is_none_or(|key| keys.free(*a, key)))
    };
    assert!(clear(&keys));
    // The two actions exchange their keys.
    assert_eq!(keys.bind(Action::Run, KeyCode::E), Some(Action::TurnRight));
    assert_eq!(keys.key(Action::TurnRight), Some(KeyCode::LeftShift));
    // R also finds a random place on the planet, so the map cannot take it.
    assert_eq!(keys.bind(Action::Higher, KeyCode::V), Some(Action::Next));
    assert_eq!(keys.key(Action::Next), None);
    assert!(clear(&keys));
    let mut read = Keys::default();
    read.read(&keys.write());
    assert_eq!(read, keys);
    read.read("Run = Nothing\nsome noise\nUp = F5");
    assert_eq!(read.key(Action::Run), Some(KeyCode::E));
    assert_eq!(read.key(Action::Up), Some(KeyCode::F5));
    read.reset();
    assert_eq!(read, Keys::default());
}

#[test]
fn the_keys_have_the_names_of_the_keyboard() {
    let azerty = Layout::guess("fr_FR.UTF-8");
    assert_eq!(azerty, Layout::Azerty);
    let keys = [
        KeyCode::W,
        KeyCode::A,
        KeyCode::S,
        KeyCode::D,
        KeyCode::Q,
        KeyCode::E,
    ];
    let names = keys.map(|key| azerty.written(key));
    assert_eq!(names, [Some("Z"), Some("Q"), None, None, Some("A"), None]);
    // The first key that types another letter tells which keyboard it is.
    assert_eq!(Layout::Qwerty.learn(KeyCode::W, 'Z'), Layout::Azerty);
    assert_eq!(Layout::Azerty.learn(KeyCode::W, 'w'), Layout::Qwerty);
    assert_eq!(Layout::Azerty.learn(KeyCode::D, 'd'), Layout::Azerty);
}

#[test]
fn a_turned_camera_sees_the_same_ground() {
    let world = World::empty(3);
    for facing in [Facing::North, Facing::East, Facing::South, Facing::West] {
        let seen = Scape::new(&world, facing);
        for cell in [Cell(LOW, HIGH, 2), Cell(0, 0, 0), Cell(-7, 31, 1)] {
            let back = facing.cell_back(facing.cell(cell));
            assert_eq!(back, cell);
            let Cell(x, y, _) = facing.cell(cell);
            assert_eq!(seen.luck(x, y), world.luck(cell.0, cell.1));
            let (u, v) = facing.point((f32::from(cell.0), f32::from(cell.1)));
            assert!((u - f32::from(x)).abs() < 0.01 && (v - f32::from(y)).abs() < 0.01);
            // One step on the screen is the same step in the world.
            for way in [(1, 0), (0, 1), (-1, -1)] {
                let next = facing.cell(cell.offset(facing.way_back(way), 0));
                assert_eq!(next, facing.cell(cell).offset(way, 0));
            }
        }
        assert_eq!(facing.left().right(), facing);
    }
    // Looking east, what lies to the east is up the screen.
    assert_eq!(Facing::East.way((1, 0)), (0, -1));
    assert_eq!(Facing::East.way((0, 1)), (1, 0));
}

#[test]
fn a_broad_trunk_stays_in_one_piece_when_the_camera_turns() {
    let trees = Plant::all().filter(|plant| plant.tree()).take(1);
    let trees = trees.map(|plant| timber::tree(plant.species(), 30.0, [9, 80, 7, 3]));
    let tree = timber::widened(&trees.last().unwrap_or_default());
    for facing in [Facing::North, Facing::East, Facing::South, Facing::West] {
        let turned = timber::turned(tree.clone(), facing);
        assert_eq!(turned.len(), tree.len());
        let (x, y) = facing.way((1, 1));
        let (x, y) = (x.min(0), y.min(0));
        for (u, v) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let at = (0, y.saturating_add(v), x.saturating_add(u));
            assert_eq!(turned.get(&at).map(|bit| bit.wood), Some(Wood::Trunk));
        }
    }
}

#[test]
fn running_is_faster_than_walking() {
    let world = sample();
    let after = |runs| {
        let mut player = Player::at(HOME);
        player.runs = runs;
        for _ in 0..6 {
            player.tick(&world, 0.05, Some((1, 0)), None);
        }
        f32::from(player.cell.0) + player.progress
    };
    assert!(after(true) > after(false) + 0.5);
}

#[test]
fn open_ground_has_eight_neighbors() {
    let world = sample();
    let unique: std::collections::HashSet<_> = world.neighbors(HOME).map(|(c, _)| c).collect();
    assert_eq!(unique.len(), 8);
}

#[test]
fn diagonals_never_cut_corners_and_slide_along_walls() {
    let mut world = sample();
    world.set(Cell(1, 0, 0), Block::Solid(Rock::Limestone));
    assert_eq!(world.step(HOME, (1, 1)), None);
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 1)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(0, 1, 0));
}

#[test]
fn arrow_tap_then_continuous_walk() {
    let world = sample();
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 0)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(1, 0, 0));
    assert!(p.path.is_empty());
    for _ in 0..6 {
        p.tick(&world, 0.1, Some((1, 0)), None);
    }
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(5, 0, 0));
    assert_eq!(p.steps, 5);
}

#[test]
fn changing_from_click_to_keyboard_finishes_one_step_first() {
    let world = sample();
    let mut p = Player::default();
    assert!(p.go_to(&world, Cell(17, 0, 0)));
    p.tick(&world, 0.1, None, None);
    p.tick(&world, 0.1, None, Some((-1, 0)));
    assert_eq!(p.cell, Cell(1, 0, 0));
    p.tick(&world, 0.1, None, None);
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, HOME);
    assert!(p.path.is_empty());
}

#[test]
fn a_diagonal_step_takes_longer() {
    let world = sample();
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 1)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, HOME);
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(1, 1, 0));
}

#[test]
fn high_ground_turns_transparent_only_where_it_hides_the_player() {
    let grass = Block::Floor(Terrain::Ground);
    let position = (0.0, 0.0, 0.0);
    assert!(veil(Lay::Square, Cell(0, 1, 1), grass, position) < 0.5);
    assert!(veil(Lay::Square, Cell(0, 2, 4), grass, position) < 0.5);
    for (cell, reason) in [
        (Cell(0, 1, 0), "same height"),
        (Cell(0, -1, 4), "behind the player"),
        (Cell(3, 1, 4), "aside"),
        (Cell(0, 7, 4), "too far to hide them"),
    ] {
        assert!(veil(Lay::Square, cell, grass, position) >= 1.0, "{reason}");
    }
}

#[test]
fn the_mouse_reaches_through_transparent_ground() {
    let mut world = sample();
    world.set(Cell(0, 1, 0), Block::Solid(Rock::Limestone));
    world.set(Cell(0, 1, 1), Block::Floor(Terrain::Ground));
    let point = (0.0, 0.2);
    let wall =
        cell_at(&Scape::north(&world), Lay::Square, TOP, point, |_, _| true).map(|(cell, _)| cell);
    assert_eq!(wall, Some(Cell(0, 1, 1)));
    let through = cell_at(
        &Scape::north(&world),
        Lay::Square,
        TOP,
        point,
        |cell, block| veil(Lay::Square, cell, block, (0.0, 0.0, 0.0)) > 0.65,
    );
    assert_eq!(through.map(|(cell, _)| cell), Some(HOME));
}

/// A name, two longitudes, two latitudes, the climates that belong there and their least share.
type Place = (
    &'static str,
    (f32, f32),
    (f32, f32),
    fn(Climate) -> bool,
    f32,
);

/// The rules must give the real Earth its own climates, from its relief alone.
#[test]
fn the_real_earth_gets_its_own_climates() {
    let earth =
        Planet::earth(&Progress::default()).unwrap_or_else(|| Planet::new(0, &Progress::default()));
    assert!(earth.real, "the picture of the Earth cannot be read");
    // Share of the climates that fit, between two longitudes and two latitudes.
    let share =
        |(west, east): (f32, f32), (south, north): (f32, f32), fits: fn(Climate) -> bool| {
            let (mut good, mut all) = (0.0_f32, 0.0_f32);
            for (x, y) in columns() {
                let longitude = (f32::from(x) + 0.5) * 360.0 / 512.0;
                let latitude = (f32::from(y) + 0.5) * -180.0 / 512.0;
                if earth.sea.get(x, y) == Some(false)
                    && (west..east).contains(&longitude)
                    && (south..north).contains(&latitude)
                {
                    all += 1.0;
                    good += f32::from(u8::from(earth.climate(x, y).is_some_and(fits)));
                }
            }
            good / all.max(1.0)
        };
    let dry = |c| matches!(c, Climate::Desert(_) | Climate::Steppe(_));
    let hot = |c| matches!(c, Climate::Rainforest | Climate::Monsoon | Climate::Savanna);
    let snowy = |c| matches!(c, Climate::Snowy(..));
    let mild = |c| matches!(c, Climate::Mild(..));
    let icy = |c| matches!(c, Climate::Tundra | Climate::IceCap);
    let places: [Place; 10] = [
        ("Sahara", (-10.0, 30.0), (18.0, 28.0), dry, 0.9),
        ("Arabia", (42.0, 54.0), (17.0, 29.0), dry, 0.8),
        ("Amazon", (-70.0, -54.0), (-8.0, 1.0), hot, 0.9),
        ("Congo", (14.0, 26.0), (-4.0, 3.0), hot, 0.9),
        ("Borneo", (109.0, 118.0), (-4.0, 6.0), hot, 0.9),
        ("Russia", (32.0, 88.0), (55.0, 63.0), snowy, 0.8),
        ("Canada", (-110.0, -75.0), (50.0, 58.0), snowy, 0.8),
        ("France", (-3.0, 6.0), (44.0, 50.0), mild, 0.5),
        ("Greenland", (-50.0, -30.0), (66.0, 80.0), icy, 0.9),
        ("Antarctica", (-180.0, 180.0), (-90.0, -72.0), icy, 0.9),
    ];
    for (name, across, along, fits, least) in places {
        let found = share(across, along, fits);
        assert!(found >= least, "{name}: {found}");
    }
}

/// A sky with a year of its own, over level ground.
fn sky(warmth: f32, season: f32, (summer, winter): (f32, f32), south: bool) -> Sky {
    let site = Site {
        year: Year {
            warmth,
            season,
            summer,
            winter,
        },
        south,
        north: if south { -0.7 } else { 0.7 },
        ..Site::default()
    };
    // From the first of March, or of September in the south.
    Sky::since(site, if south { 64 } else { 16 })
}

/// What a year looks like on the first morning of each month.
fn months<T>(sky: &mut Sky, look: impl Fn(&Sky) -> T) -> Vec<(String, T)> {
    (0..12)
        .map(|_| {
            let seen = (sky.calendar(), look(sky));
            for _ in 0..192 {
                sky.tick(50.0);
            }
            seen
        })
        .collect()
}

#[test]
fn winter_brings_snow_and_ice_and_summer_takes_them_away() {
    for south in [false, true] {
        let mut sky = sky(3.0, 14.0, (70.0, 50.0), south);
        let year = months(&mut sky, |s| {
            (s.band(0), s.warmth(0), s.season(), s.frozen(0, false))
        });
        for (date, (band, warmth, season, frozen)) in year {
            let deep = date.contains(if south { "July" } else { "January" });
            let high = date.contains(if south { "January" } else { "July" });
            if deep {
                assert!(
                    band.snow > 10.0 && frozen && warmth < 0.0,
                    "{date} {band:?}"
                );
                assert_eq!(season, "Winter");
                assert!(band.leaf < 0.1 && band.green < 0.2, "{date} {band:?}");
            }
            if high {
                assert!(
                    band.snow <= 0.0 && !frozen && warmth > 5.0,
                    "{date} {band:?}"
                );
                assert_eq!(season, "Summer");
                assert!(band.leaf > 0.8 && band.green > 0.6, "{date} {band:?}");
            }
        }
    }
}

#[test]
fn leaves_turn_before_they_fall() {
    let mut sky = sky(9.0, 10.0, (80.0, 80.0), false);
    let mut gold = 0.0_f32;
    for (date, band) in months(&mut sky, |s| s.band(0)) {
        if date.contains("November") {
            gold = band.gold;
        }
        if date.contains("June") {
            assert!(band.gold < 0.05 && band.leaf > 0.8, "{band:?}");
        }
    }
    assert!(gold > 0.2, "{gold}");
}

#[test]
fn hot_places_have_a_dry_and_a_rainy_season_and_no_snow() {
    let mut sky = sky(27.0, 2.0, (260.0, 4.0), false);
    let (mut wet, mut dry) = (0_u32, 0_u32);
    for _ in 0..2_304 {
        sky.tick(50.0);
        assert_ne!(sky.fall(0), Fall::Snow);
        let count = if sky.season() == "Rainy season" {
            &mut wet
        } else {
            &mut dry
        };
        *count = count.saturating_add(u32::from(sky.fall(0) == Fall::Rain));
    }
    assert!(wet > dry.saturating_mul(2), "{wet} {dry}");
}

/// The rain of a year in the game is the one that the planet computed.
#[test]
fn a_year_brings_the_rain_of_the_climate() {
    let mut sky = sky(15.0, 8.0, (110.0, 50.0), false);
    let mut sum = 0.0_f32;
    for _ in 0..23_040 {
        sky.tick(50.0);
        sum += sky.shower();
    }
    let year = sum / 10.0;
    assert!((year - 960.0).abs() < 110.0, "{year}");
}

#[test]
fn high_ground_is_colder_and_keeps_its_snow_longer() {
    let sky = sky(4.0, 12.0, (80.0, 80.0), false);
    assert!(sky.warmth(0) > sky.warmth(250) + 2.0);
    assert!(sky.band(250).snow > sky.band(0).snow);
}

#[test]
fn days_are_long_in_summer_and_the_night_is_dark() {
    let mut sky = sky(3.0, 14.0, (70.0, 50.0), false);
    let mut light = |month: &str| {
        while !sky.calendar().contains(month) {
            sky.tick(50.0);
        }
        let mut sum = 0.0_f32;
        for _ in 0..24 {
            sum += sky.light();
            sky.tick(50.0);
        }
        sum
    };
    let (june, december) = (light("June"), light("December"));
    assert!(june > december + 4.0, "{june} {december}");
    assert!(december < 14.0 && june < 23.0);
}

#[test]
fn the_game_starts_in_the_spring_of_the_place() {
    let places = [
        ((12.0, 10.0), (60.0, 60.0), false, "Spring", "March"),
        ((12.0, 10.0), (60.0, 60.0), true, "Spring", "September"),
        ((2.0, 16.0), (60.0, 30.0), false, "Spring", "April"),
        ((2.0, 16.0), (60.0, 30.0), true, "Spring", "October"),
        ((-10.0, 16.0), (40.0, 10.0), false, "Thaw", "May"),
        ((16.0, 8.0), (5.0, 90.0), false, "Spring", "March"),
        ((27.0, 2.0), (260.0, 4.0), false, "Rainy season", "April"),
        ((27.0, 2.0), (260.0, 4.0), true, "Rainy season", "October"),
        ((26.0, 1.0), (200.0, 200.0), false, "No seasons", "March"),
    ];
    for ((warmth, season), (summer, winter), south, name, month) in places {
        let site = Site {
            year: Year {
                warmth,
                season,
                summer,
                winter,
            },
            south,
            ..Site::default()
        };
        let sky = Sky::over(site, 0);
        assert_eq!(sky.season(), name, "{warmth} {season}");
        let date = sky.calendar();
        assert!(
            date.starts_with("Year 1") && date.contains(month) && date.ends_with("09:00"),
            "{name}: {date}"
        );
    }
}

#[test]
fn the_time_key_goes_around() {
    let mut sky = Sky::over(Site::default(), 0);
    let first = sky.speed();
    sky.hurry();
    assert!(sky.speed() > first);
    for _ in 0..3 {
        sky.hurry();
    }
    assert_eq!(sky.speed(), first);
}

#[test]
fn ice_carries_the_player_until_it_melts() {
    let mut world = sample();
    for x in 3..=9 {
        for y in -3..=3 {
            world.set(Cell(x, y, 0), Block::Floor(Terrain::Water));
        }
    }
    let lake = Cell(6, 0, 0);
    if let Some(column) = world.column(6, 0) {
        world.set_column(
            6,
            0,
            Column {
                bank: 4.0,
                ..column
            },
        );
    }
    world.sky = sky(-20.0, 5.0, (40.0, 40.0), false);
    assert!(!world.wet(lake) && !world.afloat(lake) && world.path(HOME, lake).is_some());
    let mut player = Player::at(lake);
    world.sky = Sky::over(Site::default(), 0);
    player.tick(&world, 0.1, None, None);
    // Then they swim where they are, and can get out.
    assert!(player.cell == lake && world.afloat(lake));
    assert!(player.go_to(&world, HOME));
    live(&world, &mut player, 20, None, |p| p.cell == HOME);
    assert_eq!(player.cell, HOME);
}

/// The state of the plants and of the ground at the start of each month.
fn growth(sky: &mut Sky, name: &str) -> Vec<Look> {
    let found = Plant::named(name);
    let look = |s: &Sky| found.map(|p| p.look(&s.band(0), s.date(), 0.5));
    let year: Vec<_> = months(sky, look)
        .into_iter()
        .filter_map(|(_, look)| look)
        .collect();
    assert_eq!(year.len(), 12, "{name}");
    year
}

/// Months since March of the first look that fits.
fn first(year: &[Look], fits: fn(&Look) -> bool) -> Option<usize> {
    year.iter().position(fits)
}

#[test]
fn plants_follow_the_seasons() {
    let mut sky = sky(10.0, 9.0, (80.0, 70.0), false);
    let oak = growth(&mut sky, "Oak");
    // From March: bare, then green from May, then bare again before January.
    assert!(oak.first().is_some_and(|l| l.bare));
    assert!(oak.get(3..7).is_some_and(|l| l.iter().all(|l| !l.bare)));
    assert!(oak.get(10).is_some_and(|l| l.bare));
    let pine = growth(&mut sky, "Scots pine");
    assert!(pine.iter().all(|l| !l.bare));
    let cherry = growth(&mut sky, "Crab apple");
    let (bloom, fruit) = (
        first(&cherry, |l| l.bloom.is_some()),
        first(&cherry, |l| l.fruit.is_some()),
    );
    assert!(bloom < fruit && bloom >= Some(1) && fruit <= Some(8));
    let mushroom = growth(&mut sky, "Boletus");
    assert!(mushroom.iter().any(|l| l.hidden) && mushroom.iter().any(|l| !l.hidden));
}

#[test]
fn trees_of_the_tropics_shed_in_the_dry_season_only() {
    let mut sky = sky(26.0, 3.0, (200.0, 1.0), false);
    let year = growth(&mut sky, "Umbrella thorn");
    let bare = year.iter().filter(|l| l.bare).count();
    assert!((1..=6).contains(&bare), "{bare}");
    // June to September.
    assert!(year.get(3..7).is_some_and(|l| l.iter().all(|l| !l.bare)));
    // An oak would keep its leaves there, and an evergreen keeps them everywhere.
    let ficus = growth(&mut sky, "Strangler fig");
    assert!(ficus.iter().all(|l| !l.bare));
}

fn year(coldest: f32, warmest: f32, summer: f32, winter: f32) -> Year {
    Year {
        warmth: (coldest + warmest) * 0.5,
        season: (warmest - coldest) * 0.5,
        summer,
        winter,
    }
}

/// The plants of a layer, from anywhere, that suit a climate.
fn suited(year: &Year, homes: &[Home], layer: Layer) -> Vec<(Plant, f32)> {
    let place = Habitat {
        year: *year,
        homes,
        lands: lands::ALL,
        acidity: 6.0,
    };
    Plant::suited(&place, |p| p.species().layer() == layer)
}

/// The names of the plants of a layer that live in a biome under a climate.
fn growing(region: Region, year: &Year, layer: Layer) -> Vec<&'static str> {
    suited(year, homes(region), layer)
        .into_iter()
        .map(|(p, _)| p.name())
        .collect()
}

#[test]
fn plants_live_where_they_do_on_earth() {
    let known = [
        (
            Region::Taiga,
            year(-38.0, 17.0, 60.0, 15.0),
            "Siberian larch",
            "Oak",
        ),
        (
            Region::Broadleaf,
            year(3.0, 19.0, 55.0, 55.0),
            "Oak",
            "Kapok",
        ),
        (
            Region::Broadleaf,
            year(3.0, 19.0, 55.0, 55.0),
            "Beech",
            "Magnolia",
        ),
        (
            Region::MoistBroadleaf,
            year(26.0, 27.0, 150.0, 220.0),
            "Kapok",
            "Oak",
        ),
        (
            Region::Savanna(Zone::Tropical),
            year(20.0, 27.0, 130.0, 10.0),
            "Baobab",
            "Cork oak",
        ),
        (
            Region::Savanna(Zone::Temperate),
            year(8.0, 26.0, 10.0, 80.0),
            "Cork oak",
            "Baobab",
        ),
        (
            Region::SandDesert,
            year(11.0, 32.0, 15.0, 10.0),
            "Saguaro",
            "Birch",
        ),
        (
            Region::Mangrove,
            year(24.0, 28.0, 200.0, 150.0),
            "Red mangrove",
            "Willow",
        ),
        (
            Region::Beach,
            year(25.0, 28.0, 150.0, 90.0),
            "Coconut palm",
            "Scots pine",
        ),
        (
            Region::Swamp(Zone::Temperate, Salt::Fresh),
            year(10.0, 28.0, 130.0, 110.0),
            "Bald cypress",
            "Raffia palm",
        ),
    ];
    for (region, year, lives, never) in known {
        let found = growing(region, &year, Layer::Tree);
        assert!(found.contains(&lives), "{region:?}: {found:?}");
        assert!(!found.contains(&never), "{region:?}: {found:?}");
    }
    // Whatever the climate, something can grow on each kind of soil.
    for region in Region::ALL {
        for coldest in [-45.0_f32, -20.0, 0.0, 12.0, 25.0] {
            for rain in [2.0, 30.0, 90.0, 300.0] {
                let year = year(coldest, coldest.mul_add(0.55, 20.0), rain, rain);
                let herbs = growing(region, &year, Layer::Herb);
                assert_eq!(herbs.is_empty(), homes(region).is_empty(), "{region:?}");
            }
        }
    }
}

#[test]
fn every_kind_of_plant_grows_somewhere() {
    let climates = (-9..6_i8).flat_map(|c| (0..9_i8).map(move |h| (c, h)));
    let mut seen = HashSet::new();
    for (cold, more) in climates {
        for rain in [1.0_f32, 5.0, 12.0, 25.0, 45.0, 80.0, 130.0, 220.0] {
            let coldest = f32::from(cold) * 5.0;
            let year = year(coldest, f32::from(more).mul_add(5.0, coldest), rain, rain);
            let places = Region::ALL.map(homes).into_iter();
            for homes in places.chain([[Home::Bank].as_slice()]) {
                for layer in [Layer::Tree, Layer::Bush, Layer::Herb] {
                    let found = suited(&year, homes, layer);
                    seen.extend(found.into_iter().map(|(p, _)| p));
                }
            }
        }
    }
    let lost: Vec<_> = Plant::all()
        .filter(|p| !seen.contains(p))
        .map(Plant::name)
        .collect();
    assert!(lost.is_empty(), "{lost:?}");
}

/// The distance between two colors.
fn contrast(a: u32, b: u32) -> f32 {
    let (a, b) = (a.to_be_bytes(), b.to_be_bytes());
    let sum: f32 = a
        .iter()
        .zip(b)
        .map(|(a, b)| f32::from(a.abs_diff(b)) * f32::from(a.abs_diff(b)))
        .sum();
    sum.sqrt()
}

#[test]
fn each_biome_has_its_own_color() {
    let land = Region::ALL.iter().filter(|r| !r.ocean() && !r.lake());
    let colors: Vec<_> = land
        .map(|r| (r.name(), region_color(*r, Province::Belt, 0)))
        .collect();
    for (index, (name, color)) in colors.iter().enumerate() {
        for (other, near) in colors.iter().skip(index.saturating_add(1)) {
            let far = contrast(*color, *near);
            assert!(far > 14.0, "{name} and {other}: {far}");
        }
    }
}

#[test]
fn the_ground_changes_color_with_the_season_of_its_climate() {
    let shown = |region, sky: &mut Sky| {
        months(sky, |s| {
            ground_color(region, Province::Basin, 0, &s.band(0))
        })
    };
    let most = |colors: &[(String, u32)]| {
        let pairs = colors
            .iter()
            .flat_map(|a| colors.iter().map(move |b| (a, b)));
        pairs.map(|(a, b)| contrast(a.1, b.1)).fold(0.0, f32::max)
    };
    let savanna = shown(
        Region::Savanna(Zone::Tropical),
        &mut sky(26.0, 3.0, (200.0, 1.0), false),
    );
    let woods = shown(Region::Broadleaf, &mut sky(10.0, 11.0, (80.0, 70.0), false));
    let jungle = shown(
        Region::MoistBroadleaf,
        &mut sky(26.0, 1.0, (200.0, 180.0), false),
    );
    assert!(most(&savanna) > 40.0 && most(&woods) > 50.0);
    assert!(most(&jungle) < 5.0, "{jungle:?}");
}

#[test]
fn each_climate_names_its_own_seasons() {
    let names = |warmth, season, rain| {
        let mut sky = sky(warmth, season, rain, false);
        let mut seen: Vec<_> = months(&mut sky, Sky::season)
            .into_iter()
            .map(|(_, name)| name)
            .collect();
        seen.sort_unstable();
        seen.dedup();
        seen
    };
    assert_eq!(names(26.0, 1.0, (200.0, 190.0)), ["No seasons"]);
    assert_eq!(
        names(26.0, 3.0, (200.0, 1.0)),
        ["Dry season", "Rainy season"]
    );
    assert_eq!(
        names(22.0, 8.0, (250.0, 5.0)),
        ["Cool dry season", "Hot dry season", "Monsoon"]
    );
    assert_eq!(
        names(16.0, 8.0, (6.0, 90.0)),
        ["Dry summer", "First rains", "Spring", "Wet winter"]
    );
    assert_eq!(
        names(11.0, 8.0, (60.0, 60.0)),
        ["Autumn", "Spring", "Summer", "Winter"]
    );
    assert_eq!(
        names(-10.0, 17.0, (40.0, 15.0)),
        ["Autumn", "Long winter", "Short summer", "Thaw"]
    );
    assert_eq!(names(24.0, 8.0, (3.0, 3.0)), ["Cool season", "Hot season"]);
}

/// A closer map shows the coasts and the heights of the wider one.
#[test]
fn closer_maps_follow_the_wider_ones() {
    for planet in planets() {
        let tile = planet.suggest();
        // 32 tiles of the planet across, in cells of 5 km.
        let frame = planet.frame(tile, WIDE);
        let wide = planet.survey(frame, 1.0 / WIDE);
        let mut shares: HashMap<(i16, i16), (usize, usize)> = HashMap::new();
        for (x, y) in columns() {
            let (u, v) = frame.place(f32::from(x), f32::from(y));
            let (Some(u), Some(v), Some(spot)) = (column(u), column(v), wide.get(x, y)) else {
                continue;
            };
            let count = shares.entry((u, v)).or_default();
            count.0 = count.0.saturating_add(usize::from(spot.sea));
            count.1 = count.1.saturating_add(1);
        }
        let known = shares
            .iter()
            .filter(|(at, _)| planet.sea.get(at.0, at.1).is_some());
        let right = known.clone().filter(|(at, count)| {
            planet.sea.get(at.0, at.1) == Some(share(count.0, count.1) > 0.5)
        });
        let part = share(right.count(), known.count());
        assert!(part > 0.9, "{}: coast {part}", planet.seed);

        let mut scene = Scene::region(planet, tile);
        for zoom in [16_i16, 20] {
            let spot = scene.suggest(planet);
            let closer = scene.closer(planet, spot);
            let mut cells: HashMap<(i16, i16), (f32, f32, usize)> = HashMap::new();
            for (x, y) in columns() {
                let half = zoom.div_euclid(2);
                let to = |v: i16, middle: i16| {
                    v.saturating_add(half)
                        .div_euclid(zoom)
                        .saturating_add(middle)
                };
                let cell = cells.entry((to(x, spot.0), to(y, spot.1))).or_default();
                cell.0 += closer.ground.get(x, y).unwrap_or(0.0).max(0.0);
                cell.1 += 1.0;
                cell.2 = cell
                    .2
                    .saturating_add(usize::from(closer.sea.get(x, y) == Some(true)));
            }
            let (mut off, mut coast) = (0.0_f32, 0_usize);
            for ((x, y), (sum, count, sea)) in &cells {
                let own = scene.ground.get(*x, *y).unwrap_or(0.0).max(0.0);
                off += (sum / count - own).abs();
                let wet = f32::from(u16::try_from(*sea).unwrap_or(0)) / count > 0.5;
                coast = coast.saturating_add(usize::from(scene.sea.get(*x, *y) != Some(wet)));
            }
            let off = off / f32::from(u16::try_from(cells.len()).unwrap_or(1));
            let (low, high) = scene.range(spot, scene.reach());
            assert!(
                off < (high - low).mul_add(0.12, 2.0),
                "{}: {off} m off between {low} and {high}",
                planet.seed
            );
            assert!(share(coast, cells.len()) < 0.05, "{}: {coast}", planet.seed);
            scene = closer;
        }
    }
}

/// The island keeps its shape, its mountains and its size, and no lake of ours lies on it.
#[test]
fn sardinia_is_still_sardinia_from_close() {
    let earth =
        Planet::earth(&Progress::default()).unwrap_or_else(|| Planet::new(0, &Progress::default()));
    let region = Scene::region(&earth, (12, -114));
    let land: Vec<_> = columns()
        .filter(|(x, y)| x.abs() < 130 && (-200..200).contains(y))
        .filter(|(x, y)| region.sea.get(*x, *y) == Some(false))
        .collect();
    let area = f32::from(u16::try_from(land.len()).unwrap_or(0)) * 0.64 * 0.64;
    assert!((21_000.0..27_000.0).contains(&area), "{area} km2");
    let high = land.iter().filter_map(|(x, y)| region.ground.get(*x, *y));
    let high = high.fold(0.0, f32::max);
    assert!((1_200.0..2_000.0).contains(&high), "{high} m");
    let lakes = land
        .iter()
        .filter(|(x, y)| region.lake.get(*x, *y) == Some(true))
        .count();
    assert_eq!(lakes, 0);
    let long = |axis: fn(&(i16, i16)) -> i16| {
        let values = || land.iter().map(axis);
        values()
            .max()
            .unwrap_or(0)
            .saturating_sub(values().min().unwrap_or(0))
    };
    let (wide, tall) = (long(|c| c.0), long(|c| c.1));
    assert!(tall > wide.saturating_mul(3).div_euclid(2), "{wide} {tall}");
}

#[test]
fn the_relief_of_the_earth_is_the_measured_one() {
    let earth =
        Planet::earth(&Progress::default()).unwrap_or_else(|| Planet::new(0, &Progress::default()));
    // Longitude, latitude, and the heights in meters between which the ground lies.
    let places = [
        ("Tibet", (88.0, 33.0), (4_300.0, 5_600.0)),
        ("Paris", (2.35, 48.85), (10.0, 150.0)),
        ("Mont Blanc", (6.86, 45.83), (2_500.0, 4_900.0)),
        ("Amazon", (-60.0, -3.5), (1.0, 120.0)),
        ("Denver", (-105.0, 39.7), (1_400.0, 1_900.0)),
        ("Atlantic", (-55.0, 30.0), (-6_500.0, -2_000.0)),
    ];
    for (name, (across, up), (low, high)) in places {
        let (x, y) = (across / 0.703_125 - 0.5, up / -0.351_562_5 - 0.5);
        let height = earth.land.at(x, y, 0.01).height;
        assert!((low..high).contains(&height), "{name}: {height} m");
    }
}

/// Drainage follows from the place: nothing else may change it.
#[test]
fn drainage_follows_the_slope_the_water_and_the_climate() {
    let ground = |slope, river, year| Ground {
        rock: Province::Basin,
        slope,
        river,
        shore: false,
        year,
    };
    let (mild, desert, cold) = (
        year(4.0, 20.0, 80.0, 80.0),
        year(14.0, 34.0, 3.0, 3.0),
        year(-30.0, 2.0, 30.0, 20.0),
    );
    let plain = ground(0.1, 0.0, mild).drainage();
    assert!(ground(0.9, 0.0, mild).drainage() > plain + 10.0);
    assert!(ground(0.1, 1.0, mild).drainage() < plain - 8.0);
    assert!(ground(0.1, 0.0, desert).drainage() < plain - 10.0);
    assert!(ground(0.1, 0.0, cold).drainage() < plain - 10.0);
    let granite = Ground {
        rock: Province::Shield,
        ..ground(0.1, 0.0, mild)
    };
    assert!(granite.drainage() < plain);
}

/// The place suggested on a planet.
fn suggested(planet: &Planet) -> (f32, f32) {
    let (x, y) = planet.suggest();
    (f32::from(x), f32::from(y))
}

#[test]
fn the_map_of_a_planet_shows_land_and_sea() {
    let planet = Planet::new(7, &Progress::default());
    for chart in [
        Chart::planet(&planet),
        Chart::around(&planet, suggested(&planet), 32.0),
    ] {
        let bytes = chart.bytes();
        let pixels = usize::from(SIDE).saturating_mul(usize::from(SIDE));
        assert_eq!(bytes.len(), pixels.saturating_mul(4));
        let blue = bytes
            .chunks_exact(4)
            .filter(|p| matches!(p, [r, _, b, _] if b > r && b.saturating_sub(*r) > 40))
            .count();
        let part = share(blue, pixels);
        assert!((0.02..0.9).contains(&part), "{part}");
    }
}

/// A sky with a river, and how stormy July and January are.
fn stormy(warmth: f32, season: f32, rain: (f32, f32), gales: [f32; 2], sea: Option<f32>) -> Sky {
    let year = Year {
        warmth,
        season,
        summer: rain.0,
        winter: rain.1,
    };
    let site = Site {
        year,
        upstream: year,
        gales,
        sea,
        north: 0.5,
        ..Site::default()
    };
    Sky::over(site, 0)
}

/// Mean height of the rivers in each month of several years.
fn stages(mut sky: Sky, flow: f32) -> HashMap<String, f32> {
    let mut sums: HashMap<String, (f32, f32)> = HashMap::new();
    for _ in 0..2_304 * 4 {
        sky.tick(50.0);
        let date = sky.calendar();
        let month = date.split_whitespace().nth(2);
        let sum = sums.entry(month.unwrap_or_default().to_owned());
        let sum = sum.or_default();
        *sum = (sum.0 + sky.stage(flow), sum.1 + 1.0);
    }
    sums.into_iter()
        .map(|(month, (sum, count))| (month, sum / count))
        .collect()
}

#[test]
fn rivers_rise_with_the_rain_and_with_the_melting_snow() {
    let year = |sky, flow| {
        let stages = stages(sky, flow);
        move |month: &str| stages.get(month).copied().unwrap_or(f32::NAN)
    };
    for flow in [1.0, 5_000.0] {
        // The monsoon fills the rivers from July on, and they are almost dry in April.
        let india = year(stormy(26.0, 4.0, (250.0, 8.0), [0.0; 2], None), flow);
        let (high, low) = (india("August"), india("April"));
        assert!(high > 0.3 && low < -0.5 && high - low > 1.3, "{high} {low}");
        // The snow of Russia holds the water back, and lets it all go by May.
        let russia = year(stormy(3.0, 15.0, (70.0, 40.0), [0.6, 0.9], None), flow);
        let (high, low) = (russia("May"), russia("February"));
        assert!(high > 0.5 && low < -0.5 && high - low > 1.3, "{high} {low}");
        // The Mediterranean is dry in summer.
        let greece = year(stormy(16.0, 8.0, (12.0, 85.0), [0.1, 0.8], None), flow);
        let (high, low) = (greece("January"), greece("August"));
        assert!(high > 0.2 && low < -0.5 && high - low > 1.3, "{high} {low}");
    }
}

#[test]
fn each_climate_has_its_own_storms() {
    let hours = |mut sky: Sky| {
        let mut hours: HashMap<&str, u32> = HashMap::new();
        for _ in 0..2_304 * 5 {
            sky.tick(50.0);
            if let Some(storm) = sky.storm(0) {
                let count = hours.entry(storm.name()).or_default();
                *count = count.saturating_add(1);
                assert!(length(sky.wind().0, sky.wind().1) > 1.0);
            }
        }
        move |name: &str| hours.get(name).copied().unwrap_or(0)
    };
    let russia = hours(stormy(3.0, 15.0, (70.0, 40.0), [0.6, 0.9], None));
    assert!(russia("Blizzard") > 100 && russia("Cyclone") == 0 && russia("Sandstorm") == 0);
    let islands = hours(stormy(26.0, 3.0, (250.0, 60.0), [0.0; 2], Some(28.5)));
    assert!(islands("Cyclone") > 30 && islands("Thunderstorm") > 200);
    assert!(islands("Blizzard") == 0 && islands("Storm") == 0);
    let desert = hours(stormy(25.0, 8.0, (1.0, 3.0), [0.0; 2], None));
    assert!(desert("Sandstorm") > 100 && desert("Thunderstorm") < 60);
}

/// The columns that answer to a river are its own, and the ground around it that lies as low.
#[test]
fn floods_only_spread_over_ground_as_low_as_the_river() {
    let mut floods = 0_u32;
    for world in worlds() {
        for (x, y) in World::columns() {
            let Some(column) = world.column(x, y) else {
                continue;
            };
            let Some(turn) = column.turn else { continue };
            if turn.stage < 0.0 {
                assert!(column.stream.is_some());
                continue;
            }
            floods = floods.saturating_add(1);
            let top = world.top(x, y, TOP);
            assert!(!matches!(top, Some((_, Block::Floor(Terrain::Water)))));
            let fed = (-1..=1_i16).any(|dy| {
                (-1..=1_i16).any(|dx| {
                    let near = world.column(x.saturating_add(dx), y.saturating_add(dy));
                    (dx, dy) != (0, 0) && near.is_none_or(|near| near.ground == column.ground)
                })
            });
            assert!(fed, "{x} {y}");
        }
    }
    assert!(floods > 1_000, "{floods}");
}

/// A river and the low ground next to it, over a year of monsoon.
#[test]
fn a_river_floods_its_banks_and_runs_dry() {
    let mut world = World::empty(0);
    let (river, bank, tree) = (Cell(0, 0, 0), Cell(1, 0, 0), Cell(1, 1, 0));
    let covers = [
        (river, Terrain::Water, -1.5),
        (bank, Terrain::Ground, 0.8),
        (tree, plant("Oak"), 0.8),
    ];
    for (cell, kind, stage) in covers {
        world.set(cell, Block::Floor(kind));
        let column = world.column(cell.0, cell.1);
        let turn = Some(Turn {
            stage,
            ..Turn::default()
        });
        if let Some(column) = column {
            world.set_column(cell.0, cell.1, Column { turn, ..column });
        }
    }
    world.sky = stormy(26.0, 4.0, (250.0, 8.0), [0.0; 2], None);
    let today = |world: &World, cell| world.block(cell).map(|block| world.today(cell, block));
    let (mut high, mut low) = (false, false);
    for _ in 0..2_304 {
        world.sky.tick(50.0);
        let stage = world.sky.stage(1.0);
        assert_eq!(world.wet(river), stage >= -1.5);
        assert!(world.open(river) && world.open(bank));
        assert!(!world.open(tree));
        assert_eq!(world.flooded(tree), stage >= 0.8);
        if stage > 1.5 {
            high = true;
            assert_eq!(today(&world, bank), Some(Block::Floor(Terrain::Water)));
            assert!(world.depth(bank) > 1.1);
        } else if stage > 0.8 {
            assert!(world.wet(bank) && world.flooded(bank) && !world.afloat(bank));
        }
        if stage < -1.5 {
            low = true;
            assert_eq!(today(&world, river), Some(Block::Floor(Terrain::Bed)));
        }
    }
    assert!(high && low);
}

/// Level ground of one kind where the plants given can grow, each layer with its share of room.
fn field(low: i16, wide: i16, found: [&[&str]; 3], room: [f32; 3]) -> Growth {
    let anchor = Anchor {
        east: 0,
        south: 0,
        seed: 42,
    };
    let found = found.map(|names| {
        let plants = names.iter().filter_map(|name| Plant::named(name));
        plants.map(|plant| (plant, 1.0)).collect()
    });
    let mut growth = Growth::new(low, wide, anchor, 0);
    let kind = Kind::new(found, room, 1.0, (6.3, 1.0), false);
    let site = growth.list(&Arc::new(vec![kind]));
    for at in growth.columns() {
        // One row in the middle is often walked.
        let trail = at.1 == 0;
        growth.put(
            at,
            Spot::Soil {
                site,
                trail,
                level: 0,
            },
            None,
        );
    }
    growth
}

/// Every plant of a piece of ground.
fn alive(growth: &Growth) -> impl Iterator<Item = ((i16, i16), Life)> + '_ {
    let all = growth.columns();
    all.filter_map(|(x, y)| Some(((x, y), growth.get(x, y)?)))
}

fn count(growth: &Growth, name: &str) -> usize {
    let plant = Plant::named(name);
    alive(growth)
        .filter(|(_, life)| Some(life.plant) == plant)
        .count()
}

#[test]
fn bare_ground_turns_into_a_wood_step_by_step() {
    let found = [
        ["Birch", "Beech"].as_slice(),
        ["Hazel"].as_slice(),
        ["Wood fern", "Fescue"].as_slice(),
    ];
    let mut growth = field(-64, 128, found, [1.2, 0.07, 0.4]);
    let mut seen = Vec::new();
    for turn in 1..=170_u8 {
        growth.step(PACE);
        if [2, 16, 60, 170].contains(&turn) {
            let now = f32::from(growth.now());
            let tall = alive(&growth)
                .filter(|(_, life)| life.plant.tree() && life.height(now) >= TRUNK)
                .count();
            seen.push((
                tall,
                count(&growth, "Birch"),
                count(&growth, "Beech"),
                alive(&growth).count(),
            ));
        }
    }
    let [start, young, grown, old] = *seen.as_slice() else {
        return;
    };
    // The herbs come first, then the trees.
    assert!(start.0 < young.0 && start.3 > 1_000, "{seen:?}");
    // Birches grow fast in the light. Beeches stand their shade, and replace them over centuries, as
    // the old leaves hold back some of their seeds too.
    assert!(young.1 > young.2.saturating_mul(10), "{seen:?}");
    assert!(grown.1 > old.1 && old.2 > old.1, "{seen:?}");
    // The wood never closes: there is light and water for so many trees only.
    for stage in [young, grown, old] {
        assert!((0.03..0.3).contains(&share(stage.0, 16_384)), "{seen:?}");
    }
    // No tree closes a way.
    assert!(!alive(&growth).any(|((_, y), life)| y == 0 && life.plant.tree()));
    // All ages live side by side.
    let now = f32::from(growth.now());
    let ages: HashSet<_> = alive(&growth)
        .filter(|(_, life)| life.plant.tree())
        .filter_map(|(_, life)| column(life.age(now) / 25.0))
        .collect();
    assert!(ages.len() > 4, "{ages:?}");
}

#[test]
fn seeds_fall_close_to_the_plants_they_come_from() {
    let mut growth = field(-48, 96, [&["Oak"], &[], &[]], [1.2, 0.0, 0.0]);
    let Some(oak) = Plant::named("Oak") else {
        return;
    };
    let parent = Life {
        plant: oak,
        born: -60,
    };
    let spot = Spot::Soil {
        site: 0,
        trail: false,
        level: 0,
    };
    for x in -6..=6_i16 {
        growth.put((x.saturating_mul(7), 20), spot, Some(parent));
    }
    for _ in 0..5 {
        growth.step(PACE);
    }
    let (near, far): (Vec<_>, Vec<_>) = alive(&growth)
        .filter(|(_, life)| life.born > 0)
        .partition(|((_, y), _)| (14..=26).contains(y));
    // The strip along them is a seventh of the field. Far from them, few seeds ever land.
    let (near, far) = (near.len(), far.len());
    assert!(near.saturating_mul(3) > far && far > 0, "{near} {far}");
}

/// Two pieces of ground that overlap are made apart from each other.
#[test]
fn plants_do_not_depend_on_where_the_ground_ends() {
    let found = [
        ["Oak", "Birch"].as_slice(),
        ["Hazel"].as_slice(),
        ["Fescue", "Daisy"].as_slice(),
    ];
    let mut wide = field(-96, 192, found, [1.0, 0.1, 0.5]);
    let mut close = field(-70, 130, found, [1.0, 0.1, 0.5]);
    // Storms, fires in old leaves and fallen trunks do not change that.
    let year = Ledger::default().with(Air {
        gale: (6.0, 2.0),
        dry: 1.0,
        blaze: (1.5, 1.0),
        breeze: (-0.8, 0.5),
        ..Air::default()
    });
    for growth in [&mut wide, &mut close] {
        growth.scatter();
        growth.live(&year);
        for _ in 0..3 {
            growth.step(10);
        }
    }
    assert!(wide.columns().any(|(x, y)| wide.log(x, y).is_some()));
    assert!(wide.columns().any(|(x, y)| wide.humus(x, y).ash > 0.5));
    // A step carries nothing further than a square and a crown.
    for (x, y) in columns().filter(|(x, y)| x.abs().max(y.abs()) <= 24) {
        assert_eq!(wide.get(x, y), close.get(x, y), "{x}, {y}");
        assert_eq!(wide.log(x, y), close.log(x, y), "{x}, {y}");
    }
    assert!(alive(&close).count() > 5_000);
}

#[test]
fn the_plants_of_the_world_change_with_the_years_and_leave_the_ways_open() {
    let Some((planet, _)) = pairs().get(2) else {
        return;
    };
    let atlas = Atlas::found(
        Arc::clone(planet),
        planet.suggest(),
        None,
        None,
        Arc::default(),
    );
    let mut world = World::new(&atlas);
    let before = print_of(&world);
    let side = HIGH.saturating_sub(LOW).saturating_add(1);
    let mut growth = world.plants(LOW, side);
    // Floods, and frosts while the trees are in flower.
    let hard = Ledger::flood(4.0, 1.0).under_sun([0.8, 1.0, 1.1], frosty(0.3, -7.0));
    growth.live(&hard);
    for _ in 0..3 {
        growth.step(PACE);
    }
    world.plant(&growth);
    assert_eq!(world.years, 3);
    assert_ne!(print_of(&world), before);
    let (mut young, mut old) = (0_usize, 0_usize);
    for (cell, block) in tops(&world) {
        match block {
            Block::Floor(Terrain::Sapling(tree)) => {
                assert!(tree.tree() && world.open(cell), "{cell:?}");
                young = young.saturating_add(1);
            }
            Block::Floor(Terrain::Plant(tree)) if tree.tree() => {
                assert!(!world.open(cell), "{cell:?}");
                let high = world
                    .life(cell.0, cell.1)
                    .map_or(0.0, |life| life.height(world.age()));
                assert!(high >= TRUNK, "{cell:?}: {high} m");
                old = old.saturating_add(1);
            }
            _ => {}
        }
    }
    assert!(young > 100 && old > 1_000, "{young} {old}");
    // The ground that is made later has lived through the same years.
    let plots = atlas.plots(std::iter::once((0, 0)), &vec![hard; 3]);
    let mut later = World::new(&atlas);
    later.years = 3;
    assert!(later.gather(&atlas, (0, 0), &plots) == Cell(0, 0, 0));
    let middle = || columns().filter(|(x, y)| x.abs().max(y.abs()) <= 60);
    let same = middle().filter(|(x, y)| world.life(*x, *y) == later.life(*x, *y));
    assert!(share(same.count(), middle().count()) > 0.9);
    // So has its soil, with the silt of each flood.
    let silt = |world: &World, (x, y)| world.column(x, y).map_or(0.0, |c| c.humus.silt);
    assert!(columns().any(|at| silt(&world, at) > 0.3));
    for at in middle() {
        let (here, there) = (silt(&world, at), silt(&later, at));
        assert!((here - there).abs() < 1e-3, "{at:?}: {here} {there}");
    }
    // All that could be reached still can, but for a few corners.
    let (now, then) = (reach(&world).len(), reach(&World::new(&atlas)).len());
    assert!(share(now, then) > 0.95, "{now} {then}");
}

/// The parts of the world whose plants grow at a longitude and a latitude.
fn origin(earth: &Planet, (longitude, latitude): (f32, f32)) -> u8 {
    earth.lands(longitude / 0.703_125, latitude / -0.351_562_5)
}

#[test]
fn each_continent_has_its_own_plants() {
    let earth =
        Planet::earth(&Progress::default()).unwrap_or_else(|| Planet::new(0, &Progress::default()));
    for (name, place, part) in [
        ("Kansas", (-98.0, 38.0), lands::NORTH),
        ("Amazon", (-62.0, -5.0), lands::SOUTH),
        ("Germany", (11.0, 50.0), lands::EURASIA),
        ("Siberia", (100.0, 60.0), lands::EURASIA),
        ("Congo", (22.0, -2.0), lands::AFRICA),
        ("Kalahari", (22.0, -23.0), lands::AFRICA),
        ("Borneo", (114.0, 1.0), lands::INDIES),
        ("Australia", (134.0, -24.0), lands::OCEANIA),
    ] {
        assert_eq!(origin(&earth, place), part, "{name}");
    }
    // The same desert has other plants on the other side of the sea.
    let trees = |lands: u8| -> Vec<_> {
        let place = Habitat {
            year: year(13.0, 33.0, 12.0, 10.0),
            homes: homes(Region::SandDesert),
            lands,
            acidity: 6.0,
        };
        Plant::suited(&place, |p| p.species().layer() == Layer::Tree)
            .into_iter()
            .map(|(p, _)| p.name())
            .collect()
    };
    let (sahara, sonora) = (trees(lands::AFRICA), trees(lands::NORTH));
    assert!(sonora.contains(&"Saguaro"), "{sonora:?}");
    assert!(!sahara.contains(&"Saguaro"), "{sahara:?}");
    // Other planets have several parts too.
    for planet in planets() {
        let parts: HashSet<_> = tiles(planet)
            .zip(columns())
            .filter(|((_, tile), _)| !tile.region.ocean())
            .map(|(_, (x, y))| planet.lands(f32::from(x), f32::from(y)))
            .collect();
        assert!(parts.len() > 3, "{}: {parts:?}", planet.seed);
    }
}

#[test]
fn plants_have_a_size_an_age_and_seeds() {
    for plant in Plant::all() {
        let species = plant.species();
        let name = plant.name();
        let grown = species.grown();
        let old = f32::from(species.years);
        assert!(grown > 0.0 && grown <= old, "{name}");
        let heights = [0.0, 0.1, 0.3, 0.6, 1.0].map(|part| species.height(part * old));
        assert!(heights.is_sorted(), "{name}: {heights:?}");
        assert!(!species.ripe(0.0) && species.ripe(grown), "{name}");
        if plant.tree() {
            assert!(species.height(0.0) < TRUNK, "{name}");
            assert!(species.height(old) > TRUNK, "{name}");
        }
    }
}

/// The plants that the player asked for. Some stand for a whole kind, such as the umbrella thorn for
/// the acacias.
const ASKED: &str = "Alfalfa, Barley, Bitter vetch, Blood amaranth, Buckwheat, Cotton, Elephant-head \
        amaranth, Finger millet, Flax, Fonio, Foxtail millet, Hard wheat, Hemp, Jute, Kaniwa, \
        Kenaf, Maize, Oats, Papyrus sedge, Pearl millet, Pendant amaranth, Purple amaranth, \
        Quinoa, Ramie, Red spinach, Rice, Rye, Single-grain wheat, Soft wheat, Sorghum, Spelt, \
        Teff, Two-grain wheat, White millet, Artichoke, Asparagus, Bambara groundnut, Broad \
        bean, Beet, Bilberry, Bitter melon, Blackberry, Blueberry, Cabbage, Caper, Cassava, \
        Celery, Chickpea, Chicory, Cowpea, Cucumber, Cranberry, Eggplant, Garden cress, Garlic, \
        Grape, Horned melon, Leek, Lentil, Lesser yam, Lettuce, Long yam, Mung bean, Muskmelon, \
        Onion, Parsnip, Passion fruit, Pea, Peanut, Pepper, Pineapple, Potato, Purple yam, \
        Radish, Raspberry, Red bean, Rhubarb, Soybean, Spinach, Squash, String bean, Sweet \
        potato, Taro, Tomatillo, Tomato, Turnip, Urad bean, Watermelon, White yam, Wild carrot, \
        Winter melon, Strawberry, Abaca, Umbrella thorn, Alder, Almond, Apple, Apricot, Ash, \
        Avocado, Banana, Bayberry, Birch, Bitter orange, Cacao tree, Candlenut, Carambola, \
        Cashew, Cedar, Cherry, Chestnut, Citron, Coconut palm, Coffee, Custard-apple, Date palm, \
        Desert lime, Durian, Finger lime, Ginkgo, Guava, Hazel, Kapok, Kumquat, Siberian larch, \
        Lime, Lychee, Macadamia, Mahogany, Mango tree, Red mangrove, Maple, Oak, Olive, Orange, \
        Papaya, Paradise nut, Peach, Pear, Pecan, Persimmon, Scots pine, Plum, Pomegranate, \
        Pomelo, Rambutan, Round lime, Rubber tree, Saguaro, Sand pear, Tea, Walnut, Willow";

#[test]
fn the_plants_that_feed_people_grow_wild_where_they_come_from() {
    let names: Vec<_> = ASKED.split(", ").collect();
    assert_eq!(names.len(), 153);
    for name in names {
        assert!(Plant::named(name).is_some(), "{name}");
    }
    let steppe = year(-5.0, 23.0, 35.0, 35.0);
    let forest = year(20.0, 27.0, 190.0, 60.0);
    let sahel = year(21.0, 33.0, 60.0, 1.0);
    for (name, region, year, own, other) in [
        (
            "Rye",
            Region::Grassland(Zone::Temperate),
            steppe,
            lands::EURASIA,
            lands::NORTH,
        ),
        (
            "Mango tree",
            Region::DryBroadleaf,
            forest,
            lands::INDIES,
            lands::SOUTH,
        ),
        (
            "Papaya",
            Region::DryBroadleaf,
            forest,
            lands::SOUTH,
            lands::INDIES,
        ),
        (
            "Watermelon",
            Region::Savanna(Zone::Tropical),
            sahel,
            lands::AFRICA,
            lands::SOUTH,
        ),
    ] {
        let lives = |lands| {
            let place = Habitat {
                year,
                homes: homes(region),
                lands,
                acidity: 6.0,
            };
            Plant::suited(&place, |_| true)
                .iter()
                .any(|(plant, _)| plant.name() == name)
        };
        assert!(lives(own) && !lives(other), "{name}");
    }
}

/// Ground with a grown oak every few columns, and one young tree in each gap.
fn nursery(name: &str, gap: i16, room: f32) -> Growth {
    let mut growth = field(-40, 80, [&["Oak", name], &[], &[]], [room, 0.0, 0.0]);
    let spot = Spot::Soil {
        site: 0,
        trail: false,
        level: 0,
    };
    let place = |growth: &mut Growth, at, name: &str, born| {
        let life = Plant::named(name).map(|plant| Life { plant, born });
        growth.put(at, spot, life);
    };
    for (row, line) in (-36..36_i16)
        .step_by(8)
        .flat_map(|y| (-36..36_i16).step_by(8).map(move |x| (x, y)))
    {
        place(&mut growth, (row, line), name, 0);
        let half = gap.div_euclid(2);
        let back = half.saturating_neg();
        if gap > 0 {
            for (dx, dy) in [(half, 0), (back, 0), (0, half), (0, back)] {
                let at = (row.saturating_add(dx), line.saturating_add(dy));
                place(&mut growth, at, "Oak", -100);
            }
        }
    }
    growth
}

/// The mean height of the young trees that are left after some years, and how many they are.
fn raised(name: &str, gap: i16, room: f32) -> (f32, usize) {
    let mut growth = nursery(name, gap, room);
    for _ in 0..3 {
        growth.step(PACE);
    }
    let now = f32::from(growth.now());
    let left: Vec<_> = (-36..36_i16)
        .step_by(8)
        .flat_map(|y| (-36..36_i16).step_by(8).map(move |x| (x, y)))
        .filter_map(|(x, y)| growth.get(x, y))
        .filter(|life| life.born <= 15 && life.plant.name() == name)
        .map(|life| life.height(now))
        .collect();
    let count = f32::from(u16::try_from(left.len()).unwrap_or(1)).max(1.0);
    (left.iter().sum::<f32>() / count, left.len())
}

#[test]
fn crowns_hold_back_young_trees_that_need_light() {
    let (open, shaded) = (raised("Birch", 0, 3.0), raised("Birch", 6, 3.0));
    assert!(
        shaded.0 < open.0 * 0.7 || shaded.1 * 2 < open.1,
        "{open:?} {shaded:?}"
    );
    // A beech stands the same shade.
    let (open, shaded) = (raised("Beech", 0, 3.0), raised("Beech", 6, 3.0));
    assert!(
        shaded.0 > open.0 * 0.8 && shaded.1 * 4 > open.1 * 3,
        "{open:?} {shaded:?}"
    );
    // With less water, the roots of the oaks leave too little for it.
    let dry = raised("Beech", 6, 0.4);
    assert!(dry.0 < shaded.0 * 0.8, "{shaded:?} {dry:?}");
}

#[test]
fn a_gap_in_a_wood_closes_by_itself() {
    let found = [
        ["Birch", "Beech"].as_slice(),
        ["Raspberry"].as_slice(),
        ["Wood fern", "Fireweed"].as_slice(),
    ];
    let mut growth = field(-64, 128, found, [1.2, 0.1, 0.4]);
    for _ in 0..80 {
        growth.step(PACE);
    }
    let spot = Spot::Soil {
        site: 0,
        trail: false,
        level: 0,
    };
    let inside = || (-9..=9_i16).flat_map(|y| (-9..=9_i16).map(move |x| (x, y.saturating_sub(30))));
    // Whatever takes the trees away, an axe or a storm, the ground is free again.
    for (x, y) in inside() {
        if growth.get(x, y).is_some_and(|life| life.plant.tree()) {
            growth.put((x, y), spot, None);
        }
    }
    let seen = |growth: &Growth| {
        let now = f32::from(growth.now());
        let lives: Vec<_> = inside().filter_map(|(x, y)| growth.get(x, y)).collect();
        let named = |name: &str| lives.iter().filter(|l| l.plant.name() == name).count();
        let tall = lives
            .iter()
            .filter(|l| l.plant.tree() && l.height(now) > 10.0)
            .count();
        (named("Fireweed"), named("Birch"), tall)
    };
    let cut = seen(&growth);
    let mut later = Vec::new();
    for turn in 1..=12_u8 {
        growth.step(PACE);
        if [2, 4, 12].contains(&turn) {
            later.push(seen(&growth));
        }
    }
    let [soon, young, grown] = *later.as_slice() else {
        return;
    };
    // First the herbs that need light, then the birches, then a wood again.
    assert!(cut.2 == 0 && soon.0 > cut.0, "{cut:?} {later:?}");
    assert!(young.1 > 3, "{cut:?} {later:?}");
    assert!(grown.2 > 6, "{cut:?} {later:?}");
}

#[test]
fn plants_that_feed_the_soil_help_their_neighbors() {
    // Rich soil, poor soil, and poor soil with alders.
    let yields = |rich: f32, friend: &str| {
        let anchor = Anchor {
            east: 0,
            south: 0,
            seed: 42,
        };
        let found = [["Poplar", friend].as_slice(), &[], &[]].map(|names: &[&str]| {
            let plants = names.iter().filter_map(|name| Plant::named(name));
            plants.map(|plant| (plant, 1.0)).collect::<Vec<_>>()
        });
        let mut growth = Growth::new(-40, 80, anchor, 0);
        let kind = Kind::new(found, [3.0, 0.0, 0.0], rich, (6.3, 1.0), false);
        let site = growth.list(&Arc::new(vec![kind]));
        let spot = Spot::Soil {
            site,
            trail: false,
            level: 0,
        };
        for at in growth.columns() {
            growth.put(at, spot, None);
        }
        let places = || {
            (-36..36_i16)
                .step_by(6)
                .flat_map(|y| (-36..36_i16).step_by(6).map(move |x| (x, y)))
        };
        for (x, y) in places() {
            let young = Plant::named("Poplar").map(|plant| Life { plant, born: 0 });
            growth.put((x, y), spot, young);
            let other = Plant::named(friend).map(|plant| Life { plant, born: -30 });
            growth.put((x.saturating_add(3), y), spot, other);
        }
        growth.step(PACE);
        growth.step(PACE);
        let now = f32::from(growth.now());
        places()
            .filter_map(|(x, y)| growth.get(x, y))
            .filter(|life| life.plant.name() == "Poplar")
            .map(|life| life.height(now))
            .sum::<f32>()
    };
    let (rich, poor, fed) = (
        yields(1.0, "Beech"),
        yields(0.3, "Beech"),
        yields(0.3, "Alder"),
    );
    assert!(poor < rich * 0.8 && fed > poor * 1.2, "{rich} {poor} {fed}");
}

/// The feet of the trees whose trunk fills four columns.
fn broad(growth: &Growth) -> Vec<(i16, i16)> {
    let feet = growth.columns().filter(|(x, y)| {
        BESIDE.iter().all(|(dx, dy)| {
            let found = growth.trunk(x.saturating_add(*dx), y.saturating_add(*dy));
            found.is_some_and(|(_, way)| way == (dx.saturating_neg(), dy.saturating_neg()))
        })
    });
    feet.collect()
}

#[test]
fn old_giants_fill_four_columns() {
    let mut growth = field(
        -20,
        40,
        [&["Baobab"], &[], &["Red oat grass"]],
        [0.3, 0.0, 0.6],
    );
    let tree = |born| Plant::named("Baobab").map(|plant| Life { plant, born });
    for at in growth.columns() {
        growth.put(at, growth_spot(0), None);
    }
    // An old one, a young one, one on a slope, and two that stand too close to each other.
    growth.put((-10, -10), growth_spot(0), tree(-400));
    growth.put((-10, 10), growth_spot(0), tree(-20));
    growth.put((10, -10), growth_spot(0), tree(-400));
    growth.put((11, -9), growth_spot(1), None);
    growth.put((10, 10), growth_spot(0), tree(-300));
    growth.put((11, 11), growth_spot(0), tree(-400));
    growth.step(1);
    let broad = broad(&growth);
    assert!(
        broad.contains(&(-10, -10)) && broad.contains(&(11, 11)),
        "{broad:?}"
    );
    for at in [(-10, 10), (10, -10), (10, 10)] {
        assert!(!broad.contains(&at), "{at:?}");
    }
    // Nothing else grows in the wood, and each of these columns belongs to one tree.
    for _ in 0..6 {
        growth.step(PACE);
        for (x, y) in growth.columns() {
            assert!(growth.trunk(x, y).is_none() || growth.get(x, y).is_none());
        }
    }
    let oak = Plant::named("Oak").map(Plant::species);
    assert!(oak.is_some_and(|oak| !oak.broad(500.0)));
}

const fn growth_spot(level: i16) -> Spot {
    Spot::Soil {
        site: 0,
        trail: false,
        level,
    }
}

#[test]
fn broad_trunks_block_the_way_and_leave_with_their_tree() {
    let mut world = sample();
    let level = |world: &World, x: i16, y: i16| {
        let (cell, block) = world.top(x, y, TOP)?;
        let free = matches!(block, Block::Floor(Terrain::Ground | Terrain::Plant(_)));
        free.then_some(cell.2)
    };
    // Level ground without a way that is often walked.
    let found = World::columns().find(|(x, y)| {
        let own = level(&world, *x, *y);
        let near = || (-2..=3_i16).flat_map(|v| (-2..=3_i16).map(move |u| (u, v)));
        own.is_some()
            && near().all(|(u, v)| level(&world, x.saturating_add(u), y.saturating_add(v)) == own)
    });
    let (x, y) = found.unwrap_or_default();
    let foot = Cell(x, y, level(&world, x, y).unwrap_or(0));
    let parts = BESIDE.map(|way| foot.offset(way, 0));
    for (u, v) in (-2..=3_i16).flat_map(|v| (-2..=3_i16).map(move |u| (u, v))) {
        world.sow((x.saturating_add(u), y.saturating_add(v)), None, 0);
    }
    let old = Plant::named("Baobab").map(|plant| Life { plant, born: -900 });
    world.sow((x, y), old, 0);
    assert!(!world.broad(foot) && parts.iter().all(|cell| world.open(*cell)));
    let mut growth = world.plants(LOW, HIGH.saturating_sub(LOW).saturating_add(1));
    growth.step(1);
    world.plant(&growth);
    // A tree of a far country may not last, but this one is there in its first year.
    assert!(world.broad(foot));
    for cell in parts {
        assert!(!world.open(cell) && world.foot(cell) == foot);
        assert!(
            crate::canopy::part_at(&Scape::north(&world), cell)
                .is_some_and(|(_, _, wood)| wood == Wood::Trunk)
        );
    }
    world.sow((x, y), None, 0);
    assert!(parts.iter().all(|cell| world.open(*cell)));
}

#[test]
fn every_piece_of_a_trunk_has_its_tree() {
    for (_, world) in pairs() {
        for (x, y) in World::columns() {
            let Some(column) = world.column(x, y) else {
                continue;
            };
            let cell = Cell(x, y, column.ground);
            let foot = world.foot(cell);
            assert!(
                foot == cell || world.block(foot).is_none() || world.broad(foot),
                "{cell:?}"
            );
        }
    }
}

#[test]
fn low_plants_stay_small_without_light() {
    let low = |name: &str, light: f32| {
        Plant::named(name).map_or(0.0, |plant| stunted(plant.species(), light))
    };
    assert!(low("Feather grass", 0.2) < 0.6 && low("Feather grass", 1.0) >= 1.0);
    assert!(low("Wood fern", 0.2) > low("Feather grass", 0.2));
}

/// Ground of one rock with a grown wood of one kind in its middle, after a century.
fn old_wood(name: &str, earth: (f32, f32)) -> Growth {
    let anchor = Anchor {
        east: 0,
        south: 0,
        seed: 42,
    };
    let plant = Plant::named(name);
    let found = plant.map(|plant| (plant, 1.0)).into_iter().collect();
    let mut growth = Growth::new(-20, 40, anchor, 0);
    let kind = Kind::new(
        [found, Vec::new(), Vec::new()],
        [1.5, 0.0, 0.0],
        1.0,
        earth,
        false,
    );
    growth.list(&Arc::new(vec![kind]));
    for (x, y) in growth.columns() {
        let life = plant.map(|plant| Life { plant, born: -60 });
        let wood = x.rem_euclid(4) == 0 && y.rem_euclid(4) == 0 && x < 0;
        growth.put((x, y), growth_spot(0), life.filter(|_| wood));
    }
    for _ in 0..20 {
        growth.step(PACE);
    }
    growth
}

/// The mean acidity and litter under a wood.
fn under(growth: &Growth) -> (f32, f32) {
    let inside = (-16..-4_i16).flat_map(|y| (-16..-4_i16).map(move |x| (x, y)));
    let (acidity, leaves) = inside
        .map(|(x, y)| growth.humus(x, y))
        .fold((0.0, 0.0), |sum, h| (sum.0 + h.acidity, sum.1 + h.leaves));
    (acidity / 144.0, leaves / 144.0)
}

#[test]
fn each_tree_makes_a_soil_of_its_own() {
    let loam = (6.0, 1.0);
    let of = |name: &str, earth| under(&old_wood(name, earth));
    let (spruce, beech, linden) = (
        of("Norway spruce", loam),
        of("Beech", loam),
        of("Linden", loam),
    );
    // In old woods side by side, spruces leave the soil about 0.35 pH more acid than beeches.
    let gap = beech.0 - spruce.0;
    assert!((0.15..0.7).contains(&gap), "{spruce:?} {beech:?}");
    assert!(linden.0 > beech.0 && linden.1 < beech.1 && beech.1 < spruce.1);
    // Limestone holds against the needles, and granite gives way.
    let lime = 7.5 - of("Norway spruce", (7.5, 3.0)).0;
    let granite = 7.5 - of("Norway spruce", (7.5, 0.8)).0;
    assert!(lime * 1.5 < granite, "{lime} {granite}");
    // A wood can also make a very acid soil milder.
    assert!(of("Linden", (4.2, 1.0)).0 > 4.4);
}

#[test]
fn the_soil_recovers_once_the_trees_are_gone() {
    let mut growth = old_wood("Norway spruce", (6.5, 1.0));
    let before = under(&growth);
    for at in growth.columns() {
        growth.put(at, growth_spot(0), None);
    }
    let kind = Kind::new(Default::default(), [0.0; 3], 1.0, (6.5, 1.0), false);
    let site = growth.list(&Arc::new(vec![kind]));
    for at in growth.columns() {
        let spot = Spot::Soil {
            site,
            trail: false,
            level: 0,
        };
        growth.put(at, spot, None);
    }
    for _ in 0..8 {
        growth.step(PACE);
    }
    // The needles rot within some decades, and the acidity takes longer to go.
    let after = under(&growth);
    assert!(after.1 < before.1 * 0.2, "{before:?} {after:?}");
    assert!(
        after.0 > before.0 + 0.1 && after.0 < 6.45,
        "{before:?} {after:?}"
    );
}

#[test]
fn every_plant_has_a_soil_that_suits_it() {
    for plant in Plant::all() {
        let (species, name) = (plant.species(), plant.name());
        let best = (30..=90_u8).map(|v| species.suits(f32::from(v) / 10.0));
        assert!(best.fold(0.0, f32::max) >= 1.0, "{name}");
        let (acidity, leaves) = species.litter;
        assert!(
            (3.5..=8.6).contains(&acidity) && (0.0..=1.0).contains(&leaves),
            "{name}"
        );
        // None makes a soil where it cannot live itself.
        assert!(species.suits(acidity) > 0.1, "{name}: {acidity}");
    }
    let suits = |name: &str, acidity: f32| {
        Plant::named(name).map_or(0.0, |plant| plant.species().suits(acidity))
    };
    assert!(suits("Blueberry", 4.5) > 0.9 && suits("Blueberry", 7.5) < 0.2);
    assert!(suits("Ash", 7.0) > 0.9 && suits("Ash", 4.2) < 0.2);
}

/// Every kind of tree at some heights, with its cells.
fn timbers() -> impl Iterator<Item = (Plant, f32, timber::Tree)> {
    Plant::all().filter(|p| p.tree()).flat_map(|plant| {
        [4.0_f32, 9.0, 20.0, 60.0].into_iter().map(move |height| {
            let height = height.min(plant.species().height(900.0));
            let tree = timber::tree(plant.species(), height, [7, 90, 31, 12]);
            (plant, height, tree)
        })
    })
}

#[test]
fn trees_fill_several_levels_and_hold_together() {
    let both = timbers().flat_map(|(plant, height, tree)| {
        let wide = timber::widened(&tree);
        [(plant, height, tree, 0_i16), (plant, height, wide, 1)]
    });
    for (plant, height, tree, side) in both {
        let name = plant.name();
        let trunk = tree
            .iter()
            .filter(|((z, _, _), bit)| *z == 0 && bit.wood == Wood::Trunk);
        assert_eq!(trunk.count(), if side == 0 { 1 } else { 4 }, "{name}");
        let levels = tree.keys().map(|(z, _, _)| *z).max().unwrap_or(0);
        let top = f32::from(levels.saturating_add(1)) * 2.0;
        assert!((top - height).abs() <= 1.01, "{name}: {top} {height}");
        for ((z, y, x), bit) in &tree {
            assert!(x.abs() <= SPREAD && y.abs() <= SPREAD && *z >= -DEPTH);
            assert_eq!(*z < 0, bit.wood == Wood::Root, "{name}");
            // Only the trunk stands on the ground: the player walks under the branches.
            let foot = (0..=side).contains(x) && (0..=side).contains(y);
            assert!(*z != 0 || foot, "{name}, {height} m: {x} {y}");
            match bit.wood {
                Wood::Trunk if *z > 0 => {
                    let below = tree.get(&(z.saturating_sub(1), *y, *x));
                    assert!(below.is_some_and(|b| b.wood == Wood::Trunk), "{name}");
                }
                // A branch leaves the trunk or another branch.
                Wood::Bough((u, v, w)) | Wood::Branch((u, v, w)) => {
                    let from = tree.get(&(w, v, u)).map(|bit| bit.wood);
                    assert!(from.is_some_and(|w| w != Wood::Twig), "{name}");
                    let far = x.abs_diff(u).max(y.abs_diff(v)).max(z.abs_diff(w));
                    assert_eq!(far, 1, "{name}");
                }
                _ => {}
            }
        }
    }
}

#[test]
fn each_kind_of_tree_has_its_own_shape() {
    let of = |name: &str, height: f32| {
        let plant = Plant::named(name).into_iter().next();
        plant.map_or_else(timber::Tree::new, |plant| {
            timber::tree(plant.species(), height, [1, 2, 3, 4])
        })
    };
    let wide = |tree: &timber::Tree, level: i16| {
        let found = tree
            .iter()
            .filter(|((z, _, _), bit)| *z == level && bit.leafy);
        found.count()
    };
    // A fir is wide at its foot and ends in a point.
    let fir = of("Norway spruce", 36.0);
    assert!(wide(&fir, 3) > wide(&fir, 9) && wide(&fir, 9) > wide(&fir, 17));
    // An oak carries its leaves above a bare trunk, and a palm only at its top.
    let oak = of("Oak", 24.0);
    assert!(wide(&oak, 1) == 0 && wide(&oak, 7) > 12);
    let palm = of("Coconut palm", 20.0);
    assert!(wide(&palm, 5) == 0 && wide(&palm, 9) > 6);
    // A cactus has no leaves at all.
    assert!(of("Saguaro", 10.0).values().all(|bit| !bit.leafy));
    // The same tree keeps its trunk and grows over the years.
    assert!(of("Oak", 12.0).len() < oak.len());
    assert_eq!(oak, of("Oak", 24.0));
}

/// The map stays under the mouse when it gets closer, on both kinds of planets.
#[test]
fn the_map_gets_closer_around_the_mouse() {
    let earth = Planet::earth(&Progress::default()).into_iter();
    for planet in earth.chain([Planet::new(7, &Progress::default())]) {
        let screen = (1_280.0, 800.0);
        let mut camera = Camera::of(&planet, screen);
        assert!(camera.whole(&planet));
        let mouse = (700.0, 330.0);
        let under = camera.place(&planet, mouse);
        for _ in 0..8 {
            camera.push(1.0, mouse);
            for _ in 0..40 {
                camera.tick(&planet, screen, 1.0 / 60.0);
            }
        }
        assert!(!camera.whole(&planet));
        let now = camera.point(&planet, under);
        let away = length(now.0 - mouse.0, now.1 - mouse.1);
        // A tile is over a hundred points wide by now.
        assert!(away < 20.0, "{}: {away}", planet.seed);
        camera.fly(&planet, under, 4.0);
        for _ in 0..240 {
            camera.tick(&planet, screen, 1.0 / 60.0);
        }
        let (x, y) = camera.point(&planet, under);
        assert!((x - 640.0).abs() < 1.0 && (y - 400.0).abs() < 1.0);
        assert!((camera.span().0 - 4.0).abs() < 0.05);
    }
}

/// The player starts where the pin is, as precisely as they have placed it.
#[test]
fn the_start_is_close_to_the_pin() {
    for planet in planets().take(3) {
        let middle = suggested(planet);
        for (away, around) in [(0.0, 120_000.0), (1.2, 20_000.0), (0.7, 100.0)] {
            let place = (middle.0 + away, middle.1 - away);
            if !planet.habitable((column(place.0).unwrap_or(0), column(place.1).unwrap_or(0))) {
                continue;
            }
            let tile = region_of(planet, place);
            let cell = district_of(planet, tile, place);
            assert!(cell.0.abs() <= INNER && cell.1.abs() <= INNER);
            let atlas = settle(planet, place, around, None, Arc::default());
            let (u, v) = atlas.whereabouts(atlas.anchor((0, 0)).at(0, 0));
            let meters = length(u - place.0, v - place.1) * TILE;
            // Water under the pin sends the player elsewhere in the same district.
            let most = around.mul_add(1.5, 12_000.0);
            assert!(meters < most, "{}: {meters}", planet.seed);
        }
    }
}

/// The maps of the biomes and of the heights cover the ground and say how to read them.
#[test]
fn the_maps_around_the_player_have_a_key() {
    let planet = Arc::new(Planet::new(263, &Progress::default()));
    let world = plot(&planet, planet.suggest());
    for plan in [Plan::Biomes, Plan::Heights] {
        let (bytes, key) = plan.paint(&world);
        assert_eq!(bytes.len(), World::columns().count().saturating_mul(4));
        match key {
            Key::Biomes(kinds) => {
                let all: u32 = kinds.iter().map(|(_, _, share)| share).sum();
                assert!((95..=110).contains(&all), "{all}");
            }
            Key::Heights(low, high, step) => assert!(low < high && step < 500.0),
            Key::None => assert!(plan == Plan::Ground),
        }
    }
}

/// Hours go by exactly, however long the game lasts.
#[test]
fn a_long_game_counts_its_years() {
    let mut sky = Sky::over(Site::default(), 0);
    let first = sky.hour();
    for (hours, years) in [
        (2_303_u32, 0.999),
        (2_304, 1.0),
        (65_535, 28.444),
        (65_537, 28.4449),
    ] {
        while sky.hour() < first.saturating_add(hours) {
            sky.tick(50.0);
        }
        assert!(
            (sky.years() - years).abs() < 0.001,
            "{hours}: {}",
            sky.years()
        );
    }
    // Each year is written down once.
    assert!(sky.ledger(27).is_some() && sky.ledger(28).is_none());
}

/// A flood leaves wet ground, and the days under water start again from nothing after it.
#[test]
fn banks_stay_wet_after_a_flood_and_dry_in_the_end() {
    let turn = |stage| Turn {
        stage,
        ..Turn::default()
    };
    let under = |hours: u8| {
        let mut tides = [Tide::default(); 2];
        let [near, _] = &mut tides;
        for _ in 0..hours {
            near.pass(1.5, 18.0, 1.0 / 24.0);
        }
        assert!(near.wet(1.0) >= 1.0 && near.wet(2.0) <= 0.0);
        near.pass(0.0, 18.0, 3.0);
        let soon = near.wet(1.0);
        near.pass(0.0, 18.0, 30.0);
        assert!(soon > 0.3 && soon < 1.0 && near.wet(1.0) <= 0.0);
        let year = Ledger::of(&mut tides, 1.0);
        let next = Ledger::of(&mut tides, 1.0);
        assert!(year.under(turn(2.0)) <= 0.0 && next.under(turn(1.0)) <= 0.0);
        year.under(turn(1.0))
    };
    let (short, long) = (under(6), under(72));
    assert!((short - 0.25).abs() < 0.01 && (long - 3.0).abs() < 0.01);
    // Plants at rest do not mind.
    let mut tides = [Tide::default(); 2];
    let [near, _] = &mut tides;
    near.pass(1.5, 2.0, 60.0);
    assert!(Ledger::of(&mut tides, 1.0).under(turn(1.0)) <= 0.0);
}

/// Trees of some age on ground that a river floods, and how many of them live through two steps, the
/// first of which has a flood of some days.
fn drowned(name: &str, days: f32) -> f64 {
    let mut growth = field(0, 64, [&[name], &[], &[]], [1.2, 0.0, 0.0]);
    let (Some(plant), spots) = (Plant::named(name), growth.columns()) else {
        return 0.0;
    };
    let spot = Spot::Soil {
        site: 0,
        trail: false,
        level: 0,
    };
    let all: Vec<_> = spots.filter(|(x, y)| x % 8 == 4 && y % 8 == 4).collect();
    for at in &all {
        growth.put(*at, spot, Some(Life { plant, born: -20 }));
        growth.bank(
            *at,
            Some(Turn {
                stage: 1.0,
                flow: 1.0,
                ..Turn::default()
            }),
        );
    }
    growth.live(&Ledger::flood(days, 1.0));
    growth.step(PACE);
    growth.live(&Ledger::default());
    growth.step(PACE);
    let alive = |(x, y): &&(i16, i16)| growth.get(*x, *y).is_some_and(|life| life.born <= 0);
    share(all.iter().filter(alive).count(), all.len())
}

#[test]
fn long_floods_kill_the_trees_that_do_not_stand_them() {
    // A short one costs nothing, and a long one only those that do not stand it.
    for (name, strong) in [
        ("Beech", false),
        ("Walnut", false),
        ("Bald cypress", true),
        ("Willow", true),
    ] {
        let [dry, short, long] = [0.0, 3.0, 40.0].map(|days| drowned(name, days));
        assert!(dry > 0.5 && short >= dry, "{name}: {dry} {short}");
        assert!((long < dry * 0.6) != strong, "{name}: {dry} {long}");
        assert!(!strong || long >= dry, "{name}: {dry} {long}");
    }
    for plant in Plant::all() {
        assert!((5.0..=365.0).contains(&plant.species().soak));
    }
}

/// Less rain leaves less water in the ground, and trees that grow up then stay smaller.
#[test]
fn droughts_hold_the_trees_back() {
    let high = |water: f32| {
        let mut growth = field(0, 64, [&["Oak"], &[], &[]], [0.3, 0.0, 0.0]);
        growth.live(&Ledger::flood(0.0, water));
        for _ in 0..12 {
            growth.step(PACE);
        }
        let heights = alive(&growth).map(|(_, life)| life.height(60.0));
        let (sum, count) = heights.fold((0.0, 0.0), |sum, high| (sum.0 + high, sum.1 + 1.0));
        sum / f32::max(count, 1.0)
    };
    let (dry, usual) = (high(0.4), high(1.0));
    assert!(dry < usual * 0.9, "{dry} {usual}");
}

/// A strip of ground along a river, 21 columns long, and a drier way two rows to the south.
fn valley(strip: impl Fn(i16) -> (Terrain, f32), detour: bool) -> World {
    let mut world = World::empty(0);
    for x in 0..=20_i16 {
        for y in -1..=3_i16 {
            let (kind, turn) = match y {
                0 => {
                    let (kind, stage) = strip(x);
                    (
                        kind,
                        Some(Turn {
                            stage,
                            ..Turn::default()
                        }),
                    )
                }
                2 if detour => (Terrain::Ground, None),
                1 if detour && (x == 0 || x == 20) => (Terrain::Ground, None),
                _ => (Terrain::Boulder, None),
            };
            world.set(Cell(x, y, 0), Block::Floor(kind));
            if let Some(column) = world.column(x, y) {
                world.set_column(x, y, Column { turn, ..column });
            }
        }
    }
    world.sky = stormy(26.0, 4.0, (250.0, 8.0), [0.0; 2], None);
    world
}

#[test]
fn mud_makes_a_longer_way_the_better_one() {
    let mut world = valley(|_| (Terrain::Ground, 0.8), true);
    let (from, to, bank) = (Cell(0, 0, 0), Cell(20, 0, 0), Cell(10, 0, 0));
    let dry = Cell(10, 2, 0);
    let (mut soft, mut firm) = (0_u32, 0_u32);
    for _ in 0..2_304 {
        world.sky.tick(50.0);
        if !world.open(bank) || world.flooded(bank) {
            continue;
        }
        let route = world.path(from, to).unwrap_or_default();
        let (wet, high) = (world.mud(bank), world.mud(dry));
        if wet > high + 0.5 {
            soft = soft.saturating_add(1);
            assert!(route.contains(&dry), "{wet} {high}");
        } else if wet <= high {
            firm = firm.saturating_add(1);
            assert!(route.contains(&bank), "{wet} {high}");
        }
    }
    assert!(soft > 24 && firm > 240, "{soft} {firm}");
}

/// The player needs as long for a route as the search has counted, whatever lies on the ground.
#[test]
fn mud_and_snow_slow_the_player_down() {
    let mut world = valley(|_| (Terrain::Ground, 0.8), false);
    let ticks = |world: &World| {
        let mut player = Player::at(Cell(0, 0, 0));
        assert!(player.go_to(world, Cell(20, 0, 0)));
        (0..2_000)
            .take_while(|_| {
                player.tick(world, 0.01, None, None);
                player.cell.0 < 20
            })
            .count()
    };
    let steps = |world: &World| -> f32 { (1..=20).map(|x| world.toll(Cell(x, 0, 0))).sum() };
    let mut seen = Vec::new();
    for _ in 0..12 {
        seen.push((ticks(&world), steps(&world)));
        for _ in 0..192 {
            world.sky.tick(50.0);
            if world.open(Cell(9, 0, 0)) && world.toll(Cell(9, 0, 0)) > 1.5 {
                break;
            }
        }
    }
    world.sky = sky(-10.0, 5.0, (70.0, 50.0), false);
    assert!(world.toll(Cell(9, 0, 0)) > 1.5);
    seen.push((ticks(&world), steps(&world)));
    for (ticks, steps) in &seen {
        let count = u16::try_from(*ticks).map_or(0.0, f32::from);
        assert!((count * 0.065 - steps).abs() < 1.0, "{seen:?}");
    }
    assert!(seen.iter().any(|s| s.1 < 20.5) && seen.iter().any(|s| s.1 > 30.0));
}

/// A river that goes east between two meadows, 9 columns wide, and falls two levels at column 60.
fn river(flow: f32) -> World {
    let mut world = World::empty(0);
    for x in -60..=90_i16 {
        for y in -8..=8_i16 {
            let level = if x < 60 { 0 } else { -2 };
            let far = f32::from(y.abs());
            let (kind, stream) = if y.abs() <= 4 {
                let middle = 1.0 - far / 5.0;
                let way = (1.0, 0.0);
                (Terrain::Water, Some(Stream { flow, middle, way }))
            } else {
                (Terrain::Ground, None)
            };
            world.set(Cell(x, y, level), Block::Floor(kind));
            if let Some(column) = world.column(x, y) {
                let column = Column {
                    ground: level,
                    stream,
                    ..column
                };
                world.set_column(x, y, column);
            }
        }
    }
    world
}

/// Lets some seconds go by, as long as something holds.
fn live(
    world: &World,
    player: &mut Player,
    seconds: u16,
    held: Option<(i16, i16)>,
    until: impl Fn(&Player) -> bool,
) -> f32 {
    let mut time = 0.0;
    for _ in 0..seconds.saturating_mul(50) {
        if until(player) {
            break;
        }
        player.tick(world, 0.02, held, None);
        time += 0.02;
        assert!(world.open(player.cell));
    }
    time
}

#[test]
fn rivers_are_as_deep_and_as_fast_as_real_ones() {
    let middle = Cell(0, 0, 0);
    let speed = |world: &World| length(world.current(middle).0, world.current(middle).1);
    // Cubic meters in a second, then the depth and the speed of the middle.
    for (flow, deep, fast) in [
        (1.0, 0.2..0.6, 0.4..0.9),
        (30.0, 1.2..2.5, 0.7..1.3),
        (1_000.0, 4.0..9.0, 1.0..1.8),
    ] {
        let world = river(flow);
        let (depth, speed) = (world.depth(middle), speed(&world));
        assert!(deep.contains(&depth), "{flow}: {depth}");
        assert!(fast.contains(&speed), "{flow}: {speed}");
        // The banks are shallower and slower.
        let bank = Cell(0, 4, 0);
        assert!(world.depth(bank) < depth && world.current(bank).0 < speed);
    }
    // A brook is waded, and a river is swum.
    assert!(!river(1.0).afloat(middle) && river(100.0).afloat(middle));
}

#[test]
fn the_current_carries_the_swimmer_and_nobody_else() {
    let world = river(100.0);
    let mut player = Player::at(HOME);
    live(&world, &mut player, 4, None, |_| false);
    assert!(player.cell.0 > 8 && player.cell.1 == 0, "{:?}", player.cell);
    // In a brook, the feet hold.
    let brook = river(1.0);
    let mut still = Player::at(HOME);
    live(&brook, &mut still, 4, None, |_| false);
    assert_eq!(still.cell, HOME);
    // Who swims straight across lands further down.
    let mut player = Player::at(Cell(0, 5, 0));
    live(&world, &mut player, 20, Some((0, -1)), |p| p.cell.1 <= -5);
    assert!(
        player.cell.1 == -5 && player.cell.0 > 4,
        "{:?}",
        player.cell
    );
    // Against the current of the middle, they still lose ground.
    let mut player = Player::at(HOME);
    live(&world, &mut player, 4, Some((-1, 0)), |_| false);
    assert!(player.cell.0 > 1, "{:?}", player.cell);
}

/// A key is both pressed and held in the first image of a tap.
#[test]
fn a_tap_swims_one_tile() {
    let world = river(100.0);
    let mut player = Player::at(HOME);
    player.tick(&world, 0.02, Some((0, -1)), Some((0, -1)));
    live(&world, &mut player, 2, None, |_| false);
    let (_, south, _) = player.position(&world);
    assert!((south + 1.0).abs() < 0.15, "{south}");
}

#[test]
fn a_flood_makes_the_current_stronger() {
    let mut world = river(8.0);
    for y in -4..=4 {
        if let Some(column) = world.column(0, y) {
            let turn = Some(Turn {
                stage: -3.0,
                flow: 8.0,
                ..Turn::default()
            });
            world.set_column(0, y, Column { turn, ..column });
        }
    }
    world.sky = stormy(26.0, 4.0, (250.0, 8.0), [0.0; 2], None);
    let mut seen = Vec::new();
    for _ in 0..2_304 {
        world.sky.tick(50.0);
        let east = world.current(HOME).0;
        seen.push((world.sky.stage(8.0), east, world.afloat(HOME)));
    }
    seen.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!(
        seen.iter()
            .zip(seen.iter().skip(1))
            .all(|(a, b)| a.1 <= b.1)
    );
    let (low, high) = (seen.first(), seen.last());
    assert!(
        low.is_some_and(|s| !s.2) && high.is_some_and(|s| s.2),
        "{low:?} {high:?}"
    );
}

#[test]
fn a_waterfall_carries_the_swimmer_down() {
    let world = river(100.0);
    let mut player = Player::at(Cell(50, 0, 0));
    live(&world, &mut player, 10, None, |p| p.cell.0 > 66);
    assert!(
        player.cell.0 > 66 && player.cell.2 == -2,
        "{:?}",
        player.cell
    );
    let height = player.position(&world).2;
    assert!((height + 2.0).abs() < 0.1, "{height}");
    // No route leads over it, in either direction.
    assert!(world.path(Cell(50, 0, 0), Cell(70, 0, -2)).is_none());
}

#[test]
fn a_route_crosses_a_river_with_its_current() {
    // From a stream to a river faster than any swimmer.
    for flow in [1.0, 30.0, 100.0, 1_000.0, 10_000.0] {
        let world = river(flow);
        let goal = Cell(0, -7, 0);
        let mut player = Player::at(Cell(0, 7, 0));
        assert!(player.go_to(&world, goal), "{flow}");
        let time = live(&world, &mut player, 60, None, |p| p.cell == goal);
        assert_eq!(player.cell, goal, "{flow}: {:?}", player.halt);
        assert!(time > 2.0 && time < 40.0, "{flow}: {time}");
    }
    // Nobody stays in the middle of a torrent, and the player is told so.
    let world = river(10_000.0);
    let mut player = Player::at(Cell(0, 7, 0));
    let sent = player.go_to(&world, Cell(-30, 0, 0));
    live(&world, &mut player, 120, None, |p| p.path.is_empty());
    assert!(!sent || player.path.is_empty());
}

/// Whoever falls into the water gets out of it again, on foot or down the current.
#[test]
fn all_waters_have_a_way_out() {
    for world in worlds() {
        let near = |cell: &Cell| cell.0.abs() < 150 && cell.1.abs() < 150;
        let waters: Vec<_> = tops(world)
            .filter(|(cell, block)| near(cell) && *block == Block::Floor(Terrain::Water))
            .map(|(cell, _)| cell)
            .collect();
        let mut known: HashMap<Cell, bool> = HashMap::new();
        for from in &waters {
            if known.contains_key(from) {
                continue;
            }
            let mut seen = HashSet::from([*from]);
            let mut frontier = vec![*from];
            let mut out = false;
            while let Some(cell) = frontier.pop() {
                let steps = world.neighbors(cell).map(|(next, _)| next);
                let falls = SIDES.iter().filter_map(|way| world.falls(cell, *way));
                for next in steps.chain(falls) {
                    let wet = world.block(next) == Some(Block::Floor(Terrain::Water));
                    // The edge leads to the next plot.
                    out |= !wet || !near(&next) || known.get(&next) == Some(&true);
                    if wet && near(&next) && seen.insert(next) {
                        frontier.push(next);
                    }
                }
            }
            known.extend(seen.into_iter().map(|cell| (cell, out)));
        }
        let shut: Vec<_> = known.iter().filter(|(_, out)| !**out).collect();
        assert!(
            shut.is_empty(),
            "{}: {} of {}, {:?}",
            world.anchor.seed,
            shut.len(),
            waters.len(),
            shut.first()
        );
    }
}

/// The speed of the time changes nothing in what it leaves behind.
#[test]
fn time_leaves_the_same_traces_at_any_speed() {
    let run = |step: f32, count: u32| {
        let mut sky = stormy(12.0, 9.0, (90.0, 60.0), [0.4, 0.8], None);
        for _ in 0..count {
            sky.tick(step);
        }
        (
            sky.hour(),
            sky.ledger(0).cloned(),
            sky.band(0).mud().to_bits(),
        )
    };
    let slow = run(25.0, 4_800);
    assert!(slow.1.is_some());
    assert_eq!(slow, run(1_200.0, 100));
}

/// No hole stays open beside a ramp, whatever ramp comes next to it.
#[test]
fn the_side_of_a_ramp_is_closed() {
    // Heights of the west and east ends of the edge that two blocks share, above their level.
    let ends = |ramp| match ramp {
        (0, -1) => (1, 1),
        (1, _) => (0, 1),
        (-1, _) => (1, 0),
        _ => (0, 0),
    };
    for side in [-1, 1] {
        let own = ends((side, 0));
        for next in [(0, -1), (0, 1), (1, 0), (-1, 0)] {
            let (west, east) = ends(next);
            let hole = own.0 > west || own.1 > east;
            assert_eq!(flank_shows(side, Some(Block::Ramp(next)), false), hole);
            assert!(flank_shows(side, Some(Block::Ramp(next)), true));
        }
        assert!(flank_shows(side, None, false));
        let ground = Some(Block::Solid(Rock::Earth));
        assert!(!flank_shows(side, ground, false));
        // High ground is transparent where it hides the player.
        assert!(flank_shows(side, ground, true));
    }
}

/// The bars of the start end full: each step of the work is told as often as it was counted.
#[test]
fn a_loading_bar_ends_full() {
    let told = Progress::planet();
    assert!(told.share() <= 0.0);
    let planet = Arc::new(Planet::new(7, &told));
    assert!((0.5..1.0).contains(&told.share()), "{}", told.share());
    told.tell(Part::Map);
    assert!(told.whole());

    let told = Arc::new(Progress::ground());
    let atlas = Atlas::found(
        Arc::clone(&planet),
        planet.suggest(),
        None,
        None,
        Arc::clone(&told),
    );
    let first = told.share();
    assert!((0.1..0.9).contains(&first), "{first}");
    World::new(&atlas);
    assert!(told.whole() && told.share() >= 1.0);
}

/// A wood of tall firs after a year with some gust over wet or dry ground.
fn stormed(gale: (f32, f32), soaked: f32) -> Growth {
    let mut growth = field(-200, 400, [&["Silver fir"], &[], &[]], [1.0, 0.0, 0.0]);
    let fir = Plant::named("Silver fir").map(|plant| Life { plant, born: -90 });
    for (x, y) in growth.columns() {
        let stands = x.rem_euclid(5) == 2 && y.rem_euclid(5) == 2;
        growth.put((x, y), growth_spot(0), fir.filter(|_| stands));
    }
    let air = Air {
        gale,
        soaked,
        ..Air::default()
    };
    growth.live(&Ledger::default().with(air));
    growth.step(PACE);
    growth
}

/// The feet of the fallen trunks, and the ways where they lie.
fn trunks(growth: &Growth) -> Vec<(Direction, Direction)> {
    let logs = growth
        .columns()
        .filter_map(|(x, y)| Some(((x, y), growth.log(x, y)?)));
    logs.filter(|(_, log)| log.foot == (0, 0))
        .map(|(place, log)| (place, log.tip))
        .collect()
}

#[test]
fn gusts_bring_down_trees_that_lie_where_they_fell() {
    let (calm, strong) = (stormed((0.0, 0.0), 1.0), stormed((7.0, 0.0), 1.0));
    let (few, many) = (trunks(&calm), trunks(&strong));
    assert!(many.len() > few.len() + 40, "{} {}", few.len(), many.len());
    // Wet ground holds the roots less well.
    let dry = trunks(&stormed((7.0, 0.0), 0.0));
    assert!(dry.len() < many.len(), "{} {}", dry.len(), many.len());
    // Most of them point where the wind blew.
    let east = |all: &[(Direction, Direction)]| all.iter().filter(|(_, tip)| tip.0 > 0).count();
    assert!(
        share(east(&many), many.len()) > 0.75,
        "{} of {}",
        east(&many),
        many.len()
    );
    let back = trunks(&stormed((-7.0, 0.0), 1.0));
    assert!(share(east(&back), back.len()) < 0.25);
    // A tree that lies there no longer stands, and each piece belongs to a tree that fell.
    let fir = Plant::named("Silver fir");
    for (x, y) in strong.columns() {
        let Some(log) = strong.log(x, y) else {
            continue;
        };
        assert!(strong.get(x, y).is_none(), "{x}, {y}");
        let foot = (x + log.foot.0, y + log.foot.1);
        assert!(foot.0.rem_euclid(5) == 2 && foot.1.rem_euclid(5) == 2);
        assert!(strong.get(foot.0, foot.1).is_none_or(|life| life.born > 0));
        assert!(Some(log.plant) == fir && log.foot.0.abs().max(log.foot.1.abs()) <= 8);
    }
}

#[test]
fn fallen_trunks_rot_faster_where_it_is_warm_and_damp() {
    let after = |rot: f32| {
        let mut growth = stormed((7.0, 0.0), 1.0);
        let first: Vec<_> = trunks(&growth).into_iter().map(|t| t.0).collect();
        let air = Air {
            gale: (0.0, 0.0),
            rot,
            ..Air::default()
        };
        growth.live(&Ledger::default().with(air));
        for _ in 0..5 {
            growth.step(PACE);
        }
        let left = first.iter().filter_map(|(x, y)| growth.log(*x, *y));
        left.map(|log| log.left).sum::<f32>()
    };
    let (cold, mild, warm) = (after(0.3), after(1.0), after(2.5));
    assert!(
        cold > mild * 1.2 && mild > warm * 1.5,
        "{cold} {mild} {warm}"
    );
}

/// The columns that burn around the middle of a field of dry grass.
fn burnt(wind: (f32, f32), water: impl Fn(i16, i16) -> bool) -> Vec<(i16, i16)> {
    let fire = Fire {
        start: (0, 0),
        reach: 7.0,
        wind,
    };
    fire.burn(|x, y| (!water(x, y)).then_some(0.9))
}

#[test]
fn fires_run_with_the_wind_and_stop_at_the_water() {
    let none = |_, _| false;
    let lean = |all: &[(i16, i16)]| {
        let sum = all.iter().map(|(x, _)| i32::from(*x)).sum::<i32>();
        sum.signum()
    };
    let (calm, east, west) = (
        burnt((0.0, 0.0), none),
        burnt((2.0, 0.0), none),
        burnt((-2.0, 0.0), none),
    );
    assert_eq!((lean(&calm), lean(&east), lean(&west)), (0, 1, -1));
    // The other wind burns the same ground the other way around.
    let mut back: Vec<_> = west.iter().map(|(x, y)| (-x, *y)).collect();
    back.sort_unstable();
    assert_eq!(back, east);
    // A band of water stops it, also one that only touches itself by its corners.
    for band in [
        burnt((2.0, 0.0), |x, _| x == 4),
        burnt((2.0, 0.0), |x, y| x + y == 4),
    ] {
        assert!(band.len() > 20 && band.iter().all(|(x, y)| x + y.min(&0) < 4));
    }
    let river = burnt((2.0, 0.0), |x, y| x + y == 4);
    assert!(river.iter().all(|(x, y)| x + y < 4));
    // Nothing burns forever.
    let storm = burnt((90.0, 0.0), none);
    assert!(storm.iter().all(|(x, y)| x.abs() <= 16 && y.abs() <= 16));
    assert!(burnt((0.0, 0.0), |x, y| (x, y) == (0, 0)).is_empty());
}

/// How far to the east young birches stand from a row of old ones, on the mean and at most.
fn blown(breeze: (f32, f32)) -> (f32, i16) {
    let mut growth = field(-60, 120, [&["Birch"], &[], &[]], [1.5, 0.0, 0.0]);
    let birch = Plant::named("Birch").map(|plant| Life { plant, born: -40 });
    for y in -60..60_i16 {
        growth.put((0, y), growth_spot(0), birch.filter(|_| y % 2 == 0));
    }
    let air = Air {
        breeze,
        gale: (0.0, 0.0),
        ..Air::default()
    };
    growth.live(&Ledger::default().with(air));
    growth.step(PACE);
    let young: Vec<_> = alive(&growth)
        .filter(|((x, _), life)| life.born > 0 && x.abs() <= 7)
        .map(|((x, _), _)| x)
        .collect();
    let sum: f32 = young.iter().map(|x| f32::from(*x)).sum();
    let count = column(f32::from(u8::try_from(young.len()).unwrap_or(u8::MAX))).unwrap_or(1);
    (
        sum / f32::from(count.max(1)),
        young.iter().map(|x| x.abs()).max().unwrap_or(0),
    )
}

#[test]
fn light_seeds_fly_with_the_wind() {
    let (calm, east, west) = (blown((0.0, 0.0)), blown((1.5, 0.0)), blown((-1.5, 0.0)));
    assert!(east.0 > calm.0 + 0.4, "{calm:?} {east:?} {west:?}");
    assert!(west.0 < calm.0 - 0.4, "{calm:?} {east:?} {west:?}");
    // Not further than without it.
    assert!(east.1 <= 7 && west.1 <= 7);
}

/// Two rivers that run east on both sides of a ridge, after some floods. An alder stands at the
/// start of the first one, if asked for.
fn rivers(parent: bool) -> Growth {
    let mut growth = field(-40, 80, [&["Alder"], &[], &[]], [1.2, 0.0, 0.0]);
    for x in -40..40_i16 {
        for y in [-10, -9, 9, 10_i16] {
            growth.put((x, y), Spot::Barred, None);
            growth.flow((x, y), (1.0, 0.0));
        }
        for y in [-12, -11, -8, -7, 7, 8, 11, 12_i16] {
            let turn = Turn {
                stage: 1.0,
                flow: 1.0,
                ..Turn::default()
            };
            growth.bank((x, y), Some(turn));
        }
    }
    let alder = Plant::named("Alder").map(|plant| Life { plant, born: -30 });
    for x in [-30, -28, -26_i16] {
        growth.put((x, -12), growth_spot(0), alder.filter(|_| parent));
    }
    growth.live(&Ledger::flood(3.0, 1.0));
    growth.step(PACE);
    growth
}

#[test]
fn floods_carry_seeds_down_their_own_river() {
    let (with, without) = (rivers(true), rivers(false));
    let changed: Vec<_> = with
        .columns()
        .filter(|(x, y)| with.get(*x, *y) != without.get(*x, *y))
        .filter(|(x, y)| !(-34..=-19).contains(x) || *y > 0)
        .collect();
    assert!(!changed.is_empty());
    // Only down the river, on its banks, and never over the ridge.
    for (x, y) in changed {
        assert!(
            (-19..10).contains(&x) && (-13..=-6).contains(&y),
            "{x}, {y}"
        );
    }
}

#[test]
fn a_ridge_between_two_close_rivers_holds_the_seeds_back() {
    // Alders stand on the bank of the other river, further up.
    let grown = |parents: bool| {
        let mut growth = field(-40, 80, [&["Alder"], &[], &[]], [1.2, 0.0, 0.0]);
        let alder = Plant::named("Alder").map(|plant| Life { plant, born: -30 });
        for x in -40..40_i16 {
            for y in [0, 6] {
                growth.put((x, y), Spot::Barred, None);
                growth.flow((x, y), (1.0, 0.0));
            }
            let turn = Turn {
                stage: 1.0,
                flow: 1.0,
                ..Turn::default()
            };
            growth.bank((x, 5), Some(turn));
            if x < 0 {
                growth.put((x, 2), growth_spot(0), alder.filter(|_| parents));
            }
        }
        growth.live(&Ledger::flood(3.0, 1.0));
        growth.step(PACE);
        growth
    };
    let (with, without) = (grown(true), grown(false));
    // Out of reach of seeds that fall.
    for x in 8..40 {
        assert_eq!(with.get(x, 5), without.get(x, 5), "{x}");
    }
}

#[test]
fn flooded_trunks_last_longer() {
    let left = |flood: f32| {
        let mut growth = stormed((7.0, 0.0), 1.0);
        let turn = Turn {
            stage: 1.0,
            flow: 1.0,
            ..Turn::default()
        };
        for at in growth.columns() {
            growth.bank(at, Some(turn));
        }
        let first: Vec<_> = trunks(&growth).into_iter().map(|t| t.0).collect();
        let calm = Air {
            gale: (0.0, 0.0),
            ..Air::default()
        };
        growth.live(&Ledger::flood(flood, 1.0).with(calm));
        growth.step(PACE);
        let log = first.first().and_then(|(x, y)| growth.log(*x, *y));
        log.map_or(0.0, |log| log.left)
    };
    assert!(left(60.0) > left(0.0) + 0.02);
}

#[test]
fn old_leaves_feed_the_soil_where_they_rot() {
    // The same leaves in a dry, a damp and a flooded place.
    let after = |rot: f32, flood: f32| {
        let mut growth = old_wood("Beech", (6.0, 1.0));
        let before = under(&growth).1;
        for at in growth.columns() {
            growth.put(at, growth_spot(0), None);
            let turn = Turn {
                stage: 1.0,
                flow: 1.0,
                ..Turn::default()
            };
            growth.bank(at, Some(turn));
        }
        let kind = Kind::new(Default::default(), [0.0; 3], 1.0, (6.0, 1.0), false);
        let site = growth.list(&Arc::new(vec![kind]));
        for at in growth.columns() {
            let spot = Spot::Soil {
                site,
                trail: false,
                level: 0,
            };
            growth.put(at, spot, None);
        }
        let air = Air {
            rot,
            ..Air::default()
        };
        growth.live(&Ledger::flood(flood, 1.0).with(air));
        growth.step(PACE);
        let food = growth.humus(-10, -10).food;
        let left = under(&growth).1 / before;
        // Once all is gone, the soil gets nothing more.
        for _ in 0..40 {
            growth.step(PACE);
            assert!((0.0..=0.3).contains(&growth.humus(-10, -10).food));
        }
        assert!(growth.humus(-10, -10).food < 0.03);
        (left, food)
    };
    let (dry, damp, flooded) = (after(0.2, 0.0), after(1.5, 0.0), after(1.5, 60.0));
    assert!(
        damp.0 < flooded.0 && flooded.0 < dry.0,
        "{dry:?} {damp:?} {flooded:?}"
    );
    assert!(
        damp.1 > flooded.1 && flooded.1 > dry.1,
        "{dry:?} {damp:?} {flooded:?}"
    );
}

/// The sky notes the storms, the wind and the warmth of each year for the plants.
#[test]
fn each_year_remembers_its_wind_and_its_warmth() {
    let site = |warmth: f32, gales: [f32; 2]| Site {
        year: Year {
            warmth,
            season: 8.0,
            summer: 70.0,
            winter: 70.0,
        },
        winds: [(1.0, 0.0); 2],
        gales,
        ..Site::default()
    };
    let usual = |warmth, gales| Sky::usual(site(warmth, gales), 0).air;
    let (calm, stormy) = (usual(10.0, [0.0; 2]), usual(10.0, [1.0; 2]));
    assert!(stormy.danger() > calm.danger() * 1.5, "{calm:?} {stormy:?}");
    assert!(calm.breeze.0 > 0.5 && calm.breeze.1.abs() < 0.3, "{calm:?}");
    let (cold, warm) = (usual(0.0, [0.0; 2]), usual(20.0, [0.0; 2]));
    assert!(
        cold.rot < calm.rot && calm.rot < warm.rot,
        "{cold:?} {warm:?}"
    );
}

#[test]
fn a_trunk_on_the_way_slows_the_steps() {
    let mut world = valley(|_| (Terrain::Ground, 0.0), false);
    let cell = Cell(5, 0, 0);
    let before = world.toll(cell);
    let Some((mut column, plant)) = world.column(5, 0).zip(Plant::named("Oak")) else {
        return;
    };
    column.log = Some(Log {
        plant,
        foot: (0, 0),
        tip: (3, 1),
        wide: 0.6,
        left: 1.0,
    });
    world.set_column(5, 0, column);
    assert!(world.open(cell) && world.toll(cell) > before * 1.3);
    // The camera turns it with the ground.
    let east = Scape::new(&world, Facing::East);
    let seen = east.log(Facing::East.cell(cell)).map(|log| log.tip);
    assert_eq!(seen, Some(Facing::East.way((3, 1))));
}

/// Sines of the latitudes of the equator, of 49 and of 70 degrees, north and south.
const PLACES: [f32; 5] = [0.0, 0.755, 0.94, -0.755, -0.94];
const JUNE: f32 = 0.47;
const DECEMBER: f32 = 0.97;

#[test]
fn the_sun_of_a_day_follows_the_latitude_and_the_season() {
    let hours = |date| PLACES.map(|north| sun::hours(north, date));
    let [equator, middle, far, south, deep] = hours(JUNE);
    assert!((equator - 12.0).abs() < 0.1, "{equator}");
    assert!((middle - 16.1).abs() < 0.4, "{middle}");
    assert!(far >= 24.0 && deep <= 0.0, "{far} {deep}");
    assert!((middle + south - 24.0).abs() < 0.1);
    let dose = |date| PLACES.map(|north| sun::dose(north, date, 0));
    let (june, december) = (dose(JUNE), dose(DECEMBER));
    assert!(june[1] > december[1] * 3.0 && december[2] <= 0.0);
    // The other half of the planet has the same seasons half a year later.
    for (north, other) in [(1, 3), (2, 4)] {
        let pair = june.get(north).zip(december.get(other));
        assert!(pair.is_some_and(|(a, b)| (a - b).abs() < 1e-3));
    }
    // The sum over the hours gives the same as the day.
    for (north, whole) in PLACES.into_iter().zip(june) {
        let each = (0..240_u8).map(|n| sun::height(north, JUNE, f32::from(n) / 240.0).max(0.0));
        let sum = each.sum::<f32>() / 240.0;
        assert!((sum - whole).abs() < 2e-3, "{north}: {sum} {whole}");
    }
}

#[test]
fn slopes_share_the_sun_and_the_speed_of_time_changes_nothing() {
    for north in PLACES.into_iter().filter(|north| north.abs() > 0.5) {
        let march = [-1, 0, 1].map(|facing| sun::dose(north, 0.22, facing));
        assert!(march[0] < march[1] && march[1] < march[2], "{march:?}");
    }
    let year = |presses: u8, seconds: f32| {
        let mut sky = sky(9.0, 9.0, (70.0, 60.0), false);
        for _ in 0..presses {
            sky.hurry();
        }
        while sky.ledger(0).is_none() {
            sky.tick(seconds);
        }
        sky.ledger(0).cloned()
    };
    let (slow, fast) = (year(0, 50.0), year(3, 0.5));
    assert!(slow.is_some() && slow == fast);
    let light = slow.map(|year| [-1, 0, 1].map(|facing| year.light(facing)));
    assert!(
        light.is_some_and(|[shaded, flat, sunny]| shaded < flat && flat <= sunny),
        "{light:?}"
    );
}

/// Plants that need light on two slopes, in the open and under old trees: how many there are.
fn slope(facing: i8, trees: bool) -> usize {
    let mut growth = field(-32, 64, [&[], &[], &["Fescue"]], [1.0, 0.0, 0.7]);
    let beech = Plant::named("Beech").map(|plant| Life { plant, born: -90 });
    for (x, y) in growth.columns() {
        growth.lean((x, y), facing);
        if trees && x.rem_euclid(7) == 0 && y.rem_euclid(7) == 3 {
            growth.put((x, y), growth_spot(0), beech);
        }
    }
    growth.live(&Ledger::default().under_sun([0.6, 1.0, 1.15], Nights::default()));
    for _ in 0..12 {
        growth.step(PACE);
    }
    count(&growth, "Fescue")
}

#[test]
fn a_slope_in_the_shade_grows_less_and_even_less_under_trees() {
    let [[open, wood], [bright, clear]] =
        [-1, 1].map(|facing| [false, true].map(|trees| slope(facing, trees)));
    assert!(
        open <= bright && wood < clear,
        "{open} {bright} {wood} {clear}"
    );
    assert!(
        wood < open && clear < bright,
        "{open} {bright} {wood} {clear}"
    );
}

#[test]
fn snow_melts_first_where_the_sun_shines() {
    let mut sky = sky(3.0, 13.0, (60.0, 60.0), false);
    let (mut fallen, mut melted) = (0.0_f32, [0.0_f32; 3]);
    let mut last = [-1, 0, 1].map(|facing| sky.band(0).on(facing).snow);
    let first = last;
    let (mut less, mut days) = (0_u32, [0_u32; 3]);
    for _ in 0..2_304 {
        sky.tick(50.0);
        if sky.fall(0) == Fall::Snow {
            fallen += sky.shower();
        }
        let now = [-1, 0, 1].map(|facing| sky.band(0).on(facing).snow);
        for ((now, last), (melted, days)) in
            now.iter().zip(last).zip(melted.iter_mut().zip(&mut days))
        {
            assert!(*now >= 0.0);
            *melted += (last - now).max(0.0);
            *days = days.saturating_add(u32::from(*now > 1.0));
        }
        less = less.saturating_add(u32::from(now[2] > now[0] + 0.01));
        last = now;
    }
    // No more water comes out of the snow than has fallen as snow.
    for (melted, first) in melted.iter().zip(first) {
        assert!(*melted <= fallen + first + 0.5, "{melted} {fallen} {first}");
    }
    assert_eq!(less, 0);
    assert!(days[2] < days[1] && days[1] < days[0], "{days:?}");
}

/// A mild year with one frost of some degrees at a date.
fn frosty(date: f32, cold: f32) -> Nights {
    let mut nights = Nights::default();
    for day in 0..96_u8 {
        nights.pass((f32::from(day) + 0.5) / 96.0, true, 8.0, 10.0);
    }
    nights.pass(date, false, cold, 10.0);
    nights
}

#[test]
fn a_late_frost_takes_the_seeds_of_the_plants_in_flower() {
    let apple = Plant::named("Apple");
    let apple = apple.and_then(|plant| Some((plant, plant.species().flowers()?)));
    assert!(apple.is_some());
    let Some((plant, (from, long))) = apple else {
        return;
    };
    let when = [from - 0.06, long.mul_add(0.5, from), from + long + 0.06];
    let [before, during, after] = when.map(|date| frosty(date, -6.0).nipped(from, long, 0.0));
    assert!(before <= 0.0 && after <= 0.0 && during > 0.15, "{during}");
    // A light one does nothing, and the same is worse higher up.
    let light = frosty(when[1], -1.0);
    assert!(light.nipped(from, long, 0.0) <= 0.0 && light.nipped(from, long, 3.0) > 0.0);
    // The same sum counts for the seeds.
    let seeds = when.map(|date| {
        let mut growth = field(-8, 16, [&["Apple"], &[], &[]], [1.0, 0.0, 0.0]);
        let life = Some(Life { plant, born: -30 });
        growth.put((2, 2), growth_spot(0), life);
        growth.live(&Ledger::default().under_sun([1.0; 3], frosty(date, -6.0)));
        growth.step(PACE);
        growth.fruitful(plant, (2, 2))
    });
    assert!(seeds[0] >= 1.0 && seeds[2] >= 1.0);
    assert!((1.0 - seeds[1] - during).abs() < 1e-3, "{seeds:?} {during}");
}

/// The soil of a bank after the floods of some years, by the salt and the speed of the river.
fn bank(salt: Salt, force: f32, years: &[Ledger], pace: i16) -> (f32, f32) {
    let mut growth = field(0, 16, [&[], &[], &[]], [0.0; 3]);
    let turn = Turn {
        stage: 1.0,
        force,
        salt,
        ..Turn::default()
    };
    growth.bank((5, 5), Some(turn));
    for year in years {
        growth.live(year);
        growth.step(pace);
    }
    let soil = growth.humus(5, 5);
    (soil.silt, soil.salt)
}

#[test]
fn floods_leave_silt_and_salt_once() {
    let (dry, wet) = (Ledger::default(), Ledger::flood(3.0, 1.0));
    let one = [wet.clone()];
    let fresh = bank(Salt::Fresh, 0.0, &one, PACE);
    let brackish = bank(Salt::Brackish, 0.0, &one, PACE);
    assert!(fresh.0 > 0.2 && fresh.1 <= 0.0, "{fresh:?}");
    assert!(brackish.1 > 0.15 && (brackish.0 - fresh.0).abs() < 1e-3);
    // Strong water leaves less, and a step of more years does not count the flood again.
    assert!(bank(Salt::Fresh, 1.5, &one, PACE).0 < fresh.0 * 0.5);
    assert!((bank(Salt::Fresh, 0.0, &one, 10).0 - fresh.0).abs() < 1e-3);
    // There is a most, and the rain and the roots take it all away again.
    let many = vec![wet.clone(); 30];
    assert!(bank(Salt::Brackish, 0.0, &many, PACE).0 <= 1.0);
    let mut later = vec![wet];
    later.resize(9, dry);
    let later = bank(Salt::Brackish, 0.0, &later, PACE);
    assert!(later.0 < 0.05 && later.1 < 0.01, "{later:?}");
}

#[test]
fn a_flood_wets_only_the_cave_that_opens_on_its_bank() {
    // A hill, and the bank of a river at its foot.
    let mut world = World::empty(0);
    let turn = Turn {
        stage: 1.0,
        ..Turn::default()
    };
    for (x, y) in World::columns().filter(|(x, y)| (-8..=30).contains(x) && (0..=12).contains(y)) {
        let Some(column) = world.column(x, y) else {
            continue;
        };
        let (ground, turn) = if x < 0 { (-3, Some(turn)) } else { (0, None) };
        for z in -6..ground {
            world.set(Cell(x, y, z), Block::Solid(Rock::Limestone));
        }
        world.set(Cell(x, y, ground), Block::Floor(Terrain::Ground));
        let column = Column {
            ground,
            turn,
            ..column
        };
        world.set_column(x, y, column);
    }
    // Two galleries side by side, and a wall of rock closes the second one.
    for far in 0..=20_i16 {
        world.set(Cell(far, 5, -3), Block::Floor(Terrain::Stone));
        if far > 0 {
            world.set(Cell(far, 7, -3), Block::Floor(Terrain::Stone));
        }
    }
    soak(&mut world, Cell(6, 5, -3), Cell(-1, 5, -3));
    soak(&mut world, Cell(6, 7, -3), Cell(-1, 7, -3));
    let soaked = |world: &World, far: i16| world.damp(Cell(far, 5, -3));
    world.sky = stormy(14.0, 6.0, (120.0, 30.0), [1.0; 2], None);
    let (mut first, mut last, mut dried) = (0_u32, 0_u32, false);
    for hour in 1..=4_608_u32 {
        world.sky.tick(50.0);
        let (near, far) = (soaked(&world, 0), soaked(&world, 20));
        assert!(near >= far && world.damp(Cell(3, 7, -3)) <= 0.0);
        if near > 0.0 && first == 0 {
            first = hour;
        }
        if far > 0.0 && last == 0 {
            last = hour;
        }
        dried |= last > 0 && near > 0.0 && far <= 0.0;
        // The way out stays open, and only takes a little longer.
        assert!(world.open(Cell(0, 5, -3)) && world.toll(Cell(0, 5, -3)) < 1.4);
    }
    assert!(first > 0 && last > first && dried, "{first} {last} {dried}");
}

/// The floods of a thaw come while there is still thick ice on the lakes, and not on the rivers.
#[test]
fn a_flood_breaks_the_ice_of_its_river() {
    let mut world = World::empty(0);
    let turn = |stage| {
        Some(Turn {
            stage,
            ..Turn::default()
        })
    };
    // A river, its bank and a pond.
    for (x, kind, turn) in [
        (0, Terrain::Water, turn(-2.0)),
        (1, Terrain::Ground, turn(1.1)),
        (5, Terrain::Water, None),
    ] {
        let cell = Cell(x, 0, 0);
        world.set(cell, Block::Floor(kind));
        if let Some(column) = world.column(x, 0) {
            let column = Column {
                ground: 0,
                turn,
                ..column
            };
            world.set_column(x, 0, column);
        }
    }
    world.sky = sky(3.0, 15.0, (60.0, 60.0), false);
    let [river, bank, pond] = [0, 1, 5].map(|x| Cell(x, 0, 0));
    let (mut bound, mut floods, mut icy) = (0_u32, 0_u32, 0_u32);
    for _ in 0..2_304 * 3 {
        world.sky.tick(50.0);
        bound = bound.saturating_add(u32::from(world.frozen(river)));
        if world.flooded(bank) {
            floods = floods.saturating_add(1);
            icy = icy.saturating_add(u32::from(world.frozen(pond)));
            assert!(!world.frozen(river) && !world.frozen(bank));
            assert!(world.wet(river) && world.wet(bank));
        }
    }
    assert!(
        bound > 1_000 && floods > 50 && icy > 0,
        "{bound} {floods} {icy}"
    );
}

/// Islands lie where a river leaves its sand, and below the places where rivers meet.
#[test]
fn islands_lie_where_rivers_leave_their_sand() {
    let count = |flow: f32, from: f32, laid: f32| {
        let mut beds = 0_usize;
        for row in 0..12_u8 {
            let y = f32::from(row).mul_add(3.0, 0.3);
            let points = (0..=32_u8).map(|x| {
                let x = f32::from(x) / 4.0;
                (x, y, 10.0 - x)
            });
            let course = Course {
                from,
                ..Course::new(points.collect(), flow)
            };
            let all = wandering(&[&course], 5, (|_, _| 0.1, |_, _, _| true), |_, _| laid);
            beds = beds.saturating_add(all.iter().filter(|bed| !bed.old).count());
        }
        beds.saturating_sub(12)
    };
    assert_eq!(count(4_000.0, 4_000.0, 0.0), 0);
    let (some, many) = (count(4_000.0, 4_000.0, 0.02), count(4_000.0, 4_000.0, 1.0));
    assert!(some > 0 && many > some.saturating_mul(2), "{some} {many}");
    assert!(count(4_000.0, 2_000.0, 0.0) > 0);
}

/// Three weeks of rain, and then eight warm weeks without any.
#[test]
fn rock_slope_and_shade_decide_how_long_the_ground_stays_moist() {
    let mut soils = Soils::default();
    for day in 0..77_u8 {
        let rain = if day < 21 { 12.0 } else { 0.0 };
        soils.pass(20.0, rain, [0.6, 1.0, 1.3], 1.0);
    }
    let full = |facing, drains, leaves| soils.full().at(Lie::new(facing, drains, leaves));
    let flat = full(0, Drains::Fair, 0.0);
    // Clay keeps its water, and limestone lets it sink.
    assert!(full(0, Drains::Slow, 0.0) > flat + 0.05);
    assert!(full(0, Drains::Fast, 0.0) < flat);
    // The sun dries the slopes that face it first, and the ground of a wood last.
    assert!(full(1, Drains::Fair, 0.0) < flat && full(-1, Drains::Fair, 0.0) > flat);
    assert!(full(0, Drains::Fair, 0.8) > flat + 0.03);
    // Snow waits for the thaw, and then goes into the ground.
    let before = soils.full().at(Lie::default());
    for warmth in [-5.0, 6.0] {
        for _ in 0..10 {
            soils.pass(warmth, if warmth < 0.0 { 8.0 } else { 0.0 }, [1.0; 3], 1.0);
        }
        let after = soils.full().at(Lie::default());
        assert!((after > before + 0.2) == (warmth > 0.0), "{before} {after}");
    }
}

/// The same monsoon over granite and over limestone.
#[test]
fn rock_full_of_cracks_feeds_its_rivers_in_the_dry_season() {
    let lowest = |rock: f32| {
        let mut basin = Basin::default();
        let (mut low, mut table) = (0.0_f32, 0.0_f32);
        for day in 0..365 * 4_u16 {
            let wet = day.rem_euclid(365) < 120;
            basin.pass(24.0, if wet { 9.0 } else { 0.0 }, 1.0, rock);
            if day > 365 * 3 {
                low = low.min(basin.stage());
                table = table.max(basin.table());
            }
        }
        assert!(table > 0.2, "{table}");
        low
    };
    let (granite, limestone) = (lowest(0.2), lowest(0.8));
    assert!(limestone > granite + 0.3, "{granite} {limestone}");
}

#[test]
fn a_spring_follows_the_water_table_and_never_freezes() {
    let mut world = World::empty(0);
    let turn = Turn {
        stage: -0.4,
        flow: 0.01,
        spring: true,
        ..Turn::default()
    };
    world.set(HOME, Block::Floor(Terrain::Water));
    if let Some(column) = world.column(0, 0) {
        let turn = Some(turn);
        world.set_column(0, 0, Column { turn, ..column });
    }
    // It dries up at the end of a long dry season, later than the river.
    world.sky = stormy(26.0, 4.0, (250.0, 2.0), [0.0; 2], None);
    let (mut dry, mut wet, mut late) = (0_u32, 0_u32, 0_u32);
    for _ in 0..2_304 * 2 {
        world.sky.tick(50.0);
        assert_eq!(world.wet(HOME), world.sky.table() >= -0.4);
        if world.wet(HOME) {
            wet += 1;
            late += u32::from(world.sky.stage(1.0) < -0.4);
        } else {
            dry += 1;
        }
    }
    assert!(dry > 100 && wet > 1_000 && late > 100, "{dry} {wet} {late}");
    // In a hard winter, the ponds freeze around it.
    world.sky = stormy(3.0, 15.0, (70.0, 40.0), [0.0; 2], None);
    let mut ice = false;
    for _ in 0..2_304 {
        world.sky.tick(50.0);
        ice |= world.sky.frozen(0, false);
        assert!(!world.frozen(HOME));
    }
    assert!(ice);
}

/// Springs come out at the foot of higher ground, and their water never runs uphill.
#[test]
fn springs_rise_below_a_hill_and_run_down() {
    let step = |way: f32| column(way.round()).unwrap_or(0);
    let mut springs = 0_u32;
    for world in worlds() {
        for (x, y) in World::columns() {
            let Some(column) = world.column(x, y) else {
                continue;
            };
            let (Some(stream), true) = (column.stream, world.spring(Cell(x, y, column.ground)))
            else {
                continue;
            };
            springs = springs.saturating_add(1);
            assert!(column.turn.is_some_and(|turn| turn.stage < 0.0));
            let (u, v) = (
                x.saturating_add(step(stream.way.0)),
                y.saturating_add(step(stream.way.1)),
            );
            if let Some(next) = world.column(u, v) {
                assert!(next.ground <= column.ground, "{x} {y}");
            }
        }
    }
    assert!(springs > 30, "{springs}");
}

/// A year of drought: plants over the water table drink as usual.
#[test]
fn the_water_table_helps_plants_through_a_drought() {
    let lie = Lie::default();
    let dry = Ledger::flood(0.0, 0.5);
    assert!(dry.drink(lie, 0.0) < 0.51);
    assert!(dry.drink(lie, 0.9) > 0.9);
    // Its own water is never taken away.
    let wet = Ledger::flood(0.0, 1.2);
    assert!((wet.drink(lie, 0.9) - 1.2).abs() < 1e-3);
}

/// The low sand of an island lies under the floods, and the trees of the banks grow there.
#[test]
fn floods_and_bank_trees_take_the_low_sand_of_islands() {
    const BANK: [&str; 6] = [
        "Alder",
        "Willow",
        "Poplar",
        "Bald cypress",
        "Swamp tupelo",
        "Pecan",
    ];
    let (mut sand, mut drowned, mut banks, mut trees) = (0_usize, 0_usize, 0_usize, 0_usize);
    for (seed, tile) in [(25_u16, (-209_i16, -112_i16)), (7, (53, 120))] {
        let planet = Arc::new(Planet::new(seed, &Progress::default()));
        let region = Scene::region(&planet, tile);
        let near = |knot: &Knot| knot.x.abs().max(knot.y.abs()) < 200.0;
        let isle = region.beds.iter().filter(|bed| bed.isle.is_some());
        let middle = |bed: &Bed| {
            let heart = bed.points.get(bed.points.len().div_euclid(2)).copied()?;
            Some((bed.flow, heart)).filter(|(_, heart)| near(heart))
        };
        // The widest one.
        let widest = isle.filter_map(middle).max_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, heart)) = widest else {
            continue;
        };
        let round = |v: f32| column(v.round()).unwrap_or(0);
        let cell = (round(heart.x), round(heart.y));
        let inside = |v: f32, cell: i16| round((v - f32::from(cell)) * 16.0);
        let spot = (inside(heart.x, cell.0), inside(heart.y, cell.1));
        let atlas = Atlas::found(planet, tile, Some(&cell), Some(&spot), Arc::default());
        let world = World::new(&atlas);
        // The heart lies less than ten columns from the middle of the plot.
        let wide = heart.flow.sqrt() * 5.0 / 4.0;
        for (x, y) in World::columns() {
            let far = length(f32::from(x), f32::from(y));
            let Some(column) = world
                .column(x, y)
                .filter(|c| far < wide && c.stream.is_none())
            else {
                continue;
            };
            sand = sand.saturating_add(1);
            let low = column.turn.is_some_and(|turn| turn.stage > 0.0);
            drowned = drowned.saturating_add(usize::from(low));
            let Some((_, Block::Floor(Terrain::Plant(kind)))) = world.top(x, y, 12) else {
                continue;
            };
            let lowest = column.turn.is_some_and(|turn| turn.stage < 2.2);
            if !low || !lowest || !kind.tree() {
                continue;
            }
            trees = trees.saturating_add(1);
            banks = banks.saturating_add(usize::from(BANK.contains(&kind.name())));
        }
    }
    assert!(
        sand > 10_000 && drowned.saturating_mul(5) > sand,
        "{drowned} {sand}"
    );
    assert!(
        trees > 500 && banks.saturating_mul(3) > trees,
        "{banks} {trees}"
    );
}

/// Nothing changes its size when the camera turns: a circle on the ground keeps its width and its
/// depth, and a height stays the same.
#[test]
fn a_turn_keeps_the_proportions() {
    for lay in [Lay::Square, Lay::Diamond] {
        let (mut wide, mut deep) = (0.0_f32, 0.0_f32);
        for part in 0..360_u16 {
            let (south, east) = f32::from(part).to_radians().sin_cos();
            let (u, v) = lay.flat((east, south));
            (wide, deep) = (wide.max(u), deep.max(v));
        }
        let (_, high) = lay.at(0.0, 0.0, -1.0);
        assert!((wide - 1.0).abs() < 1e-3, "{lay:?}");
        assert!((deep - DEEP).abs() < 1e-3, "{lay:?}");
        assert!((high - LIFT).abs() < 1e-6, "{lay:?}");
    }
}

/// A tile seen from a corner goes back to its place on the ground, and the keys follow the screen.
#[test]
fn a_diamond_is_a_square_seen_from_a_corner() {
    for lay in [Lay::Square, Lay::Diamond] {
        for (x, y, height) in [(0.0, 0.0, 0.0), (12.0, -7.0, 3.0), (-3.5, 40.25, -9.0)] {
            let (u, v) = lay.back(lay.at(x, y, height), height);
            assert!((u - x).abs() < 1e-3 && (v - y).abs() < 1e-3, "{lay:?}");
        }
        for way in [
            (0, -1),
            (1, -1),
            (1, 0),
            (1, 1),
            (0, 1),
            (-1, 1),
            (-1, 0),
            (-1, -1),
        ] {
            let (x, y) = lay.way(way);
            let (u, v) = lay.flat((f32::from(x), f32::from(y)));
            let side = |v: f32| i16::from(v > 0.0) - i16::from(v < 0.0);
            assert_eq!((side(u), side(v)), way, "{lay:?}");
        }
    }
}

/// From a corner, the mouse points at the tile that is drawn there: nothing nearer covers it.
#[test]
fn the_mouse_finds_the_diamonds() {
    for (_, world) in pairs() {
        let world = Scape::north(world);
        // The corners of the map lie further across the screen than it has columns.
        let places = [(0, 0), (300, -300), (-300, 300)];
        let spots = places.into_iter().flat_map(|(east, south)| {
            let near = || (-36..36_i16).step_by(4);
            near().flat_map(move |x| {
                near().map(move |y| (x.saturating_add(east), y.saturating_add(south)))
            })
        });
        for (x, y) in spots {
            let Some((cell, block)) = world.top(x, y, TOP) else {
                continue;
            };
            let rise = if matches!(block, Block::Ramp(_)) {
                0.5
            } else {
                0.0
            };
            let point = |x: f32, y: f32| Lay::Diamond.at(x, y, f32::from(cell.2) + rise);
            let at = point(f32::from(x), f32::from(y));
            let found = cell_at(&world, Lay::Diamond, TOP, at, |_, _| true).map(|(cell, _)| cell);
            // Higher ground in front may hide the tile.
            let hidden = (1..60_i16).any(|far| {
                [
                    (far, far),
                    (far.saturating_sub(1), far),
                    (far, far.saturating_sub(1)),
                ]
                .into_iter()
                .filter_map(|way| world.top(x.saturating_add(way.0), y.saturating_add(way.1), TOP))
                .any(|(other, _)| other.2 > cell.2)
            });
            if !hidden {
                assert_eq!(found, Some(cell), "{x}, {y}");
            }
        }
    }
}

/// The whole side of a ramp belongs to it, down to the lower ground next to it.
#[test]
fn the_mouse_finds_the_side_of_a_ramp_seen_from_a_corner() {
    let mut found = 0_u16;
    for (_, world) in pairs() {
        let world = Scape::north(world);
        for (x, y, _) in crate::mapgen::disk(0, 0, 250) {
            let ramp = world.top(x, y, TOP);
            let Some((cell, Block::Ramp((1, 0)))) = ramp else {
                continue;
            };
            let Some((next, _)) = world.top(x, y.saturating_add(1), TOP) else {
                continue;
            };
            if next.2 >= cell.2 {
                continue;
            }
            // Just above the lower ground, under the high end of the slope.
            let (x, y) = (f32::from(x) + 0.3, f32::from(y) + 0.5);
            let at = Lay::Diamond.at(x, y, f32::from(next.2) + 0.1);
            let seen = cell_at(&world, Lay::Diamond, TOP, at, |_, _| true);
            let nearer =
                |other: Cell| other.0.saturating_add(other.1) > cell.0.saturating_add(cell.1);
            assert!(
                seen.is_some_and(|(c, _)| c == cell || nearer(c)),
                "{cell:?}"
            );
            found = found.saturating_add(u16::from(seen.is_some_and(|(c, _)| c == cell)));
        }
    }
    assert!(found > 0);
}

/// Eight turns show the four sides and the four corners, always further to the same hand, and come
/// back to the start.
#[test]
fn the_camera_turns_by_eighths() {
    let Some((_, world)) = pairs().first() else {
        return;
    };
    let mut view = View::of(world, &Player::at(world.start));
    // Where the north lies on the screen.
    let north = |view: &View| {
        let (u, v) = view.facing.stream((0.0, -1.0));
        let (u, v) = view.lay.flat((u, v));
        (v / DEEP).atan2(u)
    };
    let start = (view.facing, view.lay);
    for _ in 0..8 {
        let before = north(&view);
        view.turn_right();
        let turned = (before - north(&view)).rem_euclid(std::f32::consts::TAU);
        assert!((turned - std::f32::consts::FRAC_PI_4).abs() < 1e-3);
        let now = (view.facing, view.lay);
        view.turn_left();
        assert!((north(&view) - before).abs() < 1e-3);
        view.turn_right();
        assert_eq!((view.facing, view.lay), now);
    }
    assert_eq!((view.facing, view.lay), start);
}
