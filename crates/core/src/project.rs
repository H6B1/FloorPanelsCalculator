//! The project file: what is saved and loaded.
//!
//! The format is JSON, so other programs and a later rewrite of this app can
//! read it.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::plan::Plan;
use crate::settings::Settings;

/// Version of the file format written by this program. Raise it when the format
/// changes in a way that older programs cannot read.
pub const PROJECT_VERSION: u32 = 4;

/// A saved project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Rooms, doors and windows.
    pub plan: Plan,
    /// Product, pattern, rules and price.
    pub settings: Settings,
    /// A picture under the plan, for tracing (a photo or scan of the floor).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Background>,
}

/// A picture of the floor seen from above, drawn under the plan so that walls can
/// be traced. It plays no part in the calculation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Background {
    /// The picture as a `data:` URL, so that it travels inside the project file.
    pub image: String,
    /// Left edge on the plan, in millimetres.
    pub x_mm: f64,
    /// Top edge on the plan, in millimetres.
    pub y_mm: f64,
    /// Width on the plan. The height follows from the picture's shape.
    pub width_mm: f64,
    /// Height divided by width of the picture.
    pub aspect: f64,
    /// The width the picture had when it was added. The size is shown as a
    /// percentage of it, because a picture has no real length of its own. 0 (a
    /// file without it) means the current width.
    #[serde(default)]
    pub base_width_mm: f64,
    /// 0 (invisible) to 1 (solid).
    pub opacity: f64,
    /// Whether it is drawn. A hidden picture is kept in the file.
    #[serde(default = "shown")]
    pub visible: bool,
}

fn shown() -> bool {
    true
}

impl Background {
    /// Height on the plan, in millimetres.
    pub fn height_mm(&self) -> f64 {
        self.width_mm * self.aspect
    }

    /// The size as a percentage of the size when added (100 = as added).
    pub fn scale_percent(&self) -> f64 {
        let base = if self.base_width_mm > 0.0 {
            self.base_width_mm
        } else {
            self.width_mm
        };
        self.width_mm / base * 100.0
    }

    /// Sets the size as a percentage of the size when added.
    pub fn set_scale_percent(&mut self, percent: f64) {
        if self.base_width_mm <= 0.0 {
            self.base_width_mm = self.width_mm;
        }
        self.width_mm = self.base_width_mm * percent / 100.0;
    }

    /// True if the numbers can be drawn: finite, a real size, opacity from 0 to 1.
    pub fn is_valid(&self) -> bool {
        [
            self.x_mm,
            self.y_mm,
            self.width_mm,
            self.aspect,
            self.opacity,
        ]
        .iter()
        .all(|n| n.is_finite())
            && self.width_mm > 0.0
            && self.aspect > 0.0
            && self.base_width_mm >= 0.0
            && (0.0..=1.0).contains(&self.opacity)
            && self.image.starts_with("data:image/")
    }
}

/// Why a project file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    /// The file is not a project, or its contents are not valid.
    NotAProject(String),
    /// The file was written in a format this program does not know.
    UnknownVersion(u32),
}

impl fmt::Display for ProjectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProject(reason) => write!(f, "This is not a valid project file: {reason}"),
            Self::UnknownVersion(version) => write!(
                f,
                "The file uses format version {version}; this program reads version {PROJECT_VERSION}."
            ),
        }
    }
}

/// The whole file: the version, then the fields of the project.
#[derive(Serialize)]
struct FileOut<'a> {
    version: u32,
    #[serde(flatten)]
    project: &'a Project,
}

/// Read before anything else, to give a clear message for other versions.
#[derive(Deserialize)]
struct Header {
    version: u32,
}

impl Project {
    /// The contents of a project file.
    pub fn to_json(&self) -> String {
        let file = FileOut {
            version: PROJECT_VERSION,
            project: self,
        };
        // Writing cannot fail: all keys are text and nothing is read from disk.
        serde_json::to_string_pretty(&file).expect("a project can always be written as JSON")
    }

    /// Reads a project file. Invalid rooms or openings are refused.
    pub fn from_json(text: &str) -> Result<Self, ProjectError> {
        let invalid = |error: serde_json::Error| ProjectError::NotAProject(error.to_string());
        let header: Header = serde_json::from_str(text).map_err(invalid)?;
        if header.version != PROJECT_VERSION {
            return Err(ProjectError::UnknownVersion(header.version));
        }
        let project: Self = serde_json::from_str(text).map_err(invalid)?;
        if project.background.as_ref().is_some_and(|b| !b.is_valid()) {
            return Err(ProjectError::NotAProject(String::from(
                "the background picture is not valid",
            )));
        }
        Ok(project)
    }
}
