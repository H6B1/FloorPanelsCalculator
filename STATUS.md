# Floor Panels Calculator: status for a new session

Written on 2 December 2026, at commit `d36cb14` (branch `master`, no git remote).
**Purpose:** give a new LLM (or a new person) everything needed to continue the work
without the earlier conversation. Read it first, then the code.

**Which document wins** when they disagree: this file, then `docs/surfaces.md`
(the design), then `README.md`. `IDEA.md` is the original specification and is **partly
out of date** (see section 11); do not trust its sections 4 to 6 and 9 to 11 where they
talk about "rooms", "statuses" or a "reference room".

Contents: 1 the product, 2 how to work with the author, 3 environment and commands,
4 architecture, 5 domain rules and constants, 6 the user interface, 7 the file format,
8 what has been done, 9 what changed on the way, 10 known limits, 11 the state of the
documents, 12 what to do next (R3, R4), 13 pitfalls learned the hard way, 14 test
inventory.

---

## 1. The product

An open-source hobby web app (MIT licence, copyright line "H6B1") that calculates how
many **click panels** (laminate/vinyl planks with locking edges) are needed for a floor:
panels, cuts, spare panels, packs and price. Everything runs in the browser; there is no
server and no login. It is meant to be published on GitHub and hosted on GitHub Pages
(workflows exist but have never run: there is no GitHub repository yet).

The author's own use case, which drives the design:

- An apartment with several rooms. Three rooms already have the same panel floor
  (a 3-row pattern: joints at 0, 345 and 655 mm from the row start; the author said
  "34.5 cm" then "31 cm" relative to the previous row), a hall/other room has a different
  floor. They want one common floor.
- Reuse the panels already laid: keep one room as is, lift panels from others, replace
  broken panels, and buy only what is missing. The app must show the result **with and
  without** reusing existing panels, because some panels are broken or already cut.
- Panels never turn around (locks always face one way), so an offcut can only be reused
  in the same orientation.

Out of scope (decided): ceramic tiles/grout, curved walls, several storeys (one level per
project), pillars/free-standing obstacles for now, login/server for now, mobile apps
(PC first; touch-friendly where cheap).

Panel dimensions, pack size and price are **always user input** (nothing is hard coded;
1285 x 192 mm, 8 per pack = 1.97 m² is only the starting example).

## 2. How to work with the author

- Language: English. The author writes short, numbered bug lists and answers questions
  with short numbered replies. They like a recommendation per question.
- **The assistant writes the code, the author reviews it.** Code must be
  self-explanatory with comments and tests that explain behaviour (the author is
  learning Rust). Docs comments on every public item (`missing_docs` is a workspace lint).
- **Test layout rule:** behaviour tests live in `crates/core/tests/` and read as
  examples. Tests of private code live in a separate `tests.rs` file next to the module
  (`foo.rs` + `foo/tests.rs`), and implementation files contain only
  `#[cfg(test)] mod tests;`.
- **Commit only when asked.** The author says things like "commit and proceed". Commit
  messages end with the attribution line given by the harness. Do not push (no remote).
- Prefer to build, verify in a browser, then report; the author reviews by running
  `trunk serve`. The author's default browser is Brave. A plain `http://` URL must be
  used (`https://` hangs).
- The author dislikes JavaScript; Rust was chosen on purpose. UI is Leptos (Rust).
- Tools discussed and **postponed on purpose** (do not install unprompted):
  `no-mistakes` (git gate, needs a GitHub repo), `unslop` and `impeccable` (UI design
  skills; web-only, impeccable installs a hook, downloads a binary and has telemetry on
  by default). Revisit when the UI is finished and a GitHub repo exists.
- The author's saved project `floor-project.json` (untracked, repo root) is a real
  6-corner outline with inner walls; it was saved from the app. It is user data: do not
  commit or delete it without asking. It is a good fixture idea. `bugs.md` is an empty,
  tracked file created by the author (the bug lists are pasted in chat instead).

## 3. Environment and commands

- Arch Linux, Rust 1.100.1 from pacman (no `rustup`), package `rust-wasm` for the
  `wasm32-unknown-unknown` target, `trunk` 0.22.2 (downloads `wasm-bindgen` and
  `wasm-opt` itself). No `gh` CLI. Edition 2024, resolver 3.
- Run: `cd crates/app && trunk serve --open` (http://localhost:8080).
- Checks (CI runs the same): `cargo fmt --all --check`,
  `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked`,
  and `trunk build --release` in `crates/app`.
  `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps -p floor-core` also passes.
- Release profile is size optimised (`opt-level "z"`, lto). Wasm is about 0.7 MB.
- Key dependencies: `leptos 0.8` (csr), `geo 0.34` (polygon boolean ops and buffer, via
  i_overlay), `serde`/`serde_json`, `web-sys`, `js-sys`, `wasm-bindgen-futures`,
  `console_error_panic_hook`. The crate is named `floor-core` (a crate called `core`
  would clash with Rust's own).
- **How the UI was verified** (scripts are not in the repo; they lived in a temporary
  folder): build to a scratch folder with
  `trunk build --release --dist <dir>`, serve it with `python3 -I -m http.server`, and
  drive headless Brave through the Chrome DevTools protocol from a small Node script
  (Node 26 has a built-in `WebSocket`): launch `brave --headless=new
  --user-data-dir=<tmp> --remote-debugging-port=0`, read the port from stderr, then use
  `Page.navigate`, `Input.dispatchMouseEvent`, `Runtime.evaluate`,
  `Page.captureScreenshot`, `DOM.setFileInputFiles`. Plain `brave --screenshot` and
  `--dump-dom` hang; Firefox `--headless --screenshot` captures before WebAssembly has
  started unless a slow image delays the load event. Convert plan millimetres to screen
  pixels using the svg's `viewBox` and `getBoundingClientRect`.

## 4. Architecture

Cargo workspace, two crates. **All maths and rules are in `floor-core`; the app only
shows and edits.** `floor-core` has no UI code and compiles natively, so everything is
unit-testable. All lengths are in **millimetres** internally; coordinates are `f64`.

### 4.1 `crates/core` (`floor-core`, about 2.6k lines of source, 111 tests)

| Module | Contents |
|---|---|
| `geometry.rs` | `Point`, `Rect` (x right, y **down**), `Mirror`, `rotate`, `distance_to_segment`, `segments_touch`, `EPSILON_MM = 1e-6`. `Point::tidy()` rounds to 0.001 mm and removes `-0`. |
| `panel.rs` | `PanelSpec::new(length, width, per_pack)` validated; pack area. |
| `pattern.rs` | `StraightPattern`: row joint positions (list that repeats). `new(positions)`, `from_steps(steps)` (cumulative), `offset_for_lattice_row(i64)` (negative rows allowed). |
| `settings.rs` | `Settings` (project rules: wall gap, spare %, min end piece, min row width), `Product` (length, width, per pack, `Option<Price>`), `Price{amount, per: PriceUnit}`, `PatternSpec` (offsets, `OffsetMode`, row direction, `StartCorner`), `StartCorner::mirror(direction)`. Currency is **not** here (see 4.2). |
| `plan.rs` | `Plan` = `outline: Vec<Point>` + `inner_walls` + `openings` + `floors`. See below. |
| `regions.rs` | `regions(&Plan) -> Vec<Region>`; `Region{shape: Polygon, area_mm2, label_point}`, `contains`, `rings`. |
| `floors.rs` | `Floor{name, regions: Vec<Point> (seeds), product, pattern, alignment, shift}`, `Alignment::{Own, Continue(usize)}`. |
| `doorways.rs` | `doorway(plan, opening)`: floor strip under a door in an inner wall, plus two side points. |
| `area.rs` | `Area`: the polygon(s) panels are laid on, in the **pattern frame** (see 5.2). `from_shape(shape, gap, direction, mirror)`. |
| `layout.rs` | `lay_straight(area, spec, pattern, origin) -> Layout`; `PlacedPanel{row, lattice_row, column, panel: Rect, pieces}`; `Piece{outline, bounds, area_mm2}`; `Warning`; `natural_origin`; `MAX_PANELS = 20_000`. |
| `summary.rs` | `Summary::new(spec, panels, cut, floor_area_mm2, spare%)`: spare = `ceil(panels * spare / 100 - 1e-9)`, packs = `ceil((panels+spare)/per_pack)`. |
| `estimate.rs` | `estimate(&Plan, &Settings) -> Result<Estimate, EstimateError>`: the whole calculation (see 5.5). |
| `project.rs` | `Project{plan, settings}`, JSON with a `version` (`PROJECT_VERSION = 3`), `to_json`, `from_json`. |

**`Plan` invariants.** A `Plan` can never be invalid: every mutating method clones,
changes, calls `validate()` and only then commits (`change` / `change_keeping_openings`).
A refused change returns `PlanError` and leaves the plan untouched. Deserialisation
(`#[serde(try_from = "PlanData")]`) runs the same validation. Contents:

- `outline`: one closed simple polygon (the **inner face of the outside walls**, wall
  thickness ignored). Methods: `create_outline` (only if none), `remove_outline`
  (keeps floors but clears their region seeds), `insert_corner(wall, along)`,
  `remove_corner` (refused if doors/windows touch the two walls, or only 3 corners left),
  `move_corner`, `move_outline_wall(wall, distance)` (neighbours keep their direction;
  refuses to turn a wall around).
- `inner_walls: Vec<InnerWall{start, end, thickness_mm}>` (default 100 mm, max 1000 mm,
  min length 10 mm, both ends must be inside or on the outline). Methods
  `add/set/remove_inner_wall`.
- `openings: Vec<Opening{kind: Door|Window, host: WallRef, offset_mm, width_mm,
  flip_hinge, opens_out, floor_side_a, floor_side_b}>`. `WallRef::Outline(i)` (wall i
  runs from corner i to corner i+1) or `WallRef::Inner(i)`. Openings on one wall may not
  overlap or stick out. When a wall changes, doors keep their distance to the end that did
  not move and slide along if the wall got shorter. `swing()` gives the quarter-circle
  geometry (`Swing{hinge, closed, open}`).
- `floors: Vec<Floor>`: `add_floor`, `set_floor`, `remove_floor` (renumbers `Continue`
  references), `assign_region(region_index, Option<floor_index>)` (a region has at most
  one floor), `floor_covering(&Region)`. Validation rejects `Continue` loops or bad
  indices (`PlanError::BadAlignment`).
- Wall geometry: `Wall{start,end}`, `length`, `point_at`, `normal()` = `(-dy, dx)/len`
  (this is **side A** of a wall; side B is the opposite), `distance_along`, `angle_deg`.

**Regions** come from boolean ops (`geo`): outline polygon minus the union of thick
inner-wall rectangles (a wall end that touches the outline or another wall is lengthened
so no gap is left). Doors do **not** join regions. Regions smaller than 100 mm² are
dropped; they are sorted by (min y, min x) so numbering is stable. A floor refers to a
region by a **seed point** inside it, not by index, so it survives moving walls (if a
wall is dragged across the seed, the floor covers another region or none).

### 4.2 `crates/app` (`floor-app`, about 4.5k lines of source, 100 tests)

Leptos 0.8 client-side app. Entry `main.rs` -> `app.rs`.

| Module | Role |
|---|---|
| `app.rs` | Header (title, two tabs, New project, Open file, Save to file, settings gear), loads the stored project and preferences, autosaves, hosts both screens (both stay mounted; one is `hidden`). |
| `plan_editor.rs` + `plan_editor/` | Screen 1. `state.rs` (**pure** `EditorState`: plan, draft, tool, selection, undo history, drags; all editor behaviour, 54 tests), `snap.rs` (magnets, 0.5 degree angles, guides), `view.rs` (`ViewBox` zoom/pan, aspect follows the screen), `canvas.rs` (SVG drawing and mouse), `outliner.rs` (object list, foldable groups), `properties.rs` (variables of the selected object or tool; the biggest file). |
| `panels.rs` | Screen 2: rules form (wall gap, spare, min piece, min row width) and the results (`estimate` per change, only while visible). |
| `preview.rs` | Interactive results drawing (pan/zoom, offcuts red). `FIT_SPACE = 1.45`. |
| `calculation.rs` | Text <-> numbers: `number` (accepts `34,5`, rejects inf/nan), `number_list`, `whole_number`, `trimmed_to`, `FormValues` <-> `Settings`. |
| `units.rs` | `Units` (mm, cm, m, in): conversion and formatting only. |
| `preferences.rs` | `Preferences{units, currency}` and the `Prefs` signals shared through Leptos context (`prefs()`). |
| `settings_dialog.rs` | The gear window. |
| `storage.rs` | `localStorage` keys `floor-panels-calculator.project`, `.preferences`, `.unreadable` (a backup of a project that could not be read); file download as a `data:` URL; file reading. The only module that knows where data lives. |
| `field.rs`, `zoom_buttons.rs` | Shared small components (`Field`, `LengthField`, `ZoomButtons`). |

**Pattern for the editor:** the screen only forwards events to `EditorState` methods and
draws it, so behaviour is testable without a browser. `EditorState::edit(closure)` is the
single door for plan changes (history, message on refusal, selection kept valid).

**Settings vs preferences:** project **rules** (`Settings`) are saved in the project
file; **units and currency** are the person's preferences, kept in the browser only and
not in project files. Prices are typed in the preference currency; amounts are never
converted. Internally everything is millimetres; `LengthField` and the properties inputs
convert at the edge (`LengthField` holds millimetre text in its signal).

## 5. Domain rules and constants

### 5.1 Patterns

- A pattern is a list of row joint **positions** that repeats. `OffsetMode::FromFirstRow`:
  the numbers are the positions. `FromPreviousRow`: the numbers are steps, positions are
  their running sum (`0 345 310` -> joints at 0, 345, 655), and after the last row the
  list **restarts at the first position** (it does not keep adding up).
- Positions are taken modulo the panel length (negative and long offsets wrap).
- Row `r` of the pattern uses `offset_for_lattice_row(r)`. A room's first row can have a
  negative grid row when a shared grid starts above it.

### 5.2 The pattern frame, direction, start corner

All layout happens in a frame where rows run left to right and later rows stack
downward. `Area` is the floor shape transformed into that frame: rotate by
`-row_direction`, then `Mirror` (x and/or y negated), then orient polygons consistently.
`StartCorner::{TopLeft, TopRight, BottomLeft, BottomRight}` is defined **as seen on the
plan** and converted to a `Mirror` for the given direction (so it stays sensible at 90°).
Drawing a layout on the plan: undo the mirror first, then rotate by the direction
(`transform="rotate(dir) scale(sx sy)"` in `preview.rs`). `lay_straight` always starts
at the top-left of the area bounds in that frame (`natural_origin`) unless given an origin.

### 5.3 Laying and cutting

- Panels are rectangles placed on a grid by multiplication (no accumulating rounding).
  Each is intersected with the area (`geo` boolean op); parts under 1 mm² are dropped.
  A panel may give **two pieces** (for example across a notch): it still counts as one
  panel. `is_cut()` = pieces' area below the panel area minus 1 mm².
- **Wall gap** (default 5 mm) is a negative buffer of the area (mitred corners).
- Warnings: a **cut** piece shorter than the minimum end piece (default 300 mm; judged by
  the piece's bounding-box length) and a piece narrower than the minimum row width
  (default 50 mm). Warnings only; the layout is still calculated.
- Rows use the whole area bounding box; panels count even if only a sliver touches
  (above 1 mm²). `MAX_PANELS = 20 000` guards against mistyped units.

### 5.4 Floors, doors, alignment

- A **floor** covers regions and uses one product and one pattern. A region belongs to
  at most one floor. Floors with an equal `Product` (size, pack, price) share packs.
- **Floor under a door:** only doors in **inner** walls (an outside wall has no
  thickness). The strip is `door width x (wall thickness + 2 mm)`. Side A = the side the
  wall's `normal()` points to. If `floor_side_a` is ticked the strip joins the floor
  covering the region on side A; same for B. Both ticked and **same** floor: panels run
  through the door as one. Both ticked and **different** floors: the strip goes to side
  A's floor and a note is added to the estimate.
- **Alignment:** `Own` = starts at the natural origin of its own area, moved by `shift`
  (`x` along rows, `y` across). `Continue(j)`: the floor is laid **as if part of floor j**
  (follow the chain to the end): it takes over j's product, pattern, direction and start
  corner (its own are hidden in the UI and ignored) and the same grid origin
  (`natural_origin(j's area) + j's shift`). The existing floor is followed, not moved, so
  the result can differ from a freshly merged floor when j does not start in the corner a
  merged floor would.
- Unions of polygons need **consistently wound** polygons (`orient(Direction::Default)`);
  without it the boolean union cancels overlaps. This caused a real bug once.

### 5.5 `estimate()` pipeline

1. `regions(plan)`; errors `NoRegions` / `NoFloors`.
2. Owner floor of every region; note "Region N has no floor."
3. Door strips assigned to floors (5.4).
4. Per floor: effective source floor (`base_of`), `PanelSpec`, `StraightPattern`, union of
   its regions and strips, `Area`; note "<floor> covers no region." if empty.
5. Grid origins (5.4). 6. `lay_straight` per floor. 7. Group floors by product,
   `Summary` per product (spare % applies per product), cost: price per pack x packs or
   price per m² x **bought** m² (whole packs). Total cost is the sum of priced products
   (a note says if some product has no price).
- Result: `Estimate{floors: Vec<FloorEstimate>, products: Vec<ProductEstimate>, panels,
  cut_panels, spare_panels, packs, floor_area_m2, bought_area_m2, cost, notes}`.
  **No offcut reuse yet: every placed panel counts as one new panel.**

### 5.6 Editing constants (app)

Grid rounding 10 mm; **Shift = precise**: 1 mm steps for corners, new corners, inner walls
(new and dragged), doors/windows. Angles are never finer than **0.5°** (`MIN_ANGLE_DEG`),
also with Shift and when typed. Magnets: tolerance `view.width * 0.012` for picking,
`ANGLE_STEP` 45° pulls within 5°; a new wall also snaps parallel / at a right angle to
walls already there; ends snap to corners, wall ends and onto walls; dashed green guides
show alignment; a dragged inner wall lines its ends up with other ends. Zoom clamps
1 m to 200 m view width.

## 6. The user interface (what exists today)

Page is fixed height; only side panels scroll.

**Tab 1 "Floor plan"** (grid: toolbar, object list 14 rem, drawing, properties 19 rem):
- Tools: Select, Outline, Inner wall, Add corner, Door, Window; Undo, Redo. A project
  with no outline starts in the Outline tool. Only one outline can exist. Door/window
  tools are one-shot (after placing, Select + the new object selected). Wall tool stays.
- Select tool: click picks (priority: corner, inner-wall end, opening, wall, else the
  region under the mouse); drag moves it (corner, wall end, whole inner wall, outline wall
  = resize the room keeping neighbour directions, door/window along or to another wall).
  A whole drag is one undo step.
- **Right click (without moving) or Escape cancels**: drops a half-drawn shape, else puts
  the tool away, else clears the selection. Right-button drag pans; wheel zooms; Delete /
  Backspace deletes the selection (not in input fields). Zoom buttons (+, -, focus) are in
  the bottom right of the drawing.
- Object list groups (click the title to fold): Outline (with corners), Inner walls,
  Doors, Windows, Regions (with their floor), Floors (+ "Add floor" button).
- Properties: tool settings (typed outline walls by length and angle; wall thickness;
  door/window width and "from closest corner"), or the selected object. Floor properties:
  name, regions, product (length, width, per pack, price + per pack/m²), pattern (offset
  mode, row offsets text, row direction, start corner), alignment (own corner / continue
  another floor, shifts). Opening properties: distance from both wall ends, width, hinge
  side, opens-the-other-way, floor sides A/B (doors; marked A/B on the plan). Region
  properties: floor dropdown including "New floor...". A new floor copies the previous
  floor's product and pattern.
- Drawing: regions tinted per floor (6 tints) with labels, outline walls labelled
  `#n · length`, inner walls drawn at real thickness, door holes, quarter-circle swings,
  hover/selection highlights, door/window preview with distances to both ends (the closer
  one emphasised, green/red if allowed).

**Tab 2 "Panels and price"**: left a rules form (wall gap, spare %, min end piece, min
row width). Right a full-size interactive picture (drag, wheel, buttons; each visit
starts fitted with room for the overlays; the view is kept while editing the form) with
floating cards: totals (packs, price, panels, cut, spare, areas), tables (floors; products
with floors, packs, price), notes, and a ⚠ button whose popup (hover or click) lists
warnings. Offcuts are drawn faint red.

**Header:** New project (confirm), Open file (JSON), Save to file (download), settings gear
(units mm/cm/m/in, currency from a list of 9). Autosave to `localStorage` on every
change; a stored project that cannot be read is copied to the `.unreadable` key and a
message is shown.

## 7. File format (project JSON, version 3)

```json
{ "version": 3,
  "plan": { "outline": [{"x":0,"y":0}, ...],
            "inner_walls": [{"start":{...},"end":{...},"thickness_mm":100}],
            "openings": [{"kind":"door|window","host":{"outline":0}|{"inner":0},
                          "offset_mm":..,"width_mm":..,"flip_hinge":false,"opens_out":false,
                          "floor_side_a":false,"floor_side_b":false}],
            "floors": [{"name":"Floor 1","regions":[{"x":..,"y":..}],
                        "product":{"length_mm":..,"width_mm":..,"panels_per_pack":8,
                                   "price":{"amount":..,"per":"pack|square_metre"}|null},
                        "pattern":{"row_offsets_mm":[..],"offset_mode":"from_previous_row|from_first_row",
                                   "row_direction_deg":0,"start_corner":"top_left|top_right|bottom_left|bottom_right"},
                        "alignment":"own"|{"continue":0}, "shift":{"x":0,"y":0}}] },
  "settings": {"wall_gap_mm":5,"spare_percent":5,"min_piece_mm":300,"min_row_width_mm":50} }
```

Fields marked `#[serde(default)]` may be missing (swing flags, floor sides, `floors`,
`alignment`, `shift`, `start_corner`). Unknown fields are ignored (so older v3 files with
a `currency` field still load). `from_json` reads `version` first: versions 1 (rooms) and 2
(R1, no floors) are **refused** with a clear message; this was an explicit decision (only
the author used them). Any file that is not valid is refused (plan rules are re-checked).
`crates/core/tests/cases/*.json` are language-independent example projects with
expected results (`panels`, `cut_panels`, `spare_panels`, `packs`, `floor_area_m2`,
`cost`), run by `tests/cases.rs`; they exist so a rewrite in another language can be
checked. To add a case, add a file (the runner asserts at least 9 exist). Expected
numbers were calculated by hand.

## 8. What has been done (commits, oldest first)

| Commit | Milestone | Result |
|---|---|---|
| `f6a88db` | 0 | Workspace, `floor-core` with `PanelSpec`, Leptos skeleton, README, MIT licence, CI and Pages workflows. |
| `3a57a30` | 1 | Straight pattern in a rectangle, counting, warnings, SVG preview, units on fields, offset mode radio buttons. |
| `89dfae3` | 2 | Floor plan editor with rooms (polygons), doors, windows, undo, snapping. |
| `6092c16` | 3 | Panels cut to any room shape with `geo`, row direction, price and currency, save/load (browser + file), dragging corners/walls, door/window preview, swing arcs, warnings popup. |
| `a3e191b` | 5 | Room statuses (new/keep/relay/ignore) and a reference room. **Removed later.** |
| `a30f3d9` | R1 | Rebuilt around objects: outline with add/remove corners, inner walls with thickness, regions from walls, Blender-like layout (object list, properties), folding groups, interactive results picture with floating cards, right-click/Escape cancel. File v2. |
| `736069b` | R2 | Floors as objects, floor under doors, shared grids, per-product packs and price. File v3. |
| `d36cb14` | bug fixes | Settings window (units, currency), start corner, snapping to other walls and guides, 0.5° angles, Shift everywhere, zoom buttons bottom right, "continue" = adopt the other floor's panels/pattern/corner. |

Test counts at `d36cb14`: **211** (`floor-core` 111, `floor-app` 100). All checks pass.
Uncommitted: only the untracked `floor-project.json` (and this file once written).

## 9. How the design changed (so old text is not misleading)

1. Started as "room oriented": rooms were drawn polygons, each with panels. Replaced by
   **surface/floor oriented** after the author's bug list of 2 December (see
   `docs/surfaces.md`): outline + inner walls -> regions (derived) -> floors (objects)
   that cover regions.
2. The four room statuses (new / keep / lift and lay again / ignore) and the reference
   room were **dropped**. Author's simplified list of real actions:
   (1) no floor -> add new; (2) remove floor -> add new; (3) reuse existing and add new
   panels, with broken panels selectable: (3a) merge floors of 2+ rooms, (3b) replace
   broken floors. These map to R3 (section 12).
3. "Panel series" and "surface" were merged into one concept: **Floor** (named like Door
   and Window).
4. Doors are **holes in the wall** with a floor checkbox per side; room dividers were
   dropped; wall thickness exists for inner walls only (outside walls: inner face).
5. The first rectangle calculator tab was removed when the plan drove the calculation.
6. Currency moved from project settings to browser preferences.
7. "Floor" (geometry) in the engine was renamed `Area`; `Floor` now means the object.
8. The author's interpretation choices that may need re-checking: "Metric system" in the
   settings request was read as the choice of length unit (mm/cm/m/in); "Shift ... add
   it to the wall also" was read as precise placement everywhere; the third settings item
   ("??") is unspecified, the dialog has room for it.

## 10. Known limits and risks

Functional gaps (all planned unless noted):
- **No reuse of offcuts or existing panels**; the pack count is therefore on the high
  side. No existing-floor model, no broken-panel marking, no with/without comparison.
- Patterns: only straight rows with offsets. No custom pattern editor, no herringbone,
  no chevron (R4). `PlacedPanel` already has `lattice_row` and `column` (a stable name for
  a panel on its grid) meant for broken-panel marks.
- No "best / recommended layout" search (IDEA.md section 9), no cut list, no saw-kerf
  setting, no minimum row width enforcement beyond warnings.
- No dragging of a sample pattern to match a real floor (only typed shifts).
- Doors in outside walls have no floor strip. Pillars/free-standing walls inside the
  outline are not handled by pieces: `Piece` keeps only the exterior ring (holes ignored
  in drawing; areas are right).
- Floors refer to regions by a seed point; moving a wall across the seed silently
  changes which region a floor covers (a note appears if a region ends with no floor).
- Region/floor numbering is by list index (`Region 1`, `Floor 1`); regions can renumber
  when walls change.
- One project per browser (`localStorage`, last writer wins across tabs). No project
  name or list. Autosave happens on every change.
- Areas are always m² (even with inches). Wall labels in `#n` form overlap thick walls.
- Accessibility and touch are only partly handled (`touch-action: none` on drawings,
  pointer events); no mobile layout work beyond a media query.

Process gaps:
- **CI and Pages deployment have never run** (no GitHub repository). Workflow files use
  `actions/checkout@v4`, `dtolnay/rust-toolchain@stable`, `taiki-e/install-action@v2`
  (`trunk@0.22.2`), `upload-pages-artifact@v3`, `deploy-pages@v4`; branch triggers cover
  `main` and `master`. Pages needs "Source: GitHub Actions" enabled once.
- The browser verification scripts are not in the repo; there is no automated UI test.
- Nothing is stored server-side; login/authentication was requested for later (needs a
  server, probably Rust `axum`; storage is already behind `storage.rs`).

## 11. State of the documents

- `README.md`: up to date (what it is, run/check commands, reading order of code and
  tests, project files, licence).
- `docs/surfaces.md`: the design of the redesign plus decisions and a status section for
  R1, R2 and the editor/settings fixes. Mostly current; its milestone table (R1..R4) is
  still the plan.
- `IDEA.md`: **stale in places.** Still valid: goal, terms, material, quality and licence,
  technology (Rust/Leptos/geo), way of working. Stale: sections 4 to 6 (scenarios, "rooms",
  "layers existing and target", statuses), 9 (settings table lacks the new rules; reuse
  rules are still only a proposal and are the basis for R3), 10 results, 11 UX, 14
  milestone table (milestones 5, 5b and 6 were replaced). Its section 16 "Way of working"
  is accurate. Updating or retiring it is a to-do.

## 11b. Four tabs (9 Dec 2026, after R3-R5)

The app now has four tabs: **1 Plan design** (outline, walls, doors, windows, background picture),
**2 Existing floor** (floors laid today, broken-panel tool, live panels), **3 New floor** (planned
floors, rules form, live planned panels), **4 Summary** (totals, Plan/Today/Compare slider, "Summary
files..." dialog: JSON download and a printable report via the browser print window). The three drawing tabs are one
`PlanEditor` with `EditorMode::{Design, Existing, New}` sharing one `EditorState`. The background
picture is `Project.background` (data URL, shrunk to 2000 px, saved in the JSON; the file version
stays 4 because the field is optional). Door floor is automatic (see BUGS.md).

## 12. What to do next

Milestone plan and the reuse rules as built: `docs/milestones.md`. R3a-R3d (existing floors,
broken panels, reuse, with/without results) are built on top of `d36cb14`; file format is now v4
(older files are refused). New core modules `existing.rs` and `reuse.rs`; settings gained
`saw_kerf_mm`; sections 4, 5 and 7 of this file do not describe them yet. R2.2 (BUGS.md list: label sizes and direction, outside
labels for outline walls, plain object list, right-angle snap onto walls, start-corner dot and
row arrow on the plan) is done after `d36cb14`; `bugs.md` was replaced by `BUGS.md`.

### R3: existing floors, broken panels, reuse (the author's real need) - not started

Goal: given what is laid today and a planned floor, compute panels that **stay**, panels
taken from **stock** (lifted, unbroken, cut pieces and offcuts), and panels to **buy**,
shown **with and without** reuse side by side. Agreed rule for every position of the new
floor (from `docs/surfaces.md` section 5):

1. An unbroken existing panel already lying exactly there **stays** (no work, no cost).
2. Otherwise take a suitable piece from the **stock** (lifted unbroken panels and
   offcuts) if one fits.
3. Otherwise it is a **new panel**.

What must be designed (proposals, none agreed yet except where noted):
- **Existing floor object per region** (what is laid today): product, pattern, start
  corner, position of its pattern (typed shift **and** dragging a sample with snapping,
  agreed), and a set of **broken panels**. Attaches to regions (seeds), not to planned
  floors. It may reuse `Floor`'s pattern types. A planned floor that continues an existing
  one should be able to follow its grid (today `Continue` only refers to planned floors).
- **Marking broken panels:** click panels on the plan (select tool or a mode); name a
  panel by `(grid identity, lattice_row, column)` so marks survive moving walls; the author
  wants to change the broken set and recalculate without redrawing anything.
- **Stock matching** (heuristic, not optimal): panels are never rotated (locks face one
  way); a piece can serve a position only if big enough and it has factory edges on every
  side that clicks into a neighbour (in a straight pattern, the end cut off a row can
  start the next row; first version only along the panel length); the remainder of a
  source can be used again; add a saw-kerf setting (IDEA.md suggested 2 mm); broken panels
  never reused; lifted already-cut pieces allowed (author said "lets assume it could reuse
  cut panels").
- **Merging floors from 2+ rooms** (author's case A): keep the reference room, lift panels
  from other rooms, lay all rooms on the reference grid. **Replacing broken panels:** keep
  unbroken ones in place, replace broken positions.
- **Results:** two columns (with / without reuse) for panels to buy, packs, price, panels
  reused, panels kept; keep the existing "notes" and warnings; draw kept / reused / new
  panels in different colours.
- Edge: reuse across products only if the sizes match.
- Engine placement: new module(s) in `floor-core` (for example `existing.rs`,
  `reuse.rs`) with unit tests first, plus JSON cases in `tests/cases/` with hand-checked
  numbers; then UI (object list group "Existing floors", properties, canvas marks).
  File format will need version 4 (old v3 files can be migrated trivially if `existing`
  is optional with `#[serde(default)]`; the author accepted dropping old formats before,
  but ask).

### R4: more patterns - not started
Custom pattern (drag panels with magnetic snapping into a unit, confirm it as one
element, repeat it with two repeat vectors x/y, with snapping; the author's 3-row example
is the first test), herringbone, chevron. Design hint from `docs/surfaces.md`: every
pattern = a pattern unit plus two repeat offsets; panel shapes are polygons (chevron has
angled ends); herringbone/chevron may need left/right panel variants. Reuse for these is
limited (first version: count without reuse).

### Smaller items and decisions waiting
- Ask the author what the third settings item should be and confirm the two
  interpretations in section 9 point 8.
- Create the GitHub repository, run CI/Pages once, fix whatever fails, then consider
  `no-mistakes` (needs the repo) and a UI polish pass (`unslop`/`impeccable`, see
  section 2 for the cautions).
- Update or retire `IDEA.md` (section 11). Consider moving the CDP test scripts into the
  repo (for example `tools/ui-checks/`) if automated UI checks are wanted.
- Possible features mentioned but not scheduled: best/recommended start position search,
  cut list, wall thickness for outside walls and floor under outside doors, pillars,
  imperial areas (ft²), several projects, login/server, mobile app.

## 13. Pitfalls learned the hard way

- **Union/boolean ops:** polygons must be consistently oriented (`orient`) or overlaps
  cancel. Mirroring flips orientation, so orient after mapping coordinates.
- `use geo::Area as _;` is needed where our own `Area` type is in scope.
- Leptos: a `Memo` only notifies when its **value** changes; if a view must rebuild when
  a unit or currency changes, make that part of the memo's value (done in outliner and
  properties). `view!` fragments are fine; use `.into_any()` for branches; `prop:value`
  (not `value=`) for inputs that must update; `window_event_listener` for global keys;
  closures given to `on:` must be `'static`. Edition 2024 needs `+ use<>` on some
  `impl IntoView` returns. Events may be delegated, so check `preventDefault` effects
  (wheel prevent works in tests).
- CSS: `[hidden]` is overridden by `display: grid/flex` unless `[hidden]{display:none
  !important}` (present). Inside the drawings `*{vector-effect: non-scaling-stroke}` is set
  and is turned off for elements measured in millimetres (inner walls, holes, text).
- `rustfmt` reflows code, so scripted text replacements that depend on exact formatting
  can fail; edit the real current text. Shell `cd` persists between commands only in some
  cases; use absolute paths or subshells.
- The first click of a headless test snaps to the 10 mm grid (client coordinates are
  integers), so coordinates in UI checks come out about 10 mm off; this is not a bug.
- Do not treat `-0`: `Point::tidy`, `snap::round_*` and number formatting add `0.0` to
  normalise.
- Test data in `tests/cases` and `tests/floors.rs` use 1000 x 200 mm panels and a
  6010 x 2010 mm plan with a 100 mm wall at x = 4010 (left floor 3950 x 2000 mm from
  (5,5), right 1940 x 2000 mm); keep numbers hand-checkable when adding tests.

## 14. Test inventory

`floor-core` (111): `plan.rs` 33 (outline, corners, inner walls, openings, swing, nearest
wall), `floors.rs` 23 (regions<->floors, alignment, continue, products, price, door
strips), `straight_layout.rs` 19, `project.rs` 10, `regions.rs` 7, `panel_spec.rs` 6,
`summary.rs` 6, `start_corner.rs` 6, `cases.rs` 1 (runs the JSON cases).
`floor-app` (100): `plan_editor/state/tests.rs` 54, `snap/tests.rs` 18, `view/tests.rs` 9,
`calculation/tests.rs` 9, `units/tests.rs` 5, `preferences/tests.rs` 3,
`preview/tests.rs` 2. The Leptos components themselves are not unit tested; their behaviour
is checked through `EditorState` and, manually, in a browser.
