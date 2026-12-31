use crate::{
    direction,
    player::Player,
    view::{cell_at, veil},
    world::{BOTTOM, Block, Cell, Grade, HIGH, LOW, Ore, Region, Rock, SIDES, TOP, Terrain, World},
};
use macroquad::prelude::KeyCode;
use std::{
    collections::{HashMap, HashSet, VecDeque, hash_map::Entry},
    sync::OnceLock,
};

const SEEDS: [u16; 6] = [0, 7, 42, 263, 701, u16::MAX];
const HOME: Cell = Cell(0, 0, 0);

/// Generated maps, shared by all tests.
fn worlds() -> &'static [World] {
    static WORLDS: OnceLock<Vec<World>> = OnceLock::new();
    WORLDS.get_or_init(|| {
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for seed in SEEDS {
                jobs.push(scope.spawn(move || World::new(seed)));
            }
            jobs.into_iter().filter_map(|job| job.join().ok()).collect()
        })
    })
}

/// A plain with a tree to the west, a hill to the north-west and a cave to the south.
fn sample() -> World {
    let mut world = World::empty(0);
    for y in -20..=20 {
        for x in -20..=20 {
            let hill = (-17..=-13).contains(&x) && (-11..=-7).contains(&y);
            let ground = if hill { 2 } else { 0 };
            for z in BOTTOM..ground {
                world.set(Cell(x, y, z), Block::Solid(Rock::Stone));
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
            Some(Block::Solid(Rock::Stone)) => 3,
            Some(Block::Solid(Rock::Basalt)) => 4,
            Some(Block::Solid(Rock::Ore(..))) => 5,
            Some(Block::Ramp(_)) => 6,
            Some(Block::Floor(Terrain::Water)) => 7,
            Some(Block::Floor(Terrain::Pine)) => 8,
            Some(Block::Floor(Terrain::Deposit(..))) => 9,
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
    let again = World::new(263);
    let known = worlds().iter().find(|w| w.seed == 263);
    assert_eq!(known.map(print_of), Some(print_of(&again)));
    assert_eq!(known.map(|w| w.start), Some(again.start));
    let prints: HashSet<_> = worlds().iter().map(print_of).collect();
    assert_eq!(prints.len(), SEEDS.len());
    // The same on every computer. Update this number when the generator changes.
    assert_eq!(print_of(&again), 3_901_235_276_453_838_655);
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
                    world.seed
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
                assert_eq!(world.step(cell, way), Some(top), "seed {}", world.seed);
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
                world.seed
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
                    assert!(wet || other.2 >= cell.2, "seed {}: {cell:?}", world.seed);
                }
            }
        }
    }
}

#[test]
fn almost_everything_can_be_reached_on_foot() {
    for world in worlds() {
        let reached = reach(world);
        for (name, levels) in [
            ("surface", 0..=TOP),
            ("upper caves", -2..=-2),
            ("middle caves", -5..=-5),
            ("deep caves", -8..=-8),
        ] {
            let open: Vec<_> = cells()
                .filter(|c| levels.contains(&c.2) && world.open(*c))
                .collect();
            let known = open.iter().filter(|c| reached.contains_key(c)).count();
            let part = share(known, open.len());
            assert!(open.len() > 2_000, "seed {}: {name}", world.seed);
            assert!(part > 0.9, "seed {}: {name} {part:.3}", world.seed);
        }
    }
}

/// Everything missing around the start of a map.
fn missing(world: &World) -> Vec<String> {
    let near: Vec<_> = reach(world).into_iter().filter(|(_, n)| *n <= 32).collect();
    let mut missing = Vec::new();
    let mut need = |name: &str, found: bool| {
        if !found {
            missing.push(format!("seed {}: no {name}", world.seed));
        }
    };
    for ore in [Ore::Iron, Ore::Copper, Ore::Coal] {
        let found = near.iter().any(|(c, _)| {
            matches!(world.block(*c), Some(Block::Floor(Terrain::Deposit(o, _))) if o == ore)
        });
        need(&format!("{ore:?}"), found);
    }
    for kind in [Terrain::Pine, Terrain::Boulder, Terrain::Water] {
        let found = near.iter().any(|(c, _)| {
            SIDES
                .iter()
                .any(|way| world.block(c.offset(*way, 0)) == Some(Block::Floor(kind)))
        });
        need(&format!("{kind:?}"), found);
    }
    let berries = |(c, _): &(Cell, u32)| world.block(*c) == Some(Block::Floor(Terrain::Berries));
    need("berries", near.iter().any(berries));
    need("cave", near.iter().any(|(c, _)| c.2 < 0));
    need("open start", world.neighbors(world.start).count() == 8);
    missing
}

#[test]
fn the_essentials_are_close_to_every_start() {
    let missing: Vec<_> = worlds().iter().flat_map(missing).collect();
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
                    .flat_map(|seed| missing(&World::new(seed)))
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
        for cell in cells().filter(|c| c.2 >= 0) {
            let Some(Block::Floor(Terrain::Deposit(_, grade))) = world.block(cell) else {
                continue;
            };
            let away = cell
                .0
                .abs_diff(world.start.0)
                .max(cell.1.abs_diff(world.start.1));
            let count = if away < 60 { &mut near } else { &mut far };
            count.0 = count.0.saturating_add(usize::from(grade == Grade::Rich));
            count.1 = count.1.saturating_add(1);
        }
        assert_eq!(near.0, 0, "seed {}", world.seed);
        assert!(share(far.0, far.1) > 0.15, "seed {}", world.seed);
    }
}

#[test]
fn each_ore_keeps_to_its_depth() {
    for world in worlds() {
        let mut found: HashMap<Ore, HashSet<i16>> = HashMap::new();
        for cell in cells().filter(|c| c.2 < 0) {
            if let Some(Block::Solid(Rock::Ore(ore, _)) | Block::Floor(Terrain::Deposit(ore, _))) =
                world.block(cell)
            {
                found.entry(ore).or_default().insert(cell.2);
            }
        }
        let levels = |ore| found.get(&ore).cloned().unwrap_or_default();
        // Veins may reach one level above their own.
        assert!(levels(Ore::Coal).iter().all(|z| *z >= -4));
        assert!(levels(Ore::Copper).iter().all(|z| *z >= -5));
        assert!(levels(Ore::Gold).iter().all(|z| *z <= -5));
        assert!(levels(Ore::Iron).contains(&BOTTOM));
        assert_eq!(found.len(), 4);
    }
}

#[test]
fn every_map_has_all_regions_and_heights() {
    for world in worlds() {
        for region in [Region::Meadow, Region::Forest, Region::Rocky, Region::Marsh] {
            let count = cells()
                .filter(|c| c.2 == 0 && world.region(c.0, c.1) == Some(region))
                .count();
            assert!(count > 2_000, "seed {}: {region:?} {count}", world.seed);
        }
        let top = |z| cells().any(|c| c.2 == z && world.outdoors(c));
        assert!((0..=TOP).all(top), "seed {}", world.seed);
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
        Some((Cell(-15, -9, 0), Block::Solid(Rock::Stone)))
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
    world.set(Cell(1, 0, 0), Block::Solid(Rock::Stone));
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
    world.set(Cell(0, 1, 0), Block::Solid(Rock::Stone));
    world.set(Cell(0, 1, 1), Block::Floor(Terrain::Ground));
    let point = (0.0, 0.2);
    let wall = cell_at(&world, TOP, point, |_, _| true).map(|(cell, _)| cell);
    assert_eq!(wall, Some(Cell(0, 1, 1)));
    let through = cell_at(&world, TOP, point, |cell, block| {
        veil(cell, block, (0.0, 0.0, 0.0)) > 0.65
    });
    assert_eq!(through.map(|(cell, _)| cell), Some(HOME));
}
