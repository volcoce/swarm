//! The bar that fills while something long is being made on the side.

use crate::{
    hud::letters,
    progress::Progress,
    view::{GOLD, INK, WHITE, dpi, label},
};
use macroquad::{
    miniquad::window::order_quit,
    prelude::{
        Color, clear_background, draw_rectangle, get_frame_time, is_quit_requested, next_frame,
        screen_height, screen_width,
    },
};
use std::{panic::resume_unwind, sync::Arc, thread, time::Duration};

const WIDE: f32 = 360.0;
const HIGH: f32 = 10.0;
/// How fast the bar catches up with the work, for each second.
const EAGER: f32 = 6.0;
/// The pause between two images. Without a graphics card, drawing all the time would slow the work
/// down.
pub const REST: Duration = Duration::from_millis(25);
const TRACK: Color = Color::from_hex(0x2c_46_4b);

/// A bar that glides after the work.
pub struct Bar {
    progress: Arc<Progress>,
    shown: f32,
}

impl Bar {
    pub const fn new(progress: Arc<Progress>) -> Self {
        Self {
            progress,
            shown: 0.0,
        }
    }

    /// Left, top, width and height.
    pub fn draw(&mut self, [x, y, wide, high]: [f32; 4]) {
        let d = dpi();
        let step = (get_frame_time() * EAGER).min(1.0);
        self.shown = (self.progress.share() - self.shown).mul_add(step, self.shown);
        draw_rectangle(x * d, y * d, wide * d, high * d, TRACK);
        draw_rectangle(x * d, y * d, wide * self.shown * d, high * d, GOLD);
    }
}

/// Does the work on the side, and shows how far it has come until it is done.
pub async fn load<T: Send + 'static>(
    text: &str,
    progress: Progress,
    work: impl FnOnce(&Arc<Progress>) -> T + Send + 'static,
) -> T {
    let progress = Arc::new(progress);
    let mut bar = Bar::new(Arc::clone(&progress));
    let job = thread::spawn(move || work(&progress));
    while !job.is_finished() {
        // Whatever was played before is saved by now.
        if is_quit_requested() {
            order_quit();
        }
        clear_background(INK);
        let (wide, high) = (screen_width() / dpi(), screen_height() / dpi());
        let (x, y) = ((wide - WIDE) * 0.5, high * 0.5);
        // A line of text has a margin of its own on both sides.
        let inset = (wide - letters(text)).mul_add(0.5, 11.0);
        label(text, inset, y - 16.0, WHITE);
        bar.draw([x, y, WIDE, HIGH]);
        next_frame().await;
        thread::sleep(REST);
    }
    job.join().unwrap_or_else(|panic| resume_unwind(panic))
}
