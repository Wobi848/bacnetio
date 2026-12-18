# Concept: bacnetio in a window of its own

Status: **approved** on 29 November 2026 with every recommendation of section 8, branch
`app-window`; steps 1 to 3 of section 7 built the same day, the hand check on Windows (step 4) is
open. Follows decision 6 of
[concept-design-2.md](concept-design-2.md).

**Section 9 (no console on Windows, an icon in the notification area) is approved** on
18 December 2026 with every recommendation of 9.13, branch `guardian/tray-build`; it is built in the
order of 9.12 and the hand check on Windows (step 7) is open. It replaces decision 8.2 (b) and (c)
on Windows only. Sections 1 to 8 stay as the record of what was built.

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
┌ [icon] bacnetio — Site Muster — DDC_#21       _ □ × ┐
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
| Quit | close the console | Linux and macOS: close the terminal; Windows: *Quit BACnetIO* (section 9) | by hand on Windows |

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
   **Replaced on Windows by section 9** (18 December 2026): no console, an icon in the notification
   area with *Quit BACnetIO*. On Linux and macOS the terminal stays as in (a).
3. **Default for everyone, or a switch?** *Recommended: the app window by default, and `--tab`
   for whoever wants the tab.* The app window is what makes the first impression of a program, and
   one flag keeps the old way.
4. **Linux too?** *Recommended: yes, with Chrome or Chromium if found.* It is the same code, and it
   can be checked here with Chromium. macOS only falls back to the default browser, since no one
   tests it.

## 9. No console on Windows, an icon in the notification area

**Built** on `guardian/tray-build`, in the order of 9.12 (steps 1 to 6); the Windows part is checked
there with `cargo check` and `cargo clippy` for `x86_64-pc-windows-gnu` and built by the CI on
Windows; step 7, the hand check of 9.9, is in `docs/field-test.md` section 11 and open. As built,
where it differs from the text below:

- **The texts of the tray** are in `web/lang/*.js` under `tray.*` as asked, and the program reads
  them from the files it carries (`src/tray_text.rs`); the language is the one of the Windows user
  interface (`GetUserDefaultUILanguage`).
- **Measured (step 1):** `tray-icon` 0.28 (MIT or Apache-2.0) adds on Windows only crossbeam-channel,
  crossbeam-utils, muda, dpi and keyboard-types to the tree; `windows-sys` is the version already
  used. The size of the `.exe` could not be measured on Linux; the build of the pull request shows
  it. `Cargo.lock` also lists the GTK crates, which the crate needs for Linux and which no build
  here compiles.
- *Open BACnetIO* is not set in bold: the menu library has no default item.
- Without an icon (no desktop, the shell not running) the server still runs; the line *no icon in
  the notification area* goes to the Messages view.
- `--no-tray` is hidden and ignored elsewhere; the browser tests and `tests/mcp_bridge.rs` pass it.
- The first line a second start prints ("already running ...") also goes to the log of the running
  one, which shares the data folder.

### 9.1 Why

Maintainer: bacnetio on Windows should have no console window, but an icon in the notification
area (system tray) with a menu. Seen today (8.2 b): a double click gives two windows. The black
console is minimised to the taskbar, but it is still there, still looks like a program that may
crash, and closing it by mistake ends bacnetio together with running reads and held values. It is
also where messages go (port taken, browser not found, notes) that nobody reads in a minimised
window. Decision 8.2 (c), quitting when the last window is gone, was left for later because it
needs a new route and care with held values. A tray icon answers the same need without guessing.

### 9.2 What the user sees

A double click on the `.exe` shows **no console**. The app window opens as in 2.1, and an icon of
bacnetio appears in the notification area (possibly under the ^ arrow until the user pins it).

```
 tooltip: BACnetIO — http://127.0.0.1:8081/
 ┌───────────────────────┐
 │ Open BACnetIO         │   (bold; also the double click on the icon)
 │ Show messages         │
 │ ───────────────────── │
 │ Quit BACnetIO         │
 └───────────────────────┘
```

- **Open BACnetIO** (and double click, left click is not used): opens the app window as a start
  does (2.2). If it is open already, the browser brings it to the front (hand check, 9.9).
- **Show messages**: opens the app window at the *Messages* view (9.5).
- **Quit BACnetIO**: 9.6.
- Closing the app window leaves bacnetio running, as today; the icon shows that it does.
- The menu is the system's own menu, so it follows the system's light or dark mode and scaling.

Texts of the menu, in the language of the system (the page takes its first language the same way;
the tray cannot read the browser's own setting, see question 4):

| | English | Deutsch | Français | Italiano | Español |
|---|---|---|---|---|---|
| Open | Open BACnetIO | BACnetIO öffnen | Ouvrir BACnetIO | Apri BACnetIO | Abrir BACnetIO |
| Messages | Show messages | Meldungen anzeigen | Afficher les messages | Mostra messaggi | Mostrar mensajes |
| Quit | Quit BACnetIO | BACnetIO beenden | Quitter BACnetIO | Esci da BACnetIO | Salir de BACnetIO |
| Ask before quitting | Still running: {list}. Quit BACnetIO anyway? | Es läuft noch: {list}. BACnetIO trotzdem beenden? | Encore en cours : {list}. Quitter BACnetIO quand même ? | Ancora in corso: {list}. Uscire comunque da BACnetIO? | Todavía en curso: {list}. ¿Salir de BACnetIO de todos modos? |
| Tooltip | BACnetIO — {address} | the same | the same | the same | the same |

The texts live with the other server texts in `web/lang` (skill `new-text`), so the language test
fails when one language lacks them. The yes/no buttons of the question are the system's own and
already in the system's language. French, Italian and Spanish need the check by someone from the
trade, as every text.

### 9.3 The program starts without a console

**Recommended: one `.exe`, linked as a Windows program (`#![windows_subsystem = "windows"]`, for
Windows only), that attaches to the console of its parent when it is given a command.**

- Without a command (the double click, a shortcut, or `bacnetio` typed in a terminal), it never
  attaches. Started from a terminal, the prompt returns at once, as for any window program, and the
  messages go to the Messages view, not to the terminal.
- With a command (`scan`, `read`, `write`, `release`, `interfaces`, `mcp`, also `--help`,
  `--version` and clap's own errors), the first thing `main` does, before anything is parsed, is
  `AttachConsole(ATTACH_PARENT_PROCESS)`. If the standard handles are not valid (started from
  `cmd.exe` or PowerShell without a redirect), they are set to `CONOUT$`, `CONIN$` and `CONOUT$`.
  If they are valid (a pipe, a file, an AI program's pipes), they are left alone. So `read 19 |
  more`, `scan --csv`, `> file.txt` and the stdin and stdout pipes of `mcp` work as today. A start
  from Explorer with a command (a shortcut with arguments) has no parent console and prints
  nowhere, as every window program.
- All command output already goes through `console::say!` (`src/console.rs`) or `eprintln!`, so
  nothing in the commands changes. The tiny Windows-only function that attaches is new, in
  `src/console.rs`, and is the only place that knows.

The weak point, said plainly: `cmd.exe` and PowerShell do not wait for a window program. In a
terminal the prompt can return before the output is complete, and `%ERRORLEVEL%` is not the exit
code. A batch file that runs `bacnetio read 19 --csv a.csv` and uses `a.csv` in the next line
must write `start /wait "" bacnetio read ...`, and PowerShell `bacnetio read ... | Out-Host` or
`Start-Process -Wait`. This goes into README and manual, and into the CHANGELOG as a change.

The second way, **a second `.exe`** (`bacnetio-cli.exe`, linked as a console program, the same
source): the terminal waits and has the exit code, but the release has two files, the one-file
`.exe` of 2.4 is gone, and an AI program's configuration must name the right file. *Not
recommended now.* It remains the way out if the hand check (9.9) or the field shows that
scripts matter more than the one file; it needs only one more `[[bin]]` and a linker argument, no
change of the code. The existing configuration of an AI program (`bacnetio.exe mcp`) works with
both ways, because the pipes are inherited.

### 9.4 The tray: library and threads

**Recommended: the crate `tray-icon`** (the tray of the Tauri project), as a dependency of
Windows only (`[target.'cfg(windows)'.dependencies]`), as `windows-sys` and `winresource` are.

- **Event loop:** the icon and its menu need a message loop on the thread that made them. The
  main thread runs that loop (a plain Win32 `GetMessage` loop, no new window library); the tokio
  runtime and the server move to a thread of their own. Today `#[tokio::main]` owns the main thread.
  For the commands nothing moves (they run as now); only the start without a command changes:
  `main` builds the runtime itself, starts `server::serve` on a thread, and runs the loop. A
  menu click is sent through a channel to the server side (open, messages) or handled in the loop
  (quit, 9.6). Explorer restarting (the icon is gone) is handled by the library, which adds the
  icon again.
- **Size and licence:** `tray-icon` and its helper `muda` are MIT or Apache-2.0, as bacnetio. They
  add a handful of small crates (a channel, a PNG reader for the icon, an error crate); on
  Windows no GTK, since that is only for Linux. *Not measured yet:* step 1 of 9.12 starts by
  running `cargo tree` and comparing the size of the `.exe` before and after, and the numbers go
  into the pull request. Expected: a few hundred kilobytes at most. A second `windows-sys`
  version may come along; to be looked at in the same step.
- **CI:** the job `test` already runs on `windows-latest` with `cargo clippy --all-targets -D
  warnings`, so Windows-only code is checked there and nowhere else (not on Linux, where the
  development happens). `tray-icon` builds with the MSVC toolchain there. The build without
  default features (`--no-default-features`, no SC) does not touch it. The release build (`x86_64-pc-windows-msvc`)
  needs nothing new. The UI test job uses `--no-browser`; see `--no-tray` below.
- **The alternative** is no new crate: `Shell_NotifyIconW`, a hidden window and a popup menu with
  `windows-sys` (it is a dependency already, three more feature flags), about 250 lines of
  `unsafe`. It saves the dependency but costs hand-written code for every Windows quirk (icon
  again after Explorer restarts, DPI, the menu closing when clicked elsewhere). *Recommended: the
  crate; if step 1 shows its dependencies are heavy, the hand-written way.*
- **The icon** is the one in `assets/icon.ico` that `build.rs` already embeds.
- **Headless:** a hidden flag `--no-tray` (like `--test-loopback`) runs the server on the main
  thread without an icon. The browser tests and the CI on Windows use it, so no test depends on a
  desktop. Every real start has the icon, also `--no-browser`, and also the start that
  `bacnetio mcp` makes for an AI program (otherwise a bacnetio would run that nobody can see or
  quit; see question 3).

### 9.5 Where the messages go

Today the console is the place of: "bacnetio is running at ...", "Close this window to quit.",
"No browser ... found; using the default browser", "Cannot start {browser}: ...", "Open {url} in
your browser.", the notes and warnings (cannot save the write log, the earlier search cannot be
read, the remembered site starts empty, plugin notes, SC files, a device not known again, the
recording backup) and the fatal "Error: ..." with "Press Enter to close". About 25 places call
`println!` or `eprintln!`.

**Recommended: one place for them, shown in the app and kept in a file.**

- A small module `messages` (pure: the lines, the time, a limit) keeps the last 500 lines in
  memory in the session state, and the server appends each line to `bacnetio.log` in the data
  folder. The file is cut at 1 MB (the old one becomes `bacnetio.log.1`), so it never grows
  without end. Without a data folder (no `LOCALAPPDATA`), only the memory.
- The `println!` and `eprintln!` of the server and of the functions it calls are replaced by one
  macro, like `say!`, that sends the line there, and also to the console when one is attached
  (Linux, macOS, a terminal start). On Linux and Android nothing is seen to change, except that
  the lines are in the Messages view too.
- **The view:** *Messages*, a second tab in the drawer next to *Activity* (to be checked against
  the drawer's code at building), a list of time and line, newest at the bottom, with *Copy* and
  *Save as file*. It is read through a new route `GET /api/messages` (skill `api-route`: guard,
  `docs/api.md`, test; reading only, nothing writes to a device). A line that is a problem
  (Warning, Error) is marked in the state colours. The status bar chip shows a dot or a count only
  for a warning that is new since the view was last open (small, not a pop-up).
- **Show messages** in the tray opens the app window at that tab (`/#messages`, which the page
  reads at start, like the other places it opens by address).
- **Errors before the server runs** cannot go to a page that is not there: the fatal start error
  (the data folder cannot be written, no port at all) and a panic are written to the log file and
  shown in a system message box with the text, as "Press Enter to close" did. A panic hook does
  the same.
- **Port taken:** unchanged (the next free port is taken); the line goes to the Messages view and
  the tooltip shows the port in use. **No browser found or cannot start:** the line goes to the
  Messages view and the default browser is used; if that fails too, a message box shows the
  address.
- **Why not `AllocConsole` when asked ("Show messages" opens a console):** a console made by the
  process itself ends the process when its close button is pressed (the system sends the close
  signal and ends the process after a few seconds), the same trap as today, only hidden. It could
  be made to survive by removing the close button, but then the user has a window that cannot be
  closed. The Messages view is a page like the rest, searchable and copyable, and the file serves
  anyone who wants a text editor.

### 9.6 Quitting

- **Quit BACnetIO** asks the server, in process (not through HTTP), what is running: a search, a
  reading of a device or of many, a scan of object lists, a recording, a capture, a held value
  (written by the user through bacnetio and not released; they stay in the device after
  quitting, as the warning before closing a tab already says). The server already knows all of
  these for the status bar and the leaving check (`src/server/session.rs`, `recording.rs`,
  `capturing.rs`); the function that lists them is one, shared with the status bar where possible.
  Which of them lose data when the process ends (a running capture, a recording not yet saved
  beyond its backup) is looked up in the code at building and named in the question.
- **Nothing running:** quits at once. **Something running:** a system question with the list in
  the language of the menu (9.2), default button *No*. *Yes* quits, *No* leaves everything. The
  question is the system's own message box, not the page, since the page may not be open. It does
  not write to a plant, so it needs no unlock. A held value is only named, not released; to release
  it the user opens the page.
- **How it ends:** the server stops gracefully (new: `axum::serve(...).with_graceful_shutdown`,
  today the process is just ended), so `running::forget`, the write log and the BACnet connection
  (the port 47808 is closed) are finished first, then the loop ends and the process exits. A
  step waits at most 5 seconds, then the process exits anyway.
- An open app window stays open and shows the lost connection (the page already copes with a
  restart of the server, `run` in the traffic). bacnetio cannot close a window of Edge or Chrome
  it did not start as its own process; it does not try.
- Ending the process in the task manager, or a shutdown of Windows, works as today (the
  next start finds the old port note unanswered, `running.rs`).

### 9.7 A second start, autostart

- A second start while one runs behaves as today (`running.rs`): it opens the running one and
  ends. It makes no icon of its own, and it prints nothing; if it cannot open the page, a message
  box names the address.
- Double click on the icon or *Open BACnetIO* does the same as such a second start, without a
  second process.
- **No autostart** with Windows. bacnetio is a tool opened for a job; an icon that is there on
  every login would be a program that is "always on", which a work tool for a plant should not be
  without being asked. A user can put a shortcut in the Startup folder.

### 9.8 What stays

- **Linux, macOS, Android:** unchanged. Linux and macOS keep the console of their terminal (the
  messages also go to the Messages view); `windows_subsystem` and the tray are `cfg(windows)`.
  Android does not start the server through `main`.
- **The page** is unchanged apart from the Messages tab; every function that writes to a plant
  is as before (unlock, confirmation, log).
- `src/server/console.rs` (minimising the console, decision 8.2 b) has no use on Windows any more
  and goes, with its test: there is no console to minimise. Its `is_own` and `minimise` are not
  kept for "if a console is there" because with the Windows subsystem there is none.

### 9.9 What can only be tested by hand on Windows

Unit tests (no desktop needed): the lines and the limit of the message list, the cut of the
log file, the choice of the menu's language from the system's language tag and the text of
each language, the list of what is running for the quit question, the graceful shutdown with the
server on a test port, the new route. The language test covers the five texts. The browser tests
see the Messages tab as any page (against the simulators). CI on Windows builds and runs the
command tests (`tests/mcp_bridge.rs`, `read.rs` and the others) against the new exe, which proves
that the pipes and the output still work when the exe is a window program.

By hand, on Windows 10 and 11 (written in the pull request):

1. A double click: no console flashes, the app window opens, the icon is in the notification area
   and in the pinned list, the tooltip has the address.
2. Menu and double click on the icon; the menu in light and dark mode and at 150 % scaling.
3. *Show messages* opens the Messages tab; a forced warning shows there.
4. *Quit* idle, and with a search, a recording, a capture and a held value running: the question,
   *No* and *Yes*, and that the port 47808 is free afterwards.
5. The icon again after Explorer restarts (task manager).
6. `cmd.exe`, PowerShell and Windows Terminal: `bacnetio scan`, `read`, `--help`, redirect to a
   file, a pipe, the exit code behaviour as written in 9.3; `bacnetio.exe mcp` started by a real
   AI program (Claude Desktop, VS Code).
7. A second double click while it runs; the app window of Edge in front, not a second one.
8. The start with Edge missing (Chrome, then the default browser), and with no data folder.
9. The check of the five languages by switching the system's language (one at least from the
   trade for French, Italian and Spanish).
10. Windows Defender and SmartScreen: a window program without a console is not more suspect than
    a console program, but the first download is looked at anyway.

### 9.10 Functions and where they live on

Every function of the console today (list of docs/concept.md section 3.3: "Command line", "The
start opens the interface", "Quit by closing the console"), and the messages it carries.

| Function | Today | After (Windows) | Test |
|---|---|---|---|
| The address of the running bacnetio ("bacnetio is running at ...") | console | tooltip of the icon; first line of the Messages view | unit test of the text; by hand |
| Quit ("Close this window to quit") | close the console | *Quit BACnetIO* in the menu; the task manager as before | unit test of the shutdown; by hand |
| Quit asks while something runs | nothing (the console just closes); the page warns only for held values when the *tab* closes | the question with the list | unit test of the list; by hand |
| Minimise the console after the first page | `server/console.rs` | no console, so nothing to minimise; the file goes | the test of it goes with it |
| Notes and warnings (write log, search, site, plugins, SC, recording, devices not known) | console | Messages view and `bacnetio.log`; on Linux also the console | unit test of `messages`; `ui` test of the tab; `tests/api.rs` for the route |
| No browser found / cannot start / "Open {url} in your browser" | console | Messages view; message box if nothing opens | unit test of the text (`server/window.rs`); by hand |
| Port taken, next free port | console line | Messages view and tooltip | the existing server test and a check of the line |
| Fatal start error with "Press Enter to close" | console | message box and log; the panic hook the same | by hand |
| "Already running; opening it there" | console line | silent; message box only if the page cannot be opened | `running.rs` tests; by hand |
| Command line: `scan`, `read`, `write`, `release`, `interfaces`, `--help`, `--version` | terminal | the same terminal, by attaching to the parent console; redirect and pipe work | the existing command tests on Windows CI; by hand (9.9, 6) |
| `mcp` over stdin and stdout | terminal pipes | the same, inherited pipes | `tests/mcp_bridge.rs` on Windows CI; by hand with a real AI program |
| `mcp` starts a bacnetio when none runs ("starting one without a window", stderr) | stderr of the bridge | the same; the started bacnetio has the tray icon | `tests/mcp_bridge.rs`; by hand |
| `--tab`, `--no-browser`, `--web-port`, `--data-dir` | flags | unchanged; `--no-tray` (hidden) new | `main.rs` unit tests |
| Waiting of a terminal for the command | `cmd` waits | does not wait (9.3); `start /wait` | by hand; README |

docs/concept.md section 3.3 gets these rows when built: *Quit*, *Messages*, the start without a
console, and the changed rows "Quit by closing the console" and the one of the minimised console.

### 9.11 Compatibility

- Nothing stored changes. The new file is `bacnetio.log` (and `.1`) in the data folder.
- No flag is renamed or removed. `--no-tray` is hidden and new. The commands, their output and
  their pipes stay; what changes is that a terminal does not wait for them (9.3). This is a
  deliberate change of behaviour on Windows and goes into the CHANGELOG under "Unreleased",
  *Changed*, with the way to wait; the new tab and the tray under *Added*. A minor version.
- README, Usage, and `docs/manual.md` lines 30 to 45 ("quits when its console is closed",
  "the console is minimised") are rewritten: icon, menu, Messages, quit. `docs/api.md` gets
  `GET /api/messages`, `tests/docs.rs` checks it. The `.exe` stays one file.
- Concept 8.2 (b) and (c): marked as replaced on Windows (done, see 8.2).

### 9.12 Order of building

1. Measure: add `tray-icon` for Windows alone and compare the dependency tree and the size; stop
   and report if it is not small. (The Linux build and CI must not change.)
2. `messages` module, the macro, the replacement of the `println!` and `eprintln!` of the server,
   the route and the Messages tab, five languages, tests. Works on Linux first, which is where it
   is tested here.
3. The windows subsystem, the attach function, `--no-tray`, the panic hook and the message box;
   the CI on Windows shows that the commands and `mcp` still work.
4. Runtime on its own thread, the icon and the menu, open and messages.
5. Quit with the question and the graceful shutdown; the function that lists what runs.
6. Remove `server/console.rs`; README, manual, CHANGELOG, concept.md 3.3.
7. The hand check on Windows (9.9), by the maintainer.

Steps 2 and 5 (without the tray) are also useful alone; the order leaves everything working after
each.

### 9.13 Recommendations, approved on 18 December 2026

1. **One `.exe` with attached console, or a second `bacnetio-cli.exe`?** *Recommended: one `.exe`
   with `AttachConsole`* (9.3). It keeps the one file, and the existing configuration of an AI
   program. The price is that terminals do not wait for it. Switch to the second file if the
   maintainer's users script bacnetio more than the one-file `.exe` is worth.
2. **`tray-icon` or hand-written with `windows-sys`?** *Recommended: `tray-icon`,* decided after the
   measurement of step 1 (9.4).
3. **Icon for a bacnetio that `bacnetio mcp` started?** *Recommended: yes,* with the tooltip, so the
   user can see and quit it. Without it, a program runs that nobody sees.
4. **Language of the tray:** the system's, or the one chosen in the page? *Recommended: the
   system's* now. The page keeps its own choice in the browser, where the server cannot read it;
   a route that stores the page's language in the data folder would follow it, but is more than
   this is worth until someone asks.
5. **Quit while something runs:** ask, as in 9.6? *Recommended: ask only when something runs, the
   default button is "No", a held value is named but not released.* Alternative: never ask
   (the page's warning applies only to closing a tab).
6. **Messages: both the tab and the file?** *Recommended: both* (the tab for the user, the file
   for support and for errors before the page exists). Alternative: file only, with *Show
   messages* opening it in the text editor; simpler, but then the page has no place for a warning
   it cannot show.
7. **A dot on the status bar for new warnings?** *Recommended: yes, small,* since nobody opens a
   tab to look for what might be wrong. Alternative: none.
8. **Autostart:** *Recommended: no* (9.7).
