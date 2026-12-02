use super::*;

fn product() -> Product {
    Product {
        length_mm: 1000.0,
        width_mm: 200.0,
        panels_per_pack: 8,
        price: None,
    }
}

fn pattern(
    panels: Vec<(f64, f64, bool)>,
    repeat_x: (f64, f64),
    repeat_y: (f64, f64),
) -> CustomPattern {
    CustomPattern {
        panels: panels
            .into_iter()
            .map(|(x, y, rotated)| UnitPanel { x, y, rotated })
            .collect(),
        repeat_x: Point::new(repeat_x.0, repeat_x.1),
        repeat_y: Point::new(repeat_y.0, repeat_y.1),
    }
}

#[test]
fn a_rotated_panel_swaps_length_and_width() {
    let b = panel_box(
        &UnitPanel {
            x: 0.0,
            y: 0.0,
            rotated: true,
        },
        &product(),
    );
    assert_eq!((b.w, b.h), (200.0, 1000.0));
}

#[test]
fn two_shifted_rows_fit_exactly() {
    let p = pattern(
        vec![(0.0, 0.0, false), (500.0, 200.0, false)],
        (1000.0, 0.0),
        (0.0, 400.0),
    );
    assert_eq!(fit(&p, &product()), (0.0, 0.0));
    assert_eq!(overlapping_panels(&p, &product()), [false, false]);
}

#[test]
fn a_repeat_that_is_too_long_leaves_a_gap() {
    let p = pattern(vec![(0.0, 0.0, false)], (1100.0, 0.0), (0.0, 200.0));
    // Cell 1100 x 200 = 220000, panel 200000.
    assert_eq!(fit(&p, &product()), (0.0, 20_000.0));
}

#[test]
fn a_repeat_that_is_too_short_overlaps_the_copy() {
    let p = pattern(vec![(0.0, 0.0, false)], (900.0, 0.0), (0.0, 200.0));
    // Each panel overlaps the next by 100 x 200.
    let (overlap, gap) = fit(&p, &product());
    assert_eq!(overlap, 20_000.0);
    assert_eq!(gap, 0.0);
    assert_eq!(overlapping_panels(&p, &product()), [true]);
}

#[test]
fn panels_of_the_unit_that_lie_over_each_other_are_found() {
    let p = pattern(
        vec![(0.0, 0.0, false), (500.0, 100.0, false)],
        (1000.0, 0.0),
        (0.0, 400.0),
    );
    assert!(fit(&p, &product()).0 > 0.0);
}

#[test]
fn a_dragged_panel_snaps_to_the_edges_of_others() {
    let others = [Box2 {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 200.0,
    }];
    // Almost below the first panel, 8 mm too low, 12 mm to the right.
    let (x, y) = snap_panel(12.0, 208.0, 1000.0, 200.0, &others, 20.0);
    assert_eq!((x, y), (0.0, 200.0));
}

#[test]
fn a_panel_far_from_others_is_not_moved() {
    let others = [Box2 {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 200.0,
    }];
    assert_eq!(
        snap_panel(300.0, 500.0, 1000.0, 200.0, &others, 20.0),
        (300.0, 500.0)
    );
}

#[test]
fn a_repeat_vector_snaps_so_that_the_copy_touches_the_unit() {
    let unit = [Box2 {
        x: 0.0,
        y: 0.0,
        w: 1000.0,
        h: 200.0,
    }];
    let tip = snap_repeat(Point::new(1008.0, 4.0), &unit, 20.0);
    assert_eq!(tip, Point::new(1000.0, 0.0));
}
