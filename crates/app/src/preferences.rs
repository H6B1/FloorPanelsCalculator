//! What the person using the program has chosen: units and currency.
//!
//! These belong to the person and the browser, not to a project, so they are kept
//! on their own and are not saved in project files.

use leptos::prelude::*;

use crate::units::Units;

/// The currencies offered. Amounts are never converted.
pub const CURRENCIES: [&str; 9] = [
    "EUR", "PLN", "USD", "GBP", "CHF", "CZK", "DKK", "NOK", "SEK",
];

/// The choices, as plain values.
#[derive(Debug, Clone, PartialEq)]
pub struct Preferences {
    pub units: Units,
    pub currency: String,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            units: Units::default(),
            currency: String::from("EUR"),
        }
    }
}

impl Preferences {
    /// The text that is stored.
    pub fn to_json(&self) -> String {
        serde_json::json!({
            "units": self.units.label(),
            "currency": self.currency,
        })
        .to_string()
    }

    /// Reads stored text. Anything missing or unknown gets the usual choice, so
    /// that a damaged or older value never gets in the way.
    pub fn from_json(text: &str) -> Self {
        let value: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
        let default = Self::default();
        Self {
            units: value["units"]
                .as_str()
                .map_or(default.units, Units::from_label),
            currency: value["currency"]
                .as_str()
                .filter(|code| CURRENCIES.contains(code))
                .map_or(default.currency, str::to_string),
        }
    }
}

/// The choices as signals that the whole page watches. Shared with every part of
/// the page through Leptos' "context".
#[derive(Clone, Copy)]
pub struct Prefs {
    pub units: RwSignal<Units>,
    pub currency: RwSignal<String>,
}

impl Prefs {
    pub fn new(preferences: Preferences) -> Self {
        Self {
            units: RwSignal::new(preferences.units),
            currency: RwSignal::new(preferences.currency),
        }
    }

    /// The current choices as plain values.
    pub fn values(self) -> Preferences {
        Preferences {
            units: self.units.get(),
            currency: self.currency.get(),
        }
    }
}

/// The preferences of the page. They are provided once, in `App`.
pub fn prefs() -> Prefs {
    expect_context::<Prefs>()
}

// Tests are in `preferences/tests.rs`.
#[cfg(test)]
mod tests;
