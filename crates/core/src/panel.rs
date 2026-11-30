//! The panel product the user is going to lay.

use std::fmt;

/// Square millimetres in one square metre (1000 mm x 1000 mm).
const MM2_PER_M2: f64 = 1_000_000.0;

/// Description of one panel product, as printed on its pack.
///
/// A value of this type is always valid: the only way to create it is
/// [`PanelSpec::new`], which rejects impossible numbers. Code that receives a
/// `PanelSpec` therefore does not need to check it again.
///
/// The fields are private (no `pub`) to keep that promise. They are read through
/// the methods below.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PanelSpec {
    length_mm: f64,
    width_mm: f64,
    panels_per_pack: u32,
}

/// Why a [`PanelSpec`] could not be created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelSpecError {
    /// The length is zero, negative or not a number.
    InvalidLength,
    /// The width is zero, negative or not a number.
    InvalidWidth,
    /// A pack must contain at least one panel.
    EmptyPack,
}

/// `Display` turns the error into a message that can be shown to the user.
impl fmt::Display for PanelSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidLength => "Panel length must be greater than zero.",
            Self::InvalidWidth => "Panel width must be greater than zero.",
            Self::EmptyPack => "A pack must contain at least one panel.",
        };
        f.write_str(message)
    }
}

impl PanelSpec {
    /// Checks the values and creates a panel description.
    ///
    /// `Result` means "either a value or an error". The caller has to handle
    /// both, so bad input cannot be ignored by accident.
    pub fn new(
        length_mm: f64,
        width_mm: f64,
        panels_per_pack: u32,
    ) -> Result<Self, PanelSpecError> {
        if !is_positive(length_mm) {
            return Err(PanelSpecError::InvalidLength);
        }
        if !is_positive(width_mm) {
            return Err(PanelSpecError::InvalidWidth);
        }
        if panels_per_pack == 0 {
            return Err(PanelSpecError::EmptyPack);
        }
        Ok(Self {
            length_mm,
            width_mm,
            panels_per_pack,
        })
    }

    /// Panel length in millimetres.
    pub fn length_mm(&self) -> f64 {
        self.length_mm
    }

    /// Panel width in millimetres.
    pub fn width_mm(&self) -> f64 {
        self.width_mm
    }

    /// Number of panels in one pack.
    pub fn panels_per_pack(&self) -> u32 {
        self.panels_per_pack
    }

    /// Area of one panel in square metres.
    pub fn panel_area_m2(&self) -> f64 {
        self.length_mm * self.width_mm / MM2_PER_M2
    }

    /// Area of one pack in square metres, to compare with the pack label.
    pub fn pack_area_m2(&self) -> f64 {
        self.panel_area_m2() * f64::from(self.panels_per_pack)
    }
}

/// True for ordinary numbers above zero (rejects infinity and "not a number").
fn is_positive(value: f64) -> bool {
    value.is_finite() && value > 0.0
}
