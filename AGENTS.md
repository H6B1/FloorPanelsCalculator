# AGENTS.md: guide for LLMs and new contributors

Read this first, then [README.md](README.md) (what the app does, known bugs and
improvements), then the code. Where documents disagree, the code and its tests win.
(`CLAUDE.md` just points here.)

## 1. The product and its user

A hobby web app that counts click panels for a floor, with reuse of what is laid today.
The author's real case: an apartment where three rooms have the same panel floor (a
3-row pattern, joints at 0, 345 and 655 mm), one room has another floor, and they want
one common floor, reusing as many existing panels as possible, replacing broken ones and
buying only what is missing, with the result shown with and without reuse. Panels never
turn around (the locks face one way), so an offcut can only be reused in the same
orientation. Panel size, pack size and price are always user input.

Out of scope: ceramic tiles and grout, curved walls, several storeys, mobile apps (PC
first), login and server (storage is behind `storage.rs`, so one can be added).

## 2. How to work with the author

- English. The author sends short, numbered feedback and likes a **recommendation** per
  question rather than a survey. UI polish ideas go to the README's known-bugs list.
- **The assistant writes the code, the author reviews it.** Code is self-explanatory,
  with comments, and tests that explain behaviour. The author is learning Rust, so
  prefer plain code. Doc comments on every public item (`missing_docs` is a workspace
  lint).
- **Test layout:** behaviour tests live in `crates/core/tests/` and read as examples.
  Tests of private code are in a separate `tests.rs` next to the module (`foo.rs` plus
  `foo/tests.rs`); implementation files contain only `#[cfg(test)] mod tests;`.
- **Commit after each finished piece of work** (the author asked for this), message
  ending with the attribution line the harness gives. **Do not push** unless asked.
- Verify UI changes in a real browser before reporting (section 4). The author uses
  Brave and reviews with `trunk serve`.
- The author dislikes JavaScript; Rust is on purpose. Do not add JS or a bundler.
- Postponed on purpose, do not install unprompted: `no-mistakes`, `unslop`,
  `impeccable` (UI design skills; web only, one installs a hook and has telemetry).
- User data in the repo root (`floor-project.json`, `buggy_plan.json`) is untracked and
  belongs to the author: do not commit or delete it. Good fixtures.

## 3. Commands

Arch Linux, Rust from pacman, `rust-wasm`, `trunk` 0.22, edition 2024, resolver 3.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
(cd crates/app && trunk build --release)          # or: trunk serve --open
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p floor-core
```

When grepping test output for failures use `[1-9][0-9]* failed` (a plain "failed"
matches "0 failed"). Release profile is size optimised (`opt-level "z"`, lto).
Dependencies: `leptos 0.8` (csr), `geo` (polygon boolean ops and buffer), `serde`,
`web-sys`, `js-sys`, `wasm-bindgen-futures`, `console_error_panic_hook`.

### Deployment

The `Deploy` workflow runs the tests and publishes the app to GitHub Pages on each push
to `main` or `master` (so after each merged pull request); the `CI` workflow checks
every pull request. Pages needs **Settings → Pages → Source: GitHub Actions** once, and
the build uses `--public-url "/<repository name>/"` because Pages serves from there.
This is the author's own hosted copy; the README only links to it.

## 4. Verifying the UI headlessly

There is no automated UI test; the scripts are throwaway. The method that works:

1. `trunk build --release --dist <tmpdir>` and serve with `python3 -I -m http.server`
   (or open the files through the script).
2. Launch `brave --headless=new --user-data-dir=<tmp> --remote-debugging-port=0
   --window-size=1600,900 --no-sandbox`, read the port from stderr, and drive it with a
   small Node script over the Chrome DevTools protocol (Node has a built-in
   `WebSocket`): `Page.navigate`, `Input.dispatchMouseEvent`, `Runtime.evaluate`,
   `Page.captureScreenshot`, `DOM.setFileInputFiles` (to open a project JSON),
   `Page.printToPDF` (the report; test with `printBackground:false` too).
3. Plain `brave --screenshot` and `--dump-dom` hang. Convert plan millimetres to screen
   pixels with the svg's `viewBox` and `getBoundingClientRect`. The first click snaps
   to the 10 mm grid, so coordinates come out about 10 mm off: not a bug.
4. Measure positions with `getBoundingClientRect` when judging alignment; do not trust
   the eye for 2 px differences.

## 5. Architecture

Cargo workspace, two crates. **All maths and rules are in `floor-core`; the app only
shows and edits.** `floor-core` has no UI code and compiles natively. All lengths are
**millimetres**, `f64`.

### 5.1 `crates/core` (`floor-core`)

| Module | Contents |
|---|---|
| `geometry.rs` | `Point`, `Rect` (x right, y **down**), `Mirror`, rotation, distances. `Point::tidy()` removes `-0`. |
| `panel.rs`, `pattern.rs` | `PanelSpec`; `StraightPattern` (row joint positions that repeat, negative rows allowed). |
| `settings.rs` | `Settings` (wall gap, spare %, min end piece, min row width, saw kerf), `Product`, `Price`, `PatternSpec`, `PatternKind` (Straight, Herringbone, Chevron, Custom), `StartCorner`. Currency is **not** here (browser preference). |
| `plan.rs` | `Plan` (outline, inner walls, openings, floors, existing floors) and `PlanPart` (Design, Existing, New: used for per-tab undo, `Plan::with_part_of`). |
| `regions.rs` | `regions(&Plan)`: outline minus thick inner walls (boolean ops). |
| `floors.rs`, `doorways.rs` | `Floor` and `Alignment::{Own, Continue(n), Existing(n)}`; floor strips under doors. |
| `existing.rs` | `ExistingFloor`, `lay_existing`, broken panels (named by grid row and column). |
| `area.rs`, `layout.rs`, `tiling.rs` | The area in the pattern frame; `lay_straight`; pattern units for the other patterns. |
| `reuse.rs` | The reuse engine: stay, lifted stock, buy. |
| `summary.rs`, `estimate.rs` | Spare and packs; `estimate()` the whole calculation, `Estimate.reuse`, `use_totals()`, `cut_groups()`. |
| `optimize.rs` | `best_start`, cut groups and use totals. |
| `project.rs` | `Project` JSON, `PROJECT_VERSION = 4`, `Background` picture. |

**`Plan` invariants:** a plan can never be invalid. Every mutating method clones,
changes, validates, then commits, and a refused change returns `PlanError` and leaves
the plan untouched. Deserialisation runs the same validation.

**Regions** are derived, never stored. A floor refers to a region by a **seed point**
inside it. Doors do not join regions; a door's floor strip does (one floor on both
sides: whole strip; different floors: halves split at the wall centre).

### 5.2 `crates/app` (`floor-app`, Leptos 0.8 client-side)

| Module | Role |
|---|---|
| `app.rs` | Header (tabs, Project and settings dropdowns), loads and autosaves the project (debounced), hosts the screens. Tab switch resets tool, selection and draft, and sets the editor's `geometry_editable` and undo `scope`. |
| `plan_editor.rs` + folder | The three drawing tabs are one `PlanEditor` with `EditorMode::{Design, Existing, New}` over **one shared `EditorState`**. `state.rs` is pure (plan, draft, tool, selection, per-tab history, drags; most behaviour is tested here), plus `canvas.rs`, `outliner.rs`, `properties.rs`, `snap.rs`, `view.rs`, `picture.rs`, `pattern_editor.rs`, `labels.rs`. |
| `panels.rs` | Summary tab: totals boxes, cut list, comparison bar, export. |
| `preview.rs`, `report.rs` | The result picture (After / Compare, highlight of cut panels); the printable report and its options. |
| `background.rs` | Picture loading (downscaled to 2000 px, JPEG data URL) and its properties. |
| `calculation.rs`, `units.rs`, `preferences.rs`, `storage.rs`, `field.rs`, `zoom_buttons.rs`, `settings_dialog.rs` | Text and number parsing, units, preferences (units and currency, browser only), `localStorage` and file access, shared components. |

**Pattern:** components only forward events to `EditorState` methods and draw its
state, so behaviour is testable without a browser. `EditorState::edit(closure)` is the
single door for plan changes (history, message on refusal, valid selection).

**Per-tab undo:** each history step records the tab (`PlanPart`) that made it; undo and
redo only act on the current tab's steps and swap in just that part of the plan. An
undo that would make the plan invalid is refused with a message.

**Edit lock:** after tab 1 walls, outline, doors, windows and the picture cannot be
picked up or deleted (`geometry_editable`).

## 6. Domain rules and constants

- **Patterns:** a list of row joint positions that repeats. `FromFirstRow` numbers are
  positions; `FromPreviousRow` numbers are steps (`0 345 310` gives joints at 0, 345,
  655, then it restarts). Positions wrap modulo the panel length.
- **Pattern frame:** layout happens with rows left to right and later rows downward.
  The area is rotated by minus the row direction, then mirrored. `StartCorner` is as
  seen on the plan. To draw: undo the mirror, then rotate by the direction.
- **Cutting:** panels sit on a grid by multiplication; each is intersected with the area
  (parts under 1 mm² are dropped); one panel can give two pieces. Wall gap (default
  5 mm) is a negative buffer. Warnings: a cut piece shorter than the minimum end piece
  (300 mm), a piece narrower than the minimum row width (50 mm). `MAX_PANELS = 20 000`.
- **Packs:** spare = `ceil(panels * spare% / 100 - 1e-9)` per product, packs =
  `ceil((panels + spare) / per_pack)`. Price per pack, or per m² of **bought** area.
  Floors with an equal product share packs.
- **Alignment:** `Own` starts at the natural origin of the area plus shift;
  `Continue(j)` is laid as if part of floor j (its panel, pattern, corner and grid);
  `Existing(n)` follows an existing floor's grid, panels and pattern, so its panels can
  stay; it keeps its own price.
- **Reuse (straight rows only):** a planned panel at exactly the position of an
  unbroken existing panel stays. Other unbroken pieces are lifted into stock; a stock
  piece serves a planned piece if big enough with factory edges where it clicks into a
  neighbour (left to left, right to right, never turned). Leftovers after a saw cut go
  back to stock when both sides are at least the minimum row width. Big pieces first,
  least waste wins. A planned piece that is not a plain rectangle needs a whole panel.
  Broken panels are never reused. Other patterns are counted without reuse.
- **Cut list:** panels that stay in place are not listed (they were cut long ago).
- **Editing constants:** grid 10 mm, **Shift** = precise (1 mm), angles never finer than
  0.5°, magnets and guides in `snap.rs`, zoom 1 m to 200 m view width.
- **Colours:** stays green, reused blue, new brown; broken red with a cross; offcuts
  faint red.

## 7. File format (version 4)

```json
{ "version": 4,
  "plan": { "outline": [{"x":0,"y":0}], "inner_walls": [], "openings": [],
            "floors": [], "existing": [] },
  "settings": { "wall_gap_mm": 5, "spare_percent": 5, "min_piece_mm": 300,
                "min_row_width_mm": 50, "saw_kerf_mm": 2 } }
```

`background` (the picture: data URL, position, width, opacity, visibility) is left out
when there is none.

Optional fields use `#[serde(default)]` (the picture's `visible` and `base_width_mm`
too), so adding one does not change the version. Unknown fields are ignored. Versions 1
to 3 are refused on purpose. `crates/core/tests/cases/*.json` are language-independent
examples with hand-checked expected results, run by `tests/cases.rs`; add a case by
adding a file. Keep test numbers hand-checkable (1000 x 200 mm panels, a 6010 x 2010 mm
plan).

## 8. Pitfalls learned the hard way

- **Boolean ops:** polygons must be consistently wound (`orient`), also after
  mirroring, or overlaps cancel in a union. `use geo::Area as _;` where our `Area` is
  in scope.
- **Leptos:** a `Memo` notifies only when its **value** changes, so anything that must
  rebuild a view (units, currency, picture visibility, hidden openings) has to be part
  of the memo's value. `.into_any()` for branches; `prop:value` for inputs that must
  update; closures for `on:` must be `'static`; edition 2024 needs `+ use<..>` on some
  `impl IntoView` returns; `Rc` cannot go into a view closure (use `Arc`). Use
  `event.current_target()`, not `target`, when the handler's element has children.
  All three drawing tabs stay mounted, so DOM queries must account for hidden ones.
- **CSS:** `[hidden]` is overridden by `display: grid/flex` unless
  `[hidden]{display:none !important}` (present). Drawings set
  `* {vector-effect: non-scaling-stroke}`, turned off for elements measured in mm.
  Browsers drop background colours when printing unless `print-color-adjust: exact`.
  Elements of different kinds in one toolbar need an explicit height or the row grows.
- `rustfmt` reflows code, so scripted replacements that depend on exact formatting fail
  silently: read the current text first.
- `-0` is normalised with `Point::tidy`, `snap::round_*` and number formatting.
- Existing-floor removal also frees the floors that followed it; remember that when
  touching undo.

## 9. Design history (so old ideas do not come back)

The project started room oriented, then became surface oriented: outline plus inner
walls give regions (derived), floors (objects) cover regions. Dropped: room statuses
(new / keep / lift / ignore) and a reference room; "panel series" merged into **Floor**;
room dividers; the first rectangle calculator tab; currency in project settings (now a
browser preference). Milestones are all done up to a four-tab interface with reuse,
all patterns, per-tab undo, a printable report and a background picture; what is left
is in the README's known bugs and improvements.

Interpretation choices that may need re-checking with the author: "Metric system" in
the settings was read as the choice of length unit (mm, cm, m, in); "Shift … add it to
the wall also" as precise placement everywhere; a third settings item was never
specified.

## 10. Where the tests are

`floor-core` (about 150): `tests/plan.rs`, `floors.rs`, `straight_layout.rs`,
`patterns.rs`, `regions.rs`, `existing_floors.rs`, `reuse.rs`, `best_start.rs`,
`project.rs`, `summary.rs`, `panel_spec.rs`, `start_corner.rs`, `cases.rs`. `floor-app`
(about 150): `plan_editor/state/tests.rs` (editor behaviour, history), `snap`, `view`,
`picture`, `calculation`, `units`, `preferences`, `preview`. Leptos components are not
unit tested; their behaviour is checked through `EditorState` and in a browser.
