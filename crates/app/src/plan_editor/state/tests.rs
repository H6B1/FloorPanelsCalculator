//! Using the editor: drawing rooms, adding doors, undoing.

use super::*;

const TOLERANCE: f64 = 50.0;

fn click(editor: &mut EditorState, x: f64, y: f64) {
    editor.click(Point::new(x, y), TOLERANCE, false, 900.0);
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
