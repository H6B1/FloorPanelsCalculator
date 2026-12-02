//! The whole calculation: from a floor plan and settings to packs and cost.

use std::fmt;

use geo::orient::{Direction, Orient};
use geo::{MultiPolygon, Polygon, unary_union};

use crate::area::Area;
use crate::doorways::doorway;
use crate::existing::{ExistingLayout, PanelId, lay_existing};
use crate::floors::Alignment;
use crate::geometry::{Mirror, Point, Rect};
use crate::layout::PlacedPanel;
use crate::layout::{Layout, LayoutError, MAX_PANELS, Warning, natural_origin};
use crate::panel::PanelSpec;
use crate::plan::Plan;
use crate::regions::regions;
use crate::reuse::{Candidate, Frame, PanelUse, match_panels};
use crate::settings::{PatternKind, PatternSpec, PriceUnit, Product, Settings};
use crate::summary::{Summary, SummaryError};
use crate::tiling::Laying;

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
    /// True for the straight pattern. Other patterns are counted without reuse.
    pub straight: bool,
    /// Where each panel of `layout` comes from, with reuse. All new without
    /// existing floors.
    pub uses: Vec<PanelUse>,
}

/// What reuse changes for one product.
#[derive(Debug, Clone, PartialEq)]
pub struct ProductReuse {
    /// Panels that stay where they are.
    pub kept: usize,
    /// Panels taken from lifted panels and offcuts.
    pub reused: usize,
    /// Panels still to buy, before spares.
    pub to_buy: usize,
    /// Spares and packs for what is still to buy.
    pub summary: Summary,
    /// Price of those packs, if the product has a price.
    pub cost: Option<f64>,
}

/// The result **with** reuse, for the whole plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Reuse {
    /// Panels that stay.
    pub kept: usize,
    /// Panels taken from lifted ones.
    pub reused: usize,
    /// Panels to buy, before spares.
    pub to_buy: usize,
    /// Spare panels.
    pub spare_panels: usize,
    /// Packs to buy.
    pub packs: usize,
    /// Area of the bought packs, in square metres.
    pub bought_area_m2: f64,
    /// Price, if there is one.
    pub cost: Option<f64>,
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
    /// The same with reuse, if there are existing floors.
    pub reuse: Option<ProductReuse>,
}

/// The calculation for the whole plan. The numbers are **without** reuse: every
/// panel is bought. See [`Estimate::reuse`] for the other case.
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
    /// The result with reuse. `None` if the plan has no existing floors.
    pub reuse: Option<Reuse>,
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
    laying: Laying,
    area: Option<Area>,
}

/// Lays panels on every floor and adds up what has to be bought.
///
/// - A floor covers the regions that it was given, plus the strip under every
///   door whose floor side points to it.
/// - A floor that continues another one is laid as if it were part of that floor:
///   same panels, pattern and start corner, and the same grid, so rows and joints
///   line up.
/// - The totals count every panel as new. If there are existing floors, the result
///   with reuse is added (see [`crate::reuse`]).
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
    let existing_layouts = lay_existing(plan.existing(), &found, settings)?;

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

    // The product and pattern that a floor takes over, and the existing floor
    // whose grid it follows, if any.
    // Panel size and pattern come from the existing floor, but the price is the one
    // of the new floor: it is the new panels that are bought.
    let source_of = |index: usize| -> (Product, &PatternSpec, Option<usize>) {
        let base = &floors[base_of(index)];
        match base.alignment {
            Alignment::Existing(old) => {
                let old_floor = &plan.existing()[old];
                let product = Product {
                    price: base.product.price,
                    ..old_floor.product
                };
                (product, &old_floor.pattern, Some(old))
            }
            _ => (base.product, &base.pattern, None),
        }
    };

    // Product, pattern and area of every floor.
    let mut prepared = Vec::new();
    for (index, floor) in floors.iter().enumerate() {
        let (source_product, source_pattern, _) = source_of(index);
        let problem = |reason: String| EstimateError::Floor {
            name: floor.name.clone(),
            reason,
        };
        if let Some(price) = source_product.price
            && !not_negative(price.amount)
        {
            return Err(problem(String::from("The price must be zero or more.")));
        }
        let spec = PanelSpec::new(
            source_product.length_mm,
            source_product.width_mm,
            source_product.panels_per_pack,
        )
        .map_err(|error| problem(error.to_string()))?;
        let laying = Laying::new(source_pattern, &source_product).map_err(problem)?;
        if source_pattern.kind == PatternKind::Herringbone {
            let ratio = source_product.length_mm / source_product.width_mm;
            if (ratio - ratio.round()).abs() > 0.01 {
                notes.push(format!(
                    "{}: herringbone fits exactly only when the panel length is a whole multiple \
                     of its width; with these panels there will be gaps or overlaps.",
                    floor.name
                ));
            }
        }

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
                    source_pattern.row_direction_deg,
                    source_pattern
                        .start_corner
                        .mirror(source_pattern.row_direction_deg),
                )
                .map_err(|error| problem(error.to_string()))?,
            )
        };
        prepared.push(Prepared { spec, laying, area });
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
        let own = start_of(base)
            .or_else(|| start_of(index))
            .map(|(start, shift)| Point::new(start.x + shift.x, start.y + shift.y));
        // Following an existing floor means starting where its grid starts.
        let origin = match source_of(index).2 {
            Some(old) => existing_layouts[old].origin.or(own),
            None => own,
        };
        origins.push(origin);
    }

    // Lay the panels.
    let mut estimates = Vec::new();
    let mut products: Vec<(Product, Vec<usize>)> = Vec::new();
    let mut total = 0;
    for (index, floor) in floors.iter().enumerate() {
        let prep = &prepared[index];
        let layout = match (&prep.area, origins[index]) {
            (Some(area), origin) => prep
                .laying
                .lay(area, &prep.spec, origin)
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
        let (source_product, source_pattern, _) = source_of(index);
        let group = match products.iter().position(|(p, _)| *p == source_product) {
            Some(group) => group,
            None => {
                products.push((source_product, Vec::new()));
                products.len() - 1
            }
        };
        products[group].1.push(index);

        estimates.push(FloorEstimate {
            name: floor.name.clone(),
            direction_deg: source_pattern.row_direction_deg,
            mirror: source_pattern
                .start_corner
                .mirror(source_pattern.row_direction_deg),
            // Short pieces and narrow rows only mean something for rows.
            warnings: if prep.laying.is_rows() {
                layout.warnings(settings.min_piece_mm, settings.min_row_width_mm)
            } else {
                Vec::new()
            },
            straight: prep.laying.is_rows(),
            area_m2: prep.area.as_ref().map_or(0.0, |a| a.area_mm2()) / 1_000_000.0,
            uses: vec![PanelUse::Buy; layout.panels.len()],
            layout,
            product: group,
        });
    }

    // With existing floors: where does each panel come from?
    let with_reuse = !existing_layouts.is_empty();
    if with_reuse {
        let planned: Vec<Candidate> = estimates
            .iter()
            .filter(|floor| floor.straight)
            .flat_map(|floor| {
                let frame = Frame {
                    direction_deg: floor.direction_deg,
                    mirror: floor.mirror,
                };
                let size = products[floor.product].0;
                floor.layout.panels.iter().map(move |panel| {
                    candidate(panel, frame, (size.length_mm, size.width_mm), false)
                })
            })
            .collect();
        let old: Vec<Candidate> = existing_layouts
            .iter()
            .filter(|layout| layout.straight)
            .flat_map(existing_candidates)
            .collect();
        let uses = match_panels(
            &planned,
            &old,
            settings.saw_kerf_mm,
            settings.min_row_width_mm.max(10.0),
        );
        let mut next = 0;
        for floor in estimates.iter_mut().filter(|floor| floor.straight) {
            let count = floor.layout.panels.len();
            floor.uses = uses[next..next + count].to_vec();
            next += count;
        }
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
        reuse: None,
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

        // The same with reuse: only what is not kept or reused is bought.
        let reuse = if with_reuse {
            let count = |wanted: PanelUse| {
                members
                    .iter()
                    .flat_map(|&i| &estimates[i].uses)
                    .filter(|&&u| u == wanted)
                    .count()
            };
            let to_buy_cut = members
                .iter()
                .flat_map(|&i| estimates[i].layout.panels.iter().zip(&estimates[i].uses))
                .filter(|(panel, u)| **u == PanelUse::Buy && panel.is_cut())
                .count();
            let (kept, reused, to_buy) = (
                count(PanelUse::Kept),
                count(PanelUse::Reused),
                count(PanelUse::Buy),
            );
            let summary = Summary::new(&spec, to_buy, to_buy_cut, area_mm2, settings.spare_percent)
                .map_err(EstimateError::Summary)?;
            let cost = product.price.map(|price| match price.per {
                PriceUnit::Pack => price.amount * summary.packs as f64,
                PriceUnit::SquareMetre => price.amount * summary.bought_area_m2,
            });
            let all = totals.reuse.get_or_insert(Reuse {
                kept: 0,
                reused: 0,
                to_buy: 0,
                spare_panels: 0,
                packs: 0,
                bought_area_m2: 0.0,
                cost: None,
            });
            all.kept += kept;
            all.reused += reused;
            all.to_buy += to_buy;
            all.spare_panels += summary.spare_panels;
            all.packs += summary.packs;
            all.bought_area_m2 += summary.bought_area_m2;
            if let Some(cost) = cost {
                all.cost = Some(all.cost.unwrap_or(0.0) + cost);
            }
            Some(ProductReuse {
                kept,
                reused,
                to_buy,
                summary,
                cost,
            })
        } else {
            None
        };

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
            reuse,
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

/// A placed panel as the reuse matching sees it.
fn candidate(panel: &PlacedPanel, frame: Frame, product: (f64, f64), broken: bool) -> Candidate {
    let left = panel.pieces.iter().map(|p| p.bounds.x);
    let top = panel.pieces.iter().map(|p| p.bounds.y);
    let right = panel.pieces.iter().map(|p| p.bounds.right());
    let bottom = panel.pieces.iter().map(|p| p.bounds.bottom());
    let x = left.fold(f64::INFINITY, f64::min);
    let y = top.fold(f64::INFINITY, f64::min);
    let bounds = Rect {
        x,
        y,
        length: right.fold(f64::NEG_INFINITY, f64::max) - x,
        width: bottom.fold(f64::NEG_INFINITY, f64::max) - y,
    };
    let used: f64 = panel.pieces.iter().map(|p| p.area_mm2).sum();
    Candidate {
        frame,
        product,
        panel: panel.panel,
        bounds,
        rectangular: panel.pieces.len() == 1 && (bounds.area_mm2() - used).abs() < 1.0,
        broken,
    }
}

/// The panels of an existing floor as candidates for reuse.
fn existing_candidates(old: &ExistingLayout) -> Vec<Candidate> {
    let frame = Frame {
        direction_deg: old.direction_deg,
        mirror: old.mirror,
    };
    let product = (old.spec.length_mm(), old.spec.width_mm());
    old.layout
        .panels
        .iter()
        .map(|panel| {
            let id = PanelId {
                lattice_row: panel.lattice_row,
                column: panel.column,
            };
            candidate(panel, frame, product, old.broken.contains(&id))
        })
        .collect()
}
