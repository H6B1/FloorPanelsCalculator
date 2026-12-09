//! The settings dropdown: choices of the person using the program. They are kept in
//! the browser and are not part of a project.

use leptos::prelude::*;

use crate::preferences::{CURRENCIES, prefs};
use crate::units::Units;

/// The contents of the settings dropdown (the gear): units and currency.
#[component]
pub fn SettingsPanel() -> impl IntoView {
    let prefs = prefs();

    view! {
        <label>
            <span>"Units of length"</span>
            <select on:change=move |event| {
                prefs.units.set(Units::from_label(&event_target_value(&event)));
            }>
                {Units::ALL
                    .map(|unit| {
                        view! {
                            <option value=unit.label() prop:selected=move || prefs.units.get() == unit>
                                {unit.name()}
                            </option>
                        }
                    })}
            </select>
        </label>
        <small>
            "Changes what is shown and typed. Areas stay in m²."
        </small>
        <label>
            <span>"Currency"</span>
            <select on:change=move |event| prefs.currency.set(event_target_value(&event))>
                {CURRENCIES
                    .map(|code| {
                        view! {
                            <option value=code prop:selected=move || prefs.currency.get() == code>
                                {code}
                            </option>
                        }
                    })}
            </select>
        </label>
        <small>
            "Shown next to prices. Amounts are not converted."
        </small>
        <small>"Kept in this browser."</small>
    }
}
