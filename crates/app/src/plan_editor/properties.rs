//! The properties panel: the variables of the selected object, or the settings
//! of the active tool. Changes apply when a field is left or Enter is pressed.

use floor_core::{InnerWall, Opening, OpeningKind, Plan, PlanError, Point, WallRef, regions};
use leptos::prelude::*;

use super::snap::polar;
use super::state::{EditorState, Item, Tool};
use crate::calculation::number;
use crate::field::Field;

/// A number without a pointless ".00".
fn trimmed(value: f64) -> String {
    let text = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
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
    view! {
        <label>
            <span>{title}</span>
            {coord_input(editor, name, value, apply)}
            <span class="unit">{unit}</span>
        </label>
    }
}

/// Only the input of [`value_input`], for tables.
fn coord_input<F>(
    editor: RwSignal<EditorState>,
    name: String,
    value: f64,
    apply: F,
) -> impl IntoView
where
    F: Fn(&mut Plan, f64) -> Result<(), PlanError> + 'static,
{
    view! {
        <input
            type="text"
            inputmode="decimal"
            aria-label=name.clone()
            prop:value=trimmed(value)
            on:change=move |event| {
                let text = event_target_value(&event);
                editor
                    .update(|e| match number(&name, &text) {
                        Ok(typed) => {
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
) -> impl IntoView {
    // Rebuilt when the tool, the selection or the plan changes.
    let shown = Memo::new(move |_| editor.with(|e| (e.tool, e.selection, e.plan.clone())));

    view! {
        <h2>"Properties"</h2>
        {move || {
            let (tool, selection, plan) = shown.get();
            if tool != Tool::Select {
                return tool_options(editor, tool, door_width, window_width, from_corner, thickness)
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
                Some(Item::Region(region)) => region_properties(&plan, region).into_any(),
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
) -> impl IntoView {
    match tool {
        Tool::Select => ().into_any(),
        Tool::Outline => outline_tool(editor).into_any(),
        Tool::Wall => view! {
            <fieldset>
                <legend>"Inner wall"</legend>
                <Field label="Thickness" value=thickness unit="mm" />
                <small>
                    "Click the start and the end. Ends snap to walls and corners; "
                    "hold Shift to place them freely. Right click cancels."
                </small>
            </fieldset>
        }
        .into_any(),
        Tool::AddPoint => view! {
            <fieldset>
                <legend>"Add a corner"</legend>
                <small>
                    "Click on a wall of the outline to put a corner there, then switch to "
                    "Select and drag it. This turns a rectangle into an L-shape. "
                    "To remove a corner, select it and press Delete."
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
                    <Field label="Width" value=width unit="mm" />
                    <Field label="From closest corner" value=from_corner unit="mm" />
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
                <Field label="Length" value=length unit="mm" />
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
                        move |plan, x| plan.move_corner(index, Point::new(x, p.y)),
                    )}
                    {coord_input(
                        editor,
                        format!("{name} y"),
                        p.y,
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
                <span>"x (mm)"</span>
                <span>"y (mm)"</span>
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
                    "Length {length:.0} mm, direction {:.0}°.",
                    line.map_or(0.0, |w| w.angle_deg()),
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
    let angle = line.map_or(0.0, |w| w.angle_deg());

    let end_inputs = |name: &'static str, p: Point, set: fn(InnerWall, Point) -> InnerWall| {
        view! {
            <div class="coordinates">
                <span>{name}</span>
                {coord_input(
                    editor,
                    format!("{name} x"),
                    p.x,
                    move |plan, x| plan.set_inner_wall(index, set(wall, Point::new(x, p.y))),
                )}
                {coord_input(
                    editor,
                    format!("{name} y"),
                    p.y,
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
                <span>"x (mm)"</span>
                <span>"y (mm)"</span>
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
                move |plan, typed| {
                    let end = polar(wall.start, typed, angle);
                    plan.set_inner_wall(index, InnerWall { end, ..wall })
                },
            )}
            {value_input(
                editor,
                String::from("Direction"),
                angle,
                "°",
                move |plan, typed| {
                    let end = polar(wall.start, length, typed);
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

    let floor = (opening.kind == OpeningKind::Door).then(|| {
        view! {
            <p class="subtitle">"Floor under the door"</p>
            {toggle_input(
                editor,
                "Side A continues under the door",
                opening.floor_side_a,
                flag(|o, on| o.floor_side_a = on),
            )}
            {toggle_input(
                editor,
                "Side B continues under the door",
                opening.floor_side_b,
                flag(|o, on| o.floor_side_b = on),
            )}
            <small>
                "The sides are marked A and B on the plan. When both are ticked, the "
                "floor, and its pattern, can continue through the door."
            </small>
        }
    });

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
            {toggle_input(
                editor,
                "Hinge on the other side",
                opening.flip_hinge,
                flag(|o, on| o.flip_hinge = on),
            )}
            {toggle_input(
                editor,
                "Opens the other way",
                opening.opens_out,
                flag(|o, on| o.opens_out = on),
            )}
            {floor}
            <div class="buttons">
                {action(editor, "Delete", EditorState::delete_selected)}
            </div>
        </fieldset>
    }
    .into_any()
}

/// A region enclosed by walls.
fn region_properties(plan: &Plan, index: usize) -> impl IntoView {
    let area = regions(plan).get(index).map(|r| r.area_mm2 / 1e6);
    view! {
        <fieldset>
            <legend>{format!("Region {}", index + 1)}</legend>
            <p>{area.map(|a| format!("Area {a:.2} m²."))}</p>
            <small>
                "A region is an area closed in by walls. Its panels are laid on the "
                "second tab. Floors that cover several regions come next."
            </small>
        </fieldset>
    }
}
