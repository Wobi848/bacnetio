# Concept: a settings page that reads like a list

Date: 2026-12-06 · Status: **approved on 2026-12-06** with every recommendation of the open questions (branch `concept-traffic-drawer`); **built** (branch `settings-page`, `web/settings-layout.js`)

## 1. Why

The maintainer, on *Settings*: "sieht für mich einfach nicht gut aus, mach dir gedanken". At 1440 px
the screenshot shows several things that go wrong:

- Seven cards of very different heights sit in a grid of three columns. The short cards leave
  large holes, and the eye jumps between columns. *Language* is three lines long, while *AI access*
  is longer than the window.
- Every card has a paragraph of explanation, so the page is mostly grey text. The controls, such as
  *Check now*, *Start capture* or *Allow AI access*, get lost in it.
- The order has no logic a user would see: *Version*, *Extensions*, *AI access*, *Capture*, *SC
  key*, *Keys*.

## 2. Proposal

One column of sections, at most about 760 px wide, with a list of the sections on the left on wide
windows. It works like the settings of an operating system: label on the left, control on the
right, one short hint under it, and the long explanation behind *More about this*.

```
┌ Settings ────────────────────────────────────────────────────────────────┐
│ Look            │  Language       [Automatic][English][Deutsch][Français]…│
│ Program         │                 Automatic takes the system's language.  │
│ Extensions      │  Theme          [Automatic][Light][Dark]                │
│ AI access       │  Accent colour  [■ Blue][■ Crimson][■ Violet][■ Teal]   │
│ Tools           │  Background     [□ White][□ Grey][□ Warm]               │
│                 │ ─────────────────────────────────────────────────────── │
│                 │  Program                                                │
│                 │  Version        0.6.0 · the newest            [Look now]│
│                 │  Check for updates  [On][Off]   once a day at GitHub    │
│                 │                                   More about this ▸     │
│                 │ ─────────────────────────────────────────────────────── │
│                 │  Extensions     none installed    [Install extension …] │
│                 │ ─────────────────────────────────────────────────────── │
│                 │  AI access      off               [Allow AI access]     │
│                 │                 Connect an AI program ▸ (commands, Copy)│
│                 │ ─────────────────────────────────────────────────────── │
│                 │  Tools                                                  │
│                 │  Capture for Wireshark  0 frames  [Start capture]       │
│                 │  BACnet/SC key          kept      [Forget key]          │
│                 │  Keyboard shortcuts               [Show shortcuts]      │
└──────────────────────────────────────────────────────────────────────────┘
```

- **Groups, in the order of use:**
  - *Look*: language, theme, accent and background.
  - *Program*: version and updates.
  - *Extensions*.
  - *AI access*.
  - *Tools*: capture, SC key and shortcuts.
- **One row per setting.** The name is on the left, the control on the right, and the state is in
  normal text (*0 frames*, *kept*). A row's action is a tonal button with words.
- **Explanations:** One line stays visible under a row. The rest goes behind *More about this ▸*.
  It is open on the first visit to a section and then remembered in this browser, like *Show
  explanations* in the search settings.
- **The list on the left** (from 1000 px) jumps to a group and marks the one in view. On the phone
  there is no list, and the groups follow one another.
- **AI access:** The commands for connecting an AI program (Claude Code, other programs, HTTP) fold
  under *Connect an AI program ▸*, so the row stays short.

Nothing changes in what each setting does. Only the page is laid out anew.

## 3. Writing to plants

Nothing on this page writes to a plant.

## 4. Functions and where they live on

| Function | Old place | New place | Test |
|---|---|---|---|
| Language | card *Language* | *Look*, row *Language* | `ui/07-settings` |
| Theme, accent, background per theme | card *Look* | *Look*, three rows | `ui/07-settings`, `web/background` |
| Version, check for updates, look now | card *Version* | *Program* | `ui/07-settings` (update) |
| Extensions: list, install, remove | card *Extensions* | *Extensions* | `ui/35-plugins` and the plugin tests |
| AI access: switch, connection help with Copy, what the AI did | card *AI access* | *AI access*; help under *Connect an AI program* | `ui/59-ai-access` |
| Capture: start, stop, save, clear | card *Capture for Wireshark* | *Tools*, row *Capture* | `ui/42-capture` |
| BACnet/SC: forget the kept key | card *BACnet/SC* | *Tools*, row *BACnet/SC key* | `ui/50-sc` |
| Keyboard shortcuts | card *Keys* | *Tools*, row *Keyboard shortcuts* | `ui/49-help` |

The rows in `docs/concept.md` section 3.3 get the new places when built.

## 5. Compatibility

- No stored setting changes. Only the page markup changes.
- Tests that find a card by its heading are updated to find the row.
- `CHANGELOG.md`: "Settings are one list in groups (Look, Program, Extensions, AI access, Tools),
  with the explanations behind *More about this*."

## 6. Order of building

1. Rows and groups in one column, with every function in its new place and the tests moved.
2. *More about this*, remembered.
3. The list of groups on the left, marking the one in view.
4. Screenshots at phone, 1000 and 1440 px, light and dark, in German and French.

## 7. Open for the decision

1. **Groups and order** as above? *Recommendation:* yes.
2. **Explanations** behind *More about this*, open on the first visit? *Recommendation:* yes.
3. **List of groups on the left** on wide windows? *Recommendation:* yes, since it makes the page
   quick to scan.
