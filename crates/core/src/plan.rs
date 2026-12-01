//! The floor plan: rooms drawn as polygons, with doors and windows in walls.
//!
//! A [`Plan`] cannot become invalid. Every change goes through a method that
//! checks it first, and a refused change leaves the plan as it was.

use std::fmt;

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

    /// How far along the wall the point closest to `point` is.
    pub fn distance_along(&self, point: Point) -> f64 {
        let (dx, dy) = (self.end.x - self.start.x, self.end.y - self.start.y);
        let projected = (point.x - self.start.x) * dx + (point.y - self.start.y) * dy;
        (projected / self.length()).clamp(0.0, self.length())
    }
}

/// What kind of hole a wall has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningKind {
    /// A door. Floor can continue through it.
    Door,
    /// A window, only for orientation.
    Window,
}

/// A door or window in a wall of one room.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Opening {
    /// Door or window.
    pub kind: OpeningKind,
    /// Index of the wall in its room.
    pub wall: usize,
    /// Distance from the start of the wall to the near side of the opening.
    pub offset_mm: f64,
    /// Width of the opening.
    pub width_mm: f64,
}

/// A room: a closed outline and its openings.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanRoom {
    name: String,
    corners: Vec<Point>,
    openings: Vec<Opening>,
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
        })
    }

    /// Name shown to the user.
    pub fn name(&self) -> &str {
        &self.name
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

    /// Floor area from wall to wall, in square metres.
    pub fn area_m2(&self) -> f64 {
        // The "shoelace formula" for the area of any polygon.
        let twice_area: f64 = self
            .walls()
            .map(|w| w.start.x * w.end.y - w.end.x * w.start.y)
            .sum();
        twice_area.abs() / 2.0 / 1_000_000.0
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
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plan {
    rooms: Vec<PlanRoom>,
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
