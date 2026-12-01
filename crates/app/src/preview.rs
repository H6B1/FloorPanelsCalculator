//! A drawing of the calculated floor, made with SVG (vector graphics built into
//! browsers).

use floor_core::{
    Estimate, Layout, OpeningKind, Plan, Point, Rect, RoomEstimate, RoomStatus, Swing, rotate,
};
use leptos::prelude::*;

/// Draws the panels of every room, with walls, doors and windows. Offcuts are
/// faint red.
#[component]
pub fn Preview(estimate: Estimate, plan: Plan) -> impl IntoView {
    // The drawing must show the rooms and the offcuts sticking out of them.
    // Panels are stored in pattern coordinates, so their corners are turned
    // back to plan coordinates first.
    let mut points: Vec<Point> = plan
        .rooms()
        .iter()
        .flat_map(|room| room.corners().iter().copied())
        .collect();
    for room in &estimate.rooms {
        for placed in shown(room).into_iter().flat_map(|layout| &layout.panels) {
            points.extend(corners(placed.panel).map(|p| rotate(p, room.direction_deg)));
        }
    }
    let view_box = view_box(&points);

    // Layers, from the bottom: whole panels in red, then the used pieces on top
    // so that only offcuts stay red, then the walls. Rooms whose floor stays are
    // drawn without offcuts, in a muted colour.
    let whole_panels = estimate
        .rooms
        .iter()
        .filter_map(|room| Some((room, room.target.as_ref()?)))
        .map(|(room, layout)| {
            let panels = layout
                .panels
                .iter()
                .map(|placed| {
                    let r = placed.panel;
                    view! { <rect class="offcut" x=r.x y=r.y width=r.length height=r.width /> }
                })
                .collect_view();
            view! { <g transform=format!("rotate({})", room.direction_deg)>{panels}</g> }
        })
        .collect_view();
    let pieces = estimate
        .rooms
        .iter()
        .filter_map(|room| Some((room, shown(room)?)))
        .map(|(room, layout)| {
            let class = if room.target.is_some() {
                "piece"
            } else {
                "piece kept"
            };
            let pieces = layout
                .panels
                .iter()
                .flat_map(|placed| &placed.pieces)
                .map(|piece| view! { <polygon class=class points=point_list(&piece.outline) /> })
                .collect_view();
            view! { <g transform=format!("rotate({})", room.direction_deg)>{pieces}</g> }
        })
        .collect_view();
    let walls = plan
        .rooms()
        .iter()
        .map(|room| {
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
                <polygon class="wall" points=point_list(room.corners()) />
                {openings}
            }
        })
        .collect_view();

    view! {
        <svg class="preview" viewBox=view_box role="img" aria-label="Floor layout">
            {whole_panels}
            {pieces}
            {walls}
        </svg>
    }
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

/// The panels to draw in a room: the new ones, or those that stay.
fn shown(room: &RoomEstimate) -> Option<&Layout> {
    room.target.as_ref().or(match room.status {
        RoomStatus::Keep => room.existing.as_ref(),
        _ => None,
    })
}

/// The four corners of a rectangle.
fn corners(r: Rect) -> [Point; 4] {
    [
        Point::new(r.x, r.y),
        Point::new(r.right(), r.y),
        Point::new(r.right(), r.bottom()),
        Point::new(r.x, r.bottom()),
    ]
}

/// The `viewBox` that shows all points with a small margin. Our unit stays one
/// millimetre, and the browser scales the picture to fit the page.
fn view_box(points: &[Point]) -> String {
    let first = points.first().copied().unwrap_or(Point::new(0.0, 0.0));
    let (low, high) = points.iter().fold((first, first), |(low, high), p| {
        (
            Point::new(low.x.min(p.x), low.y.min(p.y)),
            Point::new(high.x.max(p.x), high.y.max(p.y)),
        )
    });
    let margin = (high.x - low.x).max(high.y - low.y) * 0.02;
    format!(
        "{} {} {} {}",
        low.x - margin,
        low.y - margin,
        high.x - low.x + 2.0 * margin,
        high.y - low.y + 2.0 * margin,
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
