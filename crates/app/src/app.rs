//! The root of the user interface: the title and the two screens.

use leptos::prelude::*;

use crate::calculator::Calculator;
use crate::plan_editor::PlanEditor;

/// The screens that can be chosen at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    Plan,
    Calculator,
}

/// The whole page.
///
/// A Leptos "component" is a function that returns a piece of the page. The
/// `view!` macro lets us write HTML-like markup inside Rust.
#[component]
pub fn App() -> impl IntoView {
    // A "signal" is a value that the page watches: when it changes, everything
    // that reads it updates.
    let screen = RwSignal::new(Screen::Plan);

    let tab = move |target: Screen, text: &'static str| {
        view! {
            <button
                type="button"
                aria-pressed=move || (screen.get() == target).to_string()
                on:click=move |_| screen.set(target)
            >
                {text}
            </button>
        }
    };

    view! {
        <header>
            <h1>"Floor Panels Calculator"</h1>
            <nav class="toolbar">
                {tab(Screen::Plan, "Floor plan")}
                {tab(Screen::Calculator, "Rectangle calculator")}
            </nav>
        </header>
        // Both screens stay on the page and one is hidden, so that nothing
        // typed or drawn is lost when switching.
        <main>
            <section hidden=move || screen.get() != Screen::Plan>
                <PlanEditor />
            </section>
            <section hidden=move || screen.get() != Screen::Calculator>
                <Calculator />
            </section>
        </main>
    }
}
