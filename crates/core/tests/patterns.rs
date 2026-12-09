//! Herringbone, chevron and custom patterns, as examples.
//!
//! The room is a plain rectangle and there is no wall gap, so a pattern that
//! tiles exactly has pieces that add up to exactly the area of the room.

use floor_core::{
    CustomPattern, EstimateError, Floor, PatternKind, Plan, Point, Product, Settings, UnitPanel,
    estimate,
};

fn room(width: f64, height: f64, product: (f64, f64), kind: PatternKind) -> Plan {
    let mut plan = Plan::default();
    plan.create_outline(
        [(0.0, 0.0), (width, 0.0), (width, height), (0.0, height)]
            .map(|(x, y)| Point::new(x, y))
            .to_vec(),
    )
    .unwrap();
    let mut floor = Floor::new("Floor");
    floor.product = Product {
        length_mm: product.0,
        width_mm: product.1,
        panels_per_pack: 10,
        price: None,
    };
    floor.pattern.kind = kind;
    plan.add_floor(floor).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    plan
}

fn no_gap() -> Settings {
    Settings {
        wall_gap_mm: 0.0,
        ..Settings::default()
    }
}

/// Area of all pieces on the floor, in square millimetres.
fn covered(plan: &Plan) -> f64 {
    let result = estimate(plan, &no_gap()).unwrap();
    result.floors[0]
        .layout
        .panels
        .iter()
        .flat_map(|p| &p.pieces)
        .map(|piece| piece.area_mm2)
        .sum()
}

#[test]
fn herringbone_covers_the_room_without_gaps() {
    // 600 x 120 mm panels: the length is 5 times the width.
    let plan = room(6000.0, 4000.0, (600.0, 120.0), PatternKind::Herringbone);
    assert!((covered(&plan) - 24_000_000.0).abs() < 1.0);

    let panels = estimate(&plan, &no_gap()).unwrap().panels;
    // 24 m² / 0.072 m² = 333.3 panels, plus the ones cut at the walls.
    assert!((334..450).contains(&panels), "{panels}");
}

#[test]
fn chevron_covers_the_room_without_gaps() {
    let plan = room(
        6000.0,
        4000.0,
        (600.0, 120.0),
        PatternKind::Chevron { angle_deg: 45.0 },
    );
    // Slanted corners are rounded to a thousandth of a millimetre, which adds up to a
    // few tens of square millimetres over 24 m².
    assert!((covered(&plan) - 24_000_000.0).abs() < 100.0);
}

#[test]
fn herringbone_turned_by_a_row_direction_still_covers_the_room() {
    let mut plan = room(6000.0, 4000.0, (600.0, 120.0), PatternKind::Herringbone);
    let mut floor = plan.floors()[0].clone();
    floor.pattern.row_direction_deg = 45.0;
    plan.set_floor(0, floor).unwrap();
    assert!((covered(&plan) - 24_000_000.0).abs() < 1.0);
}

#[test]
fn a_custom_pattern_of_two_shifted_rows_gives_the_known_count() {
    // Two panels per unit: one at the origin, one half a panel further in the
    // next row. 4000 x 2000 mm with 1000 x 200 mm panels: 10 rows, 5 of 4 panels
    // and 5 of 5 (shifted rows have a cut piece at both ends).
    let custom = CustomPattern {
        panels: vec![
            UnitPanel {
                x: 0.0,
                y: 0.0,
                rotated: false,
            },
            UnitPanel {
                x: 500.0,
                y: 200.0,
                rotated: false,
            },
        ],
        repeat_x: Point::new(1000.0, 0.0),
        repeat_y: Point::new(0.0, 400.0),
    };
    let plan = room(4000.0, 2000.0, (1000.0, 200.0), PatternKind::Custom(custom));
    let result = estimate(&plan, &no_gap()).unwrap();
    assert_eq!(result.panels, 45);
    assert!((covered(&plan) - 8_000_000.0).abs() < 1.0);
}

#[test]
fn herringbone_with_other_proportions_leaves_a_note() {
    let plan = room(3000.0, 2000.0, (1285.0, 192.0), PatternKind::Herringbone);
    let result = estimate(&plan, &Settings::default()).unwrap();
    assert!(result.notes.iter().any(|n| n.contains("herringbone")));
}

#[test]
fn herringbone_needs_panels_longer_than_wide() {
    let plan = room(3000.0, 2000.0, (200.0, 200.0), PatternKind::Herringbone);
    assert!(matches!(
        estimate(&plan, &Settings::default()),
        Err(EstimateError::Floor { .. })
    ));
}

#[test]
fn repeat_vectors_must_not_point_the_same_way() {
    let custom = CustomPattern {
        panels: vec![UnitPanel {
            x: 0.0,
            y: 0.0,
            rotated: false,
        }],
        repeat_x: Point::new(1000.0, 0.0),
        repeat_y: Point::new(2000.0, 0.0),
    };
    let plan = room(3000.0, 2000.0, (1000.0, 200.0), PatternKind::Custom(custom));
    assert!(estimate(&plan, &Settings::default()).is_err());
}

#[test]
fn other_patterns_are_counted_without_reuse_and_without_warnings() {
    let plan = room(
        3000.0,
        2000.0,
        (600.0, 120.0),
        PatternKind::Chevron { angle_deg: 45.0 },
    );
    let result = estimate(&plan, &Settings::default()).unwrap();
    assert!(!result.floors[0].straight);
    assert!(result.floors[0].warnings.is_empty());
    assert_eq!(result.reuse, None);
}

#[test]
fn the_pattern_kind_is_saved_in_the_project_file() {
    let plan = room(
        3000.0,
        2000.0,
        (600.0, 120.0),
        PatternKind::Chevron { angle_deg: 30.0 },
    );
    let project = floor_core::Project {
        plan,
        settings: Settings::default(),
        background: None,
    };
    let loaded = floor_core::Project::from_json(&project.to_json()).unwrap();
    assert_eq!(
        loaded.plan.floors()[0].pattern.kind,
        PatternKind::Chevron { angle_deg: 30.0 }
    );
}
