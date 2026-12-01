//! Runs every calculation in `tests/cases/`.
//!
//! Each file holds a project, as saved by the app, and the expected result. The
//! files do not depend on Rust, so a rewrite of the app can be checked against
//! them. To add a case, add a file.

use std::fs;
use std::path::Path;

use floor_core::{Project, estimate};
use serde_json::Value;

#[test]
fn every_case_gives_the_expected_result() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/cases");
    let mut checked = 0;

    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let case: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();

        let project = Project::from_json(&case["project"].to_string())
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let result = estimate(&project.plan, &project.settings)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let expected = &case["expected"];

        let count = |key: &str| expected[key].as_u64().unwrap() as usize;
        let summary = result.summary;
        assert_eq!(summary.panels, count("panels"), "{name}: panels");
        assert_eq!(summary.cut_panels, count("cut_panels"), "{name}: cut");
        assert_eq!(summary.spare_panels, count("spare_panels"), "{name}: spare");
        assert_eq!(summary.packs, count("packs"), "{name}: packs");

        let area = expected["floor_area_m2"].as_f64().unwrap();
        assert!(
            (summary.floor_area_m2 - area).abs() < 1e-4,
            "{name}: area {}",
            summary.floor_area_m2
        );
        match (result.cost, expected["cost"].as_f64()) {
            (Some(cost), Some(wanted)) => {
                assert!((cost - wanted).abs() < 1e-6, "{name}: cost {cost}");
            }
            (cost, wanted) => assert_eq!(cost, wanted, "{name}: cost"),
        }
        checked += 1;
    }
    assert!(checked >= 7, "only {checked} case files were found");
}
