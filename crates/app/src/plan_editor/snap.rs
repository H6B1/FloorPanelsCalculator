//! "Magnetic" drawing: moves a clicked point to where it was probably meant.

use floor_core::Point;

/// Clicked lengths and positions are rounded to this.
const GRID_MM: f64 = 10.0;
/// Walls are pulled to multiples of this angle.
const ANGLE_STEP: f64 = 45.0;
/// How close to such an angle the mouse must be.
const ANGLE_TOLERANCE: f64 = 5.0;

/// The point `length` millimetres from `from` in the direction `degrees`.
///
/// 0 is to the right, 90 down, 180 left and 270 up.
pub fn polar(from: Point, length: f64, degrees: f64) -> Point {
    let radians = degrees.to_radians();
    // Rounding removes leftovers such as 0.0000000000002 from cos(90°).
    let tidy = |value: f64| (value * 1000.0).round() / 1000.0;
    Point::new(
        tidy(from.x + length * radians.cos()),
        tidy(from.y + length * radians.sin()),
    )
}

/// The direction from `from` to `to` in degrees, from 0 up to 360.
pub fn angle(from: Point, to: Point) -> f64 {
    (to.y - from.y)
        .atan2(to.x - from.x)
        .to_degrees()
        .rem_euclid(360.0)
}

fn round_to_grid(value: f64) -> f64 {
    // Adding 0.0 turns "-0" into "0".
    (value / GRID_MM).round() * GRID_MM + 0.0
}

/// Moves `raw` to a helpful position.
///
/// - `draft`: corners of the room being drawn.
/// - `corners`: corners of finished rooms.
/// - `tolerance`: how far the magnet reaches.
/// - `free`: turns the magnet off (the Shift key).
pub fn snap(raw: Point, draft: &[Point], corners: &[Point], tolerance: f64, free: bool) -> Point {
    if free {
        return Point::new(raw.x.round(), raw.y.round());
    }
    // 1. The first corner, to close the room.
    if draft.len() >= 3 && raw.distance(draft[0]) <= tolerance {
        return draft[0];
    }
    // 2. A corner of another room.
    let nearest = corners
        .iter()
        .filter(|c| c.distance(raw) <= tolerance)
        .min_by(|a, b| a.distance(raw).total_cmp(&b.distance(raw)));
    if let Some(corner) = nearest {
        return *corner;
    }

    // Positions that walls can line up with.
    let guides = || draft.iter().chain(corners);
    let align = |value: f64, coordinate: fn(&Point) -> f64| {
        guides()
            .map(coordinate)
            .filter(|guide| (guide - value).abs() <= tolerance)
            .min_by(|a, b| (a - value).abs().total_cmp(&(b - value).abs()))
            .unwrap_or(value)
    };

    let Some(&last) = draft.last() else {
        // 3. The first corner of a room: line up with others, or use the grid.
        return Point::new(
            align(round_to_grid(raw.x), |p| p.x),
            align(round_to_grid(raw.y), |p| p.y),
        );
    };

    // 4. A new wall: pull the angle to a step and round the length.
    let direction = angle(last, raw);
    let step = (direction / ANGLE_STEP).round() * ANGLE_STEP;
    let direction = if (direction - step).abs() <= ANGLE_TOLERANCE {
        step
    } else {
        direction
    };
    let mut point = polar(last, round_to_grid(last.distance(raw)), direction);

    // 5. Horizontal and vertical walls can also line up with other corners.
    if point.y == last.y {
        point.x = align(point.x, |p| p.x);
    } else if point.x == last.x {
        point.y = align(point.y, |p| p.y);
    }
    point
}

// Tests are in `snap/tests.rs`.
#[cfg(test)]
mod tests;
