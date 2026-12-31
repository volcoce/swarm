use crate::{
    direction,
    player::Player,
    world::{Cell, Terrain, World},
};
use macroquad::prelude::KeyCode;

#[test]
fn six_reversible_neighbors_on_odd_and_even_rows() {
    for r in -3..=3 {
        let here = Cell(0, r);
        let neighbors = here.neighbors();
        let unique: std::collections::HashSet<_> = neighbors.into_iter().collect();
        assert_eq!(unique.len(), 6);
        for other in neighbors {
            assert!(other.neighbors().contains(&here));
        }
    }
}

#[test]
fn vertical_keys_keep_the_column_and_do_not_drift() {
    let home = Cell(0, 0);
    for dy in [-1, 1] {
        let next = home.step(0, dy);
        assert!(home.neighbors().contains(&next));
        assert_eq!(next.step(0, dy).0, home.0);
        assert_eq!(next.step(0, -dy), home);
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
fn spawn_has_supplies_and_a_crossing() {
    for seed in [0, 1, 7, 42, 263, 264, 701, u16::MAX] {
        let world = World::new(seed);
        assert_eq!(world.tiles.len(), 16_641);
        for kind in [
            Terrain::Iron,
            Terrain::Copper,
            Terrain::Coal,
            Terrain::Pine,
            Terrain::Rock,
            Terrain::River,
        ] {
            assert!(world.tiles.iter().any(|t| t.kind == kind
                && t.cell.0.abs_diff(0) <= 16
                && t.cell.1.abs_diff(0) <= 12));
        }
        let path = world.path(Cell(0, 0), Cell(17, 0)).unwrap_or_default();
        assert_eq!(path.len(), 17);
        assert!(path.iter().all(|c| world.open(*c)));
        assert!(
            world
                .tiles
                .iter()
                .any(|t| t.kind == Terrain::Bridge && path.contains(&t.cell))
        );
        assert!(world.path(Cell(0, 0), Cell(65, 0)).is_none());
    }
}

#[test]
fn arrow_tap_then_continuous_walk() {
    let world = World::new(263);
    let mut p = Player::default();
    p.tick(&world, 0.1, None, Some((1, 0)));
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(1, 0));
    assert!(p.path.is_empty());
    for _ in 0..6 {
        p.tick(&world, 0.1, Some((1, 0)), None);
    }
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(5, 0));
    assert_eq!(p.steps, 5);
}

#[test]
fn changing_from_click_to_keyboard_finishes_one_step_first() {
    let world = World::new(263);
    let mut p = Player::default();
    assert!(p.go_to(&world, Cell(17, 0)));
    p.tick(&world, 0.1, None, None);
    p.tick(&world, 0.1, None, Some((-1, 0)));
    assert_eq!(p.cell, Cell(1, 0));
    p.tick(&world, 0.1, None, None);
    p.tick(&world, 0.1, None, None);
    assert_eq!(p.cell, Cell(0, 0));
    assert!(p.path.is_empty());
}

#[test]
fn cannot_walk_into_trees_or_water() {
    let world = World::new(263);
    let mut p = Player::default();
    assert!(!p.go_to(&world, Cell(-6, 0)));
    for _ in 0..20 {
        p.tick(&world, 0.1, Some((-1, 0)), None);
    }
    assert_eq!(p.cell, Cell(-4, 0));
    assert!(
        world
            .tiles
            .iter()
            .filter(|t| t.kind == Terrain::River)
            .all(|t| !world.open(t.cell))
    );
}
