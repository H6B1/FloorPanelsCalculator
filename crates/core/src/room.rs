//! The room to be floored.

use std::fmt;

use crate::geometry::Rect;

/// A rectangular room, with its top left corner at position (0, 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    length_mm: f64,
    width_mm: f64,
    wall_gap_mm: f64,
}

/// Why a [`Room`] could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoomError {
    /// A side is zero, negative or not a number.
    InvalidSize,
    /// The gap is negative or not a number.
    InvalidWallGap,
    /// The two wall gaps leave no space for panels.
    NoSpaceForPanels,
}

impl fmt::Display for RoomError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSize => "Room sides must be greater than zero.",
            Self::InvalidWallGap => "Wall gap cannot be negative.",
            Self::NoSpaceForPanels => "The wall gaps leave no space for panels.",
        };
        f.write_str(message)
    }
}

impl Room {
    /// Creates a room. `length_mm` is measured along X, `width_mm` along Y.
    ///
    /// `wall_gap_mm` is the expansion gap left free along every wall.
    pub fn new(length_mm: f64, width_mm: f64, wall_gap_mm: f64) -> Result<Self, RoomError> {
        let positive = |value: f64| value.is_finite() && value > 0.0;

        if !positive(length_mm) || !positive(width_mm) {
            return Err(RoomError::InvalidSize);
        }
        if !wall_gap_mm.is_finite() || wall_gap_mm < 0.0 {
            return Err(RoomError::InvalidWallGap);
        }
        if length_mm <= 2.0 * wall_gap_mm || width_mm <= 2.0 * wall_gap_mm {
            return Err(RoomError::NoSpaceForPanels);
        }
        Ok(Self {
            length_mm,
            width_mm,
            wall_gap_mm,
        })
    }

    /// The room from wall to wall.
    pub fn outline(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            length: self.length_mm,
            width: self.width_mm,
        }
    }

    /// The area that panels cover: the outline minus the wall gap on each side.
    pub fn floor(&self) -> Rect {
        let gap = self.wall_gap_mm;
        Rect {
            x: gap,
            y: gap,
            length: self.length_mm - 2.0 * gap,
            width: self.width_mm - 2.0 * gap,
        }
    }
}
