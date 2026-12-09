# Floor Panels Calculator

A free, open-source web app that works out how many **click panels** (laminate or vinyl
planks with locking edges) a floor needs: panels, cuts, spare panels, packs and price.
It can also reuse the panels that are already laid, and shows the result **with and
without** reuse. Everything runs in the browser; there is no server and no login.

**Try it:** <https://h6b1.github.io/FloorPanelsCalculator/> (nothing to install; your
projects stay in your browser, so use Project → Save to move them between browsers).
This is the author's own copy of the app, kept up to date from the main branch.

Written in Rust (Leptos, compiled to WebAssembly). All maths lives in a separate crate
without any user interface, so it can be tested natively and rewritten in another
language later.

## What it does

The app has four tabs.

1. **Plan design:** draw the outline, inner walls (with thickness), doors and windows.
   Optionally put a photo or drawing of the plan under it to trace the walls (the
   picture is moved and scaled with the mouse and saved in the project). Doors let the
   floor continue through them automatically.
2. **Existing floor** (can be skipped): describe the floor that is laid today, with its
   panels, pattern and start corner, and mark the broken panels. A live picture shows
   how it looks now.
3. **New floor:** add floors (the surfaces to be laid) and give each its panel, price,
   pattern, row direction and start corner. A floor can continue another floor or follow
   an existing floor so panels and joints line up and the panels already laid can
   stay. The planned panels are shown live; "Find best start" tries start positions.
4. **Summary:** totals with and without reuse (packs, price, panels that stay, are
   reused or are new, bought area, spares, cuts), a cut list that highlights the panels
   on the picture, and a before/after bar to compare. "Summary files…" downloads the
   project as JSON or prints a report (choose the parts, orientation and whether before
   and after share a page) that can be saved as a PDF.

Patterns: straight rows with offsets (for example joints at 0, 345 and 655 mm),
herringbone, chevron and custom patterns drawn by the user. Only straight rows supply
panels for reuse; the others are counted without reuse.

Reuse rules: a planned panel exactly where an unbroken panel lies today **stays**; other
unbroken pieces are lifted and used again where they are large enough and have factory
edges on every side that has to click into a neighbour (nothing is turned around, saw
cuts are subtracted); everything else is **new**. Broken panels are never reused.

Units (mm, cm, m, in) and currency are personal preferences kept in the browser. The
project is saved in the browser automatically and can be saved to and opened from a JSON
file. Press **Escape** or the right mouse button to cancel, hold **Shift** to place
precisely, **Delete** removes the selection.

## Run

You need Rust and [Trunk](https://trunkrs.dev), the tool that builds the app for the
browser. Rust must also be able to compile to WebAssembly (the format browsers run).

Install the tools once:

```sh
# Arch Linux (the rust-wasm package adds WebAssembly support):
sudo pacman -S rust rust-wasm trunk

# Other systems (rustup adds WebAssembly support with the second command):
rustup target add wasm32-unknown-unknown && cargo install trunk --locked
```

Start the app. It opens at <http://localhost:8080> (use `http`, not `https`):

```sh
cd crates/app
trunk serve --open
```

## Check

CI runs the same commands.

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
(cd crates/app && trunk build --release)
```

## Project files

A project is a JSON file with a format `version` (now 4; older versions are refused), the
`plan`, the `settings` and an optional `background` picture. All lengths are in
millimetres. `crates/core/tests/cases/` holds example projects with expected results;
they can be used to check a rewrite in another language.

## Working on the code (people and LLMs)

Read [AGENTS.md](AGENTS.md): how to work with the author, the architecture, domain
rules, pitfalls and how the interface was verified. Start reading the code with the
tests, which show how each part behaves. `cargo doc --open` shows the code comments.

## Known bugs and improvements

No known calculation bugs. Open items, roughly in order:

**UI/UX (the next step: collect, then fix together)**
- Selected floor is orange on gray in the lists and on the plan: bad contrast.
- The summary boxes (with reusing / without reusing / new floor) have the right content
  but the layout needs a redesign.
- Implement a nicer overall look. Idea: dots instead of a grid on the plan.
- The cut list is very long; present it differently.

**Features**
- Keyboard shortcuts: 1 to 4 for the tabs (ignored while typing in a field, and with
  Ctrl, Alt or Meta held), tool keys (V select, O outline, W wall, D door, N window),
  Z and Shift+Z for undo and redo, F to focus the picture, and a help list.
- Custom names for regions.
- Eyes (show or hide) exist for the picture, doors and windows; decide whether floors,
  regions, inner walls and existing floors get them (a hidden floor still counts).
- Header dropdown extras: report a bug, contacts.
- Drag a sample pattern onto the existing floor to set its shift (it is typed today).
- Picture scaling by two points with a known distance.
- Check the one-page landscape layout of the report on more plans.
- Walls: outside walls have no thickness and no floor under outside doors; pillars
  and free-standing walls are not handled.

**Limits**
- Areas are always in m², also when lengths are in inches.
- Floors refer to regions by a point inside them, so moving a wall across that point
  changes which region a floor covers (a note appears if a region ends without a floor).
- Region and floor numbers are list positions and can change when walls change.
- One project per browser; no project list, login or server.
- Undo is kept per tab. An undo can be refused when it conflicts with later changes on
  another tab; deleting an existing floor also frees the floors that followed it, and
  undoing the delete does not re-attach them.
- Touch and small screens are only partly supported.

## Contributing

Contributions are welcome: open an issue or a pull request. Run the checks above first
and read [AGENTS.md](AGENTS.md) for how the code is organised.

## Licence

[MIT](LICENSE). Anyone may use, change and share the code, even commercially, if the
copyright notice stays. There is no warranty.
