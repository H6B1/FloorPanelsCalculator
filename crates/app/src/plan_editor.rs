//! The floor plan editor, laid out like a 3D program: tools on top, the list of
//! objects on the left, the drawing in the middle and the properties of the
//! selected object on the right.
//!
//! - `state`: what the editor does (no browser code, fully tested).
//! - `snap`: magnetic drawing.
//! - `view`: zooming and panning.
//! - `canvas`: the drawing and the mouse.
//! - `outliner`: the list of objects.
//! - `properties`: the variables of the selected object.

mod canvas;
mod floor_marker;
mod labels;
mod outliner;
mod pattern_editor;
mod picture;
mod properties;
mod snap;
mod state;
mod view;

use floor_core::{OpeningKind, Settings};
use leptos::prelude::*;

use crate::background::PicturePicker;
use crate::calculation::number;
use crate::panels::{Form, RulesForm};
use crate::zoom_buttons::ZoomButtons;
use canvas::Canvas;
use outliner::Outliner;
use properties::Properties;
use state::ToolInput;
pub use state::{EditorState, Item, Tool};
pub use view::ViewBox;

/// What the three drawing tabs are for. They share one plan and one undo history,
/// and differ in the tools, the objects they list and what they draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorMode {
    /// Walls, doors, windows and the background image.
    Design,
    /// The floor that is laid today, with its broken panels.
    Existing,
    /// The floors that are planned, and the rules, with a live picture of the panels.
    New,
}

#[component]
pub fn PlanEditor(
    editor: RwSignal<EditorState>,
    view_box: RwSignal<ViewBox>,
    /// The project rules, which decide how existing panels lie.
    settings: Signal<Settings>,
    /// What this tab is for.
    mode: EditorMode,
    /// Whether this tab is the one on screen.
    visible: Signal<bool>,
    /// The rules form, shown on the tab of the new floor.
    form: Form,
) -> impl IntoView {
    let door_width = RwSignal::new(String::from("900"));
    let window_width = RwSignal::new(String::from("1200"));
    let from_corner = RwSignal::new(String::new());
    let thickness = RwSignal::new(String::from("100"));
    let double_window = RwSignal::new(false);

    // The typed settings of the drawing tools, if they are numbers.
    let tool_input = Signal::derive(move || {
        let width = match editor.with(|e| e.tool) {
            Tool::Opening(OpeningKind::Door) => door_width.get(),
            Tool::Opening(OpeningKind::Window) => window_width.get(),
            _ => String::from("0"),
        };
        let typed = from_corner.get();
        let from_corner = if typed.trim().is_empty() {
            None
        } else {
            Some(number("From closest corner", &typed).ok()?)
        };
        Some(ToolInput {
            opening_width: number("Width", &width).ok()?,
            from_corner,
            thickness: number("Thickness", &thickness.get()).ok()?,
            double: double_window.get(),
            // The canvas fills this in from the Shift key.
            precise: false,
        })
    });

    let tool_button = move |tool: Tool, text: &'static str| {
        view! {
            <button
                type="button"
                aria-pressed=move || (editor.with(|e| e.tool) == tool).to_string()
                on:click=move |_| editor.update(|e| e.set_tool(tool))
            >
                {text}
            </button>
        }
    };

    // Escape does the same as a right click, and Delete removes the selection,
    // unless a field is being edited.
    window_event_listener(leptos::ev::keydown, move |event| {
        use leptos::wasm_bindgen::JsCast;
        let typing = event
            .target()
            .and_then(|target| target.dyn_into::<leptos::web_sys::Element>().ok())
            .is_some_and(|element| matches!(element.tag_name().as_str(), "INPUT" | "SELECT"));
        if typing {
            return;
        }
        match event.key().as_str() {
            "Escape" => editor.update(EditorState::cancel),
            "Delete" | "Backspace" => editor.update(EditorState::delete_selected),
            _ => {}
        }
    });

    let zoom = move |factor: f64| view_box.update(|v| v.zoom(factor, v.centre()));
    let fit = move |()| {
        let points = editor.with_untracked(|e| {
            let mut points = e.snap_points();
            points.extend(e.draft.iter().copied());
            points
        });
        let aspect = view_box.with_untracked(|v| v.aspect);
        view_box.set(ViewBox::fit(&points, aspect));
    };

    view! {
        <div class="workspace">
            <div class="toolbar">
                <button
                    type="button"
                    class="icon"
                    title="Undo"
                    aria-label="Undo"
                    disabled=move || !editor.with(EditorState::can_undo)
                    on:click=move |_| editor.update(EditorState::undo)
                >
                    "↶"
                </button>
                <button
                    type="button"
                    class="icon"
                    title="Redo"
                    aria-label="Redo"
                    disabled=move || !editor.with(EditorState::can_redo)
                    on:click=move |_| editor.update(EditorState::redo)
                >
                    "↷"
                </button>
                <span class="gap"></span>
                {tool_button(Tool::Select, "Select")}
                {(mode == EditorMode::Design)
                    .then(|| {
                        view! {
                            {tool_button(Tool::Outline, "Outline")}
                            {tool_button(Tool::Wall, "Inner wall")}
                            {tool_button(Tool::Opening(OpeningKind::Door), "Door")}
                            {tool_button(Tool::Opening(OpeningKind::Window), "Window")}
                            <PicturePicker
                                editor
                                view_box
                                text=Signal::derive(move || {
                                    if editor.with(|e| e.background.is_some()) {
                                        "🖼 Change picture"
                                    } else {
                                        "🖼 Picture"
                                    }
                                })
                            />
                        }
                    })}
                {(mode == EditorMode::Existing)
                    .then(|| {
                        view! {
                            <button
                                type="button"
                                class="danger"
                                aria-pressed=move || (editor.with(|e| e.tool) == Tool::Broken).to_string()
                                title="Click panels of the existing floor to mark them as broken"
                                on:click=move |_| editor.update(|e| e.set_tool(Tool::Broken))
                            >
                                "🗑 Broken panels"
                            </button>
                        }
                    })}
                <span class="gap"></span>
                <span class="message error" aria-live="polite">
                    {move || editor.with(|e| e.message.clone())}
                </span>
            </div>
            <aside class="outliner">
                <Outliner editor mode />
                {(mode == EditorMode::New).then(|| view! { <RulesForm form /> })}
            </aside>
            <div class="canvas-area">
                <Canvas editor view_box tool_input settings mode visible />
                <ZoomButtons zoom=Callback::new(zoom) focus=Callback::new(fit) />
            </div>
            <aside class="properties">
                <Properties
                    editor
                    door_width
                    window_width
                    from_corner
                    thickness
                    double_window
                    settings
                    mode
                    view_box
                />
            </aside>
        </div>
    }
}
