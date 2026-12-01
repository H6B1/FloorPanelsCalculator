//! The drawing area: shows the plan and reports mouse actions.

use floor_core::{OpeningKind, PlanRoom, Point};
use leptos::prelude::*;
use leptos::{ev, svg};

use super::snap::{angle, snap};
use super::state::{EditorState, Handle, OpeningInput, Tool};
use super::view::ViewBox;
use crate::preview::{point_list, swing_path};

/// One step of the mouse wheel changes the zoom by this factor.
const WHEEL_ZOOM: f64 = 1.15;

#[component]
pub fn Canvas(
    editor: RwSignal<EditorState>,
    view_box: RwSignal<ViewBox>,
    /// Settings of the door and window tools, if the typed text is valid.
    opening_input: Signal<Option<OpeningInput>>,
) -> impl IntoView {
    // A reference to the SVG element, to ask the browser where it is on screen.
    let element = NodeRef::<svg::Svg>::new();
    // Where the mouse is on the plan.
    let mouse = RwSignal::new(None::<Point>);
    // The last screen position while dragging the picture.
    let drag = RwSignal::new(None::<(f64, f64)>);

    // Screen position of the mouse as a fraction of the drawing area.
    let fraction = move |client_x: i32, client_y: i32| {
        let rect = element.get()?.get_bounding_client_rect();
        Some((
            (f64::from(client_x) - rect.left()) / rect.width(),
            (f64::from(client_y) - rect.top()) / rect.height(),
        ))
    };

    let pointer_down = move |event: ev::PointerEvent| {
        let Some((x, y)) = fraction(event.client_x(), event.client_y()) else {
            return;
        };
        event.prevent_default();
        // Keeps receiving the mouse during a drag, even outside the drawing
        // area. An error only means that this convenience is not available.
        let capture = || {
            if let Some(svg) = element.get() {
                let _ = svg.set_pointer_capture(event.pointer_id());
            }
        };
        if event.button() == 0 {
            // Left button: use the tool.
            let view = view_box.get_untracked();
            let point = view.to_plan(x, y);
            if editor.with_untracked(|e| e.tool) == Tool::Move {
                capture();
                editor.update(|e| e.begin_drag(point, view.tolerance()));
                return;
            }
            let Some(input) = opening_input.get_untracked() else {
                editor.update(|e| {
                    e.message = Some(String::from("Check the numbers of the tool."));
                });
                return;
            };
            editor.update(|e| e.click(point, view.tolerance(), event.shift_key(), input));
        } else {
            // Right or middle button: start dragging the picture.
            capture();
            drag.set(Some((x, y)));
        }
    };

    let pointer_move = move |event: ev::PointerEvent| {
        let Some((x, y)) = fraction(event.client_x(), event.client_y()) else {
            return;
        };
        if let Some((from_x, from_y)) = drag.get_untracked() {
            view_box.update(|v| v.pan(x - from_x, y - from_y));
            drag.set(Some((x, y)));
        } else {
            let view = view_box.get_untracked();
            let raw = view.to_plan(x, y);
            if editor.with_untracked(|e| e.dragging().is_some()) {
                editor.update(|e| e.drag_to(raw, view.tolerance(), event.shift_key()));
            }
            let point = editor.with_untracked(|e| match e.tool {
                Tool::Draw => snap(
                    raw,
                    &e.draft,
                    &e.corners(),
                    view.tolerance(),
                    event.shift_key(),
                ),
                Tool::Move | Tool::Opening(_) => raw,
            });
            mouse.set(Some(point));
        }
    };

    let wheel = move |event: ev::WheelEvent| {
        event.prevent_default();
        if let Some((x, y)) = fraction(event.client_x(), event.client_y()) {
            let factor = if event.delta_y() > 0.0 {
                WHEEL_ZOOM
            } else {
                1.0 / WHEEL_ZOOM
            };
            view_box.update(|v| v.zoom(factor, v.to_plan(x, y)));
        }
    };

    let release = move |_: ev::PointerEvent| {
        drag.set(None);
        if editor.with_untracked(|e| e.dragging().is_some()) {
            editor.update(EditorState::end_drag);
        }
    };

    view! {
        <svg
            node_ref=element
            class="canvas"
            class:moving=move || editor.with(|e| e.tool == Tool::Move)
            viewBox=move || {
                let v = view_box.get();
                format!("{} {} {} {}", v.x, v.y, v.width, v.height())
            }
            on:pointerdown=pointer_down
            on:pointermove=pointer_move
            on:pointerup=release
            on:pointercancel=release
            on:pointerleave=move |_| mouse.set(None)
            on:wheel=wheel
            on:contextmenu=|event| event.prevent_default()
        >
            // A grid with one square per metre, to give a sense of size.
            <defs>
                <pattern id="metre-grid" width="1000" height="1000" patternUnits="userSpaceOnUse">
                    <path class="grid" d="M 1000 0 L 0 0 0 1000" />
                </pattern>
            </defs>
            <rect
                fill="url(#metre-grid)"
                x=move || view_box.get().x
                y=move || view_box.get().y
                width=move || view_box.get().width
                height=move || view_box.get().height()
            />
            {move || {
                let size = view_box.get().text_size();
                editor
                    .with(|e| {
                        e.plan.rooms().iter().map(|room| draw_room(room, size)).collect_view()
                    })
            }}
            {move || {
                let size = view_box.get().text_size();
                editor.with(|e| draw_draft(e, mouse.get(), size))
            }}
            {move || {
                let view = view_box.get();
                let input = opening_input.get();
                editor
                    .with(|e| {
                        draw_opening_preview(e, mouse.get()?, input?, view)
                    })
            }}
            {move || {
                let view = view_box.get();
                editor.with(|e| draw_handles(e, mouse.get(), view))
            }}
        </svg>
    }
}

/// A finished room with its labels, doors and windows.
fn draw_room(room: &PlanRoom, size: f64) -> impl IntoView + use<> {
    let outline = point_list(room.corners());

    // The name goes to the average of the corners.
    let count = room.corners().len() as f64;
    let centre = room.corners().iter().fold(Point::new(0.0, 0.0), |sum, c| {
        Point::new(sum.x + c.x / count, sum.y + c.y / count)
    });

    let lengths = room
        .walls()
        .enumerate()
        .map(|(index, wall)| {
            let middle = wall.point_at(wall.length() / 2.0);
            // The same wall numbers as in the room list.
            let text = format!("#{} · {:.0} mm", index + 1, wall.length());
            label(middle, size, text)
        })
        .collect_view();

    let openings = room
        .openings()
        .iter()
        .filter_map(|opening| {
            let wall = room.wall(opening.wall)?;
            let from = wall.point_at(opening.offset_mm);
            let to = wall.point_at(opening.offset_mm + opening.width_mm);
            let class = match opening.kind {
                OpeningKind::Door => "door",
                OpeningKind::Window => "window",
            };
            let arc = room.swing(opening).map(|s| swing_path(&s));
            Some(view! {
                <path class=format!("swing {class}") d=arc />
                <line class=class x1=from.x y1=from.y x2=to.x y2=to.y />
            })
        })
        .collect_view();

    view! {
        <polygon class="room" points=outline />
        {openings}
        {lengths}
        {label(centre, size, format!("{}: {:.2} m²", room.name(), room.area_m2()))}
    }
}

/// The room being drawn, with a line following the mouse.
fn draw_draft(editor: &EditorState, mouse: Option<Point>, size: f64) -> impl IntoView + use<> {
    let drawing = editor.tool == Tool::Draw;
    let next = mouse.filter(|_| drawing);

    let mut line: Vec<Point> = editor.draft.clone();
    line.extend(next);

    // Length and direction of the wall under the mouse.
    let hint = editor.draft.last().zip(next).map(|(&last, next)| {
        let middle = Point::new((last.x + next.x) / 2.0, (last.y + next.y) / 2.0);
        let text = format!("{:.0} mm, {:.0}°", last.distance(next), angle(last, next));
        label(middle, size, text)
    });

    let dots = editor
        .draft
        .iter()
        .chain(next.iter())
        .map(|p| view! { <circle class="corner" cx=p.x cy=p.y r=size * 0.3 /> })
        .collect_view();

    view! {
        <polyline class="draft" points=point_list(&line) />
        {dots}
        {hint}
    }
}

/// The door or window that a click would create, with its distance to both
/// corners of the wall. The closer distance is emphasised.
fn draw_opening_preview(
    editor: &EditorState,
    mouse: Point,
    input: OpeningInput,
    view: ViewBox,
) -> Option<impl IntoView + use<>> {
    let Tool::Opening(kind) = editor.tool else {
        return None;
    };
    let placement = editor.placement(kind, mouse, view.tolerance(), input)?;
    let opening = placement.opening;
    let room = editor.plan.rooms().get(placement.room)?;
    let wall = room.wall(opening.wall)?;
    let arc = room.swing(&opening).map(|s| swing_path(&s));
    // Try it on a copy of the plan to know whether it is allowed.
    let allowed = editor
        .plan
        .clone()
        .add_opening(placement.room, opening)
        .is_ok();

    let end = opening.offset_mm + opening.width_mm;
    let (from, to) = (wall.point_at(opening.offset_mm), wall.point_at(end));
    let class = if allowed { "preview-ok" } else { "preview-bad" };

    // Labels are placed a little to the side of the wall, so that they do not
    // cover the wall length.
    let size = view.text_size();
    let normal = wall.normal();
    let beside = |p: Point| Point::new(p.x + normal.x * size * 1.4, p.y + normal.y * size * 1.4);
    let before = opening.offset_mm;
    let after = wall.length() - end;
    let distance = |value: f64, along: f64, closest: bool| {
        let class = if closest { "label closest" } else { "label" };
        let at = beside(wall.point_at(along));
        view! {
            <text class=class x=at.x y=at.y font-size=size stroke-width=size * 0.25>
                {format!("{:.0}", value.max(0.0))}
            </text>
        }
    };

    Some(view! {
        <path class=format!("swing {class}") d=arc />
        <line class=class x1=from.x y1=from.y x2=to.x y2=to.y />
        {distance(before, before / 2.0, before <= after)}
        {distance(after, end + after / 2.0, after < before)}
    })
}

/// With the move tool: dots on all corners, and a highlight on what the mouse
/// would pick up or is dragging.
fn draw_handles(
    editor: &EditorState,
    mouse: Option<Point>,
    view: ViewBox,
) -> Option<impl IntoView + use<>> {
    if editor.tool != Tool::Move {
        return None;
    }
    let radius = view.text_size() * 0.35;
    let active = editor
        .dragging()
        .or_else(|| editor.handle_at(mouse?, view.tolerance()));

    let dots = editor
        .corners()
        .into_iter()
        .map(|p| view! { <circle class="handle" cx=p.x cy=p.y r=radius /> })
        .collect_view();

    let highlight = active.and_then(|handle| {
        let rooms = editor.plan.rooms();
        let line = |a: Point, b: Point| {
            view! { <line class="active" x1=a.x y1=a.y x2=b.x y2=b.y /> }.into_any()
        };
        Some(match handle {
            Handle::Corner { room, corner } => {
                let p = *rooms.get(room)?.corners().get(corner)?;
                view! { <circle class="active-corner" cx=p.x cy=p.y r=radius * 1.8 /> }.into_any()
            }
            Handle::Wall { room, wall } => {
                let wall = rooms.get(room)?.wall(wall)?;
                line(wall.start, wall.end)
            }
            Handle::Opening { room, index } => {
                let room = rooms.get(room)?;
                let opening = room.openings().get(index)?;
                let wall = room.wall(opening.wall)?;
                line(
                    wall.point_at(opening.offset_mm),
                    wall.point_at(opening.offset_mm + opening.width_mm),
                )
            }
        })
    });

    Some(view! {
        {highlight}
        {dots}
    })
}

/// Text centred on a point.
fn label(at: Point, size: f64, text: String) -> impl IntoView + use<> {
    view! {
        <text class="label" x=at.x y=at.y font-size=size stroke-width=size * 0.25>
            {text}
        </text>
    }
}
