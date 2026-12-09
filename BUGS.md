# BUGS LIST:
No open bugs. Fixed (4 Dec 2026): door floor is automatic (one floor: whole strip, two floors: split at the
middle of the wall; the A/B checkboxes are gone); inner wall ends up to 10 mm short of a wall or the outline
now count as attached, so no gap loses area; typing an inner wall length that leaves the outline moves the
other end instead.

# UPDATE REQUIREMENTS:
- user might want final result to be printed or saved in humand readable PDF (user could choose using chechbox: preview, panels and price, cuts? )
- summary as a popup with buttons for downloading json and printable result
- i am considering replacing edit background from grid to dots
- Add custom names to regions

# UI/UX STEP (collect here, fix together):
- the selected floor in the lists/plan is orange on gray: the contrast is bad (found 9 Dec 2026)
- summary boxes ("with reusing" / "without reusing" / "new floor"): the new common layout (packs and price, panels and area table, bought m2, spare and cut panels) does not look good, needs a UI/UX redesign (found 9 Dec 2026)

# TODO:
- cuts list is very long maybe it should be presented differently
- implemnt nice UI
- add dropdown in top right corner - i think there should be reporitng bugs, contacts, setting and so on
- keyboard shortcuts for easier handling, e.g. 1, 2, 3, 4 for the tabs. They must be ignored while a value is typed in an input, select or text area (the editor already does this for Escape and Delete), and not fire with Ctrl/Alt/Meta held. Ideas: tools (V select, O outline, W wall, D door, N window), Z/Shift+Z undo/redo, F focus the picture, a help list of the shortcuts.
- eyes (show/hide) exist for the picture, doors and windows; decide later whether floors, regions, inner walls and existing floors get them too (hiding a floor could be confusing because it still counts in the calculation).
