//! The floor plan editor.
//!
//! - `state`: what the editor does (no browser code, fully tested).
//! - `snap`: magnetic drawing.
//! - `view`: zooming and panning.
//! - `canvas`: the drawing and the mouse.
//! - `sidebar`: typed input and the room list.

mod canvas;
mod sidebar;
mod snap;
mod state;
mod view;

use floor_core::{OpeningKind, Point};
use leptos::prelude::*;

use crate::calculation::number;
use canvas::Canvas;
use sidebar::{RoomList, ToolPanel};
use state::{EditorState, Tool};
use view::ViewBox;

#[component]
pub fn PlanEditor() -> impl IntoView {
    let editor = RwSignal::new(EditorState::default());
    let view_box = RwSignal::new(ViewBox::default());
    let door_width = RwSignal::new(String::from("900"));
    let window_width = RwSignal::new(String::from("1200"));

    // The width belonging to the active tool. Drawing walls does not use it.
    let opening_width = Signal::derive(move || {
        let text = match editor.with(|e| e.tool) {
            Tool::Draw => return Some(0.0),
            Tool::Opening(OpeningKind::Door) => door_width.get(),
            Tool::Opening(OpeningKind::Window) => window_width.get(),
        };
        number("Width", &text).ok()
    });

    let tool_button = move |tool: Tool, text: &'static str| {
        view! {
            <button
                type="button"
                aria-pressed=move || (editor.with(|e| e.tool) == tool).to_string()
                on:click=move |_| {
                    editor
                        .update(|e| {
                            e.tool = tool;
                            e.message = None;
                        })
                }
            >
                {text}
            </button>
        }
    };
    let zoom = move |factor: f64| view_box.update(|v| v.zoom(factor, v.centre()));
    let fit = move |_| {
        let mut points: Vec<Point> = editor.with_untracked(EditorState::corners);
        points.extend(editor.with_untracked(|e| e.draft.clone()));
        view_box.set(ViewBox::fit(&points));
    };

    view! {
        <p>"Draw your rooms. The plan is not saved yet: reloading the page clears it."</p>
        <div class="toolbar">
            {tool_button(Tool::Draw, "Walls")}
            {tool_button(Tool::Opening(OpeningKind::Door), "Door")}
            {tool_button(Tool::Opening(OpeningKind::Window), "Window")}
            <span class="gap"></span>
            <button
                type="button"
                disabled=move || !editor.with(EditorState::can_undo)
                on:click=move |_| editor.update(EditorState::undo)
            >
                "Undo"
            </button>
            <button
                type="button"
                disabled=move || !editor.with(EditorState::can_redo)
                on:click=move |_| editor.update(EditorState::redo)
            >
                "Redo"
            </button>
            <span class="gap"></span>
            <button type="button" on:click=move |_| zoom(0.8)>"Zoom in"</button>
            <button type="button" on:click=move |_| zoom(1.25)>"Zoom out"</button>
            <button type="button" on:click=fit>"Show all"</button>
        </div>
        <p class="error" aria-live="polite">{move || editor.with(|e| e.message.clone())}</p>
        <div class="columns">
            <aside>
                <ToolPanel editor door_width window_width />
                <RoomList editor />
            </aside>
            <Canvas editor view_box opening_width />
        </div>
    }
}
