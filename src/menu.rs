//! The menu that Esc opens. The time stands still behind it.

use crate::{
    hud::{letters, panel},
    keys::{Action, Keys},
    view::{GOLD, INK, WHITE, dpi, label},
};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, draw_rectangle, is_key_pressed, is_mouse_button_pressed,
    mouse_position, screen_height, screen_width,
};

const WIDE: f32 = 300.0;
const ROW: f32 = 40.0;
const HEAD: f32 = 52.0;
const NOTE: &str = "Games are not saved yet";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Resume,
    Controls,
    Place,
    Quit,
}

impl Choice {
    const fn name(self) -> &'static str {
        match self {
            Self::Resume => "Resume",
            Self::Controls => "Controls",
            Self::Place => "Choose another place",
            Self::Quit => "Quit",
        }
    }
}

#[derive(Default)]
pub struct Menu {
    /// What can be chosen. The menu is closed when there is nothing.
    rows: Vec<Choice>,
    picked: usize,
    mouse: (f32, f32),
}

impl Menu {
    /// Opens over a game, or over the map of the planet.
    pub fn open(&mut self, playing: bool) {
        self.rows = vec![Choice::Resume];
        self.rows.push(Choice::Controls);
        if playing {
            self.rows.push(Choice::Place);
        }
        self.rows.push(Choice::Quit);
        self.picked = 0;
        self.mouse = mouse_position();
    }

    pub fn close(&mut self) {
        self.rows.clear();
    }

    pub fn shown(&self) -> bool {
        !self.rows.is_empty()
    }

    /// Left and top.
    fn corner(&self) -> (f32, f32) {
        let (wide, high) = (screen_width() / dpi(), screen_height() / dpi());
        ((wide - WIDE) * 0.5, (high - self.height()) * 0.5)
    }

    fn height(&self) -> f32 {
        let rows = f32::from(u8::try_from(self.rows.len()).unwrap_or(0));
        let note = if self.playing() { 34.0 } else { 12.0 };
        rows.mul_add(ROW, HEAD + note)
    }

    fn playing(&self) -> bool {
        self.rows.contains(&Choice::Place)
    }

    /// The row under a point of the screen.
    fn row(&self, (x, y): (f32, f32)) -> Option<usize> {
        let (left, top) = self.corner();
        let (x, y) = (x / dpi() - left, y / dpi() - top - HEAD);
        let mut tops = (0..self.rows.len()).zip((0..u8::MAX).map(|row| f32::from(row) * ROW));
        tops.find(|(_, top)| (0.0..WIDE).contains(&x) && (*top..top + ROW).contains(&y))
            .map(|(row, _)| row)
    }

    /// Reads the keys and the mouse. Gives what was chosen, if anything.
    pub fn steer(&mut self, keys: &Keys) -> Option<Choice> {
        let mouse = mouse_position();
        let under = self.row(mouse);
        if mouse != self.mouse {
            self.mouse = mouse;
            self.picked = under.unwrap_or(self.picked);
        }
        let last = self.rows.len().saturating_sub(1);
        if is_key_pressed(KeyCode::Down) || keys.pressed(Action::Down) {
            self.picked = self.picked.saturating_add(1).min(last);
        }
        if is_key_pressed(KeyCode::Up) || keys.pressed(Action::Up) {
            self.picked = self.picked.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Escape) {
            return Some(Choice::Resume);
        }
        if is_mouse_button_pressed(MouseButton::Left) {
            return self.rows.get(under?).copied();
        }
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        self.rows.get(self.picked).copied().filter(|_| enter)
    }

    pub fn draw(&self) {
        let d = dpi();
        let dim = Color::new(INK.r, INK.g, INK.b, 0.45);
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), dim);
        let (x, y) = self.corner();
        panel(x, y, WIDE, self.height());
        label("SWARM", x + 20.0, y + 33.0, GOLD);
        let mut top = y + HEAD;
        for (row, choice) in self.rows.iter().enumerate() {
            let picked = row == self.picked;
            if picked {
                let at = ((x + 8.0) * d, top * d);
                draw_rectangle(at.0, at.1, (WIDE - 16.0) * d, (ROW - 4.0) * d, GOLD);
            }
            let color = if picked { INK } else { WHITE };
            label(choice.name(), x + 20.0, top + 24.0, color);
            top += ROW;
        }
        if self.playing() {
            let inset = (WIDE - letters(NOTE)).mul_add(0.5, 11.0);
            label(NOTE, x + inset, top + 18.0, Color::from_hex(0x9d_b4_b2));
        }
    }
}
