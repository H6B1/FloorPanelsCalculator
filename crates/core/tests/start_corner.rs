//! Choosing the corner where laying starts.
//!
//! One region of 4010 x 2010 mm, so a floor of 4000 x 2000 mm from (5, 5) to
//! (4005, 2005). Panels are 1000 x 200 mm, and every second row is shifted by
//! 300 mm, so that the first piece of such a row shows where laying starts.

use floor_core::{
    Estimate, Floor, Mirror, OffsetMode, PatternSpec, Plan, Point, Product, Settings, StartCorner,
    estimate,
};

fn estimate_from(corner: StartCorner, direction_deg: f64) -> Estimate {
    let mut plan = Plan::default();
    plan.create_outline(
        [(0.0, 0.0), (4010.0, 0.0), (4010.0, 2010.0), (0.0, 2010.0)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let mut floor = Floor::new("Floor 1");
    floor.product = Product {
        length_mm: 1000.0,
        width_mm: 200.0,
        panels_per_pack: 8,
        price: None,
    };
    floor.pattern = PatternSpec {
        kind: floor_core::PatternKind::Straight,
        row_offsets_mm: vec![0.0, 300.0],
        offset_mode: OffsetMode::FromFirstRow,
        row_direction_deg: direction_deg,
        start_corner: corner,
    };
    plan.add_floor(floor).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    estimate(&plan, &Settings::default()).unwrap()
}

/// The first piece of the second row, and the first panel of the first row, in
/// the frame of the rows.
fn first_pieces(estimate: &Estimate) -> (f64, f64, f64) {
    let panels = &estimate.floors[0].layout.panels;
    let second_row = panels.iter().find(|p| p.row == 1).unwrap();
    let first_row = panels.iter().find(|p| p.row == 0).unwrap();
    (
        second_row.pieces[0].bounds.x,
        second_row.pieces[0].bounds.length,
        first_row.panel.y,
    )
}

#[test]
fn laying_starts_at_the_top_left_by_default() {
    let (x, length, y) = first_pieces(&estimate_from(StartCorner::TopLeft, 0.0));

    // The cut piece of row 2 is against the left wall, and row 1 is at the top.
    assert_eq!((x, length, y), (5.0, 300.0, 5.0));
}

#[test]
fn laying_can_start_at_the_top_right() {
    let result = estimate_from(StartCorner::TopRight, 0.0);
    let (x, length, y) = first_pieces(&result);

    // The shape is turned over left to right, so x runs from -4005. The cut piece
    // is now against the right wall, at plan x from 3705 to 4005.
    assert_eq!((x, length, y), (-4005.0, 300.0, 5.0));
    assert_eq!(result.floors[0].mirror, Mirror { x: true, y: false });
}

#[test]
fn laying_can_start_at_the_bottom_left() {
    let result = estimate_from(StartCorner::BottomLeft, 0.0);
    let (x, _, y) = first_pieces(&result);

    // Row 1 is the one at the bottom wall: plan y from 1805 to 2005.
    assert_eq!((x, y), (5.0, -2005.0));
    assert_eq!(result.floors[0].mirror, Mirror { x: false, y: true });
}

#[test]
fn every_start_corner_gives_the_same_amount_of_panels_for_a_symmetric_pattern() {
    let counts: Vec<usize> = [
        StartCorner::TopLeft,
        StartCorner::TopRight,
        StartCorner::BottomLeft,
        StartCorner::BottomRight,
    ]
    .map(|corner| estimate_from(corner, 0.0).panels)
    .to_vec();

    // The pattern shifts every second row, and there are 10 rows, so mirroring top
    // to bottom keeps the same rows shifted: all four counts agree.
    assert!(
        counts.windows(2).all(|pair| pair[0] == pair[1]),
        "{counts:?}"
    );
}

#[test]
fn the_corner_means_the_same_place_on_the_plan_when_the_rows_run_vertically() {
    // With rows turned by 90°, "top left" still means the top left of the plan:
    // rows run down from there, and later rows stack towards the right.
    let mirror = StartCorner::TopLeft.mirror(90.0);
    assert_eq!(mirror, Mirror { x: false, y: true });

    // The top right corner starts at the top, and rows stack towards the left.
    assert_eq!(
        StartCorner::TopRight.mirror(90.0),
        Mirror { x: false, y: false }
    );
    assert_eq!(
        StartCorner::BottomLeft.mirror(90.0),
        Mirror { x: true, y: true }
    );
}

#[test]
fn the_start_corner_is_part_of_the_pattern_that_another_floor_can_continue() {
    let a = PatternSpec::default();
    let b = PatternSpec {
        start_corner: StartCorner::BottomRight,
        ..PatternSpec::default()
    };

    assert_ne!(a, b);
}
