//! Where the map of the planet is looked at from, and how close. Places are in tiles of the
//! planet, and the scale is the width on the screen of 80 km.

use crate::mapgen::{LIMIT, Planet, TILE, length};

/// Tiles along each side of the planet, and the place in the middle.
const SIDE: f32 = 512.0;
const MIDDLE: f32 = -0.5;
/// The least ground that the height of the screen shows, in meters.
const CLOSEST: f32 = 9_000.0;
/// Times that the map gets twice as close in a second, at most.
const RUSH: f32 = 7.0;
/// Times twice as close before the proportions are those of the middle of the screen.
const TRUE: f32 = 3.0;

pub type Point = (f32, f32);

pub struct Camera {
    pub middle: Point,
    pub scale: f32,
    /// Width and height of the screen.
    pub screen: Point,
    /// What is left of the last turn of the wheel, in times twice as close, and where the mouse was.
    push: f32,
    at: Point,
    /// Where the map is moving by itself.
    goal: Option<(Point, f32)>,
}

fn blend(from: f32, to: f32, share: f32) -> f32 {
    (to - from).mul_add(share, from)
}

impl Camera {
    /// The whole planet.
    pub fn of(planet: &Planet, screen: Point) -> Self {
        let mut camera = Self {
            middle: (MIDDLE, MIDDLE),
            scale: 1.0,
            screen,
            push: 0.0,
            at: (0.0, 0.0),
            goal: None,
        };
        camera.scale = camera.widest(planet);
        camera
    }

    /// The scale at which the whole planet fills the screen.
    pub fn widest(&self, planet: &Planet) -> f32 {
        let (across, down) = planet.stretch(0);
        (self.screen.0 * across).min(self.screen.1 * down) / SIDE
    }

    fn closest(&self) -> f32 {
        self.screen.1 * TILE / CLOSEST
    }

    /// Width and height of a tile on the screen. The whole Earth is drawn as a flat map, and its
    /// countries in their true proportions.
    pub fn tile(&self, planet: &Planet) -> Point {
        let row = crate::mapgen::column(self.middle.1).unwrap_or(0);
        let ((wide, _), (own, down)) = (planet.stretch(0), planet.stretch(row));
        let close = (self.scale / self.widest(planet)).log2() / TRUE;
        let across = blend(wide, own, close.clamp(0.0, 1.0));
        (self.scale / across, self.scale / down)
    }

    /// The place at a point of the screen.
    pub fn place(&self, planet: &Planet, (x, y): Point) -> Point {
        let (wide, high) = self.tile(planet);
        (
            self.screen.0.mul_add(-0.5, x) / wide + self.middle.0,
            self.screen.1.mul_add(-0.5, y) / high + self.middle.1,
        )
    }

    /// The point of the screen where a place is shown.
    pub fn point(&self, planet: &Planet, (u, v): Point) -> Point {
        let (wide, high) = self.tile(planet);
        (
            (u - self.middle.0).mul_add(wide, self.screen.0 * 0.5),
            (v - self.middle.1).mul_add(high, self.screen.1 * 0.5),
        )
    }

    /// The ground on the screen, across and down, in lengths of 80 km.
    pub fn span(&self) -> Point {
        (self.screen.0 / self.scale, self.screen.1 / self.scale)
    }

    /// Meters for each point of the screen.
    pub fn grain(&self) -> f32 {
        TILE / self.scale
    }

    pub fn whole(&self, planet: &Planet) -> bool {
        self.scale <= self.widest(planet) * 1.05
    }

    /// Goes closer by some times twice, or further away, around a point that stays in place.
    pub fn push(&mut self, times: f32, at: Point) {
        self.goal = None;
        self.push = (self.push + times).clamp(-2.5, 2.5);
        self.at = at;
    }

    pub fn drag(&mut self, planet: &Planet, (x, y): Point) {
        (self.goal, self.push) = (None, 0.0);
        let (wide, high) = self.tile(planet);
        self.middle.0 -= x / wide;
        self.middle.1 -= y / high;
        self.hold(planet);
    }

    /// Starts to move to a place, until the width of the screen shows some lengths of 80 km.
    pub fn fly(&mut self, planet: &Planet, place: Point, span: f32) {
        let scale = (self.screen.0 / span).clamp(self.widest(planet), self.closest());
        (self.goal, self.push) = (Some((place, scale)), 0.0);
    }

    /// Shows a place at once.
    pub fn jump(&mut self, planet: &Planet, place: Point, span: f32) {
        self.fly(planet, place, span);
        if let Some((place, scale)) = self.goal.take() {
            (self.middle, self.scale) = (place, scale);
        }
        self.hold(planet);
    }

    pub fn tick(&mut self, planet: &Planet, screen: Point, dt: f32) {
        self.screen = screen;
        if let Some((place, scale)) = self.goal {
            let share = 1.0 - (-dt * 4.0).exp();
            let before = self.scale;
            self.scale *= (scale / before).powf(share);
            // The place crosses the screen at an even pace, whatever the scale.
            let rest = 1.0 / scale - 1.0 / before;
            let share = if (scale / before - 1.0).abs() < 0.01 {
                share
            } else {
                (1.0 / self.scale - 1.0 / before) / rest
            };
            let share = share.clamp(0.0, 1.0).max(1.0 - (-dt * 4.0).exp());
            self.middle = (
                blend(self.middle.0, place.0, share),
                blend(self.middle.1, place.1, share),
            );
            let away = length(place.0 - self.middle.0, place.1 - self.middle.1) * self.scale;
            if away < 0.5 && (scale / self.scale - 1.0).abs() < 0.002 {
                self.goal = None;
            }
        } else if self.push != 0.0 {
            let most = RUSH * dt;
            let step = (self.push * (1.0 - (-dt * 14.0).exp())).clamp(-most, most);
            self.push = if self.push.abs() < 0.004 {
                0.0
            } else {
                self.push - step
            };
            let under = self.place(planet, self.at);
            self.scale *= step.exp2();
            self.bound(planet);
            // The width of a tile follows its latitude, so the first answer is a little off.
            for _ in 0..2 {
                let now = self.place(planet, self.at);
                self.middle.0 += under.0 - now.0;
                self.middle.1 += under.1 - now.1;
            }
        }
        self.hold(planet);
    }

    fn bound(&mut self, planet: &Planet) {
        self.scale = self.scale.clamp(self.widest(planet), self.closest());
    }

    /// Keeps the planet on the screen.
    fn hold(&mut self, planet: &Planet) {
        self.bound(planet);
        // Just enough for any place to stay under the mouse while the map gets closer.
        let free = SIDE * 0.5 * (1.0 - self.widest(planet) / self.scale).max(0.0);
        let keep = |v: f32| v.clamp(MIDDLE - free, MIDDLE + free);
        self.middle = (keep(self.middle.0), keep(self.middle.1));
    }
}

/// Whether a region can be made around a place.
pub fn within((u, v): Point) -> bool {
    let limit = f32::from(LIMIT);
    u.abs() <= limit && v.abs() <= limit
}
