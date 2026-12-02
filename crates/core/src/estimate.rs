//! The whole calculation: from a floor plan and settings to packs and cost.

use std::fmt;

use geo::orient::{Direction, Orient};
use geo::{MultiPolygon, Polygon, unary_union};

use crate::area::Area;
use crate::doorways::doorway;
use crate::floors::Alignment;
use crate::geometry::{Mirror, Point};
use crate::layout::{Layout, LayoutError, MAX_PANELS, Warning, lay_straight, natural_origin};
use crate::panel::PanelSpec;
use crate::pattern::StraightPattern;
use crate::plan::Plan;
use crate::regions::regions;
use crate::settings::{OffsetMode, PriceUnit, Product, Settings};
use crate::summary::{Summary, SummaryError};

/// The calculation for one floor.
#[derive(Debug, Clone, PartialEq)]
pub struct FloorEstimate {
    /// Name of the floor.
    pub name: String,
    /// Direction of the rows. The layout is turned by minus this angle.
    pub direction_deg: f64,
    /// How the floor was turned over after that. To draw the layout on the plan,
    /// undo the mirror first, then turn by the row direction.
    pub mirror: Mirror,
    /// The panels, in pattern coordinates (see [`Area`]). Empty if the floor
    /// covers no region.
    pub layout: Layout,
    /// Short pieces and narrow rows.
    pub warnings: Vec<Warning>,
    /// Area covered by panels, in square metres.
    pub area_m2: f64,
    /// Number of the product in [`Estimate::products`].
    pub product: usize,
}

/// What has to be bought of one product, for all floors that use it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductEstimate {
    /// The product.
    pub product: Product,
    /// The floors that use it, by number.
    pub floors: Vec<usize>,
    /// Panels, spares and packs.
    pub summary: Summary,
    /// Price of the packs, if the product has a price.
    pub cost: Option<f64>,
}

/// The calculation for the whole plan, **without** reusing offcuts.
#[derive(Debug, Clone, PartialEq)]
pub struct Estimate {
    /// One entry per floor, in plan order.
    pub floors: Vec<FloorEstimate>,
    /// One entry per different product.
    pub products: Vec<ProductEstimate>,
    /// Panels on all floors.
    pub panels: usize,
    /// Panels that have to be cut.
    pub cut_panels: usize,
    /// Spare panels, all products together.
    pub spare_panels: usize,
    /// Packs to buy, all products together.
    pub packs: usize,
    /// Area covered by panels, in square metres.
    pub floor_area_m2: f64,
    /// Area of all bought packs, in square metres.
    pub bought_area_m2: f64,
    /// Price of everything that has a price.
    pub cost: Option<f64>,
    /// Things the user should know, such as regions without a floor.
    pub notes: Vec<String>,
}

/// Why there is no result.
#[derive(Debug, Clone, PartialEq)]
pub enum EstimateError {
    /// The plan has no outline, or no area inside it.
    NoRegions,
    /// There is no floor yet.
    NoFloors,
    /// A minimum size is negative or not a number.
    InvalidMinimum,
    /// Something is wrong with one floor.
    Floor {
        /// Name of the floor.
        name: String,
        /// What is wrong.
        reason: String,
    },
    /// Too many panels.
    Layout(LayoutError),
    /// The spare percentage is wrong.
    Summary(SummaryError),
}

impl fmt::Display for EstimateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRegions => f.write_str("Draw the outline of the floor plan first."),
            Self::NoFloors => f.write_str(
                "There is no floor yet. Add one in the object list and give it regions.",
            ),
            Self::InvalidMinimum => f.write_str("Minimum sizes must be zero or more."),
            Self::Floor { name, reason } => write!(f, "{name}: {reason}"),
            Self::Layout(error) => error.fmt(f),
            Self::Summary(error) => error.fmt(f),
        }
    }
}

/// Everything one floor needs, checked.
struct Prepared {
    spec: PanelSpec,
    pattern: StraightPattern,
    area: Option<Area>,
}

/// Lays panels on every floor and adds up what has to be bought.
///
/// - A floor covers the regions that it was given, plus the strip under every
///   door whose floor side points to it.
/// - A floor that continues another one is laid as if it were part of that floor:
///   same panels, pattern and start corner, and the same grid, so rows and joints
///   line up.
/// - Everything is counted as new panels; reuse comes later.
pub fn estimate(plan: &Plan, settings: &Settings) -> Result<Estimate, EstimateError> {
    let found = regions(plan);
    if found.is_empty() {
        return Err(EstimateError::NoRegions);
    }
    let floors = plan.floors();
    if floors.is_empty() {
        return Err(EstimateError::NoFloors);
    }
    let not_negative = |value: f64| value.is_finite() && value >= 0.0;
    if !not_negative(settings.min_piece_mm) || !not_negative(settings.min_row_width_mm) {
        return Err(EstimateError::InvalidMinimum);
    }

    let mut notes = Vec::new();

    // Which floor covers each region.
    let owner: Vec<Option<usize>> = found.iter().map(|r| plan.floor_covering(r)).collect();
    for (index, floor) in owner.iter().enumerate() {
        if floor.is_none() {
            notes.push(format!("Region {} has no floor.", index + 1));
        }
    }
    let floor_at = |point: Point| {
        let region = found.iter().position(|r| r.contains(point))?;
        owner[region]
    };

    // The strips under doors go to the floor on a side that is ticked.
    let mut strips: Vec<Vec<Polygon<f64>>> = vec![Vec::new(); floors.len()];
    for (index, opening) in plan.openings().iter().enumerate() {
        let Some(doorway) = doorway(plan, opening) else {
            continue;
        };
        let on_a = opening
            .floor_side_a
            .then(|| floor_at(doorway.side_a))
            .flatten();
        let on_b = opening
            .floor_side_b
            .then(|| floor_at(doorway.side_b))
            .flatten();
        let target = match (on_a, on_b) {
            (Some(a), Some(b)) if a != b => {
                notes.push(format!(
                    "Door {} has floor on both sides, but they are different floors ({} and {}). \
                     The strip goes to {}.",
                    index + 1,
                    floors[a].name,
                    floors[b].name,
                    floors[a].name,
                ));
                Some(a)
            }
            (a, b) => a.or(b),
        };
        if let Some(target) = target {
            strips[target].push(doorway.strip);
        }
    }

    // A floor that continues another one is laid as if its regions belonged to
    // that floor: it takes over the panels, the pattern and the start corner, and
    // lines up with its grid. The floor at the end of the chain gives them.
    let base_of = |index: usize| {
        let mut base = index;
        while let Alignment::Continue(other) = floors[base].alignment {
            base = other;
        }
        base
    };

    // Product, pattern and area of every floor.
    let mut prepared = Vec::new();
    for (index, floor) in floors.iter().enumerate() {
        let source = &floors[base_of(index)];
        let problem = |reason: String| EstimateError::Floor {
            name: floor.name.clone(),
            reason,
        };
        if let Some(price) = source.product.price
            && !not_negative(price.amount)
        {
            return Err(problem(String::from("The price must be zero or more.")));
        }
        let spec = PanelSpec::new(
            source.product.length_mm,
            source.product.width_mm,
            source.product.panels_per_pack,
        )
        .map_err(|error| problem(error.to_string()))?;
        let offsets = &source.pattern.row_offsets_mm;
        let pattern = match source.pattern.offset_mode {
            OffsetMode::FromPreviousRow => StraightPattern::from_steps(offsets),
            OffsetMode::FromFirstRow => StraightPattern::new(offsets.clone()),
        }
        .map_err(|error| problem(error.to_string()))?;

        let mut parts: Vec<Polygon<f64>> = found
            .iter()
            .zip(&owner)
            .filter(|&(_, &o)| o == Some(index))
            .map(|(region, _)| region.shape.clone())
            .collect();
        parts.extend(strips[index].iter().cloned());
        // A union only merges polygons that are wound the same way, so all of them
        // are turned to one direction first.
        let parts: Vec<Polygon<f64>> = parts
            .iter()
            .map(|part| part.orient(Direction::Default))
            .collect();
        let area = if parts.is_empty() {
            notes.push(format!("{} covers no region.", floor.name));
            None
        } else {
            let shape: MultiPolygon<f64> = unary_union(&parts);
            Some(
                Area::from_shape(
                    &shape,
                    settings.wall_gap_mm,
                    source.pattern.row_direction_deg,
                    source
                        .pattern
                        .start_corner
                        .mirror(source.pattern.row_direction_deg),
                )
                .map_err(|error| problem(error.to_string()))?,
            )
        };
        prepared.push(Prepared {
            spec,
            pattern,
            area,
        });
    }

    // Where the pattern of each floor starts: the start of the floor at the end of
    // the chain of floors that continue each other.
    let mut origins = Vec::new();
    for index in 0..floors.len() {
        let base = base_of(index);
        // A floor without an area has no start; the floor itself decides then.
        let start_of = |i: usize| {
            prepared[i]
                .area
                .as_ref()
                .map(|area| (natural_origin(area), floors[i].shift))
        };
        let origin = start_of(base)
            .or_else(|| start_of(index))
            .map(|(start, shift)| Point::new(start.x + shift.x, start.y + shift.y));
        origins.push(origin);
    }

    // Lay the panels.
    let mut estimates = Vec::new();
    let mut products: Vec<(Product, Vec<usize>)> = Vec::new();
    let mut total = 0;
    for (index, floor) in floors.iter().enumerate() {
        let prep = &prepared[index];
        let layout = match (&prep.area, origins[index]) {
            (Some(area), origin) => lay_straight(area, &prep.spec, &prep.pattern, origin)
                .map_err(EstimateError::Layout)?,
            (None, _) => Layout {
                panels: Vec::new(),
                rows: 0,
            },
        };
        total += layout.panels.len();
        if total > MAX_PANELS {
            return Err(EstimateError::Layout(LayoutError::TooManyPanels));
        }
        // Floors with the same product share packs.
        let source = &floors[base_of(index)];
        let group = match products.iter().position(|(p, _)| *p == source.product) {
            Some(group) => group,
            None => {
                products.push((source.product, Vec::new()));
                products.len() - 1
            }
        };
        products[group].1.push(index);

        estimates.push(FloorEstimate {
            name: floor.name.clone(),
            direction_deg: source.pattern.row_direction_deg,
            mirror: source
                .pattern
                .start_corner
                .mirror(source.pattern.row_direction_deg),
            warnings: layout.warnings(settings.min_piece_mm, settings.min_row_width_mm),
            area_m2: prep.area.as_ref().map_or(0.0, |a| a.area_mm2()) / 1_000_000.0,
            layout,
            product: group,
        });
    }

    // Packs and price for each product.
    let mut totals = Estimate {
        floors: Vec::new(),
        products: Vec::new(),
        panels: 0,
        cut_panels: 0,
        spare_panels: 0,
        packs: 0,
        floor_area_m2: 0.0,
        bought_area_m2: 0.0,
        cost: None,
        notes,
    };
    let mut unpriced = false;
    for (product, members) in products {
        let spec = prepared[members[0]].spec;
        let panels: usize = members
            .iter()
            .map(|&i| estimates[i].layout.panels.len())
            .sum();
        let cut: usize = members
            .iter()
            .flat_map(|&i| &estimates[i].layout.panels)
            .filter(|p| p.is_cut())
            .count();
        let area_mm2: f64 = members.iter().map(|&i| estimates[i].area_m2 * 1e6).sum();
        let summary = Summary::new(&spec, panels, cut, area_mm2, settings.spare_percent)
            .map_err(EstimateError::Summary)?;
        // Only whole packs can be bought, also when the price is per square metre.
        let cost = product.price.map(|price| match price.per {
            PriceUnit::Pack => price.amount * summary.packs as f64,
            PriceUnit::SquareMetre => price.amount * summary.bought_area_m2,
        });
        match cost {
            Some(cost) => totals.cost = Some(totals.cost.unwrap_or(0.0) + cost),
            None => unpriced = true,
        }

        totals.panels += panels;
        totals.cut_panels += cut;
        totals.spare_panels += summary.spare_panels;
        totals.packs += summary.packs;
        totals.floor_area_m2 += summary.floor_area_m2;
        totals.bought_area_m2 += summary.bought_area_m2;
        totals.products.push(ProductEstimate {
            product,
            floors: members,
            summary,
            cost,
        });
    }
    if unpriced && totals.cost.is_some() {
        totals.notes.push(String::from(
            "Some products have no price, so the price is incomplete.",
        ));
    }
    totals.floors = estimates;
    Ok(totals)
}
