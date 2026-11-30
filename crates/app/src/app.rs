//! The root of the user interface.

use leptos::prelude::*;

/// The planned steps of the app, in the order the user goes through them.
const STEPS: [&str; 6] = [
    "Plan", "Material", "Pattern", "Existing", "Target", "Results",
];

/// The whole page.
///
/// A Leptos "component" is a function that returns a piece of the page. The
/// `view!` macro lets us write HTML-like markup inside Rust.
#[component]
pub fn App() -> impl IntoView {
    view! {
        <header>
            <h1>"Floor Panels Calculator"</h1>
            <p>"Work out how many click panels your floor needs."</p>
        </header>
        <main>
            <ol class="steps">
                // Turn each step name into a list item.
                {STEPS.map(|step| view! { <li>{step}</li> })}
            </ol>
            <p>"The app is under construction. None of these steps work yet."</p>
        </main>
    }
}

// Tests are in `app/tests.rs`.
#[cfg(test)]
mod tests;
