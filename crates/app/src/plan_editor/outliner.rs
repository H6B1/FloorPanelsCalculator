//! The object list: everything on the plan, grouped. Clicking selects.

use floor_core::{OpeningKind, WallRef, regions};
use leptos::prelude::*;

use super::state::{EditorState, Item};

/// One row of the list.
fn row(
    editor: RwSignal<EditorState>,
    item: Item,
    text: String,
    selected: Option<Item>,
) -> impl IntoView {
    view! {
        <button
            type="button"
            class="row"
            aria-pressed=(selected == Some(item)).to_string()
            on:click=move |_| editor.update(|e| e.select(Some(item)))
        >
            {text}
        </button>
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
pub fn Outliner(editor: RwSignal<EditorState>) -> impl IntoView {
    // Rebuilt when the plan or the selection changes.
    let shown = Memo::new(move |_| editor.with(|e| (e.plan.clone(), e.selection)));
    // Which groups are open. Kept here, so folding survives the rebuilds above.
    let outline_open = RwSignal::new(true);
    let walls_open = RwSignal::new(true);
    let doors_open = RwSignal::new(true);
    let windows_open = RwSignal::new(true);
    let regions_open = RwSignal::new(true);
    let floors_open = RwSignal::new(true);
    let all = [
        outline_open,
        walls_open,
        doors_open,
        windows_open,
        regions_open,
        floors_open,
    ];

    view! {
        <div class="outliner-title">
            <h2>"Objects"</h2>
            <button type="button" on:click=move |_| all.iter().for_each(|open| open.set(false))>
                "Fold all"
            </button>
            <button type="button" on:click=move |_| all.iter().for_each(|open| open.set(true))>
                "Unfold all"
            </button>
        </div>
        {move || {
            let (plan, selected) = shown.get();
            if plan.outline().is_empty() {
                return view! { <p class="hint">"Nothing yet. Draw the outline first."</p> }.into_any();
            }
            let corners = (0..plan.outline().len())
                .map(|index| {
                    let p = plan.outline()[index];
                    let text = format!("Corner {} ({:.0}, {:.0})", index + 1, p.x, p.y);
                    row(editor, Item::Corner(index), text, selected)
                })
                .collect_view();
            let walls = plan
                .inner_walls()
                .iter()
                .enumerate()
                .map(|(index, wall)| {
                    let text = format!(
                        "Wall {} · {:.0} mm · {:.0} thick",
                        index + 1,
                        wall.start.distance(wall.end),
                        wall.thickness_mm,
                    );
                    row(editor, Item::Wall(WallRef::Inner(index)), text, selected)
                })
                .collect_view();
            let openings = |kind: OpeningKind, title: &'static str| {
                plan.openings()
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.kind == kind)
                    .map(|(index, o)| {
                        let place = match o.host {
                            WallRef::Outline(wall) => format!("outside wall {}", wall + 1),
                            WallRef::Inner(wall) => format!("inner wall {}", wall + 1),
                        };
                        let text = format!("{title} {} · {place}", index + 1);
                        row(editor, Item::Opening(index), text, selected)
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
                    let floor = plan
                        .floor_covering(region)
                        .map_or(String::from("no floor"), |f| plan.floors()[f].name.clone());
                    let text = format!(
                        "Region {} · {:.2} m² · {floor}",
                        index + 1,
                        region.area_mm2 / 1e6
                    );
                    row(editor, Item::Region(index), text, selected)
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
                    let count = floor.regions.len();
                    let unit = if count == 1 { "region" } else { "regions" };
                    let text = format!("{} · {count} {unit}", floor.name);
                    row(editor, Item::Floor(index), text, selected)
                })
                .collect_view();
            let floor_count = plan.floors().len();

            // A group's rows are only there while it is open.
            let group = |open: RwSignal<bool>, rows: AnyView| {
                view! { <div class="group" hidden=move || !open.get()>{rows}</div> }
            };

            view! {
                {group_title(outline_open, "Outline", corner_count)}
                {group(
                    outline_open,
                    view! {
                        {row(
                            editor,
                            Item::Outline,
                            format!("Outline · {:.2} m²", plan.outline_area_m2()),
                            selected,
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
                {group_title(regions_open, "Regions", region_count)}
                {group(regions_open, areas.into_any())}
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
            }
                .into_any()
        }}
    }
}
