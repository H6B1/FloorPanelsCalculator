//! The drawing area: shows the plan and reports mouse actions.

use floor_core::{
    Alignment, Background, OpeningKind, PanelUse, Plan, Point, Settings, Wall, WallRef, estimate,
    lay_existing, regions,
};
use leptos::prelude::*;
use leptos::{ev, svg};

use super::EditorMode;
use super::floor_marker::marker;
use super::labels::{Text, declutter, outside, upright};
use super::picture;
use super::snap::{angle, directions_of, guide_lines, round_angle, snap_with};
use super::state::{EditorState, Handle, Item, Tool, ToolInput};
use super::view::ViewBox;
use crate::preferences::prefs;
use crate::preview::{floor_transform, point_list, swing_paths};
use crate::units::Units;

/// One step of the mouse wheel changes the zoom by this factor.
const WHEEL_ZOOM: f64 = 1.15;

#[component]
pub fn Canvas(
    editor: RwSignal<EditorState>,
    view_box: RwSignal<ViewBox>,
    /// Settings of the drawing tools, if the typed text is valid.
    tool_input: Signal<Option<ToolInput>>,
    /// Project rules; they decide where existing panels lie.
    settings: Signal<Settings>,
    /// What the tab is for: it decides what is drawn on the plan.
    mode: EditorMode,
    /// Whether the tab is on screen. Hidden drawings cannot be measured.
    visible: Signal<bool>,
) -> impl IntoView {
    // A reference to the SVG element, to ask the browser where it is on screen.
    let element = NodeRef::<svg::Svg>::new();
    // Where the mouse is on the plan.
    let mouse = RwSignal::new(None::<Point>);
    // The last screen position while dragging the picture.
    let drag = RwSignal::new(None::<(f64, f64)>);
    // How far the mouse has moved while dragging the picture. A right click
    // that hardly moved is not a drag, but a cancel.
    let travel = RwSignal::new(0.0_f64);
    // Whether Shift is held, for precise placement. The previews follow it.
    let precise = RwSignal::new(false);

    // The view has the shape of the drawing area, so the picture is not stretched.
    let measure = move || {
        let Some(svg) = element.get_untracked() else {
            return;
        };
        let rect = svg.get_bounding_client_rect();
        if rect.width() > 0.0 {
            if view_box.with_untracked(|v| (v.pixels - rect.width()).abs() > 0.5) {
                view_box.update(|v| v.set_pixels(rect.width()));
            }
            let aspect = rect.height() / rect.width();
            if view_box.with_untracked(|v| (v.aspect - aspect).abs() > 1e-3) {
                view_box.update(|v| v.set_aspect(aspect));
            }
        }
    };
    // Runs once the element exists.
    Effect::new(move |_| {
        if element.get().is_some() {
            measure();
        }
    });
    window_event_listener(ev::resize, move |_| measure());
    // A tab that was hidden has no size until it is shown.
    Effect::new(move |_| {
        if visible.get() {
            measure();
        }
    });

    // Screen position of the mouse as a fraction of the drawing area.
    let fraction = move |client_x: i32, client_y: i32| {
        measure();
        let rect = element.get()?.get_bounding_client_rect();
        Some((
            (f64::from(client_x) - rect.left()) / rect.width(),
            (f64::from(client_y) - rect.top()) / rect.height(),
        ))
    };

    let pointer_down = move |event: ev::PointerEvent| {
        let Some((x, y)) = fraction(event.client_x(), event.client_y()) else {
            return;
        };
        event.prevent_default();
        // Keeps receiving the mouse during a drag, even outside the drawing
        // area. An error only means that this convenience is not available.
        let capture = || {
            if let Some(svg) = element.get() {
                let _ = svg.set_pointer_capture(event.pointer_id());
            }
        };
        if event.button() == 0 {
            // Left button: use the tool.
            let view = view_box.get_untracked();
            let point = view.to_plan(x, y);
            if editor.with_untracked(|e| e.tool) == Tool::Select {
                capture();
                editor.update(|e| e.begin_drag(point, view.tolerance()));
                return;
            }
            if editor.with_untracked(|e| e.tool) == Tool::Broken {
                let rules = settings.get_untracked();
                editor.update(|e| e.mark_broken(point, &rules));
                return;
            }
            let Some(input) = tool_input.get_untracked() else {
                editor.update(|e| {
                    e.message = Some(String::from("Check the numbers of the tool."));
                });
                return;
            };
            let input = ToolInput {
                precise: event.shift_key(),
                ..input
            };
            editor.update(|e| e.click(point, view.tolerance(), event.shift_key(), input));
        } else {
            // Right or middle button: start dragging the picture.
            capture();
            travel.set(0.0);
            drag.set(Some((x, y)));
        }
    };

    let pointer_move = move |event: ev::PointerEvent| {
        let Some((x, y)) = fraction(event.client_x(), event.client_y()) else {
            return;
        };
        if let Some((from_x, from_y)) = drag.get_untracked() {
            travel.update(|t| *t += (x - from_x).abs() + (y - from_y).abs());
            view_box.update(|v| v.pan(x - from_x, y - from_y));
            drag.set(Some((x, y)));
        } else {
            let view = view_box.get_untracked();
            let raw = view.to_plan(x, y);
            precise.set(event.shift_key());
            if editor.with_untracked(|e| e.dragging().is_some()) {
                editor.update(|e| e.drag_to(raw, view.tolerance(), event.shift_key()));
            }
            // The drawing tools show where the next point would go.
            let point = editor.with_untracked(|e| match e.tool {
                Tool::Outline if e.plan.outline().is_empty() => snap_with(
                    raw,
                    &e.draft,
                    &[],
                    &directions_of(&e.draft),
                    view.tolerance(),
                    event.shift_key(),
                ),
                Tool::Wall => e.wall_point(raw, view.tolerance(), event.shift_key()),
                _ => raw,
            });
            mouse.set(Some(point));
        }
    };

    let wheel = move |event: ev::WheelEvent| {
        event.prevent_default();
        if let Some((x, y)) = fraction(event.client_x(), event.client_y()) {
            let factor = if event.delta_y() > 0.0 {
                WHEEL_ZOOM
            } else {
                1.0 / WHEEL_ZOOM
            };
            view_box.update(|v| v.zoom(factor, v.to_plan(x, y)));
        }
    };

    let release = move |event: ev::PointerEvent| {
        // Button 2 is the right one. Moving less than 1 % of the width counts as
        // a click.
        let clicked = drag.get_untracked().is_some() && travel.get_untracked() < 0.01;
        if clicked && event.button() == 2 {
            editor.update(EditorState::cancel);
        }
        drag.set(None);
        if editor.with_untracked(|e| e.dragging().is_some()) {
            editor.update(EditorState::end_drag);
        }
    };

    view! {
        <svg
            node_ref=element
            class="canvas"
            class:selecting=move || editor.with(|e| e.tool == Tool::Select)
            viewBox=move || {
                let v = view_box.get();
                format!("{} {} {} {}", v.x, v.y, v.width, v.height())
            }
            on:pointerdown=pointer_down
            on:pointermove=pointer_move
            on:pointerup=release
            on:pointercancel=release
            on:pointerleave=move |_| mouse.set(None)
            on:wheel=wheel
            on:contextmenu=|event| event.prevent_default()
        >
            // A grid with one square per metre, to give a sense of size.
            <defs>
                <pattern id="metre-grid" width="1000" height="1000" patternUnits="userSpaceOnUse">
                    <path class="grid" d="M 1000 0 L 0 0 0 1000" />
                </pattern>
            </defs>
            <rect
                fill="url(#metre-grid)"
                x=move || view_box.get().x
                y=move || view_box.get().y
                width=move || view_box.get().width
                height=move || view_box.get().height()
            />
            // The picture is only for tracing walls, so only the design tab shows it.
            {move || {
                (mode == EditorMode::Design)
                    .then(|| {
                        editor.with(|e| e.background.as_ref().filter(|b| b.visible).map(draw_background))
                    })
            }}
            {move || {
                let view = view_box.get();
                editor.with(|e| draw_picture_grips(e, view))
            }}
            {move || {
                let view = view_box.get();
                let units = prefs().units.get();
                editor.with(|e| draw_plan(e, view, units, mode))
            }}
            {move || {
                let rules = settings.get();
                (mode != EditorMode::New).then(|| editor.with(|e| draw_existing(e, &rules, mode)))
            }}
            {move || {
                let rules = settings.get();
                (mode == EditorMode::New).then(|| editor.with(|e| draw_planned(e, &rules)))
            }}
            // Read only: the old floor that the selected new floor follows, outlined
            // over the new panels, so it is clear what is being aligned to.
            {move || {
                let rules = settings.get();
                (mode == EditorMode::New).then(|| editor.with(|e| draw_followed(e, &rules)))
            }}
            {move || {
                let view = view_box.get();
                editor.with(|e| draw_selection(e, mouse.get(), view))
            }}
            {move || {
                let view = view_box.get();
                let units = prefs().units.get();
                editor.with(|e| draw_draft(e, mouse.get(), view, units))
            }}
            {move || {
                let view = view_box.get();
                let input = tool_input.get().map(|i| ToolInput {
                    precise: precise.get(),
                    ..i
                });
                let units = prefs().units.get();
                editor.with(|e| draw_opening_preview(e, mouse.get()?, input?, view, units))
            }}
            {move || {
                let view = view_box.get();
                let precise = precise.get();
                editor.with(|e| draw_corner_preview(e, mouse.get()?, view, precise))
            }}
        </svg>
    }
}

/// Regions, outline, inner walls, doors and windows.
fn draw_plan(
    editor: &EditorState,
    view: ViewBox,
    units: Units,
    mode: EditorMode,
) -> impl IntoView + use<> {
    let size = view.text_size();
    let plan = &editor.plan;

    let found = regions(plan);
    let region_shapes = found
        .iter()
        .enumerate()
        .map(|(index, region)| {
            let d: String = region.rings().iter().map(|ring| ring_path(ring)).collect();
            // The tint shows the floor that is planned, or the one that is laid today.
            let floor = match mode {
                EditorMode::Design => None,
                EditorMode::Existing => plan.existing_covering(region),
                EditorMode::New => plan.floor_covering(region),
            };
            let selected = editor.selection == Some(Item::Region(index))
                || (floor.is_some()
                    && editor.selection
                        == floor.map(|f| {
                            if mode == EditorMode::Existing {
                                Item::Existing(f)
                            } else {
                                Item::Floor(f)
                            }
                        }));
            // Each floor has its own tint.
            let tint = floor.map_or(String::from("no-floor"), |f| format!("floor-{}", f % 6));
            let class = if selected {
                format!("region {tint} selected")
            } else {
                format!("region {tint}")
            };
            view! { <path class=class d=d fill-rule="evenodd" /> }
        })
        .collect_view();
    let region_texts = found.iter().enumerate().map(|(index, region)| Text {
        at: region.label_point,
        text: format!("Region {}\n{:.2} m²", index + 1, region.area_mm2 / 1e6),
        angle: 0.0,
    });

    let outline = (!plan.outline().is_empty()).then(|| {
        let class = if editor.selection == Some(Item::Outline) {
            "outline selected"
        } else {
            "outline"
        };
        view! { <polygon class=class points=point_list(plan.outline()) /> }
    });
    let outline_texts = (0..plan.outline().len()).filter_map(|index| {
        let wall = plan.wall(WallRef::Outline(index))?;
        // Outside the plan, along the wall, never upside down.
        let middle = wall.point_at(wall.length() / 2.0);
        Some(Text {
            at: outside(plan.outline(), middle, wall.normal(), size * 1.6),
            text: units.short(wall.length()),
            angle: upright(wall.angle_deg()),
        })
    });
    // Most important first: what is selected, then the outline, then the regions.
    // What would cover an earlier text is left out.
    let texts = declutter(
        selection_texts(editor, size, units)
            .into_iter()
            .chain(outline_texts)
            .chain(region_texts)
            .collect(),
        size,
    )
    .into_iter()
    .map(|t| label_turned(t.at, size, t.text, t.angle))
    .collect_view();

    let inner_walls = plan
        .inner_walls()
        .iter()
        .enumerate()
        .map(|(index, wall)| {
            let class = if editor.selection == Some(Item::Wall(WallRef::Inner(index))) {
                "inner-wall selected"
            } else {
                "inner-wall"
            };
            view! {
                <line
                    class=class
                    x1=wall.start.x
                    y1=wall.start.y
                    x2=wall.end.x
                    y2=wall.end.y
                    stroke-width=wall.thickness_mm
                />
            }
        })
        .collect_view();

    let openings = plan
        .openings()
        .iter()
        .enumerate()
        .filter_map(|(index, opening)| {
            if mode == EditorMode::Design && editor.hidden_openings.contains(&index) {
                return None;
            }
            let wall = plan.wall(opening.host)?;
            let from = wall.point_at(opening.offset_mm);
            let to = wall.point_at(opening.offset_mm + opening.width_mm);
            let kind = match opening.kind {
                OpeningKind::Door => "door",
                OpeningKind::Window => "window",
            };
            let selected = editor.selection == Some(Item::Opening(index));
            let class = if selected {
                format!("{kind} selected")
            } else {
                kind.to_string()
            };
            let arc = swing_paths(plan, opening);
            // A hole in a thick wall is drawn by painting the wall away.
            let hole = matches!(opening.host, WallRef::Inner(_)).then(|| {
                let thickness = plan.thickness_of(opening.host);
                view! {
                    <line
                        class="hole"
                        x1=from.x
                        y1=from.y
                        x2=to.x
                        y2=to.y
                        stroke-width=thickness
                    />
                }
            });
            Some(view! {
                {hole}
                <path class=format!("swing {kind}") d=arc />
                <line class=class x1=from.x y1=from.y x2=to.x y2=to.y />
            })
        })
        .collect_view();

    // Where each floor starts and which way its rows run.
    let marker_floors = if mode == EditorMode::New {
        plan.floors().len()
    } else {
        0
    };
    let markers = (0..marker_floors)
        .filter_map(|index| {
            // A floor that continues another one follows its pattern.
            let mut source = index;
            while let Alignment::Continue(other) = plan.floors()[source].alignment {
                source = other;
            }
            let pattern = &plan.floors()[source].pattern;
            let direction = pattern.row_direction_deg;
            let rings: Vec<Vec<Point>> = found
                .iter()
                .filter(|region| plan.floor_covering(region) == Some(index))
                .flat_map(|region| region.rings())
                .collect();
            let m = marker(
                &rings,
                direction,
                pattern.start_corner.mirror(direction),
                size * 4.0,
            )?;
            let selected = editor.selection == Some(Item::Floor(index));
            let class = if selected { "start selected" } else { "start" };
            Some(view! {
                <g class=class>
                    <line x1=m.start.x y1=m.start.y x2=m.toward.x y2=m.toward.y />
                    <circle cx=m.start.x cy=m.start.y r=size * 0.45 />
                    <path d=arrow_head(m.start, m.toward, size * 0.9) />
                </g>
            })
        })
        .collect_view();

    view! {
        {region_shapes}
        {markers}
        {outline}
        {inner_walls}
        {openings}
        {texts}
    }
}

/// Texts about the selected inner wall: its length and angle.
fn selection_texts(editor: &EditorState, size: f64, units: Units) -> Vec<Text> {
    let plan = &editor.plan;
    let mut texts = Vec::new();
    if let Some(Item::Wall(host @ WallRef::Inner(_))) = editor.selection
        && let Some(wall) = plan.wall(host)
    {
        let reach = plan.thickness_of(host) / 2.0 + size * 1.2;
        texts.push(Text {
            at: beside_wall(wall, reach),
            text: format!(
                "{}\n{}°",
                units.short(wall.length()),
                round_angle(wall.angle_deg())
            ),
            angle: upright(wall.angle_deg()),
        });
    }
    texts
}

/// The panels laid today, live, on the "Existing floor" tab. Broken ones are red.
fn draw_existing(
    editor: &EditorState,
    settings: &Settings,
    mode: EditorMode,
) -> Option<impl IntoView + use<>> {
    let looking = mode == EditorMode::Existing || editor.tool == Tool::Broken;
    if !looking {
        return None;
    }
    let found = regions(&editor.plan);
    let layouts = lay_existing(editor.plan.existing(), &found, settings).ok()?;
    let floors = layouts
        .into_iter()
        .map(|layout| {
            let panels = layout
                .layout
                .panels
                .iter()
                .map(|panel| {
                    let broken = layout.broken.iter().any(|b| {
                        b.lattice_row == panel.lattice_row && b.column == panel.column
                    });
                    let class = if broken { "old-panel broken" } else { "old-panel" };
                    let pieces = panel
                        .pieces
                        .iter()
                        .map(|piece| view! { <polygon class=class points=point_list(&piece.outline) /> })
                        .collect_view();
                    // A cross over a broken panel.
                    let cross = broken.then(|| {
                        let b = panel.pieces.first().map(|p| p.bounds);
                        b.map(|b| {
                            view! {
                                <line class="cross" x1=b.x y1=b.y x2=b.right() y2=b.bottom() />
                                <line class="cross" x1=b.x y1=b.bottom() x2=b.right() y2=b.y />
                            }
                        })
                    });
                    view! { {pieces} {cross} }
                })
                .collect_view();
            view! { <g transform=floor_transform(layout.direction_deg, layout.mirror)>{panels}</g> }
        })
        .collect_view();
    Some(floors)
}

/// On the new floor tab: the existing floor that the selected floor follows, as a
/// dashed outline. Nothing if no floor is selected or it does not follow one.
fn draw_followed(editor: &EditorState, settings: &Settings) -> Option<impl IntoView + use<>> {
    let Some(Item::Floor(mut floor)) = editor.selection else {
        return None;
    };
    // A floor that continues another one follows what that one follows.
    let floors = editor.plan.floors();
    let mut steps = 0;
    let old = loop {
        match floors.get(floor)?.alignment {
            Alignment::Continue(other) if steps < floors.len() => {
                floor = other;
                steps += 1;
            }
            Alignment::Existing(old) => break old,
            _ => return None,
        }
    };
    let found = regions(&editor.plan);
    let layouts = lay_existing(editor.plan.existing(), &found, settings).ok()?;
    let drawn = layouts
        .into_iter()
        .filter(|layout| layout.floor == old)
        .map(|layout| {
            let panels = layout
                .layout
                .panels
                .iter()
                .flat_map(|panel| &panel.pieces)
                .map(|piece| view! { <polygon class="old-panel ghost" points=point_list(&piece.outline) /> })
                .collect_view();
            view! { <g transform=floor_transform(layout.direction_deg, layout.mirror)>{panels}</g> }
        })
        .collect_view();
    Some(drawn)
}

/// The planned panels, live, on the "New floor" tab: new ones brown, panels that
/// stay green and reused ones blue, offcuts faint red.
fn draw_planned(editor: &EditorState, settings: &Settings) -> Option<impl IntoView + use<>> {
    let result = estimate(&editor.plan, settings).ok()?;
    let floors = result
        .floors
        .iter()
        .map(|floor| {
            let whole = floor.layout.panels.iter().map(|placed| {
                view! { <polygon class="plan-piece offcut" points=point_list(&placed.shape) /> }
            });
            let used = floor
                .layout
                .panels
                .iter()
                .zip(&floor.uses)
                .flat_map(|(placed, used)| placed.pieces.iter().map(move |piece| (piece, *used)))
                .map(|(piece, used)| {
                    let class = match used {
                        PanelUse::Kept => "plan-piece kept",
                        PanelUse::Reused => "plan-piece reused",
                        PanelUse::Buy => "plan-piece",
                    };
                    view! { <polygon class=class points=point_list(&piece.outline) /> }
                });
            view! {
                <g transform=floor_transform(floor.direction_deg, floor.mirror)>
                    {whole.collect_view()}
                    {used.collect_view()}
                </g>
            }
        })
        .collect_view();
    Some(floors)
}

/// The frame and the four corner grips of the selected picture.
fn draw_picture_grips(editor: &EditorState, view: ViewBox) -> Option<impl IntoView + use<>> {
    let picture = editor.background.as_ref()?;
    (editor.selection == Some(Item::Background)).then(|| {
        let corners = picture::corners(picture);
        let size = view.text_size() * 0.9;
        let frame = point_list(&corners);
        let grips = corners
            .iter()
            .map(|c| {
                view! {
                    <rect
                        class="picture-grip"
                        x=c.x - size
                        y=c.y - size
                        width=size * 2.0
                        height=size * 2.0
                    />
                }
            })
            .collect_view();
        view! {
            <polygon class="picture-frame" points=frame />
            {grips}
        }
    })
}

/// The picture under the plan.
fn draw_background(background: &Background) -> impl IntoView + use<> {
    view! {
        <image
            class="background"
            href=background.image.clone()
            x=background.x_mm
            y=background.y_mm
            width=background.width_mm
            height=background.height_mm()
            preserveAspectRatio="none"
            opacity=background.opacity
        />
    }
}

/// Handles, the highlight under the mouse, and what is selected.
fn draw_selection(
    editor: &EditorState,
    mouse: Option<Point>,
    view: ViewBox,
) -> impl IntoView + use<> {
    let plan = &editor.plan;
    let size = view.text_size();
    let radius = size * 0.35;
    let selecting = editor.tool == Tool::Select && editor.geometry_editable;

    // Dots on every corner and wall end, so it is clear what can be dragged.
    let dots = selecting.then(|| {
        let ends = plan
            .inner_walls()
            .iter()
            .flat_map(|wall| [wall.start, wall.end]);
        plan.outline()
            .iter()
            .copied()
            .chain(ends)
            .map(|p| view! { <circle class="handle" cx=p.x cy=p.y r=radius /> })
            .collect_view()
    });

    let line = |a: Point, b: Point, class: &'static str| {
        view! { <line class=class x1=a.x y1=a.y x2=b.x y2=b.y /> }.into_any()
    };
    let highlight = |item: Item, class: &'static str| match item {
        Item::Corner(corner) => {
            let p = *plan.outline().get(corner)?;
            Some(
                view! { <circle class=format!("{class}-corner") cx=p.x cy=p.y r=radius * 1.9 /> }
                    .into_any(),
            )
        }
        Item::Wall(host @ WallRef::Outline(_)) => {
            let wall = plan.wall(host)?;
            Some(line(wall.start, wall.end, class))
        }
        _ => None,
    };

    // What the mouse would pick up.
    let hovered = selecting
        .then(|| {
            let handle = editor
                .dragging()
                .or_else(|| editor.handle_at(mouse?, view.tolerance()))?;
            match handle {
                Handle::Corner(corner) => highlight(Item::Corner(corner), "hover"),
                Handle::Wall(host @ WallRef::Outline(_)) => highlight(Item::Wall(host), "hover"),
                Handle::Wall(WallRef::Inner(index)) | Handle::InnerEnd(index, _) => {
                    let wall = plan.inner_walls().get(index)?;
                    Some(line(wall.start, wall.end, "hover"))
                }
                Handle::Picture | Handle::PictureCorner(_) => None,
                Handle::Opening(index) => {
                    let opening = plan.openings().get(index)?;
                    let wall = plan.wall(opening.host)?;
                    Some(line(
                        wall.point_at(opening.offset_mm),
                        wall.point_at(opening.offset_mm + opening.width_mm),
                        "hover",
                    ))
                }
            }
        })
        .flatten();

    let selected = editor.selection.and_then(|item| highlight(item, "pick"));
    view! {
        {selected}
        {hovered}
        {dots}
    }
}

/// The drawing that has begun.
fn draw_draft(
    editor: &EditorState,
    mouse: Option<Point>,
    view: ViewBox,
    units: Units,
) -> impl IntoView + use<> {
    let size = view.text_size();
    let drawing = editor.tool == Tool::Wall
        || (editor.tool == Tool::Outline && editor.plan.outline().is_empty());
    let next = mouse.filter(|_| drawing);

    let mut line: Vec<Point> = editor.draft.clone();
    line.extend(next);

    // Length and direction of the wall under the mouse.
    let hint = editor.draft.last().zip(next).map(|(&last, next)| {
        let middle = Point::new((last.x + next.x) / 2.0, (last.y + next.y) / 2.0);
        let text = format!(
            "{}\n{}°",
            units.short(last.distance(next)),
            round_angle(angle(last, next))
        );
        let turned = upright(angle(last, next));
        // A little to the side, so that the text does not hide the wall.
        let normal = Point::new(-turned.to_radians().sin(), turned.to_radians().cos());
        let at = Point::new(
            middle.x - normal.x * size * 1.6,
            middle.y - normal.y * size * 1.6,
        );
        label_turned(at, size, text, turned)
    });
    // Dashed lines to whatever the point lines up with.
    let guides = next
        .map(|point| guide_lines(point, &editor.anchors()))
        .unwrap_or_default()
        .into_iter()
        .map(|(a, b)| view! { <line class="guide" x1=a.x y1=a.y x2=b.x y2=b.y /> })
        .collect_view();

    let dots = editor
        .draft
        .iter()
        .chain(next.iter())
        .map(|p| view! { <circle class="corner" cx=p.x cy=p.y r=size * 0.3 /> })
        .collect_view();

    view! {
        {guides}
        <polyline class="draft" points=point_list(&line) />
        {dots}
        {hint}
    }
}

/// A small arrow head at `to`, for a line coming from `from`.
fn arrow_head(from: Point, to: Point, size: f64) -> String {
    let back = angle(to, from).to_radians();
    let wing = |turn: f64| {
        let a = back + turn;
        format!("{} {}", to.x + size * a.cos(), to.y + size * a.sin())
    };
    let spread = 0.45;
    format!("M {} L {} {} L {}", wing(spread), to.x, to.y, wing(-spread))
}

/// A point `reach` away from the middle of `wall`, on the side that is up or left
/// on the screen, so that text there reads naturally.
fn beside_wall(wall: Wall, reach: f64) -> Point {
    let middle = wall.point_at(wall.length() / 2.0);
    let turned = upright(wall.angle_deg()).to_radians();
    // The normal of the upright text: its top points up or to the left.
    let up = Point::new(turned.sin(), -turned.cos());
    Point::new(middle.x + up.x * reach, middle.y + up.y * reach)
}

/// With the corner tool: where the new corner would go.
fn draw_corner_preview(
    editor: &EditorState,
    mouse: Point,
    view: ViewBox,
    precise: bool,
) -> Option<impl IntoView + use<>> {
    if editor.tool != Tool::Outline || editor.plan.outline().is_empty() {
        return None;
    }
    let hit = editor.plan.nearest_wall(mouse, view.tolerance() * 2.0)?;
    let WallRef::Outline(_) = hit.host else {
        return None;
    };
    let wall = editor.plan.wall(hit.host)?;
    let step = if precise { 1.0 } else { 10.0 };
    let along = (hit.along_mm / step).round() * step;
    let at = wall.point_at(along);
    Some(view! { <circle class="preview-ok-dot" cx=at.x cy=at.y r=view.text_size() * 0.45 /> })
}

/// The door or window that a click would create, with its distance to both
/// ends of the wall. The closer distance is emphasised.
fn draw_opening_preview(
    editor: &EditorState,
    mouse: Point,
    input: ToolInput,
    view: ViewBox,
    units: Units,
) -> Option<impl IntoView + use<>> {
    let Tool::Opening(kind) = editor.tool else {
        return None;
    };
    let opening = editor.placement(kind, mouse, view.tolerance(), input)?;
    let plan: &Plan = &editor.plan;
    let wall = plan.wall(opening.host)?;
    let arc = swing_paths(plan, &opening);
    // Try it on a copy of the plan to know whether it is allowed.
    let allowed = plan.clone().add_opening(opening).is_ok();

    let end = opening.offset_mm + opening.width_mm;
    let (from, to) = (wall.point_at(opening.offset_mm), wall.point_at(end));
    let class = if allowed { "preview-ok" } else { "preview-bad" };

    // Labels are placed a little to the side of the wall, so that they do not
    // cover the wall length.
    let size = view.text_size();
    let normal = wall.normal();
    let reach = plan.thickness_of(opening.host) / 2.0 + size * 1.4;
    let beside = |p: Point| Point::new(p.x + normal.x * reach, p.y + normal.y * reach);
    let before = opening.offset_mm;
    let after = wall.length() - end;
    let distance = |value: f64, along: f64, closest: bool| {
        let class = if closest { "label closest" } else { "label" };
        let at = beside(wall.point_at(along));
        view! {
            <text class=class x=at.x y=at.y font-size=size stroke-width=size * 0.25>
                {units.field(value.max(0.0))}
            </text>
        }
    };

    Some(view! {
        <path class=format!("swing {class}") d=arc />
        <line class=class x1=from.x y1=from.y x2=to.x y2=to.y />
        {distance(before, before / 2.0, before <= after)}
        {distance(after, end + after / 2.0, after < before)}
    })
}

/// A ring of points as an SVG path.
fn ring_path(ring: &[Point]) -> String {
    let mut path = String::new();
    for (index, p) in ring.iter().enumerate() {
        path.push_str(if index == 0 { "M " } else { " L " });
        path.push_str(&format!("{} {}", p.x, p.y));
    }
    path.push_str(" Z ");
    path
}

/// Text centred on a point and turned by `angle` degrees. A `\n` in the text starts a
/// new line, one under the other.
fn label_turned(at: Point, size: f64, text: String, angle: f64) -> impl IntoView + use<> {
    let lines: Vec<String> = text.lines().map(String::from).collect();
    let line_height = size * 1.15;
    // The block of lines is centred on the point.
    let first = -(lines.len() as f64 - 1.0) / 2.0 * line_height;
    // All lines are drawn twice: first an outline in the background colour, then
    // the text itself. Drawn in one go, the outline of a line would cover the line
    // above it.
    let spans = |lines: Vec<String>| {
        lines
            .into_iter()
            .enumerate()
            .map(|(index, line)| {
                let dy = if index == 0 { first } else { line_height };
                view! { <tspan x=at.x dy=dy>{line}</tspan> }
            })
            .collect_view()
    };
    let turn = format!("rotate({angle} {} {})", at.x, at.y);
    view! {
        <text
            class="text-halo"
            x=at.x
            y=at.y
            font-size=size
            stroke-width=size * 0.2
            transform=turn.clone()
        >
            {spans(lines.clone())}
        </text>
        <text class="text-ink" x=at.x y=at.y font-size=size transform=turn>
            {spans(lines)}
        </text>
    }
}
