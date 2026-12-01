//! Typed input next to the drawing: wall lengths, widths and the room list.

use floor_core::{Opening, OpeningKind, PlanRoom};
use leptos::prelude::*;

use super::state::{EditorState, Tool};
use crate::calculation::number;
use crate::field::Field;

/// Settings of the active tool.
#[component]
pub fn ToolPanel(
    editor: RwSignal<EditorState>,
    door_width: RwSignal<String>,
    window_width: RwSignal<String>,
) -> impl IntoView {
    let wall_length = RwSignal::new(String::from("4000"));
    let wall_angle = RwSignal::new(String::from("0"));

    let add_wall = move |event: leptos::ev::SubmitEvent| {
        // Stops the browser from reloading the page.
        event.prevent_default();
        let length = number("Length", &wall_length.get_untracked());
        let degrees = number("Angle", &wall_angle.get_untracked());
        editor.update(|e| match (length, degrees) {
            (Ok(length), Ok(degrees)) => e.add_wall(length, degrees),
            (Err(message), _) | (_, Err(message)) => e.message = Some(message),
        });
    };

    // Only changes when another tool is chosen, so typing is not interrupted.
    let tool = Memo::new(move |_| editor.with(|e| e.tool));
    let drawing = Memo::new(move |_| editor.with(|e| !e.draft.is_empty()));

    view! {
        {move || match tool.get() {
            Tool::Draw => {
                view! {
                    <form on:submit=add_wall>
                        <fieldset>
                            <legend>"Draw a room"</legend>
                            <small>
                                "Click the corners on the plan, or type each wall. "
                                "Hold Shift to draw without snapping. "
                                "Drag with the right mouse button to move the view."
                            </small>
                            <Field label="Length" value=wall_length unit="mm" />
                            <Field label="Angle" value=wall_angle unit="°" />
                            <small>"0 is right, 90 down, 180 left, 270 up."</small>
                            <div class="buttons">
                                <button type="submit">"Add wall"</button>
                                <button
                                    type="button"
                                    disabled=move || !drawing.get()
                                    on:click=move |_| editor.update(EditorState::close_room)
                                >
                                    "Close room"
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
                    .into_any()
            }
            Tool::Opening(kind) => {
                let (legend, width) = match kind {
                    OpeningKind::Door => ("Add a door", door_width),
                    OpeningKind::Window => ("Add a window", window_width),
                };
                view! {
                    <fieldset>
                        <legend>{legend}</legend>
                        <Field label="Width" value=width unit="mm" />
                        <small>"Click on a wall. Exact positions can be typed below."</small>
                    </fieldset>
                }
                    .into_any()
            }
        }}
    }
}

/// Every room with its walls, doors and windows.
#[component]
pub fn RoomList(editor: RwSignal<EditorState>) -> impl IntoView {
    // Redrawn only when the plan changes, or after a refused value, so that the
    // field shows the stored value again.
    let rooms = Memo::new(move |_| editor.with(|e| (e.plan.clone(), e.message.clone())));

    view! {
        {move || {
            let (plan, _) = rooms.get();
            plan.rooms()
                .iter()
                .enumerate()
                .map(|(index, room)| room_card(editor, index, room))
                .collect_view()
        }}
    }
}

fn room_card(
    editor: RwSignal<EditorState>,
    index: usize,
    room: &PlanRoom,
) -> impl IntoView + use<> {
    let walls = room
        .walls()
        .enumerate()
        .map(|(number, wall)| format!("{}: {:.0}", number + 1, wall.length()))
        .collect::<Vec<_>>()
        .join(", ");

    let openings = room
        .openings()
        .iter()
        .enumerate()
        .map(|(position, &opening)| opening_row(editor, index, position, opening))
        .collect_view();

    view! {
        <fieldset>
            <legend>{format!("{:.2} m²", room.area_m2())}</legend>
            <label>
                <span>"Name"</span>
                <input
                    type="text"
                    class="name"
                    prop:value=room.name().to_string()
                    on:change=move |event| {
                        let name = event_target_value(&event);
                        editor.update(|e| {
                            e.edit(|plan| plan.rename_room(index, name));
                        });
                    }
                />
            </label>
            <small>{format!("Walls (mm): {walls}")}</small>
            {openings}
            <button
                type="button"
                on:click=move |_| {
                    editor
                        .update(|e| {
                            e.edit(|plan| plan.remove_room(index));
                        });
                }
            >
                "Delete room"
            </button>
        </fieldset>
    }
}

/// Position and width of one door or window.
fn opening_row(
    editor: RwSignal<EditorState>,
    room: usize,
    index: usize,
    opening: Opening,
) -> impl IntoView {
    let name = match opening.kind {
        OpeningKind::Door => "Door",
        OpeningKind::Window => "Window",
    };

    // An input that writes one value of the opening back into the plan.
    let input = move |title: &'static str, value: f64, apply: fn(&mut Opening, f64)| {
        view! {
            <label>
                <span>{title}</span>
                <input
                    type="text"
                    inputmode="decimal"
                    prop:value=format!("{value:.0}")
                    on:change=move |event| {
                        let text = event_target_value(&event);
                        editor
                            .update(|e| match number(title, &text) {
                                Ok(typed) => {
                                    let mut changed = opening;
                                    apply(&mut changed, typed);
                                    e.edit(|plan| plan.set_opening(room, index, changed));
                                }
                                Err(message) => e.message = Some(message),
                            });
                    }
                />
                <span class="unit">"mm"</span>
            </label>
        }
    };

    view! {
        <div class="opening">
            <strong>{format!("{name} on wall {}", opening.wall + 1)}</strong>
            {input("From corner", opening.offset_mm, |o, v| o.offset_mm = v)}
            {input("Width", opening.width_mm, |o, v| o.width_mm = v)}
            <button
                type="button"
                on:click=move |_| {
                    editor
                        .update(|e| {
                            e.edit(|plan| plan.remove_opening(room, index));
                        });
                }
            >
                {format!("Delete {}", name.to_lowercase())}
            </button>
        </div>
    }
}
