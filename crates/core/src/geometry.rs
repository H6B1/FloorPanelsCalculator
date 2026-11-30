//! Basic shapes.
//!
//! Only rectangles so far. Rooms with other angles come with the floor plan editor.

/// Lengths closer than this are treated as equal.
///
/// Decimal numbers are not stored exactly, so without a tolerance a rounding
/// error could create an extra, invisibly thin panel.
pub(crate) const EPSILON_MM: f64 = 1e-6;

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
