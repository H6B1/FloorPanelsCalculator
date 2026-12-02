//! "Magnetic" drawing: moves a clicked point to where it was probably meant.

use floor_core::Point;

/// Clicked lengths and positions are rounded to this.
const GRID_MM: f64 = 10.0;
/// Walls are pulled to multiples of this angle.
const ANGLE_STEP: f64 = 45.0;
/// How close to such an angle the mouse must be.
const ANGLE_TOLERANCE: f64 = 5.0;
/// Angles are never finer than this. A tenth of a degree means nothing on a plan.
pub const MIN_ANGLE_DEG: f64 = 0.5;

/// The point `length` millimetres from `from` in the direction `degrees`.
///
/// 0 is to the right, 90 down, 180 left and 270 up.
pub fn polar(from: Point, length: f64, degrees: f64) -> Point {
    let radians = degrees.to_radians();
    // Rounding removes leftovers such as 0.0000000000002 from cos(90°).
    let tidy = |value: f64| (value * 1000.0).round() / 1000.0 + 0.0;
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

/// An angle rounded to the nearest [`MIN_ANGLE_DEG`], from 0 up to 360.
pub fn round_angle(degrees: f64) -> f64 {
    ((degrees / MIN_ANGLE_DEG).round() * MIN_ANGLE_DEG).rem_euclid(360.0)
}

fn round_to(value: f64, step: f64) -> f64 {
    // Adding 0.0 turns "-0" into "0".
    (value / step).round() * step + 0.0
}

/// The smallest difference between two directions, in degrees.
fn angle_gap(a: f64, b: f64) -> f64 {
    let gap = (a - b).rem_euclid(360.0);
    gap.min(360.0 - gap)
}

/// Moves `raw` to a helpful position.
///
/// - `draft`: points of the shape being drawn.
/// - `corners`: corners that attract the point and that it lines up with.
/// - `tolerance`: how far the magnet reaches.
/// - `free`: turns the magnet off (the Shift key). The point is then only rounded
///   to a millimetre and the angle to [`MIN_ANGLE_DEG`].
pub fn snap(raw: Point, draft: &[Point], corners: &[Point], tolerance: f64, free: bool) -> Point {
    snap_with(raw, draft, corners, &[], tolerance, free)
}

/// Like [`snap`], and a wall can also be pulled to one of `directions` (given in
/// degrees): parallel and at a right angle to the walls that are already there.
pub fn snap_with(
    raw: Point,
    draft: &[Point],
    corners: &[Point],
    directions: &[f64],
    tolerance: f64,
    free: bool,
) -> Point {
    if free {
        return match draft.last() {
            // The angle is still not finer than the minimum.
            Some(&last) => polar(
                last,
                last.distance(raw).round(),
                round_angle(angle(last, raw)),
            ),
            None => Point::new(raw.x.round() + 0.0, raw.y.round() + 0.0),
        };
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
            align(round_to(raw.x, GRID_MM), |p| p.x),
            align(round_to(raw.y, GRID_MM), |p| p.y),
        );
    };

    // 4. A new wall: pull the angle to a friendly one, else round it, and round
    //    the length. Friendly angles are multiples of 45° and the directions of
    //    walls that are there, also turned by a right angle.
    let wanted = angle(last, raw);
    let friendly = (0..8)
        .map(|step| f64::from(step) * ANGLE_STEP)
        .chain(
            directions
                .iter()
                .flat_map(|&d| [d, d + 90.0, d + 180.0, d + 270.0]),
        )
        .map(|candidate| candidate.rem_euclid(360.0))
        .filter(|&candidate| angle_gap(wanted, candidate) <= ANGLE_TOLERANCE)
        .min_by(|&a, &b| angle_gap(wanted, a).total_cmp(&angle_gap(wanted, b)));
    let direction = round_angle(friendly.unwrap_or(wanted));
    let mut point = polar(last, round_to(last.distance(raw), GRID_MM), direction);

    // 5. Horizontal and vertical walls can also line up with other corners.
    if point.y == last.y {
        point.x = align(point.x, |p| p.x);
    } else if point.x == last.x {
        point.y = align(point.y, |p| p.y);
    }
    point
}

/// Dashed lines to show what `point` lines up with: a vertical line to every anchor
/// with the same x, and a horizontal one to every anchor with the same y.
pub fn guide_lines(point: Point, anchors: &[Point]) -> Vec<(Point, Point)> {
    anchors
        .iter()
        .filter(|anchor| **anchor != point)
        .flat_map(|&anchor| {
            let vertical = ((anchor.x - point.x).abs() < 0.5).then_some((anchor, point));
            let horizontal = ((anchor.y - point.y).abs() < 0.5).then_some((anchor, point));
            [vertical, horizontal].into_iter().flatten()
        })
        .collect()
}

/// How far to shift a moved shape so that one of its `points` lines up with one
/// of the `guides`, in x and in y separately. Zero where nothing is close.
pub fn align_shift(points: &[Point], guides: &[Point], tolerance: f64) -> (f64, f64) {
    let best = |gaps: Vec<f64>| {
        gaps.into_iter()
            .filter(|gap| gap.abs() <= tolerance)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            .unwrap_or(0.0)
    };
    let in_x = points
        .iter()
        .flat_map(|p| guides.iter().map(move |g| g.x - p.x))
        .collect();
    let in_y = points
        .iter()
        .flat_map(|p| guides.iter().map(move |g| g.y - p.y))
        .collect();
    (best(in_x), best(in_y))
}

/// The direction of each segment between consecutive points, in degrees.
pub fn directions_of(points: &[Point]) -> Vec<f64> {
    points
        .windows(2)
        .filter(|pair| pair[0].distance(pair[1]) > 0.0)
        .map(|pair| angle(pair[0], pair[1]))
        .collect()
}

// Tests are in `snap/tests.rs`.
#[cfg(test)]
mod tests;
