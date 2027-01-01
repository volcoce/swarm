//! The map of the planet, then of a region and of a district, where the player picks the place to
//! live in.

use crate::{
    chart::{self, Chart},
    flow::Flow,
    layers::{Layer, Legend, along},
    mapgen::{
        Atlas, Climate, Frame, HALF, HIGH, INNER, LIMIT, LOW, Planet, Scene, Tile, WIDE, column,
        columns, hash,
    },
    overview::scene_color,
    view::{GOLD, INK, WHITE, dpi, label},
    world::{Direction, Province, Region},
};
use macroquad::prelude::{
    Color, DrawTextureParams, FilterMode, Texture2D, clear_background, draw_line, draw_rectangle,
    draw_rectangle_lines, draw_texture_ex, get_frame_time, screen_height, screen_width, vec2,
};

use std::sync::Arc;

const SIDE: u16 = 512;
/// Width of the column of text, and the space around the map.
const PANEL: f32 = 400.0;
const MARGIN: f32 = 20.0;
const HEAD: f32 = 48.0;
/// Tiles between two arrows of the plates.
const ARROWS: i16 = 30;
/// Seconds before a held arrow repeats, and between two steps.
const WAIT: f32 = 0.3;
const PACE: f32 = 0.05;

pub struct Picker {
    texture: Texture2D,
    /// The country around the place chosen on the planet.
    country: Option<Frame>,
    /// The region and the district that were entered so far.
    views: Vec<Scene>,
    /// The tile or the cell in the middle of the next view.
    pub spot: (i16, i16),
    layer: Layer,
    /// The moving air or water, if the layer shows it.
    flow: Option<Flow>,
    /// Whether the player can live there.
    pub fine: bool,
    facts: Vec<String>,
    /// The most common climates of the area.
    climates: Vec<Climate>,
    /// Left, top, width and height of the button, on the last frame.
    button: (f32, f32, f32, f32),
    /// Time until a held arrow moves the area again.
    pause: f32,
}

impl Picker {
    pub fn of(planet: &Planet, spot: (i16, i16)) -> Self {
        let mut picker = Self {
            texture: paint(planet, Layer::Regions),
            country: None,
            layer: Layer::Regions,
            views: Vec::new(),
            flow: None,
            spot,
            fine: true,
            facts: Vec::new(),
            climates: Vec::new(),
            button: (0.0, 0.0, 0.0, 0.0),
            pause: 0.0,
        };
        picker.choose(planet, spot);
        picker
    }

    fn choose(&mut self, planet: &Planet, (x, y): (i16, i16)) {
        let limit = if self.views.is_empty() { LIMIT } else { INNER };
        let inside = |v: i16| v.clamp(limit.saturating_neg(), limit);
        self.spot = (inside(x), inside(y));
        if let Some(view) = self.views.last() {
            self.fine = view.habitable(self.spot);
            self.climates = Vec::new();
            self.facts = close_facts(planet, view, self.spot);
        } else {
            self.fine = planet.habitable(self.spot);
            self.climates = climates(planet, self.spot);
            self.facts = facts(planet, self.spot, &self.climates);
        }
    }

    /// Whether the next step is the ground itself.
    pub fn last(&self) -> bool {
        self.views.len() == 2
    }

    /// Looks closer at the chosen place. Gives the place to live in once it is close enough.
    pub fn enter(&mut self, planet: &Arc<Planet>) -> Option<Atlas> {
        if self.views.is_empty() && self.country.is_none() {
            self.visit(planet, self.spot);
            return None;
        }
        if self.last() {
            let district = self.views.pop()?;
            let region = self.views.pop()?;
            return Some(Atlas::new(Arc::clone(planet), region, district, self.spot));
        }
        let next = match self.views.last() {
            Some(view) => view.closer(planet, self.spot),
            None => Scene::region(planet, self.spot),
        };
        self.texture = paint_view(planet, &next);
        self.flow = None;
        let spot = next.suggest(planet);
        self.views.push(next);
        self.choose(planet, spot);
        None
    }

    /// Shows the country around a tile.
    fn visit(&mut self, planet: &Planet, tile: (i16, i16)) {
        self.texture = drawn(&Chart::country(planet, tile));
        self.flow = None;
        self.country = Some(planet.frame(tile, WIDE));
        self.choose(planet, tile);
    }

    /// Goes back to the wider view, if there is one.
    pub fn leave(&mut self, planet: &Planet) -> bool {
        let Some(view) = self.views.pop() else {
            if self.country.take().is_none() {
                return false;
            }
            self.texture = paint(planet, self.layer);
            self.flow = self.layer.field(planet).map(Flow::new);
            self.choose(planet, self.spot);
            return true;
        };
        if let Some(wider) = self.views.last() {
            self.texture = paint_view(planet, wider);
            self.choose(planet, view.place.region);
        } else {
            self.visit(planet, view.place.tile);
        }
        true
    }

    /// Shows another cause of the regions.
    pub fn turn(&mut self, planet: &Planet) {
        if self.country.is_some() {
            return;
        }
        self.layer = self.layer.next();
        self.texture = paint(planet, self.layer);
        self.flow = self.layer.field(planet).map(Flow::new);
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
        let (left, top, wide, high) = self.frame(planet);
        let share = |place: f32, start: f32, side: f32| (place - start) / side;
        let (x, y) = (share(mouse.0, left, wide), share(mouse.1, top, high));
        if !(0.0..1.0).contains(&x) || !(0.0..1.0).contains(&y) {
            return;
        }
        let cell = |v: f32| v.mul_add(f32::from(SIDE), f32::from(LOW));
        let country = self.country.filter(|_| self.views.is_empty());
        let (x, y) = country.map_or_else(
            || (cell(x).floor(), cell(y).floor()),
            |country| country.place(cell(x), cell(y)),
        );
        let near = |v: f32| column(v.clamp(f32::from(LOW), f32::from(HIGH))).unwrap_or(0);
        self.choose(planet, (near(x), near(y)));
    }

    /// Left, top, width and height of the map on the screen. The map of the Earth is twice as wide
    /// as it is high.
    fn frame(&self, planet: &Planet) -> (f32, f32, f32, f32) {
        let d = dpi();
        let high = (HEAD + MARGIN).mul_add(-d, screen_height()).max(1.0);
        let wide = (PANEL + MARGIN).mul_add(-d, screen_width()).max(1.0);
        let (left, top) = (MARGIN * d, HEAD * d);
        if planet.real && self.country.is_none() {
            let wide = wide.min(high * 2.0);
            return (left, top, wide, wide * 0.5);
        }
        let side = wide.min(high);
        (left, top, side, side)
    }

    /// The middle and the half sides of the next view, in cells of this one.
    fn target(&self, planet: &Planet) -> ((f32, f32), (f32, f32)) {
        let (x, y) = (f32::from(self.spot.0), f32::from(self.spot.1));
        if let Some(view) = self.views.last() {
            let half = f32::from(view.reach());
            return ((x, y), (half, half));
        }
        if let Some(country) = self.country {
            let half = f32::from(HALF) * WIDE;
            return (country.cell((x, y)), (half, half));
        }
        let (across, down) = planet.stretch(self.spot.1);
        let half = 256.0 / WIDE;
        ((x, y), (half * across, half * down))
    }

    /// Whether the mouse is on the button that starts the game.
    pub fn on_button(&self, mouse: (f32, f32)) -> bool {
        let (x, y, wide, high) = self.button;
        self.fine && (x..x + wide).contains(&mouse.0) && (y..y + high).contains(&mouse.1)
    }

    pub fn draw(&mut self, planet: &Planet, playing: bool) {
        let d = dpi();
        clear_background(INK);
        let (left, top, wide, high) = self.frame(planet);
        let stretch = DrawTextureParams {
            dest_size: Some(vec2(wide, high)),
            ..DrawTextureParams::default()
        };
        let plain = Color::new(1.0, 1.0, 1.0, 1.0);
        draw_texture_ex(&self.texture, left, top, plain, stretch.clone());
        if let Some(flow) = &mut self.flow {
            flow.tick(get_frame_time());
            draw_texture_ex(&flow.texture, left, top, plain, stretch);
        }
        let tile = (wide / f32::from(SIDE), high / f32::from(SIDE));
        if self.country.is_none() {
            self.arrows(planet, (left, top), tile);
        }
        self.outline(planet, (left, top), tile);
        let heading = if planet.real {
            "Earth".to_owned()
        } else {
            format!("Planet {:05}", planet.seed)
        };
        label(&heading, MARGIN, 31.0, GOLD);
        label(
            match self.views.len() {
                0 if self.country.is_none() => "Click or use the arrows to choose a country",
                0 => "Country of 2600 km. Choose a region",
                1 => "Region of 330 km. Choose a district",
                _ => "District of 20 km. Choose the place to live",
            },
            MARGIN + 150.0,
            31.0,
            WHITE,
        );
        let panel = (left + wide) / d + MARGIN;
        let mut line = if self.country.is_none() {
            self.legend(panel, HEAD + 20.0)
        } else {
            HEAD + 20.0
        };
        for text in &self.facts {
            label(text, panel, line, WHITE);
            line += 25.0;
        }
        line += 14.0;
        let (note, color) = if self.fine {
            (
                if self.last() {
                    "Enter or click    Play here"
                } else {
                    "Enter or click    Look closer"
                },
                GOLD,
            )
        } else {
            ("Too little land here", WHITE)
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
        let mut keys = vec!["N    Another planet"];
        if !planet.real {
            keys.push("E    The real Earth");
        }
        if self.country.is_some() {
            keys.push("Esc    Back to the wider map");
        } else if playing {
            keys.push("Esc    Back to the game");
        }
        for key in keys {
            label(key, panel, line, WHITE);
            line += 28.0;
        }
    }

    /// The frame around the next view.
    fn outline(&self, planet: &Planet, (left, top): (f32, f32), tile: (f32, f32)) {
        let d = dpi();
        let (middle, half) = self.target(planet);
        let edge =
            |v: f32, limit: f32, start: f32, tile: f32| (v.clamp(0.0, limit)).mul_add(tile, start);
        let side = f32::from(SIDE);
        let line = |v: f32| v - f32::from(LOW) + 0.5;
        let (x, y) = (
            edge(line(middle.0 - half.0), side, left, tile.0),
            edge(line(middle.1 - half.1), side, top, tile.1),
        );
        let (right, down) = (
            edge(line(middle.0 + half.0), side, left, tile.0),
            edge(line(middle.1 + half.1), side, top, tile.1),
        );
        for (grow, thick, color) in [(3.0, 6.0, INK), (2.0, 3.0, GOLD)] {
            let grow = grow * d;
            draw_rectangle_lines(
                x - grow,
                y - grow,
                grow.mul_add(2.0, right - x),
                grow.mul_add(2.0, down - y),
                thick * d,
                color,
            );
        }
    }

    /// The way of the plates.
    fn arrows(&self, planet: &Planet, (left, top): (f32, f32), tile: (f32, f32)) {
        let d = dpi();
        for (x, y) in columns().filter(|(x, y)| {
            x.abs().max(y.abs()) < 240
                && x.rem_euclid(ARROWS) == ARROWS.div_euclid(2)
                && y.rem_euclid(ARROWS) == ARROWS.div_euclid(2)
        }) {
            let Some((east, south)) = self.layer.drift(planet, x, y) else {
                continue;
            };
            let at = |v: i16, start: f32, tile: f32| {
                (f32::from(v) - f32::from(LOW)).mul_add(tile, start)
            };
            let (x, y) = (at(x, left, tile.0), at(y, top, tile.1));
            let (east, south) = (east * 9.0 * d, south * 9.0 * d);
            let end = (x + east, y + south);
            draw_line(x - east, y - south, end.0, end.1, 1.5 * d, WHITE);
            for side in [-0.5_f32, 0.5] {
                let barb = (
                    south.mul_add(side, east.mul_add(-0.7, end.0)),
                    east.mul_add(-side, south.mul_add(-0.7, end.1)),
                );
                draw_line(end.0, end.1, barb.0, barb.1, 1.5 * d, WHITE);
            }
        }
    }

    /// The name of the layer and how to read it. Gives the next line.
    fn legend(&self, panel: f32, line: f32) -> f32 {
        let d = dpi();
        label(
            &format!("V    Map: {}", self.layer.name()),
            panel,
            line,
            GOLD,
        );
        let next = line + 25.0;
        match self.layer.legend() {
            Legend::Note(text) => label(text, panel, next, WHITE),
            Legend::Scale(scale, low, high) => {
                label(low, panel, next, WHITE);
                label(high, panel + 260.0, next, WHITE);
                for step in 0..40_u8 {
                    let place = f32::from(step);
                    let x = place.mul_add(4.0, panel + 80.0) * d;
                    let color = along(scale, place / 39.0);
                    draw_rectangle(x, (next - 13.0) * d, 4.5 * d, 15.0 * d, color);
                }
            }
            Legend::Climates => {
                let mut line = next;
                for climate in &self.climates {
                    let (letters, name, color) = climate.card();
                    let color = Color::from_hex(color);
                    draw_rectangle(panel * d, (line - 11.0) * d, 11.0 * d, 11.0 * d, color);
                    label(&format!("{letters}  {name}"), panel + 20.0, line, WHITE);
                    line += 22.0;
                }
                return line + 14.0;
            }
            Legend::Kinds(kinds) => {
                let mut x = panel;
                for (_, color, name) in kinds {
                    let color = Color::from_hex(color);
                    draw_rectangle(x * d, (next - 11.0) * d, 11.0 * d, 11.0 * d, color);
                    label(name, x + 15.0, next, WHITE);
                    let letters = u8::try_from(name.len()).unwrap_or(0);
                    x += f32::from(letters).mul_add(9.0, 28.0);
                }
            }
        }
        next + 34.0
    }
}

fn drawn(chart: &Chart) -> Texture2D {
    let texture = Texture2D::from_rgba8(chart::SIDE, chart::SIDE, &chart.bytes());
    texture.set_filter(FilterMode::Linear);
    texture
}

/// Draws a layer of the whole planet once.
fn paint(planet: &Planet, layer: Layer) -> Texture2D {
    if layer == Layer::Regions {
        return drawn(&Chart::planet(planet));
    }
    let colors: Vec<u8> = columns()
        .flat_map(|(x, y)| -> [u8; 4] { layer.color(planet, x, y).into() })
        .collect();
    let texture = Texture2D::from_rgba8(SIDE, SIDE, &colors);
    texture.set_filter(FilterMode::Linear);
    texture
}

/// Draws a region or a district once.
fn paint_view(planet: &Planet, view: &Scene) -> Texture2D {
    let colors: Vec<u8> = columns()
        .flat_map(|(x, y)| -> [u8; 4] {
            let [shade, ..] = hash(x, y, planet.seed);
            scene_color(planet, view, (x, y), shade).into()
        })
        .collect();
    let texture = Texture2D::from_rgba8(SIDE, SIDE, &colors);
    texture.set_filter(FilterMode::Linear);
    texture
}

/// What the player should know about a place inside a region or a district.
fn close_facts(planet: &Planet, view: &Scene, (x, y): (i16, i16)) -> Vec<String> {
    let reach = view.reach();
    let along = || (reach.saturating_neg()..=reach).filter(|v| v.rem_euclid(2) == 0);
    let mut found: Vec<Region> = Vec::new();
    let (mut river, mut sea) = (0.0_f32, false);
    for dy in along() {
        for dx in along() {
            let (u, v) = (x.saturating_add(dx), y.saturating_add(dy));
            let wet = view.wet.get(u, v) == Some(true);
            if wet {
                river = river.max(view.flow.get(u, v).unwrap_or(0.0));
            }
            sea |= view.salt(u, v);
            found.push(view.biome(planet, u, v).0);
        }
    }
    let count = |region| u32::try_from(found.iter().filter(|r| **r == region).count()).unwrap_or(0);
    let all = u32::try_from(found.len()).unwrap_or(1).max(1);
    let percent = |n: u32| n.saturating_mul(100).div_euclid(all);
    let mut regions: Vec<_> = Region::ALL
        .into_iter()
        .map(|region| (percent(count(region)), region))
        .filter(|(n, _)| *n >= 3)
        .collect();
    regions.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let (low, high) = view.range((x, y), reach);
    let mut lines = vec![
        format!("Ground from {} to {} m", low.round(), high.round()),
        String::new(),
    ];
    for (n, region) in regions.into_iter().take(6) {
        lines.push(format!("{n:>3} %  {}", region.name()));
    }
    lines.push(String::new());
    let year = view.year(planet, x, y);
    let degrees = |warmth: f32| warmth.round() + 0.0;
    lines.push(format!(
        "Winter {} °C, summer {} °C",
        degrees(year.coldest()),
        degrees(year.warmest())
    ));
    let (letters, name, _) = year.climate().card();
    lines.push(format!("Climate    {letters}, {name}"));
    lines.push(String::new());
    lines.push(if river <= 0.0 {
        "No river".to_owned()
    } else if river < 1.0 {
        "A stream".to_owned()
    } else {
        // The same rule as on the ground.
        format!("A river {} m wide", (river.sqrt() * 5.0).round())
    });
    if sea {
        lines.push("The sea".to_owned());
    }
    let (_, rock) = rock_below(view.province.get(x, y).unwrap_or(Province::Basin));
    lines.push(format!("Rock    {rock}"));
    lines
}

const fn rock_below(province: Province) -> (Province, &'static str) {
    let name = match province {
        Province::Basin => "Sandstone and limestone: coal",
        Province::Belt => "Slate and gneiss: copper",
        Province::Lava => "Basalt: iron and copper",
        Province::Shield => "Granite: gold",
    };
    (province, name)
}

/// The climates of the land of an area, the most common one first.
fn climates(planet: &Planet, (x, y): (i16, i16)) -> Vec<Climate> {
    let half = HALF.saturating_neg()..HALF;
    let found: Vec<_> = half
        .clone()
        .flat_map(|dy| half.clone().map(move |dx| (dx, dy)))
        .map(|(dx, dy)| (x.saturating_add(dx), y.saturating_add(dy)))
        .filter(|(x, y)| planet.tile(*x, *y).is_some_and(|t| !t.region.ocean()))
        .filter_map(|(x, y)| planet.climate(x, y))
        .collect();
    let mut climates: Vec<_> = Climate::ALL
        .into_iter()
        .map(|climate| (found.iter().filter(|c| **c == climate).count(), climate))
        .filter(|(n, _)| *n >= 1)
        .collect();
    climates.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    climates.into_iter().take(4).map(|(_, c)| c).collect()
}

/// What the player should know about an area before living there.
fn facts(planet: &Planet, spot: (i16, i16), climates: &[Climate]) -> Vec<String> {
    let tiles: Vec<Tile> = planet.area(spot).collect();
    let count = |test: &dyn Fn(&Tile) -> bool| {
        u32::try_from(tiles.iter().filter(|t| test(t)).count()).unwrap_or(0)
    };
    let percent = |n: u32| n.saturating_mul(100).saturating_add(8).div_euclid(16);
    let mut regions: Vec<_> = Region::ALL
        .into_iter()
        .map(|region| (count(&|t| t.region == region), region))
        .filter(|(n, _)| *n >= 1)
        .collect();
    regions.sort_by_key(|(n, _)| std::cmp::Reverse(*n));
    let degrees_of = |v: i16, each: f32, names: [&str; 2]| {
        let turn = (f32::from(v) + 0.5) * each;
        let [before, after] = names;
        let name = if turn < 0.0 { before } else { after };
        format!("{}° {name}", turn.abs().round())
    };
    let mut lines = vec![
        format!(
            "{}, {}",
            degrees_of(spot.1, 180.0 / 512.0, ["N", "S"]),
            degrees_of(spot.0, 360.0 / 512.0, ["W", "E"])
        ),
        String::new(),
    ];
    for (n, region) in regions.into_iter().take(6) {
        lines.push(format!("{:>3} %  {}", percent(n), region.name()));
    }
    lines.push(String::new());
    let (warmth, rain) = planet.weather(spot);
    let season = planet.season.get(spot.0, spot.1).unwrap_or(0.0);
    // Adding zero turns -0 into 0.
    let degrees = |warmth: f32| warmth.round() + 0.0;
    lines.push(format!(
        "Winter {} °C, summer {} °C",
        degrees(warmth - season),
        degrees(warmth + season)
    ));
    let tens = (rain / 10.0).round() * 10.0;
    lines.push(format!("Rain    {tens} mm a year"));
    if let Some((letters, name, _)) = climates.first().map(|c| c.card()) {
        lines.push(format!("Climate    {letters}, {name}"));
    }
    let river = count(&|t| t.river && !t.region.ocean()) >= 1;
    let lake = count(&|t| t.lake && !t.region.salty()) >= 1;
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
        Province::Basin,
        Province::Belt,
        Province::Lava,
        Province::Shield,
    ]
    .map(rock_below)
    {
        if count(&|t| t.province == province && !t.region.ocean()) >= 1 {
            lines.push(format!("  {name}"));
        }
    }
    lines
}
