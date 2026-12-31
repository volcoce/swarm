mod mapgen;
mod overview;
mod player;
mod view;
mod world;

use macroquad::prelude::{
    Conf, KeyCode, MouseButton, draw_text, get_frame_time, is_key_down, is_key_pressed,
    is_mouse_button_down, is_mouse_button_pressed, mouse_position, mouse_wheel, next_frame,
    screen_height, screen_width,
};
use overview::Overview;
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

/// The map asked for with `--seed`, to play the same one again.
fn chosen_seed() -> Option<u16> {
    std::env::args()
        .skip_while(|arg| arg != "--seed")
        .nth(1)?
        .parse()
        .ok()
}

/// A different map for each game.
fn random_seed() -> u16 {
    let clock = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let [a, b, c, d] = clock.subsec_micros().to_le_bytes();
    u16::from_le_bytes([a, b]) ^ u16::from_le_bytes([d, c])
}

#[macroquad::main(window)]
async fn main() {
    draw_text(
        "Creating the world...",
        screen_width().mul_add(0.5, -90.0),
        screen_height() * 0.5,
        24.0,
        view::WHITE,
    );
    next_frame().await;
    let mut world = World::new(chosen_seed().unwrap_or_else(random_seed));
    let mut player = Player::at(world.start);
    let mut view = View::of(&world, &player);
    let smoke = std::env::args_os().any(|arg| arg == "--smoke-test");
    let mut last_mouse = mouse_position();
    loop {
        let dt = get_frame_time().min(0.1);
        if is_key_pressed(KeyCode::N) {
            world = World::new(world.seed.wrapping_add(1));
            player = Player::at(world.start);
            view = View::of(&world, &player);
        }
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
                Some(Overview::of(&world))
            } else {
                None
            };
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
            view.zoom = (view.zoom * 1.2_f32.powf(wheel + scale)).clamp(0.42, 3.6);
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
                if let Some((cell, _)) = view.pick(&world, &player, mouse) {
                    if player.go_to(&world, cell) {
                        view.follow = true;
                    } else {
                        view.blocked = 1.2;
                    }
                }
            }
            if held.is_some() || pressed.is_some() {
                view.follow = true;
            }
            player.tick(&world, dt, held, pressed);
            view.track(&world, &player, dt);
        }
        last_mouse = mouse;
        view.draw(&world, &player, mouse);
        next_frame().await;
        if smoke {
            break;
        }
    }
}

#[cfg(test)]
mod tests;
