//! The area of one room that panels cover.

use std::fmt;

use geo::Area as _;
use geo::algorithm::buffer::{BufferStyle, LineJoin};
use geo::orient::{Direction, Orient};
use geo::{Buffer, Coord, LineString, MapCoords, MultiPolygon, Polygon};

use crate::geometry::{Mirror, Point, Rect, rotate};

/// The area to be covered with panels: a room minus the gap along its walls.
///
/// It is stored in **pattern coordinates**, in which rows of panels always run
/// from left to right. To get there the room is turned by minus the row
/// direction. Turning a point back by the row direction returns it to the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Area {
    area: MultiPolygon<f64>,
    bounds: Rect,
    direction_deg: f64,
    mirror: Mirror,
}

/// Why an [`Area`] could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AreaError {
    /// The gap is negative or not a number.
    InvalidWallGap,
    /// The row direction is not a number.
    InvalidDirection,
    /// The wall gaps leave no space for panels.
    NoSpaceForPanels,
}

impl fmt::Display for AreaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidWallGap => "Wall gap cannot be negative.",
            Self::InvalidDirection => "Row direction must be a number.",
            Self::NoSpaceForPanels => "The wall gaps leave no space for panels.",
        };
        f.write_str(message)
    }
}

impl Area {
    /// Creates the floor inside a polygon given by its corners.
    ///
    /// `direction_deg` is the direction of the rows on the plan: 0 is left to
    /// right, 90 is top to bottom.
    pub fn new(corners: &[Point], wall_gap_mm: f64, direction_deg: f64) -> Result<Self, AreaError> {
        let ring: Vec<(f64, f64)> = corners.iter().map(|c| (c.x, c.y)).collect();
        Self::from_polygon(
            &Polygon::new(LineString::from(ring), Vec::new()),
            wall_gap_mm,
            direction_deg,
        )
    }

    /// Creates the area inside any polygon, for example a region of the plan.
    pub fn from_polygon(
        polygon: &Polygon<f64>,
        wall_gap_mm: f64,
        direction_deg: f64,
    ) -> Result<Self, AreaError> {
        Self::from_shape(
            &MultiPolygon::new(vec![polygon.clone()]),
            wall_gap_mm,
            direction_deg,
            Mirror::default(),
        )
    }

    /// Creates the area inside a shape that can have several parts, for example
    /// several regions joined by doorways.
    ///
    /// `mirror` turns the room over after it has been turned by the row direction,
    /// so that the corner where laying starts becomes the top left one.
    pub fn from_shape(
        shape: &MultiPolygon<f64>,
        wall_gap_mm: f64,
        direction_deg: f64,
        mirror: Mirror,
    ) -> Result<Self, AreaError> {
        if !wall_gap_mm.is_finite() || wall_gap_mm < 0.0 {
            return Err(AreaError::InvalidWallGap);
        }
        if !direction_deg.is_finite() {
            return Err(AreaError::InvalidDirection);
        }
        // Turn the room so that the rows run left to right.
        let room = shape.map_coords(|c| {
            let turned = mirror.apply(rotate(Point::new(c.x, c.y), -direction_deg));
            Coord {
                x: turned.x,
                y: turned.y,
            }
        });
        // Turning a shape over also turns its corners the other way round, which
        // the library does not like.
        let room = room.orient(Direction::Default);

        // A "buffer" with a negative distance moves every wall inwards.
        let area = if wall_gap_mm > 0.0 {
            let style = BufferStyle::new(-wall_gap_mm).line_join(LineJoin::Miter(0.1));
            room.buffer_with_style(style)
        } else {
            room
        };
        if area.unsigned_area() < 1.0 {
            return Err(AreaError::NoSpaceForPanels);
        }
        let bounds = bounds_of(
            area.0
                .iter()
                .flat_map(|polygon| polygon.exterior().points())
                .map(|p| Point::new(p.x(), p.y()).tidy()),
        )
        .ok_or(AreaError::NoSpaceForPanels)?;

        Ok(Self {
            area,
            bounds,
            direction_deg,
            mirror,
        })
    }

    /// The smallest rectangle around the floor, in pattern coordinates.
    pub fn bounds(&self) -> Rect {
        self.bounds
    }

    /// How the area was turned over. Layouts are in the turned frame: to draw them
    /// on the plan, undo the mirror first, then turn by the row direction.
    pub fn mirror(&self) -> Mirror {
        self.mirror
    }

    /// Direction of the rows on the plan, in degrees.
    pub fn direction_deg(&self) -> f64 {
        self.direction_deg
    }

    /// Area in square millimetres.
    pub fn area_mm2(&self) -> f64 {
        self.area.unsigned_area()
    }

    pub(crate) fn shape(&self) -> &MultiPolygon<f64> {
        &self.area
    }
}

/// The smallest rectangle containing all points.
pub(crate) fn bounds_of(points: impl Iterator<Item = Point>) -> Option<Rect> {
    let (low, high) = points.fold(None, |found, p| {
        let (low, high): (Point, Point) = found.unwrap_or((p, p));
        Some((
            Point::new(low.x.min(p.x), low.y.min(p.y)),
            Point::new(high.x.max(p.x), high.y.max(p.y)),
        ))
    })?;
    Some(Rect {
        x: low.x,
        y: low.y,
        length: high.x - low.x,
        width: high.y - low.y,
    })
}
