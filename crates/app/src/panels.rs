//! The second screen: the product and pattern on the left, results on the right.

use floor_core::{Estimate, Plan, RoomStatus, Warning, estimate};
use leptos::prelude::*;

use crate::calculation::{FormValues, OffsetMode, PriceUnit};
use crate::field::Field;
use crate::plan_editor::{EditorState, status_label};
use crate::preview::Preview;

/// Currencies offered in the list. Amounts are never converted.
const CURRENCIES: [&str; 9] = [
    "EUR", "PLN", "USD", "GBP", "CHF", "CZK", "DKK", "NOK", "SEK",
];

/// The form fields as signals: values that the page watches and updates.
#[derive(Clone, Copy)]
pub struct Form {
    panel_length: RwSignal<String>,
    panel_width: RwSignal<String>,
    panels_per_pack: RwSignal<String>,
    wall_gap: RwSignal<String>,
    row_offsets: RwSignal<String>,
    offset_mode: RwSignal<OffsetMode>,
    row_direction: RwSignal<String>,
    spare_percent: RwSignal<String>,
    min_piece: RwSignal<String>,
    min_row_width: RwSignal<String>,
    price: RwSignal<String>,
    price_per: RwSignal<PriceUnit>,
    currency: RwSignal<String>,
}

impl Form {
    pub fn new(values: FormValues) -> Self {
        Self {
            panel_length: RwSignal::new(values.panel_length),
            panel_width: RwSignal::new(values.panel_width),
            panels_per_pack: RwSignal::new(values.panels_per_pack),
            wall_gap: RwSignal::new(values.wall_gap),
            row_offsets: RwSignal::new(values.row_offsets),
            offset_mode: RwSignal::new(values.offset_mode),
            row_direction: RwSignal::new(values.row_direction),
            spare_percent: RwSignal::new(values.spare_percent),
            min_piece: RwSignal::new(values.min_piece),
            min_row_width: RwSignal::new(values.min_row_width),
            price: RwSignal::new(values.price),
            price_per: RwSignal::new(values.price_per),
            currency: RwSignal::new(values.currency),
        }
    }

    /// Everything currently typed.
    pub fn values(self) -> FormValues {
        FormValues {
            panel_length: self.panel_length.get(),
            panel_width: self.panel_width.get(),
            panels_per_pack: self.panels_per_pack.get(),
            wall_gap: self.wall_gap.get(),
            row_offsets: self.row_offsets.get(),
            offset_mode: self.offset_mode.get(),
            row_direction: self.row_direction.get(),
            spare_percent: self.spare_percent.get(),
            min_piece: self.min_piece.get(),
            min_row_width: self.min_row_width.get(),
            price: self.price.get(),
            price_per: self.price_per.get(),
            currency: self.currency.get(),
        }
    }

    /// Fills all fields, for example after opening a project.
    pub fn set(self, values: FormValues) {
        self.panel_length.set(values.panel_length);
        self.panel_width.set(values.panel_width);
        self.panels_per_pack.set(values.panels_per_pack);
        self.wall_gap.set(values.wall_gap);
        self.row_offsets.set(values.row_offsets);
        self.offset_mode.set(values.offset_mode);
        self.row_direction.set(values.row_direction);
        self.spare_percent.set(values.spare_percent);
        self.min_piece.set(values.min_piece);
        self.min_row_width.set(values.min_row_width);
        self.price.set(values.price);
        self.price_per.set(values.price_per);
        self.currency.set(values.currency);
    }
}

/// The whole screen. Nothing is calculated while it is hidden.
#[component]
pub fn Panels(
    form: Form,
    editor: RwSignal<EditorState>,
    plan: Memo<Plan>,
    visible: Signal<bool>,
) -> impl IntoView {
    // A "memo" is calculated from signals, again whenever one of them changes.
    let result = Memo::new(move |_| {
        if !visible.get() {
            return None;
        }
        Some(form.values().to_settings().and_then(|settings| {
            plan.with(|plan| estimate(plan, &settings))
                .map_err(|error| error.to_string())
        }))
    });

    // Kept here, so that the list stays open while the results are redrawn.
    let warnings_open = RwSignal::new(false);

    view! {
        <div class="columns">
            <SettingsForm form editor plan />
            <section aria-live="polite">
                {move || match result.get() {
                    // `into_any` gives all branches the same type.
                    Some(Ok(estimate)) => {
                        // Reading these here redraws the results when only the
                        // currency or a door changes.
                        let currency = form.currency.get();
                        view! { <Results estimate plan=plan.get() currency warnings_open /> }
                            .into_any()
                    }
                    Some(Err(message)) => view! { <p class="error">{message}</p> }.into_any(),
                    None => ().into_any(),
                }}
            </section>
        </div>
    }
}

#[component]
fn SettingsForm(form: Form, editor: RwSignal<EditorState>, plan: Memo<Plan>) -> impl IntoView {
    // The joint positions that the typed offsets stand for, to check them.
    let joints = move || {
        let settings = form.values().to_settings().ok()?;
        let offsets = &settings.row_offsets_mm;
        let pattern = match settings.offset_mode {
            OffsetMode::FromPreviousRow => floor_core::StraightPattern::from_steps(offsets),
            OffsetMode::FromFirstRow => floor_core::StraightPattern::new(offsets.clone()),
        }
        .ok()?;
        let positions: Vec<String> = pattern
            .positions_mm()
            .iter()
            .map(|position| position.to_string())
            .collect();
        Some(format!("Joints by row: {} mm.", positions.join(", ")))
    };

    view! {
        <form on:submit=|event| event.prevent_default()>
            <fieldset>
                <legend>"Panel"</legend>
                <Field label="Length" value=form.panel_length unit="mm" />
                <Field label="Width" value=form.panel_width unit="mm" />
                <Field label="Panels per pack" value=form.panels_per_pack unit="" />
            </fieldset>
            <fieldset>
                <legend>"Pattern"</legend>
                {choice(form.offset_mode, OffsetMode::FromPreviousRow, "offsets", "From the previous row")}
                {choice(form.offset_mode, OffsetMode::FromFirstRow, "offsets", "From the first row")}
                <Field label="Row offsets" value=form.row_offsets unit="mm" />
                <small>
                    "One number per row, separated by spaces. The first is measured from "
                    "the start of the row. After the last row the list repeats."
                </small>
                <p>{joints}</p>
                <Field label="Row direction" value=form.row_direction unit="°" />
                <small>"0 is left to right, 90 top to bottom."</small>
                <Alignment editor plan />
            </fieldset>
            <fieldset>
                <legend>"Rules"</legend>
                <Field label="Wall gap" value=form.wall_gap unit="mm" />
                <Field label="Spare" value=form.spare_percent unit="%" />
                <Field label="Minimum end piece" value=form.min_piece unit="mm" />
                <Field label="Minimum row width" value=form.min_row_width unit="mm" />
            </fieldset>
            <fieldset>
                <legend>"Price (optional)"</legend>
                <Field label="Price" value=form.price unit="" />
                {choice(form.price_per, PriceUnit::Pack, "price-per", "Per pack")}
                {choice(form.price_per, PriceUnit::SquareMetre, "price-per", "Per m²")}
                <label>
                    <span>"Currency"</span>
                    <select on:change=move |event| form.currency.set(event_target_value(&event))>
                        {CURRENCIES
                            .map(|code| {
                                view! {
                                    <option
                                        value=code
                                        prop:selected=move || form.currency.get() == code
                                    >
                                        {code}
                                    </option>
                                }
                            })}
                    </select>
                </label>
            </fieldset>
        </form>
    }
}

/// Chooses which kept room the pattern continues from.
#[component]
fn Alignment(editor: RwSignal<EditorState>, plan: Memo<Plan>) -> impl IntoView {
    let kept = move || {
        plan.with(|plan| {
            plan.rooms()
                .iter()
                .enumerate()
                .filter(|(_, room)| room.status() == RoomStatus::Keep)
                .map(|(index, room)| (index, room.name().to_string()))
                .collect::<Vec<_>>()
        })
    };

    view! {
        {move || {
            let options = kept();
            if options.is_empty() {
                return view! {
                    <small>
                        "To continue the pattern of an existing floor, set that room to "
                        "\"Keep as it is\" on the floor plan."
                    </small>
                }
                    .into_any();
            }
            let chosen = plan.with(|plan| plan.reference_room());
            view! {
                <label>
                    <span>"Continue the pattern of"</span>
                    <select on:change=move |event| {
                        let reference = event_target_value(&event).parse::<usize>().ok();
                        editor
                            .update(|e| {
                                e.edit(|plan| plan.set_reference_room(reference));
                            });
                    }>
                        <option value="" prop:selected=chosen.is_none()>
                            "No room: each starts in its corner"
                        </option>
                        {options
                            .into_iter()
                            .map(|(index, name)| {
                                view! {
                                    <option
                                        value=index.to_string()
                                        prop:selected=chosen == Some(index)
                                    >
                                        {name}
                                    </option>
                                }
                            })
                            .collect_view()}
                    </select>
                </label>
            }
                .into_any()
        }}
    }
}

/// One radio button of a group called `group`.
fn choice<T>(
    chosen: RwSignal<T>,
    value: T,
    group: &'static str,
    text: &'static str,
) -> impl IntoView
where
    T: Copy + PartialEq + Send + Sync + 'static,
{
    view! {
        <label class="choice">
            <input
                type="radio"
                name=group
                prop:checked=move || chosen.get() == value
                on:change=move |_| chosen.set(value)
            />
            <span>{text}</span>
        </label>
    }
}

/// Totals, rooms, warnings and the drawing.
#[component]
fn Results(
    estimate: Estimate,
    plan: Plan,
    currency: String,
    warnings_open: RwSignal<bool>,
) -> impl IntoView {
    let summary = estimate.summary;
    let pack_area = estimate.panel.pack_area_m2();
    let cost = estimate.cost.map(|cost| {
        view! {
            <div>
                <dt>"Price"</dt>
                <dd>{format!("{cost:.2} {currency}")}</dd>
            </div>
        }
    });

    let rooms = estimate
        .rooms
        .iter()
        .map(|room| {
            let panels = room.target.as_ref().map_or_else(
                || String::from("not counted"),
                |t| t.panels.len().to_string(),
            );
            view! {
                <tr>
                    <td>{room.name.clone()}</td>
                    <td>{status_label(room.status)}</td>
                    <td>{format!("{:.2} m²", room.floor_area_m2)}</td>
                    <td>{panels}</td>
                </tr>
            }
        })
        .collect_view();

    let warnings: Vec<String> = estimate
        .rooms
        .iter()
        .flat_map(|room| {
            room.warnings
                .iter()
                .map(|&warning| describe(&room.name, warning))
        })
        .collect();
    view! {
        <div class="summary">
            <dl class="totals">
            <div>
                <dt>"Packs to buy"</dt>
                <dd>{summary.packs}</dd>
            </div>
            {cost}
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
            <Warnings warnings open=warnings_open />
        </div>
        <p>
            {format!(
                "Floor: {:.2} m². Bought: {:.2} m² ({pack_area:.2} m² per pack).",
                summary.floor_area_m2,
                summary.bought_area_m2,
            )}
        </p>
        <p>
            <small>
                "Offcuts are not reused yet: every cut piece counts as a new panel. "
                "Panels do not run through doors yet: a panel in a doorway is counted in both rooms."
            </small>
        </p>
        <table>
            <thead>
                <tr>
                    <th>"Room"</th>
                    <th>"Floor"</th>
                    <th>"Area"</th>
                    <th>"Panels"</th>
                </tr>
            </thead>
            <tbody>{rooms}</tbody>
        </table>
        <Preview estimate plan />
    }
}

/// A warning sign with the number of warnings. The list appears while the mouse
/// is over it, and a click keeps it open. Nothing is shown without warnings.
#[component]
fn Warnings(warnings: Vec<String>, open: RwSignal<bool>) -> impl IntoView {
    let count = warnings.len();
    let title = if count == 1 { "warning" } else { "warnings" };

    (count > 0).then(|| {
        let items = warnings
            .into_iter()
            .map(|text| view! { <li>{text}</li> })
            .collect_view();
        view! {
            <div class="warnings" class:open=move || open.get()>
                <button
                    type="button"
                    aria-expanded=move || open.get().to_string()
                    aria-label=format!("{count} {title}")
                    on:click=move |_| open.update(|o| *o = !*o)
                >
                    "⚠ "
                    {count}
                </button>
                <div class="popup" role="region" aria-label="Warnings">
                    <strong>"⚠ Pieces to check"</strong>
                    <ul>{items}</ul>
                </div>
            </div>
        }
    })
}

/// A warning as a sentence. Rows are counted from 1 for people.
fn describe(room: &str, warning: Warning) -> String {
    match warning {
        Warning::ShortPiece { row, length_mm } => format!(
            "{room}, row {}: a piece is only {length_mm:.0} mm long.",
            row + 1
        ),
        Warning::NarrowRow { row, width_mm } => format!(
            "{room}, row {}: a piece is only {width_mm:.0} mm wide.",
            row + 1
        ),
    }
}
