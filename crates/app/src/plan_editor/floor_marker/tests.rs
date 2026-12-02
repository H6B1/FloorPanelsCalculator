use super::*;

fn room() -> Vec<Vec<Point>> {
    vec![vec![
        Point::new(0.0, 0.0),
        Point::new(400.0, 0.0),
        Point::new(400.0, 200.0),
        Point::new(0.0, 200.0),
    ]]
}

#[test]
fn rows_to_the_right_start_in_the_top_left_corner() {
    let m = marker(&room(), 0.0, Mirror::default(), 100.0).unwrap();
    assert_eq!(m.start, Point::new(0.0, 0.0));
    assert_eq!(m.toward, Point::new(100.0, 0.0));
}

#[test]
fn a_mirrored_floor_starts_in_the_other_corner_and_runs_back() {
    let m = marker(&room(), 0.0, Mirror { x: true, y: true }, 100.0).unwrap();
    assert_eq!(m.start, Point::new(400.0, 200.0));
    assert_eq!(m.toward, Point::new(300.0, 200.0));
}

#[test]
fn rows_turned_a_quarter_run_down_the_plan() {
    let m = marker(&room(), 90.0, Mirror::default(), 100.0).unwrap();
    // Seen from the plan the rows run downward, starting at the top right.
    assert_eq!(m.start, Point::new(400.0, 0.0));
    assert_eq!(m.toward, Point::new(400.0, 100.0));
}

#[test]
fn a_floor_without_regions_has_no_marker() {
    assert_eq!(marker(&[], 0.0, Mirror::default(), 100.0), None);
}
