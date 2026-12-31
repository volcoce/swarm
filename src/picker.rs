//! The map of the planet, where the player picks the area to play in.

use crate::{
    mapgen::{HALF, LIMIT, Planet, Tile, columns},
    overview::tile_color,
    view::{GOLD, INK, WHITE, dpi, label},
    world::{Direction, HIGH, LOW, Province, Region},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_rectangle,
    draw_rectangle_lines, draw_texture_ex, screen_height, screen_width, vec2,
};

const SIDE: u16 = 512;
/// Width of the column of text, and the space around the map.
const PANEL: f32 = 400.0;
const MARGIN: f32 = 20.0;
const HEAD: f32 = 48.0;
/// Seconds before a held arrow repeats, and between two steps.
const WAIT: f32 = 0.3;
const PACE: f32 = 0.05;

pub struct Picker {
    texture: Texture2D,
    /// The tile at the middle of the chosen area.
    pub spot: (i16, i16),
    /// Whether the player can live there.
    pub fine: bool,
    facts: Vec<String>,
    /// Left, top, width and height of the button, on the last frame.
    button: (f32, f32, f32, f32),
    /// Time until a held arrow moves the area again.
    pause: f32,
}

impl Picker {
    pub fn of(planet: &Planet, spot: (i16, i16)) -> Self {
        let colors: Vec<u8> = columns()
            .flat_map(|(x, y)| -> [u8; 4] { tile_color(planet, x, y).into() })
            .collect();
        let texture = Texture2D::from_rgba8(SIDE, SIDE, &colors);
        texture.set_filter(FilterMode::Linear);
        let mut picker = Self {
            texture,
            spot,
            fine: true,
            facts: Vec::new(),
            button: (0.0, 0.0, 0.0, 0.0),
            pause: 0.0,
        };
        picker.choose(planet, spot);
        picker
    }

    fn choose(&mut self, planet: &Planet, (x, y): (i16, i16)) {
        let inside = |v: i16| v.clamp(LIMIT.saturating_neg(), LIMIT);
        self.spot = (inside(x), inside(y));
        self.fine = planet.habitable(self.spot);
        self.facts = facts(planet, self.spot);
    }

    /// Moves the area with the arrows.
    pub fn steer(
        &mut self,
        planet: &Planet,
        held: Option<Direction>,
        pressed: Option<Direction>,
        dt: f32,
    ) {
        self.pause -= dt;
        let Some((dx, dy)) = pressed
            .or(held)
            .filter(|_| pressed.is_some() || self.pause <= 0.0)
        else {
            return;
        };
        self.pause = if pressed.is_some() { WAIT } else { PACE };
        let (x, y) = self.spot;
        self.choose(planet, (x.saturating_add(dx), y.saturating_add(dy)));
    }

    /// Moves the area to the tile under the mouse.
    pub fn click(&mut self, planet: &Planet, mouse: (f32, f32)) {
        let (left, top, side) = frame();
        let tile = |place: f32, start: f32| {
            let place = ((place - start) / side).mul_add(f32::from(SIDE), f32::from(LOW));
            (LOW..=HIGH).find(|v| place >= f32::from(*v) && place < f32::from(*v) + 1.0)
        };
        if let (Some(x), Some(y)) = (tile(mouse.0, left), tile(mouse.1, top)) {
            self.choose(planet, (x, y));
        }
    }

    /// Whether the mouse is on the button that starts the game.
    pub fn on_button(&self, mouse: (f32, f32)) -> bool {
        let (x, y, wide, high) = self.button;
        self.fine && (x..x + wide).contains(&mouse.0) && (y..y + high).contains(&mouse.1)
    }

    pub fn draw(&mut self, planet: &Planet, playing: bool) {
        let d = dpi();
        clear_background(INK);
        let (left, top, side) = frame();
        let stretch = DrawTextureParams {
            dest_size: Some(vec2(side, side)),
            ..DrawTextureParams::default()
        };
        let plain = Color::new(1.0, 1.0, 1.0, 1.0);
        draw_texture_ex(&self.texture, left, top, plain, stretch);
        let tile = side / f32::from(SIDE);
        let corner = |v: i16, start: f32| {
            (f32::from(v) - f32::from(LOW) - f32::from(HALF) + 0.5).mul_add(tile, start)
        };
        let (x, y) = (corner(self.spot.0, left), corner(self.spot.1, top));
        let wide = f32::from(HALF) * 2.0 * tile;
        for (grow, thick, color) in [(3.0, 6.0, INK), (2.0, 3.0, GOLD)] {
            let grow = grow * d;
            draw_rectangle_lines(
                x - grow,
                y - grow,
                grow.mul_add(2.0, wide),
                grow.mul_add(2.0, wide),
                thick * d,
                color,
            );
        }
        label(&format!("Planet {:05}", planet.seed), MARGIN, 31.0, GOLD);
        label(
            "Click or use the arrows to choose where to live",
            MARGIN + 150.0,
            31.0,
            WHITE,
        );
        let panel = (left + side) / d + MARGIN;
        let mut line = HEAD + 20.0;
        for text in &self.facts {
            label(text, panel, line, WHITE);
            line += 28.0;
        }
        line += 14.0;
        let (note, color) = if self.fine {
            ("Enter or click    Play here", GOLD)
        } else {
            ("Too little land to play here", WHITE)
        };
        if self.fine {
            let width = MARGIN.mul_add(-2.0, PANEL);
            let edge = Color::from_hex(0x2c_46_4b);
            self.button = (panel * d, (line - 24.0) * d, width * d, 36.0 * d);
            let (x, y, wide, high) = self.button;
            draw_rectangle(x, y, wide, high, edge);
        }
        label(
            note,
            panel + if self.fine { 12.0 } else { 0.0 },
            line,
            color,
        );
        line += 42.0;
        label("N    Another planet", panel, line, WHITE);
        if playing {
            label("Esc    Back to the game", panel, line + 28.0, WHITE);
        }
    }
}

/// Left, top and side of the map on the screen.
fn frame() -> (f32, f32, f32) {
    let d = dpi();
    let side = (HEAD + MARGIN)
        .mul_add(-d, screen_height())
        .min((PANEL + MARGIN).mul_add(-d, screen_width()))
        .max(1.0);
    (MARGIN * d, HEAD * d, side)
}

/// What the player should know about an area before living there.
fn facts(planet: &Planet, spot: (i16, i16)) -> Vec<String> {
    let tiles: Vec<Tile> = planet.area(spot).collect();
    let count = |test: &dyn Fn(&Tile) -> bool| {
        u32::try_from(tiles.iter().filter(|t| test(t)).count()).unwrap_or(0)
    };
    let percent = |n: u32| n.saturating_mul(100).saturating_add(128).div_euclid(256);
    let mut regions: Vec<_> = Region::ALL
        .into_iter()
        .map(|region| (count(&|t| t.region == region), region))
        .filter(|(n, _)| *n >= 5)
        .collect();
    regions.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let mut lines = vec![format!("Area {}, {}", spot.0, spot.1), String::new()];
    for (n, region) in regions.into_iter().take(6) {
        lines.push(format!("{:>3} %  {}", percent(n), region.name()));
    }
    lines.push(String::new());
    let (warmth, rain) = planet.weather(spot);
    lines.push(format!("Temperature    {warmth:.0} °C"));
    let rain = match rain {
        ..35.0 => "dry",
        35.0..60.0 => "moderate",
        _ => "wet",
    };
    lines.push(format!("Rain    {rain}"));
    let river = count(&|t| t.river && !t.region.salt()) >= 3;
    let lake = count(&|t| t.lake) >= 2;
    let water = match (river, lake) {
        (true, true) => "large rivers and lakes",
        (true, false) => "large rivers",
        (false, true) => "lakes",
        (false, false) => "streams at most",
    };
    lines.push(format!("Fresh water    {water}"));
    lines.push(String::new());
    lines.push("Rock below".to_owned());
    for (province, name) in [
        (Province::Basin, "Sandstone and limestone: coal"),
        (Province::Belt, "Slate and gneiss: copper"),
        (Province::Lava, "Basalt: iron and copper"),
        (Province::Shield, "Granite: gold"),
    ] {
        let n = count(&|t| t.province == province && !t.region.salt());
        if n >= 5 {
            lines.push(format!("  {name}"));
        }
    }
    lines
}
