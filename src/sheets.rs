//! The drawings that make up the map of the planet. Closer ones are made on the side when the
//! player looks closer, and lie over the wider ones, so that there is always something to see.

use crate::{
    camera::{Camera, Point, within},
    chart::{self, Chart},
    mapgen::{Atlas, Frame, HIGH, INNER, LIMIT, LOW, Planet, Scene, column, columns},
    overview::scene_color,
    progress::Progress,
    world::Direction,
};
use macroquad::prelude::{Color, DrawTextureParams, FilterMode, Texture2D, draw_texture_ex, vec2};
use std::sync::{
    Arc,
    mpsc::{Receiver, TryRecvError, channel},
};

/// Cells of a region and of a district, and their width in lengths of 80 km.
const SIDE: u16 = 512;
const REGION: f32 = 4.0;
const DISTRICT: f32 = 0.25;
/// Lengths of 80 km on the screen under which regions and districts are drawn.
const NEAR: f32 = 4.5;
const CLOSE: f32 = 0.6;
/// The narrowest map drawn from the ground of the planet alone.
const LEAST: f32 = 9.0;
/// Tiles between two regions, for each length of 80 km, and cells between two districts.
const STRIDE: f32 = 3.0;
const STEP: i16 = 24;
/// Drawings made at the same time, drawings kept, and regions kept whole.
const HANDS: usize = 3;
const KEPT: usize = 48;
const WHOLE: usize = 5;
/// Seconds for a drawing to appear.
const FADE: f32 = 0.3;
/// Share of a drawing along its edges that lets the wider one through.
const EDGE: f32 = 0.05;

/// What a drawing shows.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// Some lengths of 80 km around a place.
    Wide(Point, f32),
    Region(Direction),
    /// A cell of the region around a tile.
    District(Direction, Direction),
}

/// A drawing that is ready.
struct Drawn {
    /// Left, top, right and bottom, in tiles of the planet.
    edges: [f32; 4],
    side: u16,
    bytes: Vec<u8>,
    region: Option<(Direction, Arc<Scene>)>,
}

struct Sheet {
    kind: Kind,
    edges: [f32; 4],
    /// Lengths of 80 km from one point to the next.
    grain: f32,
    texture: Texture2D,
    age: f32,
}

pub struct Sheets {
    /// The widest first.
    drawn: Vec<Sheet>,
    jobs: Vec<(Kind, Receiver<Drawn>)>,
    regions: Vec<(Direction, Arc<Scene>)>,
}

fn round(v: f32) -> i16 {
    column(v).unwrap_or(0)
}

/// The closest of the places that lie some steps apart.
fn snapped(v: f32, step: i16, limit: i16) -> i16 {
    let most = limit.div_euclid(step).saturating_mul(step);
    round(v / f32::from(step))
        .saturating_mul(step)
        .clamp(most.saturating_neg(), most)
}

/// The tile whose region holds a place.
pub fn region_of(planet: &Planet, (u, v): Point) -> Direction {
    let step = |stretch: f32| round((stretch * STRIDE).floor()).max(1);
    let y = snapped(v, step(planet.stretch(0).1), LIMIT);
    (snapped(u, step(planet.stretch(y).0), LIMIT), y)
}

/// Where the cells of a region lie.
fn frame_of(planet: &Planet, tile: Direction) -> Frame {
    planet.frame(tile, f32::from(SIDE) / REGION)
}

/// The cell of a region whose district holds a place.
pub fn district_of(planet: &Planet, tile: Direction, place: Point) -> Direction {
    let (x, y) = frame_of(planet, tile).cell(place);
    (snapped(x, STEP, INNER), snapped(y, STEP, INNER))
}

/// How much a point of a drawing counts. The edges fade out.
fn opacity(x: u16, y: u16, side: u16) -> f32 {
    let near = |v: u16| {
        let v = v.min(side.saturating_sub(v).saturating_sub(1));
        (f32::from(v) / (f32::from(side) * EDGE)).min(1.0)
    };
    near(x) * near(y)
}

/// Lets the edges of a drawing fade out.
fn faded(mut bytes: Vec<u8>, side: u16) -> Vec<u8> {
    let places = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
    for (point, (x, y)) in bytes.chunks_exact_mut(4).zip(places) {
        if let Some(last) = point.last_mut() {
            let [.., alpha]: [u8; 4] = Color::new(0.0, 0.0, 0.0, opacity(x, y, side)).into();
            *last = alpha;
        }
    }
    bytes
}

fn edges_of(view: &Scene) -> [f32; 4] {
    let (low, high) = (f32::from(LOW) - 0.5, f32::from(HIGH) + 0.5);
    let ((left, top), (right, down)) = (view.frame.place(low, low), view.frame.place(high, high));
    [left, top, right, down]
}

fn scene_bytes(planet: &Planet, view: &Scene) -> Vec<u8> {
    let colors = columns().flat_map(|at| -> [u8; 4] { scene_color(planet, view, at).into() });
    faded(colors.collect(), SIDE)
}

impl Kind {
    fn draw(self, planet: &Planet, region: Option<Arc<Scene>>) -> Drawn {
        let wide = |tile| region.unwrap_or_else(|| Arc::new(Scene::region(planet, tile)));
        match self {
            Self::Wide(place, width) => {
                let chart = Chart::around(planet, place, width);
                Drawn {
                    edges: chart.edges(),
                    side: chart::SIDE,
                    bytes: faded(chart.bytes(), chart::SIDE),
                    region: None,
                }
            }
            Self::Region(tile) => {
                let view = wide(tile);
                Drawn {
                    edges: edges_of(&view),
                    side: SIDE,
                    bytes: scene_bytes(planet, &view),
                    region: Some((tile, view)),
                }
            }
            Self::District(tile, cell) => {
                let wide = wide(tile);
                let view = wide.closer(planet, cell);
                Drawn {
                    edges: edges_of(&view),
                    side: SIDE,
                    bytes: scene_bytes(planet, &view),
                    region: Some((tile, wide)),
                }
            }
        }
    }

    /// Lengths of 80 km from one point to the next.
    fn grain(self) -> f32 {
        match self {
            Self::Wide(_, width) => width / f32::from(chart::SIDE),
            Self::Region(_) => REGION / f32::from(SIDE),
            Self::District(..) => DISTRICT / f32::from(SIDE),
        }
    }
}

impl Sheets {
    pub fn of(chart: &Chart) -> Self {
        let whole = Sheet {
            kind: Kind::Wide((0.0, 0.0), 512.0),
            edges: chart.edges(),
            grain: 512.0 / f32::from(chart::SIDE),
            texture: texture(chart::SIDE, &chart.bytes()),
            age: FADE,
        };
        Self {
            drawn: vec![whole],
            jobs: Vec::new(),
            regions: Vec::new(),
        }
    }

    pub fn region(&self, tile: Direction) -> Option<Arc<Scene>> {
        let known = self.regions.iter().find(|(at, _)| *at == tile);
        known.map(|(_, view)| Arc::clone(view))
    }

    pub fn busy(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Takes the drawings that are ready, and starts those that are missing if asked for more.
    pub fn tick(&mut self, planet: &Arc<Planet>, camera: &Camera, more: bool, dt: f32) {
        for sheet in &mut self.drawn {
            sheet.age += dt;
        }
        let mut done = Vec::new();
        self.jobs.retain(|(kind, ready)| match ready.try_recv() {
            Ok(drawn) => {
                done.push((*kind, drawn));
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
        });
        for (kind, drawn) in done {
            self.keep(kind, drawn);
        }
        let Some(kind) = self.missing(planet, camera).filter(|_| more) else {
            return;
        };
        let wide = |kind: &Kind| matches!(kind, Kind::Wide(..));
        // A wide map already takes all the cores.
        if self.jobs.len() >= HANDS || self.jobs.iter().any(|(k, _)| wide(k) || wide(&kind)) {
            return;
        }
        let region = match kind {
            Kind::District(tile, _) | Kind::Region(tile) => self.region(tile),
            Kind::Wide(..) => None,
        };
        let (send, ready) = channel();
        let planet = Arc::clone(planet);
        std::thread::spawn(move || send.send(kind.draw(&planet, region)));
        self.jobs.push((kind, ready));
    }

    fn keep(&mut self, kind: Kind, drawn: Drawn) {
        if let Some((tile, view)) = drawn.region {
            if self.region(tile).is_none() {
                self.regions.push((tile, view));
            }
            if self.regions.len() > WHOLE {
                self.regions.remove(0);
            }
        }
        if self.drawn.len() >= KEPT {
            // The map of the planet always stays.
            let old = (1..self.drawn.len())
                .filter_map(|i| Some((i, self.drawn.get(i)?.age)))
                .max_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((old, _)) = old {
                self.drawn.remove(old);
            }
        }
        self.drawn.push(Sheet {
            kind,
            edges: drawn.edges,
            grain: kind.grain(),
            texture: texture(drawn.side, &drawn.bytes),
            age: 0.0,
        });
        self.drawn.sort_by(|a, b| b.grain.total_cmp(&a.grain));
    }

    /// The drawing that the player needs the most and that nobody makes yet.
    fn missing(&self, planet: &Planet, camera: &Camera) -> Option<Kind> {
        let (wide, high) = camera.span();
        let span = wide.max(high);
        let known = |kind: &Kind| {
            self.drawn.iter().any(|s| s.kind == *kind) || self.jobs.iter().any(|(k, _)| k == kind)
        };
        let corner = [(0.0, 0.0), camera.screen].map(|at| camera.place(planet, at));
        let [(left, top), (right, down)] = corner;
        // A map of everything that shows, unless there is one that is fine enough.
        let covered = self.drawn.iter().any(|sheet| {
            let [l, t, r, d] = sheet.edges;
            let ends = |v: f32| v.clamp(-256.0, 255.0);
            let (across, down_) = ((r - l) * EDGE, (d - t) * EDGE);
            sheet.grain * camera.scale <= 2.2
                && l + across <= ends(left)
                && t + down_ <= ends(top)
                && r - across >= ends(right)
                && d - down_ >= ends(down)
        });
        let width = (span * 1.3).clamp(LEAST, 512.0);
        if !covered && span > NEAR * 0.75 && span < 300.0 {
            return Some(Kind::Wide(camera.middle, width)).filter(|k| !known(k));
        }
        if span > NEAR {
            return None;
        }
        // Places all over the screen, from its middle outward.
        let mut places: Vec<(f32, Point)> = (0..=6_u8)
            .flat_map(|j| (0..=6_u8).map(move |i| (f32::from(i) / 6.0, f32::from(j) / 6.0)))
            .map(|(x, y)| {
                let away = (x - 0.5).mul_add(x - 0.5, (y - 0.5) * (y - 0.5));
                (
                    away,
                    (
                        (right - left).mul_add(x, left),
                        (down - top).mul_add(y, top),
                    ),
                )
            })
            .filter(|(_, place)| within(*place))
            .collect();
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        let tiles = places
            .iter()
            .map(|(_, place)| (region_of(planet, *place), *place));
        let district = |(tile, place)| Kind::District(tile, district_of(planet, tile, place));
        tiles
            .clone()
            .map(|(tile, _)| Kind::Region(tile))
            .find(|kind| !known(kind))
            .or_else(|| {
                tiles
                    .filter(|_| span <= CLOSE)
                    .map(district)
                    .find(|kind| !known(kind))
            })
    }

    pub fn draw(&self, planet: &Planet, camera: &Camera) {
        for sheet in &self.drawn {
            let seen = (sheet.grain.mul_add(camera.scale, -0.3) / 0.25).clamp(0.0, 1.0);
            let whole = self.drawn.first().is_some_and(|s| s.kind == sheet.kind);
            let alpha = if whole {
                1.0
            } else {
                seen * (sheet.age / FADE).min(1.0)
            };
            lay(&sheet.texture, sheet.edges, alpha, (planet, camera));
        }
    }
}

/// Draws a picture over the places that it shows.
pub fn lay(
    texture: &Texture2D,
    [left, top, right, down]: [f32; 4],
    alpha: f32,
    (planet, camera): (&Planet, &Camera),
) {
    let (x, y) = camera.point(planet, (left, top));
    let (u, v) = camera.point(planet, (right, down));
    let away = u < 0.0 || v < 0.0 || x > camera.screen.0 || y > camera.screen.1;
    if away || alpha <= 0.0 {
        return;
    }
    let size = DrawTextureParams {
        dest_size: Some(vec2(u - x, v - y)),
        ..DrawTextureParams::default()
    };
    draw_texture_ex(texture, x, y, Color::new(1.0, 1.0, 1.0, alpha), size);
}

pub fn texture(side: u16, bytes: &[u8]) -> Texture2D {
    let texture = Texture2D::from_rgba8(side, side, bytes);
    texture.set_filter(FilterMode::Linear);
    texture
}

/// Finds the ground to live on, as close as possible to a chosen place. The further the player was
/// when they chose it, in meters, the more freely a good place is looked for around it.
pub fn settle(
    planet: &Arc<Planet>,
    place: Point,
    around: f32,
    region: Option<Arc<Scene>>,
    progress: Arc<Progress>,
) -> Atlas {
    let tile = region_of(planet, place);
    let wide = region.unwrap_or_else(|| Arc::new(Scene::region(planet, tile)));
    let near = |(x, y): Point| {
        let inside = |v: f32| round(v).clamp(INNER.saturating_neg(), INNER);
        (inside(x), inside(y))
    };
    let free = round((around / wide.size).min(f32::from(INNER)));
    let place = if free >= 2 {
        let (x, y) = wide.suggest_near(planet, near(wide.frame.cell(place)), free);
        wide.frame.place(f32::from(x), f32::from(y))
    } else {
        place
    };
    let close = wide.closer(planet, district_of(planet, tile, place));
    let spot = near(close.frame.cell(place));
    let free = round((around / close.size).min(60.0));
    let spot = if free >= 3 {
        close.suggest_near(planet, spot, free)
    } else {
        spot
    };
    let spot = if close.habitable(spot) {
        spot
    } else {
        close.suggest(planet)
    };
    Atlas::new(Arc::clone(planet), wide, close, spot, progress)
}
