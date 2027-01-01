//! How deep the water is, how fast it runs, and what that does to somebody in it.

use crate::{
    mapgen::length,
    world::{Block, Cell, Direction, Terrain, World},
};

/// Depth, in meters, from which the feet no longer reach the ground.
const DEEP: f32 = 1.2;
/// Depth times speed from which running water sweeps an adult off their feet, in square meters in a
/// second.
const SWEEP: f32 = 0.8;
/// Times longer that it takes to swim than to walk.
pub const STROKE: f32 = 2.2;
/// Meters in a second of somebody who walks, which gives the scale of the currents.
const WALKER: f32 = 1.4;
/// The fastest river, in meters in a second.
const RAPID: f32 = 4.0;
/// Against the current, the least that is worth a try, as a share of the walking pace.
const LEAST: f32 = 0.04;

impl World {
    /// Whether water that is not frozen lies on a cell on the present day.
    pub fn wet(&self, cell: Cell) -> bool {
        let block = self.block(cell).map(|block| self.today(cell, block));
        matches!(block, Some(Block::Floor(Terrain::Water | Terrain::Flood))) && !self.frozen(cell)
    }

    /// Meters of water over a cell on the present day, and nothing on dry ground and on ice.
    pub fn depth(&self, cell: Cell) -> f32 {
        let Some(column) = self.column(cell.0, cell.1).filter(|_| self.wet(cell)) else {
            return 0.0;
        };
        let stage = column.turn.map_or(0.0, |turn| self.sky.stage(turn.flow));
        if self.block(cell) != Some(Block::Floor(Terrain::Water)) {
            return column
                .turn
                .map_or(0.0, |turn| (stage - turn.stage) * 1.7)
                .max(0.1);
        }
        // The bottom of still water goes down slowly from its bank.
        let Some(stream) = column.stream else {
            return column.bank.max(1.0) * 0.5;
        };
        // The depth of rivers grows with their water, from one river to the next and from one day to
        // the next (Leopold and Maddock, 1953). Their bed is hollow.
        let mean = 0.27 * (stream.flow.max(0.01) * stage.exp2()).powf(0.4);
        let side = 1.0 - stream.middle;
        mean * 1.5 * side.mul_add(-side, 1.0).max(0.15)
    }

    /// Where the water of a cell goes, east and south, in meters in a second. Lakes, the sea and the
    /// water that has spread over the banks hardly move.
    pub fn current(&self, cell: Cell) -> (f32, f32) {
        let running = self.block(cell) == Some(Block::Floor(Terrain::Water)) && self.wet(cell);
        let column = self.column(cell.0, cell.1).filter(|_| running);
        let Some((turn, stream)) = column.and_then(|c| Some((c.turn, c.stream?))) else {
            return (0.0, 0.0);
        };
        let stage = turn.map_or(0.0, |turn| self.sky.stage(turn.flow));
        let speed = speed(stream.flow, stage, stream.middle);
        (stream.way.0 * speed, stream.way.1 * speed)
    }

    /// Whether somebody in a cell has to swim: the water is over their head, or too strong to stand.
    pub fn afloat(&self, cell: Cell) -> bool {
        let depth = self.depth(cell);
        let (east, south) = self.current(cell);
        depth > DEEP || depth * length(east, south) > SWEEP
    }

    /// The current of a cell, as a share of the walking pace.
    pub fn drag(&self, cell: Cell) -> (f32, f32) {
        let (east, south) = self.current(cell);
        (east / WALKER, south / WALKER)
    }

    /// How many times longer a step takes than on firm and dry ground, with what the current does to
    /// a swimmer. There is none against a current that is too strong.
    pub fn effort(&self, from: Cell, to: Cell) -> Option<f32> {
        let here = self.afloat(from);
        if !here && !self.afloat(to) {
            return Some(self.toll(to));
        }
        let way = (
            f32::from(to.0.saturating_sub(from.0)),
            f32::from(to.1.saturating_sub(from.1)),
        );
        let pull = self.drag(if here { from } else { to });
        let (_, pace) = steer(way, pull, 1.0 / STROKE);
        (pace > LEAST).then(|| (1.0 / pace).max(1.0))
    }

    /// Where the water of a cell falls to on one side.
    pub fn falls(&self, cell: Cell, way: Direction) -> Option<Cell> {
        let beside = cell.offset(way, 0);
        if !self.wet(cell) || self.block(beside) != Some(Block::Air) {
            return None;
        }
        let (below, _) = self.top(beside.0, beside.1, cell.2)?;
        self.wet(below).then_some(below)
    }
}

/// How fast a river runs at a stage, in meters in a second. Large rivers are hardly faster than small
/// ones, but any river is much faster in a flood.
pub fn speed(flow: f32, stage: f32, middle: f32) -> f32 {
    let mean = 0.5 * flow.max(0.01).powf(0.1) * (stage * 0.34).exp2();
    (mean * middle.mul_add(0.9, 0.4)).min(RAPID)
}

/// How to swim toward a place while the current pulls, and the pace at which it comes closer. In a
/// current too strong to hold, the swimmer only works across it and lets it carry them.
pub fn steer(way: (f32, f32), pull: (f32, f32), stroke: f32) -> ((f32, f32), f32) {
    let far = length(way.0, way.1).max(0.001);
    let (east, south) = (way.0 / far, way.1 / far);
    let along = pull.0.mul_add(east, pull.1 * south);
    let aside = (along.mul_add(-east, pull.0), along.mul_add(-south, pull.1));
    let drift = length(aside.0, aside.1);
    if drift < stroke {
        let ahead = stroke.mul_add(stroke, -(drift * drift)).sqrt();
        let swim = (
            ahead.mul_add(east, -aside.0),
            ahead.mul_add(south, -aside.1),
        );
        return (swim, along + ahead);
    }
    let speed = length(pull.0, pull.1).max(0.001);
    let (down, right) = (pull.0 / speed, pull.1 / speed);
    let with = east.mul_add(down, south * right);
    let across = (with.mul_add(-down, east), with.mul_add(-right, south));
    let size = length(across.0, across.1).max(0.001);
    let swim = (across.0 / size * stroke, across.1 / size * stroke);
    let pace = if along > 0.0 {
        stroke * stroke / drift
    } else {
        0.0
    };
    (swim, pace)
}
