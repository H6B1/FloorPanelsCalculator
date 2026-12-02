//! Basic shapes: points, wall segments and rectangles.

use serde::{Deserialize, Serialize};

/// Lengths closer than this are treated as equal.
///
/// Decimal numbers are not stored exactly, so without a tolerance a rounding
/// error could create an extra, invisibly thin panel.
pub(crate) const EPSILON_MM: f64 = 1e-6;

/// A position on the plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// Distance to the right.
    pub x: f64,
    /// Distance downwards.
    pub y: f64,
}

impl Point {
    /// Creates a point.
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    /// The point rounded to a thousandth of a millimetre, which removes
    /// leftovers such as 4.999999999 after calculations.
    pub fn tidy(self) -> Self {
        // Adding 0.0 turns "-0" into "0".
        let round = |value: f64| (value * 1000.0).round() / 1000.0 + 0.0;
        Self::new(round(self.x), round(self.y))
    }

    /// Straight-line distance to `other`.
    pub fn distance(self, other: Point) -> f64 {
        (other.x - self.x).hypot(other.y - self.y)
    }
}

/// Turns a point around (0, 0). Positive angles turn clockwise on screen.
pub fn rotate(point: Point, degrees: f64) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point::new(point.x * cos - point.y * sin, point.x * sin + point.y * cos).tidy()
}

/// Turning a shape over left to right and/or top to bottom. It makes the corner
/// where panels are started the top left one, which is where laying always begins.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mirror {
    /// Swap left and right.
    pub x: bool,
    /// Swap top and bottom.
    pub y: bool,
}

impl Mirror {
    /// The mirrored point (mirrored around (0, 0)).
    pub fn apply(self, point: Point) -> Point {
        Point::new(
            if self.x { -point.x } else { point.x } + 0.0,
            if self.y { -point.y } else { point.y } + 0.0,
        )
    }
}

/// Shortest distance from `point` to the line segment between `a` and `b`.
pub fn distance_to_segment(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return point.distance(a);
    }
    // How far along the segment the closest point is: 0 is `a`, 1 is `b`.
    let t = (((point.x - a.x) * dx + (point.y - a.y) * dy) / length_squared).clamp(0.0, 1.0);
    point.distance(Point::new(a.x + t * dx, a.y + t * dy))
}

/// True if the segments `a`-`b` and `c`-`d` cross, or come within `tolerance`.
pub fn segments_touch(a: Point, b: Point, c: Point, d: Point, tolerance: f64) -> bool {
    // Positive on one side of the line from `from` to `to`, negative on the other.
    let side = |from: Point, to: Point, p: Point| {
        (to.x - from.x) * (p.y - from.y) - (to.y - from.y) * (p.x - from.x)
    };
    // They cross if each segment has its two ends on opposite sides of the other.
    let cross = side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0;

    cross
        || distance_to_segment(c, a, b) < tolerance
        || distance_to_segment(d, a, b) < tolerance
        || distance_to_segment(a, c, d) < tolerance
        || distance_to_segment(b, c, d) < tolerance
}

/// A rectangle whose sides are parallel to the X and Y axes.
///
/// X grows to the right and Y grows downwards, as on a computer screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Position of the left side.
    pub x: f64,
    /// Position of the top side.
    pub y: f64,
    /// Size along X.
    pub length: f64,
    /// Size along Y.
    pub width: f64,
}

impl Rect {
    /// Position of the right side.
    pub fn right(&self) -> f64 {
        self.x + self.length
    }

    /// Position of the bottom side.
    pub fn bottom(&self) -> f64 {
        self.y + self.width
    }

    /// Area in square millimetres.
    pub fn area_mm2(&self) -> f64 {
        self.length * self.width
    }

    /// The part shared with `other`, or `None` if they do not overlap.
    ///
    /// Rectangles that only touch along a side do not overlap.
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let length = self.right().min(other.right()) - x;
        let width = self.bottom().min(other.bottom()) - y;

        (length > EPSILON_MM && width > EPSILON_MM).then_some(Rect {
            x,
            y,
            length,
            width,
        })
    }
}
