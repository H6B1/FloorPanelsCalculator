//! The drawing area: shows the plan and reports mouse actions.

use floor_core::{OpeningKind, PlanRoom, Point};
use leptos::prelude::*;
use leptos::{ev, svg};

use super::snap::{angle, snap};
use super::state::{EditorState, Tool};
use super::view::ViewBox;

/// One step of the mouse wheel changes the zoom by this factor.
const WHEEL_ZOOM: f64 = 1.15;

#[component]
pub fn Canvas(
    editor: RwSignal<EditorState>,
    view_box: RwSignal<ViewBox>,
    /// Width used for a new door or window, if the text is a number.
    opening_width: Signal<Option<f64>>,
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
        if event.button() == 0 {
            // Left button: use the tool.
            let view = view_box.get_untracked();
            let Some(width) = opening_width.get_untracked() else {
                editor.update(|e| e.message = Some(String::from("Enter a width.")));
                return;
            };
            editor.update(|e| {
                e.click(
                    view.to_plan(x, y),
                    view.tolerance(),
                    event.shift_key(),
                    width,
                )
            });
        } else {
            // Right or middle button: start dragging the picture.
            if let Some(svg) = element.get() {
                // Keeps receiving the mouse even outside the drawing area. An
                // error only means that this convenience is not available.
                let _ = svg.set_pointer_capture(event.pointer_id());
            }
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
            let point = editor.with_untracked(|e| match e.tool {
                Tool::Draw => snap(
                    raw,
                    &e.draft,
                    &e.corners(),
                    view.tolerance(),
                    event.shift_key(),
                ),
                Tool::Opening(_) => raw,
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

    view! {
        <svg
            node_ref=element
            class="canvas"
            viewBox=move || {
                let v = view_box.get();
                format!("{} {} {} {}", v.x, v.y, v.width, v.height())
            }
            on:pointerdown=pointer_down
            on:pointermove=pointer_move
            on:pointerup=move |_| drag.set(None)
            on:pointercancel=move |_| drag.set(None)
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
            Some(view! { <line class=class x1=from.x y1=from.y x2=to.x y2=to.y /> })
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

/// Points in the form SVG expects: "x,y x,y".
fn point_list(points: &[Point]) -> String {
    points
        .iter()
        .map(|p| format!("{},{}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Text centred on a point.
fn label(at: Point, size: f64, text: String) -> impl IntoView + use<> {
    view! {
        <text class="label" x=at.x y=at.y font-size=size stroke-width=size * 0.25>
            {text}
        </text>
    }
}
