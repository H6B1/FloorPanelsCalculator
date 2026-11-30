//! Calculation engine of the Floor Panels Calculator.
//!
//! This crate holds the rules and the maths. It knows nothing about the browser,
//! so it can be tested quickly and reused by another user interface later.
//!
//! All lengths are in **millimetres**.
//!
//! The calculation goes in this order:
//!
//! 1. Describe the product ([`PanelSpec`]), the room ([`Room`]) and the pattern
//!    ([`StraightPattern`]).
//! 2. [`lay_straight`] places panel objects on the floor and returns a [`Layout`].
//! 3. [`Summary::new`] counts panels and packs.

pub mod geometry;
pub mod layout;
pub mod panel;
pub mod pattern;
pub mod room;
pub mod summary;

pub use geometry::Rect;
pub use layout::{Layout, LayoutError, MAX_PANELS, PlacedPanel, Warning, lay_straight};
pub use panel::{PanelSpec, PanelSpecError};
pub use pattern::{PatternError, StraightPattern};
pub use room::{Room, RoomError};
pub use summary::{Summary, SummaryError};
