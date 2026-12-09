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

/// One cut piece: which panel of which floor it is cut from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutPanel {
    /// Number of the floor in [`Estimate::floors`].
    pub floor: usize,
    /// Number of the panel in that floor's layout.
    pub panel: usize,
}

/// The pieces of one size, and where they are.
#[derive(Debug, Clone, PartialEq)]
pub struct CutGroup {
    /// The size and how many.
    pub item: CutItem,
    /// The panels they are cut from, one entry per piece.
    pub panels: Vec<CutPanel>,
}

/// Panels and area of one kind of panel (see [`UseTotals`]).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UseShare {
    /// Number of panels.
    pub panels: usize,
    /// Floor area they cover, in square metres.
    pub area_m2: f64,
}

/// How much of the floor stays, is reused and is new.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct UseTotals {
    /// Panels that stay where they are.
    pub kept: UseShare,
    /// Panels taken from lifted panels and offcuts.
    pub reused: UseShare,
    /// Panels that have to be bought.
    pub new: UseShare,
}

impl Estimate {
    /// Panels and floor area that stay, are reused and are new, over all floors.
    pub fn use_totals(&self) -> UseTotals {
        let mut totals = UseTotals::default();
        for floor in &self.floors {
            for (panel, used) in floor.layout.panels.iter().zip(&floor.uses) {
                let share = match used {
                    crate::reuse::PanelUse::Kept => &mut totals.kept,
                    crate::reuse::PanelUse::Reused => &mut totals.reused,
                    crate::reuse::PanelUse::Buy => &mut totals.new,
                };
                share.panels += 1;
                share.area_m2 += panel.pieces.iter().map(|p| p.area_mm2).sum::<f64>() / 1e6;
            }
        }
        totals
    }

    /// The pieces that have to be cut, grouped by size, largest first, for floors
    /// with straight rows, with the panels they come from. Panels that stay in place
    /// need no cutting and are left out; panels that are reused are included.
    pub fn cut_groups(&self) -> Vec<CutGroup> {
        let mut groups: Vec<CutGroup> = Vec::new();
        // Only rows give pieces with a plain length and width.
        for (floor_number, floor) in self.floors.iter().enumerate() {
            if !floor.straight {
                continue;
            }
            for (panel_number, panel) in floor.layout.panels.iter().enumerate() {
                // A panel that stays where it is was cut long ago.
                let stays = floor.uses.get(panel_number) == Some(&crate::reuse::PanelUse::Kept);
                if !panel.is_cut() || stays {
                    continue;
                }
                for piece in &panel.pieces {
                    let length_mm = piece.bounds.length.round();
                    let width_mm = piece.bounds.width.round();
                    let origin = CutPanel {
                        floor: floor_number,
                        panel: panel_number,
                    };
                    match groups
                        .iter_mut()
                        .find(|g| g.item.length_mm == length_mm && g.item.width_mm == width_mm)
                    {
                        Some(group) => {
                            group.item.count += 1;
                            group.panels.push(origin);
                        }
                        None => groups.push(CutGroup {
                            item: CutItem {
                                length_mm,
                                width_mm,
                                count: 1,
                            },
                            panels: vec![origin],
                        }),
                    }
                }
            }
        }
        groups.sort_by(|a, b| {
            let size = |g: &CutGroup| g.item.length_mm * g.item.width_mm;
            size(b).total_cmp(&size(a))
        });
        groups
    }

    /// The pieces that have to be cut, grouped by size, largest first.
    pub fn cut_list(&self) -> Vec<CutItem> {
        self.cut_groups().into_iter().map(|g| g.item).collect()
    }
}
