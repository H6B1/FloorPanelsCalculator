# Floor Panels Calculator

Work out how many click panels a floor needs.

**Status:** milestone R2 of the surface redesign, plus editor and settings fixes (see [docs/surfaces.md](docs/surfaces.md)).

1. **Floor plan:** an outline whose corners can be added and removed, inner walls with
   thickness, doors and windows, and **floors**. Objects are listed on the left and their
   variables are edited on the right.
2. **Panels and price:** the rules (wall gap, spare, currency) and the results: packs and
   price per product, panels per floor, and the laid floor, which can be moved and zoomed.

The gear button opens the settings: units of length and currency, kept in the browser.
Hold **Shift** for precise placement, press **Escape** or right click to cancel.

A floor covers one or more regions (areas enclosed by walls) with one product in one
pattern. A door can let the floor continue through it, and a floor can continue the
pattern of another so rows and joints line up.

The project is saved in the browser automatically and can be saved to and opened from
a file.

Not yet: existing floors and broken panels, reusing panels (the pack count is
therefore on the high side), custom, herringbone and chevron patterns.

The full description and the plan are in [IDEA.md](IDEA.md).

## Requirements

- Rust with the `wasm32-unknown-unknown` target
- [Trunk](https://trunkrs.dev), which builds the web app

On Arch Linux:

```sh
sudo pacman -S rust rust-wasm trunk
```

With `rustup` on other systems:

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked
```

## Run

```sh
cd crates/app
trunk serve --open
```

The page opens at <http://localhost:8080> (use `http`, not `https`) and reloads when the code changes.

## Check

Run these from the project folder. CI runs the same checks.

```sh
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Layout

| Path          | Contents                                                      |
|---------------|---------------------------------------------------------------|
| `crates/core` | Calculation engine (`floor-core`), with no user interface     |
| `crates/app`  | Web interface (`floor-app`), built with Leptos                |
| `IDEA.md`     | Specification and milestones                                  |

## Project files

A project is a JSON file with a format `version`, the floor `plan` and the `settings`.
All lengths are in millimetres. `crates/core/tests/cases/` holds example projects with
their expected results; they can be used to check a rewrite in another language.

## Reading the code

Start with the tests, which show how each part behaves.

| Step | Code | Tests |
|------|------|-------|
| 1. Panel product | `crates/core/src/panel.rs` | `crates/core/tests/panel_spec.rs` |
| 2. Floor plan rules | `plan.rs`, `geometry.rs`, `regions.rs` | `tests/plan.rs`, `tests/regions.rs` |
| 2b. Floors and doorways | `floors.rs`, `doorways.rs` | `tests/floors.rs` |
| 3. Area, pattern, placing panels | `area.rs`, `pattern.rs`, `layout.rs` | `tests/straight_layout.rs` |
| 4. Packs and the whole calculation | `summary.rs`, `estimate.rs`, `settings.rs` | `tests/summary.rs`, `tests/cases.rs` |
| 5. Project files | `project.rs` | `tests/project.rs` |
| 6. What the editor does | `crates/app/src/plan_editor/state.rs`, `snap.rs`, `view.rs` | `tests.rs` in the folder named after each |
| 7. Editor screen | `plan_editor.rs`, `canvas.rs`, `outliner.rs`, `properties.rs` | |
| 8. Results screen | `panels.rs`, `preview.rs`, `calculation.rs` | `calculation/tests.rs` |
| 9. The page and saving | `app.rs`, `storage.rs` | |

`cargo doc --open` shows the code comments as web pages.

## Publish

The `Deploy` workflow publishes the app to GitHub Pages on each push to the main
branch. Enable it once in the repository: **Settings → Pages → Source: GitHub
Actions**.

## Licence

[MIT](LICENSE)
