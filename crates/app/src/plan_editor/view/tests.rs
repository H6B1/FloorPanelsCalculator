//! Zooming and panning.

use super::*;

fn view() -> ViewBox {
    ViewBox {
        x: 0.0,
        y: 0.0,
        width: 10_000.0,
        aspect: 0.7,
        pixels: 1_000.0,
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
    let v = ViewBox::fit(&[Point::new(0.0, 0.0), Point::new(4_000.0, 2_000.0)], 0.7);

    assert_eq!(v.centre(), Point::new(2_000.0, 1_000.0));
    assert!(v.width >= 4_000.0);
}

#[test]
fn fit_without_points_gives_the_starting_view() {
    assert_eq!(ViewBox::fit(&[], 0.7), ViewBox::default());
}

#[test]
fn a_wider_drawing_area_shows_less_height_around_the_same_middle() {
    let mut v = view();
    let before = v.centre();

    v.set_aspect(0.5);

    assert_eq!(v.height(), 5_000.0);
    assert_eq!(v.centre(), before);
}

#[test]
fn nonsense_shapes_are_ignored() {
    let mut v = view();

    v.set_aspect(0.0);
    v.set_aspect(f64::NAN);

    assert_eq!(v, view());
}

#[test]
fn more_space_makes_the_view_larger_around_the_same_middle() {
    let points = [Point::new(0.0, 0.0), Point::new(4_000.0, 2_000.0)];

    let tight = ViewBox::fit_with_space(&points, 0.7, 1.0);
    let roomy = ViewBox::fit_with_space(&points, 0.7, 1.5);

    assert_eq!(roomy.centre(), tight.centre());
    assert_eq!(roomy.width, tight.width * 1.5);
}

#[test]
fn text_keeps_its_size_on_screen_when_the_window_is_small() {
    let mut small = view();
    small.set_pixels(500.0);

    // Half as many pixels for the same part of the plan: the text is twice as
    // large on the plan, so it is as large on screen.
    assert_eq!(small.text_size(), view().text_size() * 2.0);
}
