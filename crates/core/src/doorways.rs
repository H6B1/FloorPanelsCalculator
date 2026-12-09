//! Floor under doors.
//!
//! A door in an inner wall is a hole in it, and there is always floor under it: a
//! strip as wide as the door and as deep as the wall. If both sides have the same
//! floor, the strip is one piece of it and panels run through. If they are
//! different floors, the strip is split down the middle of the wall.

use geo::{LineString, Polygon};

use crate::geometry::Point;
use crate::plan::{Opening, OpeningKind, Plan, WallRef};

/// The strip is made a little deeper than the wall, so that it overlaps the
/// regions on both sides and no hairline gap is left.
const OVERLAP_MM: f64 = 1.0;
/// How far from the wall the points that identify the two sides are.
const SIDE_REACH_MM: f64 = 30.0;

/// The floor strip under a door, and the two sides of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Doorway {
    /// The strip, as wide as the door and as deep as the wall.
    pub strip: Polygon<f64>,
    /// The half of the strip on side A (up to the middle of the wall).
    pub half_a: Polygon<f64>,
    /// The half of the strip on side B.
    pub half_b: Polygon<f64>,
    /// A point on side A of the wall, inside the region there.
    pub side_a: Point,
    /// A point on side B of the wall, inside the region there.
    pub side_b: Point,
}

/// The doorway of a door. `None` for windows, and for doors in outside walls,
/// which have no thickness and so no floor under them.
pub fn doorway(plan: &Plan, opening: &Opening) -> Option<Doorway> {
    if opening.kind != OpeningKind::Door || !matches!(opening.host, WallRef::Inner(_)) {
        return None;
    }
    let thickness = plan.thickness_of(opening.host);
    let wall = plan.wall(opening.host)?;
    let from = wall.point_at(opening.offset_mm);
    let to = wall.point_at(opening.offset_mm + opening.width_mm);
    let middle = wall.point_at(opening.offset_mm + opening.width_mm / 2.0);
    let normal = wall.normal();

    let across =
        |p: Point, distance: f64| Point::new(p.x + normal.x * distance, p.y + normal.y * distance);
    let half = thickness / 2.0 + OVERLAP_MM;
    // A rectangle from `inner` to `outer` (distances across the wall).
    let band = |inner: f64, outer: f64| {
        let corners: Vec<(f64, f64)> = [
            across(from, outer),
            across(to, outer),
            across(to, inner),
            across(from, inner),
        ]
        .iter()
        .map(|p| (p.x, p.y))
        .collect();
        Polygon::new(LineString::from(corners), Vec::new())
    };

    let side = thickness / 2.0 + SIDE_REACH_MM;
    Some(Doorway {
        strip: band(-half, half),
        half_a: band(0.0, half),
        half_b: band(-half, 0.0),
        side_a: across(middle, side),
        side_b: across(middle, -side),
    })
}
