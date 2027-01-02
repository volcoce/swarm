//! The menu that Esc opens. The time stands still behind it.

use crate::{
    hud::{letters, panel},
    keys::{Action, Keys},
    save::Entry,
    shelf::words,
    view::{GOLD, INK, WHITE, dpi, label},
};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, draw_rectangle, is_key_pressed, is_mouse_button_pressed,
    mouse_position, screen_height, screen_width,
};
use std::time::SystemTime;

const WIDE: f32 = 460.0;
const ROW: f32 = 40.0;
const HEAD: f32 = 52.0;
const KEPT: &str = "The game is saved on its own";
const LOST: &str = "The game could not be saved";

/// What the menu lies over.
pub enum Over {
    /// The start, with the last game.
    Nothing {
        last: Option<Entry>,
    },
    /// The map of the planet, without a game.
    Map {
        saved: bool,
    },
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Continue,
    Resume,
    Saved,
    New,
    Controls,
    Place,
    Quit,
    /// Leaves a game, which is saved first.
    Leave,
    /// Leaves it although it could not be saved.
    Lose,
}

impl Choice {
    const fn name(self) -> &'static str {
        match self {
            Self::Continue => "Continue",
            Self::Resume => "Resume",
            Self::Saved => "Saved games",
            Self::New => "New game",
            Self::Controls => "Controls",
            Self::Place => "Choose another place",
            Self::Quit => "Quit",
            Self::Leave => "Save and quit",
            Self::Lose => "Quit without saving",
        }
    }
}

#[derive(Default)]
pub struct Menu {
    /// What can be chosen. The menu is closed when there is nothing.
    rows: Vec<Choice>,
    picked: usize,
    mouse: (f32, f32),
    /// A line below the choices.
    note: String,
}

impl Menu {
    pub fn open(&mut self, over: Over) {
        use Choice::{Continue, Controls, Leave, New, Place, Quit, Resume, Saved};
        self.note.clear();
        let rows: &[Choice] = match over {
            Over::Nothing { last: Some(last) } => {
                self.note = words(&last, SystemTime::now()).0;
                &[Continue, Saved, New, Controls, Quit]
            }
            Over::Nothing { last: None } => &[New, Saved, Controls, Quit],
            Over::Map { saved: true } => &[Resume, Saved, Controls, Quit],
            Over::Map { saved: false } => &[Resume, Controls, Quit],
            Over::Game => {
                KEPT.clone_into(&mut self.note);
                &[Resume, Controls, Saved, Place, Leave]
            }
        };
        self.rows = rows.to_vec();
        self.picked = 0;
        self.mouse = mouse_position();
    }

    /// Tells that the game could not be saved, and lets the player choose.
    pub fn refuse(&mut self) {
        self.rows = vec![Choice::Resume, Choice::Leave, Choice::Lose];
        LOST.clone_into(&mut self.note);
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
        let note = if self.note.is_empty() { 12.0 } else { 34.0 };
        rows.mul_add(ROW, HEAD + note)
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
        if !self.note.is_empty() {
            let inset = (WIDE - letters(&self.note)).mul_add(0.5, 11.0);
            label(
                &self.note,
                x + inset,
                top + 18.0,
                Color::from_hex(0x9d_b4_b2),
            );
        }
    }
}
