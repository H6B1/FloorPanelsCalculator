//! The zoom buttons in the bottom right corner of a drawing: plus, minus and a
//! focus button that shows everything.

use leptos::prelude::*;

/// Three buttons. `focus` is called to show the whole plan.
#[component]
pub fn ZoomButtons(
    /// Called with the factor to zoom by: below 1 zooms in.
    zoom: Callback<f64>,
    /// Called to show the whole plan.
    focus: Callback<()>,
) -> impl IntoView {
    view! {
        <div class="zoom-buttons">
            <button type="button" aria-label="Zoom in" title="Zoom in" on:click=move |_| zoom.run(0.8)>
                "+"
            </button>
            <button
                type="button"
                aria-label="Zoom out"
                title="Zoom out"
                on:click=move |_| zoom.run(1.25)
            >
                "−"
            </button>
            <button
                type="button"
                aria-label="Show everything"
                title="Show everything"
                on:click=move |_| focus.run(())
            >
                "⌖"
            </button>
        </div>
    }
}
