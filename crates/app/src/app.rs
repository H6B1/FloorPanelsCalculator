//! The root of the user interface: the form on the left, results on the right.

use floor_core::Warning;
use leptos::prelude::*;

use crate::calculation::{Calculation, FormValues, calculate};
use crate::preview::Preview;

/// How many warnings are listed before the rest are only counted.
const SHOWN_WARNINGS: usize = 5;

/// The whole page.
///
/// A Leptos "component" is a function that returns a piece of the page. The
/// `view!` macro lets us write HTML-like markup inside Rust.
#[component]
pub fn App() -> impl IntoView {
    // A "signal" is a value that the page watches: when it changes, everything
    // that reads it updates. There is one for each input field.
    let start = FormValues::default();
    let room_length = RwSignal::new(start.room_length);
    let room_width = RwSignal::new(start.room_width);
    let wall_gap = RwSignal::new(start.wall_gap);
    let panel_length = RwSignal::new(start.panel_length);
    let panel_width = RwSignal::new(start.panel_width);
    let panels_per_pack = RwSignal::new(start.panels_per_pack);
    let row_offsets = RwSignal::new(start.row_offsets);
    let spare_percent = RwSignal::new(start.spare_percent);
    let min_piece = RwSignal::new(start.min_piece);
    let min_row_width = RwSignal::new(start.min_row_width);

    // A "memo" is calculated from signals, again whenever one of them changes.
    let result = Memo::new(move |_| {
        calculate(&FormValues {
            room_length: room_length.get(),
            room_width: room_width.get(),
            wall_gap: wall_gap.get(),
            panel_length: panel_length.get(),
            panel_width: panel_width.get(),
            panels_per_pack: panels_per_pack.get(),
            row_offsets: row_offsets.get(),
            spare_percent: spare_percent.get(),
            min_piece: min_piece.get(),
            min_row_width: min_row_width.get(),
        })
    });

    view! {
        <header>
            <h1>"Floor Panels Calculator"</h1>
            <p>
                "Early preview: one rectangular room, rows of panels, no offcut reuse. "
                "All sizes are in millimetres."
            </p>
        </header>
        <main>
            <form on:submit=|event| event.prevent_default()>
                <fieldset>
                    <legend>"Room"</legend>
                    <Field label="Length (left to right)" value=room_length />
                    <Field label="Width (top to bottom)" value=room_width />
                    <Field label="Wall gap" value=wall_gap />
                </fieldset>
                <fieldset>
                    <legend>"Panel"</legend>
                    <Field label="Length" value=panel_length />
                    <Field label="Width" value=panel_width />
                    <Field label="Panels per pack" value=panels_per_pack />
                </fieldset>
                <fieldset>
                    <legend>"Pattern"</legend>
                    <Field label="Row offsets" value=row_offsets />
                    <small>
                        "Where the joints of each row are, separated by spaces. The list repeats."
                    </small>
                </fieldset>
                <fieldset>
                    <legend>"Rules"</legend>
                    <Field label="Spare (%)" value=spare_percent />
                    <Field label="Minimum end piece" value=min_piece />
                    <Field label="Minimum row width" value=min_row_width />
                </fieldset>
            </form>
            <section aria-live="polite">
                {move || match result.get() {
                    // `into_any` gives both branches the same type.
                    Ok(calculation) => view! { <Results calculation /> }.into_any(),
                    Err(message) => view! { <p class="error">{message}</p> }.into_any(),
                }}
            </section>
        </main>
    }
}

/// A labelled input, connected to a signal in both directions.
#[component]
fn Field(label: &'static str, value: RwSignal<String>) -> impl IntoView {
    view! {
        <label>
            <span>{label}</span>
            <input type="text" inputmode="decimal" bind:value=value />
        </label>
    }
}

/// Totals, warnings and the drawing.
#[component]
fn Results(calculation: Calculation) -> impl IntoView {
    let summary = calculation.summary;
    let pack_area = calculation.panel.pack_area_m2();
    let hidden = calculation.warnings.len().saturating_sub(SHOWN_WARNINGS);
    let warnings = calculation
        .warnings
        .iter()
        .take(SHOWN_WARNINGS)
        .map(|warning| view! { <li>{describe(*warning)}</li> })
        .collect_view();

    view! {
        <dl class="totals">
            <div>
                <dt>"Packs to buy"</dt>
                <dd>{summary.packs}</dd>
            </div>
            <div>
                <dt>"Panels on the floor"</dt>
                <dd>{summary.panels}</dd>
            </div>
            <div>
                <dt>"of them cut"</dt>
                <dd>{summary.cut_panels}</dd>
            </div>
            <div>
                <dt>"Spare panels"</dt>
                <dd>{summary.spare_panels}</dd>
            </div>
        </dl>
        <p>
            {format!(
                "Floor: {:.2} m². Bought: {:.2} m² ({pack_area:.2} m² per pack).",
                summary.floor_area_m2,
                summary.bought_area_m2,
            )}
        </p>
        <ul class="warnings">
            {warnings}
            {(hidden > 0).then(|| view! { <li>{format!("More warnings not shown: {hidden}")}</li> })}
        </ul>
        <Preview calculation />
    }
}

/// A warning as a sentence. Rows are counted from 1 for people.
fn describe(warning: Warning) -> String {
    match warning {
        Warning::ShortPiece { row, length_mm } => {
            format!("Row {}: a piece is only {length_mm:.0} mm long.", row + 1)
        }
        Warning::NarrowRow { row, width_mm } => {
            format!("Row {}: the row is only {width_mm:.0} mm wide.", row + 1)
        }
    }
}
