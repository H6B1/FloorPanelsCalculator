//! The areas that the walls enclose.

use floor_core::{InnerWall, Opening, OpeningKind, Plan, Point, WallRef, regions};

/// A wall as its two ends.
type Segment = ((f64, f64), (f64, f64));

fn plan_with(walls: &[Segment]) -> Plan {
    let mut plan = Plan::default();
    let corners = [(0.0, 0.0), (6000.0, 0.0), (6000.0, 4000.0), (0.0, 4000.0)]
        .map(|(x, y)| Point::new(x, y))
        .to_vec();
    plan.create_outline(corners).unwrap();
    for &(start, end) in walls {
        plan.add_inner_wall(InnerWall {
            start: Point::new(start.0, start.1),
            end: Point::new(end.0, end.1),
            thickness_mm: 100.0,
        })
        .unwrap();
    }
    plan
}

fn areas_m2(plan: &Plan) -> Vec<f64> {
    regions(plan)
        .iter()
        .map(|region| (region.area_mm2 / 1e4).round() / 1e2)
        .collect()
}

#[test]
fn without_an_outline_there_are_no_regions() {
    assert!(regions(&Plan::default()).is_empty());
}

#[test]
fn without_inner_walls_the_outline_is_one_region() {
    assert_eq!(areas_m2(&plan_with(&[])), [24.0]);
}

#[test]
fn a_wall_across_the_plan_makes_two_regions_and_takes_its_thickness() {
    // The wall covers x from 2950 to 3050: 6000 x 4000 minus 100 x 4000.
    let found = areas_m2(&plan_with(&[((3000.0, 0.0), (3000.0, 4000.0))]));

    assert_eq!(found, [11.8, 11.8]);
}

#[test]
fn a_wall_that_does_not_reach_the_other_side_does_not_split() {
    // 100 x 2000 mm is cut out, but the plan stays in one piece.
    let found = areas_m2(&plan_with(&[((3000.0, 0.0), (3000.0, 2000.0))]));

    assert_eq!(found, [23.8]);
}

#[test]
fn a_t_junction_makes_three_regions() {
    let plan = plan_with(&[
        ((3000.0, 0.0), (3000.0, 4000.0)),
        ((3000.0, 2000.0), (6000.0, 2000.0)),
    ]);

    let found = regions(&plan);
    assert_eq!(found.len(), 3);
    // The right half is split into two: 2950 x 1950 mm each, to within the
    // thickness of the walls.
    let small: Vec<f64> = found.iter().map(|r| r.area_mm2 / 1e6).collect();
    assert!(small.iter().any(|a| (a - 5.7525).abs() < 0.01), "{small:?}");
}

#[test]
fn doors_do_not_join_regions() {
    let mut plan = plan_with(&[((3000.0, 0.0), (3000.0, 4000.0))]);
    plan.add_opening(Opening {
        kind: OpeningKind::Door,
        host: WallRef::Inner(0),
        offset_mm: 500.0,
        width_mm: 900.0,
        flip_hinge: false,
        opens_out: false,
        double: false,
    })
    .unwrap();

    assert_eq!(regions(&plan).len(), 2);
}

#[test]
fn regions_come_in_reading_order_and_have_a_point_inside() {
    let plan = plan_with(&[((3000.0, 0.0), (3000.0, 4000.0))]);

    let found = regions(&plan);

    assert!(found[0].label_point.x < 3000.0);
    assert!(found[1].label_point.x > 3000.0);
}

#[test]
fn a_wall_that_stops_a_few_millimetres_short_of_the_outline_still_splits() {
    // Drawn on a 10 mm grid, "up to the wall" can easily end 5 mm short. That must
    // not leave a gap that joins the two rooms and loses the area of the wall.
    let found = areas_m2(&plan_with(&[((3000.0, 5.0), (3000.0, 3995.0))]));

    assert_eq!(found, [11.8, 11.8]);
}

#[test]
fn a_wall_that_stops_short_of_another_wall_still_closes_the_room() {
    let plan = plan_with(&[
        ((3000.0, 0.0), (3000.0, 4000.0)),
        ((3000.0, 2000.0), (6000.0, 2000.0)),
    ]);
    let attached = areas_m2(&plan);
    // The same, with the second wall stopping 8 mm before the first wall's face.
    let short = areas_m2(&plan_with(&[
        ((3000.0, 0.0), (3000.0, 4000.0)),
        ((3058.0, 2000.0), (6000.0, 2000.0)),
    ]));

    assert_eq!(attached.len(), 3);
    assert_eq!(short.len(), 3);
}
