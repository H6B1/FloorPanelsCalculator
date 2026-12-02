# Floor Panels Calculator: specification

Status: **draft v0.6** (milestone R2.2). Milestones: [docs/milestones.md](docs/milestones.md)

Proposals from v0.3 were accepted on 2026-11-30. Open points are in section 16.

## 1. Goal

An open-source hobby app that calculates how many **click panels** are needed for a
floor.

- Smallest useful version: *"I can calculate how many panels I need for my floor."*
- Published on GitHub, with the possibility to host it.
- Works with any panel; all values are entered by the user.
- Documented and covered by tests, so it can be rewritten in another language later
  (for example for better mobile support).
- Out of scope: ceramic tiles, curved walls.

## 2. Terms

| Term          | Meaning                                                                  |
|---------------|--------------------------------------------------------------------------|
| Panel         | One physical click panel, placed as an object on the plan                |
| Piece         | The part of a panel that is actually used after cutting                  |
| Offcut        | The remaining part of a cut panel                                        |
| Pattern unit  | A group of one or more panels that repeats                               |
| Repeat offset | One of two X/Y vectors that say where the next copy of the unit goes     |
| Factory edge  | An uncut edge that still has its click lock                              |
| Layout        | The arrangement of panels on the floor                                   |

## 3. Core concept: a panel is an object

- The room outline does not change the panel. It only decides which part is visible.
- The part inside the floor area is shown normally; the offcut is faint red.
- Counting, excluding, marking as broken and reusing all work on these objects.

## 4. Scenarios

1. **New floor.** Draw rooms, enter the panel, choose a pattern, calculate.
2. **Extension.** Keep laid rooms untouched and continue their pattern into new rooms.
3. **Merge and reuse.** Some rooms are re-laid and their panels reused. Example: rooms
   A, B and C share a panel floor and D has a different floor. A is kept; B, C and D
   are laid to match A, using panels lifted from B and C plus new ones.

The user chooses for each room whether it is kept or re-laid. If two kept rooms do not
line up with each other, the app does not try to fix it.

## 5. Floor plan

- One project has one floor plan: rooms, walls and doors.
- Walls are drawn by clicking points; lengths and angles can be typed exactly.
- Corners, walls, doors and windows can be dragged. Dragging a wall makes the room
  larger or smaller and keeps the angles.
- Doors and windows show a preview with the distance to both neighbouring walls
  before they are placed; the distance to the closest corner can be typed.
- Walls are straight. Angles are usually 90 degrees but can be anything.
- **Doors** are openings in walls with a position and width. A panel passing through a
  doorway is one panel and is not cut in half there.
- **Windows** are visual only, for orientation.
- Doors and windows are drawn with a quarter-circle swing. The hinge side and the
  opening direction can be changed.
- No room dividers.

Rooms connected by a door form one floor area with one shared layout
there. A door opening includes the floor strip through the wall (wall thickness). Each
room can otherwise have its own pattern alignment.

## 6. Layers: existing and target

The walls are drawn once. On top of them are two panel layouts:

- **Existing:** panels as laid today, including which panels are **broken**.
- **Target:** the planned floor.

Each room has a status in the target layout:

| Status | Existing panels      | Counted | Can be alignment reference |
|--------|----------------------|---------|----------------------------|
| Keep   | Stay in place        | No      | Yes                        |
| Re-lay | Lifted for reuse     | Yes     | No                         |
| New    | None of this product | Yes     | No                         |
| Ignore | Not relevant         | No      | No                         |

A new-floor project uses only the target layout.

The existing and the target layout of a room share one pattern grid when the plan has a
**reference room**: a kept room whose existing floor defines where rows and joints are.
Every laid room then continues that grid. The position of the real pattern in the
reference room can be corrected by two shifts (along and across the rows).

## 7. Material

Entered by the user before the layout is created:

- Panel length and width (mm).
- Panels per pack. m² per pack is calculated and shown, to compare with the label.
- Price per pack or per m², with a currency chosen from a list. No currency conversion.

## 8. Patterns

Version 1 targets **straight**, **herringbone**, **chevron** and **custom**. Adding a
pattern later must not require changing the calculation engine.

Every pattern is a **pattern unit plus two repeat offsets**. A panel
shape is a polygon, which covers the angled ends of chevron. Herringbone and chevron
may need left and right panel variants.

### Custom pattern editor

1. Drag panels into place with magnetic snapping.
2. Overlaps and gaps are highlighted.
3. Confirm the group; it then behaves as one element.
4. Set the pattern's X and Y repeat offsets, with magnetic snapping and a live preview.

### Alignment

The user can move the whole pattern in a room, or align it to a reference room so that
it continues from there.

### Reference example

A 3-row pattern; each offset is relative to the previous row, in the same direction:

Offsets can be entered **from the previous row** or **from the first row**.

| Row | Joint position |
|-----|----------------|
| 1   | 0 cm           |
| 2   | 34.5 cm        |
| 3   | 65.5 cm (34.5 + 31) |
| 4   | 0 cm, the unit repeats |

## 9. Calculation

### Settings

| Setting                  | Default | Note                                    |
|--------------------------|---------|-----------------------------------------|
| Wall gap                 | 5 mm    | Check the panel manufacturer's minimum  |
| Minimum end piece length | 300 mm  |                                         |
| Saw cut width       | 2 mm | Lost material per cut             |
| Minimum row width   | 50 mm |                                   |
| Spare percentage    | 5 %   | Added before rounding up to packs |

### Counting

- Each panel in the layout produces one required piece.
- **Without reuse:** every required piece uses a new panel.
- **With reuse:** a piece may come from an offcut or a lifted panel.

### Reuse rules

- Panels are never turned around, so the locks always face the same way.
- A source can serve a piece only if it is large enough and has factory edges on every
  side where the piece needs to click into a neighbour.
- Lifted pieces that are already cut can be reused under the same rule.
- Broken panels are never reused.
- What is left of a source can be used again.
- The matching is a heuristic: a good result, not a proven optimum.
- Version 1 reuses straight and custom row patterns. Herringbone and chevron are
  counted without reuse.

### Updating

Marking or unmarking broken or excluded panels recalculates the result. Nothing has to
be drawn again.

### Best and recommended layout

For a layout that is not fixed to a reference room, the app tries several start
positions and reports:

- **Fewest panels:** the lowest panel count found.
- **Recommended:** the lowest count that also satisfies the minimum piece sizes.

## 10. Results

Shown **with** and **without** reuse:

- Panels needed, new panels to buy, reused panels.
- Floor area covered and area bought.
- Packs and total price.
- Warnings, for example pieces shorter than the minimum.
- The plan with offcuts in faint red.

## 11. UX

- Steps along the top: **Plan → Material → Pattern → Existing → Target → Results**.
- Large drawing area in the centre, tools on the left, properties on the right.
- Pan and zoom, snapping, undo and redo.
- Clicking a panel allows marking it as broken or excluded.
- The Existing step is skipped for a new floor.

## 12. Technology

- **Rust**.
- **Leptos** (client-side) for the UI, with HTML, CSS and SVG for the drawing editor.
  Compiled to WebAssembly with Trunk and hosted as a static site (GitHub Pages).
- A workspace with two crates:
  - `floor-core` (`crates/core`): geometry, patterns, calculation, project file format. No UI code.
  - `floor-app` (`crates/app`): user interface.
- `serde` with a versioned JSON project file; `geo` for polygon
  operations.
- Projects saved in the browser, with file export/import.
- Internal unit: millimetres. Interface language: English.
- PC first. Mobile is a low priority.

## 13. Login

The application should eventually require **authentication and authorization**.

Not in the first versions, because it needs a server and a database.
Project storage sits behind an interface, so a server (for example in Rust with `axum`)
can be added later without changing the core.

## 14. Quality, licence and milestones

- Unit tests for `core`.
- Calculation test cases stored as language-independent files (input and
  expected result), so a rewrite can be checked against them.
- Documentation in `README.md` and `docs/`; GitHub Actions for tests and
  deployment.
- **MIT licence:** anyone may use, change and share the code, even
  commercially, if they keep the copyright notice. There is no warranty.

### Milestones

The current plan is in [docs/milestones.md](docs/milestones.md); the table below is the original one.

| # | Result |
|---|--------|
| 0 | Project skeleton, tests in CI, empty app running in the browser |
| 1 | `core`: rectangle room, straight pattern, panel and pack count, tests; simple on-screen preview |
| 2 | Floor plan editor with rooms, doors and windows |
| 3 | **First usable version:** material, straight pattern in any room shape, row direction, offcuts, packs, price, save/load |
| 4 | Custom pattern editor |
| 5 | Room status (new, keep, lift and lay again, ignore), existing floor, pattern continuing from a kept room |
| 5b, 6 | **Replaced** by the surface redesign in [docs/surfaces.md](docs/surfaces.md) (milestones R1 to R4) |
| 6 | Reuse, broken panels, with/without comparison |
| 7 | Herringbone and chevron |
| Later | Login and server, mobile |

## 15. Development tools (postponed until needed)

- [no-mistakes](https://github.com/kunchenguid/no-mistakes) (MIT): a local git gate
  that runs AI review, tests, docs and lint before pushing and opening a pull request.
  Needs a GitHub repository.
- [unslop](https://github.com/heydamir/unslop) (CC BY 4.0, attribution required): a
  skill that restyles web UI to look less generic.

## 16. Way of working

- The assistant writes the code; the author reviews it.
- Code is self-explanatory, with comments and tests that explain its behaviour.
- Behaviour tests live in `crates/core/tests/` and read as examples.
- Tests of private code live in a separate `tests.rs` file next to the module.
- Implementation files contain no test code, only the `mod tests;` line.

## 17. Open questions

See the end of [docs/surfaces.md](docs/surfaces.md): the project is being turned from room oriented into surface oriented.
