//! The floor plan: outline, inner walls, doors and windows.

use floor_core::{InnerWall, Opening, OpeningKind, Plan, PlanError, Point, WallHit, WallRef};

fn points(list: &[(f64, f64)]) -> Vec<Point> {
    list.iter().map(|&(x, y)| Point::new(x, y)).collect()
}

/// A plan with a 4 m x 3 m outline. Wall 0 is the top, then clockwise.
fn plan() -> Plan {
    let mut plan = Plan::default();
    plan.create_outline(points(&[
        (0.0, 0.0),
        (4000.0, 0.0),
        (4000.0, 3000.0),
        (0.0, 3000.0),
    ]))
    .unwrap();
    plan
}

fn door(host: WallRef, offset_mm: f64, width_mm: f64) -> Opening {
    Opening {
        kind: OpeningKind::Door,
        host,
        offset_mm,
        width_mm,
        flip_hinge: false,
        opens_out: false,
        double: false,
    }
}

fn wall_between(start: (f64, f64), end: (f64, f64)) -> InnerWall {
    InnerWall {
        start: Point::new(start.0, start.1),
        end: Point::new(end.0, end.1),
        thickness_mm: 100.0,
    }
}

fn top() -> WallRef {
    WallRef::Outline(0)
}

// ----- the outline -----

#[test]
fn a_rectangular_outline_has_four_walls_and_an_area() {
    let plan = plan();

    let lengths: Vec<f64> = plan.walls().map(|(_, wall)| wall.length()).collect();
    assert_eq!(lengths, [4000.0, 3000.0, 4000.0, 3000.0]);
    assert!((plan.outline_area_m2() - 12.0).abs() < 1e-9);
}

#[test]
fn there_is_only_one_outline() {
    let mut plan = plan();

    assert_eq!(
        plan.create_outline(points(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0)])),
        Err(PlanError::OutlineExists)
    );
}

#[test]
fn walls_may_be_at_any_angle() {
    // A right triangle: sides 3000, 4000 and 5000.
    let mut plan = Plan::default();
    plan.create_outline(points(&[(0.0, 0.0), (3000.0, 0.0), (3000.0, 4000.0)]))
        .unwrap();

    assert!((plan.wall(WallRef::Outline(2)).unwrap().length() - 5000.0).abs() < 1e-9);
    assert!((plan.outline_area_m2() - 6.0).abs() < 1e-9);
}

#[test]
fn the_outline_needs_three_corners_and_sensible_walls() {
    let mut plan = Plan::default();

    assert_eq!(
        plan.create_outline(points(&[(0.0, 0.0), (1000.0, 0.0)])),
        Err(PlanError::TooFewCorners)
    );
    assert_eq!(
        plan.create_outline(points(&[(0.0, 0.0), (5.0, 0.0), (1000.0, 1000.0)])),
        Err(PlanError::WallTooShort)
    );
    // A "bow tie": two walls cross in the middle.
    assert_eq!(
        plan.create_outline(points(&[
            (0.0, 0.0),
            (1000.0, 1000.0),
            (1000.0, 0.0),
            (0.0, 1000.0)
        ])),
        Err(PlanError::WallsCross)
    );
    // A wall folding back along its neighbour.
    assert_eq!(
        plan.create_outline(points(&[
            (0.0, 0.0),
            (2000.0, 0.0),
            (1000.0, 0.0),
            (1000.0, 1000.0)
        ])),
        Err(PlanError::WallsCross)
    );
    assert!(plan.outline().is_empty());
}

#[test]
fn a_rectangle_becomes_an_l_shape_by_adding_two_corners() {
    let mut plan = plan();

    // Put a corner on the right wall, 1000 mm from the top...
    let first = plan.insert_corner(1, 1000.0).unwrap();
    assert_eq!(first, 2);
    assert_eq!(plan.outline()[2], Point::new(4000.0, 1000.0));
    // ...and one on the new, lower part of that wall. Then drag them inwards.
    let second = plan.insert_corner(2, 500.0).unwrap();
    plan.move_corner(first, Point::new(2000.0, 1000.0)).unwrap();
    plan.move_corner(second, Point::new(2000.0, 3000.0))
        .unwrap_err();

    assert_eq!(plan.outline().len(), 6);
}

#[test]
fn removing_a_corner_turns_a_rectangle_into_a_triangle() {
    let mut plan = plan();

    plan.remove_corner(3).unwrap();

    assert_eq!(plan.outline().len(), 3);
    assert!((plan.outline_area_m2() - 6.0).abs() < 1e-9);
    // A triangle is the smallest outline.
    assert_eq!(plan.remove_corner(0), Err(PlanError::TooFewCorners));
}

#[test]
fn a_corner_cannot_be_put_close_to_an_end_or_on_a_door() {
    let mut plan = plan();
    plan.add_opening(door(top(), 1000.0, 900.0)).unwrap();

    assert_eq!(plan.insert_corner(0, 5.0), Err(PlanError::WallTooShort));
    assert_eq!(
        plan.insert_corner(0, 1400.0),
        Err(PlanError::PointInsideOpening)
    );
    assert!(plan.insert_corner(0, 2000.0).is_ok());
}

#[test]
fn doors_follow_their_wall_when_a_corner_is_inserted() {
    let mut plan = plan();
    plan.add_opening(door(top(), 100.0, 500.0)).unwrap(); // first half
    plan.add_opening(door(top(), 3000.0, 500.0)).unwrap(); // second half
    plan.add_opening(door(WallRef::Outline(1), 100.0, 500.0))
        .unwrap();

    plan.insert_corner(0, 2000.0).unwrap();

    let openings = plan.openings();
    assert_eq!((openings[0].host, openings[0].offset_mm), (top(), 100.0));
    assert_eq!(
        (openings[1].host, openings[1].offset_mm),
        (WallRef::Outline(1), 1000.0)
    );
    // The right wall is now wall 2.
    assert_eq!(openings[2].host, WallRef::Outline(2));
}

#[test]
fn a_corner_with_doors_next_to_it_cannot_be_removed() {
    let mut plan = plan();
    plan.add_opening(door(top(), 100.0, 500.0)).unwrap();

    assert_eq!(plan.remove_corner(1), Err(PlanError::CornerHasOpenings));
    // A corner whose walls are free can go.
    assert_eq!(plan.remove_corner(2), Ok(()));
}

#[test]
fn dragging_a_corner_changes_the_two_walls_next_to_it() {
    let mut plan = plan();

    plan.move_corner(1, Point::new(5000.0, 0.0)).unwrap();

    assert_eq!(plan.wall(top()).unwrap().length(), 5000.0);
    assert_eq!(plan.wall(WallRef::Outline(2)).unwrap().length(), 4000.0);
}

#[test]
fn a_corner_cannot_be_dragged_across_a_wall() {
    let mut plan = plan();
    let before = plan.clone();

    assert_eq!(
        plan.move_corner(0, Point::new(5000.0, 1500.0)),
        Err(PlanError::WallsCross)
    );
    assert_eq!(plan, before);
}

#[test]
fn pushing_a_wall_makes_the_room_larger() {
    let mut plan = plan();

    // Wall 1 is the right side. It points down, so its normal points left and a
    // negative distance moves it outwards.
    plan.move_outline_wall(1, -500.0).unwrap();

    assert_eq!(plan.outline()[1], Point::new(4500.0, 0.0));
    assert_eq!(plan.outline()[2], Point::new(4500.0, 3000.0));
}

#[test]
fn slanted_neighbour_walls_keep_their_direction() {
    // A trapezoid: the right side leans outwards going down.
    let mut plan = Plan::default();
    plan.create_outline(points(&[
        (0.0, 0.0),
        (2000.0, 0.0),
        (3000.0, 2000.0),
        (0.0, 2000.0),
    ]))
    .unwrap();

    // Push the bottom wall 1000 mm further down.
    plan.move_outline_wall(2, -1000.0).unwrap();

    assert_eq!(plan.outline()[2], Point::new(3500.0, 3000.0));
    assert_eq!(plan.outline()[3], Point::new(0.0, 3000.0));
}

#[test]
fn a_wall_cannot_be_pushed_through_the_opposite_one() {
    let mut plan = plan();

    assert_eq!(
        plan.move_outline_wall(1, 4500.0),
        Err(PlanError::WallsCross)
    );
}

#[test]
fn removing_the_outline_removes_everything_inside() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 0.0), (2000.0, 3000.0)))
        .unwrap();
    plan.add_opening(door(WallRef::Inner(0), 100.0, 900.0))
        .unwrap();

    plan.remove_outline();

    assert_eq!(plan, Plan::default());
}

// ----- inner walls -----

#[test]
fn an_inner_wall_has_a_thickness_and_lies_inside_the_outline() {
    let mut plan = plan();

    let index = plan
        .add_inner_wall(wall_between((2000.0, 0.0), (2000.0, 3000.0)))
        .unwrap();

    assert_eq!(index, 0);
    assert_eq!(plan.thickness_of(WallRef::Inner(0)), 100.0);
    assert_eq!(plan.thickness_of(top()), 0.0);
}

#[test]
fn invalid_inner_walls_are_refused() {
    let mut plan = plan();

    assert_eq!(
        plan.add_inner_wall(wall_between((2000.0, 0.0), (6000.0, 3000.0))),
        Err(PlanError::WallOutside)
    );
    assert_eq!(
        plan.add_inner_wall(wall_between((2000.0, 0.0), (2003.0, 0.0))),
        Err(PlanError::WallTooShort)
    );
    let mut thick = wall_between((2000.0, 0.0), (2000.0, 3000.0));
    thick.thickness_mm = 0.0;
    assert_eq!(plan.add_inner_wall(thick), Err(PlanError::InvalidThickness));
    thick.thickness_mm = 5000.0;
    assert_eq!(plan.add_inner_wall(thick), Err(PlanError::InvalidThickness));
    assert!(plan.inner_walls().is_empty());
}

#[test]
fn an_inner_wall_cannot_exist_without_an_outline() {
    let mut plan = Plan::default();

    assert_eq!(
        plan.add_inner_wall(wall_between((0.0, 0.0), (1000.0, 0.0))),
        Err(PlanError::NoOutline)
    );
}

#[test]
fn an_inner_wall_can_be_moved_and_its_doors_stay_on_it() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 0.0), (2000.0, 3000.0)))
        .unwrap();
    plan.add_opening(door(WallRef::Inner(0), 500.0, 900.0))
        .unwrap();

    plan.set_inner_wall(0, wall_between((2500.0, 0.0), (2500.0, 3000.0)))
        .unwrap();

    assert_eq!(plan.openings()[0].offset_mm, 500.0);
    assert_eq!(plan.wall(WallRef::Inner(0)).unwrap().start.x, 2500.0);
}

#[test]
fn removing_an_inner_wall_removes_its_doors_and_renumbers_the_rest() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((1000.0, 0.0), (1000.0, 3000.0)))
        .unwrap();
    plan.add_inner_wall(wall_between((3000.0, 0.0), (3000.0, 3000.0)))
        .unwrap();
    plan.add_opening(door(WallRef::Inner(0), 100.0, 500.0))
        .unwrap();
    plan.add_opening(door(WallRef::Inner(1), 200.0, 500.0))
        .unwrap();

    plan.remove_inner_wall(0).unwrap();

    assert_eq!(plan.openings().len(), 1);
    assert_eq!(plan.openings()[0].host, WallRef::Inner(0));
    assert_eq!(plan.openings()[0].offset_mm, 200.0);
}

// ----- doors and windows -----

#[test]
fn a_door_can_fill_a_wall_but_not_stick_out() {
    let mut plan = plan();

    assert_eq!(
        plan.add_opening(door(top(), 3500.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(
        plan.add_opening(door(top(), -1.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(
        plan.add_opening(door(top(), 0.0, 0.0)),
        Err(PlanError::InvalidWidth)
    );
    assert!(plan.add_opening(door(top(), 0.0, 4000.0)).is_ok());
}

#[test]
fn openings_on_one_wall_may_touch_but_not_overlap() {
    let mut plan = plan();
    plan.add_opening(door(top(), 100.0, 900.0)).unwrap();

    assert_eq!(
        plan.add_opening(door(top(), 500.0, 900.0)),
        Err(PlanError::OpeningsOverlap)
    );
    assert!(plan.add_opening(door(top(), 1000.0, 900.0)).is_ok());
    // The same distances on another wall are fine.
    assert!(
        plan.add_opening(door(WallRef::Outline(2), 500.0, 900.0))
            .is_ok()
    );
}

#[test]
fn a_door_can_be_moved_and_a_refused_move_changes_nothing() {
    let mut plan = plan();
    plan.add_opening(door(top(), 100.0, 900.0)).unwrap();

    // Overlapping its own old position is allowed.
    plan.set_opening(0, door(top(), 200.0, 900.0)).unwrap();
    assert_eq!(
        plan.set_opening(0, door(top(), 9000.0, 900.0)),
        Err(PlanError::OutsideWall)
    );
    assert_eq!(plan.openings(), [door(top(), 200.0, 900.0)]);
}

#[test]
fn a_door_stays_next_to_the_corner_that_did_not_move() {
    let mut plan = plan();
    // 200 mm from the end of the top wall (its right corner).
    plan.add_opening(door(top(), 2900.0, 900.0)).unwrap();

    // Move the left corner further left: the wall grows to 5000 mm.
    plan.move_corner(0, Point::new(-1000.0, 0.0)).unwrap();

    assert_eq!(plan.openings()[0].offset_mm, 3900.0);
}

#[test]
fn a_door_slides_along_a_shrinking_wall_until_it_no_longer_fits() {
    let mut plan = plan();
    plan.add_opening(door(top(), 3000.0, 900.0)).unwrap();

    plan.move_outline_wall(1, 2000.0).unwrap(); // the top wall is now 2000 mm
    assert_eq!(plan.openings()[0].offset_mm, 1100.0);

    assert_eq!(
        plan.move_outline_wall(1, 1500.0),
        Err(PlanError::OutsideWall)
    );
}

#[test]
fn removing_a_missing_item_is_an_error() {
    let mut plan = plan();

    assert_eq!(plan.remove_opening(0), Err(PlanError::NotFound));
    assert_eq!(plan.remove_inner_wall(0), Err(PlanError::NotFound));
    assert_eq!(plan.remove_corner(9), Err(PlanError::NotFound));
}

#[test]
fn the_nearest_wall_is_found_with_the_position_along_it() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 0.0), (2000.0, 3000.0)))
        .unwrap();

    assert_eq!(
        plan.nearest_wall(Point::new(1500.0, 40.0), 100.0),
        Some(WallHit {
            host: top(),
            along_mm: 1500.0
        })
    );
    assert_eq!(
        plan.nearest_wall(Point::new(2030.0, 1200.0), 100.0),
        Some(WallHit {
            host: WallRef::Inner(0),
            along_mm: 1200.0
        })
    );
    assert_eq!(plan.nearest_wall(Point::new(1000.0, 1500.0), 100.0), None);
}

// ----- how doors swing -----

/// The swing of a 900 mm door, 100 mm along the top wall.
fn top_door_swing(plan: &Plan, change: impl FnOnce(&mut Opening)) -> (Point, Point, Point) {
    let mut opening = door(top(), 100.0, 900.0);
    change(&mut opening);
    let swing = plan.swing(&opening).unwrap();
    (swing.hinge, swing.closed, swing.open)
}

#[test]
fn a_door_opens_into_the_room() {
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
    // The same outline, drawn anticlockwise. Its top wall is now the last one.
    let mut other = Plan::default();
    other
        .create_outline(points(&[
            (0.0, 0.0),
            (0.0, 3000.0),
            (4000.0, 3000.0),
            (4000.0, 0.0),
        ]))
        .unwrap();

    let mut opening = door(WallRef::Outline(3), 100.0, 900.0);
    opening.flip_hinge = false;
    let swing = other.swing(&opening).unwrap();

    assert_eq!(swing.open.y, 900.0);
}

#[test]
fn doors_in_inner_walls_open_towards_side_a() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 0.0), (2000.0, 3000.0)))
        .unwrap();
    // The wall points down, so side A (its normal) is to the left of the screen.
    let mut opening = door(WallRef::Inner(0), 100.0, 900.0);
    let normal = plan.swing(&opening).unwrap().open;
    opening.opens_out = true;
    let reverse = plan.swing(&opening).unwrap().open;

    assert_eq!(normal.x, 1100.0);
    assert_eq!(reverse.x, 2900.0);
}

#[test]
fn coordinates_are_never_negative_zero() {
    let corner = Point::new(-0.0001, 0.0).tidy();

    assert!(corner.x.is_sign_positive(), "{}", corner.x);
}

#[test]
fn a_longer_inner_wall_grows_the_other_way_when_the_end_would_leave_the_outline() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 1000.0), (2000.0, 3000.0)))
        .unwrap();

    // 2500 mm long from y = 1000 would end at 3500, below the outline's edge at
    // 3000, so the start moves up instead.
    plan.resize_inner_wall(0, 2500.0).unwrap();

    let wall = plan.inner_walls()[0];
    assert_eq!(wall.end, Point::new(2000.0, 3000.0));
    assert_eq!(wall.start, Point::new(2000.0, 500.0));
}

#[test]
fn an_inner_wall_that_fits_nowhere_is_refused_when_resized() {
    let mut plan = plan();
    plan.add_inner_wall(wall_between((2000.0, 1000.0), (2000.0, 3000.0)))
        .unwrap();
    let before = plan.clone();

    assert_eq!(
        plan.resize_inner_wall(0, 9000.0),
        Err(PlanError::WallOutside)
    );
    assert_eq!(plan, before);
}
