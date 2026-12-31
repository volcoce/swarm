use crate::region::Zone;
use crate::{
    direction,
    mapgen::{Climate, Dry, LIMIT, Planet, Summer, Tile, Year, columns},
    player::Player,
    view::{cell_at, veil},
    world::{
        BOTTOM, Block, Cell, Grade, HIGH, LOW, Ore, Province, Region, Rock, SIDES, TOP, Terrain,
        World,
    },
};
use macroquad::prelude::KeyCode;
use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::Entry},
    sync::OnceLock,
};

const SEEDS: [u16; 6] = [0, 7, 42, 263, 701, u16::MAX];
const HOME: Cell = Cell(0, 0, 0);

/// Planets, and the area suggested on each of them, shared by all tests.
fn pairs() -> &'static [(Planet, World)] {
    static PAIRS: OnceLock<Vec<(Planet, World)>> = OnceLock::new();
    PAIRS.get_or_init(|| {
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for seed in SEEDS {
                jobs.push(scope.spawn(move || {
                    let planet = Planet::new(seed);
                    let world = World::new(&planet, planet.suggest());
                    (planet, world)
                }));
            }
            jobs.into_iter().filter_map(|job| job.join().ok()).collect()
        })
    })
}

fn planets() -> impl Iterator<Item = &'static Planet> {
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
    world.set(Cell(-6, 0, 0), Block::Floor(Terrain::Pine));
    world.set(Cell(0, 8, 0), Block::Air);
    world.set(Cell(0, 8, -1), Block::Ramp((0, -1)));
    world
}

fn cells() -> impl Iterator<Item = Cell> {
    (LOW..=HIGH)
        .flat_map(|y| (LOW..=HIGH).flat_map(move |x| (BOTTOM..=TOP).map(move |z| Cell(x, y, z))))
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
    cells().fold(0xcbf2_9ce4_8422_2325, |sum: u64, cell| {
        let kind = match world.block(cell) {
            None => 0,
            Some(Block::Air) => 1,
            Some(Block::Solid(Rock::Earth)) => 2,
            Some(Block::Solid(Rock::Limestone)) => 3,
            Some(Block::Solid(Rock::Gneiss)) => 4,
            Some(Block::Solid(Rock::Granite)) => 11,
            Some(Block::Solid(Rock::Sandstone)) => 12,
            Some(Block::Solid(Rock::Slate)) => 13,
            Some(Block::Solid(Rock::Basalt)) => 14,
            Some(Block::Solid(Rock::Ore(..))) => 5,
            Some(Block::Solid(Rock::Sand)) => 15,
            Some(Block::Ramp(_)) => 6,
            Some(Block::Floor(Terrain::Water)) => 7,
            Some(Block::Floor(Terrain::Pine)) => 8,
            Some(Block::Floor(Terrain::Deposit(..))) => 9,
            Some(Block::Floor(Terrain::Palm)) => 16,
            Some(Block::Floor(Terrain::Acacia)) => 17,
            Some(Block::Floor(Terrain::Cactus)) => 18,
            Some(Block::Floor(Terrain::Ice)) => 19,
            Some(Block::Floor(Terrain::Oak)) => 20,
            Some(Block::Floor(Terrain::Mangrove)) => 21,
            Some(Block::Floor(Terrain::Shrub)) => 22,
            Some(Block::Floor(_)) => 10,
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
    let planet = Planet::new(263);
    let again = World::new(&planet, planet.suggest());
    let known = worlds().find(|w| w.planet == 263);
    assert_eq!(known.map(print_of), Some(print_of(&again)));
    assert_eq!(known.map(|w| w.start), Some(again.start));
    let prints: HashSet<_> = worlds().map(print_of).collect();
    assert_eq!(prints.len(), SEEDS.len());
    // The same on every computer. Update this number when the generator changes.
    assert_eq!(print_of(&again), 10_830_046_426_231_744_849);
}

#[test]
fn every_step_can_be_walked_back() {
    for world in worlds() {
        for cell in cells().filter(|c| world.open(*c)) {
            for (other, _) in world.neighbors(cell) {
                assert!(world.open(other));
                assert!(
                    world.neighbors(other).any(|(back, _)| back == cell),
                    "seed {}: {cell:?} to {other:?} is one way",
                    world.planet
                );
            }
        }
    }
}

#[test]
fn every_ramp_joins_two_levels() {
    for world in worlds() {
        for cell in cells() {
            if let Some(Block::Ramp(way)) = world.block(cell) {
                let top = cell.offset(way, 1);
                assert_eq!(world.step(cell, way), Some(top), "seed {}", world.planet);
                assert_eq!(world.block(cell.offset((0, 0), 1)), Some(Block::Air));
            }
        }
    }
}

#[test]
fn columns_have_a_bottom_and_open_air_ends_on_a_floor() {
    for world in worlds() {
        for cell in cells().filter(|c| world.block(*c) == Some(Block::Air)) {
            let below = world.block(cell.offset((0, 0), -1));
            assert!(
                matches!(below, Some(Block::Air | Block::Floor(_) | Block::Ramp(_))),
                "seed {}: {cell:?}",
                world.planet
            );
        }
    }
}

#[test]
fn water_never_stands_above_its_banks() {
    for world in worlds() {
        for (cell, block) in cells()
            .filter(|c| c.2 == 0)
            .filter_map(|c| world.top(c.0, c.1, TOP))
        {
            if block != Block::Floor(Terrain::Water) {
                continue;
            }
            for (dx, dy) in SIDES {
                let next = world.top(cell.0.saturating_add(dx), cell.1.saturating_add(dy), TOP);
                if let Some((other, Block::Floor(kind))) = next {
                    let wet = matches!(kind, Terrain::Water | Terrain::Ford);
                    assert!(wet || other.2 >= cell.2, "seed {}: {cell:?}", world.planet);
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
        for (name, levels) in [
            ("surface", 0..=TOP),
            ("upper caves", -2..=-2),
            ("middle caves", -5..=-5),
            ("deep caves", -8..=-8),
        ] {
            let open: Vec<_> = cells()
                .filter(|c| levels.contains(&c.2) && world.open(*c))
                .filter(|c| land.contains(&(c.0, c.1)))
                .collect();
            let known = open.iter().filter(|c| reached.contains_key(c)).count();
            let part = share(known, open.len());
            assert!(open.len() > 2_000, "seed {}: {name}", world.planet);
            assert!(part > 0.9, "seed {}: {name} {part:.3}", world.planet);
        }
    }
}

/// Everything missing around the start of a map.
fn missing(world: &World) -> Vec<String> {
    let steps = reach(world);
    let within = |limit: u32| steps.iter().filter(move |(_, n)| **n <= limit);
    let beside = |limit, kind: Block| {
        within(limit).any(|(c, _)| {
            SIDES
                .iter()
                .any(|way| world.block(c.offset(*way, 0)) == Some(kind))
        })
    };
    let mut found = Vec::new();
    for ore in [Ore::Iron, Ore::Copper, Ore::Coal] {
        let seen = within(50).any(|(c, _)| {
            matches!(world.block(*c), Some(Block::Floor(Terrain::Deposit(o, _))) if o == ore)
        });
        found.push((format!("{ore:?}"), seen));
    }
    for kind in [Terrain::Water, Terrain::Berries] {
        found.push((format!("{kind:?}"), beside(32, Block::Floor(kind))));
    }
    let trees = [Terrain::Oak, Terrain::Pine, Terrain::Palm, Terrain::Acacia];
    let tree = trees.iter().any(|kind| beside(32, Block::Floor(*kind)));
    found.push(("tree".to_owned(), tree));
    found.push(("cave".to_owned(), within(32).any(|(c, _)| c.2 < 0)));
    let free = world.neighbors(world.start).count() == 8;
    found.push(("open start".to_owned(), free));
    found
        .into_iter()
        .filter(|(_, seen)| !seen)
        .map(|(name, _)| format!("planet {}: no {name}", world.planet))
        .collect()
}

#[test]
fn the_essentials_are_close_to_every_start() {
    let missing: Vec<_> = worlds().flat_map(missing).collect();
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
#[ignore = "slow: many more maps, to run after a change to the generator"]
fn the_essentials_are_close_to_the_start_of_many_maps() {
    let missing: Vec<_> = std::thread::scope(|scope| {
        let mut jobs = Vec::new();
        for part in 0..4_u16 {
            jobs.push(scope.spawn(move || {
                (0..50_u16)
                    .map(|n| n.wrapping_mul(1_300).wrapping_add(part.wrapping_mul(331)))
                    .flat_map(|seed| {
                        let planet = Planet::new(seed);
                        missing(&World::new(&planet, planet.suggest()))
                    })
                    .collect::<Vec<_>>()
            }));
        }
        jobs.into_iter()
            .flat_map(|job| job.join().unwrap_or_default())
            .collect()
    });
    assert!(missing.is_empty(), "{missing:#?}");
}

#[test]
fn deposits_get_richer_away_from_the_start() {
    for world in worlds() {
        let (mut near, mut far) = ((0_usize, 0_usize), (0_usize, 0_usize));
        for cell in cells() {
            let Some(Block::Solid(Rock::Ore(_, grade))) = world.block(cell) else {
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
            far > 0.15 && near < far * 0.5,
            "seed {}: {near} {far}",
            world.planet
        );
    }
}

#[test]
fn ore_never_lies_on_the_surface() {
    for world in worlds() {
        for cell in cells() {
            if matches!(world.block(cell), Some(Block::Floor(Terrain::Deposit(..)))) {
                assert!(cell.2 < 0 && !world.outdoors(cell), "seed {}", world.planet);
            }
        }
    }
}

#[test]
fn marshes_are_low_and_flat_and_next_to_water() {
    for world in worlds() {
        for (cell, _) in cells()
            .filter(|c| c.2 == 0 && world.region(c.0, c.1).is_some_and(Region::wetland))
            .filter_map(|c| world.top(c.0, c.1, TOP))
        {
            // Only a tunnel mouth may lie below.
            assert!(cell.2 <= 0, "seed {}: {cell:?}", world.planet);
            let around = |reach: i16| {
                (-reach..=reach).flat_map(move |dy| {
                    (-reach..=reach)
                        .map(move |dx| (cell.0.saturating_add(dx), cell.1.saturating_add(dy)))
                })
            };
            assert!(
                around(2)
                    .filter_map(|(x, y)| world.top(x, y, TOP))
                    .all(|(c, _)| c.2 <= 0)
            );
            let wet = around(24).any(|(x, y)| {
                let block = world.block(Cell(x, y, 0));
                matches!(block, Some(Block::Floor(Terrain::Water | Terrain::Ford)))
            });
            assert!(wet, "seed {} {:?}: {cell:?}", world.planet, world.spot);
        }
    }
}

#[test]
fn granite_is_at_the_bottom_of_everything() {
    for world in worlds() {
        for cell in cells().filter(|c| c.2 == BOTTOM) {
            // Or a vein or a cave in it.
            assert!(matches!(
                world.block(cell),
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
    let mut found: HashSet<_> = planets().flat_map(tiles).map(|(_, t)| t.region).collect();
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
        west.0 + 1.0 < east.0 && west.1 * 1.1 < east.1,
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

#[test]
fn an_area_looks_like_its_place_on_the_planet() {
    for (planet, world) in pairs() {
        let count = |test: &dyn Fn(Region) -> bool| {
            let far = planet.area(world.spot).filter(|t| test(t.region)).count();
            let near = columns().filter(|(x, y)| world.region(*x, *y).is_some_and(test));
            (share(far, 256), share(near.count(), 512 * 512))
        };
        for (name, (far, near)) in [
            ("sea", count(&Region::ocean)),
            ("mountains", count(&|r| r.peak())),
            (
                "mild",
                count(&|r| r.open_land() || r.woods() || r.wetland()),
            ),
        ] {
            let gap = (far - near).abs();
            assert!(gap < 0.2, "{}: {name} {far:.2} {near:.2}", planet.seed);
        }
    }
}

#[test]
fn the_player_can_start_in_every_kind_of_region() {
    // Each on the planet that has the most of it, a few at a time to spare the memory.
    let common = |region| {
        let count = |p: &&Planet| tiles(p).filter(|(_, t)| t.region == region).count();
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
                    let world = World::new(planet, place);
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
fn the_sea_lies_at_level_zero_and_has_no_fords() {
    let mut coast = 0_u32;
    for world in worlds() {
        for (x, y) in columns().filter(|(x, y)| salt(world, *x, *y)) {
            let top = world.top(x, y, TOP);
            let cover =
                [Terrain::Ice, Terrain::Water].map(|t| Some((Cell(x, y, 0), Block::Floor(t))));
            assert!(cover.contains(&top), "{top:?}");
            coast = coast.saturating_add(1);
        }
        for (x, y) in columns().filter(|(x, y)| world.region(*x, *y) == Some(Region::Beach)) {
            let near = (-7..=7).any(|dy| {
                (-7..=7).any(|dx| salt(world, x.saturating_add(dx), y.saturating_add(dy)))
            });
            assert!(near, "planet {}: {x}, {y}", world.planet);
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
        let world = World::new(planet, place);
        for cell in cells() {
            if let (Some(Block::Solid(Rock::Ore(ore, _))), Some(province)) =
                (world.block(cell), world.province(cell.0, cell.1))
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
    assert!(count(Province::Shield, Ore::Gold) > count(Province::Shield, Ore::Iron));
    assert!(count(Province::Lava, Ore::Iron) > 0 && count(Province::Lava, Ore::Copper) > 0);
}

#[test]
fn rivers_come_down_from_the_mountains() {
    let around = || (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)));
    for world in worlds() {
        let wet = |x, y| {
            world
                .top(x, y, TOP)
                .filter(|(_, b)| matches!(b, Block::Floor(Terrain::Water | Terrain::Ford)))
                .filter(|_| !salt(world, x, y))
        };
        let mut seen = HashSet::new();
        for y in LOW..=HIGH {
            for x in LOW..=HIGH {
                if wet(x, y).is_none() || !seen.insert((x, y)) {
                    continue;
                }
                let (mut highest, mut pool, mut edge) = (0, true, false);
                let mut frontier = vec![(x, y)];
                while let Some((u, v)) = frontier.pop() {
                    highest = wet(u, v).map_or(highest, |(c, _)| highest.max(c.2));
                    pool &= world.region(u, v).is_some_and(Region::wetland);
                    edge |= u == LOW || u == HIGH || v == LOW || v == HIGH;
                    for (dx, dy) in around() {
                        let next = (u.saturating_add(dx), v.saturating_add(dy));
                        if wet(next.0, next.1).is_some() && seen.insert(next) {
                            frontier.push(next);
                        }
                    }
                }
                // Rivers from outside enter at the edge. Only the pools of a marsh have no spring.
                assert!(
                    pool || edge || highest >= 3,
                    "seed {}: {x}, {y}",
                    world.planet
                );
            }
        }
    }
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

#[test]
fn the_suggested_area_has_some_of_everything() {
    for world in worlds() {
        let open_land: &dyn Fn(Region) -> bool = &Region::open_land;
        for (name, kind) in [
            ("open land", open_land),
            ("woods", &Region::woods),
            ("mountains", &Region::peak),
        ] {
            let count = columns()
                .filter(|(x, y)| world.region(*x, *y).is_some_and(kind))
                .count();
            assert!(count > 1_500, "{}: {name} {count}", world.planet);
        }
        let top = |z| cells().any(|c| c.2 == z && world.outdoors(c));
        assert!((0..=5).all(top), "planet {}", world.planet);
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
        world.set(Cell(8, 0, 0).offset(way, 0), Block::Floor(Terrain::Pine));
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
    let pick = |level, x, y| cell_at(&world, level, (x, y), |_, _| true).map(|(cell, _)| cell);
    assert_eq!(pick(0, 3.2, 0.3), Some(Cell(3, 0, 0)));
    // The same column shows the surface or the cave below it.
    assert_eq!(pick(0, 0.0, 13.0), Some(Cell(0, 13, 0)));
    assert_eq!(pick(-1, 0.0, 13.5), Some(Cell(0, 13, -1)));
    // The hill is a wall at ground level and a floor from its summit.
    assert_eq!(
        cell_at(&world, 0, (-15.0, -9.5), |_, _| true),
        Some((Cell(-15, -9, 0), Block::Solid(Rock::Limestone)))
    );
    assert_eq!(pick(TOP, -15.0, -10.0), Some(Cell(-15, -9, 2)));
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
    assert_eq!(
        direction(|k| matches!(k, KeyCode::Left | KeyCode::Up)),
        Some((-1, -1))
    );
    assert_eq!(
        direction(|k| matches!(k, KeyCode::Left | KeyCode::Right)),
        None
    );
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
    assert!(veil(Cell(0, 1, 1), grass, position) < 0.5);
    assert!(veil(Cell(0, 2, 4), grass, position) < 0.5);
    for (cell, reason) in [
        (Cell(0, 1, 0), "same height"),
        (Cell(0, -1, 4), "behind the player"),
        (Cell(3, 1, 4), "aside"),
        (Cell(0, 5, 4), "too far to hide them"),
    ] {
        assert!(veil(cell, grass, position) >= 1.0, "{reason}");
    }
}

#[test]
fn the_mouse_reaches_through_transparent_ground() {
    let mut world = sample();
    world.set(Cell(0, 1, 0), Block::Solid(Rock::Limestone));
    world.set(Cell(0, 1, 1), Block::Floor(Terrain::Ground));
    let point = (0.0, 0.2);
    let wall = cell_at(&world, TOP, point, |_, _| true).map(|(cell, _)| cell);
    assert_eq!(wall, Some(Cell(0, 1, 1)));
    let through = cell_at(&world, TOP, point, |cell, block| {
        veil(cell, block, (0.0, 0.0, 0.0)) > 0.65
    });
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
    let earth = Planet::earth().unwrap_or_else(|| Planet::new(0));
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
