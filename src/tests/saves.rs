//! Games that are saved and taken up again.

use super::*;
use crate::{
    resume::{Journey, Resumed, resume},
    save::{Entry, FORMAT, Fault, Library, Save, Trip, seal},
    shelf::{ago, words},
    sky::Band,
};

/// A game with something in every field.
fn known() -> Save {
    Save {
        seed: Some(263),
        start: [(102, 114), (-200, 110), (-120, -10)],
        hours: 5_000,
        part: 0.123_456_79,
        years: 2,
        at: (-1_234_567, 7_654_321),
        level: 41,
        steps: 98_765,
        turns: 3,
        zoom: 1.728,
        played: 3_725,
        land: u64::MAX,
        title: "Temperate forest = Year 1".to_owned(),
        trips: vec![
            Trip {
                hour: 12,
                at: (-1_234_000, 7_654_000),
                base: -10,
            },
            Trip {
                hour: 400,
                at: (-1_234_320, 7_654_000),
                base: 20,
            },
        ],
    }
}

/// An empty folder of its own for a test.
fn library(name: &str) -> Library {
    let folder = std::env::temp_dir().join(format!("swarm-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&folder).unwrap_or_default();
    Library::new(folder)
}

#[test]
fn a_saved_game_is_read_back_whole() {
    let save = known();
    assert_eq!(Save::read(&save.write()), Ok(save));
    let earth = Save {
        seed: None,
        trips: Vec::new(),
        ..known()
    };
    assert_eq!(Save::read(&earth.write()), Ok(earth));
}

#[test]
fn a_damaged_save_is_noticed() {
    let text = known().write();
    for cut in [0, 10, text.len() / 2, text.len().saturating_sub(2)] {
        let part: String = text.chars().take(cut).collect();
        assert_eq!(Save::read(&part), Err(Fault::Damaged), "{cut}");
    }
    let other = text.replace("level = 41", "level = 42");
    assert_ne!(other, text);
    assert_eq!(Save::read(&other), Err(Fault::Damaged));
}

/// Later versions may write more. What an older game does not know is left aside, unless the file
/// says that the older game could not understand it.
#[test]
fn saves_of_other_versions_are_told_apart() {
    let more = seal(FORMAT, &format!("{}cut = 12 -40 3\n", known().body()));
    assert_eq!(Save::read(&more), Ok(known()));
    let newer = seal(FORMAT.saturating_add(1), "anything");
    assert_eq!(Save::read(&newer), Err(Fault::Newer));
}

#[test]
fn a_library_keeps_games_apart_and_the_copy_before() {
    let library = library("library");
    assert!(library.list().is_empty());
    let (first, second) = (
        known(),
        Save {
            steps: 1,
            ..known()
        },
    );
    assert!(library.put("1", &first).is_ok());
    assert!(library.put("2", &second).is_ok());
    assert_eq!(library.list().len(), 2);
    assert_eq!(library.get("1"), Ok((first.clone(), false)));
    // The computer stopped while it wrote over the first one.
    let later = Save {
        steps: 2,
        ..known()
    };
    assert!(library.put("1", &later).is_ok());
    assert_eq!(library.get("1"), Ok((later, false)));
    assert!(std::fs::write(library.file("1"), "Swarm").is_ok());
    assert_eq!(library.get("1"), Ok((first.clone(), true)));
    // The damaged file does not replace the good copy.
    assert!(library.put("1", &second).is_ok());
    assert!(std::fs::remove_file(library.file("1")).is_ok());
    assert_eq!(library.get("1"), Ok((first, true)));
    library.remove("1");
    assert_eq!(library.get("1"), Err(Fault::Damaged));
    assert_eq!(library.list().len(), 1);
}

/// A game that could not be written leaves the last one as it was.
#[test]
fn a_game_that_cannot_be_written_is_told() {
    let library = library("refused");
    assert!(library.put("1", &known()).is_ok());
    let blocked = Library::new(library.file("1"));
    assert!(blocked.put("2", &known()).is_err());
    assert_eq!(library.get("1"), Ok((known(), false)));
}

/// Walks away from the start over more than a year, as the game does, then saves and goes on.
#[test]
fn a_game_goes_on_where_it_was_left() {
    let Some((planet, _)) = pairs().get(3) else {
        return;
    };
    let found = || {
        let tile = planet.suggest();
        Arc::new(Atlas::found(
            Arc::clone(planet),
            tile,
            None,
            None,
            Arc::default(),
        ))
    };
    let atlas = found();
    let mut world = World::new(&atlas);
    let mut journey = Journey::default();
    let mut player = Player::at(world.start);
    let hours = |world: &mut World, count: u16| {
        for _ in 0..count {
            world.sky.tick(50.0);
        }
    };
    hours(&mut world, 500);
    let plots = atlas.plots(world.missing((1, 0)).into_iter(), &world.past());
    player.shift(world.gather(&atlas, (1, 0), &plots));
    player.cell = world.stand(Cell(0, 0, 0), false);
    journey.arrive(&atlas, &mut world, player.cell);
    hours(&mut world, 1_900);
    world.sky.tick(20.0);
    let side = HIGH.saturating_sub(LOW).saturating_add(1);
    let mut growth = world.plants(LOW, side);
    if let Some(year) = world.sky.ledger(0) {
        growth.live(year);
    }
    growth.step(PACE);
    world.plant(&growth);
    player.cell = world.stand(player.cell, false);
    player.steps = 77;
    let save = Save::of(&atlas, &world, &player, &journey);

    assert_eq!(Save::read(&save.write()), Ok(save.clone()));
    let Resumed {
        world: mut later,
        player: twin,
        journey: trips,
        changed,
    } = resume(&found(), &save);
    assert!(!changed);
    assert_eq!((twin.cell, twin.steps), (player.cell, 77));
    assert_eq!(
        (later.middle, later.start, later.years),
        (world.middle, world.start, world.years)
    );
    assert_eq!(later.sky.calendar(), world.sky.calendar());
    assert_eq!(later.rung(twin.cell.2), world.rung(player.cell.2));
    assert_eq!(trips, journey);
    let near = || {
        let Cell(x, y, _) = player.cell;
        columns().filter(move |(u, v)| u.abs_diff(x).max(v.abs_diff(y)) <= 100)
    };
    for (x, y) in near() {
        assert_eq!(world.life(x, y), later.life(x, y), "{x}, {y}");
    }
    // The weather goes on as it would have without the break.
    hours(&mut world, 300);
    hours(&mut later, 300);
    let sky = |world: &World| {
        let Band {
            snow, mild, green, ..
        } = world.band(player.cell);
        let all = [
            snow,
            mild,
            green,
            world.sky.table(),
            world.sky.shower(),
            world.sky.years(),
        ];
        all.map(f32::to_bits)
    };
    assert_eq!(sky(&world), sky(&later));
}

/// The rules that make the world may change between two versions of the game.
#[test]
fn a_game_on_changed_ground_says_so_and_finds_firm_ground() {
    let Some((planet, known)) = pairs().get(3) else {
        return;
    };
    let atlas = Arc::new(Atlas::found(
        Arc::clone(planet),
        planet.suggest(),
        None,
        None,
        Arc::default(),
    ));
    let player = Player::at(known.start);
    let save = Save::of(&atlas, known, &player, &Journey::default());
    let moved = Save {
        land: save.land ^ 1,
        level: save.level.saturating_add(90),
        ..save
    };
    let Resumed {
        world,
        player,
        changed,
        ..
    } = resume(&atlas, &moved);
    assert!(changed);
    assert!(world.open(player.cell) && world.outdoors(player.cell));
    let Cell(x, y, level) = known.start;
    assert_eq!((player.cell.0, player.cell.1), (x, y));
    // Under the ground, a cave may have closed around the player.
    let below = Cell(x, y, level.saturating_sub(30));
    assert_eq!(world.stand(below, true), player.cell);
}

#[test]
fn the_list_of_games_tells_them_apart() {
    let when = std::time::UNIX_EPOCH;
    let now = when + std::time::Duration::from_secs(7_300);
    let entry = |game| Entry {
        name: "1".to_owned(),
        game,
        when,
    };
    let (title, more) = words(&entry(Ok(known())), now);
    assert_eq!(title, known().title);
    assert_eq!(more, "Planet 263, 1 h 02 played, 2 hours ago");
    assert_ne!(
        words(&entry(Err(Fault::Damaged)), now).0,
        words(&entry(Err(Fault::Newer)), now).0
    );
    let long = [0, 61, 3_599, 86_400, 172_800].map(ago);
    let words = [
        "just now",
        "1 minute ago",
        "59 minutes ago",
        "1 day ago",
        "2 days ago",
    ];
    assert_eq!(long, words);
}

#[test]
fn the_turns_of_the_camera_are_counted() {
    let mut view = View::default();
    for turns in (0..8).chain([0]) {
        assert_eq!(view.turns(), turns);
        view.turn_right();
    }
}
