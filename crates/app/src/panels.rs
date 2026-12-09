//! The summary tab: totals, tables, the picture of the result with a before/after
//! comparison, and the files to take away. The rules form is on the new floor tab.

use floor_core::{
    CutPanel, Estimate, ExistingLayout, Plan, Project, Warning, estimate, lay_existing, regions,
};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

use crate::calculation::FormValues;
use crate::field::{Field, LengthField};
use crate::plan_editor::ViewBox;
use crate::preferences::prefs;
use crate::preview::{FIT_SPACE, Preview, ViewMode};
use crate::report::{ExportDialog, Report, ReportOptions};
use crate::units::Units;
use crate::zoom_buttons::ZoomButtons;

/// The rules form fields as signals: values that the page watches and updates.
#[derive(Clone, Copy)]
pub struct Form {
    wall_gap: RwSignal<String>,
    spare_percent: RwSignal<String>,
    min_piece: RwSignal<String>,
    min_row_width: RwSignal<String>,
    saw_kerf: RwSignal<String>,
}

impl Form {
    pub fn new(values: FormValues) -> Self {
        Self {
            wall_gap: RwSignal::new(values.wall_gap),
            spare_percent: RwSignal::new(values.spare_percent),
            min_piece: RwSignal::new(values.min_piece),
            min_row_width: RwSignal::new(values.min_row_width),
            saw_kerf: RwSignal::new(values.saw_kerf),
        }
    }

    /// Everything currently typed.
    pub fn values(self) -> FormValues {
        FormValues {
            wall_gap: self.wall_gap.get(),
            spare_percent: self.spare_percent.get(),
            min_piece: self.min_piece.get(),
            min_row_width: self.min_row_width.get(),
            saw_kerf: self.saw_kerf.get(),
        }
    }

    /// Fills all fields, for example after opening a project.
    pub fn set(self, values: FormValues) {
        self.wall_gap.set(values.wall_gap);
        self.spare_percent.set(values.spare_percent);
        self.min_piece.set(values.min_piece);
        self.min_row_width.set(values.min_row_width);
        self.saw_kerf.set(values.saw_kerf);
    }
}

/// The whole screen. Nothing is calculated while it is hidden.
#[component]
pub fn Panels(
    form: Form,
    plan: Memo<Plan>,
    project: Memo<Project>,
    visible: Signal<bool>,
) -> impl IntoView {
    // A "memo" is calculated from signals, again whenever one of them changes.
    let result = Memo::new(move |_| {
        if !visible.get() {
            return None;
        }
        Some(form.values().to_settings().and_then(|settings| {
            plan.with(|plan| {
                let estimate = estimate(plan, &settings).map_err(|error| error.to_string())?;
                // What lies there today, for the "before" picture.
                let before =
                    lay_existing(plan.existing(), &regions(plan), &settings).unwrap_or_default();
                Ok((estimate, before))
            })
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
    let mode = RwSignal::new(ViewMode::After);
    let split = RwSignal::new(0.5);
    // The cut panels that the mouse points at in the list, marked on the picture.
    let highlight = RwSignal::new(Vec::<CutPanel>::new());
    let export_open = RwSignal::new(false);
    let report = RwSignal::new(None::<ReportOptions>);
    let has_before = Signal::derive(move || plan.with(|p| !p.existing().is_empty()));
    // With a floor that is laid today the comparison bar is always there; without
    // one there is nothing to compare with.
    Effect::new(move |_| {
        mode.set(if has_before.get() {
            ViewMode::Compare
        } else {
            ViewMode::After
        });
    });

    view! {
        <div class="columns">
            <section class="stage" aria-live="polite">
                {move || match result.get() {
                    // `into_any` gives all branches the same type.
                    Some(Ok((estimate, before))) => {
                        // Reading these here redraws the results when only the
                        // currency, the unit or a door changes.
                        let currency = prefs().currency.get();
                        let units = prefs().units.get();
                        view! {
                            <Results
                                estimate
                                before
                                plan=plan.get()
                                currency
                                units
                                warnings_open
                                view_box
                                fitted
                                mode
                                split
                                export_open
                                report
                                highlight
                            />
                        }
                            .into_any()
                    }
                    Some(Err(message)) => {
                        view! { <p class="error card message-card">{message}</p> }.into_any()
                    }
                    None => ().into_any(),
                }}
                <ExportDialog open=export_open project has_before report />
            </section>
        </div>
    }
}

/// The five rules that apply to every floor.
#[component]
pub fn RulesForm(form: Form) -> impl IntoView {
    view! {
        <form on:submit=|event| event.prevent_default()>
            <fieldset>
                <legend>"Rules for all floors"</legend>
                <LengthField label="Wall gap" value=form.wall_gap />
                <Field label="Spare" value=form.spare_percent unit="%" />
                <LengthField label="Minimum end piece" value=form.min_piece />
                <LengthField label="Minimum row width" value=form.min_row_width />
                <LengthField label="Saw cut width" value=form.saw_kerf />
                <small>
                    "The panels, pattern and price belong to each floor: select a floor in the "
                    "list. Units and currency are in the settings (the gear)."
                </small>
            </fieldset>
        </form>
    }
}

/// Totals, the cut list, warnings and the drawing.
#[component]
fn Results(
    estimate: Estimate,
    before: Vec<ExistingLayout>,
    plan: Plan,
    currency: String,
    units: Units,
    warnings_open: RwSignal<bool>,
    view_box: RwSignal<ViewBox>,
    fitted: RwSignal<bool>,
    mode: RwSignal<ViewMode>,
    split: RwSignal<f64>,
    export_open: RwSignal<bool>,
    report: RwSignal<Option<ReportOptions>>,
    highlight: RwSignal<Vec<CutPanel>>,
) -> impl IntoView {
    let money = |value: Option<f64>| {
        value.map_or_else(|| String::from("–"), |v| format!("{v:.2} {currency}"))
    };

    // The warnings popup also carries the notes of the calculation.
    let mut warnings: Vec<String> = estimate
        .floors
        .iter()
        .flat_map(|floor| {
            floor
                .warnings
                .iter()
                .map(|&warning| describe(&floor.name, warning, units))
        })
        .collect();
    warnings.extend(estimate.notes.iter().cloned());

    // Both boxes have the same rows: packs and price, panels and area by kind,
    // bought area, spares and cuts. Without existing floors only one box is shown.
    let totals = estimate.use_totals();
    let cut_new = estimate
        .floors
        .iter()
        .flat_map(|floor| floor.layout.panels.iter().zip(&floor.uses))
        .filter(|(panel, used)| panel.is_cut() && **used != floor_core::PanelUse::Kept)
        .count();
    let with_reuse = estimate.reuse.as_ref().map(|reuse| {
        totals_card(
            "With reusing today's floor",
            reuse.packs,
            money(reuse.cost),
            vec![
                ("kept", "Stay in place", totals.kept),
                ("reused", "Reused", totals.reused),
                ("buy", "New", totals.new),
            ],
            reuse.bought_area_m2,
            reuse.spare_panels,
            cut_new,
        )
    });
    let reuse_used = with_reuse.is_some();
    let all = floor_core::UseShare {
        panels: estimate.panels,
        area_m2: estimate.floor_area_m2,
    };
    let without_reuse = totals_card(
        if reuse_used {
            "Without reusing"
        } else {
            "New floor"
        },
        estimate.packs,
        money(estimate.cost),
        vec![("buy", "New", all)],
        estimate.bought_area_m2,
        estimate.spare_panels,
        estimate.cut_panels,
    );

    // The cut list: the whole card folds, and each size unfolds into its panels.
    // Pointing at a size or a panel marks it on the picture.
    let groups = estimate.cut_groups();
    let piece_total: usize = groups.iter().map(|g| g.item.count).sum();
    let cuts = (!groups.is_empty()).then(|| {
        let rows = groups
            .iter()
            .map(|group| {
                let all = group.panels.clone();
                let items = group
                    .panels
                    .iter()
                    .map(|&origin| {
                        let floor = &estimate.floors[origin.floor];
                        let placed = &floor.layout.panels[origin.panel];
                        let text = format!(
                            "{}, row {}, panel {}",
                            floor.name,
                            placed.row + 1,
                            placed.column
                        );
                        view! {
                            <li
                                on:mouseenter=move |_| highlight.set(vec![origin])
                                on:mouseleave=move |_| highlight.set(Vec::new())
                            >
                                {text}
                            </li>
                        }
                    })
                    .collect_view();
                let size = format!(
                    "{} × {} × {}",
                    group.item.count,
                    units.field(group.item.length_mm),
                    units.short(group.item.width_mm)
                );
                view! {
                    <details class="cut-group">
                        <summary
                            on:mouseenter=move |_| highlight.set(all.clone())
                            on:mouseleave=move |_| highlight.set(Vec::new())
                        >
                            {size}
                        </summary>
                        <ul>{items}</ul>
                    </details>
                }
            })
            .collect_view();
        view! {
            <details class="card cuts-card" open>
                <summary>{format!("Cuts: {piece_total} pieces, {} sizes", groups.len())}</summary>
                {rows}
            </details>
        }
    });

    let zoom = move |factor: f64| view_box.update(|v| v.zoom(factor, v.centre()));
    let outline = plan.outline().to_vec();
    let fit = move |()| {
        let aspect = view_box.with_untracked(|v| v.aspect);
        view_box.set(ViewBox::fit_with_space(&outline, aspect, FIT_SPACE));
    };

    // The picture fills the screen. The numbers float over it, so the plan can be
    // as large as possible and stays in the middle.
    view! {
        <Preview
            estimate=estimate.clone()
            plan=plan.clone()
            before=before.clone()
            view_box
            fitted
            mode
            split
            highlight
        />
        {move || {
            report
                .get()
                .map(|options| {
                    view! {
                        <Report
                            options
                            estimate=estimate.clone()
                            before=before.clone()
                            plan=plan.clone()
                            currency=currency.clone()
                            units
                        />
                    }
                })
        }}
        // The bar divides today (left) from the plan (right). Drag it by its handle.
        <div
            class="compare-line"
            hidden=move || mode.get() != ViewMode::Compare
            style:left=move || format!("{}%", split.get() * 100.0)
            title="Drag to compare today (left) with the plan (right)"
            on:pointerdown=move |event| {
                let Some(bar) = event
                    .current_target()
                    .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                else {
                    return;
                };
                let _ = bar.set_pointer_capture(event.pointer_id());
                event.prevent_default();
            }
            on:pointermove=move |event| {
                let Some(bar) = event
                    .current_target()
                    .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                else {
                    return;
                };
                if !bar.has_pointer_capture(event.pointer_id()) {
                    return;
                }
                if let Some(stage) = bar.parent_element() {
                    let rect = stage.get_bounding_client_rect();
                    if rect.width() > 0.0 {
                        let at = (f64::from(event.client_x()) - rect.left()) / rect.width();
                        split.set(at.clamp(0.0, 1.0));
                    }
                }
            }
        >
            <span class="grip" aria-hidden="true">"⇔"</span>
        </div>
        <div class="overlay">
            <div class="cards">{with_reuse}{without_reuse}{cuts}</div>
            <div class="controls">
                <button type="button" on:click=move |_| export_open.set(true)>"Summary files…"</button>
                <Warnings warnings open=warnings_open />
            </div>
            <ZoomButtons zoom=Callback::new(zoom) focus=Callback::new(fit) />
        </div>
    }
}

/// One box of the summary: packs and price, panels and area by kind, bought area,
/// spares and cuts.
fn totals_card(
    title: &'static str,
    packs: usize,
    price: String,
    shares: Vec<(&'static str, &'static str, floor_core::UseShare)>,
    bought_m2: f64,
    spare: usize,
    cut: usize,
) -> impl IntoView {
    let rows = shares
        .into_iter()
        .map(|(class, name, share)| {
            view! {
                <tr>
                    <th><i class=class></i>{name}</th>
                    <td>{share.panels}</td>
                    <td>{format!("{:.2} m²", share.area_m2)}</td>
                </tr>
            }
        })
        .collect_view();
    view! {
        <div class="card totals-card">
            <h3>{title}</h3>
            <dl class="totals">
                <div>
                    <dt>"Packs to buy"</dt>
                    <dd>{packs}</dd>
                </div>
                <div>
                    <dt>"Price"</dt>
                    <dd>{price}</dd>
                </div>
            </dl>
            <table class="shares">
                <thead>
                    <tr><th></th><th>"Panels"</th><th>"Area"</th></tr>
                </thead>
                <tbody>{rows}</tbody>
            </table>
            <p>{format!("Bought: {bought_m2:.2} m²")}</p>
            <p>{format!("Spare panels: {spare}. Cut panels: {cut}.")}</p>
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
                    <strong>"⚠ To check"</strong>
                    <ul>{items}</ul>
                </div>
            </div>
        }
    })
}

/// A warning as a sentence. Rows are counted from 1 for people.
fn describe(floor: &str, warning: Warning, units: Units) -> String {
    match warning {
        Warning::ShortPiece { row, length_mm } => format!(
            "{floor}, row {}: a piece is only {} long.",
            row + 1,
            units.short(length_mm)
        ),
        Warning::NarrowRow { row, width_mm } => format!(
            "{floor}, row {}: a piece is only {} wide.",
            row + 1,
            units.short(width_mm)
        ),
    }
}
