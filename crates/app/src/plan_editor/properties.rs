//! The properties panel: the variables of the selected object, or the settings
//! of the active tool. Changes apply when a field is left or Enter is pressed.

use floor_core::{
    Alignment, Floor, InnerWall, OffsetMode, Opening, OpeningKind, Plan, PlanError, Point, Price,
    PriceUnit, Settings, StartCorner, WallRef, best_start, regions,
};
use leptos::prelude::*;

mod existing;
mod pattern_kind;
use pattern_kind::pattern_kind_section;

use super::EditorMode;
use super::snap::{polar, round_angle};
use super::state::{EditorState, Item, Tool};
use super::view::ViewBox;
use crate::calculation::{number, number_list, trimmed, whole_number};
use crate::field::{Field, LengthField};
use crate::preferences::prefs;

/// The colour of a floor on the plan, a little stronger so that it shows in lists.
fn floor_colour(floor: usize) -> &'static str {
    const COLOURS: [&str; 6] = [
        "rgb(217 185 140)",
        "rgb(120 180 200)",
        "rgb(150 200 130)",
        "rgb(220 150 170)",
        "rgb(190 170 220)",
        "rgb(230 205 110)",
    ];
    COLOURS[floor % COLOURS.len()]
}

/// The style of a list entry: its "■" takes the colour of the floor.
fn option_colour(floor: usize) -> String {
    format!("color: {}", floor_colour(floor))
}

/// A small square in the colour of a floor, shown next to a list. Nothing if there
/// is no floor.
fn swatch(floor: RwSignal<Option<usize>>) -> impl IntoView {
    move || {
        floor.get().map(|floor| {
            view! { <span class="swatch" style=format!("background: {}", floor_colour(floor))></span> }
        })
    }
}

/// Changes the plan; a refused change shows its reason.
fn edit(editor: RwSignal<EditorState>, change: impl FnOnce(&mut Plan) -> Result<(), PlanError>) {
    editor.update(|e| {
        e.edit(change);
    });
}

/// A labelled number field that applies its value to the plan when it is left.
fn value_input<F>(
    editor: RwSignal<EditorState>,
    title: String,
    value: f64,
    unit: &'static str,
    apply: F,
) -> impl IntoView
where
    F: Fn(&mut Plan, f64) -> Result<(), PlanError> + 'static,
{
    let name = title.clone();
    // "mm" in a call means a length, shown in the unit the person chose.
    let length = unit == "mm";
    let shown_unit = if length {
        prefs().units.get_untracked().label()
    } else {
        unit
    };
    view! {
        <label>
            <span>{title}</span>
            {coord_input(editor, name, value, length, apply)}
            <span class="unit">{shown_unit}</span>
        </label>
    }
}

/// Only the input of [`value_input`], for tables. `length` says whether the value
/// is a length (in millimetres), which is shown and typed in the chosen unit.
fn coord_input<F>(
    editor: RwSignal<EditorState>,
    name: String,
    value: f64,
    length: bool,
    apply: F,
) -> impl IntoView
where
    F: Fn(&mut Plan, f64) -> Result<(), PlanError> + 'static,
{
    let units = prefs().units.get_untracked();
    let shown = if length {
        units.field(value)
    } else {
        trimmed(value)
    };
    view! {
        <input
            type="text"
            inputmode="decimal"
            aria-label=name.clone()
            prop:value=shown
            on:change=move |event| {
                let text = event_target_value(&event);
                editor
                    .update(|e| match number(&name, &text) {
                        Ok(typed) => {
                            let typed = if length { units.to_mm(typed) } else { typed };
                            e.edit(|plan| apply(plan, typed));
                        }
                        Err(message) => e.message = Some(message),
                    });
            }
        />
    }
}

/// A labelled checkbox that writes a yes/no value into the plan.
fn toggle_input<F>(
    editor: RwSignal<EditorState>,
    title: &'static str,
    on: bool,
    apply: F,
) -> impl IntoView
where
    F: Fn(&mut Plan, bool) -> Result<(), PlanError> + 'static,
{
    view! {
        <label class="choice">
            <input
                type="checkbox"
                prop:checked=on
                on:change=move |event| {
                    let checked = event_target_checked(&event);
                    edit(editor, |plan| apply(plan, checked));
                }
            />
            <span>{title}</span>
        </label>
    }
}

/// A button.
fn action(
    editor: RwSignal<EditorState>,
    title: &'static str,
    run: impl Fn(&mut EditorState) + 'static,
) -> impl IntoView {
    view! {
        <button type="button" on:click=move |_| editor.update(|e| run(e))>
            {title}
        </button>
    }
}

/// What is shown on the right: the active tool's settings, or the selection.
#[component]
pub fn Properties(
    editor: RwSignal<EditorState>,
    door_width: RwSignal<String>,
    window_width: RwSignal<String>,
    from_corner: RwSignal<String>,
    thickness: RwSignal<String>,
    double_window: RwSignal<bool>,
    settings: Signal<Settings>,
    mode: EditorMode,
    view_box: RwSignal<ViewBox>,
) -> impl IntoView {
    // Rebuilt when the tool, the selection or the plan changes.
    let units = prefs().units;
    let currency = prefs().currency;
    // The unit and the currency are part of the value, so that the panel is rebuilt
    // when they change: a memo only notifies when its value is different.
    let shown = Memo::new(move |_| {
        editor.with(|e| {
            (
                e.tool,
                e.selection,
                e.plan.clone(),
                units.get(),
                currency.get(),
            )
        })
    });

    view! {
        <h2>"Properties"</h2>
        {move || {
            let (tool, selection, plan, _, _) = shown.get();
            if tool != Tool::Select {
                return tool_options(
                    editor,
                    tool,
                    door_width,
                    window_width,
                    from_corner,
                    thickness,
                    double_window,
                )
                    .into_any();
            }
            match selection {
                None => {
                    view! {
                        <p class="hint">
                            "Nothing is selected. Click an object on the plan or in the list."
                        </p>
                    }
                        .into_any()
                }
                Some(Item::Outline) => outline_properties(editor, &plan).into_any(),
                Some(Item::Corner(corner)) => corner_properties(editor, &plan, corner).into_any(),
                Some(Item::Wall(WallRef::Outline(wall))) => {
                    outline_wall_properties(editor, &plan, wall).into_any()
                }
                Some(Item::Wall(WallRef::Inner(wall))) => {
                    inner_wall_properties(editor, &plan, wall).into_any()
                }
                Some(Item::Opening(opening)) => {
                    opening_properties(editor, &plan, opening).into_any()
                }
                Some(Item::Region(region)) => region_properties(editor, &plan, region, mode).into_any(),
                Some(Item::Floor(floor)) => {
                    floor_properties(editor, &plan, floor, settings).into_any()
                }
                Some(Item::Existing(floor)) => {
                    existing::existing_properties(editor, &plan, floor).into_any()
                }
                Some(Item::Background) => {
                    crate::background::PictureProperties(crate::background::PicturePropertiesProps {
                        editor,
                        view_box,
                    })
                    .into_any()
                }
            }
        }}
    }
}

/// Settings of the drawing tools.
fn tool_options(
    editor: RwSignal<EditorState>,
    tool: Tool,
    door_width: RwSignal<String>,
    window_width: RwSignal<String>,
    from_corner: RwSignal<String>,
    thickness: RwSignal<String>,
    double_window: RwSignal<bool>,
) -> impl IntoView {
    match tool {
        Tool::Select => ().into_any(),
        Tool::Outline if editor.with_untracked(|e| !e.plan.outline().is_empty()) => view! {
            <fieldset>
                <legend>"Outline"</legend>
                <small>
                    "Click on a wall of the outline to add a corner there, then switch to "
                    "Select and drag it. This turns a rectangle into an L-shape. "
                    "To remove a corner, select it and press Delete."
                </small>
            </fieldset>
        }
        .into_any(),
        Tool::Outline => outline_tool(editor).into_any(),
        Tool::Wall => view! {
            <fieldset>
                <legend>"Inner wall"</legend>
                <LengthField label="Thickness" value=thickness />
                <small>
                    "Click the start and the end. Ends snap to walls and corners; "
                    "hold Shift to place them freely. Right click cancels."
                </small>
            </fieldset>
        }
        .into_any(),
        Tool::Broken => view! {
            <fieldset>
                <legend>"Broken panels"</legend>
                <small>
                    "The panels of the existing floors are shown. Click a panel to mark it as "
                    "broken (red, with a cross), click it again to make it whole. Broken panels "
                    "are replaced and never reused. Right click or Escape to stop."
                </small>
            </fieldset>
        }
        .into_any(),
        Tool::Opening(kind) => {
            let (legend, width) = match kind {
                OpeningKind::Door => ("Add a door", door_width),
                OpeningKind::Window => ("Add a window", window_width),
            };
            view! {
                <fieldset>
                    <legend>{legend}</legend>
                    <LengthField label="Width" value=width />
                    <LengthField label="From closest corner" value=from_corner />
                    {(kind == OpeningKind::Window)
                        .then(|| view! {
                            <label class="choice">
                                <input
                                    type="checkbox"
                                    prop:checked=move || double_window.get()
                                    on:change=move |event| double_window.set(event_target_checked(&event))
                                />
                                <span>"Double window (two sashes)"</span>
                            </label>
                        })}
                    <small>
                        "Point at a wall to see the preview, then click. "
                        "Leave the distance empty to follow the mouse."
                    </small>
                </fieldset>
            }
            .into_any()
        }
    }
}

/// Drawing the outline: click, or type each wall.
fn outline_tool(editor: RwSignal<EditorState>) -> impl IntoView {
    let length = RwSignal::new(String::from("4000"));
    let degrees = RwSignal::new(String::from("0"));
    let drawing = Memo::new(move |_| editor.with(|e| !e.draft.is_empty()));

    let add_wall = move |event: leptos::ev::SubmitEvent| {
        // Stops the browser from reloading the page.
        event.prevent_default();
        let typed = (
            number("Length", &length.get_untracked()),
            number("Angle", &degrees.get_untracked()),
        );
        editor.update(|e| match typed {
            (Ok(length), Ok(degrees)) => e.add_wall(length, degrees),
            (Err(message), _) | (_, Err(message)) => e.message = Some(message),
        });
    };

    view! {
        <form on:submit=add_wall>
            <fieldset>
                <legend>"Draw the outline"</legend>
                <small>
                    "Click the corners of the room, then click the first one again. "
                    "Or type each wall. Hold Shift to draw without snapping. "
                    "Right click or Escape cancels."
                </small>
                <LengthField label="Length" value=length />
                <Field label="Angle" value=degrees unit="°" />
                <small>"0 is right, 90 down, 180 left, 270 up."</small>
                <div class="buttons">
                    <button type="submit">"Add wall"</button>
                    <button
                        type="button"
                        disabled=move || !drawing.get()
                        on:click=move |_| editor.update(EditorState::close_outline)
                    >
                        "Close"
                    </button>
                    <button
                        type="button"
                        disabled=move || !drawing.get()
                        on:click=move |_| editor.update(EditorState::cancel_draft)
                    >
                        "Cancel"
                    </button>
                </div>
            </fieldset>
        </form>
    }
}

/// The whole outline: its corners, one per row.
fn outline_properties(editor: RwSignal<EditorState>, plan: &Plan) -> impl IntoView {
    let rows = plan
        .outline()
        .iter()
        .enumerate()
        .map(|(index, &p)| {
            let name = format!("Corner {}", index + 1);
            view! {
                <div class="coordinates">
                    <button
                        type="button"
                        class="link"
                        on:click=move |_| editor.update(|e| e.select(Some(Item::Corner(index))))
                    >
                        {name.clone()}
                    </button>
                    {coord_input(
                        editor,
                        format!("{name} x"),
                        p.x,
 true,
                        move |plan, x| plan.move_corner(index, Point::new(x, p.y)),
                    )}
                    {coord_input(
                        editor,
                        format!("{name} y"),
                        p.y,
 true,
                        move |plan, y| plan.move_corner(index, Point::new(p.x, y)),
                    )}
                </div>
            }
        })
        .collect_view();

    view! {
        <fieldset>
            <legend>"Outline"</legend>
            <p>
                {format!(
                    "{} corners, {:.2} m². Walls are measured to their inner face.",
                    plan.outline().len(),
                    plan.outline_area_m2(),
                )}
            </p>
            <div class="coordinates head">
                <span></span>
                <span>{format!("x ({})", prefs().units.get_untracked().label())}</span>
                <span>{format!("y ({})", prefs().units.get_untracked().label())}</span>
            </div>
            {rows}
            <div class="buttons">{action(editor, "Delete outline", EditorState::delete_selected)}</div>
        </fieldset>
    }
}

/// One corner of the outline.
fn corner_properties(editor: RwSignal<EditorState>, plan: &Plan, corner: usize) -> impl IntoView {
    let p = plan.outline().get(corner).copied().unwrap_or_default();
    view! {
        <fieldset>
            <legend>{format!("Corner {}", corner + 1)}</legend>
            {value_input(
                editor,
                String::from("x"),
                p.x,
                "mm",
                move |plan, x| plan.move_corner(corner, Point::new(x, p.y)),
            )}
            {value_input(
                editor,
                String::from("y"),
                p.y,
                "mm",
                move |plan, y| plan.move_corner(corner, Point::new(p.x, y)),
            )}
            <small>"Drag it on the plan, or type exact values."</small>
            <div class="buttons">{action(editor, "Delete corner", EditorState::delete_selected)}</div>
        </fieldset>
    }
}

/// A wall of the outline.
fn outline_wall_properties(
    editor: RwSignal<EditorState>,
    plan: &Plan,
    wall: usize,
) -> impl IntoView {
    let host = WallRef::Outline(wall);
    let line = plan.wall(host);
    let on_wall = plan
        .openings()
        .iter()
        .enumerate()
        .filter(|(_, o)| o.host == host)
        .map(|(index, o)| {
            let name = match o.kind {
                OpeningKind::Door => "Door",
                OpeningKind::Window => "Window",
            };
            view! {
                <button
                    type="button"
                    class="link"
                    on:click=move |_| editor.update(|e| e.select(Some(Item::Opening(index))))
                >
                    {format!("{name} {}", index + 1)}
                </button>
            }
        })
        .collect_view();
    let length = line.map_or(0.0, |w| w.length());

    view! {
        <fieldset>
            <legend>{format!("Outside wall {}", wall + 1)}</legend>
            <p>
                {format!(
                    "Length {}, direction {}°.",
                    prefs().units.get_untracked().short(length),
                    round_angle(line.map_or(0.0, |w| w.angle_deg())),
                )}
            </p>
            <small>"Drag the wall to make the room larger or smaller."</small>
            <div class="buttons">
                <button
                    type="button"
                    on:click=move |_| {
                        edit(
                            editor,
                            |plan| {
                                plan.insert_corner(wall, length / 2.0)?;
                                Ok(())
                            },
                        )
                    }
                >
                    "Add a corner in the middle"
                </button>
            </div>
            <div>{on_wall}</div>
        </fieldset>
    }
}

/// An inner wall: both ends, thickness, and length and direction.
fn inner_wall_properties(
    editor: RwSignal<EditorState>,
    plan: &Plan,
    index: usize,
) -> impl IntoView {
    let Some(wall) = plan.inner_walls().get(index).copied() else {
        return ().into_any();
    };
    let line = plan.wall(WallRef::Inner(index));
    let length = wall.start.distance(wall.end);
    let angle = line.map_or(0.0, |w| round_angle(w.angle_deg()));

    let end_inputs = |name: &'static str, p: Point, set: fn(InnerWall, Point) -> InnerWall| {
        view! {
                   <div class="coordinates">
                       <span>{name}</span>
                       {coord_input(
                           editor,
                           format!("{name} x"),
                           p.x,
        true,
                           move |plan, x| plan.set_inner_wall(index, set(wall, Point::new(x, p.y))),
                       )}
                       {coord_input(
                           editor,
                           format!("{name} y"),
                           p.y,
        true,
                           move |plan, y| plan.set_inner_wall(index, set(wall, Point::new(p.x, y))),
                       )}
                   </div>
               }
    };

    view! {
        <fieldset>
            <legend>{format!("Inner wall {}", index + 1)}</legend>
            <div class="coordinates head">
                <span></span>
                <span>{format!("x ({})", prefs().units.get_untracked().label())}</span>
                <span>{format!("y ({})", prefs().units.get_untracked().label())}</span>
            </div>
            {end_inputs("Start", wall.start, |w, p| InnerWall { start: p, ..w })}
            {end_inputs("End", wall.end, |w, p| InnerWall { end: p, ..w })}
            {value_input(
                editor,
                String::from("Thickness"),
                wall.thickness_mm,
                "mm",
                move |plan, typed| {
                    plan.set_inner_wall(
                        index,
                        InnerWall {
                            thickness_mm: typed,
                            ..wall
                        },
                    )
                },
            )}
            {value_input(
                editor,
                String::from("Length"),
                length,
                "mm",
                // If the end would leave the outline, the start moves instead.
                move |plan, typed| plan.resize_inner_wall(index, typed),
            )}
            {value_input(
                editor,
                String::from("Direction"),
                angle,
                "°",
                move |plan, typed| {
                    let end = polar(wall.start, length, round_angle(typed));
                    plan.set_inner_wall(index, InnerWall { end, ..wall })
                },
            )}
            <small>
                "Drag an end or the wall on the plan. Floor is never laid under it. "
                "Direction: 0 is right, 90 down."
            </small>
            <div class="buttons">{action(editor, "Delete wall", EditorState::delete_selected)}</div>
        </fieldset>
    }
    .into_any()
}

/// A door or window.
fn opening_properties(editor: RwSignal<EditorState>, plan: &Plan, index: usize) -> impl IntoView {
    let Some(opening) = plan.openings().get(index).copied() else {
        return ().into_any();
    };
    let Some(wall) = plan.wall(opening.host) else {
        return ().into_any();
    };
    let name = match opening.kind {
        OpeningKind::Door => "Door",
        OpeningKind::Window => "Window",
    };
    let host_name = match opening.host {
        WallRef::Outline(wall) => format!("outside wall {}", wall + 1),
        WallRef::Inner(wall) => format!("inner wall {}", wall + 1),
    };
    let after = wall.length() - opening.offset_mm - opening.width_mm;
    let with = move |change: fn(&mut Opening, f64, f64)| {
        move |plan: &mut Plan, typed: f64| {
            let mut changed = opening;
            change(&mut changed, typed, wall.length());
            plan.set_opening(index, changed)
        }
    };
    let flag = move |change: fn(&mut Opening, bool)| {
        move |plan: &mut Plan, on: bool| {
            let mut changed = opening;
            change(&mut changed, on);
            plan.set_opening(index, changed)
        }
    };

    view! {
        <fieldset>
            <legend>{format!("{name} {}", index + 1)}</legend>
            <p>{format!("In {host_name}.")}</p>
            {value_input(
                editor,
                String::from("From wall start"),
                opening.offset_mm,
                "mm",
                with(|o, typed, _| o.offset_mm = typed),
            )}
            {value_input(
                editor,
                String::from("From wall end"),
                after,
                "mm",
                with(|o, typed, length| o.offset_mm = length - o.width_mm - typed),
            )}
            {value_input(
                editor,
                String::from("Width"),
                opening.width_mm,
                "mm",
                with(|o, typed, _| o.width_mm = typed),
            )}
            // A double window has a sash on each side: nothing to flip.
            {(!opening.double)
                .then(|| toggle_input(
                    editor,
                    "Hinge on the other side",
                    opening.flip_hinge,
                    flag(|o, on| o.flip_hinge = on),
                ))}
            {(opening.kind == OpeningKind::Window)
                .then(|| toggle_input(
                    editor,
                    "Double window",
                    opening.double,
                    flag(|o, on| o.double = on),
                ))}
            {toggle_input(
                editor,
                "Opens the other way",
                opening.opens_out,
                flag(|o, on| o.opens_out = on),
            )}
            <div class="buttons">
                {action(editor, "Delete", EditorState::delete_selected)}
            </div>
        </fieldset>
    }
    .into_any()
}

/// A region enclosed by walls, with the floor that covers it.
fn region_properties(
    editor: RwSignal<EditorState>,
    plan: &Plan,
    index: usize,
    mode: EditorMode,
) -> impl IntoView {
    let found = regions(plan);
    let Some(region) = found.get(index) else {
        return ().into_any();
    };
    let chosen = plan.floor_covering(region);
    let options = plan
        .floors()
        .iter()
        .enumerate()
        .map(|(number, floor)| {
            view! {
                <option
                    value=number.to_string()
                    prop:selected=chosen == Some(number)
                    style=option_colour(number)
                >
                    {format!("■ {}", floor.name)}
                </option>
            }
        })
        .collect_view();

    // The square next to the list follows the choice at once.
    let shown = RwSignal::new(chosen);
    let choose = move |event: leptos::ev::Event| {
        let value = event_target_value(&event);
        shown.set(value.parse::<usize>().ok());
        editor.update(|e| {
            if value == "new" {
                // A new floor and the region under it count as one step.
                let new = EditorState::new_floor(&e.plan);
                let mut added = None;
                if e.edit(|plan| {
                    let floor = plan.add_floor(new)?;
                    plan.assign_region(index, Some(floor))?;
                    added = Some(floor);
                    Ok(())
                }) {
                    e.selection = added.map(Item::Floor);
                }
            } else {
                let floor = value.parse::<usize>().ok();
                e.edit(|plan| plan.assign_region(index, floor));
            }
        });
    };

    // The floor that is laid there today.
    let old = plan.existing_covering(region);
    let old_options = plan
        .existing()
        .iter()
        .enumerate()
        .map(|(number, floor)| {
            view! {
                <option value=number.to_string() prop:selected=old == Some(number)>
                    {floor.name.clone()}
                </option>
            }
        })
        .collect_view();
    let choose_old = move |event: leptos::ev::Event| {
        let value = event_target_value(&event);
        editor.update(|e| {
            if value == "new" {
                let new = EditorState::new_existing(&e.plan);
                let mut added = None;
                if e.edit(|plan| {
                    let floor = plan.add_existing(new)?;
                    plan.assign_existing_region(index, Some(floor))?;
                    added = Some(floor);
                    Ok(())
                }) {
                    e.selection = added.map(Item::Existing);
                }
            } else {
                let floor = value.parse::<usize>().ok();
                e.edit(|plan| plan.assign_existing_region(index, floor));
            }
        });
    };

    view! {
        <fieldset>
            <legend>{format!("Region {}", index + 1)}</legend>
            <p>{format!("Area {:.2} m².", region.area_mm2 / 1e6)}</p>
            {(mode == EditorMode::New)
                .then(|| {
                    view! {
                        <label>
                            <span>"Floor"</span>
                            {swatch(shown)}
                            <select on:change=choose>
                                <option value="" prop:selected=chosen.is_none()>"No floor"</option>
                                {options}
                                <option value="new">"New floor…"</option>
                            </select>
                        </label>
                    }
                })}
            {(mode == EditorMode::Existing)
                .then(|| {
                    view! {
                        <label>
                            <span>"Laid today"</span>
                            <select on:change=choose_old>
                                <option value="" prop:selected=old.is_none()>"Nothing"</option>
                                {old_options}
                                <option value="new">"New existing floor…"</option>
                            </select>
                        </label>
                    }
                })}
            <small>
                "A region is an area closed in by walls. Floor under a door is added "
                "automatically: one floor on both sides runs through, two different floors "
                "meet in the middle of the wall."
            </small>
        </fieldset>
    }
    .into_any()
}

/// Changes one floor in the plan.
fn change_floor(
    plan: &mut Plan,
    index: usize,
    change: impl FnOnce(&mut Floor),
) -> Result<(), PlanError> {
    let mut floor = plan
        .floors()
        .get(index)
        .cloned()
        .ok_or(PlanError::NotFound)?;
    change(&mut floor);
    plan.set_floor(index, floor)
}

/// A number field of a floor.
fn floor_field(
    editor: RwSignal<EditorState>,
    index: usize,
    title: &'static str,
    value: f64,
    unit: &'static str,
    change: fn(&mut Floor, f64),
) -> impl IntoView {
    value_input(
        editor,
        String::from(title),
        value,
        unit,
        move |plan, typed| change_floor(plan, index, |floor| change(floor, typed)),
    )
}

/// A radio button that sets one choice of a floor.
fn floor_choice(
    editor: RwSignal<EditorState>,
    index: usize,
    group: String,
    text: &'static str,
    selected: bool,
    change: fn(&mut Floor),
) -> impl IntoView {
    view! {
        <label class="choice">
            <input
                type="radio"
                name=group
                prop:checked=selected
                on:change=move |_| edit(editor, |plan| change_floor(plan, index, change))
            />
            <span>{text}</span>
        </label>
    }
}

/// A floor: its regions, panels, pattern, price and alignment.
fn floor_properties(
    editor: RwSignal<EditorState>,
    plan: &Plan,
    index: usize,
    settings: Signal<Settings>,
) -> impl IntoView {
    let Some(floor) = plan.floors().get(index).cloned() else {
        return ().into_any();
    };
    let units = prefs().units.get_untracked();
    let currency = prefs().currency.get_untracked();
    let names: Vec<String> = plan.floors().iter().map(|f| f.name.clone()).collect();
    let other_name = move |other: usize| names.get(other).cloned().unwrap_or_default();

    let covered = regions(plan)
        .iter()
        .enumerate()
        .filter(|(_, region)| plan.floor_covering(region) == Some(index))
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

    let name_input = view! {
        <label>
            <span>"Name"</span>
            <input
                type="text"
                class="name"
                prop:value=floor.name.clone()
                on:change=move |event| {
                    let name = event_target_value(&event);
                    edit(editor, |plan| change_floor(plan, index, |f| f.name = name));
                }
            />
        </label>
    };

    // The price: an amount (empty for none) and what it is for.
    let price = floor.product.price;
    let amount = price.map_or_else(String::new, |p| trimmed(p.amount));
    let per = price.map_or(PriceUnit::Pack, |p| p.per);
    let price_input = view! {
        <label>
            <span>"Price"</span>
            <input
                type="text"
                inputmode="decimal"
                aria-label="Price"
                prop:value=amount
                on:change=move |event| {
                    let text = event_target_value(&event);
                    editor
                        .update(|e| {
                            if text.trim().is_empty() {
                                e.edit(|plan| {
                                    change_floor(plan, index, |f| f.product.price = None)
                                });
                            } else {
                                match number("Price", &text) {
                                    Ok(typed) => {
                                        e.edit(|plan| {
                                            change_floor(
                                                plan,
                                                index,
                                                |f| {
                                                    f.product.price = Some(Price {
                                                        amount: typed,
                                                        per,
                                                    });
                                                },
                                            )
                                        });
                                    }
                                    Err(message) => e.message = Some(message),
                                }
                            }
                        });
                }
            />
            <span class="unit">{currency.clone()}</span>
        </label>
    };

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
                                // Typed in the chosen unit, kept in millimetres.
                                let list: Vec<f64> =
                                    list.into_iter().map(|value| units.to_mm(value)).collect();
                                e.edit(|plan| {
                                    change_floor(plan, index, |f| f.pattern.row_offsets_mm = list)
                                });
                            }
                            Err(message) => e.message = Some(message),
                        });
                }
            />
            <span class="unit">{units.label()}</span>
        </label>
    };
    let joints = floor_core::StraightPattern::from_steps(&floor.pattern.row_offsets_mm)
        .ok()
        .filter(|_| floor.pattern.offset_mode == OffsetMode::FromPreviousRow)
        .or_else(|| floor_core::StraightPattern::new(floor.pattern.row_offsets_mm.clone()).ok())
        .map(|pattern| {
            let list: Vec<String> = pattern
                .positions_mm()
                .iter()
                .map(|p| units.field(*p))
                .collect();
            format!("Joints by row: {} {}.", list.join(", "), units.label())
        });

    // Which floor the pattern continues.
    let continues = match floor.alignment {
        Alignment::Own | Alignment::Existing(_) => None,
        Alignment::Continue(other) => Some(other),
    };
    let follows_existing = match floor.alignment {
        Alignment::Existing(old) => Some(old),
        _ => None,
    };
    let old_floors = plan
        .existing()
        .iter()
        .enumerate()
        .map(|(number, old)| {
            view! {
                <option value=format!("e{number}") prop:selected=follows_existing == Some(number)>
                    {format!("Existing: {}", old.name)}
                </option>
            }
        })
        .collect_view();
    let others = plan
        .floors()
        .iter()
        .enumerate()
        .filter(|&(number, _)| number != index)
        .map(|(number, other)| {
            view! {
                <option
                    value=format!("f{number}")
                    prop:selected=continues == Some(number)
                    style=option_colour(number)
                >
                    {format!("■ {}", other.name)}
                </option>
            }
        })
        .collect_view();
    let shown_start = RwSignal::new(continues);
    let alignment = view! {
        <label>
            <span>"Pattern starts"</span>
            {swatch(shown_start)}
            <select on:change=move |event| {
                // "f2": continue floor 3; "e0": follow the first existing floor.
                let chosen = event_target_value(&event);
                let number = chosen.get(1..).and_then(|n| n.parse::<usize>().ok());
                shown_start.set(match (chosen.chars().next(), number) {
                    (Some('f'), Some(n)) => Some(n),
                    _ => None,
                });
                let alignment = match (chosen.chars().next(), number) {
                    (Some('f'), Some(n)) => Alignment::Continue(n),
                    (Some('e'), Some(n)) => Alignment::Existing(n),
                    _ => Alignment::Own,
                };
                edit(editor, |plan| change_floor(plan, index, |f| f.alignment = alignment));
            }>
                <option
                    value="own"
                    prop:selected=continues.is_none() && follows_existing.is_none()
                >
                    "In its own corner"
                </option>
                {others}
                {old_floors}
            </select>
        </label>
    };

    // Where laying starts.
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
                edit(
                    editor,
                    |plan| change_floor(plan, index, |f| f.pattern.start_corner = chosen),
                );
            }>{corners}</select>
        </label>
    };

    // Panels, pattern and start corner come from another floor.
    let adopts = continues.is_some() || follows_existing.is_some();
    // What the floor being followed looks like, so the choice in the dropdown can be
    // checked at a glance. Read only: it is changed on the existing floor tab.
    let units = prefs().units.get_untracked();
    let existing_details = follows_existing
        .and_then(|old| plan.existing().get(old))
        .map(|old| {
            let pattern = &old.pattern;
            let kind = match pattern.kind {
                floor_core::PatternKind::Straight => "Straight rows",
                floor_core::PatternKind::Herringbone => "Herringbone",
                floor_core::PatternKind::Chevron { .. } => "Chevron",
                floor_core::PatternKind::Custom(_) => "Custom pattern",
            };
            let offsets: Vec<String> = pattern
                .row_offsets_mm
                .iter()
                .map(|offset| units.field(*offset))
                .collect();
            let mode = match pattern.offset_mode {
                OffsetMode::FromPreviousRow => "from the previous row",
                OffsetMode::FromFirstRow => "from the first row",
            };
            let rows = [
                ("Name", old.name.clone()),
                (
                    "Panels",
                    format!(
                        "{} × {}, {} per pack",
                        units.field(old.product.length_mm),
                        units.short(old.product.width_mm),
                        old.product.panels_per_pack
                    ),
                ),
                ("Pattern", kind.to_string()),
                (
                    "Row offsets",
                    format!("{} {} ({mode})", offsets.join(", "), units.label()),
                ),
                (
                    "Row direction",
                    format!("{}°", trimmed(pattern.row_direction_deg)),
                ),
                (
                    "Start corner",
                    corner_label(pattern.start_corner).to_string(),
                ),
                (
                    "Shift",
                    format!(
                        "{} / {} {}",
                        units.field(old.shift.x),
                        units.field(old.shift.y),
                        units.label()
                    ),
                ),
                ("Regions", old.regions.len().to_string()),
                ("Broken panels", old.broken.len().to_string()),
            ]
            .map(|(label, value)| {
                view! {
                    <div class="detail">
                        <span>{label}</span>
                        <strong>{value}</strong>
                    </div>
                }
            });
            view! {
                <fieldset class="followed">
                    <legend>"Existing floor it follows"</legend>
                    {rows}
                    <small>
                        "Read only. This floor is laid on its grid with its panels, pattern and "
                        "start corner, so its panels can stay. Change them on the existing "
                        "floor tab."
                    </small>
                </fieldset>
            }
        });
    let straight_rows = floor.pattern.kind == floor_core::PatternKind::Straight;
    let group = |name: &str| format!("{name}-{index}");
    view! {
        <fieldset>
            <legend>{format!("Floor {}", index + 1)}</legend>
            {name_input}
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
        {(continues.is_none()).then(|| view! {
        <fieldset>
            <legend>"Panels"</legend>
            {(!adopts).then(|| view! {
            {floor_field(editor, index, "Length", floor.product.length_mm, "mm", |f, v| {
                f.product.length_mm = v;
            })}
            {floor_field(editor, index, "Width", floor.product.width_mm, "mm", |f, v| {
                f.product.width_mm = v;
            })}
            {value_input_whole(editor, index, floor.product.panels_per_pack)}
            })}
            {price_input}
            {floor_choice(
                editor,
                index,
                group("price"),
                "Price per pack",
                per == PriceUnit::Pack,
                |f| {
                    if let Some(price) = &mut f.product.price {
                        price.per = PriceUnit::Pack;
                    }
                },
            )}
            {floor_choice(
                editor,
                index,
                group("price"),
                "Price per m²",
                per == PriceUnit::SquareMetre,
                |f| {
                    if let Some(price) = &mut f.product.price {
                        price.per = PriceUnit::SquareMetre;
                    }
                },
            )}
        </fieldset>
        {(!adopts).then(|| view! {
        <fieldset>
            <legend>"Pattern"</legend>
            {pattern_kind_section(
                editor,
                floor.pattern.kind.clone(),
                floor.product,
                std::sync::Arc::new(move |plan: &mut Plan, kind| {
                    change_floor(plan, index, |f| f.pattern.kind = kind)
                }),
            )}
            {straight_rows.then(|| view! {
            {floor_choice(
                editor,
                index,
                group("mode"),
                "Offsets from the previous row",
                floor.pattern.offset_mode == OffsetMode::FromPreviousRow,
                |f| f.pattern.offset_mode = OffsetMode::FromPreviousRow,
            )}
            {floor_choice(
                editor,
                index,
                group("mode"),
                "Offsets from the first row",
                floor.pattern.offset_mode == OffsetMode::FromFirstRow,
                |f| f.pattern.offset_mode = OffsetMode::FromFirstRow,
            )}
            {offsets_input}
            <small>
                "One number per row, separated by spaces. After the last row the list repeats."
            </small>
            <p>{joints}</p>
            })}
            {floor_field(
                editor,
                index,
                "Row direction",
                floor.pattern.row_direction_deg,
                "°",
                |f, v| f.pattern.row_direction_deg = round_angle(v),
            )}
            <small>"0 is left to right, 90 top to bottom."</small>
            {start_corner}
            <small>
                "Laying starts at this corner of the floor, as seen on the plan. Rows run away "
                "from it, and later rows stack away from it too."
            </small>
        </fieldset>
        })}
        })}
        {continues.map(|other| view! {
            <fieldset>
                <legend>"Panels and pattern"</legend>
                <p>
                    "As part of this floor, it uses the panels, pattern and start corner of "
                    {other_name(other)}
                    ". Change them there."
                </p>
            </fieldset>
        })}
        <fieldset>
            <legend>"Alignment"</legend>
            {alignment}
            {(!adopts)
                .then(|| view! {
                    {floor_field(editor, index, "Shift along rows", floor.shift.x, "mm", |f, v| {
                        f.shift.x = v;
                    })}
                    {floor_field(editor, index, "Shift across rows", floor.shift.y, "mm", |f, v| {
                        f.shift.y = v;
                    })}
                })}
            <small>
                "A floor that continues another one is laid as if its regions belonged to that "
                "floor: same panels, pattern and start corner, same rows and joints."
            </small>
            {(!adopts).then(|| best_start_section(editor, plan.clone(), index, settings))}
            <div class="buttons">{action(editor, "Delete floor", EditorState::delete_selected)}</div>
        </fieldset>
        {existing_details}
    }
    .into_any()
}

/// Tries start positions and offers the best ones.
fn best_start_section(
    editor: RwSignal<EditorState>,
    plan: Plan,
    index: usize,
    settings: Signal<Settings>,
) -> impl IntoView {
    let found = RwSignal::new(None::<floor_core::BestStart>);
    let search = move |_| {
        let rules = settings.get_untracked();
        found.set(best_start(&plan, &rules, index));
    };
    let units = prefs().units.get_untracked();
    let option = move |title: &'static str, option: floor_core::StartOption| {
        let shift = option.shift;
        let text = format!(
            "{title}: {} panels, {} packs, {} warnings (shift {} / {} {})",
            option.panels,
            option.packs,
            option.warnings,
            units.field(shift.x),
            units.field(shift.y),
            units.label(),
        );
        view! {
            <p>
                {text}
                <button
                    type="button"
                    on:click=move |_| {
                        edit(editor, |plan| change_floor(plan, index, |f| f.shift = shift))
                    }
                >
                    "Use"
                </button>
            </p>
        }
    };
    view! {
        <div class="buttons">
            <button type="button" on:click=search>"Find best start"</button>
        </div>
        {move || {
            found
                .get()
                .map(|best| {
                    view! {
                        <p>
                            {format!(
                                "Now: {} panels, {} packs, {} warnings.",
                                best.current.panels,
                                best.current.packs,
                                best.current.warnings,
                            )}
                        </p>
                        {option("Fewest panels", best.fewest)}
                        {match best.recommended {
                            Some(recommended) => option("Recommended", recommended).into_any(),
                            None => {
                                view! { <p>"Every start has pieces that are too short."</p> }
                                    .into_any()
                            }
                        }}
                    }
                })
        }}
        <small>
            "Tries ten positions along the rows and four across, for the whole plan. "
            "Recommended has no piece below the minimum sizes."
        </small>
    }
}

/// The number of panels in a pack: a whole number.
fn value_input_whole(editor: RwSignal<EditorState>, index: usize, value: u32) -> impl IntoView {
    view! {
        <label>
            <span>"Panels per pack"</span>
            <input
                type="text"
                inputmode="numeric"
                aria-label="Panels per pack"
                prop:value=value.to_string()
                on:change=move |event| {
                    let text = event_target_value(&event);
                    editor
                        .update(|e| match whole_number("Panels per pack", &text) {
                            Ok(typed) => {
                                e.edit(|plan| {
                                    change_floor(plan, index, |f| f.product.panels_per_pack = typed)
                                });
                            }
                            Err(message) => e.message = Some(message),
                        });
                }
            />
            <span class="unit"></span>
        </label>
    }
}

/// The value stored in the start corner list.
/// A start corner for people.
fn corner_label(corner: StartCorner) -> &'static str {
    match corner {
        StartCorner::TopLeft => "Top left",
        StartCorner::TopRight => "Top right",
        StartCorner::BottomLeft => "Bottom left",
        StartCorner::BottomRight => "Bottom right",
    }
}

fn corner_text(corner: StartCorner) -> &'static str {
    match corner {
        StartCorner::TopLeft => "top-left",
        StartCorner::TopRight => "top-right",
        StartCorner::BottomLeft => "bottom-left",
        StartCorner::BottomRight => "bottom-right",
    }
}

fn corner_from_text(text: &str) -> StartCorner {
    [
        StartCorner::TopLeft,
        StartCorner::TopRight,
        StartCorner::BottomLeft,
        StartCorner::BottomRight,
    ]
    .into_iter()
    .find(|corner| corner_text(*corner) == text)
    .unwrap_or_default()
}
