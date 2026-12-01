//! An input used by several screens.

use leptos::prelude::*;

/// A labelled input with its unit, connected to a signal in both directions.
#[component]
pub fn Field(label: &'static str, value: RwSignal<String>, unit: &'static str) -> impl IntoView {
    view! {
        <label>
            <span>{label}</span>
            <input type="text" inputmode="decimal" bind:value=value />
            <span class="unit">{unit}</span>
        </label>
    }
}
