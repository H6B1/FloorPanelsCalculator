//! Choosing the kind of pattern of a floor, and its settings.

use std::sync::Arc;

use floor_core::{CustomPattern, PatternKind, Plan, PlanError, Product};
use leptos::prelude::*;

use super::{edit, value_input};
use crate::plan_editor::pattern_editor::CustomEditor;
use crate::plan_editor::state::EditorState;

/// Changes the kind of pattern of one floor in the plan.
pub type SetKind = Arc<dyn Fn(&mut Plan, PatternKind) -> Result<(), PlanError> + Send + Sync>;

fn kind_value(kind: &PatternKind) -> &'static str {
    match kind {
        PatternKind::Straight => "straight",
        PatternKind::Herringbone => "herringbone",
        PatternKind::Chevron { .. } => "chevron",
        PatternKind::Custom(_) => "custom",
    }
}

/// The pattern kind list and what belongs to the chosen kind.
pub fn pattern_kind_section(
    editor: RwSignal<EditorState>,
    kind: PatternKind,
    product: Product,
    set: SetKind,
) -> impl IntoView {
    let current = kind_value(&kind);
    let options = [
        ("straight", "Straight rows"),
        ("herringbone", "Herringbone"),
        ("chevron", "Chevron"),
        ("custom", "Custom"),
    ]
    .map(|(value, text)| {
        view! {
            <option value=value prop:selected=value == current>
                {text}
            </option>
        }
    });

    let previous = kind.clone();
    let choose = {
        let set = set.clone();
        move |event: leptos::ev::Event| {
            let chosen = event_target_value(&event);
            let new = match (chosen.as_str(), &previous) {
                ("herringbone", _) => PatternKind::Herringbone,
                ("chevron", PatternKind::Chevron { angle_deg }) => PatternKind::Chevron {
                    angle_deg: *angle_deg,
                },
                ("chevron", _) => PatternKind::Chevron { angle_deg: 45.0 },
                ("custom", PatternKind::Custom(custom)) => PatternKind::Custom(custom.clone()),
                ("custom", _) => PatternKind::Custom(CustomPattern::starting(&product)),
                _ => PatternKind::Straight,
            };
            edit(editor, |plan| set(plan, new));
        }
    };

    let details = match kind {
        PatternKind::Straight => ().into_any(),
        PatternKind::Herringbone => view! {
            <small>
                "Panels at right angles in a zigzag. It fits exactly when the panel length is a "
                "whole multiple of its width. Set the row direction to 45° for the usual look. "
                "Counted without reuse."
            </small>
        }
        .into_any(),
        PatternKind::Chevron { angle_deg } => {
            let set = set.clone();
            view! {
                {value_input(
                    editor,
                    String::from("Angle"),
                    angle_deg,
                    "°",
                    move |plan, typed| set(plan, PatternKind::Chevron { angle_deg: typed }),
                )}
                <small>
                    "Panels with slanted ends that meet in V shapes; the angle is between the "
                    "panels and the rows (10 to 80°). Counted without reuse."
                </small>
            }
            .into_any()
        }
        PatternKind::Custom(custom) => {
            let set = set.clone();
            view! {
                <CustomEditor
                    custom
                    product
                    on_change=Callback::new(move |changed| {
                        edit(editor, |plan| set(plan, PatternKind::Custom(changed)))
                    })
                />
                <small>"Counted without reuse."</small>
            }
            .into_any()
        }
    };

    view! {
        <label>
            <span>"Pattern"</span>
            <select on:change=choose>{options}</select>
        </label>
        {details}
    }
}
