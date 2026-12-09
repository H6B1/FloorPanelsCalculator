//! Existing floors, broken panels and the result with and without reuse.
//!
//! Same plan as `floors.rs`: 6010 x 2010 mm with a 100 mm wall at x = 4010; the
//! left region (3950 x 2000 mm) is region 0, the right one (1940 x 2000) region 1.
//! Panels are 1000 x 200 mm, laid in straight rows of 10 rows.
//!
//! On the grid that starts at (5, 5) the left region has 4 panels per row (the
//! last one cut to 950 mm), 40 in all. The right region has 2 per row on the same
//! grid: a piece of 940 mm and a whole panel, 20 in all.

use floor_core::{
    Alignment, ExistingFloor, Floor, InnerWall, OffsetMode, PanelId, PanelUse, PatternSpec, Plan,
    Point, Product, Settings, StartCorner, estimate,
};

fn product() -> Product {
    Product {
        length_mm: 1000.0,
        width_mm: 200.0,
        panels_per_pack: 8,
        price: None,
    }
}

fn pattern() -> PatternSpec {
    PatternSpec {
        kind: floor_core::PatternKind::Straight,
        row_offsets_mm: vec![0.0],
        offset_mode: OffsetMode::FromFirstRow,
        row_direction_deg: 0.0,
        start_corner: StartCorner::TopLeft,
    }
}

fn existing(name: &str) -> ExistingFloor {
    let mut floor = ExistingFloor::new(name);
    floor.product = product();
    floor.pattern = pattern();
    floor
}

/// The left room is laid today. The planned floor covers both rooms and follows it.
fn merged() -> Plan {
    let mut plan = Plan::default();
    plan.create_outline(
        [(0.0, 0.0), (6010.0, 0.0), (6010.0, 2010.0), (0.0, 2010.0)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec(),
    )
    .unwrap();
    plan.add_inner_wall(InnerWall {
        start: Point::new(4010.0, 0.0),
        end: Point::new(4010.0, 2010.0),
        thickness_mm: 100.0,
    })
    .unwrap();
    plan.add_existing(existing("Old left")).unwrap();
    plan.assign_existing_region(0, Some(0)).unwrap();

    let mut new = Floor::new("New");
    new.product = product();
    new.pattern = pattern();
    new.alignment = Alignment::Existing(0);
    plan.add_floor(new).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    plan.assign_region(1, Some(0)).unwrap();
    plan
}

#[test]
fn without_existing_floors_there_is_no_reuse_result() {
    let mut plan = merged();
    plan.remove_existing(0).unwrap();
    let result = estimate(&plan, &Settings::default()).unwrap();
    assert_eq!(result.reuse, None);
}

#[test]
fn panels_that_are_already_laid_stay() {
    let result = estimate(&merged(), &Settings::default()).unwrap();

    // Without reuse everything is bought.
    assert_eq!(result.panels, 60);
    // With reuse the 40 panels of the left room stay and 20 are new.
    let reuse = result.reuse.unwrap();
    assert_eq!((reuse.kept, reuse.reused, reuse.to_buy), (40, 0, 20));
    // 20 panels + 1 spare = 21, in packs of 8.
    assert_eq!(reuse.spare_panels, 1);
    assert_eq!(reuse.packs, 3);
}

#[test]
fn broken_panels_are_replaced_and_not_reused() {
    let mut plan = merged();
    let mut old = plan.existing()[0].clone();
    old.toggle_broken(PanelId {
        lattice_row: 0,
        column: 0,
    });
    old.toggle_broken(PanelId {
        lattice_row: 3,
        column: 1,
    });
    plan.set_existing(0, old).unwrap();

    let reuse = estimate(&plan, &Settings::default())
        .unwrap()
        .reuse
        .unwrap();
    assert_eq!((reuse.kept, reuse.reused, reuse.to_buy), (38, 0, 22));
}

#[test]
fn a_mark_is_removed_by_marking_again() {
    let mut plan = merged();
    let id = PanelId {
        lattice_row: 0,
        column: 0,
    };
    plan.toggle_broken(0, id).unwrap();
    plan.toggle_broken(0, id).unwrap();
    assert!(plan.existing()[0].broken.is_empty());
}

#[test]
fn the_panels_of_a_lifted_room_are_reused() {
    // The right room is laid today too, on its own grid from (4065, 5). Its 10 whole
    // panels are lifted and used for the whole panels the new floor needs there. Its
    // pieces of 940 mm have their lock on the wrong side, so the other 10 are bought.
    let mut plan = merged();
    plan.add_existing(existing("Old right")).unwrap();
    plan.assign_existing_region(1, Some(1)).unwrap();

    let reuse = estimate(&plan, &Settings::default())
        .unwrap()
        .reuse
        .unwrap();
    assert_eq!((reuse.kept, reuse.reused, reuse.to_buy), (40, 10, 10));
}

#[test]
fn every_planned_panel_is_told_where_it_comes_from() {
    let result = estimate(&merged(), &Settings::default()).unwrap();
    let uses = &result.floors[0].uses;
    assert_eq!(uses.len(), result.floors[0].layout.panels.len());
    assert_eq!(uses.iter().filter(|&&u| u == PanelUse::Kept).count(), 40);
    assert_eq!(uses.iter().filter(|&&u| u == PanelUse::Buy).count(), 20);
}

#[test]
fn a_floor_cannot_follow_a_missing_existing_floor() {
    let mut plan = merged();
    let mut floor = plan.floors()[0].clone();
    floor.alignment = Alignment::Existing(5);
    assert!(plan.set_floor(0, floor).is_err());
}

#[test]
fn removing_an_existing_floor_frees_the_floors_that_followed_it() {
    let mut plan = merged();
    plan.remove_existing(0).unwrap();
    assert_eq!(plan.floors()[0].alignment, Alignment::Own);
}

#[test]
fn the_use_totals_split_panels_and_area_into_stay_reused_and_new() {
    let result = estimate(&merged(), &Settings::default()).unwrap();
    let reuse = result.reuse.clone().unwrap();
    let totals = result.use_totals();

    assert_eq!(totals.kept.panels, reuse.kept);
    assert_eq!(totals.reused.panels, reuse.reused);
    assert_eq!(totals.new.panels, reuse.to_buy);
    // Together they cover the whole floor.
    let area = totals.kept.area_m2 + totals.reused.area_m2 + totals.new.area_m2;
    assert!((area - result.floor_area_m2).abs() < 1e-6, "{area}");
    assert!(totals.kept.area_m2 > 0.0);
}

#[test]
fn panels_that_stay_in_place_are_not_in_the_cut_list() {
    use floor_core::PanelUse;
    let result = estimate(&merged(), &Settings::default()).unwrap();

    for group in result.cut_groups() {
        for origin in &group.panels {
            let used = result.floors[origin.floor].uses[origin.panel];
            assert_ne!(used, PanelUse::Kept, "{origin:?} stays, so nothing is cut");
        }
    }
}
