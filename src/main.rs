mod basin;
mod camera;
mod canopy;
mod chart;
mod controls;
mod fallen;
mod fire;
mod flora;
mod flow;
mod foliage;
mod frost;
mod ground;
mod growth;
mod hud;
mod keys;
mod lay;
mod layers;
mod loading;
mod mapgen;
mod menu;
mod moist;
mod overview;
mod picker;
mod plans;
mod plants;
mod player;
mod progress;
mod region;
mod resume;
mod save;
mod scape;
mod sheets;
mod shelf;
mod sky;
mod sun;
mod swim;
mod tide;
mod timber;
mod view;
mod welcome;
mod world;

use chart::Chart;
use controls::Controls;
use growth::{Growth, PACE};
use hud::TOLD;
use keys::{Action, Keys};
use loading::load;
use macroquad::prelude::{
    Conf, KeyCode, MouseButton, get_char_pressed, get_frame_time, is_key_down, is_key_pressed,
    is_mouse_button_down, is_mouse_button_pressed, is_quit_requested, mouse_position, mouse_wheel,
    next_frame, prevent_quit,
};
use mapgen::{Atlas, Planet};
use menu::{Choice, Menu, Over};
use overview::Overview;
use picker::{Picker, Ready, Wish};
use plans::Plan;
use player::Player;
use progress::{Progress, Step as Part};
use resume::{Journey, Resumed, resume};
use save::{Library, Save};
use shelf::Shelf;
use std::{
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    thread::JoinHandle,
};
use view::View;
use welcome::{Wanted, welcome};
use world::{Cell, Direction, Plot, World};

/// How far from the middle of the world the player goes before the ground ahead is made.
const AWAY: i16 = 176;
/// Seconds of play between two saves.
const EVERY: f32 = 60.0;
/// Seconds that a word about a save shows.
const READ: f32 = 9.0;

fn window() -> Conf {
    Conf {
        window_title: "Swarm".to_owned(),
        window_width: 1280,
        window_height: 800,
        high_dpi: true,
        platform: macroquad::miniquad::conf::Platform {
            apple_gfx_api: macroquad::miniquad::conf::AppleGfxApi::Metal,
            ..macroquad::miniquad::conf::Platform::default()
        },
        ..Conf::default()
    }
}

/// The zoom asked for with + and −. These signs have another place on each keyboard, so what is
/// typed counts, and not the key.
fn typed_zoom(typed: &[char]) -> f32 {
    typed
        .iter()
        .map(|sign| match sign {
            '+' | '=' => 1.0,
            '-' => -1.0,
            _ => 0.0,
        })
        .sum::<f32>()
        .clamp(-2.0, 2.0)
}

/// How far the wheel has turned, in notches. A Mac counts in points, ten for each notch.
fn notches() -> f32 {
    let each = if cfg!(target_os = "macos") { 0.1 } else { 1.0 };
    (mouse_wheel().1 * each).clamp(-2.0, 2.0)
}

/// What follows an option on the command line.
fn option(name: &str) -> Option<String> {
    std::env::args().skip_while(|arg| arg != name).nth(1)
}

/// The place asked for with `--area`: a tile such as `-102,126`, then a cell of its region and one
/// of its district, if any.
fn chosen_area() -> Vec<(i16, i16)> {
    let text = option("--area").unwrap_or_default();
    let numbers: Vec<i16> = text
        .split(',')
        .map_while(|number| number.trim().parse().ok())
        .collect();
    numbers
        .chunks_exact(2)
        .filter_map(|pair| Some((*pair.first()?, *pair.last()?)))
        .collect()
}

/// A different planet for each game.
fn random_seed() -> u16 {
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let [a, b, c, d] = clock.subsec_micros().to_le_bytes();
    u16::from_le_bytes([a, b]) ^ u16::from_le_bytes([d, c])
}

/// The Earth, or a planet of our own, with its map.
async fn make(seed: Option<u16>) -> (Arc<Planet>, Chart) {
    load("Creating the planet...", Progress::planet(), move |told| {
        let planet = seed.map_or_else(
            || Planet::earth(told).unwrap_or_else(|| Planet::new(0, told)),
            |seed| Planet::new(seed, told),
        );
        let chart = Chart::planet(&planet);
        told.tell(Part::Map);
        (Arc::new(planet), chart)
    })
    .await
}

/// The game at the place asked for with `--area`, if one can live there.
async fn begin(planet: &Arc<Planet>) -> Option<Ready> {
    let area = chosen_area();
    let tile = *area.first().filter(|spot| planet.habitable(**spot))?;
    let planet = Arc::clone(planet);
    let ready = load("Creating the ground...", Progress::ground(), move |told| {
        let told = Arc::clone(told);
        let atlas = Atlas::found(planet, tile, area.get(1), area.get(2), told);
        let world = World::new(&atlas);
        (atlas, world)
    });
    Some(ready.await)
}

/// The ground of a saved game, on its planet.
async fn reopen(planet: Arc<Planet>, save: Save) -> (Atlas, Resumed, Save) {
    load(
        "Opening the game...",
        Progress::whole_ground(),
        move |told| {
            let [tile, region, district] = save.start;
            let told = Arc::clone(told);
            let atlas = Atlas::found(planet, tile, Some(&region), Some(&district), told);
            let resumed = resume(&atlas, &save);
            (atlas, resumed, save)
        },
    )
    .await
}

/// New ground that is being made on the side: the plot that will be in the middle, and the others.
type Ahead = (Direction, Receiver<Vec<Arc<Plot>>>);

/// The ground being played on.
struct Game {
    atlas: Arc<Atlas>,
    ahead: Option<Ahead>,
    /// The plants of the next year, that are being worked out on the side.
    spring: Option<Receiver<Growth>>,
    world: World,
    player: Player,
    view: View,
    journey: Journey,
    /// The name of its save.
    name: String,
    /// Seconds of play in all, and since the last save.
    played: f32,
    since: f32,
    /// The save that is being written on the side.
    writing: Option<JoinHandle<bool>>,
}

impl Game {
    /// A game on ground that is already made.
    fn on((atlas, world): Ready, name: String) -> Self {
        let player = Player::at(world.start);
        let view = View::of(&world, &player);
        Self {
            journey: Journey::default(),
            name,
            played: 0.0,
            since: 0.0,
            writing: None,
            atlas: Arc::new(atlas),
            ahead: None,
            spring: None,
            world,
            player,
            view,
        }
    }

    /// A saved game that goes on. It may be the copy from before the last save.
    fn again((atlas, resumed, save): (Atlas, Resumed, Save), name: String, older: bool) -> Self {
        let Resumed {
            world,
            player,
            journey,
            changed,
        } = resumed;
        let mut view = View::of(&world, &player);
        for _ in 0..save.turns {
            view.turn_right();
        }
        view.zoom = save.zoom.clamp(0.3, 3.6);
        let word = if changed {
            Some("The world has changed since this game was saved")
        } else {
            older.then_some("The last save was damaged, this is the one before it")
        };
        view.hud.notice = word.map(|word| (word, READ));
        Self {
            player,
            view,
            journey,
            played: seconds(save.played),
            ..Self::on((atlas, world), name)
        }
    }

    /// The game as it is saved.
    fn snapshot(&self) -> Save {
        Save {
            turns: self.view.turns(),
            zoom: self.view.zoom,
            played: whole(self.played),
            ..Save::of(&self.atlas, &self.world, &self.player, &self.journey)
        }
    }

    /// Saves the game at once. Gives false if the computer refuses.
    fn keep(&mut self, library: Option<&Library>) -> bool {
        if let Some(job) = self.writing.take() {
            // Two saves must not write at the same time. This one is newer whatever became of it.
            job.join().unwrap_or(false);
        }
        self.since = 0.0;
        library.is_some_and(|library| library.put(&self.name, &self.snapshot()).is_ok())
    }

    /// Saves the game from time to time, on the side.
    fn autosave(&mut self, library: Option<&Library>, dt: f32) {
        self.played += dt;
        self.since += dt;
        if self.writing.as_ref().is_some_and(JoinHandle::is_finished) {
            let kept = self.writing.take().and_then(|job| job.join().ok());
            if kept != Some(true) {
                self.view.hud.notice = Some(("The game could not be saved", READ));
            }
        }
        if self.since < EVERY || self.writing.is_some() {
            return;
        }
        self.since = 0.0;
        if let Some(library) = library.cloned() {
            let (name, save) = (self.name.clone(), self.snapshot());
            let job = move || library.put(&name, &save).is_ok();
            self.writing = Some(std::thread::spawn(job));
        }
    }

    /// Makes the ground ahead of the player on the side, and puts it in its place once it is ready.
    fn explore(&mut self) {
        if let Some((middle, ready)) = &self.ahead {
            let middle = *middle;
            match ready.try_recv() {
                Ok(plots) => {
                    self.ahead = None;
                    self.arrive(middle, &plots);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.ahead = None,
            }
            return;
        }
        if self.spring.is_some() {
            return;
        }
        let Cell(x, y, _) = self.player.cell;
        let way = |v: i16| if v.abs() > AWAY { v.signum() } else { 0 };
        if (way(x), way(y)) == (0, 0) {
            return;
        }
        let (east, south) = self.world.middle;
        let middle = (east.saturating_add(way(x)), south.saturating_add(way(y)));
        let missing = self.world.missing(middle);
        let (send, ready) = channel();
        let atlas = Arc::clone(&self.atlas);
        let past = self.world.past();
        std::thread::spawn(move || send.send(atlas.plots(missing.into_iter(), &past)));
        self.ahead = Some((middle, ready));
    }

    /// Lets the plants grow on the side when a year has passed since the last time. The ground does
    /// not move in the meantime.
    fn grow(&mut self) {
        if let Some(ready) = &self.spring {
            match ready.try_recv() {
                Ok(grown) => {
                    self.spring = None;
                    self.world.plant(&grown);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self.spring = None,
            }
            return;
        }
        if self.ahead.is_some() || self.world.sky.years() < f32::from(self.world.years) + 1.0 {
            return;
        }
        let side = world::HIGH.saturating_sub(world::LOW).saturating_add(1);
        let mut growth = self.world.plants(world::LOW, side);
        if let Some(year) = self.world.sky.ledger(self.world.years) {
            growth.live(year);
        }
        let (send, ready) = channel();
        std::thread::spawn(move || {
            growth.step(PACE);
            send.send(growth)
        });
        self.spring = Some(ready);
    }

    /// Moves the world so that another plot lies in its middle.
    fn arrive(&mut self, middle: Direction, plots: &[Arc<Plot>]) {
        let moved = self.world.gather(&self.atlas, middle, plots);
        self.player.shift(moved);
        self.view.shift(moved);
        self.journey
            .arrive(&self.atlas, &mut self.world, self.player.cell);
        if let Some(plan) = self.view.overview.as_ref().map(Overview::plan) {
            self.view.overview = Some(Overview::of(&self.world, plan));
        }
    }

    /// Where the player is, in tiles of the planet.
    fn place(&self) -> (f32, f32) {
        let Cell(x, y, _) = self.player.cell;
        self.atlas.whereabouts(self.world.anchor.at(x, y))
    }

    /// Closes what lies over the game. Gives false if there is nothing.
    fn close(&mut self) -> bool {
        self.view.overview.take().is_some()
    }

    fn frame(&mut self, dt: f32, typed: f32, last_mouse: (f32, f32), keys: &Keys) {
        self.explore();
        self.grow();
        self.view.hud.busy = match (&self.ahead, &self.spring) {
            (Some(_), _) => "the ground ahead",
            (None, Some(_)) => "the plants of the year",
            (None, None) => "nothing",
        };
        let Self {
            world,
            player,
            view,
            ..
        } = self;
        if keys.pressed(Action::Grid) {
            view.grid = !view.grid;
        }
        if keys.pressed(Action::Around) {
            view.overview = if view.overview.is_none() {
                Some(Overview::of(world, Plan::default()))
            } else {
                None
            };
        }
        if let Some(plan) = view.overview.as_ref().map(Overview::plan) {
            if keys.pressed(Action::Next) {
                view.overview = Some(Overview::of(world, plan.next()));
            }
        }
        if keys.pressed(Action::Faster) {
            world.sky.hurry();
        }
        if keys.pressed(Action::Follow) {
            view.follow = true;
        }
        let mouse = mouse_position();
        if view.overview.is_none() {
            let wheel = notches();
            view.zoom = (view.zoom * 1.2_f32.powf(wheel + typed)).clamp(0.3, 3.6);
            if is_key_pressed(KeyCode::Key0) {
                view.zoom = 1.0;
            }
            if keys.pressed(Action::TurnLeft) {
                view.turn_left();
            }
            if keys.pressed(Action::TurnRight) {
                view.turn_right();
            }
            if keys.pressed(Action::Higher) {
                view.change_level(1);
            }
            if keys.pressed(Action::Lower) {
                view.change_level(-1);
            }
            if is_mouse_button_down(MouseButton::Right) {
                view.pan(last_mouse.0 - mouse.0, last_mouse.1 - mouse.1);
            }
            // Up means away from the eye, whatever way the camera looks.
            let way = |seen| view.facing.way_back(view.lay.way(seen));
            let held = keys.way(is_key_down).map(way);
            let pressed = keys.way(is_key_pressed).map(way);
            let pressed = pressed.map(|way| held.unwrap_or(way));
            player.runs = keys.down(Action::Run);
            if is_mouse_button_pressed(MouseButton::Left) {
                if let Some(cell) = view.pick(world, player, mouse) {
                    if player.go_to(world, cell) {
                        view.follow = true;
                    } else {
                        view.hud.blocked = 1.2;
                    }
                }
            }
            if held.is_some() || pressed.is_some() {
                view.follow = true;
            }
            world.sky.tick(dt);
            player.tick(world, dt, held, pressed);
            if let Some(why) = player.halt.take() {
                view.hud.notice = Some((why, TOLD));
            }
            view.track(world, player, dt);
            view.hud.tick(world, player, mouse, dt);
        }
        // When the time is sped up, the seasons also pass on the map, one day after the other.
        let plan = view.overview.as_ref().map(Overview::plan);
        if let Some(plan) = plan.filter(|_| world.sky.speed() > 1) {
            let day = world.sky.day();
            world.sky.tick(dt);
            if world.sky.day() != day {
                view.overview = Some(Overview::of(world, plan));
            }
        }
        view.draw(world, player, mouse, keys);
    }
}

/// Seconds of play, between the clock of the game and that of its save.
fn seconds(whole: u32) -> f32 {
    std::time::Duration::from_secs(u64::from(whole)).as_secs_f32()
}

fn whole(seconds: f32) -> u32 {
    let time = std::time::Duration::try_from_secs_f32(seconds).unwrap_or_default();
    u32::try_from(time.as_secs()).unwrap_or(u32::MAX)
}

/// What the next image needs.
enum Step {
    Go,
    Quit,
    /// A saved game, by its name.
    Open(String),
    /// Another planet, from a seed, or the Earth.
    Planet(Option<u16>),
}

/// Everything that is open.
struct App {
    planet: Arc<Planet>,
    chart: Chart,
    game: Option<Game>,
    /// The map of the planet, which lies over the game.
    picker: Option<Picker>,
    menu: Menu,
    controls: Controls,
    shelf: Shelf,
    /// Where the games are saved, if this computer has a place for them.
    library: Option<Library>,
    keys: Keys,
    /// Debugging stays on from the map to the game and back.
    debug: bool,
    smoke: bool,
    mouse: (f32, f32),
}

impl App {
    fn new(
        (planet, chart): (Arc<Planet>, Chart),
        desk: (Option<Library>, Keys),
        smoke: bool,
    ) -> Self {
        let (library, keys) = desk;
        Self {
            picker: Some(Picker::of(&planet, &chart, None)),
            game: None,
            planet,
            chart,
            menu: Menu::default(),
            controls: Controls::default(),
            shelf: Shelf::default(),
            library,
            keys,
            debug: false,
            smoke,
            mouse: mouse_position(),
        }
    }

    /// Starts to play, instead of looking at the map.
    fn enter(&mut self, game: Game) {
        self.game = Some(game);
        self.picker = None;
    }

    /// A name for a new game.
    fn name(&self) -> String {
        self.library.as_ref().map(Library::name).unwrap_or_default()
    }

    /// Saves the game if there is one. Gives false if that failed.
    fn keep(&mut self) -> bool {
        let library = self.library.as_ref();
        self.game.as_mut().is_none_or(|game| game.keep(library))
    }

    /// Leaves for good, unless the game cannot be saved.
    fn quit(&mut self) -> Step {
        if self.keep() {
            return Step::Quit;
        }
        self.controls = Controls::default();
        self.shelf = Shelf::default();
        self.menu.refuse();
        Step::Go
    }

    /// Opens the list of the other games.
    fn browse(&mut self) {
        let playing = self.game.as_ref().map(|game| game.name.as_str());
        if let Some(library) = &self.library {
            self.shelf.open(library, playing);
        }
    }

    /// Shows one image.
    fn frame(&mut self) -> Step {
        if is_quit_requested() {
            return self.quit();
        }
        let dt = get_frame_time().min(0.1);
        let typed: Vec<char> = std::iter::from_fn(get_char_pressed).collect();
        self.keys.learn(&typed);
        let typed = typed_zoom(&typed);
        if self.controls.shown() {
            self.behind();
            self.controls.steer(&mut self.keys);
            self.controls.draw(&self.keys);
            return Step::Go;
        }
        if let Some(library) = self.library.clone().filter(|_| self.shelf.shown()) {
            self.behind();
            self.shelf.draw();
            let Some(name) = self.shelf.steer(&self.keys, &library) else {
                return Step::Go;
            };
            if self.keep() {
                self.menu.close();
                return Step::Open(name);
            }
            self.menu.refuse();
            return Step::Go;
        }
        if self.keys.pressed(Action::Debug) {
            self.debug = !self.debug;
        }
        if self.menu.shown() {
            self.behind();
            return self.choose();
        }
        let step = if self.picker.is_some() {
            self.look(dt, typed)
        } else {
            self.play(dt, typed)
        };
        if self.keys.pressed(Action::Controls) {
            self.controls.open();
        }
        step
    }

    /// Goes to another planet, where no game is played yet.
    async fn change(&mut self, seed: Option<u16>) {
        (self.planet, self.chart) = make(seed).await;
        self.game = None;
        self.picker = Some(Picker::of(&self.planet, &self.chart, None));
    }

    /// Opens a saved game. The one that was played before is already saved.
    async fn open(&mut self, name: String) {
        let library = self.library.as_ref();
        let Some((save, older)) = library.and_then(|library| library.get(&name).ok()) else {
            return;
        };
        let seed = (!self.planet.real).then_some(self.planet.seed);
        if seed != save.seed {
            self.change(save.seed).await;
        }
        let ready = reopen(Arc::clone(&self.planet), save).await;
        self.enter(Game::again(ready, name, older));
    }

    /// What the menus lie over, where the time stands still.
    fn behind(&mut self) {
        if let Some(picker) = &mut self.picker {
            picker.draw(&self.planet, self.debug, &self.keys);
        } else if let Some(Game {
            world,
            player,
            view,
            ..
        }) = &self.game
        {
            view.draw(world, player, mouse_position(), &self.keys);
        }
    }

    fn choose(&mut self) -> Step {
        self.menu.draw();
        match self.menu.steer(&self.keys) {
            None => return Step::Go,
            Some(Choice::Quit | Choice::Lose) => return Step::Quit,
            Some(Choice::Leave) => return self.quit(),
            Some(Choice::Saved) => {
                self.browse();
                return Step::Go;
            }
            Some(Choice::Controls) => {
                self.controls.open();
                return Step::Go;
            }
            Some(Choice::Place) => self.leave(),
            Some(Choice::Resume | Choice::Continue | Choice::New) => {}
        }
        self.menu.close();
        Step::Go
    }

    /// Goes from the game to the map of the planet.
    fn leave(&mut self) {
        let place = self.game.as_ref().map(Game::place);
        self.picker = Some(Picker::of(&self.planet, &self.chart, place));
    }

    fn look(&mut self, dt: f32, typed: f32) -> Step {
        let Some(picker) = &mut self.picker else {
            return Step::Go;
        };
        let wheel = (notches() + typed, mouse_position());
        let wish = picker.steer(&self.planet, &self.keys, wheel, dt);
        if self.smoke {
            picker.hurry(&self.planet);
        }
        picker.draw(&self.planet, self.debug, &self.keys);
        if let Some(ready) = picker.ready() {
            let kept = self.keep();
            let mut game = Game::on(ready, self.name());
            if !kept {
                game.view.hud.notice = Some(("The game before could not be saved", READ));
            }
            self.enter(game);
            return Step::Go;
        }
        match wish {
            Some(Wish::Debug) => self.debug = false,
            Some(Wish::Back) if self.game.is_some() => self.picker = None,
            Some(Wish::Back) => {
                let library = self.library.as_ref();
                let saved = library.is_some_and(|library| !library.list().is_empty());
                self.menu.open(Over::Map { saved });
            }
            Some(wish @ (Wish::Planet | Wish::Earth)) => {
                // This leaves the game that waits, if there is one.
                if !self.keep() {
                    self.menu.refuse();
                    return Step::Go;
                }
                let next = self.planet.seed.wrapping_add(1);
                return Step::Planet(matches!(wish, Wish::Planet).then_some(next));
            }
            _ => {}
        }
        Step::Go
    }

    fn play(&mut self, dt: f32, typed: f32) -> Step {
        let Some(game) = &mut self.game else {
            return Step::Go;
        };
        game.view.hud.debug = self.debug;
        if is_key_pressed(KeyCode::Escape) && !game.close() {
            self.menu.open(Over::Game);
        }
        game.frame(dt, typed, self.mouse, &self.keys);
        if !self.smoke {
            game.autosave(self.library.as_ref(), dt);
        }
        if self.keys.pressed(Action::Planet) {
            self.leave();
        }
        if self.smoke { Step::Quit } else { Step::Go }
    }
}

/// What was asked for on the command line, or in the menu that shows first.
struct Asked {
    /// A planet to see again, or the Earth.
    seed: Option<u16>,
    real: bool,
    smoke: bool,
}

impl Asked {
    fn read() -> Self {
        let has = |name: &str| std::env::args_os().any(|arg| arg == name);
        Self {
            seed: option("--seed").and_then(|seed| seed.parse().ok()),
            real: has("--earth"),
            smoke: has("--smoke-test"),
        }
    }

    /// Whether the game starts on the map, or somewhere on it, without any question.
    fn direct(&self) -> bool {
        self.smoke || self.real || self.seed.is_some() || option("--area").is_some()
    }
}

#[macroquad::main(window)]
async fn main() {
    let asked = Asked::read();
    // The game is saved before the window closes.
    prevent_quit();
    let mut keys = Keys::load();
    let library = keys::folder().map(|folder| Library::new(folder.join("games")));
    let wanted = match &library {
        Some(library) if !asked.direct() => welcome(library, &mut keys).await,
        _ => Wanted::New,
    };
    let mut app = match wanted {
        Wanted::Quit => return,
        Wanted::Open(name) => {
            let save = library.as_ref().and_then(|library| library.get(&name).ok());
            let seed = save.map_or_else(|| Some(random_seed()), |(save, _)| save.seed);
            let mut app = App::new(make(seed).await, (library, keys), false);
            app.open(name).await;
            app
        }
        Wanted::New => {
            let seed = asked.seed.or_else(|| (!asked.real).then(random_seed));
            let mut app = App::new(make(seed).await, (library, keys), asked.smoke);
            if let Some(ready) = begin(&app.planet).await {
                app.enter(Game::on(ready, app.name()));
            }
            app
        }
    };
    loop {
        let step = app.frame();
        app.mouse = mouse_position();
        next_frame().await;
        match step {
            Step::Go => {}
            Step::Quit => break,
            Step::Open(name) => app.open(name).await,
            Step::Planet(seed) => app.change(seed).await,
        }
    }
}

#[cfg(test)]
mod tests;
