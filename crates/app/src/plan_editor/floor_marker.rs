//! A dot at the corner where a floor's panels start and an arrow along its rows.

use floor_core::{Mirror, Point, rotate};

/// Where the first panel starts and which way the rows run, on the plan.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marker {
    /// The starting corner of the floor.
    pub start: Point,
    /// A point along the first row, for the tip of the arrow.
    pub toward: Point,
}

/// The marker for a floor made of `rings` (the outlines of its regions), laid in
/// rows turned by `direction_deg` and mirrored by `mirror`; `arrow_mm` long.
///
/// Laying always starts at the top left of the floor in the frame of the rows, so
/// the start is that corner of the bounding box, brought back onto the plan.
pub fn marker(
    rings: &[Vec<Point>],
    direction_deg: f64,
    mirror: Mirror,
    arrow_mm: f64,
) -> Option<Marker> {
    let framed: Vec<Point> = rings
        .iter()
        .flatten()
        .map(|&p| mirror.apply(rotate(p, -direction_deg)))
        .collect();
    let left = framed.iter().map(|p| p.x).min_by(f64::total_cmp)?;
    let top = framed.iter().map(|p| p.y).min_by(f64::total_cmp)?;
    let to_plan = |p: Point| rotate(mirror.apply(p), direction_deg).tidy();
    Some(Marker {
        start: to_plan(Point::new(left, top)),
        toward: to_plan(Point::new(left + arrow_mm, top)),
    })
}

// Tests are in `floor_marker/tests.rs`.
#[cfg(test)]
mod tests;
