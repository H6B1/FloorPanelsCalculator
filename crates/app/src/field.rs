//! An input used by several screens.

use leptos::prelude::*;

use crate::calculation::number;
use crate::preferences::prefs;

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

/// A labelled input for a length. The signal holds the length in **millimetres**,
/// as text; the field shows and accepts it in the unit the person chose. Changes
/// apply when the field is left or Enter is pressed.
#[component]
pub fn LengthField(label: &'static str, value: RwSignal<String>) -> impl IntoView {
    let units = prefs().units;
    // What the field shows: the stored millimetres in the chosen unit. Text that
    // is not a number is shown as it is, so that the person can correct it.
    let shown = move || {
        let units = units.get();
        value
            .get()
            .trim()
            .parse::<f64>()
            .map_or_else(|_| value.get(), |mm| units.field(mm))
    };

    view! {
        <label>
            <span>{label}</span>
            <input
                type="text"
                inputmode="decimal"
                prop:value=shown
                on:change=move |event| {
                    let text = event_target_value(&event);
                    let units = units.get_untracked();
                    // The stored text is in millimetres, whatever is shown.
                    let stored = match number(label, &text) {
                        Ok(typed) => units.to_mm(typed).to_string(),
                        // Kept as typed. The tool or the calculation names the problem.
                        Err(_) => text,
                    };
                    value.set(stored);
                }
            />
            <span class="unit">{move || units.get().label()}</span>
        </label>
    }
}
