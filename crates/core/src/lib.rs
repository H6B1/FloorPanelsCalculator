//! Calculation engine of the Floor Panels Calculator.
//!
//! This crate holds the rules and the maths. It knows nothing about the browser,
//! so it can be tested quickly and reused by another user interface later.
//!
//! All lengths are in **millimetres**.
//!
//! [`estimate()`] does the whole calculation from a [`Plan`] and [`Settings`]:
//!
//! 1. For every region, [`Area::new`] takes away the wall gap.
//! 2. [`lay_straight`] places panel objects on it and cuts them to its shape.
//! 3. [`Summary::new`] counts spares and packs.
//!
//! A [`Project`] is a plan with its settings, as saved to a file.

pub mod area;
pub mod doorways;
pub mod estimate;
pub mod existing;
pub mod floors;
pub mod geometry;
pub mod layout;
pub mod optimize;
pub mod panel;
pub mod pattern;
pub mod plan;
pub mod project;
pub mod regions;
pub mod reuse;
pub mod settings;
pub mod summary;
pub mod tiling;

pub use area::{Area, AreaError};
pub use doorways::{Doorway, doorway};
pub use estimate::{Estimate, EstimateError, FloorEstimate, ProductEstimate, estimate};
pub use existing::{ExistingFloor, ExistingLayout, PanelId, lay_existing};
pub use floors::{Alignment, Floor};
pub use geometry::{Mirror, Point, Rect, distance_to_segment, rotate, segments_touch};
pub use layout::{
    Layout, LayoutError, MAX_PANELS, Piece, PlacedPanel, Warning, lay_straight, natural_origin,
};
pub use optimize::{
    BestStart, CutGroup, CutItem, CutPanel, StartOption, UseShare, UseTotals, best_start,
};
pub use panel::{PanelSpec, PanelSpecError};
pub use pattern::{PatternError, StraightPattern};
pub use plan::{
    DEFAULT_THICKNESS_MM, InnerWall, MAX_THICKNESS_MM, MIN_WALL_MM, Opening, OpeningKind, Plan,
    PlanError, PlanPart, Swing, Wall, WallHit, WallRef,
};
pub use project::{Background, PROJECT_VERSION, Project, ProjectError};
pub use regions::{Region, regions};
pub use reuse::PanelUse;
pub use settings::{
    CustomPattern, OffsetMode, PatternKind, PatternSpec, Price, PriceUnit, Product, Settings,
    StartCorner, UnitPanel,
};
pub use summary::{Summary, SummaryError};
pub use tiling::{TilingError, UnitPattern, lay_unit, unit_pattern};
