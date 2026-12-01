//! The floor plan: which rooms, doors and windows are accepted.

use floor_core::{Opening, OpeningKind, Plan, PlanError, PlanRoom, Point, WallHit};

fn points(list: &[(f64, f64)]) -> Vec<Point> {
    list.iter().map(|&(x, y)| Point::new(x, y)).collect()
}

fn room(list: &[(f64, f64)]) -> Result<PlanRoom, PlanError> {
    PlanRoom::new("Room", points(list))
}

/// A 4 m x 3 m room. Wall 0 is the top, then clockwise.
fn plan() -> Plan {
    let mut plan = Plan::default();
    plan.add_room(room(&[(0.0, 0.0), (4000.0, 0.0), (4000.0, 3000.0), (0.0, 3000.0)]).unwrap());
    plan
}

fn door(wall: usize, offset_mm: f64, width_mm: f64) -> Opening {
    Opening {
        kind: OpeningKind::Door,
        wall,
        offset_mm,
        width_mm,
    }
}

#[test]
fn a_rectangular_room_has_four_walls_and_an_area() {
    let plan = plan();
    let room = &plan.rooms()[0];

    let lengths: Vec<f64> = room.walls().map(|wall| wall.length()).collect();
    assert_eq!(lengths, [4000.0, 3000.0, 4000.0, 3000.0]);
    assert!((room.area_m2() - 12.0).abs() < 1e-9);
}

#[test]
fn walls_may_be_at_any_angle() {
    // A right triangle: sides 3000, 4000 and 5000.
    let room = room(&[(0.0, 0.0), (3000.0, 0.0), (3000.0, 4000.0)]).unwrap();

    assert!((room.wall(2).unwrap().length() - 5000.0).abs() < 1e-9);
    assert!((room.area_m2() - 6.0).abs() < 1e-9);
}

#[test]
fn an_l_shaped_room_is_accepted_in_either_direction() {
    let mut corners = vec![
        (0.0, 0.0),
        (4000.0, 0.0),
        (4000.0, 2000.0),
        (2000.0, 2000.0),
        (2000.0, 3000.0),
        (0.0, 3000.0),
    ];
    assert!((room(&corners).unwrap().area_m2() - 10.0).abs() < 1e-9);

    corners.reverse();
    assert!((room(&corners).unwrap().area_m2() - 10.0).abs() < 1e-9);
}

#[test]
fn a_room_needs_three_corners() {
    assert_eq!(
        room(&[(0.0, 0.0), (1000.0, 0.0)]),
        Err(PlanError::TooFewCorners)
    );
}

#[test]
fn very_short_walls_are_refused() {
    assert_eq!(
        room(&[(0.0, 0.0), (5.0, 0.0), (1000.0, 1000.0)]),
        Err(PlanError::WallTooShort)
    );
}

#[test]
fn walls_that_cross_are_refused() {
    // A "bow tie": two walls cross in the middle.
    let bow_tie = [(0.0, 0.0), (1000.0, 1000.0), (1000.0, 0.0), (0.0, 1000.0)];

    assert_eq!(room(&bow_tie), Err(PlanError::WallsCross));
}

#[test]
fn a_corner_resting_on_another_wall_is_refused() {
    let pinched = [
        (0.0, 0.0),
        (2000.0, 0.0),
        (2000.0, 2000.0),
        (1000.0, 0.0), // on the first wall
        (0.0, 2000.0),
    ];

    assert_eq!(room(&pinched), Err(PlanError::WallsCross));
}

#[test]
fn a_wall_folding_back_is_refused() {
    let folded = [(0.0, 0.0), (2000.0, 0.0), (1000.0, 0.0), (1000.0, 1000.0)];

    assert_eq!(room(&folded), Err(PlanError::WallsCross));
}

#[test]
fn a_door_can_fill_a_wall_but_not_stick_out() {
    let mut plan = plan();

    assert_eq!(
        plan.add_opening(0, door(0, 3500.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(
        plan.add_opening(0, door(0, -1.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(plan.add_opening(0, door(0, 0.0, 4000.0)), Ok(()));
}

#[test]
fn openings_on_one_wall_may_touch_but_not_overlap() {
    let mut plan = plan();
    plan.add_opening(0, door(0, 100.0, 900.0)).unwrap();

    assert_eq!(
        plan.add_opening(0, door(0, 500.0, 900.0)),
        Err(PlanError::OpeningsOverlap)
    );
    assert_eq!(plan.add_opening(0, door(0, 1000.0, 900.0)), Ok(()));
    // The same distances on another wall are fine.
    assert_eq!(plan.add_opening(0, door(2, 500.0, 900.0)), Ok(()));
}

#[test]
fn a_door_can_be_moved_and_a_refused_move_changes_nothing() {
    let mut plan = plan();
    plan.add_opening(0, door(0, 100.0, 900.0)).unwrap();

    // Overlapping its own old position is allowed.
    plan.set_opening(0, 0, door(0, 200.0, 900.0)).unwrap();
    assert_eq!(
        plan.set_opening(0, 0, door(0, 9000.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(plan.rooms()[0].openings(), [door(0, 200.0, 900.0)]);
}

#[test]
fn removing_missing_items_is_an_error() {
    let mut plan = plan();

    assert_eq!(plan.remove_room(1), Err(PlanError::NotFound));
    assert_eq!(plan.remove_opening(0, 0), Err(PlanError::NotFound));
    assert_eq!(plan.remove_room(0), Ok(()));
    assert!(plan.rooms().is_empty());
}

#[test]
fn the_nearest_wall_is_found_with_the_position_along_it() {
    let plan = plan();

    assert_eq!(
        plan.nearest_wall(Point::new(1500.0, 40.0), 100.0),
        Some(WallHit {
            room: 0,
            wall: 0,
            along_mm: 1500.0
        })
    );
    // The middle of the room is far from every wall.
    assert_eq!(plan.nearest_wall(Point::new(2000.0, 1500.0), 100.0), None);
}
