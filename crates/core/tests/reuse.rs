//! Reusing panels, as examples. Panels are 1000 x 200 mm.

use floor_core::reuse::{Candidate, Frame, PanelUse, match_panels};
use floor_core::{Mirror, Rect};

const KERF: f64 = 2.0;
const MIN: f64 = 50.0;

fn frame() -> Frame {
    Frame {
        direction_deg: 0.0,
        mirror: Mirror::default(),
    }
}

/// A whole panel with its left side at `x`, in row `row`.
fn whole(x: f64, row: f64) -> Candidate {
    let panel = Rect {
        x,
        y: row * 200.0,
        length: 1000.0,
        width: 200.0,
    };
    Candidate {
        frame: frame(),
        product: (1000.0, 200.0),
        panel,
        bounds: panel,
        rectangular: true,
        broken: false,
    }
}

/// A panel that is cut so that only its first `length` mm are used.
fn short(x: f64, row: f64, length: f64) -> Candidate {
    let mut c = whole(x, row);
    c.bounds.length = length;
    c
}

/// A panel that is cut so that only its last `length` mm are used.
fn short_at_end(x: f64, row: f64, length: f64) -> Candidate {
    let mut c = whole(x, row);
    c.bounds.x = x + 1000.0 - length;
    c.bounds.length = length;
    c
}

#[test]
fn a_panel_in_the_same_place_stays() {
    let uses = match_panels(&[whole(0.0, 0.0)], &[whole(0.0, 0.0)], KERF, MIN);
    assert_eq!(uses, [PanelUse::Kept]);
}

#[test]
fn a_broken_panel_does_not_stay_and_is_not_reused() {
    let mut old = whole(0.0, 0.0);
    old.broken = true;
    let uses = match_panels(&[whole(0.0, 0.0)], &[old], KERF, MIN);
    assert_eq!(uses, [PanelUse::Buy]);
}

#[test]
fn a_lifted_whole_panel_serves_another_position() {
    // The old panel lies in row 5; the new floor needs one in row 0.
    let uses = match_panels(&[whole(0.0, 0.0)], &[whole(0.0, 5.0)], KERF, MIN);
    assert_eq!(uses, [PanelUse::Reused]);
}

#[test]
fn the_offcut_of_a_cut_is_used_again() {
    // One piece keeps its left lock, the next one its right lock, like the two
    // ends of a row. One whole panel is lifted: 400 + 2 + 400 fits in 1000.
    let uses = match_panels(
        &[short(0.0, 0.0, 400.0), short_at_end(0.0, 1.0, 400.0)],
        &[whole(0.0, 5.0)],
        KERF,
        MIN,
    );
    assert_eq!(uses, [PanelUse::Reused, PanelUse::Reused]);
}

#[test]
fn the_kerf_counts() {
    // 500 + 500 does not fit in 1000 because the cut takes 2 mm.
    let uses = match_panels(
        &[short(0.0, 0.0, 500.0), short_at_end(0.0, 1.0, 500.0)],
        &[whole(0.0, 5.0)],
        KERF,
        MIN,
    );
    assert_eq!(uses, [PanelUse::Reused, PanelUse::Buy]);
}

#[test]
fn an_offcut_cannot_be_turned_around() {
    // Both pieces need their left lock, but the offcut of the first has its lock on
    // the right. Panels are never turned around.
    let uses = match_panels(
        &[short(0.0, 0.0, 400.0), short(0.0, 1.0, 400.0)],
        &[whole(0.0, 5.0)],
        KERF,
        MIN,
    );
    assert_eq!(uses, [PanelUse::Reused, PanelUse::Buy]);
}

#[test]
fn the_cut_end_of_an_offcut_cannot_serve_a_piece_that_needs_that_lock() {
    // The new piece is cut at its start, so it needs the lock at its end. The
    // lifted piece was cut at its end: no lock there.
    let uses = match_panels(
        &[short_at_end(0.0, 0.0, 400.0)],
        &[short(0.0, 5.0, 600.0)],
        KERF,
        MIN,
    );
    assert_eq!(uses, [PanelUse::Buy]);
}

#[test]
fn a_whole_panel_needs_a_whole_panel() {
    let uses = match_panels(&[whole(0.0, 0.0)], &[short(0.0, 5.0, 600.0)], KERF, MIN);
    assert_eq!(uses, [PanelUse::Buy]);
}

#[test]
fn other_products_are_not_mixed() {
    let mut old = whole(0.0, 5.0);
    old.product = (1200.0, 200.0);
    old.panel.length = 1200.0;
    old.bounds.length = 1200.0;
    assert_eq!(
        match_panels(&[whole(0.0, 0.0)], &[old], KERF, MIN),
        [PanelUse::Buy]
    );
}

#[test]
fn a_panel_is_not_used_twice() {
    let uses = match_panels(
        &[whole(0.0, 0.0), whole(0.0, 1.0)],
        &[whole(0.0, 5.0)],
        KERF,
        MIN,
    );
    assert_eq!(uses.iter().filter(|&&u| u == PanelUse::Reused).count(), 1);
}
