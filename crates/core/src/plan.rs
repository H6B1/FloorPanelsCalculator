//! The floor plan: rooms drawn as polygons, with doors and windows in walls.
//!
//! A [`Plan`] cannot become invalid. Every change goes through a method that
//! checks it first, and a refused change leaves the plan as it was.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::geometry::{EPSILON_MM, Point, distance_to_segment, segments_touch};

/// Walls shorter than this are refused; they are almost certainly a slip.
pub const MIN_WALL_MM: f64 = 10.0;

/// Corners closer to a wall than this count as touching it.
const TOUCH_MM: f64 = 0.01;

/// One straight wall, from one corner of a room to the next.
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

    /// A direction of length 1 at a right angle to the wall.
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

/// A door or window in a wall of one room.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    /// Door or window.
    pub kind: OpeningKind,
    /// Index of the wall in its room.
    pub wall: usize,
    /// Distance from the start of the wall to the near side of the opening.
    pub offset_mm: f64,
    /// Width of the opening.
    pub width_mm: f64,
    /// The hinge is normally on the side nearer the start of the wall. `true`
    /// puts it on the other side.
    #[serde(default)]
    pub flip_hinge: bool,
    /// A door or window normally opens into its room. `true` opens it outwards.
    #[serde(default)]
    pub opens_out: bool,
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

/// What happens to the floor of a room.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomStatus {
    /// There is no panel floor yet. It is laid with new panels.
    #[default]
    New,
    /// The panel floor stays as it is: not lifted, not changed, not counted. The
    /// pattern can continue from it.
    Keep,
    /// The panel floor is lifted and laid again, so its panels can be reused.
    Relay,
    /// Not part of the calculation.
    Ignore,
}

impl RoomStatus {
    /// True if the room has a panel floor today.
    pub fn has_existing_floor(self) -> bool {
        matches!(self, Self::Keep | Self::Relay)
    }

    /// True if panels are laid in the room, so they are counted.
    pub fn is_counted(self) -> bool {
        matches!(self, Self::New | Self::Relay)
    }
}

/// A room: a closed outline and its openings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
// A loaded room goes through the same checks as a drawn one.
#[serde(try_from = "RoomData")]
pub struct PlanRoom {
    name: String,
    corners: Vec<Point>,
    openings: Vec<Opening>,
    status: RoomStatus,
    existing_shift: Point,
}

/// A room as stored in a file, not yet checked.
#[derive(Deserialize)]
struct RoomData {
    name: String,
    corners: Vec<Point>,
    #[serde(default)]
    openings: Vec<Opening>,
    #[serde(default)]
    status: RoomStatus,
    #[serde(default)]
    existing_shift: Point,
}

impl TryFrom<RoomData> for PlanRoom {
    type Error = PlanError;

    fn try_from(data: RoomData) -> Result<Self, PlanError> {
        let mut room = PlanRoom::new(data.name, data.corners)?;
        if !data.existing_shift.x.is_finite() || !data.existing_shift.y.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        room.status = data.status;
        room.existing_shift = data.existing_shift;
        for opening in data.openings {
            room.check_opening(&opening, None)?;
            room.openings.push(opening);
        }
        Ok(room)
    }
}

/// Why a change to the plan was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanError {
    /// A room needs at least three corners.
    TooFewCorners,
    /// A coordinate or size is infinite or not a number.
    InvalidNumber,
    /// A wall is shorter than [`MIN_WALL_MM`].
    WallTooShort,
    /// Walls cross or touch each other.
    WallsCross,
    /// Only a kept room can be the one whose pattern is continued.
    ReferenceNotKept,
    /// No room, wall or opening has that number.
    NotFound,
    /// The opening has no width.
    InvalidWidth,
    /// The opening sticks out past an end of the wall.
    OutsideWall,
    /// The opening overlaps another one.
    OpeningsOverlap,
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::TooFewCorners => "A room needs at least three corners.",
            Self::InvalidNumber => "Sizes must be ordinary numbers.",
            Self::WallTooShort => "A wall must be at least 10 mm long.",
            Self::WallsCross => "Walls cannot cross or touch each other.",
            Self::ReferenceNotKept => "Only a kept room can be the reference for the pattern.",
            Self::NotFound => "That item no longer exists.",
            Self::InvalidWidth => "The width must be greater than zero.",
            Self::OutsideWall => "It does not fit on the wall.",
            Self::OpeningsOverlap => "Doors and windows cannot overlap.",
        };
        f.write_str(message)
    }
}

impl PlanRoom {
    /// Creates a room from its corners, in order around the room. The last
    /// corner connects back to the first.
    pub fn new(name: impl Into<String>, corners: Vec<Point>) -> Result<Self, PlanError> {
        check_outline(&corners)?;
        Ok(Self {
            name: name.into(),
            corners,
            openings: Vec::new(),
            status: RoomStatus::New,
            existing_shift: Point::default(),
        })
    }

    /// Name shown to the user.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// What happens to the floor of this room.
    pub fn status(&self) -> RoomStatus {
        self.status
    }

    /// Where the pattern of the existing floor is, compared with where a pattern
    /// would start by itself: `x` along the rows, `y` across them.
    pub fn existing_shift(&self) -> Point {
        self.existing_shift
    }

    /// Corners in order around the room.
    pub fn corners(&self) -> &[Point] {
        &self.corners
    }

    /// Doors and windows.
    pub fn openings(&self) -> &[Opening] {
        &self.openings
    }

    /// Number of walls, which equals the number of corners.
    pub fn wall_count(&self) -> usize {
        self.corners.len()
    }

    /// Wall number `index`, counted from 0.
    pub fn wall(&self, index: usize) -> Option<Wall> {
        let start = *self.corners.get(index)?;
        let end = self.corners[(index + 1) % self.corners.len()];
        Some(Wall { start, end })
    }

    /// All walls in order.
    pub fn walls(&self) -> impl Iterator<Item = Wall> + '_ {
        (0..self.wall_count()).filter_map(|index| self.wall(index))
    }

    /// How an opening of this room swings. `None` if the room has no such wall.
    pub fn swing(&self, opening: &Opening) -> Option<Swing> {
        let wall = self.wall(opening.wall)?;
        let near = wall.point_at(opening.offset_mm);
        let far = wall.point_at(opening.offset_mm + opening.width_mm);
        let (hinge, closed) = if opening.flip_hinge {
            (far, near)
        } else {
            (near, far)
        };
        // The normal of a wall points into the room if the corners go clockwise
        // on screen, and out of it otherwise.
        let inwards = if self.signed_area() > 0.0 { 1.0 } else { -1.0 };
        let side = if opening.opens_out { -inwards } else { inwards };
        let normal = wall.normal();
        let reach = side * opening.width_mm;
        let open = Point::new(hinge.x + normal.x * reach, hinge.y + normal.y * reach).tidy();
        Some(Swing {
            hinge,
            closed,
            open,
        })
    }

    /// Floor area from wall to wall, in square metres.
    pub fn area_m2(&self) -> f64 {
        self.signed_area().abs() / 1_000_000.0
    }

    /// Area in square millimetres: positive if the corners go clockwise on
    /// screen, negative otherwise.
    fn signed_area(&self) -> f64 {
        // The "shoelace formula" for the area of any polygon.
        let twice_area: f64 = self
            .walls()
            .map(|w| w.start.x * w.end.y - w.end.x * w.start.y)
            .sum();
        twice_area / 2.0
    }

    /// Replaces the corners, keeping doors and windows on their walls. Nothing
    /// changes if the new shape or any opening is not valid.
    fn reshape(&mut self, corners: Vec<Point>) -> Result<(), PlanError> {
        check_outline(&corners)?;
        let mut changed = PlanRoom {
            corners,
            openings: Vec::new(),
            name: self.name.clone(),
            status: self.status,
            existing_shift: self.existing_shift,
        };
        for opening in &self.openings {
            let old = self.wall(opening.wall).ok_or(PlanError::NotFound)?;
            let new = changed.wall(opening.wall).ok_or(PlanError::NotFound)?;

            let mut offset = opening.offset_mm;
            // If only the start of the wall moved, measure from the end.
            if old.start != new.start && old.end == new.end {
                offset += new.length() - old.length();
            }
            // Slide back onto the wall if it became shorter.
            let moved = Opening {
                offset_mm: offset.min(new.length() - opening.width_mm).max(0.0),
                ..*opening
            };
            changed.check_opening(&moved, None)?;
            changed.openings.push(moved);
        }
        *self = changed;
        Ok(())
    }

    /// Checks an opening against its wall and the other openings.
    /// `skip` is the opening being replaced, which cannot overlap itself.
    fn check_opening(&self, new: &Opening, skip: Option<usize>) -> Result<(), PlanError> {
        let wall = self.wall(new.wall).ok_or(PlanError::NotFound)?;
        if !new.offset_mm.is_finite() || !new.width_mm.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        if new.width_mm <= 0.0 {
            return Err(PlanError::InvalidWidth);
        }
        let end = new.offset_mm + new.width_mm;
        if new.offset_mm < -EPSILON_MM || end > wall.length() + EPSILON_MM {
            return Err(PlanError::OutsideWall);
        }
        let overlaps = self.openings.iter().enumerate().any(|(index, other)| {
            Some(index) != skip
                && other.wall == new.wall
                && new.offset_mm < other.offset_mm + other.width_mm - EPSILON_MM
                && other.offset_mm < end - EPSILON_MM
        });
        if overlaps {
            return Err(PlanError::OpeningsOverlap);
        }
        Ok(())
    }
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
    let tidy = |value: f64| (value * 1000.0).round() / 1000.0;
    Some(Point::new(tidy(a.x + t * r_x), tidy(a.y + t * r_y)))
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

/// A wall found near a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallHit {
    /// Index of the room in the plan.
    pub room: usize,
    /// Index of the wall in that room.
    pub wall: usize,
    /// Distance along the wall to the point closest to the one searched for.
    pub along_mm: f64,
}

/// All rooms of one project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
// A loaded plan is checked like a changed one.
#[serde(try_from = "PlanData")]
pub struct Plan {
    rooms: Vec<PlanRoom>,
    /// The kept room whose pattern the other rooms continue.
    reference_room: Option<usize>,
}

/// A plan as stored in a file, not yet checked.
#[derive(Deserialize)]
struct PlanData {
    rooms: Vec<PlanRoom>,
    #[serde(default)]
    reference_room: Option<usize>,
}

impl TryFrom<PlanData> for Plan {
    type Error = PlanError;

    fn try_from(data: PlanData) -> Result<Self, PlanError> {
        let mut plan = Plan {
            rooms: data.rooms,
            reference_room: None,
        };
        plan.set_reference_room(data.reference_room)?;
        Ok(plan)
    }
}

impl Plan {
    /// The rooms in the order they were added.
    pub fn rooms(&self) -> &[PlanRoom] {
        &self.rooms
    }

    /// Adds a room.
    pub fn add_room(&mut self, room: PlanRoom) {
        self.rooms.push(room);
    }

    /// Removes a room together with its doors and windows.
    pub fn remove_room(&mut self, room: usize) -> Result<(), PlanError> {
        if room >= self.rooms.len() {
            return Err(PlanError::NotFound);
        }
        self.rooms.remove(room);
        // The numbers of the rooms after the removed one have changed.
        self.reference_room = match self.reference_room {
            Some(reference) if reference == room => None,
            Some(reference) if reference > room => Some(reference - 1),
            other => other,
        };
        Ok(())
    }

    /// The kept room whose pattern the other rooms continue, if any.
    pub fn reference_room(&self) -> Option<usize> {
        self.reference_room
    }

    /// Chooses the room whose pattern is continued in the other rooms. It has to
    /// be a kept room. `None` lets every room start its own pattern.
    pub fn set_reference_room(&mut self, room: Option<usize>) -> Result<(), PlanError> {
        if let Some(index) = room {
            let status = self.rooms.get(index).ok_or(PlanError::NotFound)?.status;
            if status != RoomStatus::Keep {
                return Err(PlanError::ReferenceNotKept);
            }
        }
        self.reference_room = room;
        Ok(())
    }

    /// Says what happens to the floor of a room.
    pub fn set_room_status(&mut self, room: usize, status: RoomStatus) -> Result<(), PlanError> {
        self.room_mut(room)?.status = status;
        // A room that is no longer kept cannot be the reference.
        if status != RoomStatus::Keep && self.reference_room == Some(room) {
            self.reference_room = None;
        }
        Ok(())
    }

    /// Says where the pattern of the existing floor of a room is. See
    /// [`PlanRoom::existing_shift`].
    pub fn set_existing_shift(&mut self, room: usize, shift: Point) -> Result<(), PlanError> {
        if !shift.x.is_finite() || !shift.y.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        self.room_mut(room)?.existing_shift = shift;
        Ok(())
    }

    /// Changes the name of a room.
    pub fn rename_room(&mut self, room: usize, name: impl Into<String>) -> Result<(), PlanError> {
        self.room_mut(room)?.name = name.into();
        Ok(())
    }

    /// Adds a door or window to a room.
    pub fn add_opening(&mut self, room: usize, opening: Opening) -> Result<(), PlanError> {
        let room = self.room_mut(room)?;
        room.check_opening(&opening, None)?;
        room.openings.push(opening);
        Ok(())
    }

    /// Replaces an existing door or window, for example to move it.
    pub fn set_opening(
        &mut self,
        room: usize,
        index: usize,
        opening: Opening,
    ) -> Result<(), PlanError> {
        let room = self.room_mut(room)?;
        if index >= room.openings.len() {
            return Err(PlanError::NotFound);
        }
        room.check_opening(&opening, Some(index))?;
        room.openings[index] = opening;
        Ok(())
    }

    /// Removes a door or window.
    pub fn remove_opening(&mut self, room: usize, index: usize) -> Result<(), PlanError> {
        let room = self.room_mut(room)?;
        if index >= room.openings.len() {
            return Err(PlanError::NotFound);
        }
        room.openings.remove(index);
        Ok(())
    }

    /// Moves one corner of a room, which changes the two walls next to it.
    ///
    /// Doors and windows keep their distance to the corner that did not move,
    /// and slide along if their wall becomes too short for that.
    pub fn move_corner(&mut self, room: usize, corner: usize, to: Point) -> Result<(), PlanError> {
        let target = self.room_mut(room)?;
        let mut corners = target.corners.clone();
        *corners.get_mut(corner).ok_or(PlanError::NotFound)? = to;
        target.reshape(corners)
    }

    /// Pushes a wall sideways by `distance` millimetres, making the room larger
    /// or smaller. The neighbouring walls keep their direction and only change
    /// length. Positive distances go to the left of the screen for a wall that
    /// points down (see [`Wall::normal`]).
    pub fn move_wall(&mut self, room: usize, wall: usize, distance: f64) -> Result<(), PlanError> {
        let target = self.room_mut(room)?;
        let moved = target.wall(wall).ok_or(PlanError::NotFound)?;
        if !distance.is_finite() {
            return Err(PlanError::InvalidNumber);
        }
        let count = target.wall_count();
        let before = target
            .wall((wall + count - 1) % count)
            .ok_or(PlanError::NotFound)?;
        let after = target.wall((wall + 1) % count).ok_or(PlanError::NotFound)?;

        let normal = moved.normal();
        let shift = |p: Point| Point::new(p.x + normal.x * distance, p.y + normal.y * distance);
        let (start, end) = (shift(moved.start), shift(moved.end));
        // A new corner is where the moved wall meets its neighbour's line. If
        // the two are parallel there is no such point, so the corner just moves.
        let new_start = line_crossing(start, end, before.start, before.end).unwrap_or(start);
        let new_end = line_crossing(start, end, after.start, after.end).unwrap_or(end);

        let mut corners = target.corners.clone();
        corners[wall] = new_start;
        corners[(wall + 1) % count] = new_end;

        // Pushing too far would turn a wall around and the room inside out.
        for index in [(wall + count - 1) % count, wall, (wall + 1) % count] {
            let (a, b) = (index, (index + 1) % count);
            let old = (target.corners[a], target.corners[b]);
            let new = (corners[a], corners[b]);
            let same_way = (old.1.x - old.0.x) * (new.1.x - new.0.x)
                + (old.1.y - old.0.y) * (new.1.y - new.0.y);
            if same_way <= 0.0 {
                return Err(PlanError::WallsCross);
            }
        }
        target.reshape(corners)
    }

    /// Moves a door or window to another place, possibly in another room.
    pub fn move_opening(
        &mut self,
        room: usize,
        index: usize,
        to_room: usize,
        opening: Opening,
    ) -> Result<(), PlanError> {
        if room == to_room {
            return self.set_opening(room, index, opening);
        }
        // Add first: if that is refused, nothing has been removed.
        if index >= self.room_mut(room)?.openings.len() {
            return Err(PlanError::NotFound);
        }
        self.add_opening(to_room, opening)?;
        self.remove_opening(room, index)
    }

    /// The wall closest to `point`, if one is within `max_distance`.
    pub fn nearest_wall(&self, point: Point, max_distance: f64) -> Option<WallHit> {
        self.rooms
            .iter()
            .enumerate()
            .flat_map(|(room, r)| r.walls().enumerate().map(move |(w, wall)| (room, w, wall)))
            .map(|(room, index, wall)| {
                let distance = distance_to_segment(point, wall.start, wall.end);
                let hit = WallHit {
                    room,
                    wall: index,
                    along_mm: wall.distance_along(point),
                };
                (distance, hit)
            })
            .filter(|(distance, _)| *distance <= max_distance)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, hit)| hit)
    }

    fn room_mut(&mut self, room: usize) -> Result<&mut PlanRoom, PlanError> {
        self.rooms.get_mut(room).ok_or(PlanError::NotFound)
    }
}
