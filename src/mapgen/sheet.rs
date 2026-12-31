//! A fine grid for the flow of the sea. It has a rim of one more cell on every side, which copies
//! the other side of the planet to the east and to the west, so that whole rows can be computed
//! without looking for their neighbors.

/// Cells along each side, and with the rim.
pub const SIDE: usize = 256;
const WIDE: usize = 258;
const CELLS: i16 = 256;

#[derive(Clone)]
pub struct Sheet(Vec<f32>);

fn slot(x: i16, y: i16) -> usize {
    let row = usize::from(y.clamp(0, CELLS.saturating_sub(1)).unsigned_abs()).saturating_add(1);
    let column = usize::from(x.rem_euclid(CELLS).unsigned_abs()).saturating_add(1);
    row.saturating_mul(WIDE).saturating_add(column)
}

impl Sheet {
    pub fn new() -> Self {
        Self(vec![0.0; WIDE.saturating_mul(WIDE)])
    }

    pub fn from_fn(make: impl Fn(i16, i16) -> f32) -> Self {
        let mut sheet = Self::new();
        for y in 0..CELLS {
            for x in 0..CELLS {
                if let Some(value) = sheet.0.get_mut(slot(x, y)) {
                    *value = make(x, y);
                }
            }
        }
        sheet.wrap();
        sheet
    }

    pub fn get(&self, x: i16, y: i16) -> f32 {
        self.0.get(slot(x, y)).copied().unwrap_or(0.0)
    }

    /// The value at a place given in tiles from the middle of the planet.
    pub fn at(&self, x: f32, y: f32) -> f32 {
        let split = |place: f32| {
            let cell = (place + 256.0).mul_add(0.5, -0.25).clamp(-0.5, 255.5);
            let low = super::noise::column(cell - 0.5).unwrap_or(0);
            (low, cell - f32::from(low))
        };
        let ((x, east), (y, south)) = (split(x), split(y));
        let (u, v) = (x.saturating_add(1), y.saturating_add(1));
        let blend = |from: f32, to: f32, share: f32| (to - from).mul_add(share, from);
        blend(
            blend(self.get(x, y), self.get(u, y), east),
            blend(self.get(x, v), self.get(u, v), east),
            south,
        )
    }

    /// Fills the rim. The poles repeat their last row.
    fn wrap(&mut self) {
        for row in self.0.chunks_exact_mut(WIDE) {
            if let [west, first, .., last, east] = row {
                *west = *last;
                *east = *first;
            }
        }
        let end = WIDE.saturating_mul(SIDE);
        self.0.copy_within(WIDE..WIDE.saturating_mul(2), 0);
        self.0
            .copy_within(end..end.saturating_add(WIDE), end.saturating_add(WIDE));
    }

    /// Three rows with their rim: the one to the north, the row itself and the one to the south.
    pub fn rows(&self, row: usize) -> [&[f32]; 3] {
        let line = |row: usize| {
            let start = row.saturating_mul(WIDE);
            self.0.get(start..start.saturating_add(WIDE)).unwrap_or(&[])
        };
        [
            line(row),
            line(row.saturating_add(1)),
            line(row.saturating_add(2)),
        ]
    }

    /// A row without its rim.
    pub fn row(&self, row: usize) -> &[f32] {
        let start = row.saturating_add(1).saturating_mul(WIDE).saturating_add(1);
        self.0.get(start..start.saturating_add(SIDE)).unwrap_or(&[])
    }

    fn row_mut(&mut self, row: usize) -> &mut [f32] {
        let start = row.saturating_add(1).saturating_mul(WIDE).saturating_add(1);
        self.0
            .get_mut(start..start.saturating_add(SIDE))
            .unwrap_or(&mut [])
    }

    /// Changes every row, and then the rim.
    pub fn change(&mut self, change: impl Fn(usize, &mut [f32])) {
        for row in 0..SIDE {
            change(row, self.row_mut(row));
        }
        self.wrap();
    }

    /// One pass toward the flow that has the given vorticity. Dry cells stay at zero.
    pub fn relax(
        &mut self,
        spare: &mut Vec<f32>,
        target: &Self,
        wet: &Self,
        (haste, stretch): (f32, f32),
    ) {
        let whole = 1.0 / (4.0 + stretch);
        for row in 1..=SIDE {
            let start = row.saturating_mul(WIDE);
            let (before, rest) = self.0.split_at_mut(start);
            let (own, after) = rest.split_at_mut(WIDE);
            let north = before
                .get(start.saturating_sub(WIDE).saturating_add(1)..)
                .unwrap_or(&[]);
            let south = after.get(1..).unwrap_or(&[]);
            let Some((first, own)) = own.split_first_mut() else {
                continue;
            };
            let mut last = *first;
            let line = row.saturating_sub(1);
            let sides = north.iter().zip(south);
            let given = target.row(line).iter().zip(wet.row(line));
            // The values to the east, before they change.
            spare.clear();
            spare.extend(own.iter().skip(1));
            let mut ahead = spare.iter();
            for ((own, (north, south)), (target, wet)) in own.iter_mut().zip(sides).zip(given) {
                let east = ahead.next().copied().unwrap_or(0.0);
                let goal = (north + south + last + east - target) * whole;
                *own = (goal - *own).mul_add(haste, *own) * wet;
                last = *own;
            }
        }
        self.wrap();
    }
}
