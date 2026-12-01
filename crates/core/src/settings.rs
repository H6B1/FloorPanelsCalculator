//! Everything the user chooses besides the floor plan.

use serde::{Deserialize, Serialize};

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

/// The price of the product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Price {
    /// Amount of money.
    pub amount: f64,
    /// What the amount buys.
    pub per: PriceUnit,
    /// Currency code, such as `EUR`. Amounts are never converted.
    pub currency: String,
}

/// Product, pattern and calculation rules. Lengths are in millimetres.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    /// Panel length.
    pub panel_length_mm: f64,
    /// Panel width.
    pub panel_width_mm: f64,
    /// Panels in one pack.
    pub panels_per_pack: u32,
    /// Free space along every wall.
    pub wall_gap_mm: f64,
    /// Row offsets, read according to `offset_mode`.
    pub row_offsets_mm: Vec<f64>,
    /// How the row offsets are measured.
    pub offset_mode: OffsetMode,
    /// Direction of the rows: 0 is left to right, 90 top to bottom.
    pub row_direction_deg: f64,
    /// Extra panels to buy, in percent.
    pub spare_percent: f64,
    /// Shorter end pieces are reported.
    pub min_piece_mm: f64,
    /// Narrower rows are reported.
    pub min_row_width_mm: f64,
    /// Price, if known.
    pub price: Option<Price>,
}

impl Default for Settings {
    /// Starting values. The panel size is only an example.
    fn default() -> Self {
        Self {
            panel_length_mm: 1285.0,
            panel_width_mm: 192.0,
            panels_per_pack: 8,
            wall_gap_mm: 5.0,
            row_offsets_mm: vec![0.0, 345.0, 310.0],
            offset_mode: OffsetMode::FromPreviousRow,
            row_direction_deg: 0.0,
            spare_percent: 5.0,
            min_piece_mm: 300.0,
            min_row_width_mm: 50.0,
            price: None,
        }
    }
}
