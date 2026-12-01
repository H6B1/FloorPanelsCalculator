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
        flip_hinge: false,
        opens_out: false,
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

#[test]
fn dragging_a_corner_changes_the_two_walls_next_to_it() {
    let mut plan = plan();

    plan.move_corner(0, 1, Point::new(5000.0, 0.0)).unwrap();

    let room = &plan.rooms()[0];
    assert_eq!(room.wall(0).unwrap().length(), 5000.0);
    assert_eq!(room.wall(2).unwrap().length(), 4000.0);
}

#[test]
fn a_corner_cannot_be_dragged_across_a_wall() {
    let mut plan = plan();
    let before = plan.clone();

    assert_eq!(
        plan.move_corner(0, 0, Point::new(5000.0, 1500.0)),
        Err(PlanError::WallsCross)
    );
    assert_eq!(plan, before);
}

#[test]
fn pushing_a_wall_makes_the_room_larger() {
    let mut plan = plan();

    // Wall 1 is the right side. It points down, so its normal points left and a
    // negative distance moves it outwards.
    plan.move_wall(0, 1, -500.0).unwrap();

    let corners = plan.rooms()[0].corners();
    assert_eq!(corners[1], Point::new(4500.0, 0.0));
    assert_eq!(corners[2], Point::new(4500.0, 3000.0));
}

#[test]
fn slanted_neighbour_walls_keep_their_direction() {
    // A trapezoid: the right side leans outwards going down.
    let mut plan = Plan::default();
    plan.add_room(room(&[(0.0, 0.0), (2000.0, 0.0), (3000.0, 2000.0), (0.0, 2000.0)]).unwrap());

    // Push the bottom wall 1000 mm further down.
    plan.move_wall(0, 2, -1000.0).unwrap();

    let corners = plan.rooms()[0].corners();
    assert_eq!(corners[2], Point::new(3500.0, 3000.0));
    assert_eq!(corners[3], Point::new(0.0, 3000.0));
}

#[test]
fn a_wall_cannot_be_pushed_through_the_opposite_one() {
    let mut plan = plan();

    assert_eq!(plan.move_wall(0, 1, 4500.0), Err(PlanError::WallsCross));
}

#[test]
fn a_door_stays_next_to_the_corner_that_did_not_move() {
    let mut plan = plan();
    // 200 mm from the end of the top wall (its right corner).
    plan.add_opening(0, door(0, 2900.0, 900.0)).unwrap();

    // Move the left corner further left: the wall grows to 5000 mm.
    plan.move_corner(0, 0, Point::new(-1000.0, 0.0)).unwrap();

    assert_eq!(plan.rooms()[0].openings()[0].offset_mm, 3900.0);
}

#[test]
fn a_door_slides_along_a_shrinking_wall_until_it_no_longer_fits() {
    let mut plan = plan();
    plan.add_opening(0, door(0, 3000.0, 900.0)).unwrap();

    plan.move_wall(0, 1, 2000.0).unwrap(); // the top wall is now 2000 mm
    assert_eq!(plan.rooms()[0].openings()[0].offset_mm, 1100.0);

    assert_eq!(plan.move_wall(0, 1, 1500.0), Err(PlanError::OutsideWall));
}

#[test]
fn a_door_can_move_to_another_room_or_stay_where_it_was() {
    let mut plan = plan();
    plan.add_room(room(&[(5000.0, 0.0), (5500.0, 0.0), (5500.0, 500.0)]).unwrap());
    plan.add_opening(0, door(0, 100.0, 900.0)).unwrap();

    // Too wide for the small room: the door stays.
    assert_eq!(
        plan.move_opening(0, 0, 1, door(0, 0.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(plan.rooms()[0].openings().len(), 1);

    plan.move_opening(0, 0, 1, door(0, 0.0, 400.0)).unwrap();
    assert!(plan.rooms()[0].openings().is_empty());
    assert_eq!(plan.rooms()[1].openings().len(), 1);
}

/// The swing of a 900 mm door, 100 mm along the top wall of the 4 m x 3 m room.
fn top_door_swing(plan: &Plan, change: impl FnOnce(&mut Opening)) -> (Point, Point, Point) {
    let mut opening = door(0, 100.0, 900.0);
    change(&mut opening);
    let swing = plan.rooms()[0].swing(&opening).unwrap();
    (swing.hinge, swing.closed, swing.open)
}

#[test]
fn a_door_opens_into_its_room() {
    let (hinge, closed, open) = top_door_swing(&plan(), |_| {});

    assert_eq!(hinge, Point::new(100.0, 0.0));
    assert_eq!(closed, Point::new(1000.0, 0.0));
    assert_eq!(open, Point::new(100.0, 900.0)); // downwards, into the room
}

#[test]
fn the_hinge_can_be_on_the_other_side() {
    let (hinge, closed, open) = top_door_swing(&plan(), |d| d.flip_hinge = true);

    assert_eq!(hinge, Point::new(1000.0, 0.0));
    assert_eq!(closed, Point::new(100.0, 0.0));
    assert_eq!(open, Point::new(1000.0, 900.0));
}

#[test]
fn a_door_can_open_outwards() {
    let (_, _, open) = top_door_swing(&plan(), |d| d.opens_out = true);

    assert_eq!(open, Point::new(100.0, -900.0));
}

#[test]
fn inwards_does_not_depend_on_the_drawing_direction() {
    // The same room, drawn anticlockwise. Its top wall is now the last one.
    let mut other = Plan::default();
    other.add_room(room(&[(0.0, 0.0), (0.0, 3000.0), (4000.0, 3000.0), (4000.0, 0.0)]).unwrap());

    let (_, _, open) = top_door_swing(&other, |d| d.wall = 3);

    assert_eq!(open.y, 900.0);
}
