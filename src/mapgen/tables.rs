//! Values known at a few points.

/// The value at a place between known points. Beyond both ends it no longer changes.
pub fn between(points: &[(f32, f32)], place: f32) -> f32 {
    let ends = points.first().zip(points.last());
    let Some((first, last)) = ends else {
        return 0.0;
    };
    if place <= first.0 {
        return first.1;
    }
    points
        .iter()
        .zip(points.iter().skip(1))
        .find(|(_, end)| place <= end.0)
        .map_or(last.1, |(start, end)| {
            let share = (place - start.0) / (end.0 - start.0);
            (end.1 - start.1).mul_add(share, start.1)
        })
}
