//! The second screen: the rules on the left, the results on the right.

use floor_core::{Estimate, Plan, Warning, estimate};
use leptos::prelude::*;

use crate::calculation::{CURRENCIES, FormValues};
use crate::field::Field;
use crate::plan_editor::ViewBox;
use crate::preview::{FIT_SPACE, Preview};

/// The rules form fields as signals: values that the page watches and updates.
#[derive(Clone, Copy)]
pub struct Form {
    wall_gap: RwSignal<String>,
    spare_percent: RwSignal<String>,
    min_piece: RwSignal<String>,
    min_row_width: RwSignal<String>,
    currency: RwSignal<String>,
}

impl Form {
    pub fn new(values: FormValues) -> Self {
        Self {
            wall_gap: RwSignal::new(values.wall_gap),
            spare_percent: RwSignal::new(values.spare_percent),
            min_piece: RwSignal::new(values.min_piece),
            min_row_width: RwSignal::new(values.min_row_width),
            currency: RwSignal::new(values.currency),
        }
    }

    /// Everything currently typed.
    pub fn values(self) -> FormValues {
        FormValues {
            wall_gap: self.wall_gap.get(),
            spare_percent: self.spare_percent.get(),
            min_piece: self.min_piece.get(),
            min_row_width: self.min_row_width.get(),
            currency: self.currency.get(),
        }
    }

    /// Fills all fields, for example after opening a project.
    pub fn set(self, values: FormValues) {
        self.wall_gap.set(values.wall_gap);
        self.spare_percent.set(values.spare_percent);
        self.min_piece.set(values.min_piece);
        self.min_row_width.set(values.min_row_width);
        self.currency.set(values.currency);
    }
}

/// The whole screen. Nothing is calculated while it is hidden.
#[component]
pub fn Panels(form: Form, plan: Memo<Plan>, visible: Signal<bool>) -> impl IntoView {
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

    // Kept here, so that the list stays open and the picture stays where the user
    // put it while the results are redrawn.
    let warnings_open = RwSignal::new(false);
    let view_box = RwSignal::new(ViewBox::default());
    // Whether the picture shows the whole plan. Every visit starts with that.
    let fitted = RwSignal::new(false);
    Effect::new(move |_| {
        if !visible.get() {
            fitted.set(false);
        }
    });

    view! {
        <div class="columns">
            <SettingsForm form />
            <section class="stage" aria-live="polite">
                {move || match result.get() {
                    // `into_any` gives all branches the same type.
                    Some(Ok(estimate)) => {
                        // Reading these here redraws the results when only the
                        // currency or a door changes.
                        let currency = form.currency.get();
                        view! {
                            <Results
                                estimate
                                plan=plan.get()
                                currency
                                warnings_open
                                view_box
                                fitted
                            />
                        }
                            .into_any()
                    }
                    Some(Err(message)) => {
                        view! { <p class="error card message-card">{message}</p> }.into_any()
                    }
                    None => ().into_any(),
                }}
            </section>
        </div>
    }
}

#[component]
fn SettingsForm(form: Form) -> impl IntoView {
    view! {
        <form on:submit=|event| event.prevent_default()>
            <p class="hint">
                "The panels, pattern and price belong to each floor. Select a floor on the "
                "floor plan to change them. These rules are the same for all floors."
            </p>
            <fieldset>
                <legend>"Rules"</legend>
                <Field label="Wall gap" value=form.wall_gap unit="mm" />
                <Field label="Spare" value=form.spare_percent unit="%" />
                <Field label="Minimum end piece" value=form.min_piece unit="mm" />
                <Field label="Minimum row width" value=form.min_row_width unit="mm" />
            </fieldset>
            <fieldset>
                <legend>"Prices"</legend>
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
                <small>"Amounts are never converted. Prices are set per floor."</small>
            </fieldset>
        </form>
    }
}

/// Totals, floors, warnings and the drawing.
#[component]
fn Results(
    estimate: Estimate,
    plan: Plan,
    currency: String,
    warnings_open: RwSignal<bool>,
    view_box: RwSignal<ViewBox>,
    fitted: RwSignal<bool>,
) -> impl IntoView {
    let cost = estimate.cost.map(|cost| {
        view! {
            <div>
                <dt>"Price"</dt>
                <dd>{format!("{cost:.2} {currency}")}</dd>
            </div>
        }
    });

    let floor_rows = estimate
        .floors
        .iter()
        .map(|floor| {
            view! {
                <tr>
                    <td>{floor.name.clone()}</td>
                    <td>{format!("{:.2} m²", floor.area_m2)}</td>
                    <td>{floor.layout.panels.len()}</td>
                </tr>
            }
        })
        .collect_view();
    let product_rows = estimate
        .products
        .iter()
        .map(|product| {
            let names: Vec<&str> = product
                .floors
                .iter()
                .map(|&i| estimate.floors[i].name.as_str())
                .collect();
            let price = product
                .cost
                .map_or_else(String::new, |cost| format!("{cost:.2} {currency}"));
            view! {
                <tr>
                    <td>
                        {format!(
                            "{} × {} mm, {} per pack",
                            product.product.length_mm,
                            product.product.width_mm,
                            product.product.panels_per_pack,
                        )}
                    </td>
                    <td>{names.join(", ")}</td>
                    <td>{product.summary.packs}</td>
                    <td>{price}</td>
                </tr>
            }
        })
        .collect_view();
    let notes = estimate
        .notes
        .iter()
        .map(|note| view! { <li>{note.clone()}</li> })
        .collect_view();

    let warnings: Vec<String> = estimate
        .floors
        .iter()
        .flat_map(|floor| {
            floor
                .warnings
                .iter()
                .map(|&warning| describe(&floor.name, warning))
        })
        .collect();

    let (panels, cut, spare, packs) = (
        estimate.panels,
        estimate.cut_panels,
        estimate.spare_panels,
        estimate.packs,
    );
    let areas = format!(
        "Floor {:.2} m², bought {:.2} m².",
        estimate.floor_area_m2, estimate.bought_area_m2,
    );

    let zoom = move |factor: f64| view_box.update(|v| v.zoom(factor, v.centre()));
    let outline = plan.outline().to_vec();
    let fit = move |_| {
        let aspect = view_box.with_untracked(|v| v.aspect);
        view_box.set(ViewBox::fit_with_space(&outline, aspect, FIT_SPACE));
    };

    // The picture fills the screen. The numbers float over it, so the plan can be
    // as large as possible and stays in the middle.
    view! {
        <Preview estimate plan view_box fitted />
        <div class="overlay">
            <div class="card totals-card">
                <dl class="totals">
                    <div>
                        <dt>"Packs to buy"</dt>
                        <dd>{packs}</dd>
                    </div>
                    {cost}
                    <div>
                        <dt>"Panels"</dt>
                        <dd>{panels}</dd>
                    </div>
                    <div>
                        <dt>"Cut"</dt>
                        <dd>{cut}</dd>
                    </div>
                    <div>
                        <dt>"Spare"</dt>
                        <dd>{spare}</dd>
                    </div>
                </dl>
                <p>{areas}</p>
            </div>
            <div class="controls">
                <Warnings warnings open=warnings_open />
                <button type="button" on:click=move |_| zoom(0.8)>"Zoom in"</button>
                <button type="button" on:click=move |_| zoom(1.25)>"Zoom out"</button>
                <button type="button" on:click=fit>"Show all"</button>
            </div>
            <div class="card regions-card">
                <table>
                    <thead>
                        <tr>
                            <th>"Floor"</th>
                            <th>"Area"</th>
                            <th>"Panels"</th>
                        </tr>
                    </thead>
                    <tbody>{floor_rows}</tbody>
                </table>
                <table>
                    <thead>
                        <tr>
                            <th>"Product"</th>
                            <th>"Floors"</th>
                            <th>"Packs"</th>
                            <th>"Price"</th>
                        </tr>
                    </thead>
                    <tbody>{product_rows}</tbody>
                </table>
                <ul class="notes">{notes}</ul>
                <small>"Offcuts are not reused yet."</small>
            </div>
        </div>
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
fn describe(floor: &str, warning: Warning) -> String {
    match warning {
        Warning::ShortPiece { row, length_mm } => format!(
            "{floor}, row {}: a piece is only {length_mm:.0} mm long.",
            row + 1
        ),
        Warning::NarrowRow { row, width_mm } => format!(
            "{floor}, row {}: a piece is only {width_mm:.0} mm wide.",
            row + 1
        ),
    }
}
