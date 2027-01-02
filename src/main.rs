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
mod scape;
mod sheets;
mod sky;
mod sun;
mod swim;
mod tide;
mod timber;
mod view;
mod world;

use chart::Chart;
use controls::Controls;
use growth::{Growth, PACE};
use hud::TOLD;
use keys::{Action, Keys};
use lay::Lay;
use loading::load;
use macroquad::prelude::{
    Conf, KeyCode, MouseButton, get_char_pressed, get_frame_time, is_key_down, is_key_pressed,
    is_mouse_button_down, is_mouse_button_pressed, mouse_position, mouse_wheel, next_frame,
};
use mapgen::{Atlas, Planet};
use menu::{Choice, Menu};
use overview::Overview;
use picker::{Picker, Ready, Wish};
use plans::Plan;
use player::Player;
use progress::{Progress, Step as Part};
use std::sync::{
    Arc,
    mpsc::{Receiver, channel},
};
use view::View;
use world::{Cell, Direction, Plot, World};

/// How far from the middle of the world the player goes before the ground ahead is made.
const AWAY: i16 = 176;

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
async fn begin(planet: &Arc<Planet>) -> Option<Game> {
    let area = chosen_area();
    let tile = *area.first().filter(|spot| planet.habitable(**spot))?;
    let planet = Arc::clone(planet);
    let ready = load("Creating the ground...", Progress::ground(), move |told| {
        let told = Arc::clone(told);
        let atlas = Atlas::found(planet, tile, area.get(1), area.get(2), told);
        let world = World::new(&atlas);
        (atlas, world)
    });
    Some(Game::on(ready.await))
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
}

impl Game {
    /// A game on ground that is already made.
    fn on((atlas, world): Ready) -> Self {
        let player = Player::at(world.start);
        let mut view = View::of(&world, &player);
        if std::env::args_os().any(|arg| arg == "--diamond") {
            view.tip(Lay::Diamond);
        }
        Self {
            atlas: Arc::new(atlas),
            ahead: None,
            spring: None,
            world,
            player,
            view,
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
        let Cell(x, y, _) = self.player.cell;
        let place = self.world.anchor.at(x, y);
        self.world.sky.travel(self.atlas.site(place));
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
                view.turn(view.facing.left());
            }
            if keys.pressed(Action::TurnRight) {
                view.turn(view.facing.right());
            }
            if keys.pressed(Action::Corner) {
                view.tip(view.lay.other());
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

/// What the next image needs.
enum Step {
    Go,
    Quit,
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
    keys: Keys,
    /// Debugging stays on from the map to the game and back.
    debug: bool,
    smoke: bool,
    mouse: (f32, f32),
}

impl App {
    fn new((planet, chart): (Arc<Planet>, Chart), game: Option<Game>, smoke: bool) -> Self {
        Self {
            picker: game.is_none().then(|| Picker::of(&planet, &chart, None)),
            game,
            planet,
            chart,
            menu: Menu::default(),
            controls: Controls::default(),
            keys: Keys::load(),
            debug: false,
            smoke,
            mouse: mouse_position(),
        }
    }

    /// Shows one image.
    fn frame(&mut self) -> Step {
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
            Some(Choice::Quit) => return Step::Quit,
            Some(Choice::Controls) => {
                self.controls.open();
                return Step::Go;
            }
            Some(Choice::Place) => self.leave(),
            Some(Choice::Resume) => {}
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
            self.game = Some(Game::on(ready));
            self.picker = None;
            return Step::Go;
        }
        match wish {
            Some(Wish::Debug) => self.debug = false,
            Some(Wish::Back) if self.game.is_some() => self.picker = None,
            Some(Wish::Back) => self.menu.open(false),
            Some(Wish::Planet) => return Step::Planet(Some(self.planet.seed.wrapping_add(1))),
            Some(Wish::Earth) => return Step::Planet(None),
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
            self.menu.open(true);
        }
        game.frame(dt, typed, self.mouse, &self.keys);
        if self.keys.pressed(Action::Planet) {
            self.leave();
        }
        if self.smoke { Step::Quit } else { Step::Go }
    }
}

#[macroquad::main(window)]
async fn main() {
    let smoke = std::env::args_os().any(|arg| arg == "--smoke-test");
    let seed = option("--seed").and_then(|seed| seed.parse().ok());
    let real = std::env::args_os().any(|arg| arg == "--earth");
    let made = make(seed.or_else(|| (!real).then(random_seed))).await;
    let game = begin(&made.0).await;
    let mut app = App::new(made, game, smoke);
    loop {
        let step = app.frame();
        app.mouse = mouse_position();
        next_frame().await;
        match step {
            Step::Go => {}
            Step::Quit => break,
            Step::Planet(seed) => {
                (app.planet, app.chart) = make(seed).await;
                app.game = None;
                app.picker = Some(Picker::of(&app.planet, &app.chart, None));
            }
        }
    }
}

#[cfg(test)]
mod tests;
