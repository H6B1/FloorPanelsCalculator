//! Floor under doors.
//!
//! A door in an inner wall is a hole in it. If the floor is to continue under the
//! door, a strip as wide as the door and as deep as the wall is added to the
//! floor, so that panels can run through.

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
    let corners: Vec<(f64, f64)> = [
        across(from, half),
        across(to, half),
        across(to, -half),
        across(from, -half),
    ]
    .iter()
    .map(|p| (p.x, p.y))
    .collect();

    let side = thickness / 2.0 + SIDE_REACH_MM;
    Some(Doorway {
        strip: Polygon::new(LineString::from(corners), Vec::new()),
        side_a: across(middle, side),
        side_b: across(middle, -side),
    })
}
