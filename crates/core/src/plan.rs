//! The floor plan: an outline, inner walls, and doors and windows in them.
//!
//! - The **outline** is the outside wall. Its thickness is ignored: it is the
//!   inner face. It is a closed shape whose corners can be added and removed.
//! - **Inner walls** are straight walls with a thickness. Floor does not go
//!   under them.
//! - **Openings** are doors and windows in either kind of wall.
//!
//! A [`Plan`] cannot become invalid. Every change is tried on a copy first and
//! only kept if the whole plan is still valid, so a refused change leaves the
//! plan as it was.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::existing::{ExistingFloor, PanelId};
use crate::floors::{Alignment, Floor};
use crate::geometry::{EPSILON_MM, Point, distance_to_segment, segments_touch};
use crate::regions::{Region, regions};

/// Walls shorter than this are refused; they are almost certainly a slip.
pub const MIN_WALL_MM: f64 = 10.0;
/// The thickest inner wall.
pub const MAX_THICKNESS_MM: f64 = 1000.0;
/// The thickness of a new inner wall.
pub const DEFAULT_THICKNESS_MM: f64 = 100.0;

/// Corners closer to a wall than this count as touching it.
const TOUCH_MM: f64 = 0.01;

/// One straight wall, from one point to another.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Wall {
    /// Where the wall begins.
    pub start: Point,
    /// Where the wall ends.
    pub end: Point,
}

impl Wall {
    /// Length of the wall.
    pub fn length(&self) -> f64 {
        self.start.distance(self.end)
    }

    /// The point `distance` millimetres along the wall from its start.
    pub fn point_at(&self, distance: f64) -> Point {
        let fraction = distance / self.length();
        Point::new(
            self.start.x + (self.end.x - self.start.x) * fraction,
            self.start.y + (self.end.y - self.start.y) * fraction,
        )
    }

    /// A direction of length 1 at a right angle to the wall. It is "side A" of the
    /// wall; the opposite direction is "side B".
    pub fn normal(&self) -> Point {
        let length = self.length();
        Point::new(
            -(self.end.y - self.start.y) / length,
            (self.end.x - self.start.x) / length,
        )
    }

    /// How far along the wall the point closest to `point` is.
    pub fn distance_along(&self, point: Point) -> f64 {
        let (dx, dy) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let projected = (point.x - self.start.x) * dx + (point.y - self.start.y) * dy;
        (projected / self.length()).clamp(0.0, self.length())
    }

    /// The direction of the wall in degrees: 0 is right, 90 down.
    pub fn angle_deg(&self) -> f64 {
        (self.end.y - self.start.y)
            .atan2(self.end.x - self.start.x)
            .to_degrees()
            .rem_euclid(360.0)
    }
}

/// Which wall something is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallRef {
    /// A wall of the outline: wall `n` runs from corner `n` to corner `n + 1`.
    Outline(usize),
    /// An inner wall.
    Inner(usize),
}

/// A wall inside the outline.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct InnerWall {
    /// One end.
    pub start: Point,
    /// The other end.
    pub end: Point,
    /// How thick the wall is.
    pub thickness_mm: f64,
}

/// What kind of hole a wall has.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpeningKind {
    /// A door. Floor can continue through it.
    Door,
    /// A window, only for orientation.
    Window,
}

/// A door or window in a wall.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// Door or window.
    pub kind: OpeningKind,
    /// The wall it is in.
    pub host: WallRef,
    /// Distance from the start of the wall to the near side of the opening.
    pub offset_mm: f64,
    /// Width of the opening.
    pub width_mm: f64,
    /// The hinge is normally on the side nearer the start of the wall. `true`
    /// puts it on the other side.
    #[serde(default)]
    pub flip_hinge: bool,
    /// A door or window normally opens towards side A of its wall (into the
    /// room, for the outline). `true` opens it the other way.
    #[serde(default)]
    pub opens_out: bool,
    /// A window with two sashes that meet in the middle (drawn with two swings).
    #[serde(default)]
    pub double: bool,
}

/// The quarter circle that a door or window sweeps while opening, as drawn on
/// floor plans.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swing {
    /// The point it turns around.
    pub hinge: Point,
    /// Where its free end is when closed (on the wall).
    pub closed: Point,
    /// Where its free end is when open at a right angle.
    pub open: Point,
}

/// Why a change to the plan was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// The outline needs at least three corners.
    TooFewCorners,
    /// A coordinate or size is infinite or not a number.
    InvalidNumber,
    /// A wall is shorter than [`MIN_WALL_MM`].
    WallTooShort,
    /// Walls of the outline cross or touch each other.
    WallsCross,
    /// There is already an outline.
    OutlineExists,
    /// Draw the outline first.
    NoOutline,
    /// No corner, wall or opening has that number.
    NotFound,
    /// An inner wall must lie inside the outline.
    WallOutside,
    /// The thickness is zero, negative or above [`MAX_THICKNESS_MM`].
    InvalidThickness,
    /// The opening has no width.
    InvalidWidth,
    /// The opening sticks out past an end of the wall.
    OutsideWall,
    /// The opening overlaps another one.
    OpeningsOverlap,
    /// A new corner cannot go where a door or window is.
    PointInsideOpening,
    /// Doors and windows next to the corner have to be removed first.
    CornerHasOpenings,
    /// A floor cannot continue itself, or take part in a loop of floors that
    /// continue each other.
    BadAlignment,
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::TooFewCorners => "The outline needs at least three corners.",
            Self::InvalidNumber => "Sizes must be ordinary numbers.",
            Self::WallTooShort => "A wall must be at least 10 mm long.",
            Self::WallsCross => "Outside walls cannot cross or touch each other.",
            Self::OutlineExists => "There is already an outline.",
            Self::NoOutline => "Draw the outline first.",
            Self::NotFound => "That item no longer exists.",
            Self::WallOutside => "An inner wall must stay inside the outline.",
            Self::InvalidThickness => "The thickness must be above 0 and at most 1000 mm.",
            Self::InvalidWidth => "The width must be greater than zero.",
            Self::OutsideWall => "It does not fit on the wall.",
            Self::OpeningsOverlap => "Doors and windows cannot overlap.",
            Self::PointInsideOpening => "A corner cannot be placed on a door or window.",
            Self::BadAlignment => "A floor cannot continue itself or form a loop with others.",
            Self::CornerHasOpenings => {
                "Remove the doors and windows on the walls next to this corner first."
            }
        };
        f.write_str(message)
    }
}

/// A wall found near a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHit {
    /// The wall.
    pub host: WallRef,
    /// Distance along the wall to the point closest to the one searched for.
    pub along_mm: f64,
}

/// The plan as stored in a file, not yet checked.
#[derive(Deserialize)]
struct PlanData {
    #[serde(default)]
    outline: Vec<Point>,
    #[serde(default)]
    inner_walls: Vec<InnerWall>,
    #[serde(default)]
    openings: Vec<Opening>,
    #[serde(default)]
    floors: Vec<Floor>,
    #[serde(default)]
    existing: Vec<ExistingFloor>,
}

impl TryFrom<PlanData> for Plan {
    type Error = PlanError;

    fn try_from(data: PlanData) -> Result<Self, PlanError> {
        let plan = Plan {
            outline: data.outline,
            inner_walls: data.inner_walls,
            openings: data.openings,
            floors: data.floors,
            existing: data.existing,
        };
        plan.validate()?;
        Ok(plan)
    }
}

/// Everything drawn on the plan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
// A loaded plan is checked like a changed one.
#[serde(try_from = "PlanData")]
pub struct Plan {
    outline: Vec<Point>,
    inner_walls: Vec<InnerWall>,
    openings: Vec<Opening>,
    floors: Vec<Floor>,
    existing: Vec<ExistingFloor>,
}

/// The part of a plan that one tab of the app edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanPart {
    /// Outline, inner walls, doors and windows.
    Design,
    /// The floors that are laid today.
    Existing,
    /// The planned floors.
    New,
}

impl Plan {
    /// This plan with one part taken from another plan. Used to undo a change on
    /// one tab without touching what other tabs changed since.
    ///
    /// # Errors
    ///
    /// Fails if the result would not be a valid plan, for example when the other
    /// part no longer fits the walls.
    pub fn with_part_of(&self, other: &Plan, part: PlanPart) -> Result<Plan, PlanError> {
        let mut plan = self.clone();
        match part {
            PlanPart::Design => {
                plan.outline = other.outline.clone();
                plan.inner_walls = other.inner_walls.clone();
                plan.openings = other.openings.clone();
            }
            PlanPart::Existing => plan.existing = other.existing.clone(),
            PlanPart::New => plan.floors = other.floors.clone(),
        }
        plan.validate()?;
        Ok(plan)
    }

    // ----- reading -----

    /// The floors that are laid today.
    pub fn existing(&self) -> &[ExistingFloor] {
        &self.existing
    }

    /// The existing floor on a region, if any.
    pub fn existing_covering(&self, region: &Region) -> Option<usize> {
        self.existing
            .iter()
            .position(|floor| floor.regions.iter().any(|&seed| region.contains(seed)))
    }

    /// The floors.
    pub fn floors(&self) -> &[Floor] {
        &self.floors
    }

    /// The floor that covers a region, if any.
    pub fn floor_covering(&self, region: &Region) -> Option<usize> {
        self.floors
            .iter()
            .position(|floor| floor.regions.iter().any(|&seed| region.contains(seed)))
    }

    /// The corners of the outline in order. Empty if there is no outline yet.
    pub fn outline(&self) -> &[Point] {
        &self.outline
    }

    /// The inner walls.
    pub fn inner_walls(&self) -> &[InnerWall] {
        &self.inner_walls
    }

    /// All doors and windows.
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// The number of walls of the outline.
    pub fn outline_wall_count(&self) -> usize {
        self.outline.len()
    }

    /// A wall of the outline or an inner wall.
    pub fn wall(&self, host: WallRef) -> Option<Wall> {
        match host {
            WallRef::Outline(index) => {
                let start = *self.outline.get(index)?;
                let end = self.outline[(index + 1) % self.outline.len()];
                Some(Wall { start, end })
            }
            WallRef::Inner(index) => {
                let wall = self.inner_walls.get(index)?;
                Some(Wall {
                    start: wall.start,
                    end: wall.end,
                })
            }
        }
    }

    /// Every wall with its name.
    pub fn walls(&self) -> impl Iterator<Item = (WallRef, Wall)> + '_ {
        let outline = (0..self.outline.len()).map(WallRef::Outline);
        let inner = (0..self.inner_walls.len()).map(WallRef::Inner);
        outline
            .chain(inner)
            .filter_map(|host| Some((host, self.wall(host)?)))
    }

    /// Area inside the outline, in square metres, ignoring inner walls.
    pub fn outline_area_m2(&self) -> f64 {
        self.signed_outline_area().abs() / 1_000_000.0
    }

    /// Area in square millimetres: positive if the corners go clockwise on
    /// screen, negative otherwise.
    fn signed_outline_area(&self) -> f64 {
        // The "shoelace formula" for the area of any polygon.
        let twice_area: f64 = (0..self.outline.len())
            .filter_map(|index| self.wall(WallRef::Outline(index)))
            .map(|w| w.start.x * w.end.y - w.end.x * w.start.y)
            .sum();
        twice_area / 2.0
    }

    /// The thickness of a wall: inner walls have one, the outline has none.
    pub fn thickness_of(&self, host: WallRef) -> f64 {
        match host {
            WallRef::Outline(_) => 0.0,
            WallRef::Inner(index) => self.inner_walls.get(index).map_or(0.0, |w| w.thickness_mm),
        }
    }

    /// How an opening swings. `None` if its wall does not exist.
    pub fn swing(&self, opening: &Opening) -> Option<Swing> {
        let wall = self.wall(opening.host)?;
        let near = wall.point_at(opening.offset_mm);
        let far = wall.point_at(opening.offset_mm + opening.width_mm);
        let (hinge, closed) = if opening.flip_hinge {
            (far, near)
        } else {
            (near, far)
        };
        // The normal of an outline wall points into the room if the corners go
        // clockwise on screen, and out of it otherwise. For inner walls, "opens
        // normally" is towards side A.
        let towards_a = match opening.host {
            WallRef::Outline(_) if self.signed_outline_area() <= 0.0 => -1.0,
            _ => 1.0,
        };
        let side = if opening.opens_out {
            -towards_a
        } else {
            towards_a
        };
        let normal = wall.normal();
        let reach = side * opening.width_mm;
        let open = Point::new(hinge.x + normal.x * reach, hinge.y + normal.y * reach).tidy();
        Some(Swing {
            hinge,
            closed,
            open,
        })
    }

    /// All swings of an opening: one, or two for a double window, each sash
    /// hinged at its own end and meeting in the middle.
    pub fn swings(&self, opening: &Opening) -> Vec<Swing> {
        if !opening.double {
            return self.swing(opening).into_iter().collect();
        }
        let half = Opening {
            width_mm: opening.width_mm / 2.0,
            double: false,
            flip_hinge: false,
            ..*opening
        };
        let other = Opening {
            offset_mm: opening.offset_mm + half.width_mm,
            flip_hinge: true,
            ..half
        };
        [self.swing(&half), self.swing(&other)]
            .into_iter()
            .flatten()
            .collect()
    }

    /// The wall closest to `point`, if one is within `max_distance`.
    pub fn nearest_wall(&self, point: Point, max_distance: f64) -> Option<WallHit> {
        self.walls()
            .map(|(host, wall)| {
                let distance = distance_to_segment(point, wall.start, wall.end);
                let hit = WallHit {
                    host,
                    along_mm: wall.distance_along(point),
                };
                (distance, hit)
            })
            .filter(|(distance, _)| *distance <= max_distance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, hit)| hit)
    }

    // ----- changing: the outline -----

    /// Creates the outline from its corners. There can be only one.
    pub fn create_outline(&mut self, corners: Vec<Point>) -> Result<(), PlanError> {
        if !self.outline.is_empty() {
            return Err(PlanError::OutlineExists);
        }
        self.change(|plan| plan.outline = corners)
    }

    /// Removes the outline and with it all inner walls, doors and windows. Floors
    /// stay, but cover nothing until a new outline is drawn.
    pub fn remove_outline(&mut self) {
        let mut floors = std::mem::take(&mut self.floors);
        for floor in &mut floors {
            floor.regions.clear();
        }
        let mut existing = std::mem::take(&mut self.existing);
        for floor in &mut existing {
            floor.regions.clear();
        }
        *self = Plan {
            floors,
            existing,
            ..Plan::default()
        };
    }

    /// Puts a new corner on a wall of the outline, `along_mm` from its start.
    /// Returns the number of the new corner. The wall becomes two walls.
    pub fn insert_corner(&mut self, wall: usize, along_mm: f64) -> Result<usize, PlanError> {
        let line = self
            .wall(WallRef::Outline(wall))
            .ok_or(PlanError::NotFound)?;
        if !along_mm.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        if along_mm < MIN_WALL_MM || line.length() - along_mm < MIN_WALL_MM {
            return Err(PlanError::WallTooShort);
        }
        let point = line.point_at(along_mm).tidy();
        let inside_opening = self.openings.iter().any(|o| {
            o.host == WallRef::Outline(wall)
                && o.offset_mm < along_mm - EPSILON_MM
                && o.offset_mm + o.width_mm > along_mm + EPSILON_MM
        });
        if inside_opening {
            return Err(PlanError::PointInsideOpening);
        }
        self.change(|plan| {
            plan.outline.insert(wall + 1, point);
            for opening in &mut plan.openings {
                let WallRef::Outline(host) = opening.host else {
                    continue;
                };
                if host > wall {
                    opening.host = WallRef::Outline(host + 1);
                } else if host == wall && opening.offset_mm >= along_mm - EPSILON_MM {
                    // Now on the second half.
                    opening.host = WallRef::Outline(wall + 1);
                    opening.offset_mm -= along_mm;
                }
            }
        })?;
        Ok(wall + 1)
    }

    /// Removes a corner. The two walls next to it become one.
    pub fn remove_corner(&mut self, corner: usize) -> Result<(), PlanError> {
        let count = self.outline.len();
        if corner >= count {
            return Err(PlanError::NotFound);
        }
        if count <= 3 {
            return Err(PlanError::TooFewCorners);
        }
        let before = (corner + count - 1) % count;
        let touches =
            |host: WallRef| host == WallRef::Outline(before) || host == WallRef::Outline(corner);
        if self.openings.iter().any(|o| touches(o.host)) {
            return Err(PlanError::CornerHasOpenings);
        }
        self.change(|plan| {
            plan.outline.remove(corner);
            for opening in &mut plan.openings {
                if let WallRef::Outline(host) = opening.host
                    && host > corner
                {
                    opening.host = WallRef::Outline(host - 1);
                }
            }
        })
    }

    /// Moves one corner of the outline, which changes the two walls next to it.
    ///
    /// Doors and windows keep their distance to the corner that did not move,
    /// and slide along if their wall becomes too short for that.
    pub fn move_corner(&mut self, corner: usize, to: Point) -> Result<(), PlanError> {
        if corner >= self.outline.len() {
            return Err(PlanError::NotFound);
        }
        self.change_keeping_openings(|plan| plan.outline[corner] = to)
    }

    /// Pushes a wall of the outline sideways by `distance` millimetres, making
    /// the room larger or smaller. The neighbouring walls keep their direction
    /// and only change length. A negative distance moves the wall to the right
    /// of its direction on screen, which is outwards for a wall drawn clockwise.
    pub fn move_outline_wall(&mut self, wall: usize, distance: f64) -> Result<(), PlanError> {
        let moved = self
            .wall(WallRef::Outline(wall))
            .ok_or(PlanError::NotFound)?;
        if !distance.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        let count = self.outline.len();
        let before = self
            .wall(WallRef::Outline((wall + count - 1) % count))
            .ok_or(PlanError::NotFound)?;
        let after = self
            .wall(WallRef::Outline((wall + 1) % count))
            .ok_or(PlanError::NotFound)?;

        let normal = moved.normal();
        let shift = |p: Point| Point::new(p.x + normal.x * distance, p.y + normal.y * distance);
        let (start, end) = (shift(moved.start), shift(moved.end));
        // A new corner is where the moved wall meets its neighbour's line. If
        // the two are parallel there is no such point, so the corner just moves.
        let new_start = line_crossing(start, end, before.start, before.end).unwrap_or(start);
        let new_end = line_crossing(start, end, after.start, after.end).unwrap_or(end);

        // Pushing too far would turn a wall around and the room inside out.
        for (index, new) in [
            ((wall + count - 1) % count, (before.start, new_start)),
            (wall, (new_start, new_end)),
            ((wall + 1) % count, (new_end, after.end)),
        ] {
            let old = self
                .wall(WallRef::Outline(index))
                .ok_or(PlanError::NotFound)?;
            let same_way = (old.end.x - old.start.x) * (new.1.x - new.0.x)
                + (old.end.y - old.start.y) * (new.1.y - new.0.y);
            if same_way <= 0.0 {
                return Err(PlanError::WallsCross);
            }
        }
        self.change_keeping_openings(|plan| {
            plan.outline[wall] = new_start;
            plan.outline[(wall + 1) % count] = new_end;
        })
    }

    // ----- changing: inner walls -----

    /// Adds an inner wall. Returns its number.
    pub fn add_inner_wall(&mut self, wall: InnerWall) -> Result<usize, PlanError> {
        self.change(|plan| plan.inner_walls.push(wall))?;
        Ok(self.inner_walls.len() - 1)
    }

    /// Replaces an inner wall, for example to move or thicken it. Doors and
    /// windows keep their place on it.
    pub fn set_inner_wall(&mut self, index: usize, wall: InnerWall) -> Result<(), PlanError> {
        if index >= self.inner_walls.len() {
            return Err(PlanError::NotFound);
        }
        self.change_keeping_openings(|plan| plan.inner_walls[index] = wall)
    }

    /// Gives an inner wall a new length, keeping its direction. The end moves; if
    /// that would put it outside the outline, the start moves instead (the end stays
    /// where it is). Only if neither fits is the change refused.
    pub fn resize_inner_wall(&mut self, index: usize, length: f64) -> Result<(), PlanError> {
        let wall = *self.inner_walls.get(index).ok_or(PlanError::NotFound)?;
        let old = wall.start.distance(wall.end);
        if !length.is_finite() || old <= 0.0 {
            return Err(PlanError::InvalidNumber);
        }
        let (dx, dy) = (
            (wall.end.x - wall.start.x) / old,
            (wall.end.y - wall.start.y) / old,
        );
        let end = Point::new(wall.start.x + dx * length, wall.start.y + dy * length).tidy();
        let moved_end = InnerWall { end, ..wall };
        match self.set_inner_wall(index, moved_end) {
            Err(PlanError::WallOutside) => {
                let start = Point::new(wall.end.x - dx * length, wall.end.y - dy * length).tidy();
                self.set_inner_wall(index, InnerWall { start, ..wall })
            }
            other => other,
        }
    }

    /// Removes an inner wall together with its doors and windows.
    pub fn remove_inner_wall(&mut self, index: usize) -> Result<(), PlanError> {
        if index >= self.inner_walls.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            plan.inner_walls.remove(index);
            plan.openings.retain(|o| o.host != WallRef::Inner(index));
            for opening in &mut plan.openings {
                if let WallRef::Inner(host) = opening.host
                    && host > index
                {
                    opening.host = WallRef::Inner(host - 1);
                }
            }
        })
    }

    // ----- changing: doors and windows -----

    /// Adds a door or window. Returns its number.
    pub fn add_opening(&mut self, opening: Opening) -> Result<usize, PlanError> {
        self.change(|plan| plan.openings.push(opening))?;
        Ok(self.openings.len() - 1)
    }

    /// Replaces a door or window, for example to move it to another wall.
    pub fn set_opening(&mut self, index: usize, opening: Opening) -> Result<(), PlanError> {
        if index >= self.openings.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| plan.openings[index] = opening)
    }

    /// Removes a door or window.
    pub fn remove_opening(&mut self, index: usize) -> Result<(), PlanError> {
        if index >= self.openings.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            plan.openings.remove(index);
        })
    }

    // ----- changing: floors -----

    /// Adds a floor. Returns its number.
    pub fn add_floor(&mut self, floor: Floor) -> Result<usize, PlanError> {
        self.change(|plan| plan.floors.push(floor))?;
        Ok(self.floors.len() - 1)
    }

    /// Replaces a floor, for example to change its product or pattern.
    pub fn set_floor(&mut self, index: usize, floor: Floor) -> Result<(), PlanError> {
        if index >= self.floors.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| plan.floors[index] = floor)
    }

    /// Removes a floor. Floors that continued it start in their own corner.
    pub fn remove_floor(&mut self, index: usize) -> Result<(), PlanError> {
        if index >= self.floors.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            plan.floors.remove(index);
            for floor in &mut plan.floors {
                floor.alignment = match floor.alignment {
                    Alignment::Continue(other) if other == index => Alignment::Own,
                    Alignment::Continue(other) if other > index => Alignment::Continue(other - 1),
                    same => same,
                };
            }
        })
    }

    // ----- changing: existing floors -----

    /// Adds a floor that is laid today. Returns its number.
    pub fn add_existing(&mut self, floor: ExistingFloor) -> Result<usize, PlanError> {
        self.change(|plan| plan.existing.push(floor))?;
        Ok(self.existing.len() - 1)
    }

    /// Replaces an existing floor.
    pub fn set_existing(&mut self, index: usize, floor: ExistingFloor) -> Result<(), PlanError> {
        if index >= self.existing.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| plan.existing[index] = floor)
    }

    /// Removes an existing floor. Floors that followed it start in their own corner.
    pub fn remove_existing(&mut self, index: usize) -> Result<(), PlanError> {
        if index >= self.existing.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            plan.existing.remove(index);
            for floor in &mut plan.floors {
                floor.alignment = match floor.alignment {
                    Alignment::Existing(other) if other == index => Alignment::Own,
                    Alignment::Existing(other) if other > index => Alignment::Existing(other - 1),
                    same => same,
                };
            }
        })
    }

    /// Puts a region under an existing floor, or under none with `None`.
    pub fn assign_existing_region(
        &mut self,
        region: usize,
        floor: Option<usize>,
    ) -> Result<(), PlanError> {
        let found = regions(self);
        let region = found.get(region).ok_or(PlanError::NotFound)?;
        if floor.is_some_and(|index| index >= self.existing.len()) {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            for other in &mut plan.existing {
                other.regions.retain(|&seed| !region.contains(seed));
            }
            if let Some(index) = floor {
                plan.existing[index].regions.push(region.label_point);
            }
        })
    }

    /// Marks a panel of an existing floor as broken, or whole again.
    pub fn toggle_broken(&mut self, floor: usize, panel: PanelId) -> Result<(), PlanError> {
        if floor >= self.existing.len() {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| plan.existing[floor].toggle_broken(panel))
    }

    /// Puts a region under a floor, or under no floor with `None`. A region has
    /// at most one floor, so it is taken away from the one that had it.
    pub fn assign_region(&mut self, region: usize, floor: Option<usize>) -> Result<(), PlanError> {
        let found = regions(self);
        let region = found.get(region).ok_or(PlanError::NotFound)?;
        if floor.is_some_and(|index| index >= self.floors.len()) {
            return Err(PlanError::NotFound);
        }
        self.change(|plan| {
            for other in &mut plan.floors {
                other.regions.retain(|&seed| !region.contains(seed));
            }
            if let Some(index) = floor {
                plan.floors[index].regions.push(region.label_point);
            }
        })
    }

    // ----- checking -----

    /// Tries a change on a copy. The plan only changes if the result is valid.
    fn change(&mut self, change: impl FnOnce(&mut Plan)) -> Result<(), PlanError> {
        let mut next = self.clone();
        change(&mut next);
        next.validate()?;
        *self = next;
        Ok(())
    }

    /// Like [`Self::change`], for changes that move walls. Doors and windows
    /// follow their wall: if only the start of a wall moved, they keep their
    /// distance to its end. They slide back onto the wall if it got shorter.
    fn change_keeping_openings(&mut self, change: impl FnOnce(&mut Plan)) -> Result<(), PlanError> {
        let before = self.clone();
        self.change(|plan| {
            change(plan);
            // Taken out of the plan while it is adjusted, so that the walls can
            // be read at the same time.
            let mut openings = std::mem::take(&mut plan.openings);
            for opening in &mut openings {
                let (Some(old), Some(new)) = (before.wall(opening.host), plan.wall(opening.host))
                else {
                    continue;
                };
                if old.start != new.start && old.end == new.end {
                    opening.offset_mm += new.length() - old.length();
                }
                opening.offset_mm = opening
                    .offset_mm
                    .min(new.length() - opening.width_mm)
                    .max(0.0);
            }
            plan.openings = openings;
        })
    }

    /// Checks the whole plan.
    fn validate(&self) -> Result<(), PlanError> {
        self.validate_floors()?;
        if self.outline.is_empty() {
            // Nothing else can exist without an outline.
            return if self.inner_walls.is_empty() && self.openings.is_empty() {
                Ok(())
            } else {
                Err(PlanError::NoOutline)
            };
        }
        check_outline(&self.outline)?;

        for wall in &self.inner_walls {
            let numbers = [wall.start.x, wall.start.y, wall.end.x, wall.end.y];
            if numbers.iter().any(|n| !n.is_finite()) || !wall.thickness_mm.is_finite() {
                return Err(PlanError::InvalidNumber);
            }
            if wall.start.distance(wall.end) < MIN_WALL_MM {
                return Err(PlanError::WallTooShort);
            }
            if wall.thickness_mm <= 0.0 || wall.thickness_mm > MAX_THICKNESS_MM {
                return Err(PlanError::InvalidThickness);
            }
            if !inside_outline(&self.outline, wall.start)
                || !inside_outline(&self.outline, wall.end)
            {
                return Err(PlanError::WallOutside);
            }
        }

        for (index, opening) in self.openings.iter().enumerate() {
            let wall = self.wall(opening.host).ok_or(PlanError::NotFound)?;
            if !opening.offset_mm.is_finite() || !opening.width_mm.is_finite() {
                return Err(PlanError::InvalidNumber);
            }
            if opening.width_mm <= 0.0 {
                return Err(PlanError::InvalidWidth);
            }
            let end = opening.offset_mm + opening.width_mm;
            if opening.offset_mm < -EPSILON_MM || end > wall.length() + EPSILON_MM {
                return Err(PlanError::OutsideWall);
            }
            let overlaps = self.openings[..index].iter().any(|other| {
                other.host == opening.host
                    && opening.offset_mm < other.offset_mm + other.width_mm - EPSILON_MM
                    && other.offset_mm < end - EPSILON_MM
            });
            if overlaps {
                return Err(PlanError::OpeningsOverlap);
            }
        }
        Ok(())
    }
}

impl Plan {
    /// Checks what can be checked about floors: numbers, and who continues whom.
    /// Whether a product makes sense is checked when it is calculated.
    fn validate_floors(&self) -> Result<(), PlanError> {
        for (index, floor) in self.floors.iter().enumerate() {
            let points = floor.regions.iter().chain(std::iter::once(&floor.shift));
            if points
                .into_iter()
                .any(|p| !p.x.is_finite() || !p.y.is_finite())
            {
                return Err(PlanError::InvalidNumber);
            }
            // Follow the chain of "continues"; it has to end at a floor that does
            // not continue another, within as many steps as there are floors.
            let mut current = index;
            for _ in 0..=self.floors.len() {
                match self.floors[current].alignment {
                    Alignment::Own => break,
                    Alignment::Existing(old) if old < self.existing.len() => break,
                    Alignment::Existing(_) => return Err(PlanError::BadAlignment),
                    Alignment::Continue(other) if other < self.floors.len() && other != current => {
                        current = other;
                    }
                    Alignment::Continue(_) => return Err(PlanError::BadAlignment),
                }
            }
            if matches!(self.floors[current].alignment, Alignment::Continue(_)) {
                return Err(PlanError::BadAlignment);
            }
        }
        for floor in &self.existing {
            let points = floor.regions.iter().chain(std::iter::once(&floor.shift));
            if points
                .into_iter()
                .any(|p| !p.x.is_finite() || !p.y.is_finite())
            {
                return Err(PlanError::InvalidNumber);
            }
        }
        Ok(())
    }
}

/// True if `point` is inside the outline or on it (within a hair).
fn inside_outline(outline: &[Point], point: Point) -> bool {
    let count = outline.len();
    let mut inside = false;
    for index in 0..count {
        let (a, b) = (outline[index], outline[(index + 1) % count]);
        if distance_to_segment(point, a, b) < TOUCH_MM {
            return true;
        }
        // Count the walls that a line going right from the point crosses.
        if (a.y > point.y) != (b.y > point.y) {
            let crossing_x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if crossing_x > point.x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Where the endless lines through `a`-`b` and `c`-`d` cross, rounded to a
/// thousandth of a millimetre. `None` if they are parallel.
fn line_crossing(a: Point, b: Point, c: Point, d: Point) -> Option<Point> {
    let (r_x, r_y) = (b.x - a.x, b.y - a.y);
    let (s_x, s_y) = (d.x - c.x, d.y - c.y);
    let denominator = r_x * s_y - r_y * s_x;
    // Compared with the lengths, so that "almost parallel" does not depend on
    // how long the walls are.
    if denominator.abs() <= 1e-6 * r_x.hypot(r_y) * s_x.hypot(s_y) {
        return None;
    }
    let t = ((c.x - a.x) * s_y - (c.y - a.y) * s_x) / denominator;
    Some(Point::new(a.x + t * r_x, a.y + t * r_y).tidy())
}

/// Refuses outlines that do not enclose one simple area.
fn check_outline(corners: &[Point]) -> Result<(), PlanError> {
    let count = corners.len();
    if count < 3 {
        return Err(PlanError::TooFewCorners);
    }
    if corners.iter().any(|c| !c.x.is_finite() || !c.y.is_finite()) {
        return Err(PlanError::InvalidNumber);
    }

    let wall = |i: usize| (corners[i], corners[(i + 1) % count]);

    for i in 0..count {
        let (a, b) = wall(i);
        if a.distance(b) < MIN_WALL_MM {
            return Err(PlanError::WallTooShort);
        }
    }
    for i in 0..count {
        let (a, b) = wall(i);
        // Neighbouring walls share a corner. They are wrong only if one folds
        // back along the other.
        let (_, c) = wall((i + 1) % count);
        if distance_to_segment(c, a, b) < TOUCH_MM || distance_to_segment(a, b, c) < TOUCH_MM {
            return Err(PlanError::WallsCross);
        }
        // All other pairs of walls must not meet at all.
        for j in (i + 2)..count {
            let are_neighbours = i == 0 && j == count - 1;
            let (c, d) = wall(j);
            if !are_neighbours && segments_touch(a, b, c, d, TOUCH_MM) {
                return Err(PlanError::WallsCross);
            }
        }
    }
    Ok(())
}
