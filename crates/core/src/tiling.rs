//! Patterns made of a unit of panels that repeats along two vectors: herringbone,
//! chevron and custom patterns.
//!
//! The straight pattern is laid row by row ([`crate::layout::lay_straight`]); here
//! every panel is a polygon, placed once per copy of the unit and cut to the floor.

use std::fmt;

use crate::area::Area;
use crate::geometry::{Point, Rect};
use crate::layout::{Layout, LayoutError, MAX_PANELS, PlacedPanel, cut_to_floor, natural_origin};
use crate::settings::{CustomPattern, PatternKind, Product};

/// Why a pattern cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TilingError {
    /// Herringbone needs panels that are longer than wide.
    NeedsLongerPanel,
    /// The chevron angle is outside 10 to 80 degrees.
    BadAngle,
    /// A custom pattern without panels.
    NoPanels,
    /// The two repeat vectors point the same way, so nothing is covered.
    ParallelRepeats,
    /// A number is not finite.
    InvalidNumber,
}

impl fmt::Display for TilingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NeedsLongerPanel => {
                "Herringbone needs panels that are longer than they are wide."
            }
            Self::BadAngle => "The chevron angle must be between 10 and 80 degrees.",
            Self::NoPanels => "The pattern has no panels.",
            Self::ParallelRepeats => "The two repeat vectors must point in different directions.",
            Self::InvalidNumber => "The pattern contains a number that is not valid.",
        })
    }
}

/// A unit of panels and the two vectors that place its copies.
#[derive(Debug, Clone, PartialEq)]
pub struct UnitPattern {
    /// The corners of each panel of the unit. The smallest corner of all panels is
    /// at (0, 0).
    pub panels: Vec<Vec<Point>>,
    /// Where the next copy of the unit goes along the first direction.
    pub a: Point,
    /// Where it goes along the second direction.
    pub b: Point,
}

fn rect(x: f64, y: f64, length: f64, width: f64) -> Vec<Point> {
    vec![
        Point::new(x, y),
        Point::new(x + length, y),
        Point::new(x + length, y + width),
        Point::new(x, y + width),
    ]
}

/// Twice the signed area of a polygon.
fn turning(points: &[Point]) -> f64 {
    (0..points.len())
        .map(|i| {
            let (p, q) = (points[i], points[(i + 1) % points.len()]);
            p.x * q.y - q.x * p.y
        })
        .sum()
}

/// Moves the unit so that its smallest corner is at (0, 0), and winds every
/// panel the same way (the polygon operations need that).
fn normalised(mut panels: Vec<Vec<Point>>, a: Point, b: Point) -> Result<UnitPattern, TilingError> {
    let all = || panels.iter().flatten();
    if all().any(|p| !p.x.is_finite() || !p.y.is_finite())
        || ![a.x, a.y, b.x, b.y].iter().all(|v| v.is_finite())
    {
        return Err(TilingError::InvalidNumber);
    }
    let min_x = all().map(|p| p.x).fold(f64::INFINITY, f64::min);
    let min_y = all().map(|p| p.y).fold(f64::INFINITY, f64::min);
    for panel in &mut panels {
        for p in panel.iter_mut() {
            *p = Point::new(p.x - min_x, p.y - min_y).tidy();
        }
        if turning(panel) < 0.0 {
            panel.reverse();
        }
    }
    if (a.x * b.y - a.y * b.x).abs() < 1e-6 {
        return Err(TilingError::ParallelRepeats);
    }
    Ok(UnitPattern { panels, a, b })
}

/// The unit pattern of a kind of pattern for panels of the given size, or `None`
/// for the straight pattern, which is laid row by row.
pub fn unit_pattern(
    kind: &PatternKind,
    product: &Product,
) -> Option<Result<UnitPattern, TilingError>> {
    let (length, width) = (product.length_mm, product.width_mm);
    match kind {
        PatternKind::Straight => None,
        PatternKind::Herringbone => Some(herringbone(length, width)),
        PatternKind::Chevron { angle_deg } => Some(chevron(length, width, *angle_deg)),
        PatternKind::Custom(custom) => Some(custom_unit(custom, length, width)),
    }
}

/// A flat panel and one turned a quarter, stepping along the diagonal.
///
/// The horizontal panel is at the origin; the vertical one touches its right end
/// and ends level with its bottom. Copies move by (W, W) and by (-L, L).
fn herringbone(length: f64, width: f64) -> Result<UnitPattern, TilingError> {
    if length <= width {
        return Err(TilingError::NeedsLongerPanel);
    }
    normalised(
        vec![
            rect(0.0, 0.0, length, width),
            rect(length, width - length, width, length),
        ],
        Point::new(width, width),
        Point::new(-length, length),
    )
}

/// Two parallelograms with vertical ends, one rising and one falling, meeting in a
/// V. The next V is to the right, the next zigzag row below.
fn chevron(length: f64, width: f64, angle_deg: f64) -> Result<UnitPattern, TilingError> {
    if !(10.0..=80.0).contains(&angle_deg) {
        return Err(TilingError::BadAngle);
    }
    let radians = angle_deg.to_radians();
    let (across, rise) = (length * radians.cos(), length * radians.sin());
    let height = width / radians.cos();
    let rising = vec![
        Point::new(0.0, 0.0),
        Point::new(across, -rise),
        Point::new(across, -rise + height),
        Point::new(0.0, height),
    ];
    let falling = vec![
        Point::new(across, -rise),
        Point::new(2.0 * across, 0.0),
        Point::new(2.0 * across, height),
        Point::new(across, -rise + height),
    ];
    normalised(
        vec![rising, falling],
        Point::new(2.0 * across, 0.0),
        Point::new(0.0, height),
    )
}

fn custom_unit(
    custom: &CustomPattern,
    length: f64,
    width: f64,
) -> Result<UnitPattern, TilingError> {
    if custom.panels.is_empty() {
        return Err(TilingError::NoPanels);
    }
    let panels = custom
        .panels
        .iter()
        .map(|p| {
            if p.rotated {
                rect(p.x, p.y, width, length)
            } else {
                rect(p.x, p.y, length, width)
            }
        })
        .collect();
    normalised(panels, custom.repeat_x, custom.repeat_y)
}

/// Places the unit over the floor, copy after copy, and cuts every panel to the
/// floor shape. `origin` is where the first copy of the unit starts; without one the
/// pattern starts at the top left of the floor.
pub fn lay_unit(
    floor: &Area,
    unit: &UnitPattern,
    origin: Option<Point>,
) -> Result<Layout, LayoutError> {
    let origin = origin.unwrap_or_else(|| natural_origin(floor));
    let bounds = floor.bounds();

    // The extent of the unit.
    let xs = || unit.panels.iter().flatten().map(|p| p.x);
    let ys = || unit.panels.iter().flatten().map(|p| p.y);
    let (unit_right, unit_bottom) = (
        xs().fold(f64::NEG_INFINITY, f64::max),
        ys().fold(f64::NEG_INFINITY, f64::max),
    );

    // Copies whose origin lies in this rectangle can touch the floor. It is turned
    // into a range of copy numbers (i along `a`, j along `b`) by inverting the
    // lattice.
    let corners = [
        (bounds.x - unit_right, bounds.y - unit_bottom),
        (bounds.right(), bounds.y - unit_bottom),
        (bounds.x - unit_right, bounds.bottom()),
        (bounds.right(), bounds.bottom()),
    ];
    let det = unit.a.x * unit.b.y - unit.a.y * unit.b.x;
    let mut i_range = (f64::INFINITY, f64::NEG_INFINITY);
    let mut j_range = (f64::INFINITY, f64::NEG_INFINITY);
    for (x, y) in corners {
        let (px, py) = (x - origin.x, y - origin.y);
        let i = (px * unit.b.y - py * unit.b.x) / det;
        let j = (unit.a.x * py - unit.a.y * px) / det;
        i_range = (i_range.0.min(i), i_range.1.max(i));
        j_range = (j_range.0.min(j), j_range.1.max(j));
    }
    let (i_min, i_max) = (i_range.0.floor() as i64 - 1, i_range.1.ceil() as i64 + 1);
    let (j_min, j_max) = (j_range.0.floor() as i64 - 1, j_range.1.ceil() as i64 + 1);
    let tries = (i_max - i_min + 1) as f64 * (j_max - j_min + 1) as f64 * unit.panels.len() as f64;
    if !tries.is_finite() || tries > 4.0 * MAX_PANELS as f64 {
        return Err(LayoutError::TooManyPanels);
    }

    let count = unit.panels.len() as i64;
    let mut panels = Vec::new();
    for j in j_min..=j_max {
        for i in i_min..=i_max {
            let dx = origin.x + i as f64 * unit.a.x + j as f64 * unit.b.x;
            let dy = origin.y + i as f64 * unit.a.y + j as f64 * unit.b.y;
            for (k, template) in unit.panels.iter().enumerate() {
                let shape: Vec<Point> = template
                    .iter()
                    .map(|p| Point::new(p.x + dx, p.y + dy).tidy())
                    .collect();
                let Some(panel) = crate::area::bounds_of(shape.iter().copied()) else {
                    continue;
                };
                let pieces = cut_to_floor(&shape, panel, floor);
                if pieces.is_empty() {
                    continue;
                }
                panels.push(PlacedPanel {
                    row: (j - j_min) as usize,
                    lattice_row: j,
                    column: i * count + k as i64,
                    panel,
                    panel_area_mm2: polygon_area(&shape),
                    shape,
                    pieces,
                });
                if panels.len() > MAX_PANELS {
                    return Err(LayoutError::TooManyPanels);
                }
            }
        }
    }
    let rows = (j_max - j_min + 1) as usize;
    Ok(Layout { panels, rows })
}

fn polygon_area(points: &[Point]) -> f64 {
    turning(points).abs() / 2.0
}

/// The rectangle around a unit, for drawing.
pub fn unit_bounds(unit: &UnitPattern) -> Rect {
    crate::area::bounds_of(unit.panels.iter().flatten().copied()).unwrap_or(Rect {
        x: 0.0,
        y: 0.0,
        length: 0.0,
        width: 0.0,
    })
}

/// How a floor is laid: row by row, or copy by copy of a unit.
pub(crate) enum Laying {
    /// The straight pattern.
    Rows(crate::pattern::StraightPattern),
    /// Herringbone, chevron or custom.
    Unit(UnitPattern),
}

impl Laying {
    /// Prepares the pattern of a floor. The error is a sentence for the user.
    pub(crate) fn new(
        spec: &crate::settings::PatternSpec,
        product: &Product,
    ) -> Result<Self, String> {
        match unit_pattern(&spec.kind, product) {
            None => crate::existing::straight_pattern(spec)
                .map(Self::Rows)
                .map_err(|e| e.to_string()),
            Some(unit) => unit.map(Self::Unit).map_err(|e| e.to_string()),
        }
    }

    /// True for the straight pattern, the only one whose panels can be reused.
    pub(crate) fn is_rows(&self) -> bool {
        matches!(self, Self::Rows(_))
    }

    /// Places the panels.
    pub(crate) fn lay(
        &self,
        area: &Area,
        spec: &crate::panel::PanelSpec,
        origin: Option<Point>,
    ) -> Result<Layout, LayoutError> {
        match self {
            Self::Rows(pattern) => crate::layout::lay_straight(area, spec, pattern, origin),
            Self::Unit(unit) => lay_unit(area, unit, origin),
        }
    }
}
