# Floor Panels Calculator

Work out how many click panels a floor needs.

**Status:** early development (milestone 0). The calculator does not work yet.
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

The page opens at <http://127.0.0.1:8080> and reloads when the code changes.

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

1. `crates/core/src/panel.rs`: the first piece of the engine.
2. `crates/core/tests/panel_spec.rs`: examples of how it behaves.
3. `crates/app/src/main.rs`, then `app.rs`: how the page is built.

`cargo doc --open` shows the code comments as web pages.

## Publish

The `Deploy` workflow publishes the app to GitHub Pages on each push to the main
branch. Enable it once in the repository: **Settings → Pages → Source: GitHub
Actions**.

## Licence

[MIT](LICENSE)
