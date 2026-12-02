//! Turning shapes into SVG text.

use super::*;

fn swing(open_y: f64) -> Swing {
    Swing {
        hinge: Point::new(0.0, 0.0),
        closed: Point::new(900.0, 0.0),
        open: Point::new(0.0, open_y),
    }
}

#[test]
fn the_arc_turns_from_the_open_leaf_back_to_the_wall() {
    // Opening downwards, the way back to the wall is anticlockwise on screen.
    assert_eq!(
        swing_path(&swing(900.0)),
        "M 0 0 L 0 900 A 900 900 0 0 0 900 0"
    );
    // Opening upwards, it is clockwise.
    assert_eq!(
        swing_path(&swing(-900.0)),
        "M 0 0 L 0 -900 A 900 900 0 0 1 900 0"
    );
}

#[test]
fn a_layout_is_mirrored_before_it_is_turned() {
    assert_eq!(
        floor_transform(0.0, Mirror::default()),
        "rotate(0) scale(1 1)"
    );
    assert_eq!(
        floor_transform(90.0, Mirror { x: true, y: false }),
        "rotate(90) scale(-1 1)"
    );
}
