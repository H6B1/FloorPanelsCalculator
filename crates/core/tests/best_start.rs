//! Choosing a start position and listing the cuts.
//!
//! A 3500 x 2000 mm room with 1000 x 200 mm panels in straight rows without stagger.
//! The floor is 3490 mm long inside the 5 mm gaps, so from the left wall each row has
//! 3 whole panels and a piece of 490 mm: 4 panels per row, 40 in all.

use floor_core::{
    Floor, OffsetMode, PatternSpec, Plan, Point, Product, Settings, StartCorner, best_start,
    estimate,
};

fn plan() -> Plan {
    let mut plan = Plan::default();
    plan.create_outline(
        [(0.0, 0.0), (3500.0, 0.0), (3500.0, 2000.0), (0.0, 2000.0)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let mut floor = Floor::new("Floor");
    floor.product = Product {
        length_mm: 1000.0,
        width_mm: 200.0,
        panels_per_pack: 8,
        price: None,
    };
    floor.pattern = PatternSpec {
        kind: floor_core::PatternKind::Straight,
        row_offsets_mm: vec![0.0],
        offset_mode: OffsetMode::FromFirstRow,
        row_direction_deg: 0.0,
        start_corner: StartCorner::TopLeft,
    };
    plan.add_floor(floor).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    plan
}

#[test]
fn the_search_never_finds_more_panels_than_the_current_start() {
    let best = best_start(&plan(), &Settings::default(), 0).unwrap();
    assert!(best.fewest.panels <= best.current.panels);
    assert_eq!(best.current.panels, 40);
}

#[test]
fn a_shift_that_removes_a_short_piece_is_recommended() {
    // Whatever start is chosen, the recommended one has no piece that is too short
    // or too narrow, and is never better than the fewest panels found.
    let best = best_start(&plan(), &Settings::default(), 0).unwrap();
    let recommended = best.recommended.expect("some start has no short pieces");
    assert_eq!(recommended.warnings, 0);
    assert!(recommended.panels >= best.fewest.panels);
}

#[test]
fn a_floor_that_continues_another_has_no_start_of_its_own() {
    let mut plan = plan();
    let mut second = plan.floors()[0].clone();
    second.name = String::from("Second");
    second.alignment = floor_core::Alignment::Continue(0);
    plan.add_floor(second).unwrap();
    assert_eq!(best_start(&plan, &Settings::default(), 1), None);
}

#[test]
fn the_cut_list_groups_pieces_by_size() {
    let result = estimate(&plan(), &Settings::default()).unwrap();
    let list = result.cut_list();
    // The last panel of each of the 10 rows is cut to 490 mm.
    let total: usize = list.iter().map(|i| i.count).sum();
    assert_eq!(total, result.cut_panels);
    assert!(list.iter().any(|i| i.length_mm == 490.0 && i.count >= 8));
}

#[test]
fn every_cut_group_says_which_panels_its_pieces_come_from() {
    let result = estimate(&plan(), &Settings::default()).unwrap();

    for group in result.cut_groups() {
        assert_eq!(group.panels.len(), group.item.count);
        for origin in &group.panels {
            let panel = &result.floors[origin.floor].layout.panels[origin.panel];
            assert!(panel.is_cut(), "{origin:?} is not a cut panel");
        }
    }
}

#[test]
fn without_existing_floors_every_panel_counts_as_new() {
    let result = estimate(&plan(), &Settings::default()).unwrap();
    let totals = result.use_totals();

    assert_eq!(totals.kept.panels + totals.reused.panels, 0);
    assert_eq!(totals.new.panels, result.panels);
    assert!((totals.new.area_m2 - result.floor_area_m2).abs() < 1e-6);
}
