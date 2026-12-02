//! Between the text typed into forms and the engine's numbers.
//!
//! There is no browser code here, so all of it can be tested with `cargo test`.

use floor_core::Settings;

/// The rules form exactly as typed. Everything is text until it has been
/// checked.
#[derive(Debug, Clone, PartialEq)]
pub struct FormValues {
    pub wall_gap: String,
    pub spare_percent: String,
    pub min_piece: String,
    pub min_row_width: String,
    pub saw_kerf: String,
}

impl Default for FormValues {
    fn default() -> Self {
        Self::from_settings(&Settings::default())
    }
}

impl FormValues {
    /// The form that shows the given settings, used after loading a project.
    pub fn from_settings(settings: &Settings) -> Self {
        Self {
            wall_gap: settings.wall_gap_mm.to_string(),
            spare_percent: settings.spare_percent.to_string(),
            min_piece: settings.min_piece_mm.to_string(),
            min_row_width: settings.min_row_width_mm.to_string(),
            saw_kerf: settings.saw_kerf_mm.to_string(),
        }
    }

    /// Reads the numbers. The error is a message naming the wrong field.
    ///
    /// Whether the numbers make sense (for example a spare above 100 %) is checked
    /// by the engine.
    pub fn to_settings(&self) -> Result<Settings, String> {
        // The `?` after a line means: if this step failed, stop here and return
        // its error.
        Ok(Settings {
            wall_gap_mm: number("Wall gap", &self.wall_gap)?,
            spare_percent: number("Spare", &self.spare_percent)?,
            min_piece_mm: number("Minimum end piece", &self.min_piece)?,
            min_row_width_mm: number("Minimum row width", &self.min_row_width)?,
            saw_kerf_mm: number("Saw cut width", &self.saw_kerf)?,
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
pub fn whole_number(name: &str, text: &str) -> Result<u32, String> {
    text.trim()
        .parse()
        .map_err(|_| format!("{name}: enter a whole number."))
}

/// Reads numbers separated by spaces or semicolons, such as `0 345 655`.
///
/// A comma at the end of a number is ignored, so `0, 345, 655` also works.
pub fn number_list(name: &str, text: &str) -> Result<Vec<f64>, String> {
    text.split(|c: char| c.is_whitespace() || c == ';')
        .map(|part| part.trim_end_matches(','))
        .filter(|part| !part.is_empty())
        .map(|part| number(name, part))
        .collect()
}

/// A number without a pointless ".00", for showing in a field.
pub fn trimmed(value: f64) -> String {
    trimmed_to(value, 2)
}

/// A number with at most `decimals` decimals, without trailing zeros.
pub fn trimmed_to(value: f64, decimals: usize) -> String {
    // Adding 0.0 turns "-0" into "0".
    let text = format!("{:.decimals$}", value + 0.0);
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    };
    if text == "-0" {
        String::from("0")
    } else {
        text
    }
}

// Tests are in `calculation/tests.rs`.
#[cfg(test)]
mod tests;
