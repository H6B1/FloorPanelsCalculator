//! The unit in which lengths are shown and typed.
//!
//! Everything inside the program is in millimetres. This only changes what the
//! person sees: field contents, labels and results.

use crate::calculation::trimmed_to;

/// A unit of length.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Units {
    #[default]
    Millimetres,
    Centimetres,
    Metres,
    Inches,
}

/// Millimetres in one inch.
const MM_PER_INCH: f64 = 25.4;

impl Units {
    /// Every unit, in the order they are offered.
    pub const ALL: [Units; 4] = [
        Units::Millimetres,
        Units::Centimetres,
        Units::Metres,
        Units::Inches,
    ];

    /// The short name, such as `mm`.
    pub fn label(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Centimetres => "cm",
            Self::Metres => "m",
            Self::Inches => "in",
        }
    }

    /// The name in a list.
    pub fn name(self) -> &'static str {
        match self {
            Self::Millimetres => "Millimetres (mm)",
            Self::Centimetres => "Centimetres (cm)",
            Self::Metres => "Metres (m)",
            Self::Inches => "Inches (in)",
        }
    }

    /// Finds a unit by its short name. Anything unknown gives millimetres.
    pub fn from_label(text: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|unit| unit.label() == text)
            .unwrap_or_default()
    }

    /// How many millimetres are in one of this unit.
    fn mm_per_unit(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Centimetres => 10.0,
            Self::Metres => 1000.0,
            Self::Inches => MM_PER_INCH,
        }
    }

    /// A length in millimetres, as a number in this unit.
    pub fn in_unit(self, mm: f64) -> f64 {
        mm / self.mm_per_unit()
    }

    /// A number in this unit, as a length in millimetres.
    pub fn to_mm(self, value: f64) -> f64 {
        value * self.mm_per_unit()
    }

    /// Decimals shown in fields, where exact values matter.
    fn field_decimals(self) -> usize {
        match self {
            Self::Millimetres | Self::Centimetres => 2,
            Self::Metres => 4,
            Self::Inches => 3,
        }
    }

    /// Decimals shown in labels, where a rough value is enough.
    fn label_decimals(self) -> usize {
        match self {
            Self::Millimetres => 0,
            Self::Centimetres | Self::Inches => 1,
            Self::Metres => 2,
        }
    }

    /// A length for a field: only the number, without a pointless decimal part.
    pub fn field(self, mm: f64) -> String {
        trimmed_to(self.in_unit(mm), self.field_decimals())
    }

    /// A length for a label: the number and the unit.
    pub fn short(self, mm: f64) -> String {
        format!(
            "{} {}",
            trimmed_to(self.in_unit(mm), self.label_decimals()),
            self.label()
        )
    }
}

// Tests are in `units/tests.rs`.
#[cfg(test)]
mod tests;
