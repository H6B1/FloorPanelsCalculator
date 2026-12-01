//! The whole calculation: from a floor plan and settings to packs and cost.

use std::fmt;

use crate::floor::{Floor, FloorError};
use crate::geometry::Point;
use crate::layout::{Layout, LayoutError, MAX_PANELS, Warning, lay_straight, natural_origin};
use crate::panel::{PanelSpec, PanelSpecError};
use crate::pattern::{PatternError, StraightPattern};
use crate::plan::{Plan, RoomStatus};
use crate::settings::{OffsetMode, PriceUnit, Settings};
use crate::summary::{Summary, SummaryError};

/// The calculation for one room.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomEstimate {
    /// Name of the room in the plan.
    pub name: String,
    /// What happens to the floor of the room.
    pub status: RoomStatus,
    /// Direction of the rows. Layouts are turned by minus this angle.
    pub direction_deg: f64,
    /// The panels that will be laid, in pattern coordinates (see [`Floor`]).
    /// `None` for rooms that are kept or ignored.
    pub target: Option<Layout>,
    /// The panels that are on the floor today. `None` for rooms without a panel
    /// floor.
    pub existing: Option<Layout>,
    /// Short pieces and narrow rows of the target layout.
    pub warnings: Vec<Warning>,
    /// Area covered by panels, in square metres.
    pub floor_area_m2: f64,
}

/// The calculation for the whole plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// One entry per room, in plan order.
    pub rooms: Vec<RoomEstimate>,
    /// The panel product.
    pub panel: PanelSpec,
    /// The pattern used in every room.
    pub pattern: StraightPattern,
    /// Totals over the rooms that are laid.
    pub summary: Summary,
    /// Price of all packs, if a price was given.
    pub cost: Option<f64>,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq)]
pub enum EstimateError {
    /// The plan is empty.
    NoRooms,
    /// Every room is kept or ignored.
    NothingToLay,
    /// The panel description is wrong.
    Panel(PanelSpecError),
    /// The pattern is wrong.
    Pattern(PatternError),
    /// A room cannot be floored.
    Room {
        /// Name of the room.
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
            Self::NoRooms => f.write_str("Draw at least one room on the floor plan."),
            Self::NothingToLay => {
                f.write_str("Every room is kept or ignored, so no panels are laid.")
            }
            Self::Panel(error) => error.fmt(f),
            Self::Pattern(error) => error.fmt(f),
            Self::Room { name, error } => write!(f, "{name}: {error}"),
            Self::Layout(error) => error.fmt(f),
            Self::Summary(error) => error.fmt(f),
            Self::InvalidMinimum => f.write_str("Minimum sizes must be zero or more."),
            Self::InvalidPrice => f.write_str("The price must be zero or more."),
        }
    }
}

/// Lays panels in every room and adds up what has to be bought.
///
/// - Rooms that are new or laid again get panels, and are counted.
/// - Kept rooms show their existing panels and are not counted.
/// - If the plan has a reference room, all rooms are laid on the same grid as its
///   existing floor, so the pattern continues from room to room. Otherwise each
///   room starts in its own corner.
///
/// Doors do not yet join rooms: a panel crossing a doorway is counted in both.
pub fn estimate(plan: &Plan, settings: &Settings) -> Result<Estimate, EstimateError> {
    if plan.rooms().is_empty() {
        return Err(EstimateError::NoRooms);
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
    if !plan.rooms().iter().any(|room| room.status().is_counted()) {
        return Err(EstimateError::NothingToLay);
    }

    let mut floors = Vec::new();
    for room in plan.rooms() {
        let floor = Floor::new(
            room.corners(),
            settings.wall_gap_mm,
            settings.row_direction_deg,
        )
        .map_err(|error| EstimateError::Room {
            name: room.name().to_string(),
            error,
        })?;
        floors.push(floor);
    }

    // Where the pattern of the existing floor of a room starts: the natural start
    // moved by the shift measured by the user.
    let existing_origin = |index: usize| {
        let start = natural_origin(&floors[index]);
        let shift = plan.rooms()[index].existing_shift();
        Point::new(start.x + shift.x, start.y + shift.y)
    };
    // All laid rooms use the grid of the reference room, if there is one.
    let target_origin = plan.reference_room().map(existing_origin);

    let mut rooms = Vec::new();
    let (mut panels, mut cut_panels, mut floor_area_mm2) = (0, 0, 0.0);
    for (index, room) in plan.rooms().iter().enumerate() {
        let floor = &floors[index];
        let status = room.status();

        let existing = if status.has_existing_floor() {
            Some(
                lay_straight(floor, &panel, &pattern, Some(existing_origin(index)))
                    .map_err(EstimateError::Layout)?,
            )
        } else {
            None
        };
        let target = if status.is_counted() {
            let layout = lay_straight(floor, &panel, &pattern, target_origin)
                .map_err(EstimateError::Layout)?;
            panels += layout.panels.len();
            if panels > MAX_PANELS {
                return Err(EstimateError::Layout(LayoutError::TooManyPanels));
            }
            cut_panels += layout.panels.iter().filter(|p| p.is_cut()).count();
            floor_area_mm2 += floor.area_mm2();
            Some(layout)
        } else {
            None
        };

        rooms.push(RoomEstimate {
            name: room.name().to_string(),
            status,
            direction_deg: floor.direction_deg(),
            warnings: target
                .as_ref()
                .map(|layout| layout.warnings(settings.min_piece_mm, settings.min_row_width_mm))
                .unwrap_or_default(),
            floor_area_m2: floor.area_mm2() / 1_000_000.0,
            target,
            existing,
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
        rooms,
        panel,
        pattern,
        summary,
        cost,
    })
}
