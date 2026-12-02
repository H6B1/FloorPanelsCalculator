//! Finding a good start position for a floor, and listing the cuts.

use crate::estimate::{Estimate, estimate};
use crate::floors::Alignment;
use crate::geometry::Point;
use crate::plan::Plan;
use crate::settings::Settings;

/// How many start positions are tried along the rows and across them.
const STEPS_ALONG: usize = 10;
const STEPS_ACROSS: usize = 4;

/// One start position that was tried.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StartOption {
    /// The shift of the floor: `x` along the rows, `y` across them.
    pub shift: Point,
    /// Panels needed on the whole plan, without reuse.
    pub panels: usize,
    /// Packs to buy on the whole plan, without reuse.
    pub packs: usize,
    /// Pieces that are too short or too narrow.
    pub warnings: usize,
}

/// The result of trying start positions of one floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BestStart {
    /// The start the floor has now.
    pub current: StartOption,
    /// The lowest panel count found.
    pub fewest: StartOption,
    /// The lowest panel count without pieces that are too short or too narrow.
    /// `None` if every position has such pieces.
    pub recommended: Option<StartOption>,
}

/// Tries start positions of floor `index` and reports the best ones.
///
/// Only floors in their own corner can be moved; a floor that continues another
/// one (or follows an existing floor) has no start of its own, and gives `None`.
/// The search is a coarse grid, not a proof of the best position.
pub fn best_start(plan: &Plan, settings: &Settings, index: usize) -> Option<BestStart> {
    let floor = plan.floors().get(index)?;
    if floor.alignment != Alignment::Own {
        return None;
    }
    let length = floor.product.length_mm;
    let width = floor.product.width_mm;

    let try_shift = |shift: Point| -> Option<StartOption> {
        let mut trial = floor.clone();
        trial.shift = shift;
        let mut copy = plan.clone();
        copy.set_floor(index, trial).ok()?;
        let result = estimate(&copy, settings).ok()?;
        Some(summarize(shift, &result))
    };

    let current = try_shift(floor.shift)?;
    let mut options = Vec::new();
    for along in 0..STEPS_ALONG {
        for across in 0..STEPS_ACROSS {
            let shift = Point::new(
                length * along as f64 / STEPS_ALONG as f64,
                width * across as f64 / STEPS_ACROSS as f64,
            );
            options.extend(try_shift(shift));
        }
    }
    let better = |a: &&StartOption, b: &&StartOption| {
        (a.panels, a.packs, a.warnings).cmp(&(b.panels, b.packs, b.warnings))
    };
    let fewest = *options.iter().min_by(better)?;
    let recommended = options
        .iter()
        .filter(|o| o.warnings == 0)
        .min_by(better)
        .copied();
    Some(BestStart {
        current,
        fewest,
        recommended,
    })
}

fn summarize(shift: Point, result: &Estimate) -> StartOption {
    StartOption {
        shift,
        panels: result.panels,
        packs: result.packs,
        warnings: result.floors.iter().map(|f| f.warnings.len()).sum(),
    }
}

/// How many pieces of one size have to be cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CutItem {
    /// Length of the piece, rounded to a millimetre.
    pub length_mm: f64,
    /// Width of the piece, rounded to a millimetre.
    pub width_mm: f64,
    /// Number of such pieces.
    pub count: usize,
}

impl Estimate {
    /// The pieces that have to be cut, grouped by size, largest first, for floors
    /// with straight rows. Counts all cut panels of the layout, whether or not they
    /// come from reused panels.
    pub fn cut_list(&self) -> Vec<CutItem> {
        let mut items: Vec<CutItem> = Vec::new();
        // Only rows give pieces with a plain length and width.
        for floor in self.floors.iter().filter(|floor| floor.straight) {
            for panel in floor.layout.panels.iter().filter(|p| p.is_cut()) {
                for piece in &panel.pieces {
                    let length_mm = piece.bounds.length.round();
                    let width_mm = piece.bounds.width.round();
                    match items
                        .iter_mut()
                        .find(|i| i.length_mm == length_mm && i.width_mm == width_mm)
                    {
                        Some(item) => item.count += 1,
                        None => items.push(CutItem {
                            length_mm,
                            width_mm,
                            count: 1,
                        }),
                    }
                }
            }
        }
        items.sort_by(|a, b| (b.length_mm * b.width_mm).total_cmp(&(a.length_mm * a.width_mm)));
        items
    }
}
