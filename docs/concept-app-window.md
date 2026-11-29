# Concept: bacnetio in a window of its own

Status: **approved** on 29 November 2026 with every recommendation of section 8, branch
`app-window`; steps 1 to 3 of section 7 built the same day, the hand check on Windows (step 4) is
open. Follows decision 6 of
[concept-design-2.md](concept-design-2.md).

## 1. Why

The maintainer wants bacnetio to "feel like a native desktop tool, not necessarily like a website".
concept-design-2.md changes the inside of the page (title bar, panes, selection, context menu,
keys). The frame around it is still a browser:

- A double click on `bacnetio-windows-x86_64.exe` opens a black console window ("Close this
  window to quit") and a tab in the default browser. The user gets two windows, and the tab sits
  between their other tabs.
- The address bar, tabs and bookmarks bar take about 80 to 120 px of height. At 1366 × 768 that is
  a seventh of the screen.
- The browser's own keys go first: Ctrl+F opens the browser's search, F5 reloads the page, Ctrl+W
  closes the tab. These are the keys that concept-design-2.md section 2.2 gives to bacnetio.
- In the taskbar, bacnetio is "Edge" or "Chrome", not bacnetio.

The choice of a local web server with a web UI (concept.md section 4, 1 November 2026) stays. It
gives the same interface on the desktop and in the Android WebView. The
weak point noted there, "needs a browser tab on desktop", is what this concept removes.

## 2. Proposal

### 2.1 What the user sees

A double click on the `.exe` opens **one window titled bacnetio**, with bacnetio's icon in the
taskbar. It has no address bar, no tabs and no bookmarks. Inside is the page as it is today.

```
┌ [icon] bacnetio — Site Muster — DDC4000_#21       _ □ × ┐
│ (the page: navigation | list | details)                  │
│                                                          │
└──────────────────────────────────────────────────────────┘
```

- The window title is the page's `<title>` (concept-design-2.md 2.2: site and device).
- The window opens at 1366 × 800, or smaller on a smaller screen. After that, the browser keeps
  the size and position the user gave it.
- Ctrl+F, F5 and Esc reach the page; only Ctrl+W and Alt+F4 still close the window.
- Links to the outside, such as the release page from the update note, open in the user's normal
  browser.
- **Closing the window** works as closing the tab does today. If values are held, the browser asks
  first (the warning in `web/app.js`, function list "Warning before closing while values are
  held"). bacnetio keeps running; it quits when its console is closed (decision 8.2).

### 2.2 How it works

At start, bacnetio looks for a Chromium browser that can open an *app window* (`--app=<url>`):

| Order | Windows | Linux | macOS |
|---|---|---|---|
| 1 | Microsoft Edge (part of every Windows 10 and 11) | — | — |
| 2 | Google Chrome | Google Chrome, Chromium | — |
| 3 | default browser, a tab as today | default browser (`xdg-open`) | default browser (`open`) |

On Windows, Edge and Chrome are found at their install paths under *Program Files* and the user's
*Local AppData*. On Linux they are found by `google-chrome`, `chromium` or `chromium-browser` on
the PATH. If no browser is found, or it cannot be started, the start falls back to the default
browser and the console says so.

The command line is:

```
msedge --app=http://127.0.0.1:8081/ --window-size=1366,800
```

The browser profile is the user's normal one (decision 8.1). This keeps every setting the page
keeps in the browser (language, theme, columns, panes, search settings, watch list, plugins): the
origin `http://127.0.0.1:<port>` is the same as in the tab today.

A second start while bacnetio runs (`src/server/running.rs`) opens the running one in an app window
as well, not in a tab.

The logic and the input/output stay apart. A pure function builds the command line from what was
found: the browser, the URL and the window size. That function has unit tests. Only the search for
the browser on disk and the start of the process touch the system.

### 2.3 Flags

- `--no-browser` stays as it is: nothing opens.
- **New:** `--tab` opens a tab in the default browser, as up to now, for users who want their own
  browser.

### 2.4 What this is not

- **Not a webview bundled with bacnetio** (WebView2, wry, Tauri). That would need a new library and
  on Windows a runtime, and it would make the build heavier. The page and its tests would stay the
  same anyway. If the app window turns out not to be enough, a webview gets its own concept.
- **No installer, no start-menu entry.** The `.exe` stays one file. A shortcut on the desktop
  works as before.
- Android is untouched: it already shows the page in its own WebView.

## 3. Writing to plants

Nothing changes. The page in the app window is the same page: session unlock, confirmation in the
page, log entry, the server's checks, and the warning before closing while values are held. The
Host/Origin guard (`src/server/guard.rs`) sees the same origin `http://127.0.0.1:<port>`.

## 4. Functions and where they live on

| Function | Today | After | Test |
|---|---|---|---|
| The start opens the interface | a tab in the default browser | an app window (Edge/Chrome/Chromium), else a tab | unit tests of the command line and of the fallback order |
| A second start opens the running bacnetio | a tab | an app window | unit test (same path as the first start) |
| `--no-browser` | nothing opens | unchanged | existing tests and browser tests (they all use it) |
| A tab in the own browser | the default | `--tab` | unit test |
| Warning before closing while values are held | tab | tab and app window (same `beforeunload`) | `ui/15-leaving`; the app window checked by hand on Windows |
| Settings kept in the browser | per browser | unchanged (same profile, same origin) | checked by hand: tab first, then app window |
| Quit | close the console | close the console, now minimised in the taskbar (8.2 b) | by hand on Windows |

docs/concept.md section 3.3 gets the rows "The start opens the interface in a window of its own"
and "`--tab`". In section 4, the drawback "needs a browser tab on desktop" gets a pointer to this
concept.

## 5. Compatibility

- Settings in the browser stay (same profile, same origin; decision 8.1).
- `--no-browser`, `--web-port` and `--data-dir` are unchanged. `--tab` is new.
- Scripts that start `bacnetio` with a command (`scan`, `read` and others) never open a browser,
  so nothing changes for them.
- CHANGELOG under "Unreleased", *Changed*: "On Windows and Linux, bacnetio opens in a window of its
  own (Edge or Chrome) instead of a browser tab; `--tab` keeps the tab."
- README, Usage: the start, `--tab`, and what happens without Edge or Chrome.

## 6. What can and cannot be tested

- Unit tests: the command line, the order of the browsers, the fallback, `--tab` and
  `--no-browser`.
- The browser tests are unchanged. They start bacnetio with `--no-browser` and drive the page
  themselves.
- Not automatic: whether Edge really opens the window on a real Windows, with the title, the icon
  in the taskbar, the keys and the warning before closing. This needs a hand check on Windows 10 and
  11, written down in the pull request. On Linux it can be checked here with Chromium.

## 7. Order of building

1. ✅ Find the browser and build the command line (pure function with tests), and start the app
   window on the first and the second start, with the fallback to the default browser. Add `--tab`.
2. ✅ README, CHANGELOG, concept.md 3.3 and 4.
3. ✅ On a start by double click (the console belongs to bacnetio alone), minimise the console to the
   taskbar after the app window opened (decision 8.2 b). Started from a terminal, leave it alone.
4. Hand check on Windows 10 and 11 (the maintainer).
5. Later, its own step and only if b is not enough: quit when the last window is gone (8.2 c).

As built (`src/server/window.rs`, `src/server/console.rs`):

- The console is minimised when the page is first asked for, not when the browser process was
  started: only then is the window there, and it cannot end up behind other windows because the
  console left too early. If the page never loads, the console stays.
- The size is left to the browser to fit on a smaller screen. Whether Edge and Chrome follow
  `--window-size` when they already run, or after the user resized the window, is part of the hand
  check (step 4).
- `--tab` together with `--no-browser` is refused.

## 8. Decisions (29 November 2026: each as recommended)

1. **Which browser profile?** The user's normal one, or one of bacnetio's own in the data folder
   (`--user-data-dir`)? *Recommended: the normal one.* An own profile would lose every setting kept
   in the browser today (language, theme, columns, watch list, plugins), and the user would have to
   set them again. It would also start a second browser process. Its only gain is that bacnetio
   could see when the window closes (8.2).
2. **The console window and quitting.** Today the black console is the program, and closing it
   quits. With the app window there are two windows again. Options:
   a. The console stays as it is. This is the simplest, and the user sees that bacnetio still runs.
   b. On a double-click start, bacnetio minimises its console to the taskbar. Started from a
      terminal, it leaves the console alone. Quitting stays: close the console.
   c. Without a console: bacnetio quits when the last window of the page is gone for some seconds.
      The page tells the server it is alive, and a reload or a second window does not count as gone.
      This needs a new route and care with held values.
   *Recommended: b now, c later as its own step if b is not enough.* Option b needs one small
   Windows call. It keeps the program's state visible (the console still shows its address and
   errors) and adds no route.
3. **Default for everyone, or a switch?** *Recommended: the app window by default, and `--tab`
   for whoever wants the tab.* The app window is what makes the first impression of a program, and
   one flag keeps the old way.
4. **Linux too?** *Recommended: yes, with Chrome or Chromium if found.* It is the same code, and it
   can be checked here with Chromium. macOS only falls back to the default browser, since no one
   tests it.
