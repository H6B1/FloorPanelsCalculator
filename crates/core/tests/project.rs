//! Saving and loading projects, and errors of the whole calculation.

use floor_core::{
    Background, EstimateError, Floor, InnerWall, Opening, OpeningKind, Plan, Point, Price,
    PriceUnit, Product, Project, ProjectError, Settings, WallRef, estimate,
};

/// A 4 x 3 m outline with a wall down the middle, a door in the top wall, and one
/// floor over the left region.
fn project() -> Project {
    let corners = [(0.0, 0.0), (4000.0, 0.0), (4000.0, 3000.0), (0.0, 3000.0)]
        .map(|(x, y)| Point::new(x, y))
        .to_vec();
    let mut plan = Plan::default();
    plan.create_outline(corners).unwrap();
    plan.add_inner_wall(InnerWall {
        start: Point::new(2000.0, 0.0),
        end: Point::new(2000.0, 3000.0),
        thickness_mm: 100.0,
    })
    .unwrap();
    plan.add_opening(Opening {
        kind: OpeningKind::Door,
        host: WallRef::Outline(0),
        offset_mm: 100.0,
        width_mm: 900.0,
        flip_hinge: false,
        opens_out: false,
        double: false,
    })
    .unwrap();
    let mut floor = Floor::new("Floor 1");
    floor.product = Product {
        price: Some(Price {
            amount: 89.9,
            per: PriceUnit::Pack,
        }),
        ..Product::default()
    };
    plan.add_floor(floor).unwrap();
    plan.assign_region(0, Some(0)).unwrap();
    Project {
        plan,
        settings: Settings {
            wall_gap_mm: 7.5,
            ..Settings::default()
        },
        background: None,
    }
}

#[test]
fn a_saved_project_loads_unchanged() {
    let saved = project().to_json();

    assert!(saved.contains("\"version\": 4"));
    assert_eq!(Project::from_json(&saved), Ok(project()));
}

#[test]
fn other_format_versions_are_named_in_the_error() {
    let newer = project()
        .to_json()
        .replace("\"version\": 4", "\"version\": 5");

    assert_eq!(
        Project::from_json(&newer),
        Err(ProjectError::UnknownVersion(5))
    );
}

#[test]
fn files_from_older_versions_are_named_as_old() {
    for version in [1, 2, 3] {
        assert_eq!(
            Project::from_json(&format!("{{\"version\": {version}}}")),
            Err(ProjectError::UnknownVersion(version))
        );
    }
}

#[test]
fn a_file_that_is_not_a_project_is_refused() {
    for text in ["", "hello", "{}", "{\"version\": 4}"] {
        assert!(
            matches!(Project::from_json(text), Err(ProjectError::NotAProject(_))),
            "input: {text:?}"
        );
    }
}

#[test]
fn a_file_with_an_impossible_door_is_refused() {
    let edited = project()
        .to_json()
        .replace("\"width_mm\": 900.0", "\"width_mm\": 90000.0");

    assert!(matches!(
        Project::from_json(&edited),
        Err(ProjectError::NotAProject(_))
    ));
}

#[test]
fn an_empty_plan_has_no_estimate() {
    assert_eq!(
        estimate(&Plan::default(), &Settings::default()),
        Err(EstimateError::NoRegions)
    );
}

#[test]
fn a_floor_in_a_region_too_small_for_the_gap_is_named() {
    let settings = Settings {
        wall_gap_mm: 2000.0,
        ..Settings::default()
    };

    let error = estimate(&project().plan, &settings).unwrap_err();

    assert!(error.to_string().starts_with("Floor 1:"), "{error}");
}

#[test]
fn a_negative_price_is_rejected() {
    let project = project();
    let mut floor = project.plan.floors()[0].clone();
    floor.product.price.as_mut().unwrap().amount = -1.0;
    let mut plan = project.plan.clone();
    plan.set_floor(0, floor).unwrap();

    let error = estimate(&plan, &project.settings).unwrap_err();

    assert_eq!(
        error,
        EstimateError::Floor {
            name: String::from("Floor 1"),
            reason: String::from("The price must be zero or more.")
        }
    );
}

#[test]
fn doors_saved_without_swing_settings_get_the_normal_ones() {
    // A file written before these settings existed does not contain them. Files
    // with the old `floor_side_a` and `floor_side_b` fields still load.
    let older: String = project()
        .to_json()
        .lines()
        .filter(|line| !["flip_hinge", "opens_out"].iter().any(|n| line.contains(n)))
        .collect();

    let loaded = Project::from_json(&older).unwrap();
    let door = loaded.plan.openings()[0];
    assert!(!door.flip_hinge && !door.opens_out);

    let old_fields = project().to_json().replace(
        "\"double\": false",
        "\"double\": false, \"floor_side_a\": true, \"floor_side_b\": false",
    );
    assert!(Project::from_json(&old_fields).is_ok());
}

#[test]
fn an_inner_wall_outside_the_outline_in_a_file_is_refused() {
    let mut file: serde_json::Value = serde_json::from_str(&project().to_json()).unwrap();
    file["plan"]["inner_walls"][0]["start"]["x"] = serde_json::json!(9000.0);

    assert!(
        matches!(
            Project::from_json(&file.to_string()),
            Err(ProjectError::NotAProject(_))
        ),
        "{file}"
    );
}

fn picture() -> Background {
    Background {
        image: String::from("data:image/png;base64,AAAA"),
        x_mm: -500.0,
        y_mm: 250.0,
        width_mm: 12_000.0,
        aspect: 0.75,
        base_width_mm: 6_000.0,
        opacity: 0.4,
        visible: true,
    }
}

#[test]
fn a_background_picture_is_saved_with_the_project() {
    let with_picture = Project {
        background: Some(picture()),
        ..project()
    };

    let loaded = Project::from_json(&with_picture.to_json()).unwrap();

    assert_eq!(loaded, with_picture);
    assert_eq!(loaded.background.unwrap().height_mm(), 9_000.0);
}

#[test]
fn a_project_without_a_picture_does_not_mention_one() {
    assert!(!project().to_json().contains("background"));
}

#[test]
fn a_background_that_is_not_a_picture_or_has_bad_numbers_is_refused() {
    for bad in [
        Background {
            opacity: 1.5,
            visible: true,
            ..picture()
        },
        Background {
            width_mm: 0.0,
            ..picture()
        },
        Background {
            image: String::from("https://example.com/x.png"),
            ..picture()
        },
    ] {
        let file = Project {
            background: Some(bad),
            ..project()
        };
        assert!(Project::from_json(&file.to_json()).is_err());
    }
}

#[test]
fn the_size_of_a_picture_is_a_percentage_of_the_size_when_it_was_added() {
    let mut background = picture();
    assert_eq!(background.scale_percent(), 200.0);

    background.set_scale_percent(50.0);

    assert_eq!(background.width_mm, 3_000.0);
    // A file without the base width counts the current width as 100 %.
    let old = Background {
        base_width_mm: 0.0,
        ..picture()
    };
    assert_eq!(old.scale_percent(), 100.0);
}
