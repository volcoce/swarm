//! The cells that a tree fills: roots, trunk, boughs, branches and twigs, over several columns and
//! levels. They follow from its kind, its height and its luck, and are never stored: a tree is one
//! plant that stands on one column, or on four once its trunk is thick enough.

use crate::{
    mapgen::{column, disk, hash, length},
    plants::{Form, Species},
    scape::Facing,
};
use std::collections::BTreeMap;

/// Meters in a level.
const LEVEL: f32 = 2.0;
/// Meters from which a tree fills more than its own cell. Smaller ones are young or bushy.
const TALL: f32 = 4.0;
/// Columns from the trunk to the furthest twig, and levels from the ground to the deepest root.
pub const SPREAD: i16 = 5;
pub const DEPTH: i16 = 2;
/// Levels of the tallest trees.
pub const LOFTY: i16 = 50;

/// Columns, rows and levels, counted from the foot of a tree.
pub type Spot = (i16, i16, i16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wood {
    Root,
    Trunk,
    /// A thick branch, and the cell where it starts.
    Bough(Spot),
    Branch(Spot),
    /// Too thin to carry anybody.
    Twig,
}

impl Wood {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Root => "root",
            Self::Trunk => "trunk",
            Self::Bough(_) => "thick branch",
            Self::Branch(_) => "branch",
            Self::Twig => "twigs",
        }
    }
}

/// A cell of a tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bit {
    pub wood: Wood,
    /// Whether leaves or needles grow there in their season.
    pub leafy: bool,
}

pub type Tree = BTreeMap<(i16, i16, i16), Bit>;

/// Whether a tree is high enough to fill several cells.
pub fn tall(species: &Species, height: f32) -> bool {
    species.tree() && height >= TALL
}

const WAYS: [(i16, i16); 8] = [
    (1, 0),
    (-1, 1),
    (0, -1),
    (1, 1),
    (-1, 0),
    (1, -1),
    (0, 1),
    (-1, -1),
];

fn way(number: i16) -> (i16, i16) {
    let number = usize::try_from(number.rem_euclid(8)).unwrap_or(0);
    WAYS.get(number).copied().unwrap_or((1, 0))
}

/// The share of the height where no branch grows.
const fn bare(form: Form) -> f32 {
    match form {
        Form::Cone => 0.12,
        Form::Column => 0.1,
        Form::Round | Form::Weeping | Form::Stilts => 0.3,
        Form::Birch | Form::Cane => 0.38,
        Form::Pine | Form::Eucalypt => 0.5,
        Form::Giant => 0.62,
        Form::Umbrella | Form::Baobab => 0.7,
        _ => 1.0,
    }
}

/// How wide the crown is at a share of its height, from its base to its top.
fn girth(form: Form, part: f32, level: i16) -> f32 {
    match form {
        Form::Cone => part.mul_add(-0.95, 1.05),
        Form::Column => (part - 0.6).max(0.0).mul_add(-1.5, 1.0),
        Form::Umbrella => part.mul_add(-0.25, 1.1),
        Form::Giant | Form::Baobab => (part * part).mul_add(-0.8, 1.0).max(0.0).sqrt() * 1.1,
        Form::Pine => {
            // The needles stand in flat layers.
            let layer = if level.rem_euclid(2) == 0 { 1.1 } else { 0.65 };
            part.mul_add(-0.6, 1.0) * layer
        }
        _ => {
            let high = (part - 0.42) / 0.7;
            high.mul_add(-high, 1.0).max(0.0).sqrt() * 1.1
        }
    }
}

/// A tree that is being put together.
struct Maker {
    tree: Tree,
    /// Levels from the ground to the top.
    top: i16,
    luck: [u8; 4],
}

impl Maker {
    /// A share that belongs to a cell of this tree.
    fn chance(&self, (x, y, z): Spot) -> f32 {
        let [own, other, more, _] = self.luck;
        let [found, ..] = hash(
            x.saturating_mul(31).saturating_add(z),
            y.saturating_mul(17).saturating_add(i16::from(more)),
            u16::from_le_bytes([own, other]),
        );
        f32::from(found) / 255.0
    }

    fn put(&mut self, (x, y, z): Spot, wood: Wood) {
        let leafy = self.tree.get(&(z, y, x)).is_some_and(|bit| bit.leafy);
        self.tree.insert((z, y, x), Bit { wood, leafy });
    }

    fn twig(&mut self, (x, y, z): Spot) {
        let bit = Bit {
            wood: Wood::Twig,
            leafy: true,
        };
        let bit = self.tree.entry((z, y, x)).or_insert(bit);
        bit.leafy = true;
    }

    fn trunk(&mut self, top: i16) {
        for z in 0..top {
            self.put((0, 0, z), Wood::Trunk);
        }
    }

    /// The leaves and the boughs of a tree with a crown.
    fn crown(&mut self, form: Form, reach: f32) {
        let top = f32::from(self.top);
        let base = column(top * bare(form)).unwrap_or(1);
        let base = base.clamp(1, self.top.saturating_sub(1).max(1));
        let deep = f32::from(self.top.saturating_sub(base)).max(1.0);
        let mut turn = i16::from(self.luck[3]);
        self.trunk(self.top.saturating_sub(1).max(1));
        for z in base..self.top {
            let part = (f32::from(z.saturating_sub(base)) + 0.5) / deep;
            let wide = girth(form, part, z) * reach;
            for (x, y, far) in disk(0, 0, SPREAD.saturating_sub(1)) {
                let edge = self.chance((x, y, z)).mul_add(0.35, 0.8);
                if (x, y) == (0, 0) || far <= wide * edge {
                    self.twig((x, y, z));
                }
            }
            // The boughs turn around the trunk as they climb.
            let count = if wide < 1.0 || z.saturating_add(1) == self.top {
                0
            } else {
                2
            };
            for _ in 0..count {
                turn = turn.wrapping_add(3);
                self.bough((0, 0, z), way(turn), wide, form != Form::Cone);
            }
        }
        if form == Form::Weeping {
            self.hang(base, reach);
        }
    }

    /// A branch that leaves the trunk and gets thinner.
    fn bough(&mut self, from: Spot, (dx, dy): (i16, i16), wide: f32, rises: bool) {
        let mut last = from;
        for step in 1..SPREAD {
            let (x, y) = (last.0.saturating_add(dx), last.1.saturating_add(dy));
            if length(f32::from(x), f32::from(y)) > wide {
                return;
            }
            let up = i16::from(rises && step == 2);
            let next = (
                x,
                y,
                last.2.saturating_add(up).min(self.top.saturating_sub(1)),
            );
            let wood = if step == 1 && wide >= 2.0 {
                Wood::Bough(last)
            } else {
                Wood::Branch(last)
            };
            let free = self.tree.get(&(next.2, y, x));
            if free.is_none_or(|bit| bit.wood == Wood::Twig) {
                self.put(next, wood);
            }
            last = next;
        }
    }

    /// The long twigs of a willow.
    fn hang(&mut self, base: i16, reach: f32) {
        for (x, y, far) in disk(0, 0, SPREAD.saturating_sub(1)) {
            if far <= reach && far > reach - 1.2 {
                let long = self.chance((x, y, -9)) * 0.8 * f32::from(base);
                let low = base.saturating_sub(column(long).unwrap_or(0)).max(1);
                for z in low..base {
                    self.twig((x, y, z));
                }
            }
        }
    }

    /// A tuft of long leaves at the top of a bare trunk.
    fn tuft(&mut self, long: i16) {
        self.trunk(self.top);
        let top = self.top.saturating_sub(1);
        self.twig((0, 0, top));
        for number in 0..8 {
            let (dx, dy) = way(number);
            let slant = dx != 0 && dy != 0;
            self.twig((dx, dy, top));
            if long > 1 && top > 1 && !slant {
                // The ends hang down.
                let low = top.saturating_sub(1);
                self.twig((dx.saturating_mul(2), dy.saturating_mul(2), low));
            }
        }
    }

    /// A cactus: a trunk with arms that bend upward.
    fn arms(&mut self, leafy: bool) {
        self.trunk(self.top);
        let turn = i16::from(self.luck[3]);
        let count = self.top.saturating_sub(1).clamp(0, 3);
        for number in 0..count {
            let (dx, dy) = way(turn.wrapping_add(number.saturating_mul(3)));
            let low = self.top.saturating_add(number).div_euclid(2);
            let low = low.min(self.top.saturating_sub(1));
            self.put((dx, dy, low), Wood::Bough((0, 0, low)));
            let tip = low.saturating_add(1).min(self.top.saturating_sub(1));
            if tip > low {
                self.put((dx, dy, tip), Wood::Bough((dx, dy, low)));
            }
            if leafy {
                self.twig((dx, dy, tip));
            }
        }
        if leafy {
            self.twig((0, 0, self.top.saturating_sub(1)));
        }
    }

    /// The roots lie in the ground, close to its surface.
    fn roots(&mut self, reach: f32) {
        self.put((0, 0, -1), Wood::Root);
        for (x, y, far) in disk(0, 0, SPREAD.saturating_sub(1)) {
            for (z, wide) in [(-1, reach), (DEPTH.saturating_neg(), reach * 0.5)] {
                if far > 0.0 && far <= wide && self.chance((x, y, z)) < 0.55 {
                    self.put((x, y, z), Wood::Root);
                }
            }
        }
    }
}

/// The cells of a tree of a kind, by level, row and column. The same luck always gives the same
/// tree, which keeps its shape as it grows.
pub fn tree(species: &Species, height: f32, luck: [u8; 4]) -> Tree {
    let top = column((height / LEVEL).round())
        .unwrap_or(1)
        .clamp(1, LOFTY);
    let mut maker = Maker {
        tree: Tree::new(),
        top,
        luck,
    };
    let reach = species.crown(height).max(0.3);
    match species.form {
        Form::Palm => maker.tuft(2),
        Form::Fronds => maker.tuft(if height > 5.0 { 2 } else { 1 }),
        Form::Candelabra => maker.arms(false),
        Form::Joshua => maker.arms(true),
        form => maker.crown(form, reach),
    }
    maker.roots(match species.form {
        // Palms and cacti only have a bundle of thin roots.
        Form::Palm | Form::Fronds | Form::Candelabra | Form::Joshua | Form::Cane => 0.0,
        _ => reach.max(1.0) * 0.9,
    });
    maker.tree
}

/// The cells of the same tree once its trunk fills two columns by two. Its foot stays where it is,
/// and the rest of the trunk lies to the east and to the south.
pub fn widened(tree: &Tree) -> Tree {
    // What stands on the trunk's own row or column is there twice, and the far side moves away.
    let twice = |v: i16| {
        let own = v.saturating_add(i16::from(v > 0));
        std::iter::once(own).chain((v == 0).then_some(1))
    };
    // A branch starts at the side of the trunk where it grows.
    let start = |from: i16, own: i16, side: i16| match (from, own) {
        (0, 0) => side,
        (0, _) => i16::from(own > 0),
        _ => from.saturating_add(i16::from(from > 0)),
    };
    let mut wide = Tree::new();
    for ((z, y, x), bit) in tree {
        for (v, u) in twice(*y).flat_map(|v| twice(*x).map(move |u| (v, u))) {
            let from = |(a, b, c): Spot| (start(a, *x, u), start(b, *y, v), c);
            let wood = match bit.wood {
                Wood::Bough(at) => Wood::Bough(from(at)),
                Wood::Branch(at) => Wood::Branch(from(at)),
                wood => wood,
            };
            wide.insert((*z, v, u), Bit { wood, ..*bit });
        }
    }
    wide
}

/// The cells of a tree as a turned camera sees them.
pub fn turned(tree: Tree, facing: Facing) -> Tree {
    if facing == Facing::North {
        return tree;
    }
    let turn = |(x, y, z): Spot| {
        let (x, y) = facing.way((x, y));
        (x, y, z)
    };
    tree.into_iter()
        .map(|((z, y, x), bit)| {
            let (x, y, z) = turn((x, y, z));
            let wood = match bit.wood {
                Wood::Bough(from) => Wood::Bough(turn(from)),
                Wood::Branch(from) => Wood::Branch(turn(from)),
                wood => wood,
            };
            ((z, y, x), Bit { wood, ..bit })
        })
        .collect()
}
