//! Where text on the plan goes and how it is turned, so that it stays readable.

use floor_core::Point;

/// The angle to draw text at so that it runs along a wall and is never upside
/// down: the top of the text points up or to the left, never down or to the right.
///
/// `wall_deg` is the direction of the wall (0 right, 90 down); the result is in
/// the range -90 (included) to 90 (excluded). A vertical wall gives -90: the text
/// reads from bottom to top and its top points to the left.
pub fn upright(wall_deg: f64) -> f64 {
    let turned = wall_deg.rem_euclid(180.0);
    if turned >= 90.0 {
        turned - 180.0
    } else {
        turned
    }
}

/// Whether `point` is inside the polygon `ring` (even-odd rule).
pub fn inside(ring: &[Point], point: Point) -> bool {
    let mut result = false;
    for (index, a) in ring.iter().enumerate() {
        let b = ring[(index + 1) % ring.len()];
        let crosses = (a.y > point.y) != (b.y > point.y);
        if crosses && point.x < (b.x - a.x) * (point.y - a.y) / (b.y - a.y) + a.x {
            result = !result;
        }
    }
    result
}

/// A point `distance` away from `at`, on the side of the line with `normal` that
/// is outside `ring`.
pub fn outside(ring: &[Point], at: Point, normal: Point, distance: f64) -> Point {
    let toward = |sign: f64| {
        Point::new(
            at.x + normal.x * distance * sign,
            at.y + normal.y * distance * sign,
        )
    };
    if inside(ring, toward(1.0)) {
        toward(-1.0)
    } else {
        toward(1.0)
    }
}

/// A piece of text on the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Text {
    /// The centre of the text.
    pub at: Point,
    /// The text; `\n` starts a new line.
    pub text: String,
    /// Turn in degrees, see [`upright`].
    pub angle: f64,
}

impl Text {
    /// The box around the text, as (left, top, right, bottom), once it is turned.
    /// `size` is the font size; characters are taken as 0.6 of it wide.
    fn bounds(&self, size: f64) -> (f64, f64, f64, f64) {
        let lines = self.text.lines().count().max(1) as f64;
        let longest = self
            .text
            .lines()
            .map(|l| l.chars().count())
            .max()
            .unwrap_or(0) as f64;
        let (w, h) = (longest * size * 0.6 + size * 0.4, lines * size * 1.15);
        let (sin, cos) = self.angle.to_radians().sin_cos();
        let half_w = (w * cos.abs() + h * sin.abs()) / 2.0;
        let half_h = (w * sin.abs() + h * cos.abs()) / 2.0;
        (
            self.at.x - half_w,
            self.at.y - half_h,
            self.at.x + half_w,
            self.at.y + half_h,
        )
    }
}

/// Keeps the texts that do not cover an earlier one. Earlier texts are more
/// important. When zoomed out the boxes get close, so some are left out.
pub fn declutter(texts: Vec<Text>, size: f64) -> Vec<Text> {
    let mut kept: Vec<((f64, f64, f64, f64), Text)> = Vec::new();
    for text in texts {
        let b = text.bounds(size);
        let free = kept
            .iter()
            .all(|((l, t, r, bt), _)| b.2 <= *l || b.0 >= *r || b.3 <= *t || b.1 >= *bt);
        if free {
            kept.push((b, text));
        }
    }
    kept.into_iter().map(|(_, text)| text).collect()
}

// Tests are in `labels/tests.rs`.
#[cfg(test)]
mod tests;
