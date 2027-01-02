//! The list of the saved games, where one is opened or thrown away.

use crate::{
    hud::{letters, panel},
    keys::{Action, Keys},
    save::{Entry, Fault, Library},
    view::{GOLD, INK, WHITE, dpi, label},
};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, draw_rectangle, is_key_pressed, is_mouse_button_pressed,
    mouse_position, mouse_wheel, screen_height, screen_width,
};
use std::time::SystemTime;

const WIDE: f32 = 560.0;
const ROW: f32 = 58.0;
const HEAD: f32 = 52.0;
const FOOT: f32 = 40.0;
/// Games shown at once.
const SHOWN: usize = 7;
const DIM: Color = Color::from_hex(0x9d_b4_b2);

#[derive(Default)]
pub struct Shelf {
    /// The games. The list is closed when there is none.
    games: Vec<Entry>,
    picked: usize,
    /// The first game on the screen.
    first: usize,
    /// Whether the next press throws the picked game away.
    sure: bool,
    mouse: (f32, f32),
}

/// How long ago something was, in words.
pub fn ago(seconds: u64) -> String {
    let (count, unit) = match seconds {
        0..60 => return "just now".to_owned(),
        60..3_600 => (seconds.div_euclid(60), "minute"),
        3_600..86_400 => (seconds.div_euclid(3_600), "hour"),
        _ => (seconds.div_euclid(86_400), "day"),
    };
    let many = if count == 1 { "" } else { "s" };
    format!("{count} {unit}{many} ago")
}

/// What the list says about a game, in two lines.
pub fn words(entry: &Entry, now: SystemTime) -> (String, String) {
    let since = now.duration_since(entry.when).unwrap_or_default();
    let since = ago(since.as_secs());
    match &entry.game {
        Ok(save) => {
            let planet = save
                .seed
                .map_or_else(|| "Earth".to_owned(), |seed| format!("Planet {seed}"));
            let minutes = save.played.div_euclid(60);
            let (hours, rest) = (minutes.div_euclid(60), minutes.rem_euclid(60));
            let played = format!("{hours} h {rest:02} played");
            (save.title.clone(), format!("{planet}, {played}, {since}"))
        }
        Err(Fault::Damaged) => ("This game is damaged".to_owned(), since),
        Err(Fault::Newer) => ("This game needs a newer version of Swarm".to_owned(), since),
    }
}

impl Shelf {
    /// Shows the games of a library, without the one that is being played.
    pub fn open(&mut self, library: &Library, except: Option<&str>) {
        let mut games = library.list();
        games.retain(|game| Some(game.name.as_str()) != except);
        *self = Self {
            games,
            mouse: mouse_position(),
            ..Self::default()
        };
    }

    pub fn shown(&self) -> bool {
        !self.games.is_empty()
    }

    /// Moves the list as little as needed to show the picked game.
    fn follow(&mut self) {
        let least = self.picked.saturating_sub(SHOWN.saturating_sub(1));
        self.first = self.first.clamp(least, self.picked);
    }

    fn rows(&self) -> impl Iterator<Item = (usize, &Entry, f32)> {
        let tops = (0..u8::MAX).map(|row| f32::from(row).mul_add(ROW, HEAD));
        let games = self.games.iter().enumerate().skip(self.first);
        let rows = games.take(SHOWN).zip(tops);
        rows.map(|((number, game), top)| (number, game, top))
    }

    fn height(&self) -> f32 {
        let rows = self.games.len().min(SHOWN);
        f32::from(u8::try_from(rows).unwrap_or(0)).mul_add(ROW, HEAD + FOOT)
    }

    /// Left and top.
    fn corner(&self) -> (f32, f32) {
        let (wide, high) = (screen_width() / dpi(), screen_height() / dpi());
        ((wide - WIDE) * 0.5, (high - self.height()) * 0.5)
    }

    fn under(&self, (x, y): (f32, f32)) -> Option<usize> {
        let (left, top) = self.corner();
        let (x, y) = (x / dpi() - left, y / dpi() - top);
        let mut rows = self.rows();
        let row = rows.find(|(_, _, at)| (*at..at + ROW).contains(&y))?;
        (0.0..WIDE).contains(&x).then_some(row.0)
    }

    /// Reads the keys and the mouse. Gives the name of the game to open, if one was chosen.
    pub fn steer(&mut self, keys: &Keys, library: &Library) -> Option<String> {
        let mouse = mouse_position();
        let under = self.under(mouse);
        let before = self.picked;
        if mouse != self.mouse {
            self.mouse = mouse;
            self.picked = under.unwrap_or(self.picked);
        }
        let wheel = mouse_wheel().1;
        let last = self.games.len().saturating_sub(1);
        if is_key_pressed(KeyCode::Down) || keys.pressed(Action::Down) || wheel < 0.0 {
            self.picked = self.picked.saturating_add(1).min(last);
        }
        if is_key_pressed(KeyCode::Up) || keys.pressed(Action::Up) || wheel > 0.0 {
            self.picked = self.picked.saturating_sub(1);
        }
        self.sure &= self.picked == before;
        self.follow();
        if is_key_pressed(KeyCode::Escape) {
            self.games.clear();
            return None;
        }
        if is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::Delete) {
            if self.sure {
                if let Some(game) = self.games.get(self.picked) {
                    library.remove(&game.name);
                    self.games.remove(self.picked);
                }
                self.picked = self.picked.min(self.games.len().saturating_sub(1));
                self.follow();
            }
            self.sure = !self.sure;
            return None;
        }
        let chosen = if is_mouse_button_pressed(MouseButton::Left) {
            under
        } else {
            let enter = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter);
            enter.then_some(self.picked)
        };
        let game = self.games.get(chosen?).filter(|game| game.game.is_ok())?;
        let name = game.name.clone();
        self.games.clear();
        Some(name)
    }

    pub fn draw(&self) {
        let d = dpi();
        let dim = Color::new(INK.r, INK.g, INK.b, 0.6);
        draw_rectangle(0.0, 0.0, screen_width(), screen_height(), dim);
        let (left, top) = self.corner();
        panel(left, top, WIDE, self.height());
        label("SAVED GAMES", left + 20.0, top + 33.0, GOLD);
        let place = format!("{} / {}", self.picked.saturating_add(1), self.games.len());
        let inset = WIDE - letters(&place);
        label(&place, left + inset, top + 33.0, DIM);
        let now = SystemTime::now();
        for (number, entry, y) in self.rows() {
            let y = top + y;
            let picked = number == self.picked;
            if picked {
                let at = ((left + 8.0) * d, y * d);
                draw_rectangle(at.0, at.1, (WIDE - 16.0) * d, (ROW - 4.0) * d, GOLD);
            }
            let (title, more) = words(entry, now);
            let (ink, faint) = match (picked, &entry.game) {
                (true, _) => (INK, INK),
                (false, Ok(_)) => (WHITE, DIM),
                (false, Err(_)) => (DIM, DIM),
            };
            label(&title, left + 20.0, y + 22.0, ink);
            label(&more, left + 20.0, y + 43.0, faint);
        }
        let (text, color) = if self.sure {
            ("Press again to delete this game for good", GOLD)
        } else {
            ("Enter  open    Backspace  delete    Esc  back", DIM)
        };
        label(text, left + 20.0, top + self.height() - 14.0, color);
    }
}
