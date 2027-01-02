//! Makes the ground around the player, plot after plot. A plot only depends on the planet, on the
//! place chosen there and on its own position, never on the way that led to it. Each one is drawn
//! with a margin that the next one draws the same way, and only its middle is kept.

use super::{
    column, fill,
    noise::Anchor,
    planet::Planet,
    scene::{AREA, DISTRICT, INNER, NEXT, PIECE, Part, Place, Scene},
};
use crate::{
    progress::{Progress, Step},
    sky::{Site, Sky, cracks},
    tide::Ledger,
    world::{Direction, PLOT, Plot, World},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock},
};

/// Cells of a district in a plot, and cells of a region from one district to the next.
const CELLS: i16 = 16;
const STRIDE: i16 = 16;
/// Tiles of the ground in a cell of a district.
const TILES: f32 = DISTRICT / AREA;
/// Cells of a district that a plot reads beyond its own, on each side of its middle.
const EDGE: i16 = 15;

/// Views that are drawn once, whoever asks first.
type Views = Mutex<HashMap<Direction, Arc<OnceLock<Arc<Scene>>>>>;

pub struct Atlas {
    planet: Arc<Planet>,
    /// The region and the district that were chosen on the map. The ground follows them.
    region: Arc<Scene>,
    home: Arc<Scene>,
    /// The chosen cell of that district.
    spot: Direction,
    regions: Views,
    districts: Views,
    /// The plot where the player starts, and the column in it.
    first: Arc<Plot>,
    start: Direction,
    /// The usual floods of the place, which its plants have grown up with.
    usual: Ledger,
    progress: Arc<Progress>,
}

/// Gives a view, and draws it if nobody has. Those that lie far away are forgotten.
fn view(views: &Views, at: Direction, make: impl FnOnce() -> Scene) -> Arc<Scene> {
    let slot = {
        // A view is put there whole, so that a thread that failed leaves nothing broken.
        let mut known = views
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        known.retain(|(x, y), _| x.abs_diff(at.0) <= 2 && y.abs_diff(at.1) <= 2);
        Arc::clone(known.entry(at).or_default())
    };
    Arc::clone(slot.get_or_init(|| Arc::new(make())))
}

/// Adds some steps to a position.
const fn along((x, y): Direction, (dx, dy): Direction, step: i16) -> Direction {
    (
        x.saturating_add(dx.saturating_mul(step)),
        y.saturating_add(dy.saturating_mul(step)),
    )
}

impl Atlas {
    /// The ground around a cell of a district.
    pub fn new(
        planet: Arc<Planet>,
        region: impl Into<Arc<Scene>>,
        home: Scene,
        spot: Direction,
        progress: Arc<Progress>,
    ) -> Self {
        progress.tell_alone(Step::Country);
        let blank = World::empty(planet.seed).cut_out((0, 0));
        let mut atlas = Self {
            planet,
            region: region.into(),
            home: Arc::new(home),
            spot,
            regions: Views::default(),
            districts: Views::default(),
            first: Arc::new(blank),
            start: (0, 0),
            usual: Ledger::default(),
            progress,
        };
        let Anchor { east, south, .. } = atlas.anchor((0, 0));
        let height = atlas.home.ground.get(spot.0, spot.1).unwrap_or(0.0);
        let base = column(height / AREA).unwrap_or(0);
        atlas.usual = Sky::usual(atlas.site((east, south)), base);
        let (plot, start) = atlas.make((0, 0), None, &[]);
        atlas.first = Arc::new(plot);
        atlas.start = start;
        atlas
    }

    /// The ground around a tile, and around a cell of its region and one of its district if they
    /// are given.
    pub fn found(
        planet: Arc<Planet>,
        tile: Direction,
        region: Option<&Direction>,
        district: Option<&Direction>,
        progress: Arc<Progress>,
    ) -> Self {
        let inside = |spot: &Direction| {
            let along = |v: i16| v.clamp(INNER.saturating_neg(), INNER);
            (along(spot.0), along(spot.1))
        };
        let wide = Scene::region(&planet, tile);
        let spot = region.map_or_else(|| wide.suggest(&planet), inside);
        let close = wide.closer(&planet, spot);
        let spot = district.map_or_else(|| close.suggest(&planet), inside);
        Self::new(planet, wide, close, spot, progress)
    }

    pub fn seed(&self) -> u16 {
        self.planet.seed
    }

    /// The seed of the planet, or none for the Earth.
    pub fn planet_seed(&self) -> Option<u16> {
        (!self.planet.real).then_some(self.planet.seed)
    }

    /// The plot that holds a column, which is counted from the middle of the planet.
    pub fn plot_at(&self, (east, south): (i32, i32)) -> Direction {
        let first = self.anchor((0, 0));
        let size = i32::from(PLOT);
        let along = |v: i32, from: i32| {
            let inside = v.saturating_sub(from).saturating_add(size.div_euclid(2));
            i16::try_from(inside.div_euclid(size)).unwrap_or(0)
        };
        (along(east, first.east), along(south, first.south))
    }

    /// The place chosen on the planet.
    pub fn place(&self) -> Place {
        Place {
            district: self.spot,
            ..self.home.place
        }
    }

    /// The column where the player starts, counted from the middle of the first plot.
    pub const fn start(&self) -> Direction {
        self.start
    }

    /// Where the middle of a plot lies on the planet, in tiles of the ground.
    pub fn anchor(&self, at: Direction) -> Anchor {
        let Anchor { east, south, seed } = self.home.anchor;
        let along = |from: i32, spot: i16, step: i16| {
            let cell = from
                .saturating_add(i32::from(spot))
                .saturating_add(i32::from(step).saturating_mul(i32::from(CELLS)));
            cell.saturating_mul(20)
        };
        Anchor {
            east: along(east, self.spot.0, at.0),
            south: along(south, self.spot.1, at.1),
            seed,
        }
    }

    /// Where a column of the ground lies, in tiles of the planet.
    pub fn whereabouts(&self, (east, south): (i32, i32)) -> (f32, f32) {
        let first = self.home.anchor;
        let cell = |v: i32, from: i32| {
            let tiles = v.saturating_sub(from.saturating_mul(20));
            // Far beyond the planet, the exact place no longer counts.
            let (cells, rest) = (tiles.div_euclid(20), tiles.rem_euclid(20));
            let rest = f32::from(i16::try_from(rest).unwrap_or(0)) / TILES;
            f32::from(i16::try_from(cells).unwrap_or(i16::MAX)) + rest
        };
        let place = (cell(east, first.east), cell(south, first.south));
        self.home.frame.place(place.0, place.1)
    }

    /// The climate of a column of the ground.
    pub fn site(&self, at: (i32, i32)) -> Site {
        let site = Site::of(&self.planet, self.whereabouts(at));
        // The closer map knows better which rock lies there.
        let first = self.home.anchor;
        let cell = |v: i32, from: i32| i16::try_from(v.div_euclid(20).saturating_sub(from));
        let near = (cell(at.0, first.east), cell(at.1, first.south));
        let rock = match near {
            (Ok(x), Ok(y)) => self.home.province.get(x, y),
            _ => None,
        };
        rock.map_or(site, |rock| Site {
            rock: cracks(rock),
            ..site
        })
    }

    /// The plots asked for, made side by side, with their plants after the past years of the game.
    pub fn plots(
        &self,
        wanted: impl Iterator<Item = Direction>,
        past: &[Ledger],
    ) -> Vec<Arc<Plot>> {
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for at in wanted {
                jobs.push(scope.spawn(move || {
                    if at == (0, 0) {
                        if past.is_empty() {
                            return Arc::clone(&self.first);
                        }
                        return Arc::new(self.make(at, None, past).0);
                    }
                    let home = along(self.start, at, PLOT.saturating_neg());
                    Arc::new(self.make(at, Some(home), past).0)
                }));
            }
            jobs.into_iter().filter_map(|job| job.join().ok()).collect()
        })
    }

    /// Makes one plot. Without a start, it looks for one.
    fn make(&self, at: Direction, start: Option<Direction>, past: &[Ledger]) -> (Plot, Direction) {
        let mut world = self.draw(at, start);
        world.grow(past);
        (world.cut_out(at), (world.start.0, world.start.1))
    }

    /// The ground of a plot, with its margins.
    pub fn draw(&self, at: Direction, start: Option<Direction>) -> World {
        let scene = self.scene(at);
        let mut world = World::empty(self.planet.seed);
        world.usual = self.usual.clone();
        fill(&mut world, &self.planet, &scene, start, &self.progress);
        world
    }

    /// The closest view of a plot, drawn from the districts that reach it.
    pub fn scene(&self, at: Direction) -> Scene {
        // The middle of the plot, in cells of a district counted from the chosen one.
        let spot = along(self.spot, at, CELLS);
        // The same, counted from the first district of the region.
        let wide = along(spot, self.home.place.region, STRIDE);
        let near = |v: i16| v.saturating_add(NEXT.div_euclid(2)).div_euclid(NEXT);
        let (i, j) = (near(wide.0), near(wide.1));
        let mut districts = Vec::new();
        let inside = |v: i16| v.abs().saturating_add(EDGE) < Part::CORE;
        if !(inside(spot.0) && inside(spot.1)) {
            let reach = NEXT.saturating_mul(3).div_euclid(4).saturating_add(EDGE);
            for dy in -1..=1_i16 {
                for dx in -1..=1_i16 {
                    let at = (i.saturating_add(dx), j.saturating_add(dy));
                    let away = along(wide, at, NEXT.saturating_neg());
                    if away.0.abs() < reach && away.1.abs() < reach {
                        districts.push((self.district(at), away));
                    }
                }
            }
        }
        let close = |v: i16| v.abs() < NEXT;
        let home = (close(spot.0) && close(spot.1)).then(|| (Arc::clone(&self.home), spot));
        // The cells are counted from the middle of the closest view.
        let reference = home.as_ref().or_else(|| {
            districts
                .iter()
                .min_by_key(|(_, (x, y))| x.unsigned_abs().max(y.unsigned_abs()))
        });
        let (first, origin) = reference.map_or((&self.home, spot), |(s, at)| (s, *at));
        let shift = |away: Direction| along(origin, away, -1);
        let mut parts = Vec::new();
        if let Some((home, away)) = &home {
            parts.push(Part {
                home: true,
                ..home.part(shift(*away))
            });
        }
        parts.extend(districts.iter().map(|(s, away)| s.part(shift(*away))));
        let place = self.place();
        first.zoomed(&self.planet, place, parts, origin)
    }

    /// One of the districts that lie side by side in the region and around it.
    fn district(&self, at: Direction) -> Arc<Scene> {
        // Districts in a region, and the region that holds this one.
        let count = PIECE.div_euclid(STRIDE);
        let near = |v: i16| v.saturating_add(count.div_euclid(2)).div_euclid(count);
        let region = (near(at.0), near(at.1));
        view(&self.districts, at, || {
            let wide = if region == (0, 0) {
                Arc::clone(&self.region)
            } else {
                view(&self.regions, region, || {
                    Scene::piece(&self.planet, self.region.place.tile, region)
                })
            };
            let inside = along(at, region, count.saturating_neg());
            wide.closer(&self.planet, along((0, 0), inside, STRIDE))
        })
    }
}
