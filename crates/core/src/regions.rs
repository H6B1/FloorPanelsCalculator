//! The separate areas that the walls enclose.
//!
//! Regions are not drawn. They fall out of the plan: the outline minus the thick
//! inner walls splits into one area per closed space. Doors do not join them;
//! floor under a door is a separate matter.

use geo::{Area, BooleanOps, InteriorPoint, LineString, MultiPolygon, Polygon, unary_union};

use crate::geometry::{Point, distance_to_segment};
use crate::plan::Plan;

/// Slivers smaller than this are leftovers of rounding, not rooms.
const MIN_REGION_MM2: f64 = 100.0;
/// An end of an inner wall that stops this close to another wall (or to the outline),
/// or that reaches into it, is attached to it. The editor rounds to 10 mm, so a wall
/// drawn "up to" another one can easily stop a few millimetres short; without this
/// a hairline gap would join two rooms and the areas would be wrong.
const ATTACHED_MM: f64 = 10.0;

/// One closed area of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    /// The area, with holes if a free-standing wall encloses something.
    pub shape: Polygon<f64>,
    /// Area in square millimetres.
    pub area_mm2: f64,
    /// A point inside the region, for a label.
    pub label_point: Point,
}

impl Region {
    /// True if `point` lies in the region.
    pub fn contains(&self, point: Point) -> bool {
        use geo::Contains;
        self.shape.contains(&geo::Point::new(point.x, point.y))
    }

    /// The outer ring first, then the rings of any holes. The last point of a
    /// ring is not repeated.
    pub fn rings(&self) -> Vec<Vec<Point>> {
        let ring = |line: &LineString<f64>| -> Vec<Point> {
            let mut points: Vec<Point> = line.0.iter().map(|c| Point::new(c.x, c.y)).collect();
            points.pop();
            points
        };
        std::iter::once(self.shape.exterior())
            .chain(self.shape.interiors())
            .map(ring)
            .collect()
    }
}

/// The regions of a plan, from top to bottom and left to right. Empty without an
/// outline.
pub fn regions(plan: &Plan) -> Vec<Region> {
    let corners = plan.outline();
    if corners.len() < 3 {
        return Vec::new();
    }
    let outline = polygon(corners);

    let walls: Vec<Polygon<f64>> = (0..plan.inner_walls().len())
        .map(|index| thick_wall(plan, index))
        .collect();
    let rooms: MultiPolygon<f64> = if walls.is_empty() {
        MultiPolygon::new(vec![outline])
    } else {
        outline.difference(&unary_union(&walls))
    };

    let mut found: Vec<Region> = rooms
        .0
        .into_iter()
        .filter(|shape| shape.unsigned_area() >= MIN_REGION_MM2)
        .filter_map(|shape| {
            let inside = shape.interior_point()?;
            Some(Region {
                area_mm2: shape.unsigned_area(),
                label_point: Point::new(inside.x(), inside.y()),
                shape,
            })
        })
        .collect();
    // A stable order, so that "Region 1" stays the same region while drawing.
    found.sort_by(|a, b| {
        let key = |region: &Region| {
            let first = region
                .shape
                .exterior()
                .0
                .iter()
                .fold((f64::MAX, f64::MAX), |(x, y), c| (x.min(c.x), y.min(c.y)));
            (first.1.round() as i64, first.0.round() as i64)
        };
        key(a).cmp(&key(b))
    });
    found
}

/// The outline or any list of corners as a polygon.
fn polygon(corners: &[Point]) -> Polygon<f64> {
    let ring: Vec<(f64, f64)> = corners.iter().map(|c| (c.x, c.y)).collect();
    Polygon::new(LineString::from(ring), Vec::new())
}

/// An inner wall as a rectangle. An end that is attached to another wall is made
/// longer, so that no gap is left at the join.
fn thick_wall(plan: &Plan, index: usize) -> Polygon<f64> {
    let wall = plan.inner_walls()[index];
    let length = wall.start.distance(wall.end);
    let (dx, dy) = (
        (wall.end.x - wall.start.x) / length,
        (wall.end.y - wall.start.y) / length,
    );
    let half = wall.thickness_mm / 2.0;

    // How much to lengthen the wall at one end: up to the middle of the wall it
    // belongs to, or past the outline.
    let extension = |end: Point| {
        let outline = plan.outline();
        let to_outline = (0..outline.len())
            .map(|i| distance_to_segment(end, outline[i], outline[(i + 1) % outline.len()]))
            .fold(f64::MAX, f64::min);
        if to_outline < ATTACHED_MM {
            return to_outline + wall.thickness_mm;
        }
        plan.inner_walls()
            .iter()
            .enumerate()
            .filter(|&(other, _)| other != index)
            .filter_map(|(_, o)| {
                let gap = distance_to_segment(end, o.start, o.end);
                // Reaching into the body of the other wall counts as touching it.
                (gap <= o.thickness_mm / 2.0 + ATTACHED_MM).then_some(gap.max(o.thickness_mm / 2.0))
            })
            .fold(0.0, f64::max)
    };
    let start = Point::new(
        wall.start.x - dx * extension(wall.start),
        wall.start.y - dy * extension(wall.start),
    );
    let end = Point::new(
        wall.end.x + dx * extension(wall.end),
        wall.end.y + dy * extension(wall.end),
    );
    // A direction at a right angle to the wall.
    let (nx, ny) = (-dy * half, dx * half);
    polygon(&[
        Point::new(start.x + nx, start.y + ny),
        Point::new(end.x + nx, end.y + ny),
        Point::new(end.x - nx, end.y - ny),
        Point::new(start.x - nx, start.y - ny),
    ])
}
