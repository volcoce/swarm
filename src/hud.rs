//! What is written over the game. The player sees the season and the weather, and the name of what
//! they point at. Everything else only shows while debugging.

use crate::{
    keys::{Action, Keys},
    lay::Lay,
    mapgen::{AREA, length},
    player::Player,
    scape::Facing,
    sky::{Fall, Sky, wind_name},
    view::{GOLD, INK, WHITE, dpi, label, moisture_of, soil_of},
    world::{BOTTOM, Cell, Region, TOP, World},
};
use macroquad::prelude::{
    Color, draw_circle, draw_rectangle, draw_triangle, get_fps, get_frame_time, screen_height,
    screen_width, vec2,
};
use std::f32::consts::FRAC_1_SQRT_2;

/// Levels listed above and below the viewed one.
const RUNGS: i16 = 7;
const MARGIN: f32 = 14.0;
/// Seconds that the mouse rests before the name shows, and that it stays.
const REST: f32 = 0.2;
const STAY: f32 = 5.0;
/// Seconds in another biome before its name shows, and that it stays.
const ENTER: f32 = 1.5;
const BANNER: f32 = 4.0;
/// Seconds that the way to the controls shows when a game starts.
const WELCOME: f32 = 12.0;
/// Seconds that the reason of a stop shows.
pub const TOLD: f32 = 4.0;
/// Half the width of the compass.
const ROSE: f32 = 33.0;
const DIM: Color = Color::from_hex(0x9d_b4_b2);

/// Width of a line of text with the space around it.
pub fn letters(text: &str) -> f32 {
    let count = u8::try_from(text.chars().count()).unwrap_or(u8::MAX);
    f32::from(count).mul_add(9.0, 22.0)
}

/// A dark background that lets the ground show through.
pub fn panel(x: f32, y: f32, wide: f32, high: f32) {
    let d = dpi();
    let color = Color::new(INK.r, INK.g, INK.b, 0.82);
    draw_rectangle(x * d, y * d, wide * d, high * d, color);
}

/// A line of text on its background.
pub fn plate(text: &str, x: f32, y: f32, color: Color) {
    panel(x, y, letters(text), 30.0);
    label(text, x + 11.0, y + 20.0, color);
}

/// How deep and how fast the water of a cell is, and whether the player swims there.
fn water_of(world: &World, cell: Cell) -> String {
    let (east, south) = world.current(cell);
    let swims = if world.afloat(cell) { ", swims" } else { "" };
    let (depth, speed) = (world.depth(cell), length(east, south));
    format!("{depth:.1} m deep, {speed:.1} m/s{swims}")
}

/// How long the sun is up, and how the ground of a cell lies to it.
fn sun_of(world: &World, cell: Cell) -> String {
    let side = match world.column(cell.0, cell.1).map_or(0, |c| c.facing) {
        0 => "",
        1.. => ", slope in the sun",
        _ => ", slope in the shade",
    };
    format!("{:.1} h of sun{side}", world.sky.daylight())
}

#[derive(Default)]
pub struct Hud {
    pub debug: bool,
    /// What is being made on the side.
    pub busy: &'static str,
    /// Seconds since a way was found to be blocked.
    pub blocked: f32,
    /// Why the player has stopped, and for how many more seconds it shows.
    pub notice: Option<(&'static str, f32)>,
    /// The biome that was shown last, the one where the player is, and for how long.
    known: Option<Region>,
    here: Option<Region>,
    time: f32,
    /// What is left of the name of the biome.
    banner: f32,
    mouse: (f32, f32),
    /// Seconds since the mouse moved.
    still: f32,
    /// Seconds since the game started.
    clock: f32,
}

/// What the hud tells about the view.
pub struct Sight<'a> {
    pub zoom: f32,
    pub level: i16,
    /// Whether the ground is cut at a chosen level.
    pub cut: bool,
    /// The name of what is under the mouse, and its cell.
    pub words: &'a str,
    pub cell: Option<Cell>,
    pub facing: Facing,
    pub lay: Lay,
    pub keys: &'a Keys,
}

impl Hud {
    pub fn tick(&mut self, world: &World, player: &Player, mouse: (f32, f32), dt: f32) {
        self.clock += dt;
        self.blocked = (self.blocked - dt).max(0.0);
        self.notice = self
            .notice
            .map(|(why, left)| (why, left - dt))
            .filter(|(_, left)| *left > 0.0);
        self.banner = (self.banner - dt).max(0.0);
        self.still += dt;
        if mouse != self.mouse {
            (self.mouse, self.still) = (mouse, 0.0);
        }
        let Cell(x, y, _) = player.cell;
        let here = world.region(x, y).filter(|_| world.outdoors(player.cell));
        if here != self.here {
            (self.here, self.time) = (here, 0.0);
        }
        self.time += dt;
        if self.time > ENTER && here.is_some() && here != self.known {
            (self.known, self.banner) = (here, BANNER);
        }
    }

    pub fn draw(&self, world: &World, player: &Player, sight: &Sight) {
        plate(&weather(world, player), MARGIN, MARGIN, WHITE);
        compass(sight.facing, sight.lay);
        if self.debug {
            self.report(world, player, sight);
        }
        if self.debug || sight.cut {
            ladder(world, player, sight.level);
        }
        let (wide, high) = (screen_width() / dpi(), screen_height() / dpi());
        if let Some(region) = self.known.filter(|_| self.banner > 0.0 && !self.debug) {
            let fade = self.banner.min(1.0);
            let name = region.name();
            let size = letters(name);
            let x = (wide - size) * 0.5;
            let back = Color::new(INK.r, INK.g, INK.b, 0.82 * fade);
            let d = dpi();
            draw_rectangle(x * d, 52.0 * d, size * d, 30.0 * d, back);
            label(name, x + 11.0, 72.0, Color { a: fade, ..GOLD });
        }
        if let Some((why, _)) = self.notice {
            plate(why, (wide - letters(why)) * 0.5, high - 84.0, GOLD);
        }
        let pointed = (REST..STAY).contains(&self.still) && !sight.words.is_empty();
        let text = if self.blocked > 0.0 {
            Some(("No way there", GOLD))
        } else {
            (pointed && !self.debug).then_some((sight.words, WHITE))
        };
        if let Some((text, color)) = text {
            let (x, y) = (self.mouse.0 / dpi(), self.mouse.1 / dpi());
            let x = (x + 18.0).min(wide - letters(text) - MARGIN);
            plate(text, x, (y + 16.0).min(high - 44.0), color);
        }
        if self.clock < WELCOME && !self.debug {
            let text = sight.keys.hint(Action::Controls, "Controls");
            plate(&text, wide - letters(&text) - MARGIN, high - 44.0, WHITE);
        }
    }

    /// All that the game knows about the player and about the ground under the mouse.
    fn report(&self, world: &World, player: &Player, sight: &Sight) {
        let Cell(x, y, level) = player.cell;
        let (east, south) = world.way(x, y);
        let sky = &world.sky;
        let meters = |level: i16| f32::from(level.saturating_add(world.datum)) * AREA;
        let place = [world.place.tile, world.place.region, world.place.district];
        let place = place.map(|(x, y)| format!("{x},{y}")).join(",");
        let (climate, _, _) = sky.climate(level).card();
        let band = world.band(player.cell);
        let pointed = sight.cell.map_or_else(
            || "nothing".to_owned(),
            |Cell(x, y, z)| {
                let (east, south) = world.way(x, y);
                format!("{east}, {south}, {} m", meters(z))
            },
        );
        let under = sight.cell.and_then(|Cell(x, y, _)| world.column(x, y));
        let rows = [
            ("Frames", frames(sight.zoom)),
            ("Making", self.busy.to_owned()),
            ("Seed", world.anchor.seed.to_string()),
            ("Start", place),
            (
                "Place",
                format!("{east}, {south}, level {}", world.rung(level)),
            ),
            ("Plot", format!("{}, {}", world.middle.0, world.middle.1)),
            ("Height", format!("{} m above the sea", meters(level))),
            ("Steps", player.steps.to_string()),
            (
                "Biome",
                world.region(x, y).map_or("", Region::name).to_owned(),
            ),
            ("Climate", climate.to_owned()),
            ("Date", sky.calendar()),
            ("Time", format!("x{}", sky.speed())),
            (
                "Wind",
                wind_name(sky.wind()).trim_start_matches("Wind ").to_owned(),
            ),
            ("Air", air_of(sky, level)),
            ("Rain", format!("{:.1} mm an hour", sky.shower())),
            (
                "Snow",
                format!("{:.0} mm, ice {:.0} cm", band.snow, band.ice),
            ),
            ("Day", sun_of(world, player.cell)),
            ("River", river_of(world, player.cell)),
            ("Water", water_of(world, player.cell)),
            ("", String::new()),
            ("Mouse", pointed),
            ("Ground", sight.words.to_owned()),
            (
                "Soil",
                sight
                    .cell
                    .map_or_else(String::new, |cell| soil_of(world, cell)),
            ),
            (
                "Moisture",
                sight
                    .cell
                    .map_or_else(String::new, |cell| moisture_of(world, cell)),
            ),
            (
                "Step",
                sight
                    .cell
                    .map_or_else(String::new, |cell| pace(world, cell)),
            ),
            (
                "Biome",
                under.map_or("", |column| column.region.name()).to_owned(),
            ),
            (
                "Rock",
                under.map_or_else(String::new, |column| format!("{:?}", column.province)),
            ),
            ("", String::new()),
            (sight.keys.name(Action::Faster), "Time faster".to_owned()),
            (sight.keys.name(Action::Grid), "Grid".to_owned()),
            (
                sight.keys.name(Action::Higher),
                "Cut a level higher".to_owned(),
            ),
            (sight.keys.name(Action::Debug), "Close debug".to_owned()),
        ];
        let count = f32::from(u8::try_from(rows.len()).unwrap_or(0));
        let widest = rows
            .iter()
            .map(|(_, text)| letters(text))
            .fold(300.0, f32::max);
        panel(MARGIN, 52.0, widest + 84.0, count.mul_add(21.0, 16.0));
        let mut line = 76.0;
        for (name, text) in &rows {
            label(name, MARGIN + 12.0, line, DIM);
            label(text, MARGIN + 92.0, line, WHITE);
            line += 21.0;
        }
    }
}

/// Where the north is, in the upper right corner. The letters stay, and only the needle turns.
fn compass(facing: Facing, lay: Lay) {
    let scale = dpi();
    let (x, y) = (screen_width() / scale - MARGIN - ROSE, MARGIN + ROSE);
    let back = Color::new(INK.r, INK.g, INK.b, 0.82);
    draw_circle(x * scale, y * scale, ROSE * scale, back);
    for (name, (u, v)) in [
        ("N", (0.0_f32, -1.0_f32)),
        ("E", (1.0, 0.0)),
        ("S", (0.0, 1.0)),
        ("W", (-1.0, 0.0)),
    ] {
        let ink = if name == "N" { GOLD } else { DIM };
        let (left, base) = (u.mul_add(23.0, x) - 4.0, v.mul_add(23.0, y) + 6.0);
        label(name, left, base, ink);
    }
    let (u, v) = facing.stream((0.0, -1.0));
    let (u, v) = match lay {
        Lay::Square => (u, v),
        Lay::Diamond => ((u - v) * FRAC_1_SQRT_2, (u + v) * FRAC_1_SQRT_2),
    };
    let at = |along: f32, aside: f32| {
        vec2(
            u.mul_add(along, v.mul_add(-aside, x)) * scale,
            v.mul_add(along, u.mul_add(aside, y)) * scale,
        )
    };
    draw_triangle(
        at(14.0, 0.0),
        at(0.0, 4.5),
        at(0.0, -4.5),
        Color::from_hex(0xf4_81_62),
    );
    draw_triangle(at(-14.0, 0.0), at(0.0, 4.5), at(0.0, -4.5), WHITE);
}

/// How fast the images follow each other, and how close the view is.
fn frames(zoom: f32) -> String {
    let (count, time) = (get_fps(), get_frame_time() * 1_000.0);
    format!("{count} FPS, {time:.0} ms, zoom {:.0} %", zoom * 100.0)
}

/// How humid the air of a level is, and where its water would fall out as dew.
fn air_of(sky: &Sky, level: i16) -> String {
    let (humid, dew) = (
        sky.humidity(level) * 100.0,
        sky.dew_point(level).round() + 0.0,
    );
    format!("{humid:.0} % humid, dew point {dew} °C")
}

/// How high the closest river stands, and the water below the ground.
fn river_of(world: &World, cell: Cell) -> String {
    let stage = world.river(cell);
    let stage = stage.map_or_else(|| "none".to_owned(), |stage| format!("stage {stage:.1}"));
    format!("{stage}, water table {:.1}", world.sky.table())
}

/// How much longer a step onto a cell takes, and how soft the ground is.
fn pace(world: &World, cell: Cell) -> String {
    let (toll, mud) = (world.toll(cell), world.mud(cell) * 100.0);
    format!("x{toll:.1} the time, mud {mud:.0} %")
}

/// The season, the temperature and what falls from the sky, in a few words.
fn weather(world: &World, player: &Player) -> String {
    let (sky, level) = (&world.sky, player.cell.2);
    let warmth = sky.warmth(level).round() + 0.0;
    let mut text = format!("{}   {warmth} °C", sky.season());
    let fall = match (sky.storm(level), sky.fall(level)) {
        (Some(storm), _) => storm.name(),
        (None, Fall::None) if world.fog(player.cell) > 0.25 => "Fog",
        (None, Fall::None) => "",
        (None, Fall::Rain) => "Rain",
        (None, Fall::Snow) => "Snow",
    };
    let river = match world.river(player.cell) {
        Some(stage) if stage >= 1.0 => "River in flood",
        _ => "",
    };
    let speed = match sky.speed() {
        1 => String::new(),
        speed => format!("Time x{speed}"),
    };
    for part in [fall, river, &speed] {
        if !part.is_empty() {
            text.push_str("   ");
            text.push_str(part);
        }
    }
    text
}

fn level_name(level: i16) -> String {
    if level > 0 {
        format!("+{level}")
    } else {
        level.to_string()
    }
}

/// The levels around the viewed one, which is lit, with a dot for that of the player.
fn ladder(world: &World, player: &Player, level: i16) {
    let d = dpi();
    let x = screen_width() / d - 80.0;
    let rows = f32::from(RUNGS).mul_add(2.0, 1.0);
    let top = ROSE.mul_add(2.0, MARGIN * 2.0);
    panel(x, top, 66.0, 24.0f32.mul_add(rows, 12.0));
    let mut y = top + 6.0;
    for z in (level.saturating_sub(RUNGS)..=level.saturating_add(RUNGS)).rev() {
        if (BOTTOM..=TOP).contains(&z) {
            let viewed = z == level;
            if viewed {
                draw_rectangle((x + 6.0) * d, y * d, 54.0 * d, 24.0 * d, GOLD);
            }
            let color = if viewed { INK } else { WHITE };
            label(&level_name(world.rung(z)), x + 14.0, y + 18.0, color);
            if z == player.cell.2 {
                draw_circle((x + 48.0) * d, (y + 12.0) * d, 4.0 * d, color);
            }
        }
        y += 24.0;
    }
}
