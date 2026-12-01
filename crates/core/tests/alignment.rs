//! Rooms that are kept, laid again or new, and patterns that continue from room
//! to room.
//!
//! Panels are 1000 x 200 mm. Room A is 4010 x 2010 mm, which leaves a floor of
//! 4000 x 2000 mm starting at (5, 5). Room B is 1010 x 610 mm, placed to the right
//! of it at (5000, 100), so its floor of 1000 x 600 mm starts at (5005, 105).

use floor_core::{
    EstimateError, Floor, OffsetMode, PanelSpec, Plan, PlanError, PlanRoom, Point, RoomStatus,
    Settings, StraightPattern, estimate, lay_straight,
};

fn room(name: &str, x: f64, y: f64, length: f64, width: f64) -> PlanRoom {
    let corners = [(0.0, 0.0), (length, 0.0), (length, width), (0.0, width)]
        .map(|(dx, dy)| Point::new(x + dx, y + dy))
        .to_vec();
    PlanRoom::new(name, corners).unwrap()
}

fn settings(offsets: &[f64]) -> Settings {
    Settings {
        panel_length_mm: 1000.0,
        panel_width_mm: 200.0,
        panels_per_pack: 8,
        row_offsets_mm: offsets.to_vec(),
        offset_mode: OffsetMode::FromFirstRow,
        spare_percent: 0.0,
        ..Settings::default()
    }
}

/// Room A (index 0) and room B (index 1).
fn two_rooms() -> Plan {
    let mut plan = Plan::default();
    plan.add_room(room("A", 0.0, 0.0, 4010.0, 2010.0));
    plan.add_room(room("B", 5000.0, 100.0, 1010.0, 610.0));
    plan
}

#[test]
fn rooms_start_in_their_own_corner_by_default() {
    let result = estimate(&two_rooms(), &settings(&[0.0])).unwrap();

    // A: 40 panels. B: its floor is exactly 3 rows high, so 3 panels, none cut.
    assert_eq!(result.summary.panels, 43);
    assert_eq!(result.summary.cut_panels, 0);
}

#[test]
fn a_room_can_continue_the_rows_of_a_kept_room() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    plan.set_reference_room(Some(0)).unwrap();

    let result = estimate(&plan, &settings(&[0.0])).unwrap();

    // Rows of A start at y = 5 and are 200 mm wide. B's floor, from 105 to 705,
    // is crossed by 4 of them. The first and the last are cut to 100 mm.
    assert_eq!(result.summary.panels, 4);
    assert_eq!(result.summary.cut_panels, 2);
    // A is kept: it shows its panels but is not counted.
    assert_eq!(result.rooms[0].target, None);
    assert_eq!(result.rooms[0].existing.as_ref().unwrap().panels.len(), 40);
}

#[test]
fn the_joints_continue_through_the_rooms() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    plan.set_reference_room(Some(0)).unwrap();
    // Row 2 is shifted by 300 mm in the kept room, so it must be in B as well.
    let result = estimate(&plan, &settings(&[0.0, 300.0])).unwrap();

    let layout = result.rooms[1].target.as_ref().unwrap();
    let joints_of_row = |lattice_row: i64| -> Vec<f64> {
        layout
            .panels
            .iter()
            .filter(|p| p.lattice_row == lattice_row)
            .map(|p| p.panel.x)
            .collect()
    };
    // The grid starts at x = 5 in A. Odd rows have joints 300 mm further on. B's
    // floor spans 5005 to 6005, so the panel at 6305 does not reach it.
    assert_eq!(joints_of_row(0), [5005.0]);
    assert_eq!(joints_of_row(1), [4305.0, 5305.0]);
}

#[test]
fn the_measured_shift_of_the_existing_pattern_moves_the_grid() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    plan.set_reference_room(Some(0)).unwrap();
    // The real floor of A is 50 mm lower than a pattern that starts at the wall.
    plan.set_existing_shift(0, Point::new(0.0, 50.0)).unwrap();

    let result = estimate(&plan, &settings(&[0.0])).unwrap();

    // Rows now start at y = 55, 255, ..., so B's floor (105 to 705) has 4 rows
    // again, but the first is cut to 150 mm and the last to 50 mm.
    let layout = result.rooms[1].target.as_ref().unwrap();
    let heights: Vec<f64> = layout
        .panels
        .iter()
        .map(|p| p.pieces[0].bounds.width)
        .collect();
    assert_eq!(heights, [150.0, 200.0, 200.0, 50.0]);
}

#[test]
fn the_grid_continues_above_the_first_row_of_a_room() {
    let floor = Floor::new(
        &[
            Point::new(0.0, 0.0),
            Point::new(1000.0, 0.0),
            Point::new(1000.0, 600.0),
            Point::new(0.0, 600.0),
        ],
        0.0,
        0.0,
    )
    .unwrap();
    let pattern = StraightPattern::new(vec![0.0, 300.0, 600.0]).unwrap();
    let panel = PanelSpec::new(1000.0, 200.0, 8).unwrap();

    // A grid that began 400 mm higher: the room's first row is grid row 2.
    let layout = lay_straight(&floor, &panel, &pattern, Some(Point::new(0.0, -400.0))).unwrap();

    assert_eq!(layout.panels[0].row, 0);
    assert_eq!(layout.panels[0].lattice_row, 2);
    // Row 2 of the list is shifted by 600 mm, so its first piece is 600 mm long.
    assert_eq!(layout.panels[0].pieces[0].bounds.length, 600.0);
}

#[test]
fn only_new_and_laid_again_rooms_are_counted() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Relay).unwrap();
    let counted = estimate(&plan, &settings(&[0.0])).unwrap().summary.panels;

    plan.set_room_status(0, RoomStatus::Ignore).unwrap();
    let without_a = estimate(&plan, &settings(&[0.0])).unwrap().summary.panels;

    assert_eq!((counted, without_a), (43, 3));
}

#[test]
fn a_laid_again_room_knows_its_existing_panels() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Relay).unwrap();

    let result = estimate(&plan, &settings(&[0.0])).unwrap();

    assert!(result.rooms[0].target.is_some());
    assert!(result.rooms[0].existing.is_some());
    assert!(result.rooms[1].existing.is_none());
}

#[test]
fn nothing_is_calculated_when_every_room_is_kept_or_ignored() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    plan.set_room_status(1, RoomStatus::Ignore).unwrap();

    assert_eq!(
        estimate(&plan, &settings(&[0.0])),
        Err(EstimateError::NothingToLay)
    );
}

#[test]
fn only_a_kept_room_can_be_the_reference() {
    let mut plan = two_rooms();

    assert_eq!(
        plan.set_reference_room(Some(0)),
        Err(PlanError::ReferenceNotKept)
    );
    assert_eq!(plan.set_reference_room(Some(9)), Err(PlanError::NotFound));

    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    assert_eq!(plan.set_reference_room(Some(0)), Ok(()));
}

#[test]
fn the_reference_is_dropped_when_its_room_changes_or_goes() {
    let mut plan = two_rooms();
    plan.set_room_status(0, RoomStatus::Keep).unwrap();
    plan.set_reference_room(Some(0)).unwrap();
    plan.set_room_status(0, RoomStatus::New).unwrap();
    assert_eq!(plan.reference_room(), None);

    // Removing a room before the reference renumbers it.
    plan.add_room(room("C", 0.0, 5000.0, 1000.0, 1000.0));
    plan.set_room_status(2, RoomStatus::Keep).unwrap();
    plan.set_reference_room(Some(2)).unwrap();
    plan.remove_room(0).unwrap();
    assert_eq!(plan.reference_room(), Some(1));

    plan.remove_room(1).unwrap();
    assert_eq!(plan.reference_room(), None);
}
