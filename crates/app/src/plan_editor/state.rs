//! What the editor does, without any browser code.
//!
//! The screen only forwards clicks and typed values to [`EditorState`] and then
//! draws it. That way every behaviour can be tested with `cargo test`.

use floor_core::{MIN_WALL_MM, Opening, OpeningKind, Plan, PlanError, PlanRoom, Point};

use super::snap::{polar, snap};

/// What a click on the plan does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Draw the walls of a new room.
    Draw,
    /// Put a door or window into a wall.
    Opening(OpeningKind),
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
        }
    }
}

impl EditorState {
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

    /// A click on the plan at `raw`. `opening_width` is used by the door and
    /// window tools.
    pub fn click(&mut self, raw: Point, tolerance: f64, free: bool, opening_width: f64) {
        match self.tool {
            Tool::Draw => {
                let point = snap(raw, &self.draft, &self.corners(), tolerance, free);
                if self.draft.len() >= 3 && point == self.draft[0] {
                    self.close_room();
                } else {
                    self.add_corner(point);
                }
            }
            Tool::Opening(kind) => self.place_opening(kind, raw, tolerance, opening_width),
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

    /// Centres a door or window on the clicked part of a wall, moved if needed
    /// so that it stays on the wall.
    fn place_opening(&mut self, kind: OpeningKind, raw: Point, tolerance: f64, width: f64) {
        let Some(hit) = self.plan.nearest_wall(raw, tolerance * 2.0) else {
            self.message = Some(String::from("Click on a wall."));
            return;
        };
        let Some(wall) = self.plan.rooms()[hit.room].wall(hit.wall) else {
            return;
        };
        // The distance from the corner is rounded to 10 mm.
        let wanted = ((hit.along_mm - width / 2.0) / 10.0).round() * 10.0;
        let offset_mm = wanted.min(wall.length() - width).max(0.0);
        let opening = Opening {
            kind,
            wall: hit.wall,
            offset_mm,
            width_mm: width,
        };
        self.edit(|plan| plan.add_opening(hit.room, opening));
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
