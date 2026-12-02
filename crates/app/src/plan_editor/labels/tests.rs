use super::*;

fn square() -> Vec<Point> {
    vec![
        Point::new(0.0, 0.0),
        Point::new(100.0, 0.0),
        Point::new(100.0, 100.0),
        Point::new(0.0, 100.0),
    ]
}

#[test]
fn text_on_a_horizontal_wall_is_not_turned() {
    assert_eq!(upright(0.0), 0.0);
    assert_eq!(upright(180.0), 0.0);
}

#[test]
fn text_on_a_vertical_wall_reads_from_bottom_to_top() {
    // Both directions of the same wall give the same text angle.
    assert_eq!(upright(90.0), -90.0);
    assert_eq!(upright(270.0), -90.0);
}

#[test]
fn text_angle_is_never_upside_down() {
    for degrees in 0..720 {
        let angle = upright(f64::from(degrees) / 2.0);
        assert!((-90.0..90.0).contains(&angle), "{degrees}: {angle}");
    }
}

#[test]
fn a_diagonal_wall_keeps_its_slope() {
    assert_eq!(upright(45.0), 45.0);
    assert_eq!(upright(225.0), 45.0);
    assert_eq!(upright(135.0), -45.0);
}

#[test]
fn inside_tells_the_two_sides_of_a_polygon_apart() {
    assert!(inside(&square(), Point::new(50.0, 50.0)));
    assert!(!inside(&square(), Point::new(150.0, 50.0)));
    assert!(!inside(&square(), Point::new(50.0, -5.0)));
}

#[test]
fn the_outside_point_is_on_the_outer_side_whatever_the_normal_says() {
    let top = Point::new(50.0, 0.0);
    // The normal may point either way.
    for normal in [Point::new(0.0, 1.0), Point::new(0.0, -1.0)] {
        let at = outside(&square(), top, normal, 10.0);
        assert_eq!(at, Point::new(50.0, -10.0));
    }
}

fn text(x: f64, y: f64, words: &str) -> Text {
    Text {
        at: Point::new(x, y),
        text: words.to_string(),
        angle: 0.0,
    }
}

#[test]
fn texts_that_are_far_apart_all_stay() {
    let all = vec![text(0.0, 0.0, "one"), text(1000.0, 0.0, "two")];
    assert_eq!(declutter(all.clone(), 10.0), all);
}

#[test]
fn the_less_important_of_two_overlapping_texts_is_dropped() {
    let kept = declutter(
        vec![text(0.0, 0.0, "first"), text(5.0, 2.0, "second")],
        10.0,
    );
    assert_eq!(kept, vec![text(0.0, 0.0, "first")]);
}

#[test]
fn a_turned_text_is_measured_turned() {
    // Side by side the boxes are clear of each other, but a text turned upright is tall.
    let mut tall = text(0.0, 0.0, "a long text");
    tall.angle = -90.0;
    let beside = text(0.0, 40.0, "x");
    assert_eq!(declutter(vec![tall, beside], 10.0).len(), 1);
}
