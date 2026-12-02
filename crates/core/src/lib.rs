//! Calculation engine of the Floor Panels Calculator.
//!
//! This crate holds the rules and the maths. It knows nothing about the browser,
//! so it can be tested quickly and reused by another user interface later.
//!
//! All lengths are in **millimetres**.
//!
//! [`estimate()`] does the whole calculation from a [`Plan`] and [`Settings`]:
//!
//! 1. For every room, [`Floor::new`] takes away the wall gap.
//! 2. [`lay_straight`] places panel objects on it and cuts them to its shape.
//! 3. [`Summary::new`] counts spares and packs.
//!
//! A [`Project`] is a plan with its settings, as saved to a file.

pub mod estimate;
pub mod floor;
pub mod geometry;
pub mod layout;
pub mod panel;
pub mod pattern;
pub mod plan;
pub mod project;
pub mod regions;
pub mod settings;
pub mod summary;

pub use estimate::{Estimate, EstimateError, RegionEstimate, estimate};
pub use floor::{Floor, FloorError};
pub use geometry::{Point, Rect, distance_to_segment, rotate, segments_touch};
pub use layout::{
    Layout, LayoutError, MAX_PANELS, Piece, PlacedPanel, Warning, lay_straight, natural_origin,
};
pub use panel::{PanelSpec, PanelSpecError};
pub use pattern::{PatternError, StraightPattern};
pub use plan::{
    DEFAULT_THICKNESS_MM, InnerWall, MAX_THICKNESS_MM, MIN_WALL_MM, Opening, OpeningKind, Plan,
    PlanError, Swing, Wall, WallHit, WallRef,
};
pub use project::{PROJECT_VERSION, Project, ProjectError};
pub use regions::{Region, regions};
pub use settings::{OffsetMode, Price, PriceUnit, Settings};
pub use summary::{Summary, SummaryError};
