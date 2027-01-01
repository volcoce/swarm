use crate::world::{Cell, Direction, World};
use std::collections::VecDeque;

/// Tiles crossed in a second.
const WALK: f32 = 6.5;
const RUN: f32 = 11.5;

#[derive(Clone, Default)]
pub struct Player {
    pub cell: Cell,
    pub path: VecDeque<Cell>,
    pub steps: u64,
    pub progress: f32,
    /// Whether the player runs.
    pub runs: bool,
    queued: Option<Direction>,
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
        self.goal = None;
    }

    pub fn go_to(&mut self, world: &World, goal: Cell) -> bool {
        let start = self.path.front().copied().unwrap_or(self.cell);
        let Some(route) = world.path(start, goal) else {
            return false;
        };
        self.path.truncate(1);
        self.path.extend(route);
        self.queued = None;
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
        if goal.is_some_and(|goal| !self.go_to(world, goal)) {
            self.halt = Some(why);
        }
    }

    /// The river may rise, the ice may melt and a tree may grow under the feet or on the way.
    fn look_out(&mut self, world: &World) {
        if !world.open(self.cell) {
            let goal = self.goal;
            self.stop();
            self.path.clear();
            self.progress = 0.0;
            self.cell = world.ashore(self.cell);
            self.goal = goal;
            self.turn_back(world, "The water drove you back");
            return;
        }
        let hour = world.sky.hour();
        let next = self.path.front();
        let shut = next.is_some_and(|next| !world.joins(self.cell, *next));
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
            blend(f32::from(self.cell.0), f32::from(next.0)),
            blend(f32::from(self.cell.1), f32::from(next.1)),
            blend(world.footing(self.cell), world.footing(next)),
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
        let diagonal = self
            .path
            .front()
            .is_some_and(|next| next.0 != self.cell.0 && next.1 != self.cell.1);
        if diagonal {
            std::f32::consts::SQRT_2
        } else {
            1.0
        }
    }

    pub fn tick(
        &mut self,
        world: &World,
        dt: f32,
        held: Option<Direction>,
        pressed: Option<Direction>,
    ) {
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
