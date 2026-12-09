//! Taking the result away: the project as a JSON file, and a printable report
//! that the browser can save as a PDF.
//!
//! The report is an ordinary page section that is only visible when printing
//! (see `@media print` in `style.css`). "Create PDF" shows it, opens the browser's
//! print window, where "Save as PDF" is one of the destinations, and hides it again.

use std::time::Duration;

use floor_core::{Estimate, ExistingLayout, Plan, Project};
use leptos::prelude::*;

use crate::plan_editor::ViewBox;
use crate::preview::{after_layers, before_layers, wall_layers};
use crate::storage;
use crate::units::Units;

/// What goes into the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportOptions {
    /// The floor that is laid today.
    pub before: bool,
    /// The planned floor.
    pub after: bool,
    /// Packs, price, panels and notes.
    pub buying: bool,
    /// The list of pieces to cut.
    pub cuts: bool,
    /// Paper turned sideways.
    pub landscape: bool,
    /// Before and after pictures on one page (only when both are chosen).
    pub one_page: bool,
}

/// The window with the download buttons and the choices for the PDF.
#[component]
pub fn ExportDialog(
    open: RwSignal<bool>,
    project: Memo<Project>,
    /// Whether an existing floor has been described. Without one there is no
    /// "before" picture.
    has_before: Signal<bool>,
    report: RwSignal<Option<ReportOptions>>,
) -> impl IntoView {
    let before = RwSignal::new(true);
    let after = RwSignal::new(true);
    let buying = RwSignal::new(true);
    let cuts = RwSignal::new(false);
    let landscape = RwSignal::new(false);
    let one_page = RwSignal::new(false);
    // Putting the two pictures on one page needs both of them.
    let can_pair = Signal::derive(move || has_before.get() && before.get() && after.get());

    let checkbox = |label: &'static str, value: RwSignal<bool>, enabled: Signal<bool>| {
        view! {
            <label class="choice" class:dimmed=move || !enabled.get()>
                <input
                    type="checkbox"
                    disabled=move || !enabled.get()
                    prop:checked=move || value.get() && enabled.get()
                    on:change=move |event| value.set(event_target_checked(&event))
                />
                <span>{label}</span>
            </label>
        }
    };

    let create = move |_| {
        let options = ReportOptions {
            before: before.get_untracked() && has_before.get_untracked(),
            after: after.get_untracked(),
            buying: buying.get_untracked(),
            cuts: cuts.get_untracked(),
            landscape: landscape.get_untracked(),
            one_page: one_page.get_untracked() && can_pair.get_untracked(),
        };
        report.set(Some(options));
        open.set(false);
        // Gives the browser a moment to draw the report before printing. The print
        // window stops the page until it is closed.
        set_timeout(
            move || {
                let _ = window().print();
                report.set(None);
            },
            Duration::from_millis(300),
        );
    };

    let always = Signal::derive(|| true);
    view! {
        <div class="backdrop" hidden=move || !open.get() on:click=move |_| open.set(false)>
            <div
                class="dialog"
                role="dialog"
                aria-label="Export"
                on:click=|event| event.stop_propagation()
            >
                <h2>"Summary files"</h2>
                <div class="buttons">
                    <a
                        class="button"
                        download="floor-project.json"
                        href=move || project.with(storage::download_url)
                    >
                        "Download project (JSON)"
                    </a>
                </div>
                <small>"The whole project, to open again later or to keep as a backup."</small>
                <h3>"Printable report (PDF)"</h3>
                {checkbox("Before: the floor as it is today", before, has_before)}
                {checkbox("After: the planned floor", after, always)}
                {checkbox("Buying details: packs, price, notes", buying, always)}
                {checkbox("Cut list", cuts, always)}
                {checkbox("Before and after on one page", one_page, can_pair)}
                <div class="choice-row">
                    <span>"Paper"</span>
                    <label class="choice">
                        <input
                            type="radio"
                            name="orientation"
                            prop:checked=move || !landscape.get()
                            on:change=move |_| landscape.set(false)
                        />
                        <span>"Portrait"</span>
                    </label>
                    <label class="choice">
                        <input
                            type="radio"
                            name="orientation"
                            prop:checked=move || landscape.get()
                            on:change=move |_| landscape.set(true)
                        />
                        <span>"Landscape"</span>
                    </label>
                </div>
                <small>
                    "The browser's print window opens. Choose \"Save as PDF\" as the printer."
                </small>
                <div class="buttons">
                    <button type="button" on:click=create>"Create PDF"</button>
                    <button type="button" on:click=move |_| open.set(false)>"Close"</button>
                </div>
            </div>
        </div>
    }
}

/// A picture of the plan that does not move, for the report.
fn picture<L: IntoView + 'static>(plan: &Plan, layers: L) -> impl IntoView + use<L> {
    let view = ViewBox::fit(plan.outline(), 0.7);
    view! {
        <svg
            class="preview report-picture"
            viewBox=format!("{} {} {} {}", view.x, view.y, view.width, view.height())
        >
            {layers}
            {wall_layers(plan)}
        </svg>
    }
}

/// The printable report. Only visible when printing.
#[component]
pub fn Report(
    options: ReportOptions,
    estimate: Estimate,
    before: Vec<ExistingLayout>,
    plan: Plan,
    currency: String,
    units: Units,
) -> impl IntoView {
    let money = |value: Option<f64>| {
        value.map_or_else(|| String::from("–"), |v| format!("{v:.2} {currency}"))
    };

    // Each picture has its legend above it, where it is read first.
    let before_figure = options.before.then(|| {
        view! {
            <figure class="report-figure">
                <h2>"Before: the floor as it is today"</h2>
                <p class="legend">
                    <span><i class="old"></i>"panel laid today"</span>
                    <span><i class="broken"></i>"red with a cross: broken panel"</span>
                </p>
                {picture(&plan, before_layers(&before))}
            </figure>
        }
    });
    let after_figure = options.after.then(|| {
        let reuse = estimate.reuse.is_some();
        view! {
            <figure class="report-figure">
                <h2>"After: the planned floor"</h2>
                <p class="legend">
                    {reuse
                        .then(|| view! {
                            <span><i class="kept"></i>"stays in place"</span>
                            <span><i class="reused"></i>"reused (lifted)"</span>
                        })}
                    <span><i class="buy"></i>"new panel"</span>
                    <span><i class="waste"></i>"offcut"</span>
                </p>
                {picture(&plan, after_layers(&estimate))}
            </figure>
        }
    });
    // One page with both pictures, or a page for each.
    let picture_pages = if options.one_page {
        view! {
            <section class="report-page report-pair">
                {before_figure}
                {after_figure}
            </section>
        }
        .into_any()
    } else {
        view! {
            {before_figure.map(|figure| view! { <section class="report-page">{figure}</section> })}
            {after_figure.map(|figure| view! { <section class="report-page">{figure}</section> })}
        }
        .into_any()
    };
    // The paper shape is set for the whole print.
    let page_rule = format!(
        "@page {{ size: A4 {}; margin: 12mm; }}",
        if options.landscape {
            "landscape"
        } else {
            "portrait"
        }
    );

    let buying_page = options.buying.then(|| {
        let comparison = estimate.reuse.as_ref().map(|reuse| {
            view! {
                <h3>"With and without reusing panels"</h3>
                <table>
                    <thead><tr><th></th><th>"Without reuse"</th><th>"With reuse"</th></tr></thead>
                    <tbody>
                        <tr><th>"Packs to buy"</th><td>{estimate.packs}</td><td>{reuse.packs}</td></tr>
                        <tr><th>"Price"</th><td>{money(estimate.cost)}</td><td>{money(reuse.cost)}</td></tr>
                        <tr><th>"Panels to buy"</th><td>{estimate.panels}</td><td>{reuse.to_buy}</td></tr>
                        <tr><th>"Stay in place"</th><td>"0"</td><td>{reuse.kept}</td></tr>
                        <tr><th>"Reused"</th><td>"0"</td><td>{reuse.reused}</td></tr>
                        <tr><th>"Spare"</th><td>{estimate.spare_panels}</td><td>{reuse.spare_panels}</td></tr>
                    </tbody>
                </table>
            }
        });
        let floors = estimate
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
        let products = estimate
            .products
            .iter()
            .map(|product| {
                let names: Vec<&str> = product
                    .floors
                    .iter()
                    .map(|&i| estimate.floors[i].name.as_str())
                    .collect();
                view! {
                    <tr>
                        <td>
                            {format!(
                                "{} × {}, {} per pack",
                                units.field(product.product.length_mm),
                                units.short(product.product.width_mm),
                                product.product.panels_per_pack,
                            )}
                        </td>
                        <td>{names.join(", ")}</td>
                        <td>{product.summary.packs}</td>
                        <td>{money(product.cost)}</td>
                    </tr>
                }
            })
            .collect_view();
        let notes = estimate
            .notes
            .iter()
            .map(|note| view! { <li>{note.clone()}</li> })
            .collect_view();
        view! {
            <section class="report-page">
                <h2>"Buying details"</h2>
                <p>
                    {format!(
                        "Floor {:.2} m², bought {:.2} m². Panels {}, cut {}, spare {}, packs {}. Price {}.",
                        estimate.floor_area_m2,
                        estimate.bought_area_m2,
                        estimate.panels,
                        estimate.cut_panels,
                        estimate.spare_panels,
                        estimate.packs,
                        money(estimate.cost),
                    )}
                </p>
                {comparison}
                <h3>"Products"</h3>
                <table>
                    <thead>
                        <tr><th>"Product"</th><th>"Floors"</th><th>"Packs"</th><th>"Price"</th></tr>
                    </thead>
                    <tbody>{products}</tbody>
                </table>
                <h3>"Floors"</h3>
                <table>
                    <thead><tr><th>"Floor"</th><th>"Area"</th><th>"Panels"</th></tr></thead>
                    <tbody>{floors}</tbody>
                </table>
                <ul>{notes}</ul>
            </section>
        }
    });

    let cuts_page = options.cuts.then(|| {
        let rows = estimate
            .cut_list()
            .iter()
            .map(|cut| {
                view! {
                    <tr>
                        <td>{cut.count}</td>
                        <td>{format!("{} × {}", units.field(cut.length_mm), units.short(cut.width_mm))}</td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <section class="report-page">
                <h2>"Cut list"</h2>
                <table>
                    <thead><tr><th>"Pieces"</th><th>"Size"</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </section>
        }
    });

    view! {
        <div class="print-report" class:landscape=options.landscape>
            <style>{page_rule}</style>
            <h1>"Floor plan and panels"</h1>
            {picture_pages}
            {buying_page}
            {cuts_page}
        </div>
    }
}
