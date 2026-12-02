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
pub const PROJECT_VERSION: u32 = 2;

/// A saved project.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// Rooms, doors and windows.
    pub plan: Plan,
    /// Product, pattern, rules and price.
    pub settings: Settings,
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
        serde_json::from_str(text).map_err(invalid)
    }
}
