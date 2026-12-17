# Concept: design, second round (UX first, desktop first)

Status: **built** (all seven steps); approved on 28 November 2026 with every recommendation of section 8, and the same day
the refinements after the mockup (sections 3.0 and 8), branch `design-round-2`. Clickable mockup: [mockup/design-2.html](mockup/design-2.html). Follows
[concept-design.md](concept-design.md), whose parts 1 to 5 are built.

Since 14 December 2026 the menu *More …* of this concept is gone: its entries stand where they act, see [concept-control-places.md](concept-control-places.md); where the text below says *More → …*, read the new place from the table there.

## 1. Why

The maintainer asked for a review of the interface with the user's work first ("das Design soll UX
first sein"), rough rebuilding allowed, and "desktop first, phone second". The review looked at
`main` (1fc16a2) with the simulators, in German, light and dark, at 1366 × 800, 1920 × 1080 and
390 × 844.

The base is sound: calm colours, checked contrast, dark mode right, every function reachable. What
costs the user time is where they work most, the point list and a point's details:

- **The point list starts low.** At 1366 px four rows stand above it: search, views, *Read 22:45*,
  five equal buttons and *More …* wrapping alone into a row of its own. The first point is at
  290 of 800 px; more than a third of the height is gone before the first value. On a phone it is
  five rows. Part 1 of the first round aimed for one row and did not reach it.
- **A point's details are in the wrong order.** The title is the whole object name path
  (`/21/000/00/00/LU_Lueftungsanlage_…/Zuluft_Temperatur_…`), five lines, broken inside words. Then
  comes *Update value: COV / every 2 s*, a rare setting, before what the user came for. The
  priority array is 16 tall tiles, nearly all `–`; *Change value* follows below them, on a laptop
  under the fold, on a phone at the bottom of the screen. *Watch* and *Record* come after the facts,
  further down still.
- **The right column is there when it has nothing to do.** In the device list it holds one hint
  (*Choose a device …*) in 330 px. In the point list, with no point chosen, it shows the device's
  facts, so the list is narrow and cuts the names (`Zuluft_Temperatur_na…`), the column the user
  reads first.
- **Notes push the result down.** After a search two boxes of four lines each stand above the
  devices. The one about the port shows the raw error (`transport error: Address already in use
  (os error 98)`) in the sentence a user reads.
- **Row actions are pale symbols.** The eye (watch) and the curve (record) in every row are grey
  icons without words, against the rule that buttons look like buttons.
- **Weight in the wrong places.** In Settings the version (`0.3.0`) and *0 packets* are the
  largest text on the page; *Leave the site* stands on *Held by you*, where nobody looks for it.
  Section heads are in capitals (*ACTIVE ALARMS*, *WHO SETS THIS VALUE*), which shouts.
- **Empty pages explain but do not lead.** *Recording* says to switch on a point's record toggle in
  the point list, with no button to get there.

## 2. Principles: desktop first, a desktop program

### 2.1 Desktop first

Sharpens principle 10 of [concept.md](concept.md) section 3.1.

- The reference screens are a laptop at **1366 × 768** and a desktop at **1920 × 1080**. A layout
  is designed and judged there first; it must use the width: no empty column, no cut name while
  room is free.
- The phone (390 px) stays fully usable, every function reachable, but it gets the desktop layout
  folded, not a design of its own. It is checked last and may need one more tap.
- Screenshots for a change: 1366 and 1920 light and dark first, then 390.

### 2.2 It feels like a desktop program, not a web page

The maintainer: "es soll sich wie ein native desktop tool anfühlen, nicht zwingend wie eine
Webseite". Today bacnetio looks like a web page in places: each area opens with a page head (large
title, a sentence of explanation, the next step), rows and tree show the hand cursor, there is no
right-click and no multi-select by mouse and keys. The rules:

- **A window, not pages.** The page head shrinks to a title bar of one line (about 44 px instead of
  84): the title, the facts beside it in muted text, the next step on the right. The sentence of
  explanation goes into the empty state and the help, where it helps; it is not repeated on every
  visit. This changes principle 2 of concept.md (question 5).
- **Panes, not a page that scrolls.** Navigation, list and details are panes with splitters (as
  today); only a pane scrolls, never the window. Column heads stay at the top of their pane.
- **Selection as in a file manager.** Click chooses a row; Ctrl+click adds or removes one;
  Shift+click and Shift+arrow choose a range; Ctrl+A chooses all shown. A chosen row is filled in
  the accent while its pane has focus and grey when not. This replaces the *Select* mode: with
  more than one row chosen, the details show *N points chosen* and *Change selected …*.
- **Right-click.** Rows, groups, tree nodes and devices have a context menu with what the user can
  do there (*Open*, *Read again*, *Watch*, *Record*, *Change value …*, *Change selected …*, *Copy
  rows*, *Copy object ID*, *Device data*). Every entry is also reachable without the context menu;
  the menu is a shortcut, never the only way. Shift+F10 and the menu key open it from the keyboard.
- **Keys of a desktop program.** Ctrl+F the search of the pane, F5 *Read again*, Enter open, Esc
  close or clear the selection, Ctrl+C copies the chosen rows as tab-separated text (pastes into
  Excel), F2 *Change value …* on a writable point. The existing keys (`1`–`6`, `/`, `?`) stay.
- **Pointer and text.** The default arrow on rows, tree and tabs; the hand only on links. Labels,
  buttons and heads are not selectable text; values, names, addresses and the details are.
- **No web furniture.** No large hero numbers, no hover lift, no animated page change; motion only
  where it shows what opened or closed. Tooltips on every icon-sized control, after a short delay.
- **Window title** names the site and the open device (*DDC4000_#21 — Office North — bacnetio*),
  as it does in part today, so the taskbar tells windows apart.

The rules of the house stay: buttons look like buttons and carry a word, nothing weakened,
colours from `web/css/tokens.css`. A native look is no reason for borderless icon-only toolbars.

## 3. Proposal

### 3.0 Three panes, not four

A first mockup kept today's four columns (sidebar, tree, list, details) and was still too full: two
navigations side by side, bold text everywhere, a line and a frame around everything, the types of
each device repeated in the tree. A desktop program has one navigation, one list and the details.

```text
┌──────────────────┬ DDC4000_#21  180 data points · read 22:45 · 192.168.10.21   [Read again] [More …] ┐
│ bacnetio         ├ Port 47808 is in use … search again.                              [Details] [Hide] ┤
│ [Office North ▾] │ [Search data points  Ctrl+F] [All 180|Overridden 1|Out of service 1] [Object types ▾]│
│ 3 devices · net  │ Name                    Description            ID   Type    Value  State          │
│ [Search the site]│ SY_Datsi.01  3                                                                    │
│ Devices          │   state                 System state           1    MSI   Running                 │
│ ▾ DDC4000_#21  1 │ HZ_Kessel.01  4                                                                   │
│     HZ_Kessel    │   setpoint              Boiler setpoint        101  AV      70 °C  overridden ·   │
│     RA_Zone      │                                                                    watched       │
│   AHU-01         │                                                                                   │
│ ──────────────── │                                                                                   │
│ Site problems  1 │                                                                                   │
│ Watch list       │                                                                                   │
│ Recording        │                                                                                   │
│ Held by you      │                                                                                   │
│ [Settings][Help] ├───────────────────────────────────────────────────────────────────────────────────┤
└──────────────────┴ ● Ready · BACnet/IP · 192.168.10.5 · port 47809                       1 note      ┘
```

- **One navigation pane** (as the sidebar today; light in the light theme since 5 December 2026, see
  concept-design.md 8): the site field, the found devices and the
  search across the site at the top; then the devices as a tree (routers and the networks behind
  them, the plant parts of a device under it, problem counts beside it); the areas *Site
  problems*, *Watch list*, *Recording*, *Held by you* after the devices; *Settings* and *Help* at its foot.
  The separate tree column goes; the list gains about 210 px.
- **The list is quiet:** normal weight for names and values; a point in fault, overridden or out
  of service is told by its chips, not by bold type. Groups are a line of muted text with their count, not grey bars.
  Row lines hair-thin. The description has a column of its own while there is room.
- **The title bar holds two buttons:** *Read again* and *More …*. *Live values* and *Device data*
  are in *More …* and in the context menu; *Device data* also opens with a click on the device in
  the navigation.
- **A hidden note waits in the status bar** (*1 note*) and opens again from there.

### 3.1 The point list: one bar, the list from the top

- What acts on the device stands in the title bar (3.0); above the list only its search, the views
  and *Object types ▾*, a menu with a tick box and a count per type. One row at 1366 px with the
  details open.
- *Read 22:45* moves into the title bar beside the title (2.2).
- *Select* goes: points are chosen as in a file manager (2.2), and *Change selected …* stands in
  the details and the context menu while more than one is chosen. Without Ctrl and Shift (a phone),
  *More → Choose several* turns on the tick boxes as today, at every width.
- The name column takes the room; ID, type, value and state are sized to their content.
- Row actions: the pale icons go, and no buttons appear in the row. *Watch* and *Record* stand in
  the details beside *Change value* and in the context menu; the row then says *watched* or
  *recorded* in its state column (decision 2, changed after the mockup: buttons in the chosen row
  repeated the ones beside it in the details and shifted that row's columns).

Result at 1366 × 768: the first point at about 150 px instead of 290 (about 185 px while a note
stands above the list), and the list about 770 px wide with the details open instead of 550.

### 3.2 A point's details: what the user came for first

```text
┌ Zuluft_Temperatur_nach_Waermerueckgewinnung ┐
│ LU_Lueftungsanlage_…_Obergeschoss.01 · AV 9   │  path shortened in the middle, whole on hover, copyable
│                                               │
│ 0 °C                      [Out of service]    │
│ [Change value]  [Watch]  [Record]             │  next step filled; the two toggles show their state
│                                               │
│ Who sets this value                           │
│ Wins: default value 0 °C (no priority set)    │  one sentence first
│ 8  Manual operator   21 °C   you   [Release]  │  only the set slots, one row each
│ [Show all 16 priorities]                      │  the grid as today, folded
│                                               │
│ Trend · schedule · file · event log           │  for those objects, as today
│ Details (type, description, status, unit)     │
│ Technical details ▾                           │  properties, and here: update by COV or every 2 s
└───────────────────────────────────────────────┘
```

- Head: the last segment of the name, large; the rest of the path small on one line, cut in the
  middle, whole as a tooltip and copied with a click.
- Value, state chips, then one row of actions: *Change value* (filled, the next step; only for a
  writable point), *Watch* and *Record* as toggles. Writing keeps its unlock and confirmation as
  today; only the place of the button changes.
- *Who sets this value*: the winning slot in one sentence, then only the set slots, each with its
  value, who holds it and *Release*. The full grid of 16 behind *Show all 16 priorities*, remembered.
- *Update value: COV / every 2 s* moves into *Technical details*; the chip *live* stays beside the
  value.

### 3.3 The right column only when something is chosen

- Device list: no column until a device is chosen; then its details beside the list, as now.
- Point list: no column until a point is chosen. The device's own data (facts, alarms, request
  log, commands, BBMD tables, clock, ID) open in the same column with a click on the device in the
  navigation, with *More → Device data* and with the context menu (decision 3).
- The width the user dragged stays remembered and returns when the column opens.

### 3.4 Notes in one line

- Each note above a list is one line: what happened and what to do. The technical text goes behind
  *Details*. *Hide* moves it into the status bar (*1 note*), from where it opens again; a new
  search shows it again.
- The port note: *The BACnet port is in use by another program, so devices answering by broadcast
  may be missing. Close the other BACnet program and search again.* [Details] [Hide]; the details
  say that another port was used, and why.

### 3.5 Weight and words

- Settings: version and packet count in normal text size; the actions (*Look now*, *Start
  capture*, *Stop capture*) are tools with words.
- *Leave the site* moves to the site field in the navigation (menu of the site), beside *All sites …*;
  it keeps the question about held values.
- Section heads in sentence case, semibold, no capitals.
- Empty pages lead: *Recording* gets *Open the point list*; *Watch list* likewise.

### 3.5a What looks alike means the same (13 December 2026)

The maintainer: buttons could not be told from everything else, and the activity drawer and the
groups of the settings ran into what stood beside them. Since then, in every theme and background:

- **Does something:** raised, on a ground of its own (`--control`, `--lift`); the page's next step
  stays the only one filled in the accent (see *By meaning* below).
- **To be filled in:** set into the surface (`--field`, `--inset`).
- **Chosen:** flat, in the tint of the accent; in the settings with a tick. Open folds are not chosen,
  so they take no accent.
- **An area of its own:** a head in the tint of the accent (`--panel-head`) and a clear border; the
  drawer's lines lie on `--bg`, a group of the settings is one box.

The four are made from the colours of each theme in `web/css/tokens.css`; `ui/67-grounds` measures
their contrasts in every theme, background and accent.

**Buttons by meaning (variant D, 13 December 2026).** The look of a button says what its click does:

1. **Next step:** filled in the accent with a subtle vertical gradient (`--next-step-fill`); one per
   page or dialog.
2. **Tool:** the grey raised look of `button.quiet`, all alike. The accent-outlined `tonal` look is
   gone: a former tonal button is a tool, or the next step where its page or dialog had none (*Change*
   of a schedule or of properties, the guide's *Go to*). *Start* and *Stop capture* are tools: the
   settings page has no next step. Pressed toggles keep the chosen look.
3. **Goes into the plant:** `to-plant`, orange from `--warn` with its own ink `--warn-ink`, with a
   gradient. Only a click that itself changes a device: write a value (also of a day, a property),
   release (own, all, held), write many, set the clock, change name or ID, restart and the other
   commands, acknowledge an alarm, confirm an AI proposal. A button that only opens a question or
   unlocks (*Change value …*, *Allow changes for this session*) is not orange, and *Save file* only
   reads from the device: a tool.
   *Write* and *Release* of an own value are orange although they may ask first, as they write
   directly when nothing has to be asked. *Release* of another system's value always only asks: a
   tool; the orange click is the answer to its question.
4. **Deletes for good:** `removes`, red from `--err`, flat. Only the final click that deletes
   something kept (a site, a plugin, the SC key, the recording, the capture), never the one that asks first.
   Beside a crimson accent red and accent are close, so red has a second mark: an inset ring in its
   ink (`--delete-ring`) and no gradient.

The text of every kind keeps 4.5:1 over the whole gradient and under the mouse, in every theme,
background and accent (`ui/67-grounds`). Only the look changed: wording, places, unlock,
confirmation, log and the server's checks are as before.

### 3.6 Phone, second

- The areas: one button *Areas* with the current one's name instead of tabs that scroll sideways.
- The point list bar becomes two lines: the search, then the views as a select field and *Object
  types ▾*; *More …* stays in the title bar.
- The details as today full screen, in the order of 3.2, so *Change value* is near the top.

## 4. Writing to plants

Nothing new writes. *Change value*, *Release* and *Change several …* move; each keeps the session
unlock, the confirmation in the page, the log entry and the server's checks. The leaving check
(*Leave the site*) moves to the site field with the same question.

## 5. Functions and where they live on

Rows of [concept.md](concept.md) section 3.3 that change place, updated there when built:

| Function | Old place | New place | Test |
| --- | --- | --- | --- |
| Filter by object type | toolbar, *Object types*; tree type nodes | *Object types ▾* above the list | `ui/18-sort-filter`, `ui/02-points` |
| Tree by type or by plant, remembered | above the tree | navigation shows devices and plant parts; by type: *Object types ▾* and *More → Grouping …* (group by type) | `ui/12-workspace`, `ui/23-plant`, `ui/43-grouping` |
| Routers and networks; devices with problem marks | tree column | navigation pane | `ui/12-workspace`, `scan.rs` (routers) |
| Areas (problems, watch list, recording, held) | sidebar | navigation pane, after the devices; *Settings* and *Help* at its foot | `ui/11-keys`, `ui/20-site` |
| Choose points and change several | toolbar, *Select* | Ctrl/Shift+click, Ctrl+A; *Change selected …* in details and context menu; phone: *More → Choose several* | `ui/44-change-many`, `ui/56-selection` |
| Time of the last reading | chip under the views | title bar | `ui/02-points` |
| Read again, *More …* | toolbar of the list | title bar | `ui/14-details` |
| Live values in the list | toolbar of the list | *More → Live values*, context menu | `ui/25-object-list` |
| Page title, sentence, next step | page head of two lines | title bar of one line; the sentence in empty states and help | `ui/27-layout`, `ui/49-help` |
| Copy names or rows | — (new) | Ctrl+C, context menu | `ui/56-selection` |
| Context menu on rows, groups, tree, devices | — (new; every entry also reachable elsewhere) | right-click, Shift+F10 | `ui/56-selection` |
| Watch list add/remove | row icon; details, after the facts | details, action row; context menu; the row says *watched* | `ui/20-site`, `ui/28-quick`, `ui/56-selection` |
| Record add/remove | row icon; details, after the facts | details, action row; context menu; the row says *recorded* | `ui/05-recording` |
| Value live: COV or every 2 s | details, under the value | details, *Technical details* | `ui/14-details` |
| All 16 priorities | details, grid always shown | details, set slots; grid behind *Show all 16 priorities* | `ui/03-write`, `ui/19-priorities` |
| Write and release | details, under the grid | details, action row and slot rows | `ui/03-write` |
| Device facts, alarms, request log, commands, BBMD, clock, ID | right column, on request, while no point is chosen (3.3) | click on the device in the navigation; *More → Device data*; context menu | `ui/09-device`, `ui/16-requests`, `ui/22-commands`, `ui/24-bbmd`, `ui/21-tools` |
| Diagnosis notes | strips of several lines | one line, *Details*, *Hide* into the status bar (*N notes*) | `diagnosis.rs`, `ui/01-search` |
| Leave the site | *Held by you* | site field in the navigation | `ui/15-leaving`, `ui/20-site` |
| Areas on a phone | tabs | *Areas* button | `ui/27-layout` |

No function goes away.

## 6. Compatibility

No stored data, file or API field changes. Panel widths in the browser keep their keys. New
browser keys (folded priority grid) start empty; hidden notes are not kept over a reload. `CHANGELOG.md` under *Unreleased*:
the new toolbar, the order of the details, *Device data*, *Leave the site* in the site field.

## 7. Order of building

After the waves on slow devices (they change `web/devices.js`, `web/shell.js`, the reading and
the details), each step a branch of its own with tests and screenshots at 1366 and 1920, light and
dark, then 390:

1. ~~Details (3.2): `web/point-detail.js`, `web/css/list.css`, texts.~~ Built.
2. ~~One navigation pane, the title bar, the point list bar and a quiet list (3.0, 3.1, 2.2):
   `web/shell.js`, `web/tree.js`, `web/workspace.js`, `web/points.js`, `web/css/layout.css`,
   `web/css/list.css`, texts.~~ Built.
3. ~~Selection, context menu, keys, pointer (2.2): `web/keys.js`, `web/points.js`, `web/devices.js`,
   `web/tree.js`, a new `web/context-menu.js`, `web/change-many*.js`.~~ Built.
4. ~~Right column on demand, *Device data* (3.3): `web/workspace.js`, `web/devices.js`,
   `web/panels.js`, `web/css/layout.css`.~~ Built.
5. ~~Notes in one line (3.4): diagnosis strips, texts.~~ Built: `web/notes.js`; notes whose whole text is technical (port, link-local, subnet, firewall, VPN, duplicate ID, refused addresses, silent networks) have a line of their own in every language (`noteLines`), the full text behind *Details*; the other notes were one sentence already and only gained *Hide*.
6. ~~Weight and words (3.5): settings, *Held by you*, sidebar site field, empty pages, section heads.~~ Built.
7. ~~Phone (3.6), last.~~ Built: *Areas* button with the current area's name (`web/shell.js`), *Settings* and *Help* with their words under the areas in the same list (beside the button they left no room for the longer names in German, Italian and Spanish), the views a select field (`web/points.js`), `ui/27-layout` checks it at 390 px in every language; the details already had the order of 3.2.

Steps 1, 5 and 6 touch different files and can run in one wave; 2, 3 and 4 one after the other,
since they share the list and layout files.

## 8. Decisions (28 November 2026: each as recommended; 1 to 3 refined after the mockup, approved)

1. **Object types:** filter by clicking types in the tree, the menu kept in *More …*? Recommended:
   yes; the tree already shows the types with counts. *Changed after the mockup:* the tree
   column goes (3.0), the types are the menu *Object types ▾* above
   the list.
2. **Row actions:** words on the chosen row and under the mouse, a mark while watched or recorded,
   and both in the context menu; or keep a button per row always? Recommended: on the chosen row,
   since 180 rows of buttons are noise and the keyboard reaches the chosen row. *Changed after the
   mockup:* no buttons in the row at all; *Watch* and *Record* in the details and the context
   menu, the row shows the state in words (3.1).
3. **Device data:** a button *Device data* at the top right, or always a small device card at the
   top of the column? Recommended: the button; the column is for what is chosen. *Changed after
   the mockup:* no button of its own; a click on the device in the navigation, *More → Device
   data* and the context menu.
4. **Mockup first:** a clickable mockup of 3.1 and 3.2 in `docs/mockup/design-2.html` before
   building? Recommended: yes, for the details, the selection and the context menu; they are judged
   best by clicking.
5. **Title bar instead of page head:** the sentence of explanation leaves the head of every page
   and lives in empty states and the help (changes principle 2 of concept.md)? Recommended: yes;
   a technician reads it once, then it only costs room.
6. **Native window:** bacnetio runs in the browser today. Should the Windows build open it in a
   window of its own without address bar and tabs (an app window of Edge/Chrome with `--app`, or a
   webview)? Recommended: first the `--app` window, which needs no new library; it is what makes it
   feel like a program at first glance. Its own concept:
   [concept-app-window.md](concept-app-window.md).
