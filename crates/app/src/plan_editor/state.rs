//! What the editor does, without any browser code.
//!
//! The screen only forwards clicks and typed values to [`EditorState`] and then
//! draws it. That way every behaviour can be tested with `cargo test`.

use floor_core::{
    Background, DEFAULT_THICKNESS_MM, ExistingFloor, Floor, InnerWall, MIN_WALL_MM, Opening,
    OpeningKind, Plan, PlanError, PlanPart, Point, Settings, WallRef, distance_to_segment,
    lay_existing, regions,
};

use super::picture;
use super::snap::{align_shift, directions_of, polar, round_angle, snap, snap_with};

/// What a click on the plan does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Select objects and drag them.
    Select,
    /// Draw the outline of the plan; once it exists, a click on one of its walls
    /// adds a corner there.
    Outline,
    /// Draw an inner wall.
    Wall,
    /// Put a door or window into a wall.
    Opening(OpeningKind),
    /// Mark panels of the existing floor as broken, or whole again.
    Broken,
}

/// Something that can be selected, listed in the object list and edited in the
/// properties.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// The whole outline.
    Outline,
    /// One corner of the outline.
    Corner(usize),
    /// A wall of the outline, or an inner wall.
    Wall(WallRef),
    /// A door or window.
    Opening(usize),
    /// A region enclosed by walls.
    Region(usize),
    /// A floor: panels laid over some regions.
    Floor(usize),
    /// A floor that is laid today.
    Existing(usize),
    /// The picture under the plan.
    Background,
}

/// The two ends of an inner wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// Something that the select tool picks up with the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    Corner(usize),
    InnerEnd(usize, End),
    Opening(usize),
    Wall(WallRef),
    /// The whole picture under the plan.
    Picture,
    /// One corner of the picture (see `picture::corners`).
    PictureCorner(usize),
}

impl Handle {
    /// What is selected while this is dragged.
    fn item(self) -> Item {
        match self {
            Self::Corner(corner) => Item::Corner(corner),
            Self::InnerEnd(wall, _) => Item::Wall(WallRef::Inner(wall)),
            Self::Opening(opening) => Item::Opening(opening),
            Self::Wall(wall) => Item::Wall(wall),
            Self::Picture | Self::PictureCorner(_) => Item::Background,
        }
    }
}

/// Typed settings of the drawing tools.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolInput {
    /// Width of a new door or window.
    pub opening_width: f64,
    /// Fixed distance to the closest corner. `None` follows the mouse.
    pub from_corner: Option<f64>,
    /// Thickness of a new inner wall.
    pub thickness: f64,
    /// A new window has two sashes.
    pub double: bool,
    /// Precise placement (the Shift key): rounds to a millimetre, not to ten.
    pub precise: bool,
}

impl Default for ToolInput {
    fn default() -> Self {
        Self {
            opening_width: 900.0,
            from_corner: None,
            thickness: DEFAULT_THICKNESS_MM,
            double: false,
            precise: false,
        }
    }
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
    /// The picture before dragging, for the same reason.
    before_picture: Option<Background>,
}

/// Where an opening of `width` goes when the mouse is `along` millimetres from
/// the start of a wall. Returns the distance from the start of the wall.
///
/// The distance to the **closer** end is the one that is rounded to `step`, or set
/// to `from_corner`.
pub(super) fn offset_on_wall(
    wall_length: f64,
    along: f64,
    width: f64,
    from_corner: Option<f64>,
    step: f64,
) -> f64 {
    let free = (wall_length - width).max(0.0);
    let near_start = along <= wall_length / 2.0;
    let wanted = along - width / 2.0;
    let from_near = if near_start { wanted } else { free - wanted };
    let from_near = from_corner
        .unwrap_or_else(|| (from_near / step).round() * step)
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
    /// Points of the outline being drawn, or the start of an inner wall.
    pub draft: Vec<Point>,
    pub tool: Tool,
    /// What is shown in the properties.
    pub selection: Option<Item>,
    /// Explains why the last action was refused.
    pub message: Option<String>,
    /// The picture under the plan. It has no undo.
    pub background: Option<Background>,
    /// Doors and windows (by number) that are hidden on the plan design tab. This
    /// only changes what is drawn; the calculation still counts them.
    pub hidden_openings: std::collections::BTreeSet<usize>,
    /// Whether walls, corners, doors, windows and the picture can be picked up and
    /// deleted. Only the plan design tab allows it; the other tabs only select
    /// regions and floors.
    pub geometry_editable: bool,
    /// The part of the plan the current tab edits. Undo and redo only act on the
    /// steps made on the same tab, so what is undone is always in view.
    pub scope: PlanPart,
    /// Earlier plans, newest last.
    past: Vec<Step>,
    /// Undone plans, for redo.
    future: Vec<Step>,
    drag: Option<Drag>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            plan: Plan::default(),
            draft: Vec::new(),
            tool: Tool::Select,
            selection: None,
            message: None,
            background: None,
            hidden_openings: std::collections::BTreeSet::new(),
            geometry_editable: true,
            scope: PlanPart::Design,
            past: Vec::new(),
            future: Vec::new(),
            drag: None,
        }
    }
}

/// One step of the history. For the past it holds the plan before the step, for the
/// future the plan after it.
#[derive(Debug, Clone)]
struct Step {
    /// The tab that made the step; `None` for a whole new plan, such as an opened
    /// file, which is undone from the design tab.
    part: Option<PlanPart>,
    plan: Plan,
}

impl Step {
    fn belongs_to(&self, scope: PlanPart) -> bool {
        self.part == Some(scope) || (self.part.is_none() && scope == PlanPart::Design)
    }

    /// The plan with this step applied to `current`.
    fn applied_to(&self, current: &Plan) -> Result<Plan, PlanError> {
        match self.part {
            None => Ok(self.plan.clone()),
            Some(part) => current.with_part_of(&self.plan, part),
        }
    }
}

impl EditorState {
    /// An editor showing a loaded plan, with nothing to undo. A plan without an
    /// outline starts with the outline tool.
    pub fn with_plan(plan: Plan) -> Self {
        let tool = if plan.outline().is_empty() {
            Tool::Outline
        } else {
            Tool::Select
        };
        Self {
            plan,
            tool,
            ..Self::default()
        }
    }

    /// Shows another plan, for example an opened file. This can be undone.
    pub fn replace_plan(&mut self, plan: Plan) {
        self.drag = None;
        self.draft.clear();
        self.selection = None;
        self.record(None, |current| {
            *current = plan;
            Ok(())
        });
    }

    /// Everything that attracts the mouse: corners of the outline and ends of
    /// inner walls.
    pub fn snap_points(&self) -> Vec<Point> {
        let walls = self.plan.inner_walls();
        self.plan
            .outline()
            .iter()
            .copied()
            .chain(walls.iter().flat_map(|wall| [wall.start, wall.end]))
            .collect()
    }

    /// Every change to the plan goes through here, so it can be undone.
    ///
    /// Returns `true` if the change was accepted.
    pub fn edit(&mut self, change: impl FnOnce(&mut Plan) -> Result<(), PlanError>) -> bool {
        self.record(Some(self.scope), change)
    }

    fn record(
        &mut self,
        part: Option<PlanPart>,
        change: impl FnOnce(&mut Plan) -> Result<(), PlanError>,
    ) -> bool {
        let before = self.plan.clone();
        match change(&mut self.plan) {
            Ok(()) => {
                if self.plan.openings().len() != before.openings().len() {
                    // Numbers shifted, so what was hidden is shown again.
                    self.hidden_openings.clear();
                }
                if self.plan != before {
                    self.past.push(Step { part, plan: before });
                    // A new change on this tab ends its redo; other tabs keep theirs.
                    self.future.retain(|step| match part {
                        Some(part) => !step.belongs_to(part),
                        None => false,
                    });
                }
                self.message = None;
                self.keep_selection_valid();
                true
            }
            Err(error) => {
                self.message = Some(error.to_string());
                false
            }
        }
    }

    /// Forgets a selection that no longer exists.
    fn keep_selection_valid(&mut self) {
        let plan = &self.plan;
        let exists = match self.selection {
            None => true,
            Some(Item::Outline) => !plan.outline().is_empty(),
            Some(Item::Corner(corner)) => corner < plan.outline().len(),
            Some(Item::Wall(wall)) => plan.wall(wall).is_some(),
            Some(Item::Opening(opening)) => opening < plan.openings().len(),
            Some(Item::Region(region)) => region < regions(plan).len(),
            Some(Item::Floor(floor)) => floor < plan.floors().len(),
            Some(Item::Existing(floor)) => floor < plan.existing().len(),
            Some(Item::Background) => self.background.is_some(),
        };
        if !exists {
            self.selection = None;
        }
    }

    /// Chooses a tool. The outline tool is only available while there is no
    /// outline.
    pub fn set_tool(&mut self, tool: Tool) {
        self.message = None;
        if matches!(tool, Tool::Wall | Tool::Opening(_)) && self.plan.outline().is_empty() {
            self.message = Some(PlanError::NoOutline.to_string());
            return;
        }
        if tool == Tool::Broken && self.plan.existing().is_empty() {
            self.message = Some(String::from(
                "There is no existing floor yet. Add one in the object list first.",
            ));
            return;
        }
        self.tool = tool;
        self.draft.clear();
    }

    /// Selects something from the object list.
    pub fn select(&mut self, item: Option<Item>) {
        self.selection = item;
        self.keep_selection_valid();
    }

    // ----- clicking -----

    /// A click on the plan at `raw` with a drawing tool. The select tool starts
    /// with [`Self::begin_drag`] instead.
    pub fn click(&mut self, raw: Point, tolerance: f64, free: bool, input: ToolInput) {
        match self.tool {
            // Marking needs the settings, see `mark_broken`.
            Tool::Select | Tool::Broken => {}
            // With an outline, a click on one of its walls adds a corner.
            Tool::Outline if !self.plan.outline().is_empty() => {
                self.click_add_point(raw, tolerance, input.precise);
            }
            Tool::Outline => {
                let directions = directions_of(&self.draft);
                let point = snap_with(raw, &self.draft, &[], &directions, tolerance, free);
                if self.draft.len() >= 3 && point == self.draft[0] {
                    self.close_outline();
                } else {
                    self.add_corner(point);
                }
            }
            Tool::Wall => self.click_wall(raw, tolerance, free, input),
            Tool::Opening(kind) => self.place_opening(kind, raw, tolerance, input),
        }
    }

    /// Where the wall tool puts a point: on an existing corner or wall end, else
    /// on a wall, else on the grid at a friendly angle.
    pub fn wall_point(&self, raw: Point, tolerance: f64, free: bool) -> Point {
        if free {
            return Point::new(raw.x.round(), raw.y.round());
        }
        let nearest_end = self
            .snap_points()
            .into_iter()
            .filter(|p| p.distance(raw) <= tolerance)
            .min_by(|a, b| a.distance(raw).total_cmp(&b.distance(raw)));
        if let Some(end) = nearest_end {
            return end;
        }
        // Near the foot of a right angle onto a wall: the wall ends square to it.
        if let Some(&last) = self.draft.last()
            && let Some(foot) = self.right_angle_foot(last, raw, tolerance)
        {
            return foot;
        }
        if let Some(hit) = self.plan.nearest_wall(raw, tolerance)
            && let Some(wall) = self.plan.wall(hit.host)
        {
            return wall.point_at(hit.along_mm).tidy();
        }
        // Walls that are there, and the drawing so far, give directions to line up with.
        let mut directions: Vec<f64> = self
            .plan
            .walls()
            .map(|(_, wall)| wall.angle_deg())
            .collect();
        directions.extend(directions_of(&self.draft));
        snap_with(
            raw,
            &self.draft,
            &self.snap_points(),
            &directions,
            tolerance,
            false,
        )
    }

    /// Where a wall from `from` meets a wall of the plan at a right angle, if that
    /// is within `tolerance` of `raw` (the nearest such place).
    fn right_angle_foot(&self, from: Point, raw: Point, tolerance: f64) -> Option<Point> {
        self.plan
            .walls()
            .filter_map(|(_, wall)| {
                let (dx, dy) = (wall.end.x - wall.start.x, wall.end.y - wall.start.y);
                let length_squared = dx * dx + dy * dy;
                if length_squared == 0.0 {
                    return None;
                }
                let along =
                    ((from.x - wall.start.x) * dx + (from.y - wall.start.y) * dy) / length_squared;
                // The foot must lie on the wall itself.
                if !(0.0..=1.0).contains(&along) {
                    return None;
                }
                let foot = Point::new(wall.start.x + dx * along, wall.start.y + dy * along).tidy();
                (foot != from && foot.distance(raw) <= tolerance).then_some(foot)
            })
            .min_by(|a, b| a.distance(raw).total_cmp(&b.distance(raw)))
    }

    /// What the drawing tools line up with: the corners and wall ends, and the
    /// points drawn so far.
    pub fn anchors(&self) -> Vec<Point> {
        let mut anchors = self.snap_points();
        anchors.extend(self.draft.iter().copied());
        anchors
    }

    fn click_wall(&mut self, raw: Point, tolerance: f64, free: bool, input: ToolInput) {
        let point = self.wall_point(raw, tolerance, free);
        let Some(&start) = self.draft.first() else {
            self.draft.push(point);
            self.message = None;
            return;
        };
        let wall = InnerWall {
            start,
            end: point,
            thickness_mm: input.thickness,
        };
        let mut created = None;
        if self.edit(|plan| {
            created = Some(plan.add_inner_wall(wall)?);
            Ok(())
        }) {
            self.draft.clear();
            self.selection = created.map(|index| Item::Wall(WallRef::Inner(index)));
        }
    }

    fn click_add_point(&mut self, raw: Point, tolerance: f64, precise: bool) {
        let hit = self
            .plan
            .nearest_wall(raw, tolerance * 2.0)
            .and_then(|hit| match hit.host {
                WallRef::Outline(wall) => Some((wall, hit.along_mm)),
                WallRef::Inner(_) => None,
            });
        let Some((wall, along)) = hit else {
            self.message = Some(String::from("Click on a wall of the outline."));
            return;
        };
        let step = if precise { 1.0 } else { 10.0 };
        let along = (along / step).round() * step;
        let mut added = None;
        if self.edit(|plan| {
            added = Some(plan.insert_corner(wall, along)?);
            Ok(())
        }) {
            self.selection = added.map(Item::Corner);
        }
    }

    // ----- drawing the outline with typed values -----

    /// Adds a wall of the outline by typing its length and direction. Without a
    /// starting point, drawing begins at (0, 0).
    pub fn add_wall(&mut self, length: f64, degrees: f64) {
        if !length.is_finite() || length < MIN_WALL_MM || !degrees.is_finite() {
            self.message = Some(PlanError::WallTooShort.to_string());
            return;
        }
        if self.draft.is_empty() {
            self.draft.push(Point::new(0.0, 0.0));
        }
        let last = self.draft[self.draft.len() - 1];
        let next = polar(last, length, round_angle(degrees));
        // A wall that returns to the start (within 1 mm) closes the outline.
        if self.draft.len() >= 3 && next.distance(self.draft[0]) <= 1.0 {
            self.close_outline();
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

    /// Joins the last corner to the first and creates the outline. If the shape
    /// is not valid, the drawing is kept so it can be corrected.
    pub fn close_outline(&mut self) {
        let corners = self.draft.clone();
        if self.edit(|plan| plan.create_outline(corners)) {
            self.draft.clear();
            self.tool = Tool::Select;
            self.selection = Some(Item::Outline);
        }
    }

    // ----- doors and windows -----

    /// Where a door or window would be put if the mouse were clicked at `raw`.
    /// `None` if no wall is close enough.
    pub fn placement(
        &self,
        kind: OpeningKind,
        raw: Point,
        tolerance: f64,
        input: ToolInput,
    ) -> Option<Opening> {
        let hit = self.plan.nearest_wall(raw, tolerance * 2.0)?;
        let wall = self.plan.wall(hit.host)?;
        Some(Opening {
            kind,
            host: hit.host,
            offset_mm: offset_on_wall(
                wall.length(),
                hit.along_mm,
                input.opening_width,
                input.from_corner,
                if input.precise { 1.0 } else { 10.0 },
            ),
            width_mm: input.opening_width,
            flip_hinge: false,
            opens_out: false,
            double: kind == OpeningKind::Window && input.double,
        })
    }

    fn place_opening(&mut self, kind: OpeningKind, raw: Point, tolerance: f64, input: ToolInput) {
        let Some(opening) = self.placement(kind, raw, tolerance, input) else {
            self.message = Some(String::from("Click on a wall."));
            return;
        };
        let mut added = None;
        if self.edit(|plan| {
            added = Some(plan.add_opening(opening)?);
            Ok(())
        }) {
            // A door or window is placed once; its properties show right away.
            self.selection = added.map(Item::Opening);
            self.tool = Tool::Select;
        }
    }

    // ----- selecting and dragging -----

    /// What the select tool would pick up at `point`. Corners come first, then
    /// ends of inner walls, then doors and windows, then walls.
    pub fn handle_at(&self, point: Point, tolerance: f64) -> Option<Handle> {
        if !self.geometry_editable {
            return None;
        }
        let near = |p: Point| p.distance(point) <= tolerance;

        // The grips of a selected picture come first.
        if self.selection == Some(Item::Background)
            && let Some(picture) = &self.background
            && let Some(grip) = picture::corners(picture).iter().position(|&c| near(c))
        {
            return Some(Handle::PictureCorner(grip));
        }

        let corner = self
            .plan
            .outline()
            .iter()
            .enumerate()
            .filter(|&(_, &p)| near(p))
            .min_by(|a, b| a.1.distance(point).total_cmp(&b.1.distance(point)));
        if let Some((index, _)) = corner {
            return Some(Handle::Corner(index));
        }

        for (index, wall) in self.plan.inner_walls().iter().enumerate() {
            if near(wall.start) {
                return Some(Handle::InnerEnd(index, End::Start));
            }
            if near(wall.end) {
                return Some(Handle::InnerEnd(index, End::End));
            }
        }

        for (index, opening) in self.plan.openings().iter().enumerate() {
            let Some(wall) = self.plan.wall(opening.host) else {
                continue;
            };
            if self.hidden_openings.contains(&index) {
                continue;
            }
            let from = wall.point_at(opening.offset_mm);
            let to = wall.point_at(opening.offset_mm + opening.width_mm);
            if distance_to_segment(point, from, to) <= tolerance {
                return Some(Handle::Opening(index));
            }
        }

        if let Some(hit) = self.plan.nearest_wall(point, tolerance) {
            return Some(Handle::Wall(hit.host));
        }

        // The picture is behind everything. Inside a region a click selects the
        // region, unless the picture is already selected.
        let picture = self
            .background
            .as_ref()
            .filter(|b| self.geometry_editable && b.visible)?;
        let picked = self.selection == Some(Item::Background)
            || !regions(&self.plan).iter().any(|r| r.contains(point));
        (picked && picture::contains(picture, point)).then_some(Handle::Picture)
    }

    /// Shows or hides a door or window on the plan design tab.
    pub fn toggle_opening_hidden(&mut self, index: usize) {
        if !self.hidden_openings.remove(&index) {
            self.hidden_openings.insert(index);
        }
        if self.selection == Some(Item::Opening(index)) {
            self.selection = None;
        }
    }

    /// The thing being dragged right now.
    pub fn dragging(&self) -> Option<Handle> {
        self.drag.as_ref().map(|drag| drag.handle)
    }

    /// Picks up and selects whatever is at `point`. On empty space, selects the
    /// region there, or nothing.
    pub fn begin_drag(&mut self, point: Point, tolerance: f64) {
        self.message = None;
        self.drag = self.handle_at(point, tolerance).map(|handle| Drag {
            handle,
            grabbed_at: point,
            before: self.plan.clone(),
            before_picture: self.background.clone(),
        });
        self.selection = match &self.drag {
            Some(drag) => Some(drag.handle.item()),
            None => regions(&self.plan)
                .iter()
                .position(|region| region.contains(point))
                .map(Item::Region),
        };
    }

    /// Follows the mouse. A move that is not possible shows a message and keeps
    /// the last position that was.
    pub fn drag_to(&mut self, point: Point, tolerance: f64, free: bool) {
        let Some(drag) = self.drag.clone() else {
            return;
        };
        let mut plan = drag.before.clone();
        if let (Some(before), true) = (
            &drag.before_picture,
            matches!(drag.handle, Handle::Picture | Handle::PictureCorner(_)),
        ) {
            let step = if free { 1.0 } else { 10.0 };
            let round = |value: f64| (value / step).round() * step;
            self.background = Some(match drag.handle {
                Handle::PictureCorner(corner) => {
                    let mut resized = picture::resized(before, corner, point);
                    resized.width_mm = round(resized.width_mm).max(step);
                    resized.x_mm = round(resized.x_mm);
                    resized.y_mm = round(resized.y_mm);
                    resized
                }
                _ => picture::moved(
                    before,
                    round(point.x - drag.grabbed_at.x),
                    round(point.y - drag.grabbed_at.y),
                ),
            });
            return;
        }
        let result = match drag.handle {
            Handle::Corner(corner) => {
                // Every other corner can attract the dragged one.
                let mut others = self.snap_points_of(&drag.before);
                if let Some(at) = others
                    .iter()
                    .position(|&p| p == drag.before.outline()[corner])
                {
                    others.remove(at);
                }
                plan.move_corner(corner, snap(point, &[], &others, tolerance, free))
            }
            Handle::InnerEnd(index, end) => {
                let wall = drag.before.inner_walls()[index];
                let moved = self.wall_point_in(&drag.before, point, tolerance, free);
                let changed = match end {
                    End::Start => InnerWall {
                        start: moved,
                        ..wall
                    },
                    End::End => InnerWall { end: moved, ..wall },
                };
                plan.set_inner_wall(index, changed)
            }
            Handle::Wall(WallRef::Outline(wall)) => {
                let Some(line) = drag.before.wall(WallRef::Outline(wall)) else {
                    return;
                };
                // Only the part of the mouse movement across the wall counts.
                let normal = line.normal();
                let across = (point.x - drag.grabbed_at.x) * normal.x
                    + (point.y - drag.grabbed_at.y) * normal.y;
                let step = if free { 1.0 } else { 10.0 };
                plan.move_outline_wall(wall, (across / step).round() * step)
            }
            Handle::Wall(WallRef::Inner(index)) => {
                let wall = drag.before.inner_walls()[index];
                let step = if free { 1.0 } else { 10.0 };
                let snapped = |value: f64| (value / step).round() * step;
                let (mut dx, mut dy) = (
                    snapped(point.x - drag.grabbed_at.x),
                    snapped(point.y - drag.grabbed_at.y),
                );
                if !free {
                    // The ends line up with other corners and wall ends, if close.
                    let others: Vec<Point> = self
                        .snap_points_of(&drag.before)
                        .into_iter()
                        .filter(|&p| p != wall.start && p != wall.end)
                        .collect();
                    let moved = [
                        Point::new(wall.start.x + dx, wall.start.y + dy),
                        Point::new(wall.end.x + dx, wall.end.y + dy),
                    ];
                    let (ax, ay) = align_shift(&moved, &others, tolerance);
                    dx += ax;
                    dy += ay;
                }
                let shift = |p: Point| Point::new(p.x + dx, p.y + dy);
                plan.set_inner_wall(
                    index,
                    InnerWall {
                        start: shift(wall.start),
                        end: shift(wall.end),
                        ..wall
                    },
                )
            }
            Handle::Picture | Handle::PictureCorner(_) => return,
            Handle::Opening(index) => {
                let old = drag.before.openings()[index];
                // Away from all walls, the door stays where it last was.
                let Some(hit) = drag.before.nearest_wall(point, tolerance * 4.0) else {
                    return;
                };
                let Some(wall) = drag.before.wall(hit.host) else {
                    return;
                };
                let moved = Opening {
                    host: hit.host,
                    offset_mm: offset_on_wall(
                        wall.length(),
                        hit.along_mm,
                        old.width_mm,
                        None,
                        if free { 1.0 } else { 10.0 },
                    ),
                    ..old
                };
                plan.set_opening(index, moved)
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

    /// The corners and wall ends of any plan.
    fn snap_points_of(&self, plan: &Plan) -> Vec<Point> {
        plan.outline()
            .iter()
            .copied()
            .chain(
                plan.inner_walls()
                    .iter()
                    .flat_map(|wall| [wall.start, wall.end]),
            )
            .collect()
    }

    /// [`Self::wall_point`] for another plan.
    fn wall_point_in(&self, plan: &Plan, raw: Point, tolerance: f64, free: bool) -> Point {
        let other = EditorState {
            plan: plan.clone(),
            ..EditorState::default()
        };
        other.wall_point(raw, tolerance, free)
    }

    /// Lets go. The whole drag becomes one step for undo.
    pub fn end_drag(&mut self) {
        if let Some(drag) = self.drag.take()
            && drag.before != self.plan
        {
            let scope = self.scope;
            self.past.push(Step {
                part: Some(scope),
                plan: drag.before,
            });
            self.future.retain(|step| !step.belongs_to(scope));
        }
    }

    // ----- cancelling and deleting -----

    /// The right mouse button and the Escape key: cancels what is going on.
    ///
    /// 1. A drawing that has begun is thrown away.
    /// 2. Otherwise a drawing tool is put away and the select tool comes back.
    /// 3. Otherwise the selection is cleared.
    pub fn cancel(&mut self) {
        self.message = None;
        if !self.draft.is_empty() {
            self.draft.clear();
        } else if self.tool != Tool::Select {
            self.tool = Tool::Select;
        } else {
            self.selection = None;
        }
    }

    /// Throws away the drawing that has begun.
    pub fn cancel_draft(&mut self) {
        self.draft.clear();
        self.message = None;
    }

    /// Deletes what is selected, if it can be deleted.
    pub fn delete_selected(&mut self) {
        let geometry = matches!(
            self.selection,
            Some(
                Item::Outline
                    | Item::Corner(_)
                    | Item::Wall(_)
                    | Item::Opening(_)
                    | Item::Background
            )
        );
        if geometry && !self.geometry_editable {
            return;
        }
        match self.selection {
            Some(Item::Corner(corner)) => {
                self.edit(|plan| plan.remove_corner(corner));
            }
            Some(Item::Wall(WallRef::Inner(wall))) => {
                self.edit(|plan| plan.remove_inner_wall(wall));
            }
            Some(Item::Opening(opening)) => {
                self.edit(|plan| plan.remove_opening(opening));
            }
            Some(Item::Outline) => {
                self.edit(|plan| {
                    plan.remove_outline();
                    Ok(())
                });
                self.tool = Tool::Outline;
            }
            Some(Item::Wall(WallRef::Outline(_))) => {
                self.message = Some(String::from(
                    "An outside wall cannot be deleted. Remove one of its corners instead.",
                ));
            }
            Some(Item::Floor(floor)) => {
                self.edit(|plan| plan.remove_floor(floor));
            }
            Some(Item::Existing(floor)) => {
                self.edit(|plan| plan.remove_existing(floor));
            }
            Some(Item::Background) => {
                self.background = None;
                self.selection = None;
            }
            Some(Item::Region(_)) | None => {}
        }
    }

    // ----- existing floors -----

    /// A new existing floor. It starts with the panels and pattern of the last one,
    /// or of the last planned floor.
    pub fn new_existing(plan: &Plan) -> ExistingFloor {
        let mut number = plan.existing().len() + 1;
        let name = loop {
            let name = format!("Existing {number}");
            if plan.existing().iter().all(|floor| floor.name != name) {
                break name;
            }
            number += 1;
        };
        let mut floor = ExistingFloor::new(name);
        if let Some(last) = plan.existing().last() {
            floor.product = last.product;
            floor.pattern = last.pattern.clone();
        } else if let Some(last) = plan.floors().last() {
            floor.product = last.product;
            floor.pattern = last.pattern.clone();
        }
        floor
    }

    /// Adds an existing floor over all regions that have none, and selects it.
    pub fn add_existing(&mut self) {
        let floor = Self::new_existing(&self.plan);
        let mut added = None;
        if self.edit(|plan| {
            let index = plan.add_existing(floor)?;
            let free: Vec<usize> = regions(plan)
                .iter()
                .enumerate()
                .filter(|(_, region)| plan.existing_covering(region).is_none())
                .map(|(number, _)| number)
                .collect();
            for region in free {
                plan.assign_existing_region(region, Some(index))?;
            }
            added = Some(index);
            Ok(())
        }) {
            self.selection = added.map(Item::Existing);
        }
    }

    /// With the broken-panel tool: a click on an existing panel marks it as broken,
    /// or as whole again.
    pub fn mark_broken(&mut self, point: Point, settings: &Settings) {
        let found = regions(&self.plan);
        let layouts = match lay_existing(self.plan.existing(), &found, settings) {
            Ok(layouts) => layouts,
            Err(error) => {
                self.message = Some(error.to_string());
                return;
            }
        };
        let hit = layouts
            .iter()
            .find_map(|layout| Some((layout.floor, layout.panel_at(point)?)));
        match hit {
            Some((floor, panel)) => {
                self.edit(|plan| plan.toggle_broken(floor, panel));
            }
            None => self.message = Some(String::from("Click on a panel of an existing floor.")),
        }
    }

    // ----- floors -----

    /// A new floor. It starts with the panels and pattern of the last floor, since
    /// most plans use one product, and with the starting ones otherwise.
    pub fn new_floor(plan: &Plan) -> Floor {
        let mut floor = Floor::new(Self::free_floor_name(plan));
        if let Some(last) = plan.floors().last() {
            floor.product = last.product;
            floor.pattern = last.pattern.clone();
        }
        floor
    }

    /// The first name "Floor N" that no floor has yet.
    pub fn free_floor_name(plan: &Plan) -> String {
        let mut number = plan.floors().len() + 1;
        loop {
            let name = format!("Floor {number}");
            if plan.floors().iter().all(|floor| floor.name != name) {
                return name;
            }
            number += 1;
        }
    }

    /// Adds a floor over all regions that have no floor, and selects it.
    pub fn add_floor(&mut self) {
        let floor = Self::new_floor(&self.plan);
        let mut added = None;
        if self.edit(|plan| {
            let index = plan.add_floor(floor)?;
            let free: Vec<usize> = regions(plan)
                .iter()
                .enumerate()
                .filter(|(_, region)| plan.floor_covering(region).is_none())
                .map(|(number, _)| number)
                .collect();
            for region in free {
                plan.assign_region(region, Some(index))?;
            }
            added = Some(index);
            Ok(())
        }) {
            self.selection = added.map(Item::Floor);
        }
    }

    // ----- history -----

    pub fn can_undo(&self) -> bool {
        (self.scope == PlanPart::Design && !self.draft.is_empty())
            || self.past.iter().any(|step| step.belongs_to(self.scope))
    }

    pub fn can_redo(&self) -> bool {
        self.draft.is_empty() && self.future.iter().any(|step| step.belongs_to(self.scope))
    }

    /// While drawing, removes the last point. Otherwise reverts the last change made
    /// on this tab.
    pub fn undo(&mut self) {
        self.message = None;
        if self.draft.pop().is_some() {
            return;
        }
        let Some(at) = self.past.iter().rposition(|s| s.belongs_to(self.scope)) else {
            return;
        };
        let step = self.past.remove(at);
        match step.applied_to(&self.plan) {
            Ok(earlier) => {
                let part = step.part;
                let current = std::mem::replace(&mut self.plan, earlier);
                self.future.push(Step {
                    part,
                    plan: current,
                });
                self.after_history_move(&step.plan);
            }
            Err(error) => {
                self.message = Some(format!("Cannot undo: {error}"));
                self.past.insert(at, step);
            }
        }
    }

    /// Repeats the change that was just undone on this tab.
    pub fn redo(&mut self) {
        if !self.can_redo() {
            return;
        }
        let Some(at) = self.future.iter().rposition(|s| s.belongs_to(self.scope)) else {
            return;
        };
        let step = self.future.remove(at);
        match step.applied_to(&self.plan) {
            Ok(later) => {
                let part = step.part;
                let current = std::mem::replace(&mut self.plan, later);
                self.past.push(Step {
                    part,
                    plan: current,
                });
                self.message = None;
                self.after_history_move(&step.plan);
            }
            Err(error) => {
                self.message = Some(format!("Cannot redo: {error}"));
                self.future.insert(at, step);
            }
        }
    }

    /// Housekeeping after the plan was swapped by undo or redo.
    fn after_history_move(&mut self, other: &Plan) {
        if other.openings().len() != self.plan.openings().len() {
            self.hidden_openings.clear();
        }
        self.keep_selection_valid();
    }
}

// Tests are in `state/tests.rs`.
#[cfg(test)]
mod tests;
