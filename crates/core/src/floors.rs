//! Floors: the panels that are laid, as objects of the plan, like doors and
//! windows.

use serde::{Deserialize, Serialize};

use crate::geometry::Point;
use crate::settings::{PatternSpec, Product};

/// Where the pattern of a floor starts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alignment {
    /// In its own corner, moved by the floor's shift.
    #[default]
    Own,
    /// As if part of another floor (given by its number): the same panels, pattern
    /// and start corner, and the same grid, so that rows and joints continue from
    /// that floor into this one. The settings of this floor itself are not used.
    Continue(usize),
    /// Laid on the grid of an existing floor (given by its number), with its panels,
    /// pattern and start corner, so that its panels can stay where they are.
    Existing(usize),
}

/// A floor: an area of the plan covered with one product in one pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Floor {
    /// Name shown to the user.
    pub name: String,
    /// One point inside each region that this floor covers. A region is whichever
    /// area encloses the point, so the floor follows the region when walls move.
    pub regions: Vec<Point>,
    /// The panels.
    pub product: Product,
    /// How they are arranged.
    pub pattern: PatternSpec,
    /// Where the pattern starts.
    #[serde(default)]
    pub alignment: Alignment,
    /// Moves the start of the pattern: `x` along the rows, `y` across them.
    /// Ignored when the floor continues another one.
    #[serde(default)]
    pub shift: Point,
}

impl Floor {
    /// A floor with the starting product and pattern, covering no region yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            regions: Vec::new(),
            product: Product::default(),
            pattern: PatternSpec::default(),
            alignment: Alignment::Own,
            shift: Point::default(),
        }
    }
}
