//! How much material to buy.

use std::fmt;

use crate::geometry::EPSILON_MM;
use crate::layout::Layout;
use crate::panel::PanelSpec;
use crate::room::Room;

/// Totals for one layout, **without** reusing offcuts: every placed panel is
/// counted as one new panel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Summary {
    /// Panels placed on the floor.
    pub panels: usize,
    /// Placed panels that have to be cut.
    pub cut_panels: usize,
    /// Extra panels kept as spares.
    pub spare_panels: usize,
    /// Whole packs to buy.
    pub packs: usize,
    /// Area covered by panels, in square metres.
    pub floor_area_m2: f64,
    /// Area of all bought packs, in square metres.
    pub bought_area_m2: f64,
}

/// Why a [`Summary`] could not be calculated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryError {
    /// The spare percentage is outside 0 to 100.
    InvalidSparePercent,
}

impl fmt::Display for SummaryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSparePercent => f.write_str("Spare must be between 0 and 100 %."),
        }
    }
}

impl Summary {
    /// Counts panels and packs. `spare_percent` is added to the panel count and
    /// rounded up to whole panels, then to whole packs.
    pub fn new(
        room: &Room,
        spec: &PanelSpec,
        layout: &Layout,
        spare_percent: f64,
    ) -> Result<Self, SummaryError> {
        // A range check also rejects "not a number".
        if !(0.0..=100.0).contains(&spare_percent) {
            return Err(SummaryError::InvalidSparePercent);
        }

        let panels = layout.panels.len();
        let cut_panels = layout
            .panels
            .iter()
            .filter(|placed| placed.piece.area_mm2() < placed.panel.area_mm2() - EPSILON_MM)
            .count();

        // The tiny subtraction stops a result like 5.000000001 becoming 6.
        let spare_panels = (panels as f64 * spare_percent / 100.0 - 1e-9).ceil() as usize;
        let packs = (panels + spare_panels).div_ceil(spec.panels_per_pack() as usize);

        Ok(Self {
            panels,
            cut_panels,
            spare_panels,
            packs,
            floor_area_m2: room.floor().area_mm2() / 1_000_000.0,
            bought_area_m2: packs as f64 * spec.pack_area_m2(),
        })
    }
}
