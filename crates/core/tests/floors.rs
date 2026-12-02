//! Floors as objects: which regions they cover, how patterns continue between
//! them, and what happens under doors.
//!
//! The plan is 6010 x 2010 mm with a 100 mm wall at x = 4010. Its left region
//! has a floor of 3950 x 2000 mm and its right region 1940 x 2000 mm. Panels are
//! 1000 x 200 mm.

use floor_core::{
    Alignment, Estimate, EstimateError, Floor, InnerWall, Opening, OpeningKind, PatternSpec, Plan,
    PlanError, Point, Product, Settings, WallRef, estimate,
};

fn plan() -> Plan {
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
    plan
}

fn floor(name: &str) -> Floor {
    let mut floor = Floor::new(name);
    floor.product = Product {
        length_mm: 1000.0,
        width_mm: 200.0,
        panels_per_pack: 8,
        price: None,
    };
    floor.pattern = PatternSpec {
        kind: floor_core::PatternKind::Straight,
        row_offsets_mm: vec![0.0],
        offset_mode: floor_core::OffsetMode::FromFirstRow,
        row_direction_deg: 0.0,
        start_corner: floor_core::StartCorner::TopLeft,
    };
    floor
}

/// The same floor with every second row shifted by 300 mm.
fn staggered(mut floor: Floor) -> Floor {
    floor.pattern.row_offsets_mm = vec![0.0, 300.0];
    floor
}

/// The regions are numbered left (0) and right (1).
fn with_floors() -> Plan {
    let mut plan = plan();
    plan.add_floor(floor("Left")).unwrap();
    plan.add_floor(floor("Right")).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    plan.assign_region(1, Some(1)).unwrap();
    plan
}

fn door(floor_side_a: bool, floor_side_b: bool) -> Opening {
    Opening {
        kind: OpeningKind::Door,
        host: WallRef::Inner(0),
        offset_mm: 500.0,
        width_mm: 1000.0,
        flip_hinge: false,
        opens_out: false,
        double: false,
        floor_side_a,
        floor_side_b,
    }
}

/// The calculation without spare panels, so that counts are easy to follow.
fn run(plan: &Plan) -> Estimate {
    let settings = Settings {
        spare_percent: 0.0,
        ..Settings::default()
    };
    estimate(plan, &settings).unwrap()
}

/// X positions of the panels of one grid row of a floor.
fn xs(estimate: &Estimate, floor: usize, lattice_row: i64) -> Vec<f64> {
    estimate.floors[floor]
        .layout
        .panels
        .iter()
        .filter(|p| p.lattice_row == lattice_row)
        .map(|p| p.panel.x)
        .collect()
}

// ----- regions and floors -----

#[test]
fn a_region_belongs_to_one_floor_at_a_time() {
    let mut plan = with_floors();

    plan.assign_region(1, Some(0)).unwrap();

    assert_eq!(plan.floors()[0].regions.len(), 2);
    assert!(plan.floors()[1].regions.is_empty());
}

#[test]
fn a_region_can_be_left_without_a_floor() {
    let mut plan = with_floors();

    plan.assign_region(1, None).unwrap();

    assert!(plan.floors()[1].regions.is_empty());
    let result = run(&plan);
    assert!(
        result
            .notes
            .contains(&String::from("Region 2 has no floor."))
    );
    assert!(
        result
            .notes
            .contains(&String::from("Right covers no region."))
    );
}

#[test]
fn unknown_regions_and_floors_are_refused() {
    let mut plan = with_floors();

    assert_eq!(plan.assign_region(9, Some(0)), Err(PlanError::NotFound));
    assert_eq!(plan.assign_region(0, Some(9)), Err(PlanError::NotFound));
    assert_eq!(plan.remove_floor(9), Err(PlanError::NotFound));
}

#[test]
fn removing_a_floor_renumbers_who_continues_whom() {
    let mut plan = with_floors();
    plan.add_floor(floor("Third")).unwrap();
    let mut third = plan.floors()[2].clone();
    third.alignment = Alignment::Continue(1);
    plan.set_floor(2, third).unwrap();

    plan.remove_floor(0).unwrap();

    // "Right" was floor 1 and is now floor 0; "Third" continues it.
    assert_eq!(plan.floors()[1].alignment, Alignment::Continue(0));

    plan.remove_floor(0).unwrap();
    assert_eq!(plan.floors()[0].alignment, Alignment::Own);
}

#[test]
fn a_floor_cannot_continue_itself_or_form_a_loop() {
    let mut plan = with_floors();
    let mut first = plan.floors()[0].clone();
    let mut second = plan.floors()[1].clone();

    first.alignment = Alignment::Continue(0);
    assert_eq!(
        plan.set_floor(0, first.clone()),
        Err(PlanError::BadAlignment)
    );

    first.alignment = Alignment::Continue(1);
    plan.set_floor(0, first).unwrap();
    second.alignment = Alignment::Continue(0);
    assert_eq!(plan.set_floor(1, second), Err(PlanError::BadAlignment));

    let mut nowhere = plan.floors()[1].clone();
    nowhere.alignment = Alignment::Continue(7);
    assert_eq!(plan.set_floor(1, nowhere), Err(PlanError::BadAlignment));
}

#[test]
fn removing_the_outline_keeps_the_floors_but_not_their_regions() {
    let mut plan = with_floors();

    plan.remove_outline();

    assert_eq!(plan.floors().len(), 2);
    assert!(plan.floors().iter().all(|f| f.regions.is_empty()));
}

#[test]
fn a_floor_keeps_its_region_when_a_wall_moves() {
    let mut plan = with_floors();

    plan.set_inner_wall(
        0,
        InnerWall {
            start: Point::new(3010.0, 0.0),
            end: Point::new(3010.0, 2010.0),
            thickness_mm: 100.0,
        },
    )
    .unwrap();

    let result = run(&plan);
    // The wall now covers 2960 to 3060, so the left floor is 2950 mm wide: 3 panels
    // per row.
    assert_eq!(result.floors[0].layout.panels.len(), 10 * 3);
}

// ----- estimating -----

#[test]
fn nothing_is_calculated_without_floors() {
    assert_eq!(
        estimate(&plan(), &Settings::default()),
        Err(EstimateError::NoFloors)
    );
    assert_eq!(
        estimate(&Plan::default(), &Settings::default()),
        Err(EstimateError::NoRegions)
    );
}

#[test]
fn a_wrong_product_names_its_floor() {
    let mut plan = with_floors();
    let mut broken = plan.floors()[1].clone();
    broken.product.panels_per_pack = 0;
    plan.set_floor(1, broken).unwrap();

    let error = estimate(&plan, &Settings::default()).unwrap_err();

    assert!(error.to_string().starts_with("Right:"), "{error}");
}

#[test]
fn floors_with_the_same_product_share_packs() {
    let result = run(&with_floors());

    assert_eq!(result.products.len(), 1);
    // 40 panels on the left and 20 on the right: 60 panels need 8 packs of 8.
    assert_eq!(result.panels, 60);
    assert_eq!(result.packs, 8);
    assert_eq!(result.products[0].floors, [0, 1]);
}

#[test]
fn floors_with_different_products_are_bought_separately() {
    let mut plan = with_floors();
    let mut right = plan.floors()[1].clone();
    right.product.length_mm = 500.0;
    right.product.panels_per_pack = 12;
    plan.set_floor(1, right).unwrap();

    let result = run(&plan);

    assert_eq!(result.products.len(), 2);
    assert_eq!(result.products[0].summary.packs, 5); // 40 panels, 8 per pack
    assert_eq!(result.products[1].summary.packs, 4); // 40 panels, 12 per pack
    assert_eq!(result.packs, 9);
}

#[test]
fn the_price_adds_up_over_products_and_notes_a_missing_one() {
    let mut plan = with_floors();
    let mut left = plan.floors()[0].clone();
    left.product.price = Some(floor_core::Price {
        amount: 10.0,
        per: floor_core::PriceUnit::Pack,
    });
    plan.set_floor(0, left).unwrap();
    let mut right = plan.floors()[1].clone();
    right.product.length_mm = 500.0; // another product, without a price
    plan.set_floor(1, right).unwrap();

    let result = run(&plan);

    assert_eq!(result.cost, Some(50.0)); // 5 packs at 10
    assert!(result.notes.iter().any(|n| n.contains("no price")));
}

// ----- continuing a pattern -----

#[test]
fn floors_start_in_their_own_corner_by_default() {
    let result = run(&with_floors());

    // Row 0 has no shift. The right floor starts at its own left edge, 4065.
    assert_eq!(xs(&result, 1, 0), [4065.0, 5065.0]);
}

#[test]
fn a_floor_can_continue_the_grid_of_another() {
    let mut plan = with_floors();
    let left = staggered(plan.floors()[0].clone());
    let mut right = staggered(plan.floors()[1].clone());
    right.alignment = Alignment::Continue(0);
    plan.set_floor(0, left).unwrap();
    plan.set_floor(1, right).unwrap();

    let result = run(&plan);

    // The left grid has joints at 5, 1005, ... in row 0 and 305, 1305, ... in
    // row 1. The right floor now has the same joints. In row 1 a panel starting at
    // 3305 reaches over the wall into the right region.
    assert_eq!(xs(&result, 1, 0), [4005.0, 5005.0]);
    assert_eq!(xs(&result, 1, 1), [3305.0, 4305.0, 5305.0]);
}

#[test]
fn a_continuing_floor_takes_over_the_panels_pattern_and_start_corner() {
    let mut plan = with_floors();
    let mut left = staggered(plan.floors()[0].clone());
    left.pattern.start_corner = floor_core::StartCorner::TopRight;
    left.product.length_mm = 1200.0;
    plan.set_floor(0, left).unwrap();
    // The right floor says something different, but it continues the left one.
    let mut right = plan.floors()[1].clone();
    right.alignment = Alignment::Continue(0);
    right.pattern.row_offsets_mm = vec![0.0, 123.0];
    right.product.length_mm = 500.0;
    plan.set_floor(1, right).unwrap();

    let result = run(&plan);

    assert_eq!(result.floors[1].mirror, result.floors[0].mirror);
    assert_eq!(
        result.floors[1].direction_deg,
        result.floors[0].direction_deg
    );
    // The same product, so one product and shared packs.
    assert_eq!(result.products.len(), 1);
    // Panels of 1200 mm, not of 500 mm: the right floor, 1940 mm wide, needs
    // 2 panels per row.
    let per_row = |row: i64| xs(&result, 1, row).len();
    assert!(per_row(0) <= 3, "{}", per_row(0));
}

#[test]
fn two_regions_continued_from_each_other_behave_like_one_floor() {
    // When the floor that is followed starts at the corner where a merged floor
    // would start (here the top left of the left region), the two give the same
    // result. In general the continuing floor follows the grid of the existing
    // floor, which is the point: the existing floor is not moved.
    // One floor over both regions, on one grid...
    let mut merged = with_floors();
    merged.assign_region(1, Some(0)).unwrap();
    // ...and two floors where the second continues the first.
    let mut continued = with_floors();
    let mut right = continued.floors()[1].clone();
    right.alignment = Alignment::Continue(0);
    continued.set_floor(1, right).unwrap();

    let (merged, continued) = (run(&merged), run(&continued));

    assert_eq!(continued.panels, merged.panels);
    assert_eq!(continued.cut_panels, merged.cut_panels);
    assert_eq!(continued.packs, merged.packs);
}

#[test]
fn the_shift_moves_where_a_pattern_starts() {
    let mut plan = with_floors();
    let mut left = plan.floors()[0].clone();
    left.shift = Point::new(100.0, 0.0);
    plan.set_floor(0, left).unwrap();

    let result = run(&plan);

    // Row 0 joints are now at 105, 1105, ...; the first panel starts 900 mm left
    // of the wall.
    assert_eq!(xs(&result, 0, 0)[0], -895.0);
}

#[test]
fn a_continuing_floor_ignores_its_own_shift() {
    let mut plan = with_floors();
    let mut right = plan.floors()[1].clone();
    right.alignment = Alignment::Continue(0);
    right.shift = Point::new(250.0, 0.0);
    plan.set_floor(1, right).unwrap();

    assert_eq!(xs(&run(&plan), 1, 0), [4005.0, 5005.0]);
}

// ----- floor under doors -----

fn cut_panels(estimate: &Estimate) -> usize {
    estimate.cut_panels
}

#[test]
fn a_door_without_floor_sides_changes_nothing() {
    let mut plan = with_floors();
    plan.add_opening(door(false, false)).unwrap();

    assert_eq!(run(&plan), run(&with_floors()));
}

#[test]
fn floor_on_both_sides_of_a_door_joins_the_regions_of_one_floor() {
    let mut plan = with_floors();
    plan.assign_region(1, Some(0)).unwrap();
    plan.add_opening(door(true, true)).unwrap();

    let result = run(&plan);

    // The strip adds 110 mm x 990 mm after the wall gap: 0.1089 m² more.
    assert!((result.floors[0].area_m2 - 11.8889).abs() < 1e-4);
    // Panels in the four rows inside the doorway run through uncut.
    assert_eq!(cut_panels(&result), 12);
}

#[test]
fn the_strip_goes_to_the_floor_on_the_ticked_side() {
    let mut only_left = with_floors();
    only_left.add_opening(door(true, false)).unwrap();
    let mut only_right = with_floors();
    only_right.add_opening(door(false, true)).unwrap();

    let (left, right) = (run(&only_left), run(&only_right));

    // Side A is the left of the wall, which points down. A strip that only
    // reaches in from one side adds about 101 mm x 990 mm = 0.0999 m².
    assert!((left.floors[0].area_m2 - 7.9999).abs() < 1e-3);
    assert!((left.floors[1].area_m2 - 3.88).abs() < 1e-4);
    assert!((right.floors[1].area_m2 - 3.9799).abs() < 1e-3);
    assert!((right.floors[0].area_m2 - 7.9).abs() < 1e-4);
}

#[test]
fn a_door_with_floor_on_both_sides_of_different_floors_explains_what_it_did() {
    let mut plan = with_floors();
    plan.add_opening(door(true, true)).unwrap();

    let result = run(&plan);

    assert!(
        result.notes.iter().any(|n| n.contains("different floors")),
        "{:?}",
        result.notes
    );
    // The strip went to side A: the left floor.
    assert!(result.floors[0].area_m2 > 7.95);
    assert!((result.floors[1].area_m2 - 3.88).abs() < 1e-4);
}

#[test]
fn doors_in_outside_walls_and_windows_have_no_floor_under_them() {
    let mut plan = with_floors();
    plan.add_opening(Opening {
        host: WallRef::Outline(0),
        offset_mm: 100.0,
        ..door(true, true)
    })
    .unwrap();
    plan.add_opening(Opening {
        kind: OpeningKind::Window,
        offset_mm: 100.0,
        ..door(true, true)
    })
    .unwrap();

    assert_eq!(run(&plan).panels, run(&with_floors()).panels);
    assert_eq!(
        run(&plan).floors[0].area_m2,
        run(&with_floors()).floors[0].area_m2
    );
}
