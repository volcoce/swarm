//! The keys of the player: which one does what, their names on this keyboard, and the file that keeps
//! them from one game to the next.

use crate::world::Direction;
use macroquad::prelude::{KeyCode, get_keys_pressed, is_key_down, is_key_pressed};
use std::path::PathBuf;

/// Macs and Windows name a key after its place on a QWERTY keyboard. Linux names it after its letter.
const PLACES: bool = !cfg!(target_os = "linux");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Up,
    Left,
    Down,
    Right,
    Run,
    TurnLeft,
    TurnRight,
    Higher,
    Lower,
    Follow,
    Around,
    Planet,
    Next,
    Controls,
    Debug,
    Faster,
    Grid,
    Corner,
    Random,
    NewPlanet,
    Earth,
}

/// Where a key means something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Everywhere,
    Game,
    Map,
}

impl Action {
    pub const ALL: [Self; 21] = [
        Self::Up,
        Self::Left,
        Self::Down,
        Self::Right,
        Self::Run,
        Self::TurnLeft,
        Self::TurnRight,
        Self::Higher,
        Self::Lower,
        Self::Follow,
        Self::Around,
        Self::Planet,
        Self::Next,
        Self::Controls,
        Self::Debug,
        Self::Faster,
        Self::Grid,
        Self::Corner,
        Self::Random,
        Self::NewPlanet,
        Self::Earth,
    ];

    /// What it does, where, and its key at first.
    const fn card(self) -> (&'static str, Place, KeyCode) {
        use Place::{Everywhere, Game, Map};
        match self {
            Self::Up => ("Up", Everywhere, KeyCode::W),
            Self::Left => ("Left", Everywhere, KeyCode::A),
            Self::Down => ("Down", Everywhere, KeyCode::S),
            Self::Right => ("Right", Everywhere, KeyCode::D),
            Self::Run => ("Run", Game, KeyCode::LeftShift),
            Self::TurnLeft => ("Turn the camera left", Game, KeyCode::Q),
            Self::TurnRight => ("Turn the camera right", Game, KeyCode::E),
            Self::Higher => ("Cut a level higher", Game, KeyCode::R),
            Self::Lower => ("Cut a level lower", Game, KeyCode::F),
            Self::Follow => ("Back to the player", Game, KeyCode::Space),
            Self::Around => ("Map around you", Game, KeyCode::Tab),
            Self::Planet => ("Map of the planet", Everywhere, KeyCode::P),
            Self::Next => ("Next kind of map", Everywhere, KeyCode::V),
            Self::Controls => ("Controls", Everywhere, KeyCode::H),
            Self::Debug => ("Debug", Everywhere, KeyCode::I),
            Self::Faster => ("Time faster", Game, KeyCode::T),
            Self::Grid => ("Grid", Game, KeyCode::G),
            Self::Corner => ("Diamond view (trial)", Game, KeyCode::L),
            Self::Random => ("Random place", Map, KeyCode::R),
            Self::NewPlanet => ("New planet", Map, KeyCode::N),
            Self::Earth => ("Earth", Map, KeyCode::T),
        }
    }

    pub const fn name(self) -> &'static str {
        self.card().0
    }

    /// Whether the same key could mean both.
    fn meets(self, other: Self) -> bool {
        let (own, place) = (self.card().1, other.card().1);
        own == place || own == Place::Everywhere || place == Place::Everywhere
    }
}

/// The letters of a keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Qwerty,
    Azerty,
    Qwertz,
}

impl Layout {
    /// The one that goes with the language of the computer.
    pub fn guess(language: &str) -> Self {
        let starts = |list: &[&str]| list.iter().any(|name| language.starts_with(name));
        if starts(&["fr_FR", "fr_BE", "nl_BE"]) {
            Self::Azerty
        } else if starts(&["de", "cs", "hu", "sk", "fr_CH"]) {
            Self::Qwertz
        } else {
            Self::Qwerty
        }
    }

    /// What a key that types a letter tells. Most letters have the same place on all of them.
    pub const fn learn(self, key: KeyCode, letter: char) -> Self {
        match (key, letter.to_ascii_lowercase()) {
            (KeyCode::Q, 'a') | (KeyCode::A, 'q') | (KeyCode::W, 'z') | (KeyCode::Z, 'w') => {
                Self::Azerty
            }
            (KeyCode::Y, 'z') | (KeyCode::Z, 'y') => Self::Qwertz,
            (KeyCode::Z, 'z') => Self::Qwerty,
            (KeyCode::Q, 'q') | (KeyCode::A, 'a') | (KeyCode::W, 'w')
                if matches!(self, Self::Azerty) =>
            {
                Self::Qwerty
            }
            _ => self,
        }
    }

    /// What is written on a key that has another place here.
    pub const fn written(self, key: KeyCode) -> Option<&'static str> {
        let name = match (self, key) {
            (Self::Azerty, KeyCode::Q) => "A",
            (Self::Azerty, KeyCode::A) => "Q",
            (Self::Azerty, KeyCode::W) | (Self::Qwertz, KeyCode::Y) => "Z",
            (Self::Azerty, KeyCode::Z) => "W",
            (Self::Azerty, KeyCode::Semicolon) => "M",
            (Self::Azerty, KeyCode::M) => ",",
            (Self::Azerty, KeyCode::Comma) => ";",
            (Self::Azerty, KeyCode::Period) => ":",
            (Self::Azerty, KeyCode::Slash) => "=",
            (Self::Azerty, KeyCode::Apostrophe) => "ù",
            (Self::Qwertz, KeyCode::Z) => "Y",
            _ => return None,
        };
        Some(name)
    }
}

/// The keys that can be chosen. Esc and Enter always do the same.
const CHOICES: [(KeyCode, &str); 76] = [
    (KeyCode::A, "A"),
    (KeyCode::B, "B"),
    (KeyCode::C, "C"),
    (KeyCode::D, "D"),
    (KeyCode::E, "E"),
    (KeyCode::F, "F"),
    (KeyCode::G, "G"),
    (KeyCode::H, "H"),
    (KeyCode::I, "I"),
    (KeyCode::J, "J"),
    (KeyCode::K, "K"),
    (KeyCode::L, "L"),
    (KeyCode::M, "M"),
    (KeyCode::N, "N"),
    (KeyCode::O, "O"),
    (KeyCode::P, "P"),
    (KeyCode::Q, "Q"),
    (KeyCode::R, "R"),
    (KeyCode::S, "S"),
    (KeyCode::T, "T"),
    (KeyCode::U, "U"),
    (KeyCode::V, "V"),
    (KeyCode::W, "W"),
    (KeyCode::X, "X"),
    (KeyCode::Y, "Y"),
    (KeyCode::Z, "Z"),
    (KeyCode::Key1, "1"),
    (KeyCode::Key2, "2"),
    (KeyCode::Key3, "3"),
    (KeyCode::Key4, "4"),
    (KeyCode::Key5, "5"),
    (KeyCode::Key6, "6"),
    (KeyCode::Key7, "7"),
    (KeyCode::Key8, "8"),
    (KeyCode::Key9, "9"),
    (KeyCode::Comma, ","),
    (KeyCode::Period, "."),
    (KeyCode::Slash, "/"),
    (KeyCode::Semicolon, ";"),
    (KeyCode::Apostrophe, "'"),
    (KeyCode::Space, "Space"),
    (KeyCode::Tab, "Tab"),
    (KeyCode::Backspace, "Backspace"),
    (KeyCode::LeftShift, "Shift"),
    (KeyCode::LeftControl, "Ctrl"),
    (KeyCode::LeftAlt, "Alt"),
    (KeyCode::Up, "Arrow up"),
    (KeyCode::Down, "Arrow down"),
    (KeyCode::Left, "Arrow left"),
    (KeyCode::Right, "Arrow right"),
    (KeyCode::PageUp, "Page up"),
    (KeyCode::PageDown, "Page down"),
    (KeyCode::Home, "Home"),
    (KeyCode::End, "End"),
    (KeyCode::F1, "F1"),
    (KeyCode::F2, "F2"),
    (KeyCode::F3, "F3"),
    (KeyCode::F4, "F4"),
    (KeyCode::F5, "F5"),
    (KeyCode::F6, "F6"),
    (KeyCode::F7, "F7"),
    (KeyCode::F8, "F8"),
    (KeyCode::F9, "F9"),
    (KeyCode::F10, "F10"),
    (KeyCode::F11, "F11"),
    (KeyCode::F12, "F12"),
    (KeyCode::Kp0, "Pad 0"),
    (KeyCode::Kp1, "Pad 1"),
    (KeyCode::Kp2, "Pad 2"),
    (KeyCode::Kp3, "Pad 3"),
    (KeyCode::Kp4, "Pad 4"),
    (KeyCode::Kp5, "Pad 5"),
    (KeyCode::Kp6, "Pad 6"),
    (KeyCode::Kp7, "Pad 7"),
    (KeyCode::Kp8, "Pad 8"),
    (KeyCode::Kp9, "Pad 9"),
];

/// The same key on the left and on the right of the keyboard.
const TWINS: [(KeyCode, KeyCode); 3] = [
    (KeyCode::LeftShift, KeyCode::RightShift),
    (KeyCode::LeftControl, KeyCode::RightControl),
    (KeyCode::LeftAlt, KeyCode::RightAlt),
];

/// The key that was just pressed, if it can be chosen.
pub fn pressed_now() -> Option<KeyCode> {
    let pressed = get_keys_pressed();
    let mut choices = CHOICES.into_iter().map(|(key, _)| key);
    choices.find(|key| pressed.contains(key)).or_else(|| {
        let mut twins = TWINS.into_iter();
        let (own, _) = twins.find(|(_, twin)| pressed.contains(twin))?;
        Some(own)
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keys {
    /// An action has no key once another one has taken it.
    bound: Vec<(Action, Option<KeyCode>)>,
    layout: Layout,
}

impl Default for Keys {
    fn default() -> Self {
        Self {
            bound: Action::ALL.map(|a| (a, Some(a.card().2))).to_vec(),
            layout: Layout::default(),
        }
    }
}

impl Keys {
    pub fn key(&self, action: Action) -> Option<KeyCode> {
        self.bound.iter().find(|(own, _)| *own == action)?.1
    }

    fn active(&self, action: Action, test: impl Fn(KeyCode) -> bool) -> bool {
        self.key(action).is_some_and(|key| {
            test(key) || TWINS.iter().any(|(own, twin)| *own == key && test(*twin))
        })
    }

    pub fn pressed(&self, action: Action) -> bool {
        self.active(action, is_key_pressed)
    }

    pub fn down(&self, action: Action) -> bool {
        self.active(action, is_key_down)
    }

    /// The way on the screen that is asked for.
    pub fn way(&self, active: impl Fn(KeyCode) -> bool) -> Option<Direction> {
        let on = |action| i16::from(self.active(action, &active));
        let x = on(Action::Right).saturating_sub(on(Action::Left));
        let y = on(Action::Down).saturating_sub(on(Action::Up));
        (x != 0 || y != 0).then_some((x, y))
    }

    /// What is written on the key of an action.
    pub fn name(&self, action: Action) -> &'static str {
        let Some(key) = self.key(action) else {
            return "-";
        };
        let other = self.layout.written(key).filter(|_| PLACES);
        other.unwrap_or_else(|| {
            let choice = CHOICES.iter().find(|(own, _)| *own == key);
            choice.map_or("-", |(_, name)| *name)
        })
    }

    /// The key, then what it does.
    pub fn hint(&self, action: Action, text: &str) -> String {
        format!("{}  {text}", self.name(action))
    }

    /// Gives a key to an action. The one that had it takes the old key if nothing else needs that one,
    /// and has none otherwise. Gives that other action.
    pub fn bind(&mut self, action: Action, key: KeyCode) -> Option<Action> {
        let old = self.key(action);
        let mut robbed = None;
        self.put(action, Some(key));
        for other in Action::ALL {
            if other != action && other.meets(action) && self.key(other) == Some(key) {
                self.put(other, old.filter(|old| self.free(other, *old)));
                robbed = robbed.or(Some(other));
            }
        }
        robbed
    }

    fn put(&mut self, action: Action, key: Option<KeyCode>) {
        for (own, held) in &mut self.bound {
            if *own == action {
                *held = key;
            }
        }
    }

    /// Whether an action can take a key from nobody.
    pub fn free(&self, action: Action, key: KeyCode) -> bool {
        self.bound
            .iter()
            .all(|(other, held)| *other == action || *held != Some(key) || !other.meets(action))
    }

    /// The first keys again, on the same keyboard.
    pub fn reset(&mut self) {
        self.bound = Self::default().bound;
    }

    /// Finds out which keyboard this is from what a key types.
    pub fn learn(&mut self, typed: &[char]) {
        let pressed = get_keys_pressed();
        let mut keys = pressed.iter();
        if let ([letter], Some(key), None) = (typed, keys.next(), keys.next()) {
            let layout = self.layout.learn(*key, *letter);
            if PLACES && layout != self.layout {
                self.layout = layout;
                self.save();
            }
        }
    }

    /// One line for each action, then the keyboard.
    pub fn write(&self) -> String {
        let mut text = String::new();
        for (action, key) in &self.bound {
            let key = key.map_or_else(|| "none".to_owned(), |key| format!("{key:?}"));
            text.push_str(&format!("{action:?} = {key}\n"));
        }
        text.push_str(&format!("Keyboard = {:?}\n", self.layout));
        text
    }

    /// Reads what was written. Whatever is missing or wrong keeps its first key.
    pub fn read(&mut self, text: &str) {
        for (name, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let (name, value) = (name.trim(), value.trim());
            if name == "Keyboard" {
                let all = [Layout::Qwerty, Layout::Azerty, Layout::Qwertz];
                let found = all.into_iter().find(|own| format!("{own:?}") == value);
                self.layout = found.unwrap_or(self.layout);
            }
            let Some(action) = Action::ALL.into_iter().find(|a| format!("{a:?}") == name) else {
                continue;
            };
            let key = CHOICES
                .iter()
                .map(|(key, _)| *key)
                .find(|key| format!("{key:?}") == value);
            if key.is_some() || value == "none" {
                self.put(action, key);
            }
        }
    }

    /// The keys that were chosen on this computer.
    pub fn load() -> Self {
        let language = ["LC_ALL", "LC_CTYPE", "LANG"]
            .into_iter()
            .find_map(|name| std::env::var(name).ok().filter(|v| v.contains('_')));
        let mut keys = Self {
            layout: Layout::guess(&language.unwrap_or_default()),
            ..Self::default()
        };
        if let Some(text) = file().and_then(|file| std::fs::read_to_string(file).ok()) {
            keys.read(&text);
        }
        keys
    }

    /// Keeps the keys for the next games. Gives false if the computer refuses.
    pub fn save(&self) -> bool {
        file().is_some_and(|file| {
            let folder = file.parent().map(std::fs::create_dir_all);
            folder.is_some_and(|made| made.is_ok()) && std::fs::write(file, self.write()).is_ok()
        })
    }
}

/// Where the keys are kept: the usual folder of each system for such files.
fn file() -> Option<PathBuf> {
    let folder = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let base = if cfg!(target_os = "macos") {
        folder("HOME")?.join("Library").join("Application Support")
    } else if cfg!(target_os = "windows") {
        folder("APPDATA")?
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| Some(folder("HOME")?.join(".config")))?
    };
    Some(base.join("Swarm").join("keys.txt"))
}
