//! The floor that is laid today: which panels lie where, and which are broken.

use geo::orient::{Direction, Orient};
use geo::{MultiPolygon, Polygon, unary_union};
use serde::{Deserialize, Serialize};

use crate::area::Area;
use crate::estimate::EstimateError;
use crate::geometry::{Mirror, Point, rotate};
use crate::layout::{Layout, natural_origin};
use crate::panel::PanelSpec;
use crate::pattern::StraightPattern;
use crate::regions::Region;
use crate::settings::{OffsetMode, PatternSpec, Product, Settings};
use crate::tiling::Laying;

/// The name of a panel on the grid of its floor. It does not depend on the walls,
/// so a mark "broken" stays with the panel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PanelId {
    /// Row number on the grid of the floor (see `PlacedPanel::lattice_row`).
    pub lattice_row: i64,
    /// Number of the panel in its row.
    pub column: i64,
}

/// A floor as it is laid today.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExistingFloor {
    /// Name shown to the user.
    pub name: String,
    /// One point inside each region that carries this floor.
    pub regions: Vec<Point>,
    /// The panels that were laid.
    pub product: Product,
    /// How they were arranged.
    pub pattern: PatternSpec,
    /// Moves the start of the pattern to where the real joints are: `x` along the
    /// rows, `y` across them.
    #[serde(default)]
    pub shift: Point,
    /// Panels that are broken. They stay out of everything.
    #[serde(default)]
    pub broken: Vec<PanelId>,
}

impl ExistingFloor {
    /// An existing floor with the starting product and pattern, on no region yet.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            regions: Vec::new(),
            product: Product::default(),
            pattern: PatternSpec::default(),
            shift: Point::default(),
            broken: Vec::new(),
        }
    }

    /// Marks a panel as broken, or as whole again if it was marked.
    pub fn toggle_broken(&mut self, id: PanelId) {
        match self.broken.iter().position(|&b| b == id) {
            Some(index) => {
                self.broken.remove(index);
            }
            None => self.broken.push(id),
        }
    }
}

/// The panels of an existing floor, laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct ExistingLayout {
    /// Number of the existing floor.
    pub floor: usize,
    /// Direction of the rows.
    pub direction_deg: f64,
    /// How the floor was turned over (see `FloorEstimate::mirror`).
    pub mirror: Mirror,
    /// The panel size.
    pub spec: PanelSpec,
    /// Where the grid starts, in the frame of the rows. `None` without area.
    pub origin: Option<Point>,
    /// The panels, in the frame of the rows.
    pub layout: Layout,
    /// True for the straight pattern; only those panels can be reused.
    pub straight: bool,
    /// The panels that were marked as broken.
    pub broken: Vec<PanelId>,
}

impl ExistingLayout {
    /// The panel under a point of the plan, if any.
    pub fn panel_at(&self, point: Point) -> Option<PanelId> {
        let p = self.mirror.apply(rotate(point, -self.direction_deg));
        self.layout
            .panels
            .iter()
            .find(|panel| {
                panel.pieces.iter().any(|piece| {
                    let b = piece.bounds;
                    p.x >= b.x && p.x <= b.right() && p.y >= b.y && p.y <= b.bottom()
                })
            })
            .map(|panel| PanelId {
                lattice_row: panel.lattice_row,
                column: panel.column,
            })
    }
}

/// The row pattern of a floor.
pub(crate) fn straight_pattern(
    spec: &PatternSpec,
) -> Result<StraightPattern, crate::pattern::PatternError> {
    match spec.offset_mode {
        OffsetMode::FromPreviousRow => StraightPattern::from_steps(&spec.row_offsets_mm),
        OffsetMode::FromFirstRow => StraightPattern::new(spec.row_offsets_mm.clone()),
    }
}

/// Lays out every existing floor on the regions it covers.
pub fn lay_existing(
    floors: &[ExistingFloor],
    found: &[Region],
    settings: &Settings,
) -> Result<Vec<ExistingLayout>, EstimateError> {
    let mut result = Vec::new();
    for (index, floor) in floors.iter().enumerate() {
        let problem = |reason: String| EstimateError::Floor {
            name: floor.name.clone(),
            reason,
        };
        let spec = PanelSpec::new(
            floor.product.length_mm,
            floor.product.width_mm,
            floor.product.panels_per_pack,
        )
        .map_err(|e| problem(e.to_string()))?;
        let laying = Laying::new(&floor.pattern, &floor.product).map_err(&problem)?;
        let direction = floor.pattern.row_direction_deg;
        let mirror = floor.pattern.start_corner.mirror(direction);

        // A union only merges polygons that are wound the same way.
        let parts: Vec<Polygon<f64>> = found
            .iter()
            .filter(|region| floor.regions.iter().any(|&seed| region.contains(seed)))
            .map(|region| region.shape.orient(Direction::Default))
            .collect();
        let (origin, layout) = if parts.is_empty() {
            (None, Layout::default())
        } else {
            let shape: MultiPolygon<f64> = unary_union(&parts);
            let area = Area::from_shape(&shape, settings.wall_gap_mm, direction, mirror)
                .map_err(|e| problem(e.to_string()))?;
            let start = natural_origin(&area);
            let origin = Point::new(start.x + floor.shift.x, start.y + floor.shift.y);
            let layout = laying
                .lay(&area, &spec, Some(origin))
                .map_err(EstimateError::Layout)?;
            (Some(origin), layout)
        };
        result.push(ExistingLayout {
            floor: index,
            direction_deg: direction,
            mirror,
            spec,
            origin,
            straight: laying.is_rows(),
            layout,
            broken: floor.broken.clone(),
        });
    }
    Ok(result)
}
