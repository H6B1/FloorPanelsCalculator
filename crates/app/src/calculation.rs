//! From the text in the form to a calculated floor.
//!
//! There is no browser code here, so all of it can be tested with `cargo test`.

use floor_core::{Layout, PanelSpec, Room, StraightPattern, Summary, Warning, lay_straight};

/// What the numbers in the row offsets field are measured from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetMode {
    /// Each number is measured from the row above it.
    FromPreviousRow,
    /// Each number is measured from the left side of the floor, like row 1.
    FromFirstRow,
}

/// The form exactly as typed. Everything is text until it has been checked.
#[derive(Debug, Clone, PartialEq)]
pub struct FormValues {
    pub room_length: String,
    pub room_width: String,
    pub wall_gap: String,
    pub panel_length: String,
    pub panel_width: String,
    pub panels_per_pack: String,
    pub row_offsets: String,
    pub offset_mode: OffsetMode,
    pub spare_percent: String,
    pub min_piece: String,
    pub min_row_width: String,
}

impl Default for FormValues {
    /// The values the form starts with. The panel size is only an example.
    fn default() -> Self {
        let text = String::from;
        Self {
            room_length: text("4000"),
            room_width: text("3000"),
            wall_gap: text("5"),
            panel_length: text("1285"),
            panel_width: text("192"),
            panels_per_pack: text("8"),
            row_offsets: text("0 345 310"),
            offset_mode: OffsetMode::FromPreviousRow,
            spare_percent: text("5"),
            min_piece: text("300"),
            min_row_width: text("50"),
        }
    }
}

/// Everything needed to draw and describe the result.
#[derive(Debug, Clone, PartialEq)]
pub struct Calculation {
    pub room: Room,
    pub panel: PanelSpec,
    pub layout: Layout,
    pub pattern: StraightPattern,
    pub summary: Summary,
    pub warnings: Vec<Warning>,
}

/// Checks the form and calculates the floor.
///
/// The error is a message for the user. The `?` after a line means: if this step
/// failed, stop here and return its error.
pub fn calculate(form: &FormValues) -> Result<Calculation, String> {
    let room = Room::new(
        number("Room length", &form.room_length)?,
        number("Room width", &form.room_width)?,
        number("Wall gap", &form.wall_gap)?,
    )
    .map_err(|error| error.to_string())?;

    let panel = PanelSpec::new(
        number("Panel length", &form.panel_length)?,
        number("Panel width", &form.panel_width)?,
        whole_number("Panels per pack", &form.panels_per_pack)?,
    )
    .map_err(|error| error.to_string())?;

    let offsets = number_list("Row offsets", &form.row_offsets)?;
    let pattern = match form.offset_mode {
        OffsetMode::FromPreviousRow => StraightPattern::from_steps(&offsets),
        OffsetMode::FromFirstRow => StraightPattern::new(offsets),
    }
    .map_err(|error| error.to_string())?;

    let min_piece = limit("Minimum end piece", &form.min_piece)?;
    let min_row_width = limit("Minimum row width", &form.min_row_width)?;
    let spare_percent = number("Spare", &form.spare_percent)?;

    let layout = lay_straight(&room, &panel, &pattern).map_err(|error| error.to_string())?;
    let summary =
        Summary::new(&room, &panel, &layout, spare_percent).map_err(|error| error.to_string())?;
    let warnings = layout.warnings(min_piece, min_row_width);

    Ok(Calculation {
        room,
        panel,
        layout,
        pattern,
        summary,
        warnings,
    })
}

/// Reads a number. Both `34.5` and `34,5` are accepted.
pub fn number(name: &str, text: &str) -> Result<f64, String> {
    text.trim()
        .replace(',', ".")
        .parse()
        .map_err(|_| format!("{name}: enter a number."))
}

/// Reads a number that cannot be negative.
fn limit(name: &str, text: &str) -> Result<f64, String> {
    let value = number(name, text)?;
    if value.is_finite() && value >= 0.0 {
        Ok(value)
    } else {
        Err(format!("{name}: enter zero or more."))
    }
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
