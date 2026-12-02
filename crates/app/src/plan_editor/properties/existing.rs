//! The properties of a floor that is laid today.

use floor_core::{
    ExistingFloor, OffsetMode, Plan, PlanError, Price, PriceUnit, StartCorner, regions,
};
use leptos::prelude::*;

use super::pattern_kind::pattern_kind_section;
use super::{action, corner_from_text, corner_text, edit, value_input};
use crate::calculation::{number, number_list, trimmed, whole_number};
use crate::plan_editor::snap::round_angle;
use crate::plan_editor::state::{EditorState, Item};
use crate::preferences::prefs;

/// Changes one existing floor in the plan.
fn change(
    plan: &mut Plan,
    index: usize,
    change: impl FnOnce(&mut ExistingFloor),
) -> Result<(), PlanError> {
    let mut floor = plan
        .existing()
        .get(index)
        .cloned()
        .ok_or(PlanError::NotFound)?;
    change(&mut floor);
    plan.set_existing(index, floor)
}

/// A number field of an existing floor.
fn field(
    editor: RwSignal<EditorState>,
    index: usize,
    title: &'static str,
    value: f64,
    unit: &'static str,
    apply: fn(&mut ExistingFloor, f64),
) -> impl IntoView {
    value_input(
        editor,
        String::from(title),
        value,
        unit,
        move |plan, typed| change(plan, index, |floor| apply(floor, typed)),
    )
}

/// A radio button for the offset mode.
fn mode_choice(
    editor: RwSignal<EditorState>,
    index: usize,
    text: &'static str,
    mode: OffsetMode,
    current: OffsetMode,
) -> impl IntoView {
    view! {
        <label class="choice">
            <input
                type="radio"
                name=format!("existing-mode-{index}")
                prop:checked=mode == current
                on:change=move |_| edit(editor, |plan| change(plan, index, |f| f.pattern.offset_mode = mode))
            />
            <span>{text}</span>
        </label>
    }
}

/// An existing floor: its regions, panels, pattern, position and broken panels.
pub fn existing_properties(
    editor: RwSignal<EditorState>,
    plan: &Plan,
    index: usize,
) -> impl IntoView {
    let Some(floor) = plan.existing().get(index).cloned() else {
        return ().into_any();
    };
    let units = prefs().units.get_untracked();
    let currency = prefs().currency.get_untracked();

    let covered = regions(plan)
        .iter()
        .enumerate()
        .filter(|(_, region)| plan.existing_covering(region) == Some(index))
        .map(|(number, _)| {
            view! {
                <button
                    type="button"
                    class="link"
                    on:click=move |_| editor.update(|e| e.select(Some(Item::Region(number))))
                >
                    {format!("Region {}", number + 1)}
                </button>
            }
        })
        .collect_view();

    let name = view! {
        <label>
            <span>"Name"</span>
            <input
                type="text"
                class="name"
                prop:value=floor.name.clone()
                on:change=move |event| {
                    let name = event_target_value(&event);
                    edit(editor, |plan| change(plan, index, |f| f.name = name));
                }
            />
        </label>
    };

    let per = floor.product.price.map_or(PriceUnit::Pack, |p| p.per);
    let _ = (&currency, per, Price { amount: 0.0, per });

    let offsets = floor
        .pattern
        .row_offsets_mm
        .iter()
        .map(|value| units.field(*value))
        .collect::<Vec<_>>()
        .join(" ");
    let offsets_input = view! {
        <label>
            <span>"Row offsets"</span>
            <input
                type="text"
                aria-label="Row offsets"
                prop:value=offsets
                on:change=move |event| {
                    let text = event_target_value(&event);
                    editor
                        .update(|e| match number_list("Row offsets", &text) {
                            Ok(list) => {
                                let list: Vec<f64> =
                                    list.into_iter().map(|value| units.to_mm(value)).collect();
                                e.edit(|plan| {
                                    change(plan, index, |f| f.pattern.row_offsets_mm = list)
                                });
                            }
                            Err(message) => e.message = Some(message),
                        });
                }
            />
            <span class="unit">{units.label()}</span>
        </label>
    };

    let pack = view! {
        <label>
            <span>"Panels per pack"</span>
            <input
                type="text"
                inputmode="numeric"
                aria-label="Panels per pack"
                prop:value=floor.product.panels_per_pack.to_string()
                on:change=move |event| {
                    let text = event_target_value(&event);
                    editor
                        .update(|e| match whole_number("Panels per pack", &text) {
                            Ok(typed) => {
                                e.edit(|plan| {
                                    change(plan, index, |f| f.product.panels_per_pack = typed)
                                });
                            }
                            Err(message) => e.message = Some(message),
                        });
                }
            />
            <span class="unit"></span>
        </label>
    };

    let corner = floor.pattern.start_corner;
    let corners = [
        (StartCorner::TopLeft, "Top left"),
        (StartCorner::TopRight, "Top right"),
        (StartCorner::BottomLeft, "Bottom left"),
        (StartCorner::BottomRight, "Bottom right"),
    ]
    .map(|(value, text)| {
        view! {
            <option value=corner_text(value) prop:selected=value == corner>
                {text}
            </option>
        }
    });
    let start_corner = view! {
        <label>
            <span>"Start corner"</span>
            <select on:change=move |event| {
                let chosen = corner_from_text(&event_target_value(&event));
                edit(editor, |plan| change(plan, index, |f| f.pattern.start_corner = chosen));
            }>{corners}</select>
        </label>
    };

    let straight_rows = floor.pattern.kind == floor_core::PatternKind::Straight;
    let broken = floor.broken.len();
    let _ = (number, trimmed);

    view! {
        <fieldset>
            <legend>{format!("Existing floor {}", index + 1)}</legend>
            {name}
            <p class="subtitle">"Regions"</p>
            <div>
                {if floor.regions.is_empty() {
                    view! {
                        <small>
                            "No region yet. Select a region and choose this floor in its properties."
                        </small>
                    }
                        .into_any()
                } else {
                    covered.into_any()
                }}
            </div>
        </fieldset>
        <fieldset>
            <legend>"Panels laid today"</legend>
            {field(editor, index, "Length", floor.product.length_mm, "mm", |f, v| {
                f.product.length_mm = v;
            })}
            {field(editor, index, "Width", floor.product.width_mm, "mm", |f, v| {
                f.product.width_mm = v;
            })}
            {pack}
        </fieldset>
        <fieldset>
            <legend>"Pattern laid today"</legend>
            {pattern_kind_section(
                editor,
                floor.pattern.kind.clone(),
                floor.product,
                std::sync::Arc::new(move |plan: &mut Plan, kind| {
                    change(plan, index, |f| f.pattern.kind = kind)
                }),
            )}
            {straight_rows.then(|| view! {
            {mode_choice(
                editor,
                index,
                "Offsets from the previous row",
                OffsetMode::FromPreviousRow,
                floor.pattern.offset_mode,
            )}
            {mode_choice(
                editor,
                index,
                "Offsets from the first row",
                OffsetMode::FromFirstRow,
                floor.pattern.offset_mode,
            )}
            {offsets_input}
            })}
            {field(editor, index, "Row direction", floor.pattern.row_direction_deg, "°", |f, v| {
                f.pattern.row_direction_deg = round_angle(v);
            })}
            {start_corner}
            {field(editor, index, "Shift along rows", floor.shift.x, "mm", |f, v| f.shift.x = v)}
            {field(editor, index, "Shift across rows", floor.shift.y, "mm", |f, v| f.shift.y = v)}
            <small>
                "Shift moves the grid to where the real joints are. Turn on the broken-panel "
                "tool to see the panels on the plan."
            </small>
        </fieldset>
        <fieldset>
            <legend>"Broken panels"</legend>
            <p>{format!("{broken} marked.")}</p>
            <div class="buttons">
                {action(editor, "Mark broken panels", |e| e.set_tool(crate::plan_editor::state::Tool::Broken))}
                <button
                    type="button"
                    disabled=broken == 0
                    on:click=move |_| edit(editor, |plan| change(plan, index, |f| f.broken.clear()))
                >
                    "Clear marks"
                </button>
            </div>
            <div class="buttons">
                {action(editor, "Delete existing floor", EditorState::delete_selected)}
            </div>
        </fieldset>
    }
    .into_any()
}
