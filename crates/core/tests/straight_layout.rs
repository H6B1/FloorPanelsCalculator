//! Laying panels in rows. The sizes are chosen so that results can be checked
//! by hand.
//!
//! Most tests use a room of 4010 x 2010 mm with a 5 mm wall gap, which leaves a
//! floor of exactly 4000 x 2000 mm, and panels of 1000 x 200 mm.

use floor_core::{
    Layout, LayoutError, PanelSpec, PatternError, Room, RoomError, StraightPattern, Warning,
    lay_straight,
};

fn panel() -> PanelSpec {
    PanelSpec::new(1000.0, 200.0, 8).unwrap()
}

fn lay(room_length: f64, room_width: f64, offsets: &[f64]) -> Layout {
    let room = Room::new(room_length, room_width, 5.0).unwrap();
    let pattern = StraightPattern::new(offsets.to_vec()).unwrap();
    lay_straight(&room, &panel(), &pattern).unwrap()
}

/// Lengths of the pieces in one row, from left to right.
fn piece_lengths(layout: &Layout, row: usize) -> Vec<f64> {
    layout
        .panels
        .iter()
        .filter(|placed| placed.row == row)
        .map(|placed| placed.piece.length)
        .collect()
}

#[test]
fn a_floor_that_fits_exactly_needs_no_cuts() {
    let layout = lay(4010.0, 2010.0, &[0.0]);

    // 10 rows of 4 panels.
    assert_eq!(layout.rows, 10);
    assert_eq!(layout.panels.len(), 40);
    assert!(layout.panels.iter().all(|p| p.piece == p.panel));
}

#[test]
fn the_first_panel_starts_after_the_wall_gap() {
    let layout = lay(4010.0, 2010.0, &[0.0]);

    assert_eq!(layout.panels[0].piece.x, 5.0);
    assert_eq!(layout.panels[0].piece.y, 5.0);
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
    let first = layout.panels[0];

    assert_eq!(first.panel.length, 1000.0);
    assert_eq!(first.panel.x, -495.0); // sticks out past the wall
    assert_eq!(first.piece.length, 500.0);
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
    assert_eq!(layout.panels.last().unwrap().piece.width, 100.0);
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
    let room = Room::new(1e9, 1e9, 5.0).unwrap();
    let pattern = StraightPattern::new(vec![0.0]).unwrap();

    assert_eq!(
        lay_straight(&room, &panel(), &pattern),
        Err(LayoutError::TooManyPanels)
    );
}

#[test]
fn impossible_rooms_and_patterns_are_rejected() {
    assert_eq!(Room::new(0.0, 2000.0, 5.0), Err(RoomError::InvalidSize));
    assert_eq!(
        Room::new(4000.0, 2000.0, -1.0),
        Err(RoomError::InvalidWallGap)
    );
    assert_eq!(
        Room::new(10.0, 2000.0, 5.0),
        Err(RoomError::NoSpaceForPanels)
    );
    assert_eq!(StraightPattern::new(vec![]), Err(PatternError::NoRows));
    assert_eq!(
        StraightPattern::new(vec![f64::NAN]),
        Err(PatternError::InvalidOffset)
    );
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
