//! Moving and resizing the picture.

use super::*;

fn picture() -> Background {
    Background {
        image: String::from("data:image/png;base64,AAAA"),
        x_mm: 1000.0,
        y_mm: 2000.0,
        width_mm: 4000.0,
        aspect: 0.5,
        base_width_mm: 4000.0,
        opacity: 0.5,
        visible: true,
    }
}

#[test]
fn the_corners_run_clockwise_from_the_top_left() {
    assert_eq!(
        corners(&picture()),
        [
            Point::new(1000.0, 2000.0),
            Point::new(5000.0, 2000.0),
            Point::new(5000.0, 4000.0),
            Point::new(1000.0, 4000.0),
        ]
    );
}

#[test]
fn a_point_on_the_picture_is_found() {
    assert!(contains(&picture(), Point::new(3000.0, 3000.0)));
    assert!(!contains(&picture(), Point::new(500.0, 3000.0)));
    assert!(!contains(&picture(), Point::new(3000.0, 4100.0)));
}

#[test]
fn moving_keeps_the_size() {
    let moved = moved(&picture(), -300.0, 50.0);

    assert_eq!((moved.x_mm, moved.y_mm), (700.0, 2050.0));
    assert_eq!(moved.width_mm, 4000.0);
}

#[test]
fn dragging_the_bottom_right_corner_keeps_the_top_left_in_place() {
    let bigger = resized(&picture(), 2, Point::new(9000.0, 4000.0));

    assert_eq!((bigger.x_mm, bigger.y_mm), (1000.0, 2000.0));
    assert_eq!(bigger.width_mm, 8000.0);
    assert_eq!(bigger.height_mm(), 4000.0);
}

#[test]
fn dragging_the_top_left_corner_keeps_the_bottom_right_in_place() {
    let smaller = resized(&picture(), 0, Point::new(3000.0, 3000.0));

    // The bottom right corner (5000, 4000) did not move.
    assert_eq!(smaller.width_mm, 2000.0);
    assert_eq!((smaller.x_mm, smaller.y_mm), (3000.0, 3000.0));
}

#[test]
fn resizing_keeps_the_shape_whichever_direction_is_dragged_further() {
    // Hardly any horizontal change, but a long way down: the picture grows.
    let taller = resized(&picture(), 2, Point::new(5000.0, 6000.0));

    assert_eq!(taller.width_mm, 8000.0);
    assert_eq!(taller.aspect, 0.5);
}

#[test]
fn the_picture_cannot_be_made_smaller_than_a_hand_span() {
    let tiny = resized(&picture(), 2, Point::new(0.0, 0.0));

    assert_eq!(tiny.width_mm, MIN_WIDTH_MM);
}
