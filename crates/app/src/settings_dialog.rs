//! The settings window: choices of the person using the program. They are kept in
//! the browser and are not part of a project.

use leptos::prelude::*;

use crate::preferences::{CURRENCIES, prefs};
use crate::units::Units;

/// A window over the page, opened by the gear button. Clicking outside it or
/// pressing the button closes it.
#[component]
pub fn SettingsDialog(open: RwSignal<bool>) -> impl IntoView {
    let prefs = prefs();

    view! {
        <div class="backdrop" hidden=move || !open.get() on:click=move |_| open.set(false)>
            // Clicks inside the window must not reach the backdrop behind it.
            <div
                class="dialog"
                role="dialog"
                aria-label="Settings"
                on:click=|event| event.stop_propagation()
            >
                <h2>"Settings"</h2>
                <label>
                    <span>"Units of length"</span>
                    <select on:change=move |event| {
                        prefs.units.set(Units::from_label(&event_target_value(&event)));
                    }>
                        {Units::ALL
                            .map(|unit| {
                                view! {
                                    <option
                                        value=unit.label()
                                        prop:selected=move || prefs.units.get() == unit
                                    >
                                        {unit.name()}
                                    </option>
                                }
                            })}
                    </select>
                </label>
                <small>
                    "Only changes what is shown and typed. Plans are kept exactly, and "
                    "areas are always in m²."
                </small>
                <label>
                    <span>"Currency"</span>
                    <select on:change=move |event| prefs.currency.set(event_target_value(&event))>
                        {CURRENCIES
                            .map(|code| {
                                view! {
                                    <option
                                        value=code
                                        prop:selected=move || prefs.currency.get() == code
                                    >
                                        {code}
                                    </option>
                                }
                            })}
                    </select>
                </label>
                <small>
                    "Shown next to prices. Amounts are never converted: type prices in this "
                    "currency."
                </small>
                <p class="hint">"These choices are kept in this browser."</p>
                <div class="buttons">
                    <button type="button" on:click=move |_| open.set(false)>"Close"</button>
                </div>
            </div>
        </div>
    }
}
