# Floor Panels Calculator

Work out how many click panels a floor needs.

**Status:** early development (milestone 2).

- **Floor plan:** draw rooms with walls at any angle, add doors and windows.
  Not saved yet.
- **Rectangle calculator:** panels and packs for one rectangular room, without
  reusing offcuts. It does not use the floor plan yet.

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

## Reading the code

Start with the tests, which show how each part behaves.

| Step | Code | Tests |
|------|------|-------|
| 1. Panel product | `crates/core/src/panel.rs` | `crates/core/tests/panel_spec.rs` |
| 2. Room, pattern, placing panels | `room.rs`, `pattern.rs`, `geometry.rs`, `layout.rs` | `crates/core/tests/straight_layout.rs` |
| 3. Counting packs | `summary.rs` | `crates/core/tests/summary.rs` |
| 4. Reading the form | `crates/app/src/calculation.rs` | `crates/app/src/calculation/tests.rs` |
| 5. Calculator screen | `calculator.rs`, `preview.rs` | |
| 6. Floor plan rules | `crates/core/src/plan.rs` | `crates/core/tests/plan.rs` |
| 7. What the editor does | `crates/app/src/plan_editor/state.rs`, `snap.rs`, `view.rs` | `tests.rs` in the folder named after each |
| 8. Editor screen | `plan_editor.rs`, `canvas.rs`, `sidebar.rs` | |

`cargo doc --open` shows the code comments as web pages.

## Publish

The `Deploy` workflow publishes the app to GitHub Pages on each push to the main
branch. Enable it once in the repository: **Settings → Pages → Source: GitHub
Actions**.

## Licence

[MIT](LICENSE)
