//! Using the editor: drawing rooms, adding doors, undoing.

use super::*;

const TOLERANCE: f64 = 50.0;

fn click(editor: &mut EditorState, x: f64, y: f64) {
    let input = OpeningInput {
        width: 900.0,
        from_corner: None,
    };
    editor.click(Point::new(x, y), TOLERANCE, false, input);
}

/// An editor with one 4000 x 3000 mm room, drawn with the mouse.
fn with_room() -> EditorState {
    let mut editor = EditorState::default();
    for (x, y) in [
        (0.0, 0.0),
        (4000.0, 0.0),
        (4000.0, 3000.0),
        (0.0, 3000.0),
        (0.0, 0.0),
    ] {
        click(&mut editor, x, y);
    }
    editor
}

#[test]
fn clicking_corners_and_returning_to_the_start_makes_a_room() {
    let editor = with_room();

    assert_eq!(editor.plan.rooms().len(), 1);
    assert_eq!(editor.plan.rooms()[0].name(), "Room 1");
    assert!(editor.draft.is_empty());
}

#[test]
fn a_room_can_be_typed_wall_by_wall() {
    let mut editor = EditorState::default();
    editor.add_wall(4000.0, 0.0);
    editor.add_wall(3000.0, 90.0);
    editor.add_wall(4000.0, 180.0);
    editor.add_wall(3000.0, 270.0); // back at the start, so the room closes

    assert_eq!(editor.plan, with_room().plan);
}

#[test]
fn a_room_can_be_closed_with_the_button() {
    let mut editor = EditorState::default();
    editor.add_wall(3000.0, 0.0);
    editor.add_wall(2000.0, 90.0);
    editor.close_room();

    assert_eq!(editor.plan.rooms()[0].wall_count(), 3);
}

#[test]
fn an_invalid_shape_stays_on_screen_with_a_message() {
    let mut editor = EditorState::default();
    editor.add_wall(3000.0, 0.0);
    editor.close_room(); // only two corners

    assert!(editor.plan.rooms().is_empty());
    assert_eq!(editor.draft.len(), 2);
    assert!(editor.message.is_some());
}

#[test]
fn clicking_twice_on_one_spot_adds_only_one_corner() {
    let mut editor = EditorState::default();
    click(&mut editor, 0.0, 0.0);
    click(&mut editor, 0.0, 0.0);

    assert_eq!(editor.draft.len(), 1);
}

#[test]
fn a_door_is_centred_where_the_wall_is_clicked() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Door);
    click(&mut editor, 2000.0, 20.0);

    let door = editor.plan.rooms()[0].openings()[0];
    assert_eq!((door.wall, door.offset_mm), (0, 1550.0));
}

#[test]
fn a_door_clicked_near_a_corner_stays_on_the_wall() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Door);
    click(&mut editor, 3990.0, 0.0);

    assert_eq!(editor.plan.rooms()[0].openings()[0].offset_mm, 3100.0);
}

#[test]
fn clicking_away_from_walls_explains_what_to_do() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Window);
    click(&mut editor, 2000.0, 1500.0);

    assert_eq!(editor.message.as_deref(), Some("Click on a wall."));
}

#[test]
fn undo_removes_corners_first_and_then_changes() {
    let mut editor = with_room();
    click(&mut editor, 6000.0, 0.0);

    editor.undo(); // the corner just clicked
    assert!(editor.draft.is_empty());
    assert_eq!(editor.plan.rooms().len(), 1);

    editor.undo(); // the room
    assert!(editor.plan.rooms().is_empty());

    editor.redo();
    assert_eq!(editor.plan.rooms().len(), 1);
}

#[test]
fn a_new_change_clears_redo() {
    let mut editor = with_room();
    editor.undo();
    editor.add_wall(1000.0, 0.0);
    editor.add_wall(1000.0, 90.0);
    editor.close_room();

    assert!(!editor.can_redo());
}

#[test]
fn a_refused_change_is_not_added_to_the_history() {
    let mut editor = with_room();
    assert!(!editor.edit(|plan| plan.remove_room(5)));

    editor.undo();

    assert!(editor.plan.rooms().is_empty());
}

#[test]
fn room_names_are_not_repeated_after_deleting() {
    let mut editor = with_room();
    editor.add_wall(1000.0, 0.0);
    editor.add_wall(1000.0, 90.0);
    editor.close_room(); // Room 2
    editor.edit(|plan| plan.remove_room(0));
    editor.add_wall(2000.0, 0.0);
    editor.add_wall(2000.0, 90.0);
    editor.close_room();

    let names: Vec<&str> = editor.plan.rooms().iter().map(|r| r.name()).collect();
    assert_eq!(names, ["Room 2", "Room 3"]);
}

/// Drags from one point to another with the move tool.
fn drag(editor: &mut EditorState, from: (f64, f64), to: (f64, f64)) {
    editor.tool = Tool::Move;
    editor.begin_drag(Point::new(from.0, from.1), TOLERANCE);
    editor.drag_to(Point::new(to.0, to.1), TOLERANCE, false);
    editor.end_drag();
}

fn corner(editor: &EditorState, index: usize) -> Point {
    editor.plan.rooms()[0].corners()[index]
}

#[test]
fn the_move_tool_picks_corners_before_openings_and_walls() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Door);
    click(&mut editor, 2000.0, 0.0);
    let at = |x, y| editor.handle_at(Point::new(x, y), TOLERANCE);

    assert_eq!(at(10.0, 10.0), Some(Handle::Corner { room: 0, corner: 0 }));
    assert_eq!(
        at(2000.0, 10.0),
        Some(Handle::Opening { room: 0, index: 0 })
    );
    assert_eq!(at(500.0, 10.0), Some(Handle::Wall { room: 0, wall: 0 }));
    assert_eq!(at(2000.0, 1500.0), None);
}

#[test]
fn dragging_a_wall_extends_the_room() {
    let mut editor = with_room();

    // Sideways movement along the wall is ignored.
    drag(&mut editor, (4000.0, 1500.0), (4603.0, 1900.0));

    assert_eq!(corner(&editor, 1), Point::new(4600.0, 0.0));
    assert_eq!(corner(&editor, 2), Point::new(4600.0, 3000.0));
}

#[test]
fn a_dragged_corner_lines_up_with_the_others() {
    let mut editor = with_room();

    drag(&mut editor, (4000.0, 3000.0), (5000.0, 3030.0));

    assert_eq!(corner(&editor, 2), Point::new(5000.0, 3000.0));
}

#[test]
fn a_whole_drag_is_undone_in_one_step() {
    let mut editor = with_room();
    editor.tool = Tool::Move;
    editor.begin_drag(Point::new(4000.0, 1500.0), TOLERANCE);
    for x in [4100.0, 4200.0, 4300.0] {
        editor.drag_to(Point::new(x, 1500.0), TOLERANCE, false);
    }
    editor.end_drag();

    editor.undo();

    assert_eq!(editor.plan, with_room().plan);
}

#[test]
fn an_impossible_drag_keeps_the_last_good_shape() {
    let mut editor = with_room();
    editor.tool = Tool::Move;
    editor.begin_drag(Point::new(4000.0, 1500.0), TOLERANCE);
    editor.drag_to(Point::new(3000.0, 1500.0), TOLERANCE, false);
    editor.drag_to(Point::new(-500.0, 1500.0), TOLERANCE, false);

    assert_eq!(corner(&editor, 1), Point::new(3000.0, 0.0));
    assert!(editor.message.is_some());
}

#[test]
fn clicking_without_moving_changes_nothing() {
    let mut editor = with_room();
    drag(&mut editor, (4000.0, 1500.0), (4000.0, 1500.0));

    editor.undo(); // undoes drawing the room, not an empty drag

    assert!(editor.plan.rooms().is_empty());
}

#[test]
fn a_door_can_be_dragged_to_another_wall() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Door);
    click(&mut editor, 2000.0, 0.0);

    drag(&mut editor, (2000.0, 0.0), (4000.0, 700.0));

    let door = editor.plan.rooms()[0].openings()[0];
    assert_eq!((door.wall, door.offset_mm), (1, 250.0));
}

#[test]
fn the_preview_matches_what_a_click_creates() {
    let mut editor = with_room();
    editor.tool = Tool::Opening(OpeningKind::Door);
    let input = OpeningInput {
        width: 900.0,
        from_corner: None,
    };
    let at = Point::new(1234.0, 15.0);
    let preview = editor
        .placement(OpeningKind::Door, at, TOLERANCE, input)
        .unwrap();

    editor.click(at, TOLERANCE, false, input);

    assert_eq!(editor.plan.rooms()[0].openings(), [preview.opening]);
}

#[test]
fn a_typed_distance_is_measured_from_the_closer_corner() {
    // A 4000 mm wall and a 900 mm door, 150 mm from a corner.
    assert_eq!(offset_on_wall(4000.0, 700.0, 900.0, Some(150.0)), 150.0);
    assert_eq!(offset_on_wall(4000.0, 3500.0, 900.0, Some(150.0)), 2950.0);
}

#[test]
fn a_distance_too_large_for_the_wall_is_limited() {
    assert_eq!(offset_on_wall(1000.0, 100.0, 900.0, Some(500.0)), 100.0);
}

#[test]
fn a_loaded_plan_has_nothing_to_undo() {
    let editor = EditorState::with_plan(with_room().plan);

    assert_eq!(editor.plan.rooms().len(), 1);
    assert!(!editor.can_undo());
}

#[test]
fn replacing_the_plan_can_be_undone() {
    let mut editor = with_room();
    click(&mut editor, 6000.0, 0.0); // a half-drawn room is dropped

    editor.replace_plan(Plan::default());
    assert!(editor.plan.rooms().is_empty());
    assert!(editor.draft.is_empty());

    editor.undo();
    assert_eq!(editor.plan, with_room().plan);
}
