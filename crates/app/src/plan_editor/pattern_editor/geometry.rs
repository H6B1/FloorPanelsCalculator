//! The maths of the custom pattern editor: where panels are, what overlaps, what
//! is left open, and where a dragged panel or repeat vector snaps to.

use floor_core::{CustomPattern, Point, Product, UnitPanel};

/// A rectangle in the unit: left, top, width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box2 {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Box2 {
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// The same box moved.
    pub fn moved(&self, by: Point) -> Box2 {
        Box2 {
            x: self.x + by.x,
            y: self.y + by.y,
            ..*self
        }
    }

    /// Area shared with another box.
    pub fn overlap(&self, other: &Box2) -> f64 {
        let w = self.right().min(other.right()) - self.x.max(other.x);
        let h = self.bottom().min(other.bottom()) - self.y.max(other.y);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }
}

/// The box of a panel of the unit.
pub fn panel_box(panel: &UnitPanel, product: &Product) -> Box2 {
    let (w, h) = if panel.rotated {
        (product.width_mm, product.length_mm)
    } else {
        (product.length_mm, product.width_mm)
    };
    Box2 {
        x: panel.x,
        y: panel.y,
        w,
        h,
    }
}

/// All boxes of the unit.
pub fn boxes(pattern: &CustomPattern, product: &Product) -> Vec<Box2> {
    pattern
        .panels
        .iter()
        .map(|panel| panel_box(panel, product))
        .collect()
}

/// The position of copy `(i, j)` of the unit.
pub fn copy_offset(pattern: &CustomPattern, i: i32, j: i32) -> Point {
    Point::new(
        f64::from(i) * pattern.repeat_x.x + f64::from(j) * pattern.repeat_y.x,
        f64::from(i) * pattern.repeat_x.y + f64::from(j) * pattern.repeat_y.y,
    )
}

/// The panels of the unit that overlap something, one flag per panel.
pub fn overlapping_panels(pattern: &CustomPattern, product: &Product) -> Vec<bool> {
    let own = boxes(pattern, product);
    own.iter()
        .enumerate()
        .map(|(index, panel)| {
            let inside = own
                .iter()
                .enumerate()
                .any(|(other, b)| other != index && panel.overlap(b) > 1.0);
            let copies = (-2..=2).any(|i| {
                (-2..=2).any(|j| {
                    (i, j) != (0, 0) && {
                        let by = copy_offset(pattern, i, j);
                        own.iter().any(|b| panel.overlap(&b.moved(by)) > 1.0)
                    }
                })
            });
            inside || copies
        })
        .collect()
}

/// Total overlap and open area per copy of the unit.
pub fn fit(pattern: &CustomPattern, product: &Product) -> (f64, f64) {
    let own = boxes(pattern, product);
    let mut overlap = 0.0;
    for (a, first) in own.iter().enumerate() {
        for second in &own[a + 1..] {
            overlap += first.overlap(second);
        }
    }
    // A panel and a neighbouring copy: every pair is seen from both sides, so half.
    let mut with_copies = 0.0;
    for i in -2..=2 {
        for j in -2..=2 {
            if (i, j) == (0, 0) {
                continue;
            }
            let by = copy_offset(pattern, i, j);
            for first in &own {
                for second in &own {
                    with_copies += first.overlap(&second.moved(by));
                }
            }
        }
    }
    overlap += with_copies / 2.0;
    let cell =
        (pattern.repeat_x.x * pattern.repeat_y.y - pattern.repeat_x.y * pattern.repeat_y.x).abs();
    let panels: f64 = own.iter().map(|b| b.w * b.h).sum();
    let gap = cell - (panels - overlap);
    (overlap, gap.max(0.0))
}

/// Pulls a panel at `(x, y)` of size `(w, h)` so that its edges line up with the
/// edges of `others` when they are within `tolerance`.
pub fn snap_panel(x: f64, y: f64, w: f64, h: f64, others: &[Box2], tolerance: f64) -> (f64, f64) {
    let pull = |own: [f64; 2], theirs: Vec<f64>| {
        own.iter()
            .flat_map(|e| theirs.iter().map(move |t| t - e))
            .filter(|d| d.abs() <= tolerance)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0)
    };
    let xs = others.iter().flat_map(|b| [b.x, b.right()]).collect();
    let ys = others.iter().flat_map(|b| [b.y, b.bottom()]).collect();
    (x + pull([x, x + w], xs), y + pull([y, y + h], ys))
}

/// Pulls the tip of a repeat vector (where the next copy starts) so that edges of
/// the copy line up with edges of the unit, within `tolerance`.
pub fn snap_repeat(tip: Point, unit: &[Box2], tolerance: f64) -> Point {
    let moved: Vec<Box2> = unit.iter().map(|b| b.moved(tip)).collect();
    let (x, y) = {
        let pull = |own: Vec<f64>, theirs: Vec<f64>| {
            own.iter()
                .flat_map(|e| theirs.iter().map(move |t| t - e))
                .filter(|d| d.abs() <= tolerance)
                .min_by(|a, b| a.abs().total_cmp(&b.abs()))
                .unwrap_or(0.0)
        };
        (
            pull(
                moved.iter().flat_map(|b| [b.x, b.right()]).collect(),
                unit.iter().flat_map(|b| [b.x, b.right()]).collect(),
            ),
            pull(
                moved.iter().flat_map(|b| [b.y, b.bottom()]).collect(),
                unit.iter().flat_map(|b| [b.y, b.bottom()]).collect(),
            ),
        )
    };
    Point::new(tip.x + x, tip.y + y)
}

// Tests are in `geometry/tests.rs`.
#[cfg(test)]
mod tests;
