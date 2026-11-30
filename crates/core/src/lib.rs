//! Calculation engine of the Floor Panels Calculator.
//!
//! This crate holds the rules and the maths. It knows nothing about the browser,
//! so it can be tested quickly and reused by another user interface later.
//!
//! All lengths are in **millimetres**.

pub mod panel;

pub use panel::{PanelSpec, PanelSpecError};
