//! From placed panels to packs.

use floor_core::{Floor, PanelSpec, Point, StraightPattern, Summary, SummaryError, lay_straight};

/// Calculates a floor with 1000 x 200 mm panels, 8 per pack, and a 5 mm gap.
fn summary(
    room_length: f64,
    room_width: f64,
    offsets: &[f64],
    spare: f64,
) -> Result<Summary, SummaryError> {
    let corners = [
        Point::new(0.0, 0.0),
        Point::new(room_length, 0.0),
        Point::new(room_length, room_width),
        Point::new(0.0, room_width),
    ];
    let floor = Floor::new(&corners, 5.0, 0.0).unwrap();
    let panel = PanelSpec::new(1000.0, 200.0, 8).unwrap();
    let pattern = StraightPattern::new(offsets.to_vec()).unwrap();
    let layout = lay_straight(&floor, &panel, &pattern, None).unwrap();
    let cut = layout.panels.iter().filter(|p| p.is_cut()).count();
    Summary::new(&panel, layout.panels.len(), cut, floor.area_mm2(), spare)
}

#[test]
fn panels_are_rounded_up_to_whole_packs() {
    let result = summary(4010.0, 2010.0, &[0.0], 0.0).unwrap();

    assert_eq!(result.panels, 40);
    assert_eq!(result.cut_panels, 0);
    assert_eq!(result.packs, 5); // 40 / 8 exactly
}

#[test]
fn spare_panels_are_added_before_rounding_to_packs() {
    let result = summary(4010.0, 2010.0, &[0.0], 5.0).unwrap();

    assert_eq!(result.spare_panels, 2); // 5 % of 40
    assert_eq!(result.packs, 6); // 42 panels need a sixth pack
}

#[test]
fn a_fraction_of_a_spare_panel_counts_as_a_whole_one() {
    let result = summary(4010.0, 2010.0, &[0.0, 500.0], 5.0).unwrap();

    assert_eq!(result.panels, 45);
    assert_eq!(result.spare_panels, 3); // 2.25 rounded up
}

#[test]
fn cut_panels_are_counted() {
    let result = summary(4010.0, 2010.0, &[0.0, 500.0], 0.0).unwrap();

    // Two end pieces in each of the 5 shifted rows.
    assert_eq!(result.cut_panels, 10);
}

#[test]
fn areas_compare_the_floor_with_what_is_bought() {
    let result = summary(4010.0, 2010.0, &[0.0], 0.0).unwrap();

    assert!((result.floor_area_m2 - 8.0).abs() < 1e-9); // 4 m x 2 m
    assert!((result.bought_area_m2 - 8.0).abs() < 1e-9); // 5 packs of 1.6 m²
}

#[test]
fn impossible_spare_percentages_are_rejected() {
    for spare in [-1.0, 101.0, f64::NAN] {
        assert_eq!(
            summary(4010.0, 2010.0, &[0.0], spare),
            Err(SummaryError::InvalidSparePercent)
        );
    }
}
