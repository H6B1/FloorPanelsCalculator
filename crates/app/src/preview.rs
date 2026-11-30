//! A drawing of the floor, made with SVG (vector graphics built into browsers).

use floor_core::Rect;
use leptos::prelude::*;

use crate::calculation::Calculation;

/// Draws the panels and the room walls. Offcuts are faint red.
#[component]
pub fn Preview(calculation: Calculation) -> impl IntoView {
    let outline = calculation.room.outline();
    let panels = &calculation.layout.panels;

    // The drawing must also show offcuts, which stick out of the room.
    let bounds = panels
        .iter()
        .fold(outline, |bounds, placed| enclose(bounds, placed.panel));
    let margin = bounds.length.max(bounds.width) * 0.02;
    // `viewBox` tells SVG which area to show. Our unit stays one millimetre,
    // and the browser scales the picture to fit the page.
    let view_box = format!(
        "{} {} {} {}",
        bounds.x - margin,
        bounds.y - margin,
        bounds.length + 2.0 * margin,
        bounds.width + 2.0 * margin,
    );

    // Whole panels are drawn first in red. The pieces on top hide the used part,
    // so only the offcuts stay red. Colours are defined in `style.css`.
    let whole_panels = panels
        .iter()
        .map(|placed| rectangle(placed.panel, "offcut"))
        .collect_view();
    let pieces = panels
        .iter()
        .map(|placed| rectangle(placed.piece, "piece"))
        .collect_view();

    view! {
        <svg class="preview" viewBox=view_box role="img" aria-label="Floor layout">
            {whole_panels}
            {pieces}
            {rectangle(outline, "wall")}
        </svg>
    }
}

/// One SVG rectangle with a CSS class.
fn rectangle(rect: Rect, class: &'static str) -> impl IntoView {
    view! { <rect class=class x=rect.x y=rect.y width=rect.length height=rect.width /> }
}

/// The smallest rectangle that contains both rectangles.
fn enclose(a: Rect, b: Rect) -> Rect {
    let x = a.x.min(b.x);
    let y = a.y.min(b.y);
    Rect {
        x,
        y,
        length: a.right().max(b.right()) - x,
        width: a.bottom().max(b.bottom()) - y,
    }
}
