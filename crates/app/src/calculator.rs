//! The rectangle calculator: panels and packs for one rectangular room.

use floor_core::Warning;
use leptos::prelude::*;

use crate::calculation::{Calculation, FormValues, OffsetMode, calculate};
use crate::field::Field;
use crate::preview::Preview;

/// How many warnings are listed before the rest are only counted.
const SHOWN_WARNINGS: usize = 5;

/// The form on the left, results on the right.
#[component]
pub fn Calculator() -> impl IntoView {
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
    let offset_mode = RwSignal::new(start.offset_mode);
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
            offset_mode: offset_mode.get(),
            spare_percent: spare_percent.get(),
            min_piece: min_piece.get(),
            min_row_width: min_row_width.get(),
        })
    });

    view! {
        <p>
            "One rectangular room, rows of panels, no offcut reuse. "
            "It does not use the floor plan yet."
        </p>
        <div class="columns">
            <form on:submit=|event| event.prevent_default()>
                <fieldset>
                    <legend>"Room"</legend>
                    <Field label="Length (left to right)" value=room_length unit="mm" />
                    <Field label="Width (top to bottom)" value=room_width unit="mm" />
                    <Field label="Wall gap" value=wall_gap unit="mm" />
                </fieldset>
                <fieldset>
                    <legend>"Panel"</legend>
                    <Field label="Length" value=panel_length unit="mm" />
                    <Field label="Width" value=panel_width unit="mm" />
                    <Field label="Panels per pack" value=panels_per_pack unit="" />
                </fieldset>
                <fieldset>
                    <legend>"Pattern"</legend>
                    <OffsetModeChoice mode=offset_mode />
                    <Field label="Row offsets" value=row_offsets unit="mm" />
                    <small>
                        "One number per row, separated by spaces. The first is measured from "
                        "the left wall. After the last row the list repeats."
                    </small>
                    // The calculated positions, to check what the numbers mean.
                    {move || {
                        result
                            .get()
                            .ok()
                            .map(|calculation| {
                                view! { <p class="joints">{joints(&calculation)}</p> }
                            })
                    }}
                </fieldset>
                <fieldset>
                    <legend>"Rules"</legend>
                    <Field label="Spare" value=spare_percent unit="%" />
                    <Field label="Minimum end piece" value=min_piece unit="mm" />
                    <Field label="Minimum row width" value=min_row_width unit="mm" />
                </fieldset>
            </form>
            <section aria-live="polite">
                {move || match result.get() {
                    // `into_any` gives both branches the same type.
                    Ok(calculation) => view! { <Results calculation /> }.into_any(),
                    Err(message) => view! { <p class="error">{message}</p> }.into_any(),
                }}
            </section>
        </div>
    }
}

/// Radio buttons that choose how the row offsets are read.
#[component]
fn OffsetModeChoice(mode: RwSignal<OffsetMode>) -> impl IntoView {
    let choice = |value: OffsetMode, text: &'static str| {
        view! {
            <label class="choice">
                <input
                    type="radio"
                    name="offset-mode"
                    prop:checked=move || mode.get() == value
                    on:change=move |_| mode.set(value)
                />
                <span>{text}</span>
            </label>
        }
    };

    view! {
        <div role="radiogroup" aria-label="Offsets are measured from">
            {choice(OffsetMode::FromPreviousRow, "From the previous row")}
            {choice(OffsetMode::FromFirstRow, "From the first row")}
        </div>
    }
}

/// The joint position of each row in one repeat, as a sentence.
fn joints(calculation: &Calculation) -> String {
    let positions: Vec<String> = calculation
        .pattern
        .positions_mm()
        .iter()
        .map(|position| position.to_string())
        .collect();
    format!("Joints by row: {} mm.", positions.join(", "))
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
