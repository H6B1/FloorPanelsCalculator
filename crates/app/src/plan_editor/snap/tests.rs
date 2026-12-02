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
    let result = snap(p(3_004.4, 60.0), &[p(0.0, 0.0)], &[], 50.0, true);

    assert_eq!(result, p(3_004.0, 60.0));
}

#[test]
fn a_point_just_left_of_zero_snaps_to_zero_not_minus_zero() {
    let result = snap(p(-3.0, -2.0), &[], &[], 50.0, false);

    assert!(result.x.is_sign_positive() && result.y.is_sign_positive());
}
