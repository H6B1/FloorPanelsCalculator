//! Saving and loading projects, and errors of the whole calculation.

use floor_core::{
    EstimateError, Opening, OpeningKind, Plan, PlanRoom, Point, Price, PriceUnit, Project,
    ProjectError, Settings, estimate,
};

fn project() -> Project {
    let corners = [(0.0, 0.0), (4000.0, 0.0), (4000.0, 3000.0), (0.0, 3000.0)]
        .map(|(x, y)| Point::new(x, y))
        .to_vec();
    let mut plan = Plan::default();
    plan.add_room(PlanRoom::new("Kitchen", corners).unwrap());
    plan.add_opening(
        0,
        Opening {
            kind: OpeningKind::Door,
            wall: 0,
            offset_mm: 100.0,
            width_mm: 900.0,
            flip_hinge: false,
            opens_out: false,
        },
    )
    .unwrap();
    let settings = Settings {
        price: Some(Price {
            amount: 89.9,
            per: PriceUnit::Pack,
            currency: String::from("PLN"),
        }),
        ..Settings::default()
    };
    Project { plan, settings }
}

#[test]
fn a_saved_project_loads_unchanged() {
    let saved = project().to_json();

    assert!(saved.contains("\"version\": 1"));
    assert_eq!(Project::from_json(&saved), Ok(project()));
}

#[test]
fn other_format_versions_are_named_in_the_error() {
    let newer = project()
        .to_json()
        .replace("\"version\": 1", "\"version\": 2");

    assert_eq!(
        Project::from_json(&newer),
        Err(ProjectError::UnknownVersion(2))
    );
}

#[test]
fn a_file_that_is_not_a_project_is_refused() {
    for text in ["", "hello", "{}", "{\"version\": 1}"] {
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
        Err(EstimateError::NoRooms)
    );
}

#[test]
fn a_room_too_small_for_the_gap_is_named() {
    let settings = Settings {
        wall_gap_mm: 2000.0,
        ..Settings::default()
    };

    let error = estimate(&project().plan, &settings).unwrap_err();

    assert!(error.to_string().starts_with("Kitchen:"), "{error}");
}

#[test]
fn a_negative_price_is_rejected() {
    let mut settings = project().settings;
    settings.price.as_mut().unwrap().amount = -1.0;

    assert_eq!(
        estimate(&project().plan, &settings),
        Err(EstimateError::InvalidPrice)
    );
}

#[test]
fn doors_saved_without_swing_settings_get_the_normal_swing() {
    // A file written before these settings existed does not contain them.
    let older: String = project()
        .to_json()
        .replace("\"width_mm\": 900.0,", "\"width_mm\": 900.0")
        .lines()
        .filter(|line| !line.contains("flip_hinge") && !line.contains("opens_out"))
        .collect();

    assert_eq!(Project::from_json(&older), Ok(project()));
}
