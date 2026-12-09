//! The object list: everything on the plan, grouped. Clicking selects.

use floor_core::{OpeningKind, WallRef, regions};
use leptos::prelude::*;

use super::EditorMode;
use super::state::{EditorState, Item};

/// One row of the list.
fn row(
    editor: RwSignal<EditorState>,
    item: Item,
    text: String,
    selected: Option<Item>,
    tint: Option<usize>,
) -> impl IntoView {
    // The colour of the floor, as on the plan, makes floors easy to tell apart.
    let swatch =
        tint.map(|floor| view! { <span class=format!("swatch floor-{}", floor % 6)></span> });
    view! {
        <button
            type="button"
            class="row"
            aria-pressed=(selected == Some(item)).to_string()
            on:click=move |_| editor.update(|e| e.select(Some(item)))
        >
            {swatch}
            {text}
        </button>
    }
}

/// A row with an eye next to it that shows or hides the object on the plan.
fn row_with_eye(
    editor: RwSignal<EditorState>,
    item: Item,
    text: String,
    selected: Option<Item>,
    visible: bool,
    toggle: impl Fn(&mut EditorState) + 'static,
) -> impl IntoView {
    view! {
        <div class="row-line">
            {row(editor, item, text, selected, None)}
            <button
                type="button"
                class="eye"
                class:off=!visible
                aria-pressed=visible.to_string()
                aria-label=if visible { "Hide" } else { "Show" }
                title=if visible { "Hide on the plan" } else { "Show on the plan" }
                on:click=move |_| editor.update(|e| toggle(e))
            >
                "👁"
            </button>
        </div>
    }
}

/// The title of a group. Clicking it folds the group away or brings it back.
fn group_title(open: RwSignal<bool>, title: &'static str, count: usize) -> impl IntoView {
    view! {
        <button
            type="button"
            class="group-title"
            aria-expanded=move || open.get().to_string()
            on:click=move |_| open.update(|o| *o = !*o)
        >
            <span class="arrow">{move || if open.get() { "▾" } else { "▸" }}</span>
            {format!("{title} ({count})")}
        </button>
    }
}

#[component]
pub fn Outliner(editor: RwSignal<EditorState>, mode: EditorMode) -> impl IntoView {
    // Rebuilt when the plan or the selection changes.
    // Visibility is part of the value, so the list is rebuilt when an eye is clicked.
    let shown = Memo::new(move |_| {
        editor.with(|e| {
            (
                e.plan.clone(),
                e.selection,
                e.background.as_ref().map(|b| b.visible),
                e.hidden_openings.clone(),
            )
        })
    });
    // Which groups are open. Kept here, so folding survives the rebuilds above.
    let outline_open = RwSignal::new(true);
    let walls_open = RwSignal::new(true);
    let doors_open = RwSignal::new(true);
    let windows_open = RwSignal::new(true);
    let regions_open = RwSignal::new(true);
    let floors_open = RwSignal::new(true);
    let existing_open = RwSignal::new(true);
    let picture_open = RwSignal::new(true);
    let overview_open = RwSignal::new(true);

    view! {
        <h2>"Objects"</h2>
        {move || {
            let (plan, selected, picture_visible, hidden) = shown.get();
            let has_picture = picture_visible.is_some();
            let picture = (mode == EditorMode::Design && has_picture)
                .then(|| {
                    view! {
                        {group_title(picture_open, "Picture", 1)}
                        <div class="group" hidden=move || !picture_open.get()>
                            {row_with_eye(
                                editor,
                                Item::Background,
                                String::from("Background picture"),
                                selected,
                                picture_visible == Some(true),
                                |e| {
                                    if let Some(b) = &mut e.background {
                                        b.visible = !b.visible;
                                    }
                                },
                            )}
                        </div>
                    }
                });
            if plan.outline().is_empty() {
                return view! {
                    <p class="hint">"Nothing yet. Draw the outline first."</p>
                    {picture}
                }
                    .into_any();
            }
            let corners = (0..plan.outline().len())
                .map(|index| {
                    let text = format!("Corner {}", index + 1);
                    row(editor, Item::Corner(index), text, selected, None)
                })
                .collect_view();
            let walls = plan
                .inner_walls()
                .iter()
                .enumerate()
                .map(|(index, _)| {
                    let text = format!("Wall {}", index + 1);
                    row(editor, Item::Wall(WallRef::Inner(index)), text, selected, None)
                })
                .collect_view();
            let openings = |kind: OpeningKind, title: &'static str| {
                plan.openings()
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.kind == kind)
                    .map(|(index, _)| {
                        let text = format!("{title} {}", index + 1);
                        let visible = !hidden.contains(&index);
                        row_with_eye(
                            editor,
                            Item::Opening(index),
                            text,
                            selected,
                            visible,
                            move |e| e.toggle_opening_hidden(index),
                        )
                    })
                    .collect_view()
            };
            let found = regions(&plan);
            let doors = openings(OpeningKind::Door, "Door");
            let windows = openings(OpeningKind::Window, "Window");
            let areas = found
                .iter()
                .enumerate()
                .map(|(index, region)| {
                    let text = format!("Region {} · {:.2} m²", index + 1, region.area_mm2 / 1e6);
                    let tint = match mode {
                        EditorMode::Existing => plan.existing_covering(region),
                        EditorMode::New => plan.floor_covering(region),
                        EditorMode::Design => None,
                    };
                    row(editor, Item::Region(index), text, selected, tint)
                })
                .collect_view();

            let corner_count = plan.outline().len();
            let wall_count = plan.inner_walls().len();
            let door_count = plan
                .openings()
                .iter()
                .filter(|o| o.kind == OpeningKind::Door)
                .count();
            let window_count = plan.openings().len() - door_count;
            let region_count = found.len();
            let floor_rows = plan
                .floors()
                .iter()
                .enumerate()
                .map(|(index, floor)| {
                    let text = format!("{} · ({})", floor.name, floor.regions.len());
                    row(editor, Item::Floor(index), text, selected, Some(index))
                })
                .collect_view();
            let floor_count = plan.floors().len();
            let existing_rows = plan
                .existing()
                .iter()
                .enumerate()
                .map(|(index, floor)| {
                    let text = format!("{} · ({})", floor.name, floor.regions.len());
                    row(editor, Item::Existing(index), text, selected, None)
                })
                .collect_view();
            let existing_count = plan.existing().len();
            // A summary of each existing floor that cannot be clicked or changed.
            let overview = plan
                .existing()
                .iter()
                .map(|floor| {
                    let product = floor.product;
                    let text = format!(
                        "{} · {} × {} mm · {} region(s) · {} broken",
                        floor.name,
                        product.length_mm,
                        product.width_mm,
                        floor.regions.len(),
                        floor.broken.len(),
                    );
                    view! { <p class="readonly-row">{text}</p> }
                })
                .collect_view();

            // A group's rows are only there while it is open.
            let group = |open: RwSignal<bool>, rows: AnyView| {
                view! { <div class="group" hidden=move || !open.get()>{rows}</div> }
            };

            let design = mode == EditorMode::Design;
            let planned = mode == EditorMode::New;
            let laid = mode == EditorMode::Existing;
            view! {
                {picture}
                {design
                    .then(|| {
                        view! {
                            {group_title(outline_open, "Outline", corner_count)}
                            {group(
                                outline_open,
                                view! {
                                    {row(
                                        editor,
                                        Item::Outline,
                                        String::from("Outline"),
                                        selected,
                                        None,
                                    )}
                                    <div class="children">{corners}</div>
                                }
                                    .into_any(),
                            )}
                            {group_title(walls_open, "Inner walls", wall_count)}
                            {group(walls_open, walls.into_any())}
                            {group_title(doors_open, "Doors", door_count)}
                            {group(doors_open, doors.into_any())}
                            {group_title(windows_open, "Windows", window_count)}
                            {group(windows_open, windows.into_any())}
                        }
                    })}
                {group_title(regions_open, "Regions", region_count)}
                {group(regions_open, areas.into_any())}
                {planned
                    .then(|| {
                        view! {
                            {group_title(floors_open, "Floors", floor_count)}
                            {group(
                                floors_open,
                                view! {
                                    {floor_rows}
                                    <button type="button" on:click=move |_| editor.update(EditorState::add_floor)>
                                        "Add floor"
                                    </button>
                                }
                                    .into_any(),
                            )}
                            {(existing_count > 0)
                                .then(|| {
                                    view! {
                                        {group_title(overview_open, "Existing floors (read only)", existing_count)}
                                        <div class="group" hidden=move || !overview_open.get()>
                                            {overview}
                                        </div>
                                    }
                                })}
                            {(existing_count == 0)
                                .then(|| view! {
                                    <p class="hint">
                                        "To reuse the floor that is laid today, describe it on the "
                                        "\"Existing floor\" tab first, then let a floor follow it."
                                    </p>
                                })}
                        }
                    })}
                {laid
                    .then(|| {
                        view! {
                            {group_title(existing_open, "Existing floors", existing_count)}
                            {group(
                                existing_open,
                                view! {
                                    {existing_rows}
                                    <button type="button" on:click=move |_| editor.update(EditorState::add_existing)>
                                        "Add existing floor"
                                    </button>
                                }
                                    .into_any(),
                            )}
                        }
                    })}
            }
                .into_any()
        }}
    }
}
