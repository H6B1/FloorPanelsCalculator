//! Placing panels on the floor.

use std::fmt;

use crate::geometry::{EPSILON_MM, Rect};
use crate::panel::PanelSpec;
use crate::pattern::StraightPattern;
use crate::room::Room;

/// The largest layout that is calculated.
///
/// A mistyped size (metres instead of millimetres) could otherwise ask for
/// millions of panels and freeze the browser.
pub const MAX_PANELS: usize = 20_000;

/// One physical panel placed on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedPanel {
    /// Row number, starting at 0 for the top row.
    pub row: usize,
    /// The whole panel, including any part that will be cut off.
    pub panel: Rect,
    /// The part that stays on the floor. The rest of `panel` is offcut.
    pub piece: Rect,
}

/// Something the user should look at. The layout is still calculated.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warning {
    /// A cut piece is shorter than the minimum.
    ShortPiece {
        /// Row number, starting at 0.
        row: usize,
        /// Length of the piece.
        length_mm: f64,
    },
    /// A row is narrower than the minimum.
    NarrowRow {
        /// Row number, starting at 0.
        row: usize,
        /// Width of the row.
        width_mm: f64,
    },
}

/// The result of placing panels in a room.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// Every panel that has a part on the floor, row by row, left to right.
    pub panels: Vec<PlacedPanel>,
    /// Number of rows.
    pub rows: usize,
}

/// Why panels could not be placed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    /// The layout would need more than [`MAX_PANELS`] panels.
    TooManyPanels,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyPanels => write!(
                f,
                "More than {MAX_PANELS} panels would be needed. Check that all sizes are in millimetres."
            ),
        }
    }
}

/// Places panels in rows along the X axis, starting at the top of the floor.
pub fn lay_straight(
    room: &Room,
    spec: &PanelSpec,
    pattern: &StraightPattern,
) -> Result<Layout, LayoutError> {
    let floor = room.floor();
    let length = spec.length_mm();
    let width = spec.width_mm();

    // Estimate the size before doing any work. A row can need one panel more
    // than its length suggests, because it is cut at both ends.
    let rows_needed = (floor.width / width).ceil();
    let panels_per_row = (floor.length / length).ceil() + 1.0;
    if rows_needed * panels_per_row > MAX_PANELS as f64 {
        return Err(LayoutError::TooManyPanels);
    }

    let mut panels = Vec::new();
    let mut row = 0;
    // Positions are calculated by multiplying, not by adding repeatedly, so
    // rounding errors do not build up.
    while floor.y + row as f64 * width < floor.bottom() - EPSILON_MM {
        let y = floor.y + row as f64 * width;

        // Only the part of the offset within one panel length matters.
        // `rem_euclid` also turns negative offsets into positive ones.
        let shift = pattern.offset_for_row(row).rem_euclid(length);
        // A shifted row starts one panel further left, to fill the gap.
        let start = if shift > EPSILON_MM {
            floor.x + shift - length
        } else {
            floor.x
        };

        let mut column = 0;
        while start + column as f64 * length < floor.right() - EPSILON_MM {
            let panel = Rect {
                x: start + column as f64 * length,
                y,
                length,
                width,
            };
            // `if let` runs only when part of the panel is on the floor.
            if let Some(piece) = panel.intersection(&floor) {
                panels.push(PlacedPanel { row, panel, piece });
            }
            column += 1;
        }
        row += 1;
    }

    Ok(Layout { panels, rows: row })
}

impl Layout {
    /// Lists short pieces and narrow rows.
    pub fn warnings(&self, min_piece_mm: f64, min_row_width_mm: f64) -> Vec<Warning> {
        let mut warnings = Vec::new();
        let mut last_narrow_row = None;

        for placed in &self.panels {
            let PlacedPanel { row, panel, piece } = *placed;

            // Each narrow row is reported once, not once per panel.
            if piece.width < min_row_width_mm - EPSILON_MM && last_narrow_row != Some(row) {
                last_narrow_row = Some(row);
                warnings.push(Warning::NarrowRow {
                    row,
                    width_mm: piece.width,
                });
            }

            let is_cut_short = piece.length < panel.length - EPSILON_MM;
            if is_cut_short && piece.length < min_piece_mm - EPSILON_MM {
                warnings.push(Warning::ShortPiece {
                    row,
                    length_mm: piece.length,
                });
            }
        }
        warnings
    }
}
