# Concept: every function with the keyboard alone

Date: 2026-12-08 · Status: **approved on 2026-12-08** with every recommendation of section 7 (branch `concept-keyboard`); step 1 (navigation tree, priorities) **built** on 2026-12-14

## 1. Why

The maintainer (8 December 2026): "dass man unser Tool eigentlich auch nur mit Tastatur steuern
könnte". On a site the laptop often lies on a cabinet or a knee, and a touchpad is slow. People who
work in keyboard-driven desktops (tiling window managers) expect it as well. And a program that
works with the keyboard alone also works with a screen reader.

How the focus *looks* (ring, colour, weight) is not part of this concept: the maintainer designs it
later. This concept only says what can be reached and which key does what. Until then the
browser's own focus ring stays wherever bacnetio has none.

### What works today (`web/keys.js`, help guide *Keys*)

- `1`–`6` areas, `?` help, `/` site search, `f` and `Ctrl+F` list search, `T` activity.
- In a list: arrows, `Home`/`End`/`PageUp`/`PageDown`, `Shift` + arrows to choose, `Ctrl+A`,
  `Ctrl+C`, `Enter` opens, `F2` changes the value, `F5` reads again, `Shift+F10` or the menu key
  opens the context menu, `Esc` closes or clears.
- Menus and context menus: arrows; dialogs keep `Tab` inside.
- Panel borders and the activity drawer's edge: focusable, arrows resize.
- Every `<button>` and field is reachable with `Tab`.

### What does not work today (read in the code, 8 Dec 2026)

| Where | What is missing | Code |
| --- | --- | --- |
| Navigation tree | Its rows (`div role=treeitem`) and the arrow (`span role=button`) take no focus: the tree, the plant parts and the object types cannot be reached at all. | `web/tree.js` |
| Priority array in the details | The slots to choose a priority for writing (`li role=button`) take no focus: writing at a chosen priority needs the mouse. | `web/point-detail.js:60` |
| Column borders of a list | Only drag. | `web/columns.js` |
| Charts | The crosshair (value at a time) and zooming a compare chart by drawing a span: only the pointer. | `web/chart-pointer.js` |
| Moving between the parts of the screen | Only `Tab` through every button in between; no key goes from the tree to the list to the details to the status bar. | — |
| After a jump | Where the focus lands after `1`–`6`, opening a device or closing the details is not defined; it can stay on a button that is gone. | `web/navigation.js` |

## 2. Proposal

### 2.1 One rule

Everything a mouse can do, a key can do, and the help guide *Keys* lists it. Nothing new is built
that only a pointer can use (a test fails otherwise, 2.6).

### 2.2 The parts of the screen and F6

`F6` goes to the next part, `Shift+F6` to the one before, as in browsers and file managers:
navigation tree → list → details → status bar (with the activity drawer when open) → tree. A part
that is not on screen is skipped. In each part the focus returns to where it was last.

### 2.3 The navigation tree

The usual tree keys (WAI-ARIA tree pattern, as in Windows Explorer):

- `↑` `↓` move, `Home` `End` first and last.
- `→` opens a closed node, on an open one goes to its first child; `←` closes, on a closed one goes
  to its parent.
- `Enter` opens the device or the part in the list, as a click does; the focus stays in the tree.
- One focus stop for the whole tree (`Tab` enters at the current row and leaves it), not one per row.

### 2.4 Details: the priority array

The slots are buttons (focusable, `Enter`/`Space`), shown as today. They act only while writing is
unlocked, as today; locked they are not focus stops.

### 2.5 Columns and charts

- **Column border**: focusable, `←` `→` change the width by one step, `Shift` by a larger step, as
  the panel borders already do.
- **Chart crosshair**: the chart is focusable; `←` `→` move the crosshair from sample to sample and
  its value is read out as today; `Home` `End` first and last sample.
- **Zoom a compare chart**: `+` and `-` zoom around the crosshair, `0` shows all again (the buttons
  for this stay or are added beside the chart, named in words).

### 2.6 Where the focus goes

- After `1`–`6`: on the main list of the area, or its first field when it has no list.
- After opening a device: on the list of its points.
- After closing details, a dialog or a menu: back on what opened it.
- A focused element that disappears hands the focus to its part (2.2), never to nothing.

### 2.7 The help guide *Keys*

Lists the new keys (`F6`, the tree keys, chart keys) beside the old ones, in all five languages.

### 2.8 Not part of this

- The look of the focus (maintainer, later).
- Keys of one's own choice (rebinding).
- A command palette (`Ctrl+K`): open question 8.3.

## 3. Writing to plants

Nothing new writes. The priority slots become reachable by keyboard, but the way stays the same:
unlock for the session, the write dialog with its confirmation, the log entry. A key never writes
without that dialog.

## 4. Functions and where they live on

Nothing moves or goes away; every function keeps its place and gains a key. New rows in
`docs/concept.md` section 3.3: *F6 between the parts*, *tree with keys*, *priority slot with keys*,
*column width with keys*, *chart crosshair and zoom with keys*, each with its browser test.

Test for 2.1: a browser test walks every area with `Tab` and `F6` and fails if an element with a
click action (`data-act`) is neither focusable nor inside a focusable widget that handles it.

## 5. Compatibility

No stored data, file or API changes. Existing keys keep their meaning. `CHANGELOG.md` (Added):
"Every function works with the keyboard: F6 moves between the parts, the tree, the priority array,
column borders and charts take keys."

## 6. Order of building

Each step is a pull request of its own and leaves everything working.

1. Navigation tree with keys (2.3) and the priority slots as buttons (2.4): today these cannot be
   reached at all.
2. `F6` between the parts and where the focus goes (2.2, 2.6).
3. Column borders and charts (2.5).
4. The test of 2.1 over every area, the help guide (2.7), the manual.

## 7. Open for the decision

1. **F6 for the parts?** Alternative: `Ctrl+1`…`Ctrl+4`. Recommendation: `F6`, as browsers and
   Explorer do; `Ctrl+digit` switches browser tabs.
2. **Enter in the tree: does the focus stay in the tree or go to the list?** Recommendation: stays,
   so one can walk through devices; `F6` goes to the list.
3. **A command palette (`Ctrl+K`, type to find any function)?** Recommendation: not now; first
   every function with its own key. Later as its own concept if wanted.
4. **Order**: start with step 1 (tree and priority array)? Recommendation: yes, these are the only
   places that cannot be reached at all today.
