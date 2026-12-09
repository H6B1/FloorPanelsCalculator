//! A drawing of the calculated floor, made with SVG (vector graphics built into
//! browsers).

use floor_core::{
    CutPanel, Estimate, ExistingLayout, Mirror, OpeningKind, PanelUse, Plan, Point, Swing, WallRef,
};
use leptos::prelude::*;
use leptos::{ev, svg};

use crate::plan_editor::ViewBox;

/// The view is this many times larger than the plan, which leaves room for the
/// numbers that float over the picture.
pub const FIT_SPACE: f64 = 1.45;

/// What the results picture shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    /// The planned floor.
    After,
    /// Both: today on the left of a slider, planned on the right.
    Compare,
}

/// Draws the panels of every floor, with walls, doors and windows. Offcuts are
/// faint red. It fills its parent. Dragging moves the picture and the wheel
/// zooms, as on the floor plan.
///
/// `fitted` tells whether the view has been set to show the whole plan; the first
/// drawing does that, and afterwards the view is left to the user.
#[component]
pub fn Preview(
    estimate: Estimate,
    plan: Plan,
    /// The floor that is laid today, for the "before" picture.
    before: Vec<ExistingLayout>,
    view_box: RwSignal<ViewBox>,
    fitted: RwSignal<bool>,
    mode: RwSignal<ViewMode>,
    /// Where the slider of the comparison is, from 0 (left) to 1 (right).
    split: RwSignal<f64>,
    /// Panels to mark, for example while the mouse is over the cut list.
    highlight: RwSignal<Vec<CutPanel>>,
) -> impl IntoView {
    // The picture and the highlight both read the layouts.
    let estimate = std::sync::Arc::new(estimate);
    // A reference to the SVG element, to ask the browser how big it is.
    let element = NodeRef::<svg::Svg>::new();
    // The last screen position while dragging.
    let drag = RwSignal::new(None::<(f64, f64)>);

    // The view has the shape of the drawing area, so the picture is not stretched.
    let measure = move || {
        let svg = element.get_untracked()?;
        let rect = svg.get_bounding_client_rect();
        (rect.width() > 0.0).then(|| rect.height() / rect.width())
    };
    let outline = plan.outline().to_vec();
    Effect::new(move |_| {
        if element.get().is_none() || fitted.get_untracked() {
            return;
        }
        if let Some(aspect) = measure() {
            view_box.set(ViewBox::fit_with_space(&outline, aspect, FIT_SPACE));
            fitted.set(true);
        }
    });
    window_event_listener(ev::resize, move |_| {
        if let Some(aspect) = measure() {
            view_box.update(|v| v.set_aspect(aspect));
        }
    });

    // Screen position as a fraction of the drawing area.
    let fraction = move |client_x: i32, client_y: i32| {
        let rect = element.get()?.get_bounding_client_rect();
        Some((
            (f64::from(client_x) - rect.left()) / rect.width(),
            (f64::from(client_y) - rect.top()) / rect.height(),
        ))
    };
    let pointer_down = move |event: ev::PointerEvent| {
        if let Some(position) = fraction(event.client_x(), event.client_y()) {
            // Keeps receiving the mouse outside the drawing area. An error only
            // means that this convenience is not available.
            if let Some(svg) = element.get() {
                let _ = svg.set_pointer_capture(event.pointer_id());
            }
            drag.set(Some(position));
        }
    };
    let pointer_move = move |event: ev::PointerEvent| {
        let (Some((from_x, from_y)), Some((x, y))) = (
            drag.get_untracked(),
            fraction(event.client_x(), event.client_y()),
        ) else {
            return;
        };
        view_box.update(|v| v.pan(x - from_x, y - from_y));
        drag.set(Some((x, y)));
    };
    let wheel = move |event: ev::WheelEvent| {
        event.prevent_default();
        if let Some((x, y)) = fraction(event.client_x(), event.client_y()) {
            let factor = if event.delta_y() > 0.0 {
                1.15
            } else {
                1.0 / 1.15
            };
            view_box.update(|v| v.zoom(factor, v.to_plan(x, y)));
        }
    };

    let after = after_layers(&estimate);
    let before_layers = before_layers(&before);
    let walls = wall_layers(&plan);

    view! {
        <svg
            node_ref=element
            class="preview"
            viewBox=move || {
                let v = view_box.get();
                format!("{} {} {} {}", v.x, v.y, v.width, v.height())
            }
            role="img"
            aria-label="Floor layout"
            on:pointerdown=pointer_down
            on:pointermove=pointer_move
            on:pointerup=move |_| drag.set(None)
            on:pointercancel=move |_| drag.set(None)
            on:wheel=wheel
            on:contextmenu=|event| event.prevent_default()
        >
            // Everything right of the slider is the planned floor, so the clip is
            // given in millimetres on the plan and follows the view.
            <defs>
                <clipPath id="after-clip">
                    <rect
                        x=move || {
                            let v = view_box.get();
                            v.x + v.width * split.get()
                        }
                        y=move || view_box.get().y
                        width=move || {
                            let v = view_box.get();
                            v.width * (1.0 - split.get())
                        }
                        height=move || view_box.get().height()
                    />
                </clipPath>
            </defs>
            <g style:display=move || if mode.get() == ViewMode::After { "none" } else { "inline" }>
                {before_layers}
            </g>
            <g
                clip-path=move || if mode.get() == ViewMode::Compare { "url(#after-clip)" } else { "none" }
            >
                {after}
            </g>
            // Outside the comparison clip, so a marked panel is visible on either side.
            {let estimate = estimate.clone(); move || highlight_layer(&estimate, &highlight.get())}
            {walls}
        </svg>
    }
}

/// The panels that are pointed at in the cut list, marked on the picture.
fn highlight_layer(estimate: &Estimate, marked: &[CutPanel]) -> impl IntoView + use<> {
    marked
        .iter()
        .filter_map(|origin| {
            let floor = estimate.floors.get(origin.floor)?;
            let placed = floor.layout.panels.get(origin.panel)?;
            let pieces = placed
                .pieces
                .iter()
                .map(|piece| view! { <polygon class="marked" points=point_list(&piece.outline) /> })
                .collect_view();
            Some(view! {
                <g transform=floor_transform(floor.direction_deg, floor.mirror)>{pieces}</g>
            })
        })
        .collect_view()
}

/// The planned panels: whole panels in faint red, then the used pieces on top so
/// that only offcuts stay red.
pub fn after_layers(estimate: &Estimate) -> impl IntoView + use<> {
    let whole_panels = estimate
        .floors
        .iter()
        .map(|floor| {
            let panels = floor
                .layout
                .panels
                .iter()
                .map(|placed| view! { <polygon class="offcut" points=point_list(&placed.shape) /> })
                .collect_view();
            view! { <g transform=floor_transform(floor.direction_deg, floor.mirror)>{panels}</g> }
        })
        .collect_view();
    let pieces = estimate
        .floors
        .iter()
        .map(|floor| {
            let pieces = floor
                .layout
                .panels
                .iter()
                .zip(&floor.uses)
                .flat_map(|(placed, used)| placed.pieces.iter().map(move |piece| (piece, *used)))
                .map(|(piece, used)| {
                    // Panels that stay and panels that are reused have their own colours.
                    let class = match used {
                        PanelUse::Kept => "piece kept",
                        PanelUse::Reused => "piece reused",
                        PanelUse::Buy => "piece",
                    };
                    view! { <polygon class=class points=point_list(&piece.outline) /> }
                })
                .collect_view();
            // A dot where the first panel starts and an arrow along the first row.
            let marker = floor_start(&floor.layout).map(|(x, y, arrow)| {
                view! {
                    <g class="start">
                        <line x1=x y1=y x2=x + arrow y2=y />
                        <circle cx=x cy=y r=arrow * 0.12 />
                    </g>
                }
            });
            view! {
                <g transform=floor_transform(floor.direction_deg, floor.mirror)>
                    {pieces}
                    {marker}
                </g>
            }
        })
        .collect_view();
    view! {
        {whole_panels}
        {pieces}
    }
}

/// The panels laid today. Broken ones are red with a cross.
pub fn before_layers(layouts: &[ExistingLayout]) -> impl IntoView + use<> {
    layouts
        .iter()
        .map(|layout| {
            let panels = layout
                .layout
                .panels
                .iter()
                .map(|panel| {
                    let broken = layout
                        .broken
                        .iter()
                        .any(|b| b.lattice_row == panel.lattice_row && b.column == panel.column);
                    let class = if broken { "old-panel broken" } else { "old-panel" };
                    let pieces = panel
                        .pieces
                        .iter()
                        .map(|piece| view! { <polygon class=class points=point_list(&piece.outline) /> })
                        .collect_view();
                    let cross = broken
                        .then(|| panel.pieces.first().map(|p| p.bounds))
                        .flatten()
                        .map(|b| {
                            view! {
                                <line class="cross" x1=b.x y1=b.y x2=b.right() y2=b.bottom() />
                                <line class="cross" x1=b.x y1=b.bottom() x2=b.right() y2=b.y />
                            }
                        });
                    view! { {pieces} {cross} }
                })
                .collect_view();
            view! { <g transform=floor_transform(layout.direction_deg, layout.mirror)>{panels}</g> }
        })
        .collect_view()
}

/// Walls, doors and windows, drawn over the panels.
pub fn wall_layers(plan: &Plan) -> impl IntoView + use<> {
    let outline_shape = (!plan.outline().is_empty())
        .then(|| view! { <polygon class="wall" points=point_list(plan.outline()) /> });
    let inner_walls = plan
        .inner_walls()
        .iter()
        .map(|wall| {
            view! {
                <line
                    class="inner-wall"
                    x1=wall.start.x
                    y1=wall.start.y
                    x2=wall.end.x
                    y2=wall.end.y
                    stroke-width=wall.thickness_mm
                />
            }
        })
        .collect_view();
    let openings = plan
        .openings()
        .iter()
        .filter_map(|opening| {
            let wall = plan.wall(opening.host)?;
            let from = wall.point_at(opening.offset_mm);
            let to = wall.point_at(opening.offset_mm + opening.width_mm);
            let class = match opening.kind {
                OpeningKind::Door => "door",
                OpeningKind::Window => "window",
            };
            let arc = swing_paths(plan, opening);
            let hole = matches!(opening.host, WallRef::Inner(_)).then(|| {
                let thickness = plan.thickness_of(opening.host);
                view! {
                    <line
                        class="hole"
                        x1=from.x
                        y1=from.y
                        x2=to.x
                        y2=to.y
                        stroke-width=thickness
                    />
                }
            });
            Some(view! {
                {hole}
                <path class=format!("swing {class}") d=arc />
                <line class=class x1=from.x y1=from.y x2=to.x y2=to.y />
            })
        })
        .collect_view();
    view! {
        {inner_walls}
        {openings}
        {outline_shape}
    }
}

/// The top left corner of a layout in the frame of its rows, and the length of an
/// arrow that fits in its first panel.
fn floor_start(layout: &floor_core::Layout) -> Option<(f64, f64, f64)> {
    let pieces = || layout.panels.iter().flat_map(|panel| &panel.pieces);
    let x = pieces().map(|p| p.bounds.x).min_by(f64::total_cmp)?;
    let y = pieces().map(|p| p.bounds.y).min_by(f64::total_cmp)?;
    let first = layout.panels.first()?;
    Some((x, y, first.panel.length * 0.3))
}

/// The SVG transform that takes a layout from the frame of its rows to the plan:
/// undo the mirror, then turn by the row direction.
pub fn floor_transform(direction_deg: f64, mirror: Mirror) -> String {
    let sign = |flipped: bool| if flipped { -1 } else { 1 };
    format!(
        "rotate({direction_deg}) scale({} {})",
        sign(mirror.x),
        sign(mirror.y)
    )
}

/// The SVG path of all swings of an opening (two for a double window).
pub fn swing_paths(plan: &Plan, opening: &floor_core::Opening) -> String {
    plan.swings(opening)
        .iter()
        .map(swing_path)
        .collect::<Vec<_>>()
        .join(" ")
}

/// The SVG path of a swing: the open leaf from the hinge, then the quarter
/// circle back to the wall.
pub fn swing_path(swing: &Swing) -> String {
    let Swing {
        hinge,
        closed,
        open,
    } = *swing;
    let radius = hinge.distance(closed);
    // SVG needs to know which way round the arc goes: 1 is clockwise on screen.
    let turn =
        (open.x - hinge.x) * (closed.y - hinge.y) - (open.y - hinge.y) * (closed.x - hinge.x);
    let clockwise = u8::from(turn > 0.0);
    format!(
        "M {} {} L {} {} A {radius} {radius} 0 0 {clockwise} {} {}",
        hinge.x, hinge.y, open.x, open.y, closed.x, closed.y
    )
}

/// Points in the form SVG expects: "x,y x,y".
pub fn point_list(points: &[Point]) -> String {
    points
        .iter()
        .map(|p| format!("{},{}", p.x, p.y))
        .collect::<Vec<_>>()
        .join(" ")
}

// Tests are in `preview/tests.rs`.
#[cfg(test)]
mod tests;
