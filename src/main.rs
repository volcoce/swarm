mod basin;
mod camera;
mod canopy;
mod chart;
mod flora;
mod flow;
mod foliage;
mod ground;
mod growth;
mod hud;
mod layers;
mod mapgen;
mod menu;
mod overview;
mod picker;
mod plans;
mod plants;
mod player;
mod region;
mod sheets;
mod sky;
mod timber;
mod view;
mod world;

use growth::{Growth, PACE};
use macroquad::prelude::{
    Conf, KeyCode, MouseButton, clear_background, draw_text, get_char_pressed, get_frame_time,
    is_key_down, is_key_pressed, is_mouse_button_down, is_mouse_button_pressed, mouse_position,
    mouse_wheel, next_frame, screen_height, screen_width,
};
use mapgen::{Atlas, Planet};
use menu::{Choice, Menu};
use overview::Overview;
use picker::{Picker, Ready, Wish};
use plans::Plan;
use player::Player;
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

/// The way asked for with the arrows or the letters. A Mac names a key after its place on a QWERTY
/// keyboard, so that W, A, S and D are Z, Q, S and D on an AZERTY one.
fn direction(active: impl Fn(KeyCode) -> bool) -> Option<Direction> {
    let either = |arrow, letter| i16::from(active(arrow) || active(letter));
    let x = either(KeyCode::Right, KeyCode::D).saturating_sub(either(KeyCode::Left, KeyCode::A));
    let y = either(KeyCode::Down, KeyCode::S).saturating_sub(either(KeyCode::Up, KeyCode::W));
    (x != 0 || y != 0).then_some((x, y))
}

/// The zoom asked for with + and −. These signs have another place on each keyboard, so what is
/// typed counts, and not the key.
fn typed_zoom() -> f32 {
    std::iter::from_fn(get_char_pressed)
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

/// Shows a line of text while something long is being made.
async fn announce(text: &str) {
    clear_background(view::INK);
    draw_text(
        text,
        screen_width().mul_add(0.5, -110.0 * view::dpi()),
        screen_height() * 0.5,
        24.0 * view::dpi(),
        view::WHITE,
    );
    next_frame().await;
}

/// A different planet for each game.
fn random_seed() -> u16 {
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let [a, b, c, d] = clock.subsec_micros().to_le_bytes();
    u16::from_le_bytes([a, b]) ^ u16::from_le_bytes([d, c])
}

/// The Earth, or a planet of our own.
fn make(seed: Option<u16>) -> Arc<Planet> {
    Arc::new(seed.map_or_else(
        || Planet::earth().unwrap_or_else(|| Planet::new(0)),
        Planet::new,
    ))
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
    fn new(atlas: Atlas) -> Self {
        let world = World::new(&atlas);
        Self::on((atlas, world))
    }

    /// A game on ground that is already made.
    fn on((atlas, world): Ready) -> Self {
        let player = Player::at(world.start);
        let view = View::of(&world, &player);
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
        let years = self.world.years;
        std::thread::spawn(move || send.send(atlas.plots(missing.into_iter(), years)));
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
        let help = std::mem::take(&mut self.view.hud.help);
        self.view.overview.take().is_some() || help
    }

    fn frame(&mut self, dt: f32, typed: f32, last_mouse: (f32, f32)) {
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
        if is_key_pressed(KeyCode::G) {
            view.grid = !view.grid;
        }
        if is_key_pressed(KeyCode::H) {
            view.hud.help = !view.hud.help;
            view.overview = None;
        }
        if is_key_pressed(KeyCode::Tab) {
            view.hud.help = false;
            view.overview = if view.overview.is_none() {
                Some(Overview::of(world, Plan::default()))
            } else {
                None
            };
        }
        if let Some(plan) = view.overview.as_ref().map(Overview::plan) {
            if is_key_pressed(KeyCode::V) {
                view.overview = Some(Overview::of(world, plan.next()));
            }
        }
        if is_key_pressed(KeyCode::T) {
            world.sky.hurry();
        }
        if is_key_pressed(KeyCode::Space) {
            view.follow = true;
        }
        let mouse = mouse_position();
        if !view.hud.help && view.overview.is_none() {
            let wheel = notches();
            view.zoom = (view.zoom * 1.2_f32.powf(wheel + typed)).clamp(0.3, 3.6);
            if is_key_pressed(KeyCode::Key0) {
                view.zoom = 1.0;
            }
            // R and F sit in the same place on QWERTY and AZERTY keyboards.
            if is_key_pressed(KeyCode::R) || is_key_pressed(KeyCode::PageUp) {
                view.change_level(1);
            }
            if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::PageDown) {
                view.change_level(-1);
            }
            if is_mouse_button_down(MouseButton::Right) {
                view.pan(last_mouse.0 - mouse.0, last_mouse.1 - mouse.1);
            }
            let held = direction(is_key_down);
            let pressed = direction(is_key_pressed).map(|d| held.unwrap_or(d));
            if is_mouse_button_pressed(MouseButton::Left) {
                if let Some((cell, _)) = view.pick(world, player, mouse) {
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
        view.draw(world, player, mouse);
    }
}

#[macroquad::main(window)]
async fn main() {
    let smoke = std::env::args_os().any(|arg| arg == "--smoke-test");
    announce("Creating the planet...").await;
    let seed = option("--seed").and_then(|seed| seed.parse().ok());
    let real = std::env::args_os().any(|arg| arg == "--earth");
    let mut planet = make(seed.or_else(|| (!real).then(random_seed)));
    let mut game = None;
    let mut picker = None;
    let area = chosen_area();
    match area.first().filter(|spot| planet.habitable(**spot)) {
        Some(tile) => {
            let planet = Arc::clone(&planet);
            let atlas = Atlas::found(planet, *tile, area.get(1), area.get(2));
            game = Some(Game::new(atlas));
        }
        None => picker = Some(Picker::of(&planet, None)),
    }
    let mut last_mouse = mouse_position();
    // Debugging stays on from the map to the game and back.
    let mut debug = false;
    let mut menu = Menu::default();
    loop {
        let dt = get_frame_time().min(0.1);
        let mouse = mouse_position();
        let typed = typed_zoom();
        if is_key_pressed(KeyCode::I) || is_key_pressed(KeyCode::F3) {
            debug = !debug;
        }
        if menu.shown() {
            if let Some(choice) = &mut picker {
                choice.draw(&planet, debug);
            } else if let Some(played) = &game {
                played.view.draw(&played.world, &played.player, mouse);
            }
            menu.draw();
            if let Some(choice) = menu.steer() {
                menu.close();
                match (choice, &mut game) {
                    (Choice::Quit, _) => break,
                    (Choice::Controls, Some(played)) => played.view.hud.help = true,
                    (Choice::Place, Some(played)) => {
                        picker = Some(Picker::of(&planet, Some(played.place())));
                    }
                    _ => {}
                }
            }
        } else if let Some(choice) = &mut picker {
            let held = direction(is_key_down);
            let wheel = (notches() + typed, mouse);
            let wish = choice.steer(&planet, held, wheel, dt);
            if smoke {
                choice.hurry(&planet);
            }
            choice.draw(&planet, debug);
            if let Some(ready) = choice.ready() {
                game = Some(Game::on(ready));
                picker = None;
            } else {
                match wish {
                    Some(Wish::Debug) => debug = false,
                    Some(Wish::Back) if game.is_some() => picker = None,
                    Some(Wish::Back) => menu.open(false),
                    Some(wish @ (Wish::Planet | Wish::Earth)) => {
                        next_frame().await;
                        announce("Creating the planet...").await;
                        let next = planet.seed.wrapping_add(1);
                        planet = make((wish == Wish::Planet).then_some(next));
                        game = None;
                        picker = Some(Picker::of(&planet, None));
                    }
                    _ => {}
                }
            }
        } else if let Some(played) = &mut game {
            played.view.hud.debug = debug;
            if is_key_pressed(KeyCode::Escape) && !played.close() {
                menu.open(true);
            }
            played.frame(dt, typed, last_mouse);
            if is_key_pressed(KeyCode::P) {
                picker = Some(Picker::of(&planet, Some(played.place())));
            }
            if smoke {
                next_frame().await;
                break;
            }
        }
        last_mouse = mouse;
        next_frame().await;
    }
}

#[cfg(test)]
mod tests;
