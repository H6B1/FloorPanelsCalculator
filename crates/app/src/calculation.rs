//! Between the text typed into the form and the engine's [`Settings`].
//!
//! There is no browser code here, so all of it can be tested with `cargo test`.

pub use floor_core::{OffsetMode, PriceUnit};
use floor_core::{Price, Settings};

/// The currency chosen when a project has no price yet.
pub const DEFAULT_CURRENCY: &str = "EUR";

/// The form exactly as typed. Everything is text until it has been checked.
#[derive(Debug, Clone, PartialEq)]
pub struct FormValues {
    pub panel_length: String,
    pub panel_width: String,
    pub panels_per_pack: String,
    pub wall_gap: String,
    pub row_offsets: String,
    pub offset_mode: OffsetMode,
    pub row_direction: String,
    pub spare_percent: String,
    pub min_piece: String,
    pub min_row_width: String,
    /// Empty if the price is unknown.
    pub price: String,
    pub price_per: PriceUnit,
    pub currency: String,
}

impl Default for FormValues {
    fn default() -> Self {
        Self::from_settings(&Settings::default())
    }
}

impl FormValues {
    /// The form that shows the given settings, used after loading a project.
    pub fn from_settings(settings: &Settings) -> Self {
        let offsets: Vec<String> = settings
            .row_offsets_mm
            .iter()
            .map(|offset| offset.to_string())
            .collect();
        let price = settings.price.as_ref();

        Self {
            panel_length: settings.panel_length_mm.to_string(),
            panel_width: settings.panel_width_mm.to_string(),
            panels_per_pack: settings.panels_per_pack.to_string(),
            wall_gap: settings.wall_gap_mm.to_string(),
            row_offsets: offsets.join(" "),
            offset_mode: settings.offset_mode,
            row_direction: settings.row_direction_deg.to_string(),
            spare_percent: settings.spare_percent.to_string(),
            min_piece: settings.min_piece_mm.to_string(),
            min_row_width: settings.min_row_width_mm.to_string(),
            price: price.map(|p| p.amount.to_string()).unwrap_or_default(),
            price_per: price.map_or(PriceUnit::Pack, |p| p.per),
            currency: price.map_or_else(|| DEFAULT_CURRENCY.to_string(), |p| p.currency.clone()),
        }
    }

    /// Reads the numbers. The error is a message naming the wrong field.
    ///
    /// Whether the numbers make sense (for example a panel length above zero) is
    /// checked by the engine.
    pub fn to_settings(&self) -> Result<Settings, String> {
        // The `?` after a line means: if this step failed, stop here and return
        // its error.
        let price = if self.price.trim().is_empty() {
            None
        } else {
            Some(Price {
                amount: number("Price", &self.price)?,
                per: self.price_per,
                currency: self.currency.clone(),
            })
        };
        Ok(Settings {
            panel_length_mm: number("Panel length", &self.panel_length)?,
            panel_width_mm: number("Panel width", &self.panel_width)?,
            panels_per_pack: whole_number("Panels per pack", &self.panels_per_pack)?,
            wall_gap_mm: number("Wall gap", &self.wall_gap)?,
            row_offsets_mm: number_list("Row offsets", &self.row_offsets)?,
            offset_mode: self.offset_mode,
            row_direction_deg: number("Row direction", &self.row_direction)?,
            spare_percent: number("Spare", &self.spare_percent)?,
            min_piece_mm: number("Minimum end piece", &self.min_piece)?,
            min_row_width_mm: number("Minimum row width", &self.min_row_width)?,
            price,
        })
    }
}

/// Reads a number. Both `34.5` and `34,5` are accepted.
pub fn number(name: &str, text: &str) -> Result<f64, String> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        // "inf" and "nan" are numbers to Rust, but not to a person.
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("{name}: enter a number."))
}

/// Reads a whole number that cannot be negative.
fn whole_number(name: &str, text: &str) -> Result<u32, String> {
    text.trim()
        .parse()
        .map_err(|_| format!("{name}: enter a whole number."))
}

/// Reads numbers separated by spaces or semicolons, such as `0 345 655`.
///
/// A comma at the end of a number is ignored, so `0, 345, 655` also works.
fn number_list(name: &str, text: &str) -> Result<Vec<f64>, String> {
    text.split(|c: char| c.is_whitespace() || c == ';')
        .map(|part| part.trim_end_matches(','))
        .filter(|part| !part.is_empty())
        .map(|part| number(name, part))
        .collect()
}

// Tests are in `calculation/tests.rs`.
#[cfg(test)]
mod tests;
