//! Using the editor: drawing the outline, inner walls, doors, dragging, undoing.

use floor_core::{Background, Floor, OpeningKind, PlanPart};

use super::*;

const TOLERANCE: f64 = 50.0;

fn click(editor: &mut EditorState, x: f64, y: f64) {
    editor.click(Point::new(x, y), TOLERANCE, false, ToolInput::default());
}

/// An editor with a 4000 x 3000 mm outline, drawn with the mouse.
fn with_outline() -> EditorState {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);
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

/// The same, with a wall down the middle.
fn with_wall() -> EditorState {
    let mut editor = with_outline();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 2000.0, 0.0);
    click(&mut editor, 2000.0, 3000.0);
    editor
}

fn drag(editor: &mut EditorState, from: (f64, f64), to: (f64, f64)) {
    editor.tool = Tool::Select;
    editor.begin_drag(Point::new(from.0, from.1), TOLERANCE);
    editor.drag_to(Point::new(to.0, to.1), TOLERANCE, false);
    editor.end_drag();
}

// ----- the outline -----

#[test]
fn clicking_corners_and_returning_to_the_start_creates_the_outline() {
    let editor = with_outline();

    assert_eq!(editor.plan.outline().len(), 4);
    assert!(editor.draft.is_empty());
    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(editor.selection, Some(Item::Outline));
}

#[test]
fn the_outline_can_be_typed_wall_by_wall() {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);
    editor.add_wall(4000.0, 0.0);
    editor.add_wall(3000.0, 90.0);
    editor.add_wall(4000.0, 180.0);
    editor.add_wall(3000.0, 270.0); // back at the start, so the outline closes

    assert_eq!(editor.plan, with_outline().plan);
}

#[test]
fn an_invalid_outline_stays_on_screen_with_a_message() {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);
    editor.add_wall(3000.0, 0.0);
    editor.close_outline(); // only two corners

    assert!(editor.plan.outline().is_empty());
    assert_eq!(editor.draft.len(), 2);
    assert!(editor.message.is_some());
}

#[test]
fn there_can_only_be_one_outline() {
    let mut editor = with_outline();

    // The tool is still there, but clicking only adds corners to the outline.
    editor.set_tool(Tool::Outline);
    assert_eq!(editor.tool, Tool::Outline);
    click(&mut editor, 2000.0, 0.0);

    assert_eq!(editor.plan.outline().len(), 5);
    assert!(editor.draft.is_empty());
}

#[test]
fn a_double_window_has_two_sashes() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Window));
    let input = ToolInput {
        double: true,
        ..ToolInput::default()
    };
    editor.click(Point::new(2000.0, 0.0), TOLERANCE, false, input);

    let opening = editor.plan.openings()[0];
    assert!(opening.double);
    assert_eq!(editor.plan.swings(&opening).len(), 2);
}

#[test]
fn other_tools_need_an_outline_first() {
    let mut editor = EditorState::default();

    editor.set_tool(Tool::Wall);

    assert_eq!(editor.tool, Tool::Select);
    assert!(editor.message.is_some());
}

#[test]
fn clicking_twice_on_one_spot_adds_only_one_corner() {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);
    click(&mut editor, 0.0, 0.0);
    click(&mut editor, 0.0, 0.0);

    assert_eq!(editor.draft.len(), 1);
}

// ----- corners -----

#[test]
fn a_corner_can_be_added_on_a_wall_and_dragged_to_make_an_l_shape() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Outline);
    click(&mut editor, 4010.0, 1000.0);

    assert_eq!(editor.plan.outline().len(), 5);
    assert_eq!(editor.selection, Some(Item::Corner(2)));

    editor.set_tool(Tool::Outline);
    click(&mut editor, 2000.0, 3010.0);
    drag(&mut editor, (4000.0, 1000.0), (2000.0, 1000.0));

    assert_eq!(editor.plan.outline().len(), 6);
    assert_eq!(editor.plan.outline()[2], Point::new(2000.0, 1000.0));
}

#[test]
fn clicking_away_from_the_outline_with_the_corner_tool_explains() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Outline);
    click(&mut editor, 2000.0, 1500.0);

    assert_eq!(
        editor.message.as_deref(),
        Some("Click on a wall of the outline.")
    );
    assert_eq!(editor.plan.outline().len(), 4);
}

#[test]
fn a_selected_corner_can_be_deleted() {
    let mut editor = with_outline();
    editor.select(Some(Item::Corner(3)));

    editor.delete_selected();

    assert_eq!(editor.plan.outline().len(), 3);
    assert_eq!(editor.selection, None);
}

#[test]
fn deleting_the_outline_deletes_everything_and_asks_for_a_new_one() {
    let mut editor = with_wall();
    editor.select(Some(Item::Outline));

    editor.delete_selected();

    assert_eq!(editor.plan, Plan::default());
    assert_eq!(editor.tool, Tool::Outline);

    editor.undo();
    assert_eq!(editor.plan.inner_walls().len(), 1);
}

#[test]
fn an_outside_wall_cannot_be_deleted() {
    let mut editor = with_outline();
    editor.select(Some(Item::Wall(WallRef::Outline(0))));

    editor.delete_selected();

    assert!(editor.message.is_some());
    assert_eq!(editor.plan.outline().len(), 4);
}

// ----- inner walls -----

#[test]
fn an_inner_wall_takes_two_clicks_and_is_selected() {
    let editor = with_wall();

    assert_eq!(editor.plan.inner_walls().len(), 1);
    assert_eq!(editor.plan.inner_walls()[0].thickness_mm, 100.0);
    assert_eq!(editor.selection, Some(Item::Wall(WallRef::Inner(0))));
    assert!(editor.draft.is_empty());
}

#[test]
fn an_inner_wall_snaps_onto_the_walls_it_meets() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Wall);
    // Clicks a few millimetres from the outline.
    click(&mut editor, 2000.0, 12.0);
    click(&mut editor, 2000.0, 2995.0);

    let wall = editor.plan.inner_walls()[0];
    assert_eq!(wall.start, Point::new(2000.0, 0.0));
    assert_eq!(wall.end, Point::new(2000.0, 3000.0));
}

#[test]
fn an_inner_wall_from_inside_meets_the_outline_at_a_right_angle() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Wall);
    // Starts in the room and ends near the top wall, but a bit to the side.
    click(&mut editor, 1230.0, 1500.0);
    click(&mut editor, 1260.0, 20.0);

    let wall = editor.plan.inner_walls()[0];
    assert_eq!(wall.start, Point::new(1230.0, 1500.0));
    // Straight up, not along the slanted line to the mouse.
    assert_eq!(wall.end, Point::new(1230.0, 0.0));
}

#[test]
fn a_second_inner_wall_can_end_on_the_first() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 4000.0, 1500.0);
    click(&mut editor, 2020.0, 1500.0);

    assert_eq!(editor.plan.inner_walls()[1].end, Point::new(2000.0, 1500.0));
}

#[test]
fn a_wall_outside_the_outline_is_refused_and_the_drawing_continues() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 2000.0, 0.0);
    click(&mut editor, 9000.0, 0.0);

    assert!(editor.plan.inner_walls().is_empty());
    assert!(editor.message.is_some());
    assert_eq!(editor.draft.len(), 1);
}

#[test]
fn the_thickness_of_a_new_wall_is_the_typed_one() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Wall);
    let input = ToolInput {
        thickness: 250.0,
        ..ToolInput::default()
    };
    editor.click(Point::new(2000.0, 0.0), TOLERANCE, false, input);
    editor.click(Point::new(2000.0, 3000.0), TOLERANCE, false, input);

    assert_eq!(editor.plan.inner_walls()[0].thickness_mm, 250.0);
}

#[test]
fn an_inner_wall_can_be_deleted_with_its_doors() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 2000.0, 1000.0);
    editor.select(Some(Item::Wall(WallRef::Inner(0))));

    editor.delete_selected();

    assert!(editor.plan.inner_walls().is_empty());
    assert!(editor.plan.openings().is_empty());
}

// ----- doors and windows -----

#[test]
fn a_door_is_centred_where_the_wall_is_clicked() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 2000.0, 20.0);

    let door = editor.plan.openings()[0];
    assert_eq!((door.host, door.offset_mm), (WallRef::Outline(0), 1550.0));
    assert_eq!(editor.selection, Some(Item::Opening(0)));
    // The tool is used up, so the door's properties are shown.
    assert_eq!(editor.tool, Tool::Select);
}

#[test]
fn a_door_can_be_put_into_an_inner_wall() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 2010.0, 1500.0);

    let door = editor.plan.openings()[0];
    assert_eq!(door.host, WallRef::Inner(0));
    assert_eq!(door.offset_mm, 1050.0);
}

#[test]
fn a_door_clicked_near_a_corner_stays_on_the_wall() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 3990.0, 0.0);

    assert_eq!(editor.plan.openings()[0].offset_mm, 3100.0);
}

#[test]
fn clicking_away_from_walls_explains_what_to_do() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Window));
    click(&mut editor, 2000.0, 1500.0);

    assert_eq!(editor.message.as_deref(), Some("Click on a wall."));
}

#[test]
fn the_preview_matches_what_a_click_creates() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    let at = Point::new(1234.0, 15.0);
    let preview = editor
        .placement(OpeningKind::Door, at, TOLERANCE, ToolInput::default())
        .unwrap();

    editor.click(at, TOLERANCE, false, ToolInput::default());

    assert_eq!(editor.plan.openings(), [preview]);
}

#[test]
fn a_typed_distance_is_measured_from_the_closer_corner() {
    // A 4000 mm wall and a 900 mm door, 150 mm from a corner.
    assert_eq!(
        offset_on_wall(4000.0, 700.0, 900.0, Some(150.0), 10.0),
        150.0
    );
    assert_eq!(
        offset_on_wall(4000.0, 3500.0, 900.0, Some(150.0), 10.0),
        2950.0
    );
}

#[test]
fn a_distance_too_large_for_the_wall_is_limited() {
    assert_eq!(
        offset_on_wall(1000.0, 100.0, 900.0, Some(500.0), 10.0),
        100.0
    );
}

// ----- selecting and dragging -----

#[test]
fn the_select_tool_picks_corners_before_openings_and_walls() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 1000.0, 0.0);
    let at = |editor: &EditorState, x, y| editor.handle_at(Point::new(x, y), TOLERANCE);

    assert_eq!(at(&editor, 10.0, 10.0), Some(Handle::Corner(0)));
    assert_eq!(
        at(&editor, 2000.0, 20.0),
        Some(Handle::InnerEnd(0, End::Start))
    );
    assert_eq!(at(&editor, 1000.0, 10.0), Some(Handle::Opening(0)));
    assert_eq!(
        at(&editor, 3000.0, 10.0),
        Some(Handle::Wall(WallRef::Outline(0)))
    );
    assert_eq!(
        at(&editor, 2000.0, 1500.0),
        Some(Handle::Wall(WallRef::Inner(0)))
    );
    assert_eq!(at(&editor, 1000.0, 1500.0), None);
}

#[test]
fn clicking_empty_floor_selects_its_region() {
    let mut editor = with_wall();
    editor.tool = Tool::Select;

    editor.begin_drag(Point::new(3000.0, 1500.0), TOLERANCE);
    assert_eq!(editor.selection, Some(Item::Region(1)));

    editor.begin_drag(Point::new(9000.0, 9000.0), TOLERANCE);
    assert_eq!(editor.selection, None);
}

#[test]
fn dragging_a_wall_of_the_outline_extends_the_room() {
    let mut editor = with_outline();

    // Sideways movement along the wall is ignored.
    drag(&mut editor, (4000.0, 1500.0), (4603.0, 1900.0));

    assert_eq!(editor.plan.outline()[1], Point::new(4600.0, 0.0));
    assert_eq!(editor.plan.outline()[2], Point::new(4600.0, 3000.0));
}

#[test]
fn a_dragged_corner_lines_up_with_the_others() {
    let mut editor = with_outline();

    drag(&mut editor, (4000.0, 3000.0), (5000.0, 3030.0));

    assert_eq!(editor.plan.outline()[2], Point::new(5000.0, 3000.0));
}

#[test]
fn an_end_of_an_inner_wall_can_be_dragged_along_the_outline() {
    let mut editor = with_wall();

    drag(&mut editor, (2000.0, 3000.0), (3000.0, 3010.0));

    let wall = editor.plan.inner_walls()[0];
    assert_eq!(wall.end, Point::new(3000.0, 3000.0));
    assert_eq!(wall.start, Point::new(2000.0, 0.0));
}

#[test]
fn a_whole_inner_wall_can_be_dragged() {
    let mut editor = with_wall();

    drag(&mut editor, (2000.0, 1500.0), (2503.0, 1500.0));

    let wall = editor.plan.inner_walls()[0];
    assert_eq!(wall.start, Point::new(2500.0, 0.0));
    assert_eq!(wall.end, Point::new(2500.0, 3000.0));
}

#[test]
fn an_inner_wall_cannot_be_dragged_out_of_the_outline() {
    let mut editor = with_wall();

    // The wall spans the whole height, so moving it down leaves the outline.
    drag(&mut editor, (2000.0, 1500.0), (2000.0, 1700.0));

    assert_eq!(editor.plan.inner_walls()[0].start, Point::new(2000.0, 0.0));
}

#[test]
fn a_whole_drag_is_undone_in_one_step() {
    let mut editor = with_outline();
    editor.tool = Tool::Select;
    editor.begin_drag(Point::new(4000.0, 1500.0), TOLERANCE);
    for x in [4100.0, 4200.0, 4300.0] {
        editor.drag_to(Point::new(x, 1500.0), TOLERANCE, false);
    }
    editor.end_drag();

    editor.undo();

    assert_eq!(editor.plan, with_outline().plan);
}

#[test]
fn an_impossible_drag_keeps_the_last_good_shape() {
    let mut editor = with_outline();
    editor.tool = Tool::Select;
    editor.begin_drag(Point::new(4000.0, 1500.0), TOLERANCE);
    editor.drag_to(Point::new(3000.0, 1500.0), TOLERANCE, false);
    editor.drag_to(Point::new(-500.0, 1500.0), TOLERANCE, false);

    assert_eq!(editor.plan.outline()[1], Point::new(3000.0, 0.0));
    assert!(editor.message.is_some());
}

#[test]
fn clicking_without_moving_changes_nothing() {
    let mut editor = with_outline();
    drag(&mut editor, (4000.0, 1500.0), (4000.0, 1500.0));

    editor.undo(); // undoes creating the outline, not an empty drag

    assert!(editor.plan.outline().is_empty());
}

#[test]
fn a_door_can_be_dragged_to_another_wall() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 2000.0, 0.0);

    drag(&mut editor, (2000.0, 0.0), (4000.0, 700.0));

    let door = editor.plan.openings()[0];
    assert_eq!((door.host, door.offset_mm), (WallRef::Outline(1), 250.0));
}

// ----- cancelling and history -----

#[test]
fn cancelling_drops_a_drawing_but_keeps_the_tool() {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);
    click(&mut editor, 0.0, 0.0);
    click(&mut editor, 3000.0, 0.0);

    editor.cancel();

    assert!(editor.draft.is_empty());
    assert_eq!(editor.tool, Tool::Outline);
}

#[test]
fn cancelling_step_by_step_ends_with_nothing_selected() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));

    editor.cancel();
    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(editor.selection, Some(Item::Outline));

    editor.cancel();
    assert_eq!(editor.selection, None);
    // Nothing was lost.
    assert_eq!(editor.plan.outline().len(), 4);
}

#[test]
fn undo_removes_drawn_points_first_and_then_changes() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 1000.0, 0.0);

    editor.undo(); // the start of a wall
    assert!(editor.draft.is_empty());
    assert_eq!(editor.plan.inner_walls().len(), 1);

    editor.undo(); // the wall
    assert!(editor.plan.inner_walls().is_empty());
    assert_eq!(editor.selection, None);

    editor.redo();
    assert_eq!(editor.plan.inner_walls().len(), 1);
}

#[test]
fn a_new_change_clears_redo() {
    let mut editor = with_wall();
    editor.undo();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 1000.0, 0.0);
    click(&mut editor, 1000.0, 3000.0);

    assert!(!editor.can_redo());
}

#[test]
fn a_refused_change_is_not_added_to_the_history() {
    let mut editor = with_outline();
    assert!(!editor.edit(|plan| plan.remove_inner_wall(5)));

    editor.undo();

    assert!(editor.plan.outline().is_empty());
}

#[test]
fn a_loaded_plan_has_nothing_to_undo() {
    let editor = EditorState::with_plan(with_wall().plan);

    assert_eq!(editor.plan.inner_walls().len(), 1);
    assert!(!editor.can_undo());
    assert_eq!(editor.tool, Tool::Select);
    assert_eq!(EditorState::with_plan(Plan::default()).tool, Tool::Outline);
}

#[test]
fn replacing_the_plan_can_be_undone() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 1000.0, 0.0); // a half-drawn wall is dropped

    editor.replace_plan(Plan::default());
    assert!(editor.plan.outline().is_empty());
    assert!(editor.draft.is_empty());

    editor.undo();
    assert_eq!(editor.plan, with_wall().plan);
}

// ----- floors -----

#[test]
fn a_new_floor_covers_the_regions_that_have_none() {
    let mut editor = with_wall();

    editor.add_floor();

    assert_eq!(editor.plan.floors().len(), 1);
    assert_eq!(editor.plan.floors()[0].name, "Floor 1");
    assert_eq!(editor.plan.floors()[0].regions.len(), 2);
    assert_eq!(editor.selection, Some(Item::Floor(0)));
}

#[test]
fn a_second_floor_only_gets_what_is_left() {
    let mut editor = with_wall();
    editor.add_floor();
    editor
        .plan
        .assign_region(1, None)
        .expect("the second region exists");

    editor.add_floor();

    assert_eq!(editor.plan.floors()[0].regions.len(), 1);
    assert_eq!(editor.plan.floors()[1].regions.len(), 1);
    assert_eq!(editor.plan.floors()[1].name, "Floor 2");
}

#[test]
fn adding_a_floor_can_be_undone_in_one_step() {
    let mut editor = with_wall();
    // Floors are added on the new floor tab, which undoes its own steps.
    editor.scope = PlanPart::New;

    editor.add_floor();
    editor.undo();

    assert!(editor.plan.floors().is_empty());
    assert_eq!(editor.selection, None);
}

#[test]
fn a_selected_floor_can_be_deleted() {
    let mut editor = with_wall();
    editor.add_floor();

    editor.delete_selected();

    assert!(editor.plan.floors().is_empty());
    assert_eq!(editor.selection, None);
}

#[test]
fn floor_names_are_not_repeated_after_deleting() {
    let mut editor = with_wall();
    editor.add_floor(); // Floor 1
    editor.add_floor(); // Floor 2
    editor.select(Some(Item::Floor(0)));
    editor.delete_selected();

    editor.add_floor();

    let names: Vec<&str> = editor
        .plan
        .floors()
        .iter()
        .map(|f| f.name.as_str())
        .collect();
    assert_eq!(names, ["Floor 2", "Floor 3"]);
}

#[test]
fn a_new_floor_copies_the_panels_and_pattern_of_the_last_one() {
    let mut editor = with_wall();
    editor.add_floor();
    let mut first = editor.plan.floors()[0].clone();
    first.product.length_mm = 1200.0;
    first.pattern.row_offsets_mm = vec![0.0, 400.0];
    editor.plan.set_floor(0, first).unwrap();
    editor.plan.assign_region(1, None).unwrap();

    editor.add_floor();

    let second = &editor.plan.floors()[1];
    assert_eq!(second.product.length_mm, 1200.0);
    assert_eq!(second.pattern.row_offsets_mm, [0.0, 400.0]);
}

// ----- precision, alignment and angles -----

#[test]
fn shift_places_a_door_to_the_millimetre() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    let input = ToolInput {
        precise: true,
        ..ToolInput::default()
    };

    editor.click(Point::new(1234.0, 10.0), TOLERANCE, false, input);

    // 1234 - 450 = 784, not rounded to 780.
    assert_eq!(editor.plan.openings()[0].offset_mm, 784.0);
}

#[test]
fn shift_places_a_corner_to_the_millimetre() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Outline);
    let input = ToolInput {
        precise: true,
        ..ToolInput::default()
    };

    editor.click(Point::new(1237.0, 10.0), TOLERANCE, false, input);

    assert_eq!(editor.plan.outline()[1], Point::new(1237.0, 0.0));
}

#[test]
fn shift_drags_an_inner_wall_to_the_millimetre() {
    let mut editor = with_wall();
    editor.tool = Tool::Select;
    editor.begin_drag(Point::new(2000.0, 1500.0), TOLERANCE);

    editor.drag_to(Point::new(2007.0, 1500.0), TOLERANCE, true);
    editor.end_drag();

    assert_eq!(editor.plan.inner_walls()[0].start.x, 2007.0);
}

#[test]
fn a_dragged_inner_wall_lines_up_with_the_ends_of_another() {
    let mut editor = with_wall();
    editor.set_tool(Tool::Wall);
    click(&mut editor, 500.0, 0.0);
    click(&mut editor, 500.0, 3000.0);

    // The second wall is dragged to 30 mm short of the first one's x.
    editor.tool = Tool::Select;
    editor.begin_drag(Point::new(2000.0, 1500.0), TOLERANCE);
    editor.drag_to(Point::new(540.0, 1500.0), TOLERANCE, false);
    editor.end_drag();

    // It would have been at x = 540; it lines up with the other wall at 500.
    assert_eq!(editor.plan.inner_walls()[0].start.x, 500.0);
}

#[test]
fn a_new_inner_wall_is_parallel_to_one_that_is_there() {
    let mut editor = with_outline();
    // A wall at 30°.
    editor.set_tool(Tool::Wall);
    click(&mut editor, 0.0, 0.0);
    let end = polar(Point::new(0.0, 0.0), 2_000.0, 30.0);
    click(&mut editor, end.x, end.y);

    // A second wall, drawn at 32° from another place.
    editor.set_tool(Tool::Wall);
    click(&mut editor, 0.0, 1_000.0);
    let rough = polar(Point::new(0.0, 1_000.0), 2_000.0, 32.0);
    click(&mut editor, rough.x, rough.y);

    let wall = editor.plan.inner_walls()[1];
    let angle = floor_core::Wall {
        start: wall.start,
        end: wall.end,
    }
    .angle_deg();
    assert!((angle - 30.0).abs() < 0.5, "{angle}");
}

#[test]
fn typed_angles_are_rounded_to_half_a_degree() {
    let mut editor = EditorState::default();
    editor.set_tool(Tool::Outline);

    editor.add_wall(1000.0, 33.2);

    let angle = super::super::snap::angle(editor.draft[0], editor.draft[1]);
    assert!((angle - 33.0).abs() < 0.01);
}

#[test]
fn the_broken_tool_needs_an_existing_floor() {
    let mut editor = with_outline();
    editor.set_tool(Tool::Broken);
    assert_eq!(editor.tool, Tool::Select);
    assert!(editor.message.is_some());
}

#[test]
fn an_existing_floor_covers_the_free_regions_and_is_selected() {
    let mut editor = with_outline();
    editor.add_existing();
    assert_eq!(editor.selection, Some(Item::Existing(0)));
    assert_eq!(editor.plan.existing()[0].regions.len(), 1);
    // Now the broken tool can be chosen.
    editor.set_tool(Tool::Broken);
    assert_eq!(editor.tool, Tool::Broken);
}

#[test]
fn clicking_a_panel_marks_it_broken_and_clicking_again_repairs_it() {
    let mut editor = with_outline();
    editor.add_existing();
    let settings = Settings::default();

    editor.mark_broken(Point::new(100.0, 100.0), &settings);
    assert_eq!(editor.plan.existing()[0].broken.len(), 1);
    // Another place on the same panel.
    editor.mark_broken(Point::new(500.0, 150.0), &settings);
    assert!(editor.plan.existing()[0].broken.is_empty());
}

#[test]
fn marking_outside_every_panel_explains() {
    let mut editor = with_outline();
    editor.add_existing();
    editor.mark_broken(Point::new(9000.0, 9000.0), &Settings::default());
    assert!(editor.message.is_some());
    assert!(editor.plan.existing()[0].broken.is_empty());
}

#[test]
fn deleting_an_existing_floor_removes_it() {
    let mut editor = with_outline();
    editor.add_existing();
    editor.delete_selected();
    assert!(editor.plan.existing().is_empty());
}

// ----- the background picture -----

fn with_picture() -> EditorState {
    let mut editor = with_outline();
    editor.background = Some(Background {
        image: String::from("data:image/png;base64,AAAA"),
        x_mm: -3000.0,
        y_mm: -3000.0,
        width_mm: 20_000.0,
        aspect: 0.5,
        base_width_mm: 20_000.0,
        opacity: 0.5,
        visible: true,
    });
    editor
}

#[test]
fn a_click_on_the_picture_outside_the_rooms_selects_it_and_dragging_moves_it() {
    let mut editor = with_picture();
    // The outline is small; (-1000, -1000) is on the picture but outside any region.
    drag(&mut editor, (-1000.0, -1000.0), (-500.0, -800.0));

    assert_eq!(editor.selection, Some(Item::Background));
    let picture = editor.background.unwrap();
    assert_eq!((picture.x_mm, picture.y_mm), (-2500.0, -2800.0));
}

#[test]
fn a_click_inside_a_room_still_selects_the_region_not_the_picture() {
    let mut editor = with_picture();
    editor.begin_drag(Point::new(1000.0, 1000.0), 50.0);

    assert!(matches!(editor.selection, Some(Item::Region(_))));
}

#[test]
fn dragging_a_corner_of_the_selected_picture_resizes_it_in_proportion() {
    let mut editor = with_picture();
    editor.selection = Some(Item::Background);
    // The bottom right corner is at (17000, 7000).
    drag(&mut editor, (17_000.0, 7_000.0), (27_000.0, 7_000.0));

    let picture = editor.background.unwrap();
    assert_eq!(picture.width_mm, 30_000.0);
    assert_eq!(picture.aspect, 0.5);
    assert_eq!((picture.x_mm, picture.y_mm), (-3000.0, -3000.0));
}

#[test]
fn the_picture_cannot_be_picked_up_on_the_other_tabs() {
    let mut editor = with_picture();
    editor.geometry_editable = false;
    drag(&mut editor, (-1000.0, -1000.0), (-500.0, -800.0));

    assert_eq!(editor.selection, None);
    assert_eq!(editor.background.unwrap().x_mm, -3000.0);
}

#[test]
fn delete_removes_the_selected_picture() {
    let mut editor = with_picture();
    editor.selection = Some(Item::Background);

    editor.delete_selected();

    assert!(editor.background.is_none());
    assert_eq!(editor.selection, None);
}

#[test]
fn a_hidden_picture_cannot_be_picked_up() {
    let mut editor = with_picture();
    editor.background.as_mut().unwrap().visible = false;
    drag(&mut editor, (-1000.0, -1000.0), (-500.0, -800.0));

    assert_eq!(editor.selection, None);
    assert_eq!(editor.background.unwrap().x_mm, -3000.0);
}

#[test]
fn walls_corners_and_openings_cannot_be_picked_up_or_deleted_after_the_design_tab() {
    let mut editor = with_wall();
    editor.geometry_editable = false;
    let before = editor.plan.clone();

    // A corner and the wall: nothing is picked, so nothing is dragged.
    drag(&mut editor, (0.0, 0.0), (500.0, 500.0));
    drag(&mut editor, (2000.0, 1500.0), (2500.0, 1500.0));
    editor.selection = Some(Item::Wall(floor_core::WallRef::Inner(0)));
    editor.delete_selected();

    assert_eq!(editor.plan, before);
}

#[test]
fn regions_can_still_be_selected_on_the_other_tabs() {
    let mut editor = with_wall();
    editor.geometry_editable = false;
    editor.begin_drag(Point::new(1000.0, 1500.0), TOLERANCE);

    assert!(matches!(editor.selection, Some(Item::Region(_))));
}

// ----- hiding doors and windows -----

fn with_door() -> EditorState {
    let mut editor = with_outline();
    editor.set_tool(Tool::Opening(OpeningKind::Door));
    click(&mut editor, 2000.0, 0.0);
    editor.tool = Tool::Select;
    editor.selection = None;
    editor
}

#[test]
fn a_hidden_door_cannot_be_picked_up_and_is_shown_again_by_the_same_toggle() {
    let mut editor = with_door();
    editor.toggle_opening_hidden(0);
    editor.begin_drag(Point::new(2000.0, 0.0), 50.0);
    // The wall under the door is picked instead of the door.
    assert!(!matches!(editor.selection, Some(Item::Opening(_))));

    editor.toggle_opening_hidden(0);
    editor.begin_drag(Point::new(2000.0, 0.0), 50.0);
    assert_eq!(editor.selection, Some(Item::Opening(0)));
}

#[test]
fn hidden_marks_are_forgotten_when_the_numbering_changes() {
    let mut editor = with_door();
    editor.toggle_opening_hidden(0);

    editor.selection = Some(Item::Opening(0));
    editor.delete_selected();

    assert!(editor.hidden_openings.is_empty());
}

#[test]
fn undo_only_touches_the_changes_made_on_the_same_tab() {
    let mut editor = with_wall();
    let walls_before = editor.plan.inner_walls().len();

    // A change on the new floor tab...
    editor.scope = PlanPart::New;
    assert!(editor.edit(|plan| { plan.add_floor(Floor::new("Test")).map(|_| ()) }));
    assert_eq!(editor.plan.floors().len(), 1);

    // ...is not undone from the design tab, which undoes its own last change.
    editor.scope = PlanPart::Design;
    editor.undo();
    assert_eq!(editor.plan.inner_walls().len(), walls_before - 1);
    assert_eq!(editor.plan.floors().len(), 1, "the floor stays");

    // The floor change can be undone and redone on its own tab.
    editor.scope = PlanPart::New;
    assert!(editor.can_undo());
    editor.undo();
    assert!(editor.plan.floors().is_empty());
    assert!(editor.plan.inner_walls().len() < walls_before);
    editor.redo();
    assert_eq!(editor.plan.floors().len(), 1);
}

#[test]
fn a_tab_without_changes_has_nothing_to_undo() {
    let mut editor = with_wall();
    editor.scope = PlanPart::Existing;
    assert!(!editor.can_undo());
    editor.undo();
    assert!(!editor.plan.inner_walls().is_empty());
}
