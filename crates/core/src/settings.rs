//! What the user chooses for the whole project, and what a floor is made of.

use serde::{Deserialize, Serialize};

use crate::geometry::{Mirror, Point, rotate};

/// What the numbers of the row offsets are measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffsetMode {
    /// Each number is measured from the row before it.
    FromPreviousRow,
    /// Each number is measured from the start of the floor, like row 1.
    FromFirstRow,
}

/// What a price is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceUnit {
    /// One pack.
    Pack,
    /// One square metre.
    SquareMetre,
}

/// The price of a product. The currency is a preference of the person using the
/// program, not part of the project; amounts are never converted.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Price {
    /// Amount of money.
    pub amount: f64,
    /// What the amount buys.
    pub per: PriceUnit,
}

/// A panel product, as printed on its pack. Lengths are in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Product {
    /// Panel length.
    pub length_mm: f64,
    /// Panel width.
    pub width_mm: f64,
    /// Panels in one pack.
    pub panels_per_pack: u32,
    /// Price, if known.
    pub price: Option<Price>,
}

impl Default for Product {
    /// Starting values. The panel size is only an example.
    fn default() -> Self {
        Self {
            length_mm: 1285.0,
            width_mm: 192.0,
            panels_per_pack: 8,
            price: None,
        }
    }
}

/// The corner of a floor where laying starts, as seen on the plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartCorner {
    /// The top left corner of the plan.
    #[default]
    TopLeft,
    /// The top right corner.
    TopRight,
    /// The bottom left corner.
    BottomLeft,
    /// The bottom right corner.
    BottomRight,
}

impl StartCorner {
    /// How a floor whose rows run in `direction_deg` has to be turned over so
    /// that this corner becomes the top left one in the frame of the rows.
    ///
    /// Rows run from the starting corner away from it, and later rows stack away
    /// from it too.
    pub fn mirror(self, direction_deg: f64) -> Mirror {
        // A vector from the middle of the floor to the corner, on the plan.
        let (to_x, to_y) = match self {
            Self::TopLeft => (-1.0, -1.0),
            Self::TopRight => (1.0, -1.0),
            Self::BottomLeft => (-1.0, 1.0),
            Self::BottomRight => (1.0, 1.0),
        };
        // The same vector in the frame of the rows.
        let turned = rotate(Point::new(to_x, to_y), -direction_deg);
        Mirror {
            x: turned.x > 1e-3,
            y: turned.y > 1e-3,
        }
    }
}

/// How the panels of a floor are arranged.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PatternSpec {
    /// Row offsets, read according to `offset_mode`.
    pub row_offsets_mm: Vec<f64>,
    /// How the row offsets are measured.
    pub offset_mode: OffsetMode,
    /// Direction of the rows: 0 is left to right, 90 top to bottom.
    pub row_direction_deg: f64,
    /// Where laying starts.
    #[serde(default)]
    pub start_corner: StartCorner,
}

impl Default for PatternSpec {
    fn default() -> Self {
        Self {
            row_offsets_mm: vec![0.0, 345.0, 310.0],
            offset_mode: OffsetMode::FromPreviousRow,
            row_direction_deg: 0.0,
            start_corner: StartCorner::TopLeft,
        }
    }
}

/// Rules and choices for the whole project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Free space along every wall.
    pub wall_gap_mm: f64,
    /// Extra panels to buy, in percent.
    pub spare_percent: f64,
    /// Shorter end pieces are reported.
    pub min_piece_mm: f64,
    /// Narrower rows are reported.
    pub min_row_width_mm: f64,
    /// Width of a saw cut. Material lost with every cut when panels are reused.
    #[serde(default = "default_kerf")]
    pub saw_kerf_mm: f64,
}

fn default_kerf() -> f64 {
    2.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            wall_gap_mm: 5.0,
            spare_percent: 5.0,
            min_piece_mm: 300.0,
            min_row_width_mm: 50.0,
            saw_kerf_mm: 2.0,
        }
    }
}
