//! Takes the state of a game for its save, and makes the same game again from it.

use crate::{
    mapgen::{Atlas, disk},
    player::Player,
    region::Region,
    save::{Save, Trip},
    world::{Block, Cell, TOP, Terrain, World, around},
};

/// Columns around the player that tell whether the ground has changed.
const NEAR: i16 = 60;
/// How far to look for free ground.
const FAR: i16 = 24;

/// Where the player has been, as far as it has changed the weather.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Journey(Vec<Trip>);

/// A game that goes on.
pub struct Resumed {
    pub world: World,
    pub player: Player,
    pub journey: Journey,
    /// Whether the ground is no longer the one that was left.
    pub changed: bool,
}

impl Journey {
    /// The ground has moved along with the player, and brings its own weather.
    pub fn arrive(&mut self, atlas: &Atlas, world: &mut World, cell: Cell) {
        let trip = Trip {
            hour: world.sky.elapsed(),
            at: world.anchor.at(cell.0, cell.1),
            base: world.datum,
        };
        world.sky.travel(atlas.site(trip.at));
        // The weather only looks at its place when an hour is over.
        if self.0.last().is_some_and(|last| last.hour == trip.hour) {
            self.0.pop();
        }
        self.0.push(trip);
    }
}

impl World {
    /// A number that changes with the ground around a cell, and not with what grows or is done there.
    pub fn land(&self, Cell(x, y, _): Cell) -> u64 {
        let way = || NEAR.saturating_neg()..=NEAR;
        let all = way().flat_map(|dy| way().map(move |dx| (dx, dy)));
        all.fold(0xcbf2_9ce4_8422_2325, |sum: u64, (dx, dy)| {
            let (x, y) = (x.saturating_add(dx), y.saturating_add(dy));
            let facts = self.column(x, y).map_or([0; 3], |column| {
                let block = self.block(Cell(x, y, column.ground));
                let wet = matches!(block, Some(Block::Floor(Terrain::Water | Terrain::Ice)));
                let high = |level: i16| level.saturating_add(self.datum);
                [high(column.ground), high(column.cover), i16::from(wet)]
            });
            facts.into_iter().fold(sum, |sum, fact| {
                let [a, b] = fact.to_le_bytes();
                (sum ^ u64::from(u16::from_le_bytes([a, b]))).wrapping_mul(0x0100_0000_01b3)
            })
        })
    }

    /// The closest place to a cell where somebody can stand. On ground that has changed, only the open
    /// air counts, since a cave may have closed.
    pub fn stand(&self, cell: Cell, changed: bool) -> Cell {
        if self.open(cell) && (!changed || self.outdoors(cell)) {
            return cell;
        }
        let free = |far: f32| {
            disk(cell.0, cell.1, FAR)
                .filter(move |(_, _, away)| *away <= far)
                .filter_map(|(x, y, away)| {
                    let (top, _) = self.top(x, y, TOP)?;
                    self.open(top).then_some((away, top))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
        };
        // Most of the time, a few columns are enough.
        let found = free(3.0).or_else(|| free(f32::from(FAR)));
        found.map_or(self.start, |(_, top)| top)
    }
}

impl Save {
    /// A game as it stands, but for what only the screen knows.
    pub fn of(atlas: &Atlas, world: &World, player: &Player, journey: &Journey) -> Self {
        let Cell(x, y, level) = player.cell;
        let place = world.place;
        let region = world.region(x, y).map_or("", Region::name);
        let date = world.sky.calendar();
        // The list of games has no room for the hour.
        let (day, _) = date.rsplit_once(", ").unwrap_or((&date, ""));
        Self {
            seed: atlas.planet_seed(),
            start: [place.tile, place.region, place.district],
            hours: world.sky.elapsed(),
            part: world.sky.part(),
            years: world.years,
            at: world.anchor.at(x, y),
            level: level.saturating_add(world.datum),
            steps: player.steps,
            turns: 0,
            zoom: 1.0,
            played: 0,
            land: world.land(player.cell),
            title: format!("{region}, {day}"),
            trips: journey.0.clone(),
        }
    }
}

/// Makes the ground of a saved game again, with the weather and the plants of all its years.
pub fn resume(atlas: &Atlas, save: &Save) -> Resumed {
    let mut world = World::with(atlas, std::iter::once((0, 0)));
    for trip in &save.trips {
        world.sky.wait(trip.hour, 0.0);
        world.sky.base = trip.base;
        world.sky.travel(atlas.site(trip.at));
    }
    world.sky.wait(save.hours, save.part);
    world.years = (0..save.years)
        .find(|year| world.sky.ledger(*year).is_none())
        .unwrap_or(save.years);
    let middle = atlas.plot_at(save.at);
    let plots = atlas.plots(around(middle), &world.past());
    world.gather(atlas, middle, &plots);

    let (east, south) = world.anchor.at(0, 0);
    let along = |v: i32, from: i32| i16::try_from(v.saturating_sub(from)).unwrap_or(0);
    let cell = Cell(
        along(save.at.0, east),
        along(save.at.1, south),
        save.level.saturating_sub(world.datum),
    );
    let changed = world.land(cell) != save.land;
    let mut player = Player::at(world.stand(cell, changed));
    player.steps = save.steps;
    Resumed {
        world,
        player,
        journey: Journey(save.trips.clone()),
        changed,
    }
}
