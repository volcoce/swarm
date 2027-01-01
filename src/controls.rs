//! The list of the keys, where each one can be changed.

use crate::{
    hud::{letters, panel},
    keys::{Action, Keys, pressed_now},
    view::{GOLD, INK, WHITE, dpi, label},
};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, draw_rectangle, is_key_pressed, is_mouse_button_pressed,
    mouse_position, screen_height, screen_width,
};

const WIDE: f32 = 840.0;
const HIGH: f32 = 560.0;
/// Width of one of the two lists, and of the key in it.
const LIST: f32 = 390.0;
const KEY: f32 = 120.0;
const ROW: f32 = 31.0;
const TOP: f32 = 54.0;
const DIM: Color = Color::from_hex(0x9d_b4_b2);

/// Each list with its titles.
const LEFT: [(&str, &[Action]); 2] = [
    (
        "MOVE",
        &[
            Action::Up,
            Action::Left,
            Action::Down,
            Action::Right,
            Action::Run,
        ],
    ),
    (
        "CAMERA",
        &[
            Action::TurnLeft,
            Action::TurnRight,
            Action::Higher,
            Action::Lower,
            Action::Follow,
        ],
    ),
];
const RIGHT: [(&str, &[Action]); 3] = [
    (
        "SCREENS",
        &[
            Action::Around,
            Action::Planet,
            Action::Next,
            Action::Controls,
        ],
    ),
    ("DEBUG", &[Action::Debug, Action::Faster, Action::Grid]),
    (
        "ON THE PLANET",
        &[Action::Random, Action::NewPlanet, Action::Earth],
    ),
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Line {
    Key(Action),
    Reset,
    Close,
}

#[derive(Default)]
pub struct Controls {
    open: bool,
    /// The line that the next Enter or click would change.
    picked: usize,
    /// The action that waits for its new key.
    waits: Option<Action>,
    note: String,
    mouse: (f32, f32),
}

/// The lines with their place in the panel: left, top and width. Titles are apart.
fn lines() -> Vec<(Line, [f32; 3])> {
    let mut lines = Vec::new();
    for (x, list) in [(24.0, LEFT.as_slice()), (WIDE - LIST - 24.0, &RIGHT)] {
        let mut y = TOP;
        for (_, actions) in list {
            y += ROW;
            for action in *actions {
                lines.push((Line::Key(*action), [x, y, LIST]));
                y += ROW;
            }
        }
    }
    let y = HIGH - 48.0;
    lines.push((Line::Reset, [24.0, y, 190.0]));
    lines.push((Line::Close, [WIDE - 24.0 - 120.0, y, 120.0]));
    lines
}

fn corner() -> (f32, f32) {
    let (wide, high) = (screen_width() / dpi(), screen_height() / dpi());
    ((wide - WIDE) * 0.5, (high - HIGH) * 0.5)
}

impl Controls {
    pub fn open(&mut self) {
        *self = Self {
            open: true,
            mouse: mouse_position(),
            ..Self::default()
        };
    }

    pub const fn shown(&self) -> bool {
        self.open
    }

    /// The line under a point of the screen.
    fn under(&self, (x, y): (f32, f32)) -> Option<usize> {
        let (left, top) = corner();
        let (x, y) = (x / dpi() - left, y / dpi() - top);
        lines().iter().position(|(_, [u, v, wide])| {
            self.open && (*u..u + wide).contains(&x) && (*v..v + ROW).contains(&y)
        })
    }

    /// Reads the keys and the mouse.
    pub fn steer(&mut self, keys: &mut Keys) {
        if let Some(action) = self.waits {
            self.listen(keys, action);
            return;
        }
        let mouse = mouse_position();
        let under = self.under(mouse);
        if mouse != self.mouse {
            self.mouse = mouse;
            self.picked = under.unwrap_or(self.picked);
        }
        let lines = lines();
        let last = lines.len().saturating_sub(1);
        if is_key_pressed(KeyCode::Down) || keys.pressed(Action::Down) {
            self.picked = self.picked.saturating_add(1).min(last);
        }
        if is_key_pressed(KeyCode::Up) || keys.pressed(Action::Up) {
            self.picked = self.picked.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Escape) || keys.pressed(Action::Controls) {
            self.open = false;
            return;
        }
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
        let line = if clicked {
            under
        } else {
            enter.then_some(self.picked)
        };
        let Some((line, _)) = line.and_then(|line| lines.get(line)) else {
            return;
        };
        self.note.clear();
        match line {
            Line::Key(action) => self.waits = Some(*action),
            Line::Reset => {
                keys.reset();
                "All the keys are back to the first ones".clone_into(&mut self.note);
                self.keep(keys);
            }
            Line::Close => self.open = false,
        }
    }

    /// Waits for the new key of an action. Esc or a click leaves the old one.
    fn listen(&mut self, keys: &mut Keys, action: Action) {
        if is_key_pressed(KeyCode::Escape) || is_mouse_button_pressed(MouseButton::Left) {
            self.waits = None;
            return;
        }
        let Some(key) = pressed_now() else {
            return;
        };
        self.waits = None;
        self.note = keys.bind(action, key).map_or_else(String::new, |other| {
            if keys.key(other).is_some() {
                format!("\"{}\" now has {}", other.name(), keys.name(other))
            } else {
                format!("\"{}\" has no key any more", other.name())
            }
        });
        self.keep(keys);
    }

    fn keep(&mut self, keys: &Keys) {
        if !keys.save() {
            "The keys could not be saved for the next games".clone_into(&mut self.note);
        }
    }

    pub fn draw(&self, keys: &Keys) {
        let d = dpi();
        let dim = Color::new(INK.r, INK.g, INK.b, 0.6);
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), dim);
        let (left, top) = corner();
        panel(left, top, WIDE, HIGH);
        label("CONTROLS", left + 36.0, top + 32.0, GOLD);
        let help = "Click on a key to change it";
        let inset = WIDE - letters(help) - 12.0;
        label(help, left + inset, top + 32.0, DIM);
        for (x, list) in [(24.0, LEFT.as_slice()), (WIDE - LIST - 24.0, &RIGHT)] {
            let mut y = TOP;
            for (title, actions) in list {
                label(title, left + x + 12.0, top + y + 21.0, DIM);
                y = f32::from(u8::try_from(actions.len()).unwrap_or(0)).mul_add(ROW, y + ROW);
            }
        }
        for (number, (line, [x, y, wide])) in lines().into_iter().enumerate() {
            let (x, y) = (left + x, top + y);
            let picked = number == self.picked;
            if picked {
                let back = Color::new(1.0, 1.0, 1.0, 0.1);
                draw_rectangle(x * d, y * d, wide * d, (ROW - 2.0) * d, back);
            }
            let ink = if picked { GOLD } else { WHITE };
            match line {
                Line::Key(action) => {
                    label(action.name(), x + 12.0, y + 20.0, ink);
                    self.cap(keys, action, (x + wide - KEY, y));
                }
                Line::Reset => label("Back to default", x + 12.0, y + 20.0, ink),
                Line::Close => label("Close", x + 12.0, y + 20.0, ink),
            }
        }
        let text = "Click  walk there    Scroll, + or -  zoom    Right drag  look around";
        label(text, left + 36.0, top + HIGH - 86.0, DIM);
        label(&self.note, left + 230.0, top + HIGH - 28.0, GOLD);
    }

    /// The key of an action.
    fn cap(&self, keys: &Keys, action: Action, (x, y): (f32, f32)) {
        let d = dpi();
        let waits = self.waits == Some(action);
        let (back, ink) = if waits {
            (GOLD, INK)
        } else {
            (Color::from_hex(0x2c_46_4b), WHITE)
        };
        draw_rectangle(x * d, (y + 2.0) * d, (KEY - 4.0) * d, (ROW - 6.0) * d, back);
        let text = if waits {
            "Press a key"
        } else {
            keys.name(action)
        };
        let inset = (KEY - 4.0 - letters(text)).mul_add(0.5, 11.0);
        label(text, x + inset, y + 20.0, ink);
    }
}
