//! Reusing what is already there: panels that stay, and panels lifted from the
//! old floor (also cut ones) that are cut again to serve a new position.
//!
//! The matching is a heuristic: a good result, not a proven best one.
//!
//! Rules:
//! 1. An unbroken existing panel lying exactly where a new one is needed **stays**.
//! 2. Otherwise a lifted panel or offcut is used if it is large enough and has
//!    factory edges on every side where the new piece clicks into a neighbour.
//!    Panels are never turned around, so edges are matched side to side.
//! 3. Otherwise a new panel is bought.
//!
//! What is left of a lifted panel can be used again. Every cut costs the saw
//! kerf. Broken panels are never used.

use crate::geometry::{Mirror, Rect};

/// Lengths that differ by less than this are the same.
const TOLERANCE_MM: f64 = 0.5;

/// What a position of the new floor gets its panel from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelUse {
    /// The existing panel stays where it is.
    Kept,
    /// A lifted panel or an offcut is used.
    Reused,
    /// A new panel is bought.
    Buy,
}

/// How the rows of a floor are turned. Panels can only stay if both agree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Direction of the rows in degrees.
    pub direction_deg: f64,
    /// How the floor was turned over.
    pub mirror: Mirror,
}

/// A panel of a floor, planned or existing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    /// The frame the rectangles are in.
    pub frame: Frame,
    /// Panel length and width as sold.
    pub product: (f64, f64),
    /// The whole panel.
    pub panel: Rect,
    /// The smallest rectangle around what is used of it.
    pub bounds: Rect,
    /// True if what is used is exactly that rectangle (not an L shape or two parts).
    pub rectangular: bool,
    /// Existing panels only: marked as broken.
    pub broken: bool,
}

/// A piece of a panel that is ready to be cut again: its size and which of its
/// sides still have the factory edge with the lock.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Stock {
    product: (f64, f64),
    length: f64,
    width: f64,
    /// Left, right, top and bottom edge.
    factory: [bool; 4],
}

/// What a new piece needs.
#[derive(Debug, Clone, Copy)]
struct Need {
    product: (f64, f64),
    length: f64,
    width: f64,
    /// Sides that must be factory edges: they click into a neighbour.
    factory: [bool; 4],
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE_MM
}

fn same_rect(a: &Rect, b: &Rect) -> bool {
    close(a.x, b.x) && close(a.y, b.y) && close(a.length, b.length) && close(a.width, b.width)
}

/// Which sides of `bounds` are still the edge of `panel`.
fn edges(panel: &Rect, bounds: &Rect) -> [bool; 4] {
    [
        close(bounds.x, panel.x),
        close(bounds.right(), panel.right()),
        close(bounds.y, panel.y),
        close(bounds.bottom(), panel.bottom()),
    ]
}

impl Need {
    fn of(c: &Candidate) -> Self {
        if c.rectangular {
            Self {
                product: c.product,
                length: c.bounds.length,
                width: c.bounds.width,
                factory: edges(&c.panel, &c.bounds),
            }
        } else {
            // An odd shape is cut from a whole panel.
            Self {
                product: c.product,
                length: c.panel.length,
                width: c.panel.width,
                factory: [true; 4],
            }
        }
    }
}

/// Cuts one dimension. `have` and `need` are lengths along it; `lo` and `hi` are
/// the factory flags of its two ends. Returns `None` if it cannot be done, else
/// the offcut `(size, lo, hi)` if there is one, and the flags the used piece
/// has afterwards.
type Cut = (Option<(f64, bool, bool)>, [bool; 2]);

fn cut_axis(
    have: f64,
    have_edges: [bool; 2],
    need: f64,
    need_edges: [bool; 2],
    kerf: f64,
) -> Option<Cut> {
    if (need_edges[0] && !have_edges[0]) || (need_edges[1] && !have_edges[1]) {
        return None;
    }
    if have + TOLERANCE_MM < need {
        return None;
    }
    let excess = have - need;
    if excess <= TOLERANCE_MM {
        return Some((None, have_edges));
    }
    // A cut is needed, and the piece cannot lose an edge that it needs.
    if need_edges[0] && need_edges[1] {
        return None;
    }
    let left = excess - kerf;
    if left < 0.0 {
        return None;
    }
    if need_edges[1] {
        // The piece keeps the far end, the cut is at its start.
        Some((Some((left, have_edges[0], false)), [false, have_edges[1]]))
    } else {
        // The cut is at the end; the piece keeps the start.
        Some((Some((left, false, have_edges[1])), [have_edges[0], false]))
    }
}

/// Takes `need` out of `stock`. Returns what is left over, or `None`.
fn take(stock: &Stock, need: &Need, kerf: f64) -> Option<Vec<Stock>> {
    if stock.product != need.product {
        return None;
    }
    let f = stock.factory;
    let n = need.factory;
    let (length_left, x_flags) =
        cut_axis(stock.length, [f[0], f[1]], need.length, [n[0], n[1]], kerf)?;
    let (width_left, _) = cut_axis(stock.width, [f[2], f[3]], need.width, [n[2], n[3]], kerf)?;
    let mut left = Vec::new();
    if let Some((size, lo, hi)) = length_left {
        // The strip cut off the end, as wide as the stock.
        left.push(Stock {
            product: stock.product,
            length: size,
            width: stock.width,
            factory: [lo, hi, f[2], f[3]],
        });
    }
    if let Some((size, lo, hi)) = width_left {
        // The strip cut off the side, as long as the piece that was used.
        left.push(Stock {
            product: stock.product,
            length: need.length,
            width: size,
            factory: [x_flags[0], x_flags[1], lo, hi],
        });
    }
    Some(left)
}

/// Decides where every planned panel comes from.
///
/// `kerf` is the width of a saw cut and `min_size` the smallest offcut that is
/// kept. The result has one entry per planned panel, in the same order.
pub fn match_panels(
    planned: &[Candidate],
    existing: &[Candidate],
    kerf: f64,
    min_size: f64,
) -> Vec<PanelUse> {
    let mut uses = vec![PanelUse::Buy; planned.len()];
    let mut taken = vec![false; existing.len()];

    // 1. Panels that stay.
    for (i, new) in planned.iter().enumerate() {
        let stays = existing.iter().enumerate().find(|(j, old)| {
            !taken[*j]
                && !old.broken
                && old.frame == new.frame
                && old.product == new.product
                && same_rect(&old.panel, &new.panel)
                && same_rect(&old.bounds, &new.bounds)
        });
        if let Some((j, _)) = stays {
            taken[j] = true;
            uses[i] = PanelUse::Kept;
        }
    }

    // 2. Everything else that is whole and not broken is lifted.
    let mut stock: Vec<Stock> = existing
        .iter()
        .enumerate()
        .filter(|(j, old)| !taken[*j] && !old.broken && old.rectangular)
        .map(|(_, old)| Stock {
            product: old.product,
            length: old.bounds.length,
            width: old.bounds.width,
            factory: edges(&old.panel, &old.bounds),
        })
        .collect();

    // Big pieces first, so that whole panels are not wasted on small ones.
    let mut order: Vec<usize> = (0..planned.len())
        .filter(|&i| uses[i] == PanelUse::Buy)
        .collect();
    order.sort_by(|&a, &b| {
        let area = |i: usize| {
            let n = Need::of(&planned[i]);
            n.length * n.width
        };
        area(b).total_cmp(&area(a))
    });

    for i in order {
        let need = Need::of(&planned[i]);
        // The fitting stock with the least waste.
        let best = stock
            .iter()
            .enumerate()
            .filter(|(_, s)| take(s, &need, kerf).is_some())
            .min_by(|(_, a), (_, b)| (a.length * a.width).total_cmp(&(b.length * b.width)))
            .map(|(index, _)| index);
        if let Some(index) = best {
            let source = stock.remove(index);
            let left = take(&source, &need, kerf).unwrap_or_default();
            stock.extend(
                left.into_iter()
                    .filter(|s| s.length >= min_size && s.width >= min_size),
            );
            uses[i] = PanelUse::Reused;
        }
    }
    uses
}
