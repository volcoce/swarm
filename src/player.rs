use crate::{
    mapgen::{column, length},
    swim::{STROKE, steer},
    world::{Cell, Direction, World},
};
use std::collections::VecDeque;

/// Tiles crossed in a second.
const WALK: f32 = 6.5;
const RUN: f32 = 11.5;
/// Where the bank holds a swimmer, in tiles from the middle of their cell.
const BRINK: f32 = 0.3;
/// Seconds between two looks for another way while the current carries the player, and how many of
/// them are taken before giving up.
const LOOK: f32 = 0.5;
const LOOKS: u8 = 16;
/// Levels that the player falls in a second.
const FALL: f32 = 9.0;

/// Why a swimmer does not get where they were sent.
const TOO_STRONG: &str = "The current is too strong";

#[derive(Clone, Default)]
pub struct Player {
    pub cell: Cell,
    pub path: VecDeque<Cell>,
    pub steps: u64,
    pub progress: f32,
    /// Whether the player runs.
    pub runs: bool,
    queued: Option<Direction>,
    /// How far the player floats from the middle of their cell, in tiles.
    aside: (f32, f32),
    /// Levels that are still to fall after a waterfall.
    drop: f32,
    /// The stroke of a swimmer after a tap, and what is left of it, in tiles.
    stroke: Option<(Direction, f32)>,
    /// Seconds until the next look for another way, and the looks since the player was sent there.
    wait: f32,
    looks: u8,
    /// Where the player was sent, and the hour when the way there was last looked over.
    goal: Option<Cell>,
    seen: u32,
    /// Why the last walk ended too early, until it is told.
    pub halt: Option<&'static str>,
}

impl Player {
    pub fn at(cell: Cell) -> Self {
        Self {
            cell,
            ..Self::default()
        }
    }

    /// Follows the ground when it moves by some columns, rows and levels.
    pub fn shift(&mut self, Cell(x, y, z): Cell) {
        self.cell = self.cell.offset((x, y), z);
        for cell in self.path.iter_mut().chain(&mut self.goal) {
            *cell = cell.offset((x, y), z);
        }
    }

    pub fn stop(&mut self) {
        self.path.truncate(usize::from(self.progress > 0.0));
        self.queued = None;
        self.stroke = None;
        self.goal = None;
    }

    pub fn go_to(&mut self, world: &World, goal: Cell) -> bool {
        self.looks = 0;
        self.route(world, goal)
    }

    fn route(&mut self, world: &World, goal: Cell) -> bool {
        // A swimmer leaves from where they are, and a walker finishes their step.
        if world.afloat(self.cell) {
            self.path.clear();
        }
        let start = self.path.front().copied().unwrap_or(self.cell);
        let Some(route) = world.path(start, goal) else {
            return false;
        };
        self.path.truncate(1);
        self.path.extend(route);
        self.queued = None;
        self.stroke = None;
        self.goal = Some(goal);
        self.halt = None;
        true
    }

    /// Looks for another way to the goal from where the player is. Without one, they stop.
    fn turn_back(&mut self, world: &World, why: &'static str) {
        let goal = self.goal.take();
        let onward = self.path.front().is_some_and(|next| {
            self.progress > 0.0 && world.open(*next) && world.joins(self.cell, *next)
        });
        self.path.truncate(usize::from(onward));
        if !onward {
            self.progress = 0.0;
        }
        if goal.is_some_and(|goal| !self.route(world, goal)) {
            self.halt = Some(why);
        }
    }

    /// A tree may grow under the feet or on the way, and the current may get too strong.
    fn look_out(&mut self, world: &World) {
        if !world.open(self.cell) {
            let goal = self.goal;
            self.stop();
            self.path.clear();
            self.progress = 0.0;
            self.cell = world.aside(self.cell);
            self.goal = goal;
            self.turn_back(world, "A tree has grown here");
            return;
        }
        let hour = world.sky.hour();
        let next = self.path.front();
        let shut = next.is_some_and(|next| !world.joins(self.cell, *next));
        let strong = self.goal.is_some()
            && self.progress <= 0.0
            && next.is_some_and(|next| world.effort(self.cell, *next).is_none());
        if strong {
            self.turn_back(world, TOO_STRONG);
            return;
        }
        // The rest of the way only changes with the hours.
        if shut || hour != self.seen && !world.clear(self.cell, &self.path) {
            self.turn_back(world, "The way has closed");
        }
        self.seen = hour;
    }

    /// Column, row and height, between two cells while walking.
    pub fn position(&self, world: &World) -> (f32, f32, f32) {
        let next = self.path.front().copied().unwrap_or(self.cell);
        let blend = |from: f32, to: f32| (to - from).mul_add(self.progress, from);
        (
            blend(f32::from(self.cell.0) + self.aside.0, f32::from(next.0)),
            blend(f32::from(self.cell.1) + self.aside.1, f32::from(next.1)),
            blend(world.footing(self.cell), world.footing(next)) + self.drop,
        )
    }

    /// Starts toward the wanted side. A blocked diagonal slides along the obstacle.
    fn start_step(&mut self, world: &World, held: Option<Direction>) {
        if self.path.is_empty() {
            if let Some((x, y)) = self.queued.take().or(held) {
                let next = [(x, y), (x, 0), (0, y)]
                    .into_iter()
                    .filter(|way| *way != (0, 0))
                    .find_map(|way| world.step(self.cell, way));
                self.path.extend(next);
            }
        }
    }

    /// Tiles crossed by the current step, so that diagonals are not faster.
    fn stride(&self) -> f32 {
        self.path.front().map_or(1.0, |next| {
            let (east, south) = self.toward(*next);
            length(east, south).max(0.1)
        })
    }

    /// How far a cell lies from the player, east and south.
    fn toward(&self, cell: Cell) -> (f32, f32) {
        (
            f32::from(cell.0.saturating_sub(self.cell.0)) - self.aside.0,
            f32::from(cell.1.saturating_sub(self.cell.1)) - self.aside.1,
        )
    }

    /// Goes where the swimmer wants and where the current carries them.
    fn swim(&mut self, world: &World, dt: f32, held: Option<Direction>) {
        let pace = if self.runs { RUN } else { WALK };
        if self.progress > 0.0 {
            // The water has risen around somebody who was walking.
            if let Some(next) = self.path.front() {
                let (east, south) = self.toward(*next);
                self.aside.0 += east * self.progress;
                self.aside.1 += south * self.progress;
            }
            self.progress = 0.0;
        }
        let pull = world.drag(self.cell);
        let pull = (pull.0 * WALK, pull.1 * WALK);
        let speed = pace / STROKE;
        let tap = self.stroke.take();
        let tap = tap.filter(|(_, left)| *left > 0.0 && held.is_none());
        self.stroke = tap.map(|(way, left)| (way, speed.mul_add(-dt, left)));
        let way = held.or_else(|| tap.map(|(way, _)| way));
        let own = match (way, self.path.front()) {
            (_, Some(next)) => steer(self.toward(*next), pull, speed).0,
            (Some((x, y)), None) => {
                let (x, y) = (f32::from(x), f32::from(y));
                let far = length(x, y).max(1.0);
                (x / far * speed, y / far * speed)
            }
            (None, None) => (0.0, 0.0),
        };
        let from = self.cell;
        let (east, south) = ((own.0 + pull.0) * dt, (own.1 + pull.1) * dt);
        // Never more than a part of a tile at once, so that nothing is jumped over.
        let parts = column((length(east, south) * 3.0).ceil())
            .unwrap_or(1)
            .max(1);
        for _ in 0..parts {
            let share = 1.0 / f32::from(parts);
            self.aside.0 += east * share;
            self.cross(world, (1, 0), own.0);
            self.aside.1 += south * share;
            self.cross(world, (0, 1), own.1);
            if !world.afloat(self.cell) {
                break;
            }
        }
        self.wait = (self.wait - dt).max(0.0);
        if self.cell != from {
            self.keep_on();
        }
    }

    /// Moves on to the next cell along an axis, or stays at the edge of this one. The current alone
    /// carries nobody out of the water, but it does carry them down a waterfall.
    fn cross(&mut self, world: &World, axis: Direction, own: f32) {
        let along = if axis.0 == 0 {
            &mut self.aside.1
        } else {
            &mut self.aside.0
        };
        if along.abs() <= BRINK {
            return;
        }
        let side = if *along > 0.0 { 1 } else { -1 };
        let sign = f32::from(side);
        let way = (axis.0.saturating_mul(side), axis.1.saturating_mul(side));
        let next = world.step(self.cell, way);
        let next = next.filter(|next| world.wet(*next) || own * sign > 0.0);
        let Some(next) = next.or_else(|| world.falls(self.cell, way)) else {
            *along = BRINK * sign;
            return;
        };
        if along.abs() > 0.5 {
            *along -= sign;
            self.drop += f32::from(self.cell.2.saturating_sub(next.2).max(0));
            self.cell = next;
            self.steps = self.steps.saturating_add(1);
        }
    }

    /// Takes up the way again from the cell that a swimmer has reached.
    fn keep_on(&mut self) {
        if let Some(place) = self.path.iter().position(|cell| *cell == self.cell) {
            self.path.drain(..=place);
            if self.path.is_empty() {
                self.goal = None;
            }
        }
    }

    /// Looks for another way when the current has carried the swimmer away from theirs.
    fn recover(&mut self, world: &World) {
        let next = self.path.front();
        let lost = next.is_some_and(|next| {
            !world.joins(self.cell, *next) || world.effort(self.cell, *next).is_none()
        });
        if !lost || self.wait > 0.0 {
            return;
        }
        self.wait = LOOK;
        self.looks = self.looks.saturating_add(1);
        if self.looks > LOOKS {
            self.stop();
            self.halt = Some(TOO_STRONG);
        } else {
            self.turn_back(world, TOO_STRONG);
        }
    }

    pub fn tick(
        &mut self,
        world: &World,
        dt: f32,
        held: Option<Direction>,
        pressed: Option<Direction>,
    ) {
        self.drop = FALL.mul_add(-dt, self.drop).max(0.0);
        if world.open(self.cell) && world.afloat(self.cell) {
            if let Some(dir) = pressed {
                self.stop();
                self.path.clear();
                self.stroke = Some((dir, 1.0));
            }
            self.recover(world);
            self.swim(world, dt.clamp(0.0, 0.1), held);
            return;
        }
        self.look_out(world);
        if let Some(dir) = pressed {
            self.stop();
            self.queued = Some(dir);
        }
        self.start_step(world, held);
        let toll = self.path.front().map_or(1.0, |next| world.toll(*next));
        let dt = dt.min(0.1) / toll;
        if self.path.is_empty() {
            return;
        }
        let pace = if self.runs { RUN } else { WALK };
        self.progress = dt
            .clamp(0.0, 0.1)
            .mul_add(pace / self.stride(), self.progress);
        if self.progress >= 1.0 {
            if let Some(next) = self.path.pop_front() {
                self.cell = next;
                self.aside = (0.0, 0.0);
                self.steps = self.steps.saturating_add(1);
            }
            self.start_step(world, held);
            self.progress = if self.path.is_empty() {
                0.0
            } else {
                self.progress - 1.0
            };
        }
    }
}
