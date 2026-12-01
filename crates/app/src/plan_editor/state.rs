//! What the editor does, without any browser code.
//!
//! The screen only forwards clicks and typed values to [`EditorState`] and then
//! draws it. That way every behaviour can be tested with `cargo test`.

use floor_core::{
    MIN_WALL_MM, Opening, OpeningKind, Plan, PlanError, PlanRoom, Point, distance_to_segment,
};

use super::snap::{polar, snap};

/// What a click on the plan does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Draw the walls of a new room.
    Draw,
    /// Drag corners, walls, doors and windows.
    Move,
    /// Put a door or window into a wall.
    Opening(OpeningKind),
}

/// Typed settings of the door and window tools.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningInput {
    /// Width of the new door or window.
    pub width: f64,
    /// Fixed distance to the closest corner. `None` follows the mouse.
    pub from_corner: Option<f64>,
}

/// Where a new door or window would go.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub room: usize,
    pub opening: Opening,
}

/// Something that can be dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Corner { room: usize, corner: usize },
    Opening { room: usize, index: usize },
    Wall { room: usize, wall: usize },
}

/// A drag in progress.
#[derive(Debug, Clone)]
struct Drag {
    handle: Handle,
    /// Where the mouse was pressed.
    grabbed_at: Point,
    /// The plan before dragging. Each mouse move starts again from it, so that
    /// small errors do not add up.
    before: Plan,
}

/// Where an opening of `width` goes when the mouse is `along` millimetres from
/// the start of a wall. Returns the distance from the start of the wall.
///
/// The distance to the **closer** corner is the one that is rounded to 10 mm,
/// or set to `from_corner`.
fn offset_on_wall(wall_length: f64, along: f64, width: f64, from_corner: Option<f64>) -> f64 {
    let free = (wall_length - width).max(0.0);
    let near_start = along <= wall_length / 2.0;
    let wanted = along - width / 2.0;
    let from_near = if near_start { wanted } else { free - wanted };
    let from_near = from_corner
        .unwrap_or_else(|| (from_near / 10.0).round() * 10.0)
        .clamp(0.0, free);
    if near_start {
        from_near
    } else {
        free - from_near
    }
}

/// The plan being edited, with history.
#[derive(Debug, Clone)]
pub struct EditorState {
    pub plan: Plan,
    /// Corners of the room that is being drawn.
    pub draft: Vec<Point>,
    pub tool: Tool,
    /// Explains why the last action was refused.
    pub message: Option<String>,
    /// Earlier plans, newest last.
    past: Vec<Plan>,
    /// Undone plans, for redo.
    future: Vec<Plan>,
    drag: Option<Drag>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            plan: Plan::default(),
            draft: Vec::new(),
            tool: Tool::Draw,
            message: None,
            past: Vec::new(),
            future: Vec::new(),
            drag: None,
        }
    }
}

impl EditorState {
    /// An editor showing a loaded plan, with nothing to undo.
    pub fn with_plan(plan: Plan) -> Self {
        Self {
            plan,
            ..Self::default()
        }
    }

    /// Shows another plan, for example an opened file. This can be undone.
    pub fn replace_plan(&mut self, plan: Plan) {
        self.drag = None;
        self.draft.clear();
        self.edit(|current| {
            *current = plan;
            Ok(())
        });
    }

    /// Corners of all finished rooms.
    pub fn corners(&self) -> Vec<Point> {
        self.plan
            .rooms()
            .iter()
            .flat_map(|room| room.corners().iter().copied())
            .collect()
    }

    /// Every change to the plan goes through here, so it can be undone.
    ///
    /// Returns `true` if the change was accepted.
    pub fn edit(&mut self, change: impl FnOnce(&mut Plan) -> Result<(), PlanError>) -> bool {
        let before = self.plan.clone();
        match change(&mut self.plan) {
            Ok(()) => {
                if self.plan != before {
                    self.past.push(before);
                    self.future.clear();
                }
                self.message = None;
                true
            }
            Err(error) => {
                self.message = Some(error.to_string());
                false
            }
        }
    }

    /// A click on the plan at `raw`. `input` is used by the door and window
    /// tools. Dragging with the move tool starts with [`Self::begin_drag`].
    pub fn click(&mut self, raw: Point, tolerance: f64, free: bool, input: OpeningInput) {
        match self.tool {
            Tool::Draw => {
                let point = snap(raw, &self.draft, &self.corners(), tolerance, free);
                if self.draft.len() >= 3 && point == self.draft[0] {
                    self.close_room();
                } else {
                    self.add_corner(point);
                }
            }
            Tool::Opening(kind) => self.place_opening(kind, raw, tolerance, input),
            Tool::Move => {}
        }
    }

    /// Adds a wall by typing its length and direction. Without a starting
    /// point, drawing begins at (0, 0).
    pub fn add_wall(&mut self, length: f64, degrees: f64) {
        if !length.is_finite() || length < MIN_WALL_MM || !degrees.is_finite() {
            self.message = Some(PlanError::WallTooShort.to_string());
            return;
        }
        if self.draft.is_empty() {
            self.draft.push(Point::new(0.0, 0.0));
        }
        let last = self.draft[self.draft.len() - 1];
        let next = polar(last, length, degrees);
        // A wall that returns to the start (within 1 mm) closes the room.
        if self.draft.len() >= 3 && next.distance(self.draft[0]) <= 1.0 {
            self.close_room();
        } else {
            self.add_corner(next);
        }
    }

    fn add_corner(&mut self, point: Point) {
        match self.draft.last() {
            Some(last) if last.distance(point) < MIN_WALL_MM => {
                self.message = Some(PlanError::WallTooShort.to_string());
            }
            _ => {
                self.draft.push(point);
                self.message = None;
            }
        }
    }

    /// Joins the last corner to the first and adds the room. If the shape is not
    /// valid, the drawing is kept so it can be corrected.
    pub fn close_room(&mut self) {
        match PlanRoom::new(self.free_room_name(), self.draft.clone()) {
            Ok(room) => {
                self.edit(|plan| {
                    plan.add_room(room);
                    Ok(())
                });
                self.draft.clear();
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// The first name "Room N" that is not used yet.
    fn free_room_name(&self) -> String {
        let mut number = self.plan.rooms().len() + 1;
        loop {
            let name = format!("Room {number}");
            if self.plan.rooms().iter().all(|room| room.name() != name) {
                return name;
            }
            number += 1;
        }
    }

    /// Where a door or window would be put if the mouse were clicked at `raw`.
    /// `None` if no wall is close enough.
    pub fn placement(
        &self,
        kind: OpeningKind,
        raw: Point,
        tolerance: f64,
        input: OpeningInput,
    ) -> Option<Placement> {
        let hit = self.plan.nearest_wall(raw, tolerance * 2.0)?;
        let wall = self.plan.rooms()[hit.room].wall(hit.wall)?;
        Some(Placement {
            room: hit.room,
            opening: Opening {
                kind,
                wall: hit.wall,
                offset_mm: offset_on_wall(
                    wall.length(),
                    hit.along_mm,
                    input.width,
                    input.from_corner,
                ),
                width_mm: input.width,
                flip_hinge: false,
                opens_out: false,
            },
        })
    }

    fn place_opening(
        &mut self,
        kind: OpeningKind,
        raw: Point,
        tolerance: f64,
        input: OpeningInput,
    ) {
        match self.placement(kind, raw, tolerance, input) {
            Some(Placement { room, opening }) => {
                self.edit(|plan| plan.add_opening(room, opening));
            }
            None => self.message = Some(String::from("Click on a wall.")),
        }
    }

    /// What the move tool would pick up at `point`. Corners come first, then
    /// doors and windows, then walls.
    pub fn handle_at(&self, point: Point, tolerance: f64) -> Option<Handle> {
        let rooms = || self.plan.rooms().iter().enumerate();

        let corner = rooms()
            .flat_map(|(room, r)| {
                r.corners()
                    .iter()
                    .enumerate()
                    .map(move |(corner, &at)| (at.distance(point), room, corner))
            })
            .filter(|(distance, ..)| *distance <= tolerance)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, room, corner)) = corner {
            return Some(Handle::Corner { room, corner });
        }

        for (room, r) in rooms() {
            for (index, opening) in r.openings().iter().enumerate() {
                let Some(wall) = r.wall(opening.wall) else {
                    continue;
                };
                let from = wall.point_at(opening.offset_mm);
                let to = wall.point_at(opening.offset_mm + opening.width_mm);
                if distance_to_segment(point, from, to) <= tolerance {
                    return Some(Handle::Opening { room, index });
                }
            }
        }

        let hit = self.plan.nearest_wall(point, tolerance)?;
        Some(Handle::Wall {
            room: hit.room,
            wall: hit.wall,
        })
    }

    /// The thing being dragged right now.
    pub fn dragging(&self) -> Option<Handle> {
        self.drag.as_ref().map(|drag| drag.handle)
    }

    /// Picks up whatever is at `point`.
    pub fn begin_drag(&mut self, point: Point, tolerance: f64) {
        self.message = None;
        self.drag = self.handle_at(point, tolerance).map(|handle| Drag {
            handle,
            grabbed_at: point,
            before: self.plan.clone(),
        });
    }

    /// Follows the mouse. A move that is not possible shows a message and keeps
    /// the last position that was.
    pub fn drag_to(&mut self, point: Point, tolerance: f64, free: bool) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let mut plan = drag.before.clone();
        let result = match drag.handle {
            Handle::Corner { room, corner } => {
                // Every other corner can attract the dragged one.
                let others: Vec<Point> = drag
                    .before
                    .rooms()
                    .iter()
                    .enumerate()
                    .flat_map(|(r, other)| {
                        other
                            .corners()
                            .iter()
                            .enumerate()
                            .filter(move |&(c, _)| (r, c) != (room, corner))
                            .map(|(_, &p)| p)
                    })
                    .collect();
                plan.move_corner(room, corner, snap(point, &[], &others, tolerance, free))
            }
            Handle::Wall { room, wall } => {
                let Some(line) = drag.before.rooms()[room].wall(wall) else {
                    return;
                };
                // Only the part of the mouse movement across the wall counts.
                let normal = line.normal();
                let across = (point.x - drag.grabbed_at.x) * normal.x
                    + (point.y - drag.grabbed_at.y) * normal.y;
                let step = if free { 1.0 } else { 10.0 };
                plan.move_wall(room, wall, (across / step).round() * step)
            }
            Handle::Opening { room, index } => {
                let old = drag.before.rooms()[room].openings()[index];
                // Away from all walls, the door stays where it last was.
                let Some(hit) = drag.before.nearest_wall(point, tolerance * 4.0) else {
                    return;
                };
                let Some(wall) = drag.before.rooms()[hit.room].wall(hit.wall) else {
                    return;
                };
                let moved = Opening {
                    wall: hit.wall,
                    offset_mm: offset_on_wall(wall.length(), hit.along_mm, old.width_mm, None),
                    ..old
                };
                plan.move_opening(room, index, hit.room, moved)
            }
        };
        match result {
            Ok(()) => {
                self.plan = plan;
                self.message = None;
            }
            Err(error) => self.message = Some(error.to_string()),
        }
    }

    /// Lets go. The whole drag becomes one step for undo.
    pub fn end_drag(&mut self) {
        if let Some(drag) = self.drag.take()
            && drag.before != self.plan
        {
            self.past.push(drag.before);
            self.future.clear();
        }
    }

    /// Throws away the room being drawn.
    pub fn cancel_draft(&mut self) {
        self.draft.clear();
        self.message = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.draft.is_empty() || !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        self.draft.is_empty() && !self.future.is_empty()
    }

    /// While drawing, removes the last corner. Otherwise reverts the last change.
    pub fn undo(&mut self) {
        self.message = None;
        if self.draft.pop().is_some() {
            return;
        }
        if let Some(earlier) = self.past.pop() {
            self.future.push(std::mem::replace(&mut self.plan, earlier));
        }
    }

    /// Repeats the change that was just undone.
    pub fn redo(&mut self) {
        if !self.can_redo() {
            return;
        }
        if let Some(later) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.plan, later));
            self.message = None;
        }
    }
}

// Tests are in `state/tests.rs`.
#[cfg(test)]
mod tests;
