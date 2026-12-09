//! Moving and resizing the background picture with the mouse. Pure geometry, so
//! it can be tested without a browser.

use floor_core::{Background, Point};

/// The picture is never made narrower than this.
const MIN_WIDTH_MM: f64 = 100.0;

/// The corners of the picture: top left, top right, bottom right, bottom left.
pub fn corners(picture: &Background) -> [Point; 4] {
    let (x, y) = (picture.x_mm, picture.y_mm);
    let (right, bottom) = (x + picture.width_mm, y + picture.height_mm());
    [
        Point::new(x, y),
        Point::new(right, y),
        Point::new(right, bottom),
        Point::new(x, bottom),
    ]
}

/// True if `point` lies on the picture.
pub fn contains(picture: &Background, point: Point) -> bool {
    let [top_left, _, bottom_right, _] = corners(picture);
    (top_left.x..=bottom_right.x).contains(&point.x)
        && (top_left.y..=bottom_right.y).contains(&point.y)
}

/// The picture moved by (`dx`, `dy`).
pub fn moved(picture: &Background, dx: f64, dy: f64) -> Background {
    Background {
        x_mm: picture.x_mm + dx,
        y_mm: picture.y_mm + dy,
        ..picture.clone()
    }
}

/// The picture with `corner` (see [`corners`]) dragged to `mouse`. The opposite
/// corner stays where it is and the picture keeps its shape: the width follows
/// whichever of the two mouse distances asks for the larger picture.
pub fn resized(picture: &Background, corner: usize, mouse: Point) -> Background {
    let corners = corners(picture);
    let fixed = corners[(corner + 2) % 4];
    let held = corners[corner];
    // Which side of the fixed corner the dragged one is on.
    let sign_x = if held.x >= fixed.x { 1.0 } else { -1.0 };
    let sign_y = if held.y >= fixed.y { 1.0 } else { -1.0 };
    let from_x = (mouse.x - fixed.x) * sign_x;
    let from_y = (mouse.y - fixed.y) * sign_y / picture.aspect;
    let width = from_x.max(from_y).max(MIN_WIDTH_MM);
    Background {
        x_mm: if sign_x > 0.0 {
            fixed.x
        } else {
            fixed.x - width
        },
        y_mm: if sign_y > 0.0 {
            fixed.y
        } else {
            fixed.y - width * picture.aspect
        },
        width_mm: width,
        ..picture.clone()
    }
}

// Tests are in `picture/tests.rs`.
#[cfg(test)]
mod tests;
