# Redesign: from rooms to surfaces

Status: **v0.9**. R1 and R2 are built; R3 and R4 are still proposals. It answers the bug list of 2 December 2026.
The current code (milestones 0 to 5) is room oriented; this document describes what
replaces it.

## 1. Why change

Today a *room* is a drawn polygon, and everything hangs on it: panels, status, pattern.
That cannot express an apartment: rooms share walls, floor runs through doorways, and
one floor can cover several rooms. So the floor becomes its own object.

## 2. The objects

Everything on the plan is an **object** with variables. Nothing is a room any more.

| Object | What it is | Main variables |
|--------|------------|----------------|
| **Outline** | The outside walls: a closed shape. Wall thickness is ignored, so the outline is the inner face. | Corners (more can be inserted on any wall) |
| **Inner wall** | A straight wall inside the outline. It can be moved, resized and deleted. | Start, end, thickness (default 100 mm) |
| **Door** | An opening in an inner or outside wall. | Wall, position, width, swing, **floor under the door** |
| **Window** | An opening, for orientation only. | Wall, position, width, swing |
| **Region** | Derived, not drawn: an area closed in by walls. Shown so it can be clicked. | Computed from outline and inner walls |
| **Panel series** | A product with its pattern. | Length, width, panels per pack, price, offsets, direction |
| **Existing floor** | What is laid in a region today. | Region, series, where its pattern is, broken panels |
| **Surface** | The floor to be laid. | Regions it covers, series, alignment, reuse settings |

Regions come out of the walls: the outline minus the thick inner walls falls apart into
separate areas, one per closed room. A wall with a door in it has a gap, so the areas on
both sides are still separate unless *floor under the door* is on.

## 3. Screen layout (your item 3)

Like Blender: the page does not grow, only panels scroll inside.

```
+--------------------------------------------------------------+
| tools: Select  Outline  Wall  Door  Window  |  Undo Redo ... |
+------------+------------------------------------+------------+
| Outliner   |                                    | Properties |
| list of    |            drawing area            | variables  |
| objects    |                                    | of the     |
|            |                                    | selected   |
|            |                                    | object     |
+------------+------------------------------------+------------+
| Results bar: packs, price, warnings                           |
+--------------------------------------------------------------+
```

- Clicking an object in the list or on the plan selects it.
- The **Properties** panel shows its variables; changes apply at once.
- Right click or Escape cancels the current action (done).

## 4. The flow (your item 4)

1. **Plan:** outline, inner walls, doors, windows.
2. **Panels:** add panel series (as many as needed). Mark existing floors in regions.
3. **Surfaces:** create surfaces, choose their regions and series, say how each
   surface lines up and what is reused.
4. **Results:** packs, price, with and without reuse.

## 5. Your list of actions, as surfaces (your item 7)

The four statuses disappear. What is left is a few facts per surface:

| What you want | What you set |
|---------------|--------------|
| No floor: add new | A surface over the region, no existing floor |
| Remove floor, add new | An existing floor in the region, and *reuse existing panels* off |
| Replace broken panels | An existing floor in the region; mark the broken panels; the surface continues that floor |
| Merge floors of 2 or more rooms | One surface over those regions, continuing one of the existing floors; panels of the others are lifted and reused |

**Rule for every position of the new floor:**

1. If an unbroken existing panel already lies exactly there, it **stays**. No work, no cost.
2. Otherwise the position needs a panel. It is taken from the **stock** of lifted
   unbroken panels (and offcuts) if one fits.
3. Otherwise it is a **new panel**.

Results show this twice, with and without reuse, as you asked.

## 6. Surfaces and doors (your item 4.1.3)

- A surface has its own pattern grid. Three bedrooms with the same panels but different
  starting points are three surfaces, or one existing floor each.
- A hall that links them can continue **one** of them. At the other doors the patterns
  do not match, and the results can say so.
- A door with *floor under the door* adds a strip (wall thickness by door width) to the
  surface of the chosen side. Without it, no panel goes there.
- A panel running through a doorway is one panel, because the strip belongs to one
  surface.

## 7. Data model

```text
Project
  outline:     Outline            corners
  inner_walls: [InnerWall]        start, end, thickness
  openings:    [Opening]          wall, offset, width, kind, swing, floor_under
  series:      [Series]           product + pattern
  existing:    [ExistingFloor]    region_seed, series, shift, broken: [(row, column)]
  surfaces:    [Surface]          region_seeds, series, alignment, reuse
```

- A **region seed** is a point inside the region. A region is whichever area contains the
  seed, so it survives moving walls.
- Panels are named by their position on the grid, `(lattice row, column)`, so broken
  marks stay with the panel when the plan changes.
- File format version 2. Version 1 files (rooms) cannot be converted exactly.

## 8. What is reused from today

Kept: geometry, the pattern grid, panel cutting with the polygon library, packs and price,
project files, tests and test cases, undo, snapping, dragging.
Replaced: rooms, room status, the room list, the reference room.
Needed from the polygon library: boolean operations (difference, union), which it has.

## 9. Milestones

| # | Result | You can see |
|---|--------|-------------|
| R1 | Plan objects: outline with inserted corners, inner walls with thickness, doors, windows, regions. Blender-like layout with outliner and properties. | Draw a whole apartment |
| R2 | Panel series and surfaces. Counting on surfaces, floor under doors. | Packs and price for the apartment |
| R3 | Existing floors, broken panels, stock and reuse, comparison with and without reuse. | Your merge-and-replace case |
| R4 | Custom, herringbone and chevron patterns. | |

## 10. Decisions

Agreed on 2 December 2026:

- The product is called a **Floor**, like Door and Window. A floor has a panel product
  and pattern, an area, and an alignment. This replaces "panel series" and "surface".
- One level per project.
- A door is a **hole in the wall**. It has a checkbox for each side (A and B). With both
  ticked the floor, and its pattern, continues through the door.
- Existing floors are positioned by **dragging** a sample of the pattern with snapping,
  and by typing values in the properties.
- Old room-based project files are dropped (file format version 2).
- Pillars and free-standing walls come later.
- The user interface comes first: R1, then check it, then the rest.

## 11. Status (built)

### R1

- Blender-like layout with object list, drawing and properties; the page does not grow.
- One outline; corners can be added and removed (rectangle to L-shape or triangle).
- Inner walls with thickness; regions come out of them.
- Doors and windows in outside and inner walls, with a floor checkbox per side
  (stored and shown, not yet used in the calculation).
- Right click or Escape cancels; Delete removes the selection.
- For now every region is laid with the one product and pattern of the second tab.

### R2: floors

- A **floor** is an object with a name, the regions it covers, a panel product (size,
  panels per pack, price), a pattern (row offsets, direction) and an alignment.
- A region belongs to at most one floor. Regions get their floor in their properties
  ("New floor…" creates one that copies the last floor's panels and pattern), or all
  free regions at once with "Add floor".
- **Floor under a door:** a door in an inner wall has a strip as wide as the door and as
  deep as the wall. It is added to the floor on a side whose box is ticked. If both
  sides are ticked and are the same floor, panels run through the door. If they are
  different floors, the strip goes to side A and a note says so.
- **Alignment:** a floor starts in its own corner (moved by a shift), or **continues
  another floor**: it is then laid as if its regions belonged to that floor, with the
  same panels, pattern and start corner and on the same grid, so rows and joints line up.
  Its own panel, pattern and shift settings are not used, and are hidden. The existing
  floor is followed, not moved.
- Floors with the same product share packs; products with different prices or sizes are
  counted separately. The currency is one setting for the whole project.
- Project file version 3.

### Editor and settings (after R2)

- **Settings window** (the gear in the top right corner): units of length (mm, cm, m, in)
  and currency. They are kept in the browser, apart from the project, and are not part
  of project files. Prices show the currency as information. Everything is still stored
  in millimetres; the unit only changes what is shown and typed. Areas are always m².
- **Start corner** of a floor: top left, top right, bottom left or bottom right, as seen
  on the plan. Rows run away from it and later rows stack away from it. It is part of the
  pattern, so a floor that continues another needs the same start corner.
- **Angles** are never finer than 0.5°, whether snapped, shifted or typed.
- **Aligning:** a new wall snaps to the directions of the walls already there, parallel
  and at a right angle, and lines up with corners and wall ends; dashed green guides show
  what it lines up with. A dragged inner wall lines up with other wall ends too.
- **Shift** places precisely everywhere: corners, new corners, inner walls (new and
  dragged), doors and windows, in steps of 1 mm instead of 10 mm.
- Zoom buttons (plus, minus, focus) are in the bottom right corner of both drawings.
