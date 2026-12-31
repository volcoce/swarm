use crate::{
    direction,
    player::Player,
    view::{cell_at, veil},
    world::{BOTTOM, Block, Cell, EDGE, TOP, Terrain, World},
};
use macroquad::prelude::KeyCode;

const SEEDS: [u16; 8] = [0, 1, 7, 42, 263, 264, 701, u16::MAX];
const HOME: Cell = Cell(0, 0, 0);

fn cells() -> impl Iterator<Item = Cell> {
    (BOTTOM..=TOP)
        .flat_map(|z| (-EDGE..=EDGE).flat_map(move |y| (-EDGE..=EDGE).map(move |x| Cell(x, y, z))))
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
    let world = World::new(263);
    let unique: std::collections::HashSet<_> = world.neighbors(HOME).map(|(c, _)| c).collect();
    assert_eq!(unique.len(), 8);
}

#[test]
fn every_step_can_be_walked_back() {
    for seed in SEEDS {
        let world = World::new(seed);
        for cell in cells().filter(|c| world.open(*c)) {
            for (other, _) in world.neighbors(cell) {
                assert!(world.open(other));
                assert!(
                    world.neighbors(other).any(|(back, _)| back == cell),
                    "seed {seed}: {cell:?} to {other:?} is one way"
                );
            }
        }
    }
}

#[test]
fn every_ramp_joins_two_levels() {
    for seed in SEEDS {
        let world = World::new(seed);
        let mut ramps = 0_u32;
        for cell in cells() {
            if let Some(Block::Ramp(way)) = world.block(cell) {
                ramps = ramps.saturating_add(1);
                let top = cell.offset(way, 1);
                assert_eq!(world.step(cell, way), Some(top), "seed {seed}: {cell:?}");
                assert_eq!(world.block(cell.offset((0, 0), 1)), Some(Block::Air));
            }
        }
        assert!(ramps > 20);
    }
}

#[test]
fn nothing_floats_above_an_empty_cell_unnoticed() {
    for seed in SEEDS {
        let world = World::new(seed);
        for cell in cells().filter(|c| c.2 > BOTTOM) {
            // Open air must end on a floor or a ramp, never on bare solid ground.
            if world.block(cell) == Some(Block::Air) {
                assert_ne!(world.block(cell.offset((0, 0), -1)), Some(Block::Solid));
            }
        }
    }
}

#[test]
fn spawn_has_supplies_and_a_crossing() {
    for seed in SEEDS {
        let world = World::new(seed);
        for kind in [
            Terrain::Iron,
            Terrain::Copper,
            Terrain::Coal,
            Terrain::Pine,
            Terrain::Rock,
            Terrain::River,
        ] {
            assert!(cells().any(|c| c.2 >= 0
                && c.0.abs_diff(0) <= 16
                && c.1.abs_diff(0) <= 12
                && world.block(c) == Some(Block::Floor(kind))));
        }
        let path = world.path(HOME, Cell(17, 0, 0)).unwrap_or_default();
        assert_eq!(path.len(), 17);
        assert!(
            path.iter()
                .any(|c| world.block(*c) == Some(Block::Floor(Terrain::Bridge)))
        );
        assert!(world.path(HOME, Cell(65, 0, 0)).is_none());
    }
}

#[test]
fn the_landmark_hill_and_every_cave_can_be_reached() {
    for seed in SEEDS {
        let world = World::new(seed);
        for z in (BOTTOM..=TOP).filter(|z| *z != 0) {
            let reachable = (-30..=30)
                .flat_map(|y| (-30..=30).map(move |x| Cell(x, y, z)))
                .filter(|c| world.open(*c))
                .any(|c| world.path(HOME, c).is_some());
            assert!(reachable, "seed {seed}: level {z}");
        }
    }
}

#[test]
fn routes_change_level_one_ramp_at_a_time() {
    let world = World::new(263);
    let mut last = HOME;
    let route = world.path(HOME, Cell(-14, 10, -3)).unwrap_or_default();
    assert_eq!(route.back(), Some(&Cell(-14, 10, -3)));
    for cell in route {
        assert!(world.neighbors(last).any(|(next, _)| next == cell));
        if cell.2 != last.2 {
            let low = if cell.2 < last.2 { cell } else { last };
            assert!(matches!(world.block(low), Some(Block::Ramp(_))));
        }
        last = cell;
    }
}

#[test]
fn the_ground_above_a_cave_is_separate_from_its_floor() {
    let world = World::new(263);
    let (above, below) = (Cell(0, 13, 0), Cell(0, 13, -1));
    assert!(world.open(above) && world.open(below));
    assert!(world.path(above, below).is_some_and(|p| p.len() > 4));
}

#[test]
fn arrows_walk_down_a_ramp_and_back_up() {
    let world = World::new(263);
    let mut p = Player::default();
    p.cell = Cell(0, 5, 0);
    walk(&world, &mut p, (0, 1), 6);
    assert_eq!(p.cell.0, 0);
    assert_eq!(p.cell.2, -1);
    assert!(p.cell.1 >= 8);
    walk(&world, &mut p, (0, -1), 9);
    assert_eq!(p.cell.2, 0);
    assert!(p.cell.1 <= 6);
}

#[test]
fn diagonals_never_cut_corners_and_slide_along_walls() {
    let mut world = World::new(263);
    world.set(Cell(1, 0, 0), Block::Solid);
    assert_eq!(world.step(HOME, (1, 1)), None);
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 1)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(0, 1, 0));
}

#[test]
fn a_diagonal_step_takes_longer() {
    let world = World::new(263);
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 1)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, HOME);
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(1, 1, 0));
}

#[test]
fn arrow_tap_then_continuous_walk() {
    let world = World::new(263);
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
    let world = World::new(263);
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
fn cannot_walk_into_trees_water_or_rock() {
    let world = World::new(263);
    let mut p = Player::default();
    assert!(!p.go_to(&world, Cell(-6, 0, 0)));
    walk(&world, &mut p, (-1, 0), 20);
    assert_eq!(p.cell, Cell(-4, 0, 0));
    for cell in cells() {
        if matches!(
            world.block(cell),
            Some(Block::Floor(Terrain::River) | Block::Solid | Block::Air)
        ) {
            assert!(!world.open(cell));
        }
    }
}

#[test]
fn the_mouse_finds_tiles_on_the_viewed_level() {
    let world = World::new(263);
    let pick = |level, x, y| cell_at(&world, level, (x, y), |_, _| true).map(|(cell, _)| cell);
    assert_eq!(pick(0, 3.2, 0.3), Some(Cell(3, 0, 0)));
    // The pit shows the cave floor from above, half a tile lower on screen.
    assert_eq!(pick(0, 1.0, 9.5), Some(Cell(1, 9, -1)));
    // The same column shows the surface or the cave below it.
    assert_eq!(pick(0, 0.0, 13.0), Some(Cell(0, 13, 0)));
    assert_eq!(pick(-1, 0.0, 13.5), Some(Cell(0, 13, -1)));
    // The hill is a wall at ground level and a floor from its summit.
    assert_eq!(
        cell_at(&world, 0, (-15.0, -9.5), |_, _| true),
        Some((Cell(-15, -9, 0), Block::Solid))
    );
    assert_eq!(pick(TOP, -15.0, -11.0), Some(Cell(-15, -9, TOP)));
}

#[test]
fn only_a_roof_ends_the_outdoors() {
    let world = World::new(263);
    // The start, the open pit and the summit are outdoors, unlike the cave.
    for cell in [HOME, Cell(1, 9, -1), Cell(-15, -9, TOP)] {
        assert!(world.open(cell) && world.outdoors(cell), "{cell:?}");
    }
    for cell in [Cell(0, 13, -1), Cell(-14, 10, -3)] {
        assert!(world.open(cell) && !world.outdoors(cell), "{cell:?}");
    }
}

#[test]
fn high_ground_turns_transparent_only_where_it_hides_the_player() {
    let grass = Block::Floor(Terrain::Grass);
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
    let mut world = World::new(263);
    world.set(Cell(0, 1, 0), Block::Solid);
    world.set(Cell(0, 1, 1), Block::Floor(Terrain::Grass));
    let point = (0.0, 0.2);
    let wall = cell_at(&world, TOP, point, |_, _| true).map(|(cell, _)| cell);
    assert_eq!(wall, Some(Cell(0, 1, 1)));
    let through = cell_at(&world, TOP, point, |cell, block| {
        veil(cell, block, (0.0, 0.0, 0.0)) > 0.65
    });
    assert_eq!(through.map(|(cell, _)| cell), Some(HOME));
}
