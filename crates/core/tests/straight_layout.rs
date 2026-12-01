//! Laying panels in rows. The sizes are chosen so that results can be checked
//! by hand.
//!
//! Most tests use a room of 4010 x 2010 mm with a 5 mm wall gap, which leaves a
//! floor of exactly 4000 x 2000 mm, and panels of 1000 x 200 mm.

use floor_core::{
    Floor, FloorError, Layout, LayoutError, PanelSpec, PatternError, Point, StraightPattern,
    Warning, lay_straight,
};

fn panel() -> PanelSpec {
    PanelSpec::new(1000.0, 200.0, 8).unwrap()
}

fn points(list: &[(f64, f64)]) -> Vec<Point> {
    list.iter().map(|&(x, y)| Point::new(x, y)).collect()
}

fn rectangle(length: f64, width: f64) -> Vec<Point> {
    points(&[(0.0, 0.0), (length, 0.0), (length, width), (0.0, width)])
}

fn lay_room(corners: &[Point], direction: f64, offsets: &[f64]) -> Layout {
    let floor = Floor::new(corners, 5.0, direction).unwrap();
    let pattern = StraightPattern::new(offsets.to_vec()).unwrap();
    lay_straight(&floor, &panel(), &pattern, None).unwrap()
}

fn lay(room_length: f64, room_width: f64, offsets: &[f64]) -> Layout {
    lay_room(&rectangle(room_length, room_width), 0.0, offsets)
}

/// Lengths of the pieces in one row, from left to right.
fn piece_lengths(layout: &Layout, row: usize) -> Vec<f64> {
    layout
        .panels
        .iter()
        .filter(|placed| placed.row == row)
        .flat_map(|placed| placed.pieces.iter().map(|piece| piece.bounds.length))
        .collect()
}

#[test]
fn a_floor_that_fits_exactly_needs_no_cuts() {
    let layout = lay(4010.0, 2010.0, &[0.0]);

    // 10 rows of 4 panels.
    assert_eq!(layout.rows, 10);
    assert_eq!(layout.panels.len(), 40);
    assert!(layout.panels.iter().all(|p| !p.is_cut()));
}

#[test]
fn the_first_panel_starts_after_the_wall_gap() {
    let layout = lay(4010.0, 2010.0, &[0.0]);

    assert_eq!(layout.panels[0].pieces[0].bounds.x, 5.0);
    assert_eq!(layout.panels[0].pieces[0].bounds.y, 5.0);
}

#[test]
fn a_shifted_row_is_cut_at_both_ends() {
    let layout = lay(4010.0, 2010.0, &[0.0, 500.0]);

    assert_eq!(piece_lengths(&layout, 0), [1000.0; 4]);
    assert_eq!(
        piece_lengths(&layout, 1),
        [500.0, 1000.0, 1000.0, 1000.0, 500.0]
    );
    // 5 rows of 4 panels and 5 rows of 5. Offcuts are not reused yet.
    assert_eq!(layout.panels.len(), 45);
}

#[test]
fn a_cut_panel_keeps_its_full_size_so_the_offcut_can_be_shown() {
    let layout = lay(4010.0, 2010.0, &[500.0]);
    let first = &layout.panels[0];

    assert_eq!(first.panel.length, 1000.0);
    assert_eq!(first.panel.x, -495.0); // sticks out past the wall
    assert_eq!(first.pieces[0].bounds.length, 500.0);
    assert!(first.is_cut());
}

#[test]
fn three_row_pattern_repeats_from_the_fourth_row() {
    // The existing floor from the specification: 0, 34.5 cm, then 31 cm more.
    let layout = lay(4010.0, 2010.0, &[0.0, 345.0, 655.0]);

    assert_eq!(piece_lengths(&layout, 0)[0], 1000.0);
    assert_eq!(piece_lengths(&layout, 1)[0], 345.0);
    assert_eq!(piece_lengths(&layout, 2)[0], 655.0);
    assert_eq!(piece_lengths(&layout, 3), piece_lengths(&layout, 0));
}

#[test]
fn offsets_longer_than_a_panel_or_negative_wrap_around() {
    let expected = lay(4010.0, 2010.0, &[300.0]);

    assert_eq!(lay(4010.0, 2010.0, &[1300.0]), expected);
    assert_eq!(lay(4010.0, 2010.0, &[-700.0]), expected);
}

#[test]
fn every_row_is_filled_from_wall_to_wall() {
    let layout = lay(4321.0, 2345.0, &[0.0, 345.0, 655.0]);

    for row in 0..layout.rows {
        let total: f64 = piece_lengths(&layout, row).iter().sum();
        assert!((total - 4311.0).abs() < 1e-6, "row {row} is {total} mm");
    }
}

#[test]
fn the_last_row_is_narrowed_to_fit() {
    let layout = lay(4010.0, 2110.0, &[0.0]);

    assert_eq!(layout.rows, 11);
    let last = layout.panels.last().unwrap();
    assert_eq!(last.pieces[0].bounds.width, 100.0);
}

#[test]
fn short_end_pieces_are_reported() {
    // Floor 4100 mm long: each row ends with a 100 mm piece.
    let layout = lay(4110.0, 410.0, &[0.0]);

    assert_eq!(
        layout.warnings(300.0, 50.0),
        [
            Warning::ShortPiece {
                row: 0,
                length_mm: 100.0
            },
            Warning::ShortPiece {
                row: 1,
                length_mm: 100.0
            },
        ]
    );
}

#[test]
fn a_narrow_row_is_reported_once() {
    // Floor 430 mm wide: two full rows and one of 30 mm.
    let layout = lay(4010.0, 440.0, &[0.0]);

    assert_eq!(
        layout.warnings(300.0, 50.0),
        [Warning::NarrowRow {
            row: 2,
            width_mm: 30.0
        }]
    );
}

#[test]
fn absurdly_large_layouts_are_refused() {
    let floor = Floor::new(&rectangle(1e9, 1e9), 5.0, 0.0).unwrap();
    let pattern = StraightPattern::new(vec![0.0]).unwrap();

    assert_eq!(
        lay_straight(&floor, &panel(), &pattern, None),
        Err(LayoutError::TooManyPanels)
    );
}

#[test]
fn impossible_floors_and_patterns_are_rejected() {
    let room = rectangle(4000.0, 2000.0);

    assert_eq!(
        Floor::new(&room, -1.0, 0.0),
        Err(FloorError::InvalidWallGap)
    );
    assert_eq!(
        Floor::new(&room, 5.0, f64::NAN),
        Err(FloorError::InvalidDirection)
    );
    assert_eq!(
        Floor::new(&rectangle(10.0, 2000.0), 5.0, 0.0),
        Err(FloorError::NoSpaceForPanels)
    );
    assert_eq!(StraightPattern::new(vec![]), Err(PatternError::NoRows));
    assert_eq!(
        StraightPattern::new(vec![f64::NAN]),
        Err(PatternError::InvalidOffset)
    );
}

/// Floor of 4000 x 3000 mm with a 2000 x 1000 mm notch at the bottom right.
fn l_shape() -> Vec<Point> {
    points(&[
        (0.0, 0.0),
        (4010.0, 0.0),
        (4010.0, 2010.0),
        (2010.0, 2010.0),
        (2010.0, 3010.0),
        (0.0, 3010.0),
    ])
}

#[test]
fn the_wall_gap_follows_every_wall_of_an_irregular_room() {
    let floor = Floor::new(&l_shape(), 5.0, 0.0).unwrap();

    // 4000 x 3000 minus the 2000 x 1000 notch.
    assert!((floor.area_mm2() - 10_000_000.0).abs() < 1.0);
}

#[test]
fn rows_follow_the_shape_of_the_room() {
    let layout = lay_room(&l_shape(), 0.0, &[0.0]);

    // 10 long rows of 4 panels, then 5 short rows of 2.
    assert_eq!(layout.panels.len(), 50);
    assert_eq!(piece_lengths(&layout, 14), [1000.0; 2]);
}

#[test]
fn rows_can_run_from_top_to_bottom() {
    let layout = lay_room(&rectangle(4010.0, 2010.0), 90.0, &[0.0]);

    // Now 20 rows of 2000 mm each.
    assert_eq!(layout.rows, 20);
    assert_eq!(layout.panels.len(), 40);
    assert!(layout.panels.iter().all(|p| !p.is_cut()));
}

#[test]
fn a_slanted_wall_cuts_panels_at_an_angle() {
    // A right triangle: the floor gets narrower towards the bottom.
    let corners = points(&[(0.0, 0.0), (2000.0, 0.0), (0.0, 1000.0)]);
    let layout = lay_room(&corners, 0.0, &[0.0]);

    let used: f64 = layout
        .panels
        .iter()
        .flat_map(|p| &p.pieces)
        .map(|piece| piece.area_mm2)
        .sum();
    let floor = Floor::new(&corners, 5.0, 0.0).unwrap();
    // The pieces cover the floor exactly, with no gaps or overlaps.
    assert!((used - floor.area_mm2()).abs() < 5.0);
    assert!(layout.panels.iter().any(|p| p.is_cut()));
}

#[test]
fn a_panel_across_a_notch_has_two_pieces_but_is_one_panel() {
    // A U-shaped room: the notch comes down from the top, 200 mm wide.
    let corners = points(&[
        (0.0, 0.0),
        (400.0, 0.0),
        (400.0, 500.0),
        (600.0, 500.0),
        (600.0, 0.0),
        (1000.0, 0.0),
        (1000.0, 1000.0),
        (0.0, 1000.0),
    ]);
    let layout = lay_room(&corners, 0.0, &[0.0]);

    let first = &layout.panels[0];
    assert_eq!(first.pieces.len(), 2);
    assert_eq!(layout.panels.iter().filter(|p| p.row == 0).count(), 1);
}

#[test]
fn offsets_can_be_given_from_the_previous_row() {
    let from_steps = StraightPattern::from_steps(&[0.0, 345.0, 310.0]).unwrap();

    assert_eq!(from_steps.positions_mm(), [0.0, 345.0, 655.0]);
    assert_eq!(
        from_steps,
        StraightPattern::new(vec![0.0, 345.0, 655.0]).unwrap()
    );
    // The fourth row starts the list again; the steps do not keep adding up.
    assert_eq!(from_steps.offset_for_row(3), 0.0);
}

#[test]
fn empty_steps_are_rejected() {
    assert_eq!(StraightPattern::from_steps(&[]), Err(PatternError::NoRows));
}
