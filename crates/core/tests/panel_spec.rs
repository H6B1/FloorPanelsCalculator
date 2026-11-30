//! How a panel product behaves. Read these tests as examples of its use.
//!
//! Files in `tests/` can only use what the crate makes public, exactly like the
//! user interface does.

use floor_core::{PanelSpec, PanelSpecError};

/// Decimal numbers are not stored exactly, so they are compared with a small
/// tolerance instead of `==`.
fn assert_close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "expected {expected}, got {actual}"
    );
}

#[test]
fn panel_area_is_length_times_width_in_square_metres() {
    // Example product: 1285 mm x 192 mm, 8 panels in a pack.
    let panel = PanelSpec::new(1285.0, 192.0, 8).unwrap();

    // 1285 * 192 = 246 720 mm² = 0.24672 m²
    assert_close(panel.panel_area_m2(), 0.24672);
}

#[test]
fn pack_area_is_panel_area_times_panels_per_pack() {
    let panel = PanelSpec::new(1285.0, 192.0, 8).unwrap();

    // 0.24672 m² * 8 = 1.97376 m², which a label would round to 1.97 m².
    assert_close(panel.pack_area_m2(), 1.97376);
}

#[test]
fn values_can_be_read_back() {
    let panel = PanelSpec::new(1285.0, 192.0, 8).unwrap();

    assert_close(panel.length_mm(), 1285.0);
    assert_close(panel.width_mm(), 192.0);
    assert_eq!(panel.panels_per_pack(), 8);
}

#[test]
fn impossible_lengths_are_rejected() {
    for length in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            PanelSpec::new(length, 192.0, 8),
            Err(PanelSpecError::InvalidLength),
            "length {length} should be rejected"
        );
    }
}

#[test]
fn impossible_widths_are_rejected() {
    for width in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(
            PanelSpec::new(1285.0, width, 8),
            Err(PanelSpecError::InvalidWidth),
            "width {width} should be rejected"
        );
    }
}

#[test]
fn a_pack_cannot_be_empty() {
    assert_eq!(
        PanelSpec::new(1285.0, 192.0, 0),
        Err(PanelSpecError::EmptyPack)
    );
}
