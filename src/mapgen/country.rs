//! The finished countries of a planet, and the pieces of them that a map shows.

use super::{
    arms::{Arms, RIVER, between},
    basin::{CELLS, Gate, Site, anchor, cell_of, place_of},
    land::{Course, Point},
    noise::{Grid, columns},
    planet::Planet,
    valley::{Cell, Way, around},
    wander::{self, Bed},
};
use std::{
    collections::{BTreeSet, HashMap},
    panic::resume_unwind,
    sync::{Arc, Mutex, OnceLock},
    thread::ScopedJoinHandle,
};

/// Countries that are kept. The others are made again when they are needed.
const KEPT: usize = 24;
/// Cells on each side of its first way that belong to a river.
const BELT: u8 = 4;

/// The countries of a planet, each one made by whoever needs it first.
#[derive(Default)]
pub struct Countries(Mutex<HashMap<Cell, Slot>>);

#[derive(Clone, Default)]
struct Slot {
    /// Grows with each use.
    used: u64,
    made: Arc<OnceLock<Arc<Block>>>,
}

/// A country with its rivers. Its cells are counted from its middle tile.
struct Block {
    middle: Cell,
    own: Grid<bool>,
    ground: Grid<f32>,
    full: Grid<f32>,
    sea: Grid<bool>,
    lake: Grid<bool>,
    flow: Grid<f32>,
    out: Grid<Cell>,
    bed: Grid<bool>,
    laid: Grid<f32>,
    /// Where its rivers go on as streams in another country, and their water.
    given: Vec<(Cell, f32)>,
    /// The large rivers, at places of the planet.
    beds: Vec<Bed>,
}

/// A square piece of the countries around a tile.
pub struct Tract {
    pub ground: Grid<f32>,
    pub full: Grid<f32>,
    pub sea: Grid<bool>,
    pub lake: Grid<bool>,
    /// The next cell, or the cell itself where the water leaves the piece.
    pub out: Grid<Cell>,
    /// The water of the small rivers that comes in from outside, in cubic meters in a second.
    pub inflow: Grid<f32>,
    /// Mud that the rivers have laid down, in meters.
    pub laid: Grid<f32>,
    pub beds: Vec<Bed>,
    /// The cells of these.
    bed: Grid<bool>,
}

/// The large rivers of a country, as parts from one meeting to the next.
struct Parts<'a> {
    arms: &'a Arms,
    site: &'a Site,
    middle: Cell,
    /// The beds that come into each cell.
    above: HashMap<Cell, Vec<Cell>>,
    /// Where they leave for the next country.
    gates: HashMap<Cell, Gate>,
    /// The water of those that come in from another one.
    comes: HashMap<Cell, f32>,
}

impl<'a> Parts<'a> {
    fn of(arms: &'a Arms, site: &'a Site, middle: Cell) -> Self {
        let mut above: HashMap<Cell, Vec<Cell>> = HashMap::new();
        for at in columns().filter(|at| arms.bed.of(*at)) {
            for (next, _) in arms.ends(at) {
                above.entry(next).or_default().push(at);
            }
        }
        Self {
            arms,
            site,
            middle,
            above,
            gates: {
                let leave = site.gates.iter().filter(|gate| !gate.comes);
                leave.map(|gate| (gate.at, *gate)).collect()
            },
            comes: {
                let comes = site.gates.iter().filter(|gate| gate.comes);
                let rivers = comes.filter(|gate| gate.flow >= RIVER);
                rivers.map(|gate| (gate.at, gate.flow)).collect()
            },
        }
    }

    /// A place in a cell, so that the steps of the grid do not show. It is never so far from the
    /// middle that two rivers in cells beside each other could cross.
    fn point(&self, at: Cell) -> Point {
        let luck = self.site.country.luck;
        let aside = |purpose| (luck.chance(at.0, at.1, purpose) - 0.5) * 0.48 / CELLS;
        let (x, y) = place_of(self.middle, at);
        let level = if self.arms.bed.of(at) {
            self.arms.level.of(at)
        } else {
            self.site.country.ground.of(at).max(0.0)
        };
        (x + aside(107), y + aside(108), level)
    }

    /// The water that one cell gives to the next.
    fn water(&self, from: Cell, to: Cell) -> f32 {
        let ends = self.arms.ends(from).filter(|(next, _)| *next == to);
        ends.map(|(_, share)| share).sum::<f32>() * self.arms.flow.of(from)
    }

    /// The largest river that comes into a cell, if that is not one from another country.
    fn main(&self, at: Cell) -> Option<Cell> {
        let outside = self.comes.get(&at).copied().unwrap_or(0.0);
        let above = self.above.get(&at)?.iter().copied();
        let main = above.max_by(|a, b| {
            let water = self.water(*a, at).total_cmp(&self.water(*b, at));
            water.then(a.cmp(b))
        });
        main.filter(|from| self.water(*from, at) >= outside)
    }

    /// Whether a part of a river ends there.
    fn ends(&self, at: Cell) -> bool {
        let forks = self.arms.ends(at).count() != 1;
        let single = self.above.get(&at).is_some_and(|above| above.len() == 1);
        !self.arms.bed.of(at) || forks || !single || self.comes.contains_key(&at)
    }

    /// All parts, with the cells under each.
    fn all(&self) -> Vec<(Course, Vec<Cell>)> {
        let mut parts = Vec::new();
        for at in columns().filter(|at| self.arms.bed.of(*at) && self.ends(*at)) {
            for ((next, share), leaves) in self.arms.ends(at).zip([false, true]) {
                parts.push(self.part((at, next), share, leaves));
            }
        }
        // Some rivers only run through a single cell.
        for gate in self.site.gates.iter().filter(|gate| gate.comes) {
            let through = self.gates.get(&gate.at).filter(|_| gate.flow >= RIVER);
            if let Some(leave) = through {
                let (here, next) = (self.point(gate.at), self.point(leave.beyond));
                let next = (next.0, next.1, next.2.min(here.2));
                let course = Course::new(vec![here, next], gate.flow);
                parts.push((course, vec![gate.at, leave.beyond]));
            }
        }
        parts
    }

    fn part(&self, (start, next): (Cell, Cell), share: f32, leaves: bool) -> (Course, Vec<Cell>) {
        let mut cells = vec![start, next];
        let (mut last, mut here) = (start, next);
        while !self.ends(here) {
            last = here;
            here = self.arms.out.of(here);
            cells.push(here);
        }
        let mut points: Vec<_> = cells.iter().map(|at| self.point(*at)).collect();
        if let Some(gate) = self.gates.get(&here) {
            // The next country goes on from there.
            let (x, y, _) = self.point(gate.beyond);
            points.push((x, y, gate.level.min(self.point(here).2)));
        } else if self.arms.sea.of(here) || self.site.lake.of(here) {
            // It runs on a little into the water.
            let (a, b) = (self.point(last), self.point(here));
            points.push((b.0.mul_add(2.0, -a.0), b.1.mul_add(2.0, -a.1), b.2));
        }
        let from = self.arms.flow.of(start) * share;
        let flow = if last == start {
            from
        } else {
            self.arms.flow.of(last).max(from)
        };
        let joins = self.arms.bed.of(here) && self.main(here) != Some(last);
        let course = Course {
            from,
            leaves,
            joins,
            ..Course::new(eased(&eased(&points)), flow)
        };
        (course, cells)
    }
}

/// The same way without corners. Both ends stay.
fn eased(points: &[Point]) -> Vec<Point> {
    let to = |a: &Point, b: &Point, share: f32| {
        let along = |a: f32, b: f32| (b - a).mul_add(share, a);
        (along(a.0, b.0), along(a.1, b.1), along(a.2, b.2))
    };
    let inner = points
        .iter()
        .zip(points.iter().skip(1))
        .flat_map(|(a, b)| [to(a, b, 0.25), to(a, b, 0.75)]);
    let (first, last) = (points.first().copied(), points.last().copied());
    first.into_iter().chain(inner).chain(last).collect()
}

/// The ground that each river may wander over: what lies closest to it in its own country.
/// None of them comes close to the sea or a lake before it gets there.
fn belts(parts: &[(Course, Vec<Cell>)], own: &Grid<bool>, wet: &Grid<bool>) -> Grid<u16> {
    let free = Grid::from_fn(|x, y| {
        let shore = around((x, y)).any(|(next, _)| wet.of(next));
        own.of((x, y)) && !wet.of((x, y)) && !shore
    });
    let mut belt = Grid::new(0_u16);
    let mut front = Vec::new();
    // The river that goes on from a meeting owns that place.
    for ((_, cells), number) in parts.iter().zip(1_u16..) {
        for at in cells.iter().take(cells.len().saturating_sub(1)) {
            belt.put(*at, number);
            front.push(*at);
        }
    }
    for _ in 0..BELT {
        for at in std::mem::take(&mut front) {
            let number = belt.of(at);
            for (next, _) in around(at) {
                if free.of(next) && belt.of(next) == 0 {
                    belt.put(next, number);
                    front.push(next);
                }
            }
        }
    }
    belt
}

impl Block {
    fn of(planet: &Planet, middle: Cell) -> Self {
        let mut site = Site::of(planet, middle);
        let way = site.country.wear();
        site.share(&way);
        let mut arms = Arms::open(&site.country, &way, &site.sea, site.own.clone());
        if !site.mouths.is_empty() {
            let mouths: Vec<_> = site
                .mouths
                .iter()
                .filter_map(|mouth| {
                    let near = super::disk(mouth.above.0, mouth.above.1, 16);
                    let river = near
                        .map(|(x, y, _)| (x, y))
                        .filter(|at| arms.bed.of(*at))
                        .max_by(|a, b| arms.flow.of(*a).total_cmp(&arms.flow.of(*b)))?;
                    Some((river, mouth.size))
                })
                .collect();
            arms.build(&mut site.country, &mouths);
            arms.close(&mut site.country);
        }
        let parts = Parts::of(&arms, &site, middle).all();
        let beds = wandering(planet, &site, (middle, &parts), &arms);
        let (way, flow) = drained(&site, &arms);
        let ends = |gate: &&Gate| {
            let from = |(at, _)| arms.bed.of(at) && arms.ends(at).any(|(to, _)| to == gate.at);
            !gate.comes && gate.flow < RIVER && around(gate.at).any(from)
        };
        let given = site.gates.iter().filter(ends);
        let given = given.map(|gate| (gate.beyond, gate.flow)).collect();
        let mut out = way.out;
        for gate in site.gates.iter().filter(|gate| !gate.comes) {
            out.put(gate.at, gate.beyond);
        }
        Self {
            middle,
            own: site.own,
            ground: site.country.ground,
            full: way.full,
            sea: arms.sea,
            lake: site.lake,
            flow,
            out,
            bed: arms.bed,
            laid: arms.laid,
            given,
            beds,
        }
    }
}

/// Lets the rivers of a country wander, each in its own belt, so that no two of them ever cross.
fn wandering(
    planet: &Planet,
    site: &Site,
    (middle, parts): (Cell, &[(Course, Vec<Cell>)]),
    arms: &Arms,
) -> Vec<Bed> {
    let wet = Grid::from_fn(|x, y| arms.sea.of((x, y)) || site.lake.of((x, y)));
    let belt = belts(parts, &site.own, &wet);
    let courses: Vec<_> = parts.iter().map(|(course, _)| course).collect();
    let land = &planet.land;
    let mine = |number: usize, x: f32, y: f32| {
        usize::from(belt.of(cell_of(middle, (x, y)))) == number.saturating_add(1)
    };
    // The slow arms of a delta hardly wander.
    let free = |x: f32, y: f32| {
        let mud = arms.laid.of(cell_of(middle, (x, y))).clamp(0.0, 1.0);
        land.free(x, y) * mud.mul_add(-0.7, 1.0)
    };
    let muddy = |x: f32, y: f32| {
        let at = cell_of(middle, (x, y));
        // No island reaches into the next country.
        if !around(at).all(|(next, _)| site.own.of(next)) {
            return 0.0;
        }
        let mud = arms.laid.of(at).min(1.0);
        mud.mul_add(0.3, land.laid(x, y)).min(1.0)
    };
    wander::all(&courses, planet.seed, (free, mine), muddy)
}

/// Where the small waters of a country go in the end, and how much runs everywhere.
fn drained(site: &Site, arms: &Arms) -> (Way, Grid<f32>) {
    let country = &site.country;
    let top = Grid::from_fn(|x, y| {
        let at = (x, y);
        if arms.bed.of(at) {
            arms.level.of(at)
        } else {
            country.ground.of(at)
        }
    });
    let ends = Grid::from_fn(|x, y| country.ends.of((x, y)) || arms.bed.of((x, y)));
    let mut way = Way::find(&top, &country.open, &ends, country.luck);
    for at in columns().filter(|at| !ends.of(*at)) {
        // No stream slips through between two cells of a river.
        let next = way.out.of(at);
        let (east, south) = between(at, next);
        let river = (next.0, at.1);
        if east * south != 0.0 && arms.bed.of(river) && arms.bed.of((at.0, next.1)) {
            way.out.put(at, river);
        }
    }
    let mut flow = way.gather(country.supply.clone());
    for at in arms.line() {
        for (next, share) in arms.ends(at) {
            flow.add(next, flow.of(at) * share);
        }
        way.out.put(at, arms.out.of(at));
    }
    (way, flow)
}

impl Countries {
    fn block(&self, planet: &Planet, middle: Cell) -> Arc<Block> {
        let slot = {
            let mut known = self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let last = known.values().map(|slot| slot.used).max().unwrap_or(0);
            let slot = known.entry(middle).or_default();
            slot.used = last.saturating_add(1);
            let made = Arc::clone(&slot.made);
            if known.len() > KEPT {
                let oldest = known.iter().min_by_key(|(_, slot)| slot.used);
                if let Some(oldest) = oldest.map(|(at, _)| *at) {
                    known.remove(&oldest);
                }
            }
            made
        };
        Arc::clone(slot.get_or_init(|| Arc::new(Block::of(planet, middle))))
    }

    /// Some countries, made at the same time.
    fn blocks<'a>(
        &self,
        planet: &Planet,
        middles: impl Iterator<Item = &'a Cell>,
    ) -> Vec<Arc<Block>> {
        std::thread::scope(|scope| {
            let mut jobs = Vec::new();
            for middle in middles {
                jobs.push(scope.spawn(|| self.block(planet, *middle)));
            }
            let done = jobs.into_iter().map(ScopedJoinHandle::join);
            done.map(|block| block.unwrap_or_else(|panic| resume_unwind(panic)))
                .collect()
        })
    }

    /// The square of ground around a tile.
    pub fn tract(&self, planet: &Planet, tile: Cell) -> Tract {
        // A narrow corner of a country may lie between these places.
        let mut homes = BTreeSet::new();
        for y in (-264..=264_i16).step_by(4) {
            for x in (-264..=264_i16).step_by(4) {
                homes.extend(planet.land.home(place_of(tile, (x, y))));
            }
        }
        let luck = anchor(tile, planet.seed);
        let mut tract = Tract {
            // Beyond the edge of the planet.
            ground: Grid::new(-200.0),
            full: Grid::new(0.0),
            sea: Grid::new(true),
            lake: Grid::new(false),
            out: Grid::from_fn(|x, y| (x, y)),
            inflow: Grid::new(0.0),
            laid: Grid::new(0.0),
            beds: Vec::new(),
            bed: Grid::new(false),
        };
        let mut owners = Grid::new(0_u8);
        let mut known = BTreeSet::new();
        while known.len() < homes.len() {
            let blocks = self.blocks(planet, homes.difference(&known));
            for block in &blocks {
                known.insert(block.middle);
                let number = u8::try_from(known.len()).unwrap_or(u8::MAX);
                let own = anchor(block.middle, planet.seed);
                let shift =
                    |from: i32, to: i32| i16::try_from(from.saturating_sub(to)).unwrap_or(0);
                let (east, south) = (shift(own.east, luck.east), shift(own.south, luck.south));
                let place = |at: Cell| (at.0.saturating_add(east), at.1.saturating_add(south));
                tract.take(block, place);
                for at in columns().filter(|at| block.own.of(*at)) {
                    owners.put(place(at), number);
                }
            }
            let free = columns().filter(|at| owners.of(*at) == 0);
            homes.extend(free.filter_map(|at| planet.land.home(place_of(tile, at))));
        }
        // The rivers go over the border at the same height.
        for bed in columns().filter(|at| tract.bed.of(*at)) {
            owners.put(bed, 0);
        }
        tract.join(&owners);
        tract
    }
}

impl Tract {
    /// Each country has worn its own ground. Takes away the steps that this leaves between them.
    /// `homes` are the numbers of the countries, and 0 stands for a river.
    fn join(&mut self, homes: &Grid<u8>) {
        /// Cells from a border that move.
        const WIDE: i16 = 24;
        let dry = |at: Cell| homes.of(at) > 0 && !self.sea.of(at) && !self.lake.of(at);
        let mut steps: Grid<(f32, f32, f32)> = Grid::new((0.0, 0.0, 0.0));
        for at in columns().filter(|at| dry(*at)) {
            let (mut high, mut count) = (0.0, 0.0);
            let other = |to: &Cell| dry(*to) && homes.of(*to) != homes.of(at);
            for to in around(at).map(|(to, _)| to).filter(other) {
                high += self.full.of(to);
                count += 1.0;
            }
            if count <= 0.0 {
                continue;
            }
            let step = (high / count - self.full.of(at)) * 0.5;
            for (x, y, far) in super::disk(at.0, at.1, WIDE) {
                if homes.of((x, y)) != homes.of(at) {
                    continue;
                }
                let near = 1.0 - far / (f32::from(WIDE) + 1.0);
                let close = far.mul_add(far, 0.3);
                let weight = 1.0 / (close * close);
                let (sum, all, most) = steps.of((x, y));
                steps.put(
                    (x, y),
                    (weight.mul_add(step, sum), all + weight, most.max(near)),
                );
            }
        }
        for at in columns().filter(|at| dry(*at)) {
            let (sum, all, near) = steps.of(at);
            if all > 0.0 {
                let share = near * near * near.mul_add(-2.0, 3.0);
                let more = sum / all * share;
                let more = more.max(0.3 - self.full.of(at));
                self.ground.add(at, more);
                self.full.add(at, more);
            }
        }
    }

    /// Adds the ground of a country. `place` gives its cells their place here.
    fn take(&mut self, block: &Block, place: impl Fn(Cell) -> Cell) {
        for from in columns().filter(|at| block.own.of(*at)) {
            let (at, to) = (place(from), place(block.out.of(from)));
            let inside = |at: Cell| self.sea.get(at.0, at.1).is_some();
            if !inside(at) {
                if inside(to) && !block.bed.of(from) && !block.sea.of(from) {
                    self.inflow.add(to, block.flow.of(from));
                }
                continue;
            }
            let to = if inside(to) { to } else { at };
            self.out.put(at, to);
            self.ground.put(at, block.ground.of(from));
            self.full.put(at, block.full.of(from));
            self.sea.put(at, block.sea.of(from));
            self.lake.put(at, block.lake.of(from));
            self.laid.put(at, block.laid.of(from));
            self.bed.put(at, block.bed.of(from));
        }
        for (to, flow) in &block.given {
            self.inflow.add(place(*to), *flow);
        }
        self.beds.extend(block.beds.iter().cloned());
    }
}
