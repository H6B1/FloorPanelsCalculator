//! How panels are arranged.

use std::fmt;

/// Panels in parallel rows, with end joints shifted from row to row.
///
/// Each number says how far to the right the joints of a row are shifted,
/// measured from the left side of the floor. The list repeats:
///
/// | Offsets           | Meaning                                  |
/// |-------------------|------------------------------------------|
/// | `[0]`             | all joints in line                       |
/// | `[0, L / 2]`      | half-panel ("brick") pattern             |
/// | `[0, 345, 655]`   | three rows, then the same three again    |
///
/// The values are positions, not steps. Rows shifted by 345 mm and then by a
/// further 310 mm are written as `[0, 345, 655]`.
#[derive(Debug, Clone, PartialEq)]
pub struct StraightPattern {
    row_offsets_mm: Vec<f64>,
}

/// Why a [`StraightPattern`] could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternError {
    /// The list of offsets is empty.
    NoRows,
    /// An offset is infinite or not a number.
    InvalidOffset,
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::NoRows => "Enter at least one row offset.",
            Self::InvalidOffset => "Row offsets must be ordinary numbers.",
        };
        f.write_str(message)
    }
}

impl StraightPattern {
    /// Creates a pattern from the joint position of each row in one repeat.
    pub fn new(row_offsets_mm: Vec<f64>) -> Result<Self, PatternError> {
        if row_offsets_mm.is_empty() {
            return Err(PatternError::NoRows);
        }
        if row_offsets_mm.iter().any(|offset| !offset.is_finite()) {
            return Err(PatternError::InvalidOffset);
        }
        Ok(Self { row_offsets_mm })
    }

    /// Creates a pattern where each number is measured from the **previous**
    /// row. The first number is measured from the left side of the floor.
    ///
    /// `[0, 345, 310]` gives joints at 0, 345 and 655 mm. After the last row
    /// the list starts again at the first position.
    pub fn from_steps(steps_mm: &[f64]) -> Result<Self, PatternError> {
        let mut position = 0.0;
        let positions = steps_mm
            .iter()
            .map(|step| {
                position += step;
                position
            })
            .collect();
        Self::new(positions)
    }

    /// The offset of a row on a grid that also has rows before the first one.
    /// Row 0 is the first of the list, row -1 the last, and so on.
    pub fn offset_for_lattice_row(&self, row: i64) -> f64 {
        let count = self.row_offsets_mm.len() as i64;
        self.row_offsets_mm[row.rem_euclid(count) as usize]
    }

    /// The joint position of each row in one repeat.
    pub fn positions_mm(&self) -> &[f64] {
        &self.row_offsets_mm
    }

    /// The offset of a row. Rows are numbered from 0, and the list repeats.
    pub fn offset_for_row(&self, row: usize) -> f64 {
        // `%` is the remainder, so with 3 offsets row 3 uses offset 0 again.
        self.row_offsets_mm[row % self.row_offsets_mm.len()]
    }
}
