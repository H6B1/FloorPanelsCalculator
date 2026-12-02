//! Placing panels on the floor.

use std::fmt;

use geo::Area as _;
use geo::{BooleanOps, LineString, Polygon};

use crate::area::{Area, bounds_of};
use crate::geometry::{EPSILON_MM, Point, Rect};
use crate::panel::PanelSpec;
use crate::pattern::StraightPattern;

/// The largest number of panels that is calculated.
///
/// A mistyped size (metres instead of millimetres) could otherwise ask for
/// millions of panels and freeze the browser.
pub const MAX_PANELS: usize = 20_000;

/// Differences smaller than this are rounding errors, not cuts.
const CUT_TOLERANCE_MM: f64 = 0.01;
/// The same for areas.
const AREA_TOLERANCE_MM2: f64 = 1.0;

/// A part of a panel that stays on the floor.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// Corners of the part, in pattern coordinates.
    pub outline: Vec<Point>,
    /// The smallest rectangle around it. Its `length` is along the panel.
    pub bounds: Rect,
    /// Area in square millimetres.
    pub area_mm2: f64,
}

/// One physical panel placed on the floor.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedPanel {
    /// Row number in this room, starting at 0 for the first row.
    pub row: usize,
    /// Row number on the pattern grid. It can be negative, because the grid
    /// continues above the first row of the room. Together with `column` it
    /// names the panel, even when another room is laid on the same grid.
    pub lattice_row: i64,
    /// Number of the panel in its row; 0 is the panel at the grid origin.
    pub column: i64,
    /// The smallest rectangle around the whole panel, including any part that
    /// will be cut off. For plain rectangular panels this is the panel itself.
    pub panel: Rect,
    /// The corners of the whole panel, in pattern coordinates. Four corners for a
    /// rectangle; chevron panels are parallelograms.
    pub shape: Vec<Point>,
    /// Area of the whole panel in square millimetres.
    pub panel_area_mm2: f64,
    /// The parts that stay on the floor; the rest of `panel` is offcut. Usually
    /// one. A panel lying across a notch in a wall can have two.
    pub pieces: Vec<Piece>,
}

impl PlacedPanel {
    /// True if some of the panel has to be cut off.
    pub fn is_cut(&self) -> bool {
        let used: f64 = self.pieces.iter().map(|piece| piece.area_mm2).sum();
        used < self.panel_area_mm2 - AREA_TOLERANCE_MM2
    }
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
    /// A piece is narrower than the minimum.
    NarrowRow {
        /// Row number, starting at 0.
        row: usize,
        /// Width of the piece.
        width_mm: f64,
    },
}

/// The result of placing panels on one floor.
#[derive(Debug, Clone, Default, PartialEq)]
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

/// Places panels in rows on a grid.
///
/// `origin` is the corner of the first panel of the first row (in pattern
/// coordinates, see [`Area`]). Rooms laid with the same origin line up with
/// each other. Without an origin, the grid starts at the top left of the floor.
pub fn lay_straight(
    floor: &Area,
    spec: &PanelSpec,
    pattern: &StraightPattern,
    origin: Option<Point>,
) -> Result<Layout, LayoutError> {
    let bounds = floor.bounds();
    let length = spec.length_mm();
    let width = spec.width_mm();

    // Estimate the size before doing any work. A row can need one panel more
    // than its length suggests, because it is cut at both ends.
    let rows_needed = (bounds.width / width).ceil();
    let panels_per_row = (bounds.length / length).ceil() + 1.0;
    if rows_needed * panels_per_row > MAX_PANELS as f64 {
        return Err(LayoutError::TooManyPanels);
    }

    let origin = origin.unwrap_or_else(|| natural_origin(floor));
    // The tiny addition stops 2.9999999999 from being rounded down to 2.
    let first_lattice_row = ((bounds.y - origin.y) / width + 1e-9).floor() as i64;

    let mut panels = Vec::new();
    let mut row = 0;
    // Positions are calculated by multiplying, not by adding repeatedly, so
    // rounding errors do not build up.
    loop {
        let lattice_row = first_lattice_row + row as i64;
        let y = origin.y + lattice_row as f64 * width;
        if y >= bounds.bottom() - EPSILON_MM {
            break;
        }

        // The joints of this row, and the first panel that reaches the floor.
        let shift = pattern
            .offset_for_lattice_row(lattice_row)
            .rem_euclid(length);
        let row_start = origin.x + shift;
        let mut column = ((bounds.x - row_start) / length + 1e-9).floor() as i64;
        loop {
            let x = row_start + column as f64 * length;
            if x >= bounds.right() - EPSILON_MM {
                break;
            }
            let panel = Rect {
                x,
                y,
                length,
                width,
            };
            let shape = vec![
                Point::new(panel.x, panel.y),
                Point::new(panel.right(), panel.y),
                Point::new(panel.right(), panel.bottom()),
                Point::new(panel.x, panel.bottom()),
            ];
            let pieces = cut_to_floor(&shape, panel, floor);
            if !pieces.is_empty() {
                panels.push(PlacedPanel {
                    row,
                    lattice_row,
                    column,
                    panel,
                    shape,
                    panel_area_mm2: panel.area_mm2(),
                    pieces,
                });
            }
            column += 1;
        }
        row += 1;
    }

    Ok(Layout { panels, rows: row })
}

/// The corner where a pattern starts when it is not told otherwise.
pub fn natural_origin(floor: &Area) -> Point {
    let bounds = floor.bounds();
    Point::new(bounds.x, bounds.y)
}

/// The parts of a panel with the given `corners` that lie on the floor. `bounds` is
/// the smallest rectangle around the panel.
pub(crate) fn cut_to_floor(corners: &[Point], bounds: Rect, floor: &Area) -> Vec<Piece> {
    // Quick check first: far from the floor means no work to do.
    if bounds.intersection(&floor.bounds()).is_none() {
        return Vec::new();
    }
    let ring: Vec<(f64, f64)> = corners.iter().map(|c| (c.x, c.y)).collect();
    let shape = Polygon::new(LineString::from(ring), Vec::new());

    floor
        .shape()
        .intersection(&shape)
        .0
        .iter()
        .filter_map(|part| {
            // The last point of a ring repeats the first one.
            let mut outline: Vec<Point> = part
                .exterior()
                .points()
                .map(|p| Point::new(p.x(), p.y()).tidy())
                .collect();
            outline.pop();
            let bounds = bounds_of(outline.iter().copied())?;
            let area_mm2 = part.unsigned_area();
            // Slivers are leftovers of rounding.
            (area_mm2 >= AREA_TOLERANCE_MM2).then_some(Piece {
                outline,
                bounds,
                area_mm2,
            })
        })
        .collect()
}

impl Layout {
    /// Lists short pieces and narrow rows.
    pub fn warnings(&self, min_piece_mm: f64, min_row_width_mm: f64) -> Vec<Warning> {
        let mut warnings = Vec::new();
        let mut last_narrow_row = None;

        for placed in &self.panels {
            let row = placed.row;
            for piece in &placed.pieces {
                let Rect { length, width, .. } = piece.bounds;

                // Each narrow row is reported once, not once per panel.
                if width < min_row_width_mm - CUT_TOLERANCE_MM && last_narrow_row != Some(row) {
                    last_narrow_row = Some(row);
                    warnings.push(Warning::NarrowRow {
                        row,
                        width_mm: width,
                    });
                }

                let is_cut_short = length < placed.panel.length - CUT_TOLERANCE_MM;
                if is_cut_short && length < min_piece_mm - CUT_TOLERANCE_MM {
                    warnings.push(Warning::ShortPiece {
                        row,
                        length_mm: length,
                    });
                }
            }
        }
        warnings
    }
}
