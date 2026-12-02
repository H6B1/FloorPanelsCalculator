//! The whole calculation: from a floor plan and settings to packs and cost.

use std::fmt;

use crate::floor::{Floor, FloorError};
use crate::layout::{Layout, LayoutError, MAX_PANELS, Warning, lay_straight};
use crate::panel::{PanelSpec, PanelSpecError};
use crate::pattern::{PatternError, StraightPattern};
use crate::plan::Plan;
use crate::regions::regions;
use crate::settings::{OffsetMode, PriceUnit, Settings};
use crate::summary::{Summary, SummaryError};

/// The calculation for one region of the plan.
#[derive(Debug, Clone, PartialEq)]
pub struct RegionEstimate {
    /// "Region 1", "Region 2" and so on, in the order of [`regions`].
    pub name: String,
    /// Direction of the rows. The layout is turned by minus this angle.
    pub direction_deg: f64,
    /// The panels, in pattern coordinates (see [`Floor`]).
    pub layout: Layout,
    /// Short pieces and narrow rows.
    pub warnings: Vec<Warning>,
    /// Area covered by panels, in square metres.
    pub floor_area_m2: f64,
}

/// The calculation for the whole plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// One entry per region.
    pub regions: Vec<RegionEstimate>,
    /// The panel product.
    pub panel: PanelSpec,
    /// The pattern used in every room.
    pub pattern: StraightPattern,
    /// Totals over all regions.
    pub summary: Summary,
    /// Price of all packs, if a price was given.
    pub cost: Option<f64>,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq)]
pub enum EstimateError {
    /// The plan has no outline, or no area inside it.
    NoRegions,
    /// The panel description is wrong.
    Panel(PanelSpecError),
    /// The pattern is wrong.
    Pattern(PatternError),
    /// A region cannot be floored.
    Region {
        /// Name of the region.
        name: String,
        /// What is wrong.
        error: FloorError,
    },
    /// Too many panels.
    Layout(LayoutError),
    /// The spare percentage is wrong.
    Summary(SummaryError),
    /// A minimum size is negative or not a number.
    InvalidMinimum,
    /// The price is negative or not a number.
    InvalidPrice,
}

impl fmt::Display for EstimateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRegions => f.write_str("Draw the outline of the floor plan first."),
            Self::Panel(error) => error.fmt(f),
            Self::Pattern(error) => error.fmt(f),
            Self::Region { name, error } => write!(f, "{name}: {error}"),
            Self::Layout(error) => error.fmt(f),
            Self::Summary(error) => error.fmt(f),
            Self::InvalidMinimum => f.write_str("Minimum sizes must be zero or more."),
            Self::InvalidPrice => f.write_str("The price must be zero or more."),
        }
    }
}

/// Lays panels in every region of the plan and adds up what has to be bought.
///
/// Every region is laid on its own, starting in its own corner. Doors do not yet
/// join regions.
pub fn estimate(plan: &Plan, settings: &Settings) -> Result<Estimate, EstimateError> {
    let found = regions(plan);
    if found.is_empty() {
        return Err(EstimateError::NoRegions);
    }
    let not_negative = |value: f64| value.is_finite() && value >= 0.0;
    if !not_negative(settings.min_piece_mm) || !not_negative(settings.min_row_width_mm) {
        return Err(EstimateError::InvalidMinimum);
    }
    if settings
        .price
        .as_ref()
        .is_some_and(|price| !not_negative(price.amount))
    {
        return Err(EstimateError::InvalidPrice);
    }
    let panel = PanelSpec::new(
        settings.panel_length_mm,
        settings.panel_width_mm,
        settings.panels_per_pack,
    )
    .map_err(EstimateError::Panel)?;
    let offsets = &settings.row_offsets_mm;
    let pattern = match settings.offset_mode {
        OffsetMode::FromPreviousRow => StraightPattern::from_steps(offsets),
        OffsetMode::FromFirstRow => StraightPattern::new(offsets.clone()),
    }
    .map_err(EstimateError::Pattern)?;

    let mut estimates = Vec::new();
    let (mut panels, mut cut_panels, mut floor_area_mm2) = (0, 0, 0.0);
    for (index, region) in found.iter().enumerate() {
        let name = format!("Region {}", index + 1);
        let floor = Floor::from_polygon(
            &region.shape,
            settings.wall_gap_mm,
            settings.row_direction_deg,
        )
        .map_err(|error| EstimateError::Region {
            name: name.clone(),
            error,
        })?;
        let layout = lay_straight(&floor, &panel, &pattern, None).map_err(EstimateError::Layout)?;

        panels += layout.panels.len();
        if panels > MAX_PANELS {
            return Err(EstimateError::Layout(LayoutError::TooManyPanels));
        }
        cut_panels += layout.panels.iter().filter(|p| p.is_cut()).count();
        floor_area_mm2 += floor.area_mm2();

        estimates.push(RegionEstimate {
            name,
            direction_deg: floor.direction_deg(),
            warnings: layout.warnings(settings.min_piece_mm, settings.min_row_width_mm),
            floor_area_m2: floor.area_mm2() / 1_000_000.0,
            layout,
        });
    }

    let summary = Summary::new(
        &panel,
        panels,
        cut_panels,
        floor_area_mm2,
        settings.spare_percent,
    )
    .map_err(EstimateError::Summary)?;
    // Only whole packs can be bought, also when the price is per square metre.
    let cost = settings.price.as_ref().map(|price| match price.per {
        PriceUnit::Pack => price.amount * summary.packs as f64,
        PriceUnit::SquareMetre => price.amount * summary.bought_area_m2,
    });

    Ok(Estimate {
        regions: estimates,
        panel,
        pattern,
        summary,
        cost,
    })
}
