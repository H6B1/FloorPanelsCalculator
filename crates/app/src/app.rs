//! The root of the user interface: the project, the file buttons and the two
//! screens.

use floor_core::{PlanPart, Project};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos::web_sys::HtmlInputElement;

use crate::calculation::FormValues;
use crate::panels::{Form, Panels};
use crate::plan_editor::{EditorMode, EditorState, PlanEditor, Tool, ViewBox};
use crate::preferences::Prefs;
use crate::settings_dialog::SettingsPanel;
use crate::storage::{self, Stored};

/// The screens that can be chosen at the top.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screen {
    /// Walls, doors, windows and the background picture.
    Plan,
    /// The floor that is laid today.
    Existing,
    /// The planned floors and the rules.
    New,
    /// Results, comparison and files.
    Summary,
}

/// The dropdowns in the top right corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Menu {
    Project,
    Settings,
}

/// Shows a yes/no question. Anything but "yes" counts as "no".
fn confirm(question: &str) -> bool {
    window().confirm_with_message(question).unwrap_or(false)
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
    let notice = RwSignal::new(None::<String>);
    // Which dropdown of the header is open, if any.
    let menu = RwSignal::new(None::<Menu>);

    // What the person chose (units, currency) is kept in the browser, apart from
    // the project, and shared with every part of the page.
    let preferences = Prefs::new(storage::load_preferences());
    provide_context(preferences);
    Effect::new(move |_| storage::save_preferences(&preferences.values()));

    // Continue where the user stopped last time.
    let (start, problem) = match storage::load() {
        Stored::Nothing => (Project::default(), None),
        Stored::Project(project) => (*project, None),
        Stored::Unreadable(problem) => (Project::default(), Some(problem)),
    };
    notice.set(problem);

    let form = Form::new(FormValues::from_settings(&start.settings));
    let editor = RwSignal::new({
        let mut state = EditorState::with_plan(start.plan);
        state.background = start.background.clone();
        state
    });
    let view_box = RwSignal::new(ViewBox::fit(
        &editor.with_untracked(EditorState::snap_points),
        0.7,
    ));

    let plan = Memo::new(move |_| editor.with(|e| e.plan.clone()));
    // The project as it would be saved. While a field holds something that is
    // not a number, the last valid settings are kept.
    let start_settings = start.settings;
    let project = Memo::new(move |previous: Option<&Project>| Project {
        plan: plan.get(),
        background: editor.with(|e| e.background.clone()),
        settings: form.values().to_settings().unwrap_or_else(|_| {
            previous.map_or_else(|| start_settings.clone(), |p| p.settings.clone())
        }),
    });
    // An "effect" runs again whenever a signal it reads changes: this saves
    // every change automatically.
    // Saving waits a moment, so that dragging a large picture does not write the
    // whole project on every mouse move.
    let save_waiting = RwSignal::new(false);
    Effect::new(move |_| {
        project.track();
        if save_waiting.get_untracked() {
            return;
        }
        save_waiting.set(true);
        set_timeout(
            move || {
                save_waiting.set(false);
                if !project.with_untracked(storage::save) {
                    notice.set(Some(String::from(
                        "This browser does not allow saving. Use \"Save to file\".",
                    )));
                }
            },
            std::time::Duration::from_millis(400),
        );
    });

    // Replaces everything with another project.
    let show_project = move |new: Project| {
        form.set(FormValues::from_settings(&new.settings));
        editor.update(|e| {
            e.background = new.background;
            e.replace_plan(new.plan);
        });
        let points = editor.with_untracked(EditorState::snap_points);
        let aspect = view_box.with_untracked(|v| v.aspect);
        view_box.set(ViewBox::fit(&points, aspect));
    };

    let new_project = move |_| {
        if confirm("Start a new project? Save the current one to a file first to keep it.") {
            show_project(Project::default());
            notice.set(None);
        }
    };

    let open_file = move |event: leptos::ev::Event| {
        let input: HtmlInputElement = event_target(&event);
        let file = input.files().and_then(|files| files.get(0));
        // Emptied so that choosing the same file again is noticed.
        input.set_value("");
        let Some(file) = file else {
            return;
        };
        // Reading takes a moment, so it runs in the background.
        spawn_local(async move {
            match storage::read_file(file).await {
                Ok(opened) => {
                    let empty = plan.with_untracked(|p| p.outline().is_empty());
                    if empty || confirm("Replace the current project with this file?") {
                        show_project(opened);
                        notice.set(None);
                    }
                }
                Err(message) => notice.set(Some(message)),
            }
        });
    };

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

    let rules = Signal::derive(move || project.with(|p| p.settings.clone()));
    // Another tab has other tools and lists, so what was being done is put away.
    Effect::new(move |previous: Option<Screen>| {
        let now = screen.get();
        // Only the design tab can pick up the picture with the mouse.
        editor.update(|e| {
            e.geometry_editable = now == Screen::Plan;
            // Undo and redo only touch what this tab edits.
            e.scope = match now {
                Screen::Existing => PlanPart::Existing,
                Screen::New | Screen::Summary => PlanPart::New,
                Screen::Plan => PlanPart::Design,
            };
        });
        if previous.is_some_and(|before| before != now) {
            editor.update(|e| {
                e.cancel_draft();
                e.set_tool(Tool::Select);
                e.select(None);
            });
        }
        now
    });

    view! {
        <header>
            <h1>"Floor Panels Calculator"</h1>
            <div class="toolbar">
                {tab(Screen::Plan, "1. Plan design")}
                {tab(Screen::Existing, "2. Existing floor")}
                {tab(Screen::New, "3. New floor")}
                {tab(Screen::Summary, "4. Summary")}
                <span class="spacer"></span>
                <div class="menu">
                    <button
                        type="button"
                        aria-haspopup="true"
                        aria-expanded=move || (menu.get() == Some(Menu::Project)).to_string()
                        on:click=move |_| {
                            menu.update(|m| {
                                *m = if *m == Some(Menu::Project) { None } else { Some(Menu::Project) };
                            })
                        }
                    >
                        "Project ▾"
                    </button>
                    <div class="menu-items" hidden=move || menu.get() != Some(Menu::Project)>
                        <button
                            type="button"
                            on:click=move |event| {
                                menu.set(None);
                                new_project(event);
                            }
                        >
                            "New project"
                        </button>
                        <label class="file menu-file">
                            "Open project from file…"
                            <input
                                type="file"
                                accept=".json,application/json"
                                on:change=move |event| {
                                    menu.set(None);
                                    open_file(event);
                                }
                            />
                        </label>
                        <a
                            class="button"
                            download="floor-project.json"
                            href=move || project.with(storage::download_url)
                            on:click=move |_| menu.set(None)
                        >
                            "Save project to file"
                        </a>
                    </div>
                </div>
                <div class="menu">
                    <button
                        type="button"
                        aria-label="Settings"
                        aria-haspopup="true"
                        aria-expanded=move || (menu.get() == Some(Menu::Settings)).to_string()
                        title="Settings"
                        on:click=move |_| {
                            menu.update(|m| {
                                *m = if *m == Some(Menu::Settings) { None } else { Some(Menu::Settings) };
                            })
                        }
                    >
                        "⚙ ▾"
                    </button>
                    <div
                        class="menu-items settings-items"
                        hidden=move || menu.get() != Some(Menu::Settings)
                    >
                        <SettingsPanel />
                    </div>
                </div>
            </div>
            <p class="error" aria-live="polite">{move || notice.get()}</p>
        </header>
        // A click anywhere else closes an open dropdown.
        <div class="menu-backdrop" hidden=move || menu.get().is_none() on:click=move |_| menu.set(None)></div>
        // Both screens stay on the page and one is hidden, so that nothing
        // typed or drawn is lost when switching.
        <main>
            {[
                (Screen::Plan, EditorMode::Design),
                (Screen::Existing, EditorMode::Existing),
                (Screen::New, EditorMode::New),
            ]
                .map(|(this, mode)| {
                    view! {
                        <section hidden=move || screen.get() != this>
                            <PlanEditor
                                editor
                                view_box
                                settings=rules
                                mode
                                visible=Signal::derive(move || screen.get() == this)
                                form
                            />
                        </section>
                    }
                })}
            <section hidden=move || screen.get() != Screen::Summary>
                <Panels
                    form
                    plan
                    project
                    visible=Signal::derive(move || screen.get() == Screen::Summary)
                />
            </section>
        </main>
    }
}
