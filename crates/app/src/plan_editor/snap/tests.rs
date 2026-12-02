//! Where a click ends up.

use super::*;

fn p(x: f64, y: f64) -> Point {
    Point::new(x, y)
}

#[test]
fn angles_are_measured_clockwise_from_the_right() {
    let origin = p(0.0, 0.0);

    assert_eq!(polar(origin, 100.0, 0.0), p(100.0, 0.0));
    assert_eq!(polar(origin, 100.0, 90.0), p(0.0, 100.0)); // down
    assert_eq!(polar(origin, 100.0, 270.0), p(0.0, -100.0)); // up
    assert_eq!(angle(origin, p(0.0, -5.0)), 270.0);
}

#[test]
fn an_almost_horizontal_wall_becomes_horizontal() {
    let result = snap(p(3_004.0, 60.0), &[p(0.0, 0.0)], &[], 50.0, false);

    assert_eq!(result, p(3_000.0, 0.0));
}

#[test]
fn other_angles_are_kept_and_the_length_is_rounded() {
    let raw = polar(p(0.0, 0.0), 2_003.0, 30.0);
    let result = snap(raw, &[p(0.0, 0.0)], &[], 50.0, false);

    assert!((p(0.0, 0.0).distance(result) - 2_000.0).abs() < 0.01);
    assert!((angle(p(0.0, 0.0), result) - 30.0).abs() < 0.01);
}

#[test]
fn clicking_near_the_first_corner_closes_the_room() {
    let draft = [p(0.0, 0.0), p(3_000.0, 0.0), p(3_000.0, 2_000.0)];

    assert_eq!(snap(p(30.0, 20.0), &draft, &[], 50.0, false), draft[0]);
}

#[test]
fn a_wall_lines_up_with_an_earlier_corner() {
    // Drawing the third wall leftwards: it should end exactly below the start.
    let draft = [p(0.0, 0.0), p(3_000.0, 0.0), p(3_000.0, 2_000.0)];

    let result = snap(p(35.0, 2_010.0), &draft, &[], 50.0, false);

    assert_eq!(result, p(0.0, 2_000.0));
}

#[test]
fn corners_of_other_rooms_attract_the_mouse() {
    let corners = [p(1_234.0, 567.0)];

    assert_eq!(
        snap(p(1_250.0, 580.0), &[], &corners, 50.0, false),
        corners[0]
    );
}

#[test]
fn shift_turns_snapping_off() {
    // Without a start point, the position is only rounded to a millimetre.
    assert_eq!(
        snap(p(3_004.4, 60.2), &[], &[], 50.0, true),
        p(3_004.0, 60.0)
    );

    // With a start point, the length is rounded to a millimetre and the direction
    // to half a degree, so nothing is pulled to 45° or to the grid.
    let start = p(0.0, 0.0);
    let result = snap(p(3_004.4, 60.0), &[start], &[], 50.0, true);
    assert!((start.distance(result) - 3_005.0).abs() < 0.5); // the true length is 3004.99
    assert!((angle(start, result) - 1.0).abs() < 0.05); // 1.14° rounds to 1°
}

#[test]
fn a_point_just_left_of_zero_snaps_to_zero_not_minus_zero() {
    let result = snap(p(-3.0, -2.0), &[], &[], 50.0, false);

    assert!(result.x.is_sign_positive() && result.y.is_sign_positive());
}

// ----- angles, directions of other walls, and guides -----

#[test]
fn angles_are_never_finer_than_half_a_degree() {
    assert_eq!(round_angle(33.2), 33.0);
    assert_eq!(round_angle(33.3), 33.5);
    assert_eq!(round_angle(359.9), 0.0);
    assert_eq!(round_angle(-0.1), 0.0);
}

#[test]
fn a_free_wall_still_gets_a_whole_half_degree() {
    let start = p(0.0, 0.0);
    let raw = polar(start, 2_000.0, 33.2);

    let result = snap(raw, &[start], &[], 50.0, true);

    assert!((angle(start, result) - 33.0).abs() < 0.05);
}

#[test]
fn a_snapped_wall_has_a_half_degree_angle_too() {
    let start = p(0.0, 0.0);
    let raw = polar(start, 2_000.0, 20.2);

    let result = snap(raw, &[start], &[], 50.0, false);

    assert!((angle(start, result) - 20.0).abs() < 0.05);
}

#[test]
fn a_wall_can_be_pulled_parallel_to_another_wall() {
    // An existing wall at 30°. A new one drawn at 32° snaps to 30°.
    let start = p(0.0, 0.0);
    let raw = polar(start, 2_000.0, 32.0);

    let result = snap_with(raw, &[start], &[], &[30.0], 50.0, false);

    assert!((angle(start, result) - 30.0).abs() < 0.05);
}

#[test]
fn a_wall_can_be_pulled_to_a_right_angle_with_another_wall() {
    let start = p(0.0, 0.0);
    let raw = polar(start, 2_000.0, 122.0); // 30° + 90° = 120°

    let result = snap_with(raw, &[start], &[], &[30.0], 50.0, false);

    assert!((angle(start, result) - 120.0).abs() < 0.05);
}

#[test]
fn directions_that_are_far_away_are_ignored() {
    let start = p(0.0, 0.0);
    let raw = polar(start, 2_000.0, 80.0);

    let result = snap_with(raw, &[start], &[], &[30.0], 50.0, false);

    assert!((angle(start, result) - 80.0).abs() < 0.05);
}

#[test]
fn guide_lines_go_to_points_with_the_same_x_or_y() {
    let anchors = [p(100.0, 0.0), p(500.0, 300.0), p(900.0, 900.0)];

    let lines = guide_lines(p(100.0, 300.0), &anchors);

    assert_eq!(
        lines,
        [
            (p(100.0, 0.0), p(100.0, 300.0)),
            (p(500.0, 300.0), p(100.0, 300.0))
        ]
    );
}

#[test]
fn a_moved_wall_lines_up_with_the_ends_of_others() {
    // A wall end that is 30 mm short of lining up with a guide.
    let (dx, dy) = align_shift(&[p(970.0, 500.0)], &[p(1_000.0, 0.0)], 50.0);

    assert_eq!((dx, dy), (30.0, 0.0));
}

#[test]
fn alignment_ignores_guides_that_are_too_far() {
    assert_eq!(
        align_shift(&[p(0.0, 0.0)], &[p(500.0, 500.0)], 50.0),
        (0.0, 0.0)
    );
}

#[test]
fn directions_of_a_drawing_are_those_of_its_segments() {
    let directions = directions_of(&[p(0.0, 0.0), p(1_000.0, 0.0), p(1_000.0, 500.0)]);

    assert_eq!(directions, [0.0, 90.0]);
}
