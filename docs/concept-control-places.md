# Concept: every control stands where it acts

Date: 2026-12-14 · Status: **approved on 2026-12-13**, all questions decided as below (branch `guardian/control-places`); **built on 2026-12-14**

## 1. Why

The maintainer (13 December 2026): "das Menü da macht ganz woanders etwas". On the points page the
menu *More …* stands top right in the title bar, above the device data. But *Grouping* and *Open all
groups* change the list at the left, *Choose several* changes the rows, and its 15 entries are of four
kinds (tools of the list, exports, comparing, the device itself) in one column. On the device list the
same: *Search again* jumps from the title bar into the toolbar once a device is chosen, and *Open data
points* stands in the title bar, far from the device it opens.

The rule from now on: a control stands where it acts. What acts on the whole page or device is in
the title bar, what acts on the list is in the list's toolbar, what acts on the chosen device or
point is in its column.

## 2. Proposal: the points page

Title bar, left to right (a clickable mockup from the real page was approved; it is not in the repo):

```
DDC4000_#21  Read 20:41 · 127.0.0.3:47809      [Read again] [Live values] | [Compare ▾] [Export ▾] | [Device data]
```

- *Read again* (F5) and *Live values* (toggle, `aria-pressed`, shown on while on).
- *Compare ▾*: heading *With another device* with the entry that starts the comparison; heading *With
  an earlier state* with *Save reference* / *New reference*.
- *Export ▾*: heading *Table* with the tick box *With priorities* (off) and *Excel*, *CSV*, which
  point to the files with priorities when ticked; heading *Engineering list* with *EDE* and *EDE state
  texts*; then *Print / PDF …*. Ticking does not close the menu.
- *Device data* at the far right, above its column: a toggle that opens and closes the column
  (`aria-pressed` and `aria-expanded` follow). On a phone it opens the details as before.

List toolbar, beside *Object types ▾*: *View ▾* with the heading *Group the list by* and the choice
*Plant part* | *Object type* (kept in this browser as before), *Own pattern …* (opens the grouping
panel), *Open all groups*, *Close all groups*, *Choose several* (pressed state), *Read priorities*
(with its reading and disabled state).

Title bar facts: last reading and address stay, the held count too. The number of points is in the
view *All 180* and the maker in the device data, so both go, except while the points are still read or
the list has an error.

Narrow list: when the room of the views does not hold their buttons, the select field `#view-select`
takes their place instead of wrapping, so the toolbar stays in one row from a window width of 1200 px
on. Which of the two stands is decided by measuring after each drawing and on every change of the
room (`web/view-fit.js`), since the number of views (3 to 7) and the length of their words differ by
language; the buttons keep their width while hidden, so a measurement never sets off another one. At 390 px nothing
scrolls sideways and the menus stay inside the window (`web/menus.js`).

## 3. Proposal: the other pages

- **Device list.** *Device by IP …*, *Read object lists …* and *Export ▾* move into the title bar
  beside *Search again*; the toolbar keeps the search and the progress. *Search again* never changes its
  place, also not when a device is chosen. *Open data points* is the primary button below the name and maker in the
  chosen device's column from 1200 px on (Enter and double click as before). Where the column does not
  stand beside the list (below 1200 px) a click, also a right click, only chooses, and *Open data points*
  stands in the title bar directly left of *Search again* (CSS media query, so it follows a resized window). While values are held, releasing them stays
  the next step and *Search again* stands beside it. *Device by IP …* is not offered on MS/TP and SC.
- **Held by you** and **Recording**: the two export buttons of each (CSV, Excel) become one *Export ▾*
  in the title bar. *Plant problems*, *Watch list*, *Settings* and *Help* have no export.
- **Point details**: the value stands directly under name and type; *Copy name* moves to the
  buttons below the value, after *Watch* and *Record*. *Watch* and *Record* are two whole buttons side by side, or wrapped, at every width, not a
  two-storey segmented control.
- **Points table head**: *Description* has the size of the other heads.
- **Navigation pane**: *Settings* and *Help* look like the other navigation rows (*Watch list*,
  *Recording*, *Held by you*); place and function stay.

## 4. Writing to plants

Nothing is written. *Read priorities* only reads.

## 5. Functions and where they live on

Every entry of the old menu *More …* (15) and every moved control. The list in `docs/concept.md`
section 3.3 carries the new places. Tests: `ui/69-control-places` goes through this table at 1366 and
390 px; the older tests named stay and are adapted.

| Function | Old place | New place | Test |
|---|---|---|---|
| Live values | *More → Live values* | title bar, *Live values* (toggle) | `ui/25-object-list`, `ui/69-control-places` |
| Device data | *More → Device data* | title bar, *Device data* (toggle, far right) | `ui/09-device`, `ui/69-control-places` |
| Choose several | *More → Choose several* | toolbar, *View ▾* | `ui/44-change-many`, `ui/69-control-places` |
| CSV | *More → CSV* | title bar, *Export ▾ → CSV* | `ui/13-exports`, `ui/69-control-places` |
| CSV with priorities | *More → CSV with priorities* | *Export ▾*, tick *With priorities*, then *CSV* | `ui/13-exports`, `ui/69-control-places` |
| Excel | *More → Excel* | *Export ▾ → Excel* | `ui/45-excel`, `ui/69-control-places` |
| Excel with priorities | *More → Excel with priorities* | *Export ▾*, tick, then *Excel* | `ui/45-excel`, `ui/69-control-places` |
| EDE | *More → EDE* | *Export ▾ → EDE* | `ui/13-exports` |
| EDE state texts | *More → EDE state texts* | *Export ▾ → EDE state texts* | `ui/13-exports` |
| Compare with another device | *More → Compare with …* | *Compare ▾ → Choose device …* | `ui/41-compare` |
| Print | *More → Print …* | *Export ▾ → Print / PDF …* | `ui/40-print` |
| Grouping (plant part / object type) | *More → Grouping …* (panel) | *View ▾ → Group the list by* | `ui/43-grouping`, `ui/02-points` |
| Own grouping pattern | *More → Grouping …* | *View ▾ → Own pattern …* | `ui/43-grouping` |
| Open all groups, Close all groups | *More* | *View ▾* | `ui/25-object-list`, `ui/43-grouping` |
| Save / new reference | *More → Save reference* | *Compare ▾ → Save reference* | `ui/06-reference` |
| Read priorities | *More → Read priorities* | *View ▾ → Read priorities* | `ui/19-priorities`, `ui/53-object-list-scan` |
| Number of points, maker | title bar facts | view *All 180*, device data; the facts while reading or on an error | `ui/02-points` |
| Device by IP …, Read object lists …, Export ▾ (devices) | device toolbar | title bar beside *Search again* | `ui/01-search`, `ui/13-exports`, `ui/55-read-object-lists`, `ui/69-control-places` |
| Device data (device list) | context menu only | below 1200 px, one device chosen: title bar, quiet, left of *Open data points*; from 1200 px the column is beside the list | `ui/69-control-places` |
| Search again | title bar, or toolbar once a device is chosen | title bar, always | `ui/69-control-places` |
| Open data points | title bar | below name and maker in the chosen device's column (also when the column covers the list); below 1200 px also in the title bar left of *Search again* | `ui/65-open-device-row`, `ui/69-control-places` |
| Export log, export recording (CSV, Excel) | toolbar, two buttons each | title bar, *Export ▾* | `ui/13-exports` |
| Copy name, Watch, Record | details head, two-storey segment | buttons below the value: two whole buttons, then *Copy name* | `ui/14-details`, `ui/69-control-places` |
| Settings, Help | pane, button look | pane, navigation row look | `ui/62-sidebar` |

Kept unchanged: every shortcut, context menu entry and tooltip; the menu openers in `web/navigation.js`
(`OPENERS`) and the closing in `web/app.js`; arrow keys and Esc in menus (`web/keys.js`); the focus
returns to the opener; one menu is open at a time. The key `more` of the language files goes, since
nothing uses it.

## 6. Compatibility

Stored data, files and the web API stay as they are; the file names behind the links are the same six.
The setting *Group by* is remembered as before. `CHANGELOG.md` names the moved controls under
*Unreleased*.

## 7. Order of building

1. Points page: title bar, *Compare ▾*, *Export ▾*, *View ▾*, facts, narrow toolbar.
2. Device list: title bar, column.
3. Held by you and Recording: *Export ▾*.
4. Point details, table head, navigation rows.
5. Tests, then the docs in the five languages.
6. Small leftovers of an earlier review (own commit).

## 8. Decided

All questions were decided by the maintainer as written above (13 December 2026).
