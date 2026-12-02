//! The editor of a custom pattern: drag panels into a unit with magnetic snapping,
//! see overlaps and gaps, and set the two vectors along which the unit repeats.

mod geometry;

use floor_core::{CustomPattern, Point, Product, UnitPanel};
use leptos::prelude::*;
use leptos::{ev, svg};

use crate::calculation::number;
use geometry::{Box2, boxes, copy_offset, fit, overlapping_panels, snap_panel, snap_repeat};

/// What is being dragged.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    /// A panel of the unit, grabbed this far from its corner.
    Panel(usize, Point),
    /// The tip of the first repeat vector.
    RepeatX,
    /// The tip of the second repeat vector.
    RepeatY,
}

/// The picture is this many copies wide and high around the unit.
const COPIES: std::ops::RangeInclusive<i32> = -1..=2;

/// A number field in millimetres that applies when it is left.
fn mm_input(value: f64, label: &'static str, apply: impl Fn(f64) + 'static) -> impl IntoView {
    view! {
        <input
            type="text"
            inputmode="decimal"
            aria-label=label
            prop:value=format!("{}", (value * 10.0).round() / 10.0)
            on:change=move |event| {
                if let Ok(typed) = number(label, &event_target_value(&event)) {
                    apply(typed);
                }
            }
        />
    }
}

/// The editor. `on_change` is called when an edit is finished.
#[component]
pub fn CustomEditor(
    custom: CustomPattern,
    product: Product,
    on_change: Callback<CustomPattern>,
) -> impl IntoView {
    let pattern = RwSignal::new(custom.clone());
    let drag = RwSignal::new(None::<Drag>);
    let element = NodeRef::<svg::Svg>::new();

    // The picture is fitted once, to the unit and its neighbours, so that it does not
    // jump while something is dragged.
    let (left, top, width, height) = {
        let own = boxes(&custom, &product);
        let mut points = Vec::new();
        for i in COPIES {
            for j in COPIES {
                let by = copy_offset(&custom, i, j);
                for b in &own {
                    let m = b.moved(by);
                    points.push((m.x, m.y));
                    points.push((m.right(), m.bottom()));
                }
            }
        }
        let min = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).fold(f64::INFINITY, f64::min);
        let max =
            |f: fn(&(f64, f64)) -> f64| points.iter().map(f).fold(f64::NEG_INFINITY, f64::max);
        let (x0, x1, y0, y1) = (min(|p| p.0), max(|p| p.0), min(|p| p.1), max(|p| p.1));
        let margin = product.length_mm * 0.1;
        (
            x0 - margin,
            y0 - margin,
            (x1 - x0 + 2.0 * margin).max(1.0),
            (y1 - y0 + 2.0 * margin).max(1.0),
        )
    };
    let tolerance = width * 0.02;
    let handle = width * 0.015;

    // From a mouse position to millimetres on the picture.
    let to_plan = move |client_x: i32, client_y: i32| -> Option<Point> {
        let rect = element.get_untracked()?.get_bounding_client_rect();
        if rect.width() <= 0.0 || rect.height() <= 0.0 {
            return None;
        }
        let scale = (rect.width() / width).min(rect.height() / height);
        let (drawn_w, drawn_h) = (width * scale, height * scale);
        let x = (f64::from(client_x) - rect.left() - (rect.width() - drawn_w) / 2.0) / scale;
        let y = (f64::from(client_y) - rect.top() - (rect.height() - drawn_h) / 2.0) / scale;
        Some(Point::new(left + x, top + y))
    };

    let move_to = move |event: ev::PointerEvent| {
        let (Some(what), Some(at)) = (
            drag.get_untracked(),
            to_plan(event.client_x(), event.client_y()),
        ) else {
            return;
        };
        pattern.update(|p| match what {
            Drag::Panel(index, grab) => {
                let unit_boxes = boxes(p, &product);
                let me = unit_boxes[index];
                // Edges of the other panels, and of the copies next to the unit.
                let mut others: Vec<Box2> = unit_boxes
                    .iter()
                    .enumerate()
                    .filter(|(other, _)| *other != index)
                    .map(|(_, b)| *b)
                    .collect();
                for i in -1..=1 {
                    for j in -1..=1 {
                        if (i, j) != (0, 0) {
                            let by = copy_offset(p, i, j);
                            others.extend(unit_boxes.iter().map(|b| b.moved(by)));
                        }
                    }
                }
                let (x, y) = if event.shift_key() {
                    ((at.x - grab.x).round(), (at.y - grab.y).round())
                } else {
                    snap_panel(at.x - grab.x, at.y - grab.y, me.w, me.h, &others, tolerance)
                };
                p.panels[index].x = x;
                p.panels[index].y = y;
            }
            Drag::RepeatX | Drag::RepeatY => {
                let tip = if event.shift_key() {
                    Point::new(at.x.round(), at.y.round())
                } else {
                    snap_repeat(at, &boxes(p, &product), tolerance)
                };
                if what == Drag::RepeatX {
                    p.repeat_x = tip;
                } else {
                    p.repeat_y = tip;
                }
            }
        });
    };
    let finish = move |_: ev::PointerEvent| {
        if drag.get_untracked().is_some() {
            drag.set(None);
            on_change.run(pattern.get_untracked());
        }
    };
    let start = move |what: Drag, event: &ev::PointerEvent| {
        event.prevent_default();
        event.stop_propagation();
        if let Some(svg) = element.get_untracked() {
            let _ = svg.set_pointer_capture(event.pointer_id());
        }
        drag.set(Some(what));
    };

    // Everything that changes the pattern outside a drag.
    let commit = move |change: Box<dyn FnOnce(&mut CustomPattern)>| {
        pattern.update(change);
        on_change.run(pattern.get_untracked());
    };

    let picture = move || {
        let current = pattern.get();
        let own = boxes(&current, &product);
        let bad = overlapping_panels(&current, &product);
        let mut copies = Vec::new();
        for i in COPIES {
            for j in COPIES {
                if (i, j) == (0, 0) {
                    continue;
                }
                let by = copy_offset(&current, i, j);
                for b in &own {
                    let m = b.moved(by);
                    copies.push(view! {
                        <rect class="copy-panel" x=m.x y=m.y width=m.w height=m.h />
                    });
                }
            }
        }
        let unit = own
            .iter()
            .enumerate()
            .map(|(index, b)| {
                let class = if bad[index] {
                    "unit-panel bad"
                } else {
                    "unit-panel"
                };
                let (x, y) = (b.x, b.y);
                view! {
                    <rect
                        class=class
                        x=b.x
                        y=b.y
                        width=b.w
                        height=b.h
                        on:pointerdown=move |event| {
                            let at = to_plan(event.client_x(), event.client_y())
                                .unwrap_or(Point::new(x, y));
                            start(Drag::Panel(index, Point::new(at.x - x, at.y - y)), &event);
                        }
                    />
                }
            })
            .collect_view();
        let tip = |x: f64, y: f64, what: Drag, class: &'static str| {
            view! {
                <line class="repeat" x1=0 y1=0 x2=x y2=y />
                <circle
                    class=class
                    cx=x
                    cy=y
                    r=handle
                    on:pointerdown=move |event| start(what, &event)
                />
            }
        };
        view! {
            {copies}
            {unit}
            {tip(current.repeat_x.x, current.repeat_x.y, Drag::RepeatX, "handle-x")}
            {tip(current.repeat_y.x, current.repeat_y.y, Drag::RepeatY, "handle-y")}
        }
    };

    let summary = move || {
        let current = pattern.get();
        let (overlap, gap) = fit(&current, &product);
        if overlap > 1.0 {
            format!("Panels overlap by {overlap:.0} mm² per unit.")
        } else if gap > 1.0 {
            format!("{gap:.0} mm² per unit is left open.")
        } else {
            String::from("The pattern fits: no overlaps, no gaps.")
        }
    };
    let fits = move || {
        let (overlap, gap) = fit(&pattern.get(), &product);
        overlap <= 1.0 && gap <= 1.0
    };

    let rows = move || {
        let current = pattern.get();
        let list = current
            .panels
            .iter()
            .enumerate()
            .map(|(index, panel)| {
                let (x, y, rotated) = (panel.x, panel.y, panel.rotated);
                view! {
                    <div class="unit-row">
                        <span>{format!("{}", index + 1)}</span>
                        {mm_input(x, "X", move |v| commit(Box::new(move |p| p.panels[index].x = v)))}
                        {mm_input(y, "Y", move |v| commit(Box::new(move |p| p.panels[index].y = v)))}
                        <label class="choice">
                            <input
                                type="checkbox"
                                prop:checked=rotated
                                on:change=move |event| {
                                    let on = event_target_checked(&event);
                                    commit(Box::new(move |p| p.panels[index].rotated = on));
                                }
                            />
                            <span>"Turned"</span>
                        </label>
                        <button
                            type="button"
                            title="Remove this panel"
                            disabled=current.panels.len() <= 1
                            on:click=move |_| {
                                commit(Box::new(move |p| {
                                    p.panels.remove(index);
                                }))
                            }
                        >
                            "🗑"
                        </button>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="unit-row head">
                <span></span>
                <span>"X mm"</span>
                <span>"Y mm"</span>
            </div>
            {list}
            <div class="unit-row">
                <span>"→"</span>
                {mm_input(current.repeat_x.x, "Repeat X, x", move |v| commit(Box::new(move |p| p.repeat_x.x = v)))}
                {mm_input(current.repeat_x.y, "Repeat X, y", move |v| commit(Box::new(move |p| p.repeat_x.y = v)))}
                <span>"first repeat"</span>
            </div>
            <div class="unit-row">
                <span>"↓"</span>
                {mm_input(current.repeat_y.x, "Repeat Y, x", move |v| commit(Box::new(move |p| p.repeat_y.x = v)))}
                {mm_input(current.repeat_y.y, "Repeat Y, y", move |v| commit(Box::new(move |p| p.repeat_y.y = v)))}
                <span>"second repeat"</span>
            </div>
        }
    };

    let add_panel = move |_| {
        // The new panel goes right of the last one, ready to be dragged.
        commit(Box::new(move |p| {
            let (x, y) = p
                .panels
                .last()
                .map_or((0.0, 0.0), |l| (l.x + product.length_mm, l.y));
            p.panels.push(UnitPanel {
                x,
                y,
                rotated: false,
            });
        }));
    };

    view! {
        <div class="pattern-editor">
            <svg
                node_ref=element
                class="unit-view"
                viewBox=format!("{left} {top} {width} {height}")
                on:pointermove=move_to
                on:pointerup=finish
                on:pointercancel=finish
            >
                {picture}
            </svg>
            <p class="fit" class:ok=fits>{summary}</p>
            <small>
                "Drag the brown panels; edges snap to each other (hold Shift to place freely). "
                "Drag the blue and green dots to set where the next copy of the unit goes."
            </small>
            {rows}
            <div class="buttons">
                <button type="button" on:click=add_panel>"Add panel"</button>
            </div>
        </div>
    }
}

// Tests are in `pattern_editor/geometry/tests.rs`.
