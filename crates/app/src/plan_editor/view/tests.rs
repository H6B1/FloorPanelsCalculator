//! Zooming and panning.

use super::*;

fn view() -> ViewBox {
    ViewBox {
        x: 0.0,
        y: 0.0,
        width: 10_000.0,
    }
}

#[test]
fn screen_fractions_become_plan_positions() {
    assert_eq!(view().to_plan(0.0, 0.0), Point::new(0.0, 0.0));
    assert_eq!(view().to_plan(0.5, 1.0), Point::new(5_000.0, 7_000.0));
}

#[test]
fn zooming_keeps_the_point_under_the_mouse_still() {
    let mut v = view();
    let anchor = v.to_plan(0.25, 0.75);

    v.zoom(0.5, anchor);

    assert_eq!(v.width, 5_000.0);
    assert_eq!(v.to_plan(0.25, 0.75), anchor);
}

#[test]
fn zoom_has_limits() {
    let mut v = view();
    v.zoom(0.000_1, Point::new(0.0, 0.0));
    assert_eq!(v.width, MIN_WIDTH_MM);

    v.zoom(1e9, Point::new(0.0, 0.0));
    assert_eq!(v.width, MAX_WIDTH_MM);
}

#[test]
fn dragging_right_shows_what_is_to_the_left() {
    let mut v = view();
    v.pan(0.1, 0.0);

    assert_eq!(v.x, -1_000.0);
}

#[test]
fn fit_centres_the_points() {
    let v = ViewBox::fit(&[Point::new(0.0, 0.0), Point::new(4_000.0, 2_000.0)]);

    assert_eq!(v.centre(), Point::new(2_000.0, 1_000.0));
    assert!(v.width >= 4_000.0);
}

#[test]
fn fit_without_points_gives_the_starting_view() {
    assert_eq!(ViewBox::fit(&[]), ViewBox::default());
}
