//! The map of the planet, where the player picks the place to live in. It is a single map: the
//! wheel goes closer, dragging moves it, a click puts the pin down and the game starts there.

use crate::{
    camera::{Camera, Point, within},
    chart::Chart,
    flow::Flow,
    hud::{letters, panel, plate},
    keys::{Action, Keys},
    layers::{Layer, Legend, along},
    loading::{Bar, REST},
    mapgen::{
        Atlas, Climate, HALF, INNER, LEVEL, Planet, Scene, TILE, Tile, Year, column, columns, hash,
        length,
    },
    progress::Progress,
    sheets::{Sheets, lay, region_of, settle, texture},
    view::{GOLD, INK, WHITE, dpi, label},
    world::{Direction, Province, Region, World},
};
use macroquad::prelude::{
    Color, KeyCode, MouseButton, Texture2D, clear_background, draw_circle, draw_line,
    draw_rectangle, draw_triangle, is_key_down, is_key_pressed, is_mouse_button_down,
    is_mouse_button_pressed, is_mouse_button_released, screen_height, screen_width, vec2,
};
use std::sync::{
    Arc,
    mpsc::{Receiver, TryRecvError, channel},
};

const SIDE: u16 = 512;
/// Tiles between two arrows of the plates.
const ARROWS: i16 = 30;
/// Width of the card about the pin, of the panel for debugging and of the list of maps.
const CARD: f32 = 292.0;
/// What stands at the edge of the screen on the side of a pin that is out of view.
const AWAY: &str = "Your start is this way";
const PANEL: f32 = 350.0;
const FILTERS: f32 = 300.0;
/// Height of a line of that list.
const ROW: f32 = 25.0;
const MARGIN: f32 = 14.0;
/// Points on the screen that a click may miss by, and that the mouse moves before it drags.
const MISS: f32 = 14.0;
const STILL: f32 = 5.0;
/// Seconds between the two parts of a double click.
const TWICE: f32 = 0.35;
/// Lengths of 80 km on the screen under which the ground is read from the region.
const NEAR: f32 = 4.5;
/// Points that the arrows move the map by in a second.
const PAN: f32 = 700.0;
/// The land furthest from the click where the player may start, in meters.
const FREE: f32 = 120_000.0;
/// Lengths of 80 km shown around a place that was found for the player.
const AROUND: f32 = 40.0;
const BLANK: Color = Color::new(0.0, 0.0, 0.0, 0.0);
const EDGE: Color = Color::from_hex(0x2c_46_4b);

/// What the player asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Start,
    Random,
    Planet,
    Earth,
    /// Another map of the planet.
    Show(Layer),
    Debug,
    Back,
}

/// The place where the player would start.
struct Pin {
    place: Point,
    /// How far from it the start may be, in meters.
    around: f32,
    name: &'static str,
    lines: Vec<String>,
}

/// The ground at a place, as far as the map knows it.
struct Ground {
    name: &'static str,
    dry: bool,
    year: Year,
}

/// The ground that is being made, and the world on it.
pub type Ready = (Atlas, World);

pub struct Picker {
    camera: Camera,
    sheets: Sheets,
    pin: Option<Pin>,
    /// Where the player is in the game that waits.
    home: Option<Point>,
    layer: Layer,
    /// The drawing of the layer, and the moving air or water on it.
    cause: Option<Texture2D>,
    flow: Option<Flow>,
    facts: Vec<String>,
    climates: Vec<Climate>,
    /// Left, top, width and height of the buttons, on the last frame.
    buttons: Vec<(Wish, [f32; 4])>,
    /// Height of the card about the pin, and of the list of maps.
    card: f32,
    filters: f32,
    /// Where the mouse was pressed, and whether it has moved the map since.
    pressed: Option<(Point, bool)>,
    mouse: Point,
    /// Seconds since the last click.
    since: f32,
    /// Places found for the player so far.
    found: i16,
    /// The ground that is being made, and how far it has come.
    starting: Option<(Receiver<Ready>, Bar)>,
}

fn screen() -> Point {
    (screen_width(), screen_height())
}

impl Picker {
    /// The whole planet with a good place, or the ground around the player who is already there.
    pub fn of(planet: &Planet, chart: &Chart, home: Option<Point>) -> Self {
        let mut picker = Self {
            camera: Camera::of(planet, screen()),
            sheets: Sheets::of(chart),
            pin: None,
            home,
            layer: Layer::Regions,
            cause: None,
            flow: None,
            facts: Vec::new(),
            climates: Vec::new(),
            buttons: Vec::new(),
            card: 0.0,
            filters: 0.0,
            pressed: None,
            mouse: (-1.0, -1.0),
            since: TWICE,
            found: 0,
            starting: None,
        };
        if let Some(place) = home {
            picker.camera.jump(planet, place, AROUND);
        } else {
            let (x, y) = planet.suggest();
            picker.put(planet, (f32::from(x), f32::from(y)), FREE);
        }
        picker
    }

    /// The region under a place, once the map is close enough to show it.
    fn region(&self, planet: &Planet, place: Point) -> Option<(Arc<Scene>, Direction)> {
        if self.camera.span().0 > NEAR {
            return None;
        }
        let view = self.sheets.region(region_of(planet, place))?;
        let (x, y) = view.frame.cell(place);
        let inside = |v: f32| column(v).filter(|v| v.abs() <= 250);
        let cell = (inside(x)?, inside(y)?);
        Some((view, cell))
    }

    fn ground(&self, planet: &Planet, place: Point) -> Ground {
        let (u, v) = place;
        if let Some((view, (x, y))) = self.region(planet, place) {
            let (region, _) = view.biome(planet, x, y);
            return Ground {
                name: region.name(),
                dry: !view.salt(x, y) && view.lake.get(x, y) != Some(true),
                year: view.year(planet, x, y),
            };
        }
        let finest = self.camera.grain() / TILE;
        let at = |u, v| planet.land.at(u, v, finest);
        let spot = at(u, v);
        let high = |u, v| at(u, v).height.max(0.0);
        let step = finest.max(0.02);
        let slope = length(
            high(u + step, v) - spot.height,
            high(u, v + step) - spot.height,
        ) / (step * TILE);
        let name = if spot.sea {
            if planet.icy(u, v) { "Sea ice" } else { "Sea" }
        } else if spot.lake {
            "Lake"
        } else {
            planet.biome_at(place, spot.height, slope).name()
        };
        Ground {
            name,
            dry: !spot.sea && !spot.lake,
            year: planet.year_at(u, v, spot.height.max(0.0) / LEVEL),
        }
    }

    /// Puts the pin on a place, or on the closest land if the player has just missed it.
    fn put(&mut self, planet: &Planet, place: Point, around: f32) {
        let (wide, high) = self.camera.tile(planet);
        let step = MISS * dpi() / 4.0;
        let close = (0..=4_u8).flat_map(|ring| {
            (0..16_u8).map(move |turn| {
                let angle = f32::from(turn) * std::f32::consts::TAU / 16.0;
                let far = f32::from(ring) * step;
                (
                    (angle.cos() * far).mul_add(1.0 / wide, place.0),
                    (angle.sin() * far).mul_add(1.0 / high, place.1),
                )
            })
        });
        let found = close
            .filter(|place| within(*place))
            .map(|place| (place, self.ground(planet, place)))
            .find(|(_, ground)| ground.dry);
        self.pin = found.map(|(place, Ground { name, year, .. })| {
            // Adding zero turns -0 into 0.
            let degrees = |warmth: f32| warmth.round() + 0.0;
            Pin {
                place,
                around,
                name,
                lines: vec![
                    format!(
                        "Winter {} °C, summer {} °C",
                        degrees(year.coldest()),
                        degrees(year.warmest())
                    ),
                    format!("{} mm of rain a year", (year.rain() / 10.0).round() * 10.0),
                ],
            }
        });
        self.learn(planet);
    }

    /// Everything about the pin, for debugging.
    fn learn(&mut self, planet: &Planet) {
        self.facts.clear();
        self.climates.clear();
        let Some(pin) = &self.pin else {
            return;
        };
        let near = |v: f32| column(v).unwrap_or(0);
        let tile = (near(pin.place.0), near(pin.place.1));
        self.climates = climates(planet, tile);
        self.facts = match self.region(planet, pin.place) {
            Some((view, (x, y))) => {
                let inside = |v: i16| v.clamp(INNER.saturating_neg(), INNER);
                close_facts(planet, &view, (inside(x), inside(y)))
            }
            None => facts(planet, tile, &self.climates),
        };
    }

    /// Finds another place where one can live, and shows it.
    fn wander(&mut self, planet: &Planet) {
        for _ in 0..2_000 {
            self.found = self.found.wrapping_add(1);
            let [a, b, c, d] = hash(self.found, 0, planet.seed);
            let along = |bytes| f32::from(i16::from_le_bytes(bytes)) / 32_768.0 * 230.0;
            let tile = (along([a, b]).round(), along([c, d]).round());
            let at = (column(tile.0).unwrap_or(0), column(tile.1).unwrap_or(0));
            let mild = planet.year_at(tile.0, tile.1, 0.0).warmest() > 9.0;
            if mild && planet.spacious(at) {
                self.put(planet, tile, FREE);
                self.camera.fly(planet, tile, AROUND);
                return;
            }
        }
    }

    /// Shows another cause of the biomes.
    fn turn(&mut self, planet: &Planet, layer: Layer) {
        self.layer = layer;
        self.cause = (layer != Layer::Regions).then(|| {
            let colors =
                columns().flat_map(|(x, y)| -> [u8; 4] { layer.color(planet, x, y).into() });
            texture(SIDE, &colors.collect::<Vec<u8>>())
        });
        self.flow = layer.field(planet).map(Flow::new);
    }

    /// Starts to make the ground at the pin.
    fn start(&mut self, planet: &Arc<Planet>) {
        let Some(pin) = &self.pin else {
            return;
        };
        let (place, around) = (pin.place, pin.around);
        let region = self.sheets.region(region_of(planet, place));
        let (send, ready) = channel();
        let maker = Arc::clone(planet);
        let progress = Arc::new(Progress::ground());
        let bar = Bar::new(Arc::clone(&progress));
        std::thread::spawn(move || {
            let atlas = settle(&maker, place, around, region, progress);
            let world = World::new(&atlas);
            send.send((atlas, world))
        });
        self.starting = Some((ready, bar));
    }

    /// Starts at once where the pin is, to check that everything works.
    pub fn hurry(&mut self, planet: &Arc<Planet>) {
        if self.starting.is_none() {
            self.start(planet);
        }
    }

    /// The ground that was asked for, once it is made.
    pub fn ready(&mut self) -> Option<Ready> {
        match self.starting.as_ref()?.0.try_recv() {
            Ok(ready) => Some(ready),
            Err(TryRecvError::Empty) => {
                // Without a graphics card, drawing the map over and over would slow the ground down.
                std::thread::sleep(REST);
                None
            }
            Err(TryRecvError::Disconnected) => {
                self.starting = None;
                None
            }
        }
    }

    /// Goes one step back. Gives false if there is none left.
    fn back(&mut self, planet: &Planet) -> bool {
        if self.starting.take().is_some() {
            return true;
        }
        if self.home.is_some() || self.camera.whole(planet) {
            return false;
        }
        self.camera
            .fly(planet, self.camera.middle, f32::from(SIDE) * 2.0);
        true
    }

    /// The keys, then the mouse.
    pub fn steer(
        &mut self,
        planet: &Arc<Planet>,
        keys: &Keys,
        (notches, mouse): (f32, Point),
        dt: f32,
    ) -> Option<Wish> {
        let moved = (mouse.0 - self.mouse.0, mouse.1 - self.mouse.1);
        self.mouse = mouse;
        self.since += dt;
        let held = keys.way(is_key_down);
        let waits = self.home.is_some();
        let fixed = [
            (KeyCode::Enter, Wish::Start),
            (KeyCode::KpEnter, Wish::Start),
            (KeyCode::Escape, Wish::Back),
        ]
        .map(|(key, wish)| (is_key_pressed(key), wish));
        // A key must not lose the game that waits.
        let chosen = [
            (true, Action::Random, Wish::Random),
            (!waits, Action::NewPlanet, Wish::Planet),
            (!waits, Action::Earth, Wish::Earth),
            (waits, Action::Planet, Wish::Back),
        ]
        .map(|(can, action, wish)| (can && keys.pressed(action), wish));
        let mut wish = fixed
            .into_iter()
            .chain(chosen)
            .find_map(|(asked, wish)| asked.then_some(wish));
        if is_mouse_button_pressed(MouseButton::Left) {
            if let Some(button) = self.button(mouse) {
                wish = Some(button);
            } else if self.starting.is_none() && !self.covered(mouse) {
                self.pressed = Some((mouse, false));
            }
        }
        if self.starting.is_none() {
            if notches != 0.0 {
                self.camera.push(notches * 0.5, mouse);
            }
            if let Some((x, y)) = held {
                let step = PAN * dpi() * dt;
                let way = (f32::from(x) * -step, f32::from(y) * -step);
                self.camera.drag(planet, way);
            }
            self.grab(planet, mouse, moved);
            if keys.pressed(Action::Next) {
                self.turn(planet, self.layer.next());
            }
        }
        self.camera.tick(planet, screen(), dt);
        // The ground needs all the cores while it is being made.
        let drawing = self.starting.is_none();
        self.sheets.tick(planet, &self.camera, drawing, dt);
        if let Some(pin) = &mut self.pin {
            // Seen from closer, the pin means this very place.
            pin.around = pin.around.min(self.camera.grain() * MISS * dpi());
        }
        if let Some(flow) = &mut self.flow {
            flow.tick(dt);
        }
        match wish? {
            Wish::Start if self.starting.is_none() => self.start(planet),
            Wish::Random if self.starting.is_none() => self.wander(planet),
            Wish::Back if self.back(planet) => {}
            Wish::Show(layer) => self.turn(planet, layer),
            Wish::Start | Wish::Random => {}
            wish => return Some(wish),
        }
        None
    }

    /// Drags the map, or puts the pin down where the mouse has not moved.
    fn grab(&mut self, planet: &Planet, mouse: Point, moved: Point) {
        let Some((from, dragged)) = self.pressed else {
            return;
        };
        let away = length(mouse.0 - from.0, mouse.1 - from.1);
        if is_mouse_button_down(MouseButton::Left) {
            if dragged {
                self.camera.drag(planet, moved);
            } else if away > STILL * dpi() {
                self.camera
                    .drag(planet, (mouse.0 - from.0, mouse.1 - from.1));
                self.pressed = Some((from, true));
            }
        }
        if is_mouse_button_released(MouseButton::Left) {
            self.pressed = None;
            if dragged {
                return;
            }
            if self.since < TWICE {
                self.camera.push(2.0, mouse);
                self.since = TWICE;
                return;
            }
            self.since = 0.0;
            let around = (self.camera.grain() * MISS * dpi()).min(FREE);
            let place = self.camera.place(planet, mouse);
            self.put(planet, place, around);
        }
    }

    fn button(&self, mouse: Point) -> Option<Wish> {
        self.buttons
            .iter()
            .find(|(_, [x, y, wide, high])| {
                (*x..x + wide).contains(&mouse.0) && (*y..y + high).contains(&mouse.1)
            })
            .map(|(wish, _)| *wish)
    }

    /// Whether the card about the pin or the list of maps hides the map there.
    fn covered(&self, (x, y): Point) -> bool {
        let right = x > (MARGIN + FILTERS).mul_add(-dpi(), screen_width());
        let listed = right && y / dpi() < MARGIN + self.filters;
        let (x, y) = (x / dpi() - MARGIN, y / dpi() - MARGIN);
        listed || (x < CARD && y < self.card)
    }

    pub fn draw(&mut self, planet: &Planet, debug: bool, keys: &Keys) {
        clear_background(INK);
        self.sheets.draw(planet, &self.camera);
        let whole = [-256.5, -256.5, 255.5, 255.5];
        if let Some(cause) = &self.cause {
            lay(cause, whole, 1.0, (planet, &self.camera));
        }
        if let Some(flow) = &self.flow {
            lay(&flow.texture, whole, 1.0, (planet, &self.camera));
        }
        self.arrows(planet);
        if let Some(place) = self.home {
            let (x, y) = self.camera.point(planet, place);
            plate("You are here", x / dpi() + 12.0, y / dpi() - 12.0, WHITE);
            draw_circle(x, y, 6.0 * dpi(), INK);
            draw_circle(x, y, 4.0 * dpi(), WHITE);
        }
        if let Some(pin) = &self.pin {
            let point = self.camera.point(planet, pin.place);
            needle(point);
            if let Some((x, y)) = edge(point) {
                plate(AWAY, x, y, GOLD);
            }
        }
        self.buttons.clear();
        self.card(planet);
        self.keys(planet, debug, keys);
        self.ruler();
        self.filters = 0.0;
        // The ground that is being made needs the attention, and the cores.
        if self.starting.is_none() {
            self.filters(keys.name(Action::Next));
        }
        if debug {
            self.causes();
        }
        self.hint(planet);
    }

    /// The name of the ground under the mouse.
    fn hint(&self, planet: &Planet) {
        let over = self.button(self.mouse).is_some() || self.covered(self.mouse);
        let over = over || self.starting.is_some();
        if over || self.pressed.is_some_and(|(_, dragged)| dragged) {
            return;
        }
        let place = self.camera.place(planet, self.mouse);
        if within(place) {
            let tile = (column(place.0).unwrap_or(0), column(place.1).unwrap_or(0));
            let dry = planet.tile(tile.0, tile.1).filter(|t| !t.region.ocean());
            let climate = dry.and_then(|_| planet.climate(tile.0, tile.1));
            let name = climate
                .filter(|_| self.layer == Layer::Climate)
                .map_or_else(
                    || self.ground(planet, place).name,
                    |climate| climate.card().1,
                );
            let (x, y) = (self.mouse.0 / dpi(), self.mouse.1 / dpi());
            let wide = letters(name);
            let x = (x + 16.0).min(screen_width() / dpi() - wide - MARGIN);
            plate(name, x, y + 14.0, WHITE);
        }
    }

    /// What the player should know about the pin, and the button that starts the game.
    fn card(&mut self, planet: &Planet) {
        let (x, mut y) = (MARGIN, MARGIN);
        let lines = self.pin.as_ref().map_or(1, |pin| pin.lines.len());
        let rows = f32::from(u8::try_from(lines).unwrap_or(0));
        let high = if self.pin.is_some() { 142.0 } else { 62.0 };
        self.card = rows.mul_add(24.0, high);
        panel(x, y, CARD, self.card);
        let title = if planet.real {
            "Earth".to_owned()
        } else {
            format!("Planet {:05}", planet.seed)
        };
        label(&title, x + 14.0, y + 26.0, Color::from_hex(0x9d_b4_b2));
        y += 52.0;
        let Some(pin) = &self.pin else {
            label("Click on land to start there", x + 14.0, y, WHITE);
            return;
        };
        // It tells about the pin, which may be out of view, and not about the mouse.
        let away = edge(self.camera.point(planet, pin.place)).is_some();
        let title = if away {
            "Your start, out of view"
        } else {
            "Your start, at the pin"
        };
        label(title, x + 14.0, y, Color::from_hex(0x9d_b4_b2));
        y += 22.0;
        label(pin.name, x + 14.0, y, GOLD);
        for line in &pin.lines {
            y += 24.0;
            label(line, x + 14.0, y, WHITE);
        }
        y += 18.0;
        let text = if self.starting.is_some() {
            "Creating the ground..."
        } else {
            "Start here        Enter"
        };
        self.press(Wish::Start, text, [x + 12.0, y, CARD - 24.0, 36.0]);
        if let Some((_, bar)) = &mut self.starting {
            bar.draw([x + 12.0, y + 36.0, CARD - 24.0, 8.0]);
        }
    }

    /// A button with its words.
    fn press(&mut self, wish: Wish, text: &str, [x, y, wide, high]: [f32; 4]) {
        let d = dpi();
        let place = [x * d, y * d, wide * d, high * d];
        self.buttons.push((wish, place));
        let over = self.button(self.mouse) == Some(wish);
        let (back, ink) = match (wish, over) {
            (Wish::Start, _) if self.starting.is_some() => (EDGE, WHITE),
            (Wish::Start, false) => (GOLD, INK),
            (Wish::Start, true) => (WHITE, INK),
            (Wish::Show(layer), false) if layer == self.layer => (BLANK, GOLD),
            (Wish::Show(_), false) => (BLANK, WHITE),
            (Wish::Show(layer), true) if layer == self.layer => (EDGE, GOLD),
            (_, true) => (EDGE, WHITE),
            (_, false) => (Color::new(INK.r, INK.g, INK.b, 0.8), WHITE),
        };
        draw_rectangle(x * d, y * d, wide * d, high * d, back);
        label(text, x + 12.0, high.mul_add(0.5, y) + 6.0, ink);
    }

    /// The other things that the player can do, along the bottom.
    fn keys(&mut self, planet: &Planet, debug: bool, own: &Keys) {
        let y = screen_height() / dpi() - MARGIN - 32.0;
        let mut x = MARGIN;
        // While a game waits, only the mouse can leave it for another planet.
        let planet_hint = |action, text: &str| {
            if self.home.is_some() {
                text.to_owned()
            } else {
                own.hint(action, text)
            }
        };
        let mut keys = vec![
            (Wish::Random, own.hint(Action::Random, "Random place")),
            (Wish::Planet, planet_hint(Action::NewPlanet, "New planet")),
        ];
        if !planet.real {
            keys.push((Wish::Earth, planet_hint(Action::Earth, "Earth")));
        }
        let back = if self.starting.is_some() {
            keys.clear();
            "Esc  Cancel"
        } else if self.home.is_some() {
            "Esc  Back to the game"
        } else if self.camera.whole(planet) {
            "Esc  Menu"
        } else {
            "Esc  Whole planet"
        };
        keys.push((Wish::Back, back.to_owned()));
        if debug {
            keys.push((Wish::Debug, own.hint(Action::Debug, "Close debug")));
        }
        for (wish, text) in keys {
            let wide = letters(&text);
            self.press(wish, &text, [x, y, wide, 32.0]);
            x += wide + 8.0;
        }
        if self.camera.whole(planet) && self.starting.is_none() {
            let text = "Scroll to zoom, drag to move, click to choose";
            plate(text, MARGIN, y - 38.0, WHITE);
        }
    }

    /// A length to compare with.
    fn ruler(&self) {
        let d = dpi();
        let each = self.camera.grain() * d / 1_000.0;
        let mut length = 0.1_f32;
        for step in [2.0, 2.5, 2.0].into_iter().cycle().take(18) {
            if length * step / each > 150.0 {
                break;
            }
            length *= step;
        }
        let wide = length / each;
        let (x, y) = (
            screen_width() / d - MARGIN - wide.max(80.0) - 20.0,
            screen_height() / d - MARGIN - 40.0,
        );
        panel(x, y, wide.max(80.0) + 20.0, 40.0);
        label(
            &format!("{} km", (length * 10.0).round() / 10.0),
            x + 10.0,
            y + 20.0,
            WHITE,
        );
        draw_rectangle((x + 10.0) * d, (y + 28.0) * d, wide * d, 3.0 * d, WHITE);
    }

    /// All the facts about the pin.
    fn causes(&self) {
        let x = screen_width() / dpi() - 2.0f32.mul_add(MARGIN, FILTERS) - PANEL;
        let lines = f32::from(u8::try_from(self.facts.len()).unwrap_or(0));
        panel(x, MARGIN, PANEL, lines.mul_add(23.0, 62.0));
        let x = x + 14.0;
        let mut line = MARGIN + 26.0;
        let (wide, high) = self.camera.span();
        let (u, v) = self.camera.middle;
        for text in [
            format!("View  {u:.2}, {v:.2}"),
            format!(
                "{:.0} x {:.0} km{}",
                wide * 81.92,
                high * 81.92,
                if self.sheets.busy() { ", drawing" } else { "" }
            ),
        ]
        .iter()
        .chain(&self.facts)
        {
            label(text, x, line, WHITE);
            line += 23.0;
        }
    }

    /// The way of the plates.
    fn arrows(&self, planet: &Planet) {
        let d = dpi();
        for (x, y) in columns().filter(|(x, y)| {
            x.abs().max(y.abs()) < 240
                && x.rem_euclid(ARROWS) == ARROWS.div_euclid(2)
                && y.rem_euclid(ARROWS) == ARROWS.div_euclid(2)
        }) {
            let Some((east, south)) = self.layer.drift(planet, x, y) else {
                continue;
            };
            let (x, y) = self.camera.point(planet, (f32::from(x), f32::from(y)));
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

    /// The maps to choose from, and how to read the one that shows.
    fn filters(&mut self, turn: &str) {
        let d = dpi();
        let x = screen_width() / d - MARGIN - FILTERS;
        let note = match self.layer.legend() {
            Legend::Note(_) => 30.0,
            Legend::Scale(..) | Legend::Kinds(_) => 54.0,
            Legend::Climates => {
                let lines = u8::try_from(self.climates.len()).unwrap_or(0);
                f32::from(lines).mul_add(22.0, 30.0)
            }
        };
        let rows = f32::from(u8::try_from(Layer::ALL.len()).unwrap_or(0));
        self.filters = rows.mul_add(ROW, 20.0) + note;
        panel(x, MARGIN, FILTERS, self.filters);
        let mut y = MARGIN + 6.0;
        for layer in Layer::ALL {
            let key = if layer == self.layer.next() {
                turn
            } else {
                " "
            };
            let text = format!("{key}  {}", layer.name());
            self.press(Wish::Show(layer), &text, [x + 2.0, y, FILTERS - 4.0, ROW]);
            y += ROW;
        }
        let (x, wide) = (x + 14.0, FILTERS - 28.0);
        y += 24.0;
        let square = |x: f32, y: f32, color| {
            let color = Color::from_hex(color);
            draw_rectangle(x * d, (y - 11.0) * d, 11.0 * d, 11.0 * d, color);
        };
        match self.layer.legend() {
            Legend::Note(text) => label(text, x, y, WHITE),
            Legend::Scale(scale, low, high) => {
                let step = wide / 40.0;
                for part in 0..40_u8 {
                    let part = f32::from(part);
                    let x = part.mul_add(step, x) * d;
                    let color = along(scale, part / 39.0);
                    draw_rectangle(x, (y - 12.0) * d, (step + 0.5) * d, 14.0 * d, color);
                }
                label(low, x, y + 22.0, WHITE);
                let end = x + wide + 22.0 - letters(high);
                label(high, end, y + 22.0, WHITE);
            }
            Legend::Climates => {
                label("Point at the land for a name", x, y, WHITE);
                for climate in &self.climates {
                    y += 22.0;
                    let (_, name, color) = climate.card();
                    square(x, y, color);
                    label(name, x + 18.0, y, WHITE);
                }
            }
            Legend::Kinds(kinds) => {
                let places = [(0.0, 0.0), (0.5, 0.0), (0.0, 22.0), (0.5, 22.0)];
                for ((_, color, name), (right, down)) in kinds.into_iter().zip(places) {
                    let x = wide.mul_add(right, x);
                    square(x, y + down, color);
                    label(name, x + 18.0, y + down, WHITE);
                }
            }
        }
    }
}

/// Where to tell about a pin that is out of view: at the edge of the screen on its side.
fn edge((x, y): Point) -> Option<Point> {
    let d = dpi();
    let (x, y) = (x / d, y / d);
    let (wide, high) = (screen_width() / d, screen_height() / d);
    let seen = (0.0..wide).contains(&x) && (0.0..high).contains(&y);
    let most = (wide - letters(AWAY) - MARGIN, high - 110.0);
    (!seen).then(|| {
        (
            x.min(most.0).max(MARGIN.mul_add(2.0, CARD)),
            y.min(most.1).max(MARGIN),
        )
    })
}

/// A pin whose point touches the place.
fn needle((x, y): Point) {
    let d = dpi();
    for (size, color) in [(11.0, INK), (8.5, GOLD)] {
        let size = size * d;
        let top = 22.0f32.mul_add(-d, y);
        draw_circle(x, top, size, color);
        let foot = 11.0f32.mul_add(d, -size).mul_add(-1.6, y);
        draw_triangle(
            vec2(size.mul_add(-0.85, x), size.mul_add(0.52, top)),
            vec2(size.mul_add(0.85, x), size.mul_add(0.52, top)),
            vec2(x, foot),
            color,
        );
    }
    draw_circle(x, 22.0f32.mul_add(-d, y), 3.5 * d, INK);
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
    let (letters, ..) = year.climate().card();
    lines.push(format!("Climate    {letters}"));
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
    lines.push(format!("Rock  {rock}"));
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
    if let Some((letters, ..)) = climates.first().map(|c| c.card()) {
        lines.push(format!("Climate    {letters}"));
    }
    let river = count(&|t| t.river && !t.region.ocean()) >= 1;
    let lake = count(&|t| t.lake && !t.region.salty()) >= 1;
    let water = match (river, lake) {
        (true, true) => "large rivers and lakes",
        (true, false) => "large rivers",
        (false, true) => "lakes",
        (false, false) => "streams at most",
    };
    lines.push(format!("Water    {water}"));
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
