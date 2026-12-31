use crate::world::{Cell, World};
use std::collections::VecDeque;

pub type Direction = (i16, i16);

#[derive(Default)]
pub struct Player {
    pub cell: Cell,
    pub path: VecDeque<Cell>,
    pub steps: u64,
    pub progress: f32,
    queued: Option<Direction>,
}

impl Player {
    pub fn stop(&mut self) {
        self.path.truncate(usize::from(self.progress > 0.0));
        self.queued = None;
    }

    pub fn go_to(&mut self, world: &World, goal: Cell) -> bool {
        let start = self.path.front().copied().unwrap_or(self.cell);
        let Some(route) = world.path(start, goal) else {
            return false;
        };
        self.path.truncate(1);
        self.path.extend(route);
        self.queued = None;
        true
    }

    pub fn position(&self) -> (f32, f32) {
        let (x, y) = self.cell.center();
        let (u, v) = self.path.front().copied().unwrap_or(self.cell).center();
        (
            (u - x).mul_add(self.progress, x),
            (v - y).mul_add(self.progress, y),
        )
    }

    fn start_step(&mut self, world: &World, held: Option<Direction>) {
        if self.path.is_empty() {
            if let Some((x, y)) = self.queued.take().or(held) {
                let next = self.cell.step(x, y);
                if world.open(next) {
                    self.path.push_back(next);
                } else if x == 0 {
                    let side = if self.cell.1 & 1 == 0 { -1 } else { 1 };
                    let alt = self.cell.step(side, y);
                    if world.open(alt) {
                        self.path.push_back(alt);
                    }
                }
            }
        }
    }

    pub fn tick(
        &mut self,
        world: &World,
        dt: f32,
        held: Option<Direction>,
        pressed: Option<Direction>,
    ) {
        if let Some(dir) = pressed {
            self.stop();
            self.queued = Some(dir);
        }
        self.start_step(world, held);
        if self.path.is_empty() {
            return;
        }
        self.progress = dt.clamp(0.0, 0.1).mul_add(6.5, self.progress);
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
