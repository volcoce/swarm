mod chart;
mod flora;
mod flow;
mod foliage;
mod ground;
mod layers;
mod mapgen;
mod overview;
mod picker;
mod plants;
mod player;
mod region;
mod sky;
mod view;
mod world;

use macroquad::prelude::{
    Conf, KeyCode, MouseButton, clear_background, draw_text, get_frame_time, is_key_down,
    is_key_pressed, is_mouse_button_down, is_mouse_button_pressed, mouse_position, mouse_wheel,
    next_frame, screen_height, screen_width,
};
use mapgen::{Planet, Scene};
use overview::Overview;
use picker::Picker;
use player::Player;
use view::View;
use world::{Direction, World};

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

fn direction(active: impl Fn(KeyCode) -> bool) -> Option<Direction> {
    let x = i16::from(active(KeyCode::Right)).saturating_sub(i16::from(active(KeyCode::Left)));
    let y = i16::from(active(KeyCode::Down)).saturating_sub(i16::from(active(KeyCode::Up)));
    (x != 0 || y != 0).then_some((x, y))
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
fn make(seed: Option<u16>) -> Planet {
    seed.map_or_else(
        || Planet::earth().unwrap_or_else(|| Planet::new(0)),
        Planet::new,
    )
}

/// The area being played.
struct Game {
    world: World,
    player: Player,
    view: View,
}

impl Game {
    fn new(planet: &Planet, scene: &Scene) -> Self {
        let world = World::new(planet, scene);
        let player = Player::at(world.start);
        let view = View::of(&world, &player);
        Self {
            world,
            player,
            view,
        }
    }

    fn frame(&mut self, dt: f32, last_mouse: (f32, f32)) {
        let Self {
            world,
            player,
            view,
        } = self;
        if is_key_pressed(KeyCode::G) {
            view.grid = !view.grid;
        }
        if is_key_pressed(KeyCode::H) {
            view.help = !view.help;
            view.overview = None;
        }
        if is_key_pressed(KeyCode::Tab) {
            view.help = false;
            view.overview = if view.overview.is_none() {
                Some(Overview::of(world))
            } else {
                None
            };
        }
        if is_key_pressed(KeyCode::T) {
            world.sky.hurry();
        }
        if is_key_pressed(KeyCode::Space) {
            view.follow = true;
        }
        if is_key_pressed(KeyCode::Escape) {
            player.stop();
            view.help = false;
            view.overview = None;
        }
        let mouse = mouse_position();
        if !view.help && view.overview.is_none() {
            let wheel = mouse_wheel().1.clamp(-2.0, 2.0);
            let scale = f32::from(u8::from(is_key_pressed(KeyCode::Equal)))
                - f32::from(u8::from(is_key_pressed(KeyCode::Minus)));
            view.zoom = (view.zoom * 1.2_f32.powf(wheel + scale)).clamp(0.3, 3.6);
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
                        view.blocked = 1.2;
                    }
                }
            }
            if held.is_some() || pressed.is_some() {
                view.follow = true;
            }
            world.sky.tick(dt);
            player.tick(world, dt, held, pressed);
            view.track(world, player, dt);
        }
        // When the time is sped up, the seasons also pass on the map, one day after the other.
        if view.overview.is_some() && world.sky.speed() > 1 {
            let day = world.sky.day();
            world.sky.tick(dt);
            if world.sky.day() != day {
                view.overview = Some(Overview::of(world));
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
            let scene = Scene::found(&planet, *tile, area.get(1), area.get(2));
            game = Some(Game::new(&planet, &scene));
        }
        None => picker = Some(Picker::of(&planet, planet.suggest())),
    }
    let mut last_mouse = mouse_position();
    loop {
        let dt = get_frame_time().min(0.1);
        let mouse = mouse_position();
        let earth = picker.is_some() && is_key_pressed(KeyCode::E);
        if is_key_pressed(KeyCode::N) || earth {
            announce("Creating the planet...").await;
            planet = make((!earth).then(|| planet.seed.wrapping_add(1)));
            game = None;
            picker = Some(Picker::of(&planet, planet.suggest()));
        } else if let Some(choice) = &mut picker {
            let held = direction(is_key_down);
            let pressed = direction(is_key_pressed).map(|d| held.unwrap_or(d));
            choice.steer(&planet, held, pressed, dt);
            if is_key_pressed(KeyCode::V) {
                choice.turn(&planet);
            }
            if is_mouse_button_pressed(MouseButton::Left) {
                choice.click(&planet, mouse);
            }
            choice.draw(&planet, game.is_some());
            let enter = is_key_pressed(KeyCode::Enter)
                || is_key_pressed(KeyCode::KpEnter)
                || (is_mouse_button_pressed(MouseButton::Left) && choice.on_button(mouse));
            let back = is_key_pressed(KeyCode::Escape);
            if (enter || smoke) && choice.fine {
                next_frame().await;
                announce(if choice.last() {
                    "Creating the area..."
                } else {
                    "Looking closer..."
                })
                .await;
                if let Some(scene) = choice.enter(&planet) {
                    game = Some(Game::new(&planet, &scene));
                    picker = None;
                }
            } else if !(back && choice.leave(&planet))
                && game.is_some()
                && (back || is_key_pressed(KeyCode::P))
            {
                picker = None;
            }
        } else if let Some(played) = &mut game {
            played.frame(dt, last_mouse);
            if is_key_pressed(KeyCode::P) {
                picker = Some(Picker::of(&planet, played.world.place.tile));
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
