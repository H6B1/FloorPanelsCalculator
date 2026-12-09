# Milestones

Current plan, written on 2 December 2026. It replaces the milestone table in
`IDEA.md` section 14. Design details are in [surfaces.md](surfaces.md).

| # | Result | State |
|---|--------|-------|
| 0 | Project skeleton, CI, empty app in the browser | done |
| 1 | `core`: straight pattern, panel and pack count, tests, preview | done |
| 2 | Floor plan editor: rooms, doors, windows | done |
| 3 | First usable version: material, any room shape, price, save/load | done |
| R1 | Surface redesign: outline, inner walls, regions, object list | done |
| R2 | Floors as objects, floor under doors, shared grids | done |
| R2.1 | Bug fixes (editor, settings) | done |
| R2.2 | Preview labels, calmer object list, right-angle snapping onto walls, start-corner dot and row arrow | done |
| R2.3 | Label rules (vertical walls left, horizontal on top, no overlap when zoomed out), saw-kerf setting | done |
| R3a | Existing floors attached to regions: product, pattern, typed shift, file format v4 (no migration) | done |
| R3b | Broken panels: "Broken panels" tool, red with a cross, recalculation | done |
| R3c | Reuse engine (`reuse.rs`): stay / lifted stock / buy, kerf, lock edges | done |
| R3d | Results with and without reuse side by side; stays green, reused blue, new brown | done |
| R3e | Drag a sample pattern onto the existing floor to set its shift | planned |
| R3f | Start-corner dot and arrow on the results picture | done |
| R4a | Custom pattern: unit plus two repeat vectors, editor with snapping, overlap and gap check | done |
| R4b | Herringbone and chevron (counted without reuse) | done |
| R5 | Best and recommended start position search ("Find best start" in floor properties), cut list on the results screen | done |
| R7 | Four tabs: plan design, existing floor, new floor, summary. Background picture (saved in the project), live panel preview per tab, before/after slider, JSON download and printable report (PDF through the browser's print window) | done |
| R6 | GitHub repository, CI and Pages run once, polish pass | planned |
| Later | Login and server, mobile | later |

## Decisions taken (2 December 2026)

1. Old project files are not migrated; format version 4 only.
2. An existing floor attaches to regions.
3. Broken panels are marked with a dedicated tool (red when on, bin icon).
4. The third item of the settings window is still unspecified.

## Reuse rules as built

- A planned panel at exactly the position of an unbroken existing panel (same rows,
  direction, start corner, size and cut) **stays**.
- Every other unbroken, rectangular existing piece is **lifted** and can serve a
  planned piece if it is big enough and has factory edges on every side where the new
  piece clicks into a neighbour. Sides are matched left to left, right to right;
  nothing is turned around. Leftovers (after a saw cut of the kerf width) go back to
  the stock when both sizes are at least the minimum row width (10 mm at least).
- Big pieces are placed first; the stock piece with the least waste is chosen.
- A planned piece that is not a plain rectangle needs a whole panel.
- A lifted panel is treated as usable in any floor with the same panel size, also if
  that floor runs in another direction.
- A floor that follows an existing floor (`Alignment::Existing`) uses its panel size,
  pattern and grid origin, and keeps its own price.

## Patterns as built

Every pattern except straight rows is a **unit** of panel polygons plus two repeat
vectors (`tiling.rs`); panels are cut to the floor with the same polygon operations.

- **Herringbone:** a flat and a turned panel, repeated by (W, W) and (-L, L). Exact when
  L is a whole multiple of W; otherwise the estimate says there will be gaps or overlaps.
  Use a row direction of 45° for the usual look.
- **Chevron:** two parallelograms with vertical ends meeting in a V, at the chosen angle
  (10 to 80°); repeated along the row and down.
- **Custom:** panels of the product's size (optionally turned a quarter) placed freely in
  the unit; the two repeat vectors are typed or dragged. Edges snap to other panels and
  to the copies; Shift places freely. The editor reports overlaps and open area per unit.
- Only straight rows are reused; the others are counted without reuse and give no
  short-piece warnings. Existing floors can use any pattern, but only straight ones
  supply panels for reuse.
