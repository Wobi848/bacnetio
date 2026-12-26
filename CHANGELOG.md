# Changelog

All notable changes for users of bacnetio.

## Unreleased

### Added

- On Windows BACnetIO can be installed and updated with [Scoop](https://scoop.sh) ([README](README.md#download)).
- Each release has a file `SHA256SUMS` to check a download against.

### Fixed

- A single request the browser loses while the page loads no longer leaves the page without devices or points and saying that BACnetIO is not running: a reading request is asked once more. Requests that change something are never repeated.

## v0.9.0 (23.12.2026)

### Added

- A notice above the page when BACnetIO hangs: it still runs but gives no answer for about 20 seconds, so what is shown is old. Until now only an ended BACnetIO was told.
- Android: when a recording is started, the app asks once whether BACnetIO may go on with the screen off; without that, Android cuts the network after a while and the recording has gaps.
- `GET /api/busy` says what runs now ([docs/api.md](docs/api.md)).
- The simulated site (`examples/simulated_site.rs`) gives the devices behind its routers real points (room temperature, a setpoint with a priority array, a fan command, an operating mode with state texts, served by devices of the BACnet library with 480 octets and no segmentation), a slow trunk with a station that loses requests in a fixed pattern behind Router-B, and device IDs answered twice (4194303 and an ordinary one); `tests/simulated_site.rs` reads, writes and releases through it.
- The help has a guide «Find a device in a long list»: search, filters, the result of the last search, and that exports and *Read object lists …* take only the shown devices. The guide on exports points to it.
- The device list has the same *Choose several* boxes as the point list: *Choose several* in the title bar puts a box on each device, with the count, *All in view*, *None* and *Of the selected devices* above the list. Several devices can now be chosen by touch, without `Ctrl` or `Shift`.
- Words that were only a tooltip (why a request failed, what an extension found, what differs in a comparison, why a COV was refused) also show when tapped, as a message at the bottom. The mouse keeps its tooltip.
- `GET /api/info` has `ai` (whether AI access exists) and `android` (whether this is the Android app); an older page or server without them is taken as a computer.
- **A recording's values can be had again after a restart or a crash.** The recording page shows the values of the earlier recording (from when to when, how many values of how many points) with *Export CSV*, the same file the page exports, and *Discard these values …*, which asks first. The recording is not resumed: BACnetIO reads the plant again only when you press *Start recording*. A new recording no longer overwrites the earlier one: it stays as `recording-earlier-<number>.csv` in the data folder until it is discarded, the 5 newest are kept (by their order, not by the times they hold). This holds within a session too: when you stop, remove a point and start again, the old values are kept first. A file that cannot be read as a recording is kept as `recording-unreadable-<number>.csv`, never deleted. *Clear values* now says it deletes the values and their saved copy. New routes `GET /api/recording/earlier`, `GET /api/recording/earlier/{id}/csv` and `POST /api/recording/earlier/{id}/discard` ([docs/api.md](docs/api.md)).
- An open page follows what changes outside it. When BACnetIO ends, a notice above the page says that it is not running and that the values shown are old, until it answers again (one missed answer is not yet an end). When BACnetIO is started again, the page loads devices, trunk, SC network, recording, held values and sites anew and keeps the area, the open device where it is still known, filters and typed text. Alarm messages, held values, the log, the recording and the list of sites changed in a second window or by the AI access show by themselves within seconds; the count at *Problems* includes the alarm messages. `GET /api/messages` answers `changes` (counters, see [docs/api.md](docs/api.md)); older pages ignore it. A restart is loaded again if the first try failed, and a second start during the load is loaded in turn; the unlock for changes, every question about writing, releasing or leaving, the change of many points (a running one ends and says how many points it had written), the proposal of the AI and the open point close, and the plant is asked for nothing unasked. If another window shows another site, the page shows that site too, so that what it exports is what it shows, once that site is complete (it waits while the other window still searches), and what was read of the old site's devices (plant view, BBMD tables) is forgotten. These redraws, also those of the loads after another site or a new start, wait while a list field is in use (open, or touched a moment ago) or the pointer is on a chart; a closed field that only keeps the focus no longer holds them back.

### Changed

- The properties of an object (its technical details, `GET .../properties`, and what an extension asks) of a device that does not answer are told after two unanswered requests, about 8 seconds, instead of 17, over a minute. A device that only ignores ReadPropertyMultiple is read as before.
- Live values tell a device that went off after about 10 seconds instead of about 40 (on MS/TP about half a minute instead of several). `POST /api/devices/{instance}/values` asks a device that answers neither the question for its limits nor one small request no further.
- Android: a BACnet/SC hub that the network Android prefers does not reach (no answer, or no socket) is now also dialled in each other network of the phone, for a hub in the plant's own Wi-Fi while mobile data is on. The name of the hub is looked up in the same network; the way that worked is tried first on every reconnect, found again by the phone's address after Wi-Fi was lost and came back. A refusal by the hub (TLS, certificate) ends the dial as before, the checks are not weaker, and the failure shown is the preferred network's. A reconnect now waits at most 10 s for an answer. Tried in the emulator, not yet on a real phone ([concept](docs/concept-sc.md)).
- MS/TP: when the USB adapter is pulled out while BACnetIO is on the trunk, BACnetIO says so. The navigation pane shows *The adapter on … is gone* instead of the timing, with one button *Listen to the trunk again* (it opens the search settings on MS/TP; BACnetIO still joins a trunk only after listening). Requests fail at once with the reason instead of "no answer", the log gets an entry, and the dead port is closed so the adapter has its name again when plugged in. Held values stay held and say that releasing them needs the trunk; a running recording shows gaps (also while you listen, until you joined a trunk again; the last values before the loss are saved at once) and goes on once you joined the trunk again, with points recorded on change of value subscribed anew. The status bar says the adapter is gone, *Search* leads to listening, and a search over BACnet/IP is not held back by values held on the lost trunk. `GET /api/mstp/trunk` has a new field `adapter_lost` (`timing` is `null` then); the other fields are unchanged. Only a failed read of the serial port counts: where a system fails only on writing, nothing is noticed ([concept](docs/concept-mstp.md)).
- Android: the device is kept awake only while the app is on the screen or something runs (a search, a reading, a recording, a capture); before, always, until *Stop*.
- Android: the notice of a new version leads to the app's file itself.
- The *Filters* panel of the device list has its title above the groups, and its buttons *Reset filters* and *Close* stay in view while the groups scroll; the words of the ticks are set in plain type, only addresses stay monospaced. No filter was removed or renamed.
- The unit's name in a point's details follows the interface's language ("% (Prozent)"). It is kept for the units common in building automation; in the other languages any other unit shows its symbol alone, and the English BACnet name only where it has no symbol. The API field `units_name` is unchanged.
- The empty device list ("Not searched yet") has the button *Find devices*, as the other empty pages have theirs.
- Android app: the settings no longer show AI access (it has none there) or the keyboard shortcuts, the activity has no *Only AI* filter, and the help leaves out the guides on AI access, MS/TP and the keys; the other guides name the boxes of *Choose several* instead of `Ctrl + click` and leave out `Ctrl+F`. Nothing changes on a computer.
- Words that said *this computer* now say *this device* (or *this computer or phone* where the device could be taken for a BACnet device, also in the texts on the SC key and the hub that cannot be reached), the firewall hint no longer names Windows, and the message when copying fails no longer says only a secure address helps; in all five languages.
- On a phone, the Android back key closes an open context menu (long press) first, and closes the Activity drawer even while one of its fields has the focus, instead of leaving the device behind it. `Esc` keeps its meaning: in a field of the drawer it still leaves the drawer open.
- In a window of 441 to 999 px (a phone in landscape) the details fill the window, as on a narrower phone, instead of sitting 440 px wide at the left.
- Before the first search the folded head of a phone stands open as before, and a tap on it now folds it.
- The status bar of a phone breaks into lines, so that every chip can be reached.
- The fields for a new value, an address and the networks of a narrowed search ask for the ordinary keyboard on a touch screen, which always has the minus, the colon, the comma and the dash.
- On a touch screen the search settings no longer put the cursor in the subnet field at once, so the keyboard does not open over the dialog; on a desktop they do as before. The keyboard changing the window's height no longer draws the page again, only a change of width does; a desktop window made lower is drawn again, so a menu fits it.
- Charts under a finger: a tap shows the value at that place and keeps it, even through a redraw, until the next tap elsewhere; a scroll leaves no value, a sideways drag zooms where dragging zooms with a mouse, a vertical drag scrolls the page, and a drag the browser cancels ends without zooming.
- On a touch screen buttons, removable chips (in the status bar, the filters and the recording mode), tick boxes, the entries of the context menu, file buttons and the head of the sidebar are at least 40 px high to hit; on a desktop they stay as they were.
- The recording backup (`recording-utc.csv`) is also written at the first round and when you stop, not only every minute, and *Clear values* removes it; before, a stop within the minute and a cleared recording left old values that nothing could read. It is written aside, flushed and renamed, so a crash cannot leave a half-written file, and saves from the sampler, *Stop* and *Clear values* never cross. The earlier recordings are read line by line off the server's request threads and the page is drawn without waiting for them. The site, the plugin settings and the AI access settings are written the same way. A line cut off all the same is left out when read.

### Fixed

- A new search lists only devices that answered it. A device that was gone stayed in the list when something still asked it during the search (live values, an extension), and after a search of another network over another BBMD or port the devices of the last site could stand among the new ones.
- A device that goes off while *Live values* are on is told (*The device does not answer*) once a round brings no value, instead of leaving the old values standing silently; the values come back by themselves when it answers again. In all five languages.
- Opening a second device while the first is still being read no longer makes the page say "Ready" and hide *Stop* while the second is read; a failure of the first reading no longer shows on the second device.
- *Device by IP …* and the search by address say "no BACnet device answers" when nothing can be sent to the address (no route, wrong subnet), instead of "answers but refuses to tell its device ID".
- **Two devices with one device ID are told again, also behind routers.** The BACnet client keeps one address per ID and drops the other device's answer to the broadcast, so a search could list one device and say nothing. It now takes every answer in, also a burst of them, and the note `duplicate_id` names the ID and every place it answers from: devices on the local network, and devices behind one router (network and station). Its code and fields (`instance`, `addresses`) stay, and it gains `used`; a device behind a router is written `router → network:station` with the station as the list writes it (*10.0.0.5 → 132:MS/TP 3*, before: hex *03*). The text is in all five languages. A device that moved to another address between two searches is still no duplicate.
- **One device per shared ID, the same for reading and writing.** Where devices share an ID, BACnetIO works with the first row of the list: every reading, live value, recording, object list run and write by that ID goes to it, so a person no longer sees the values of one device and writes to another. The note names which one (`used`); opening the other row opens that same device (before, a write went to the first row and a read to the one the client heard first; v0.8.1 kept "the one that was aimed at"). The details and object list a search reads belong to that device, the other rows show none.
- The same station of one network behind two routers is no longer told as two devices with one ID, but as a network behind several routers.
- A search through a BBMD after the computer slept registers there anew; before, it could find nothing for some minutes.
- MS/TP: a USB adapter plugged in or pulled out shows in the open search settings by itself within seconds, and one just plugged in is chosen; before, the list stayed as it was when MS/TP was first opened.
- Android: choosing a file works (*Install extension …*, loading a site file, the files of BACnet/SC); before, the button did nothing.
- Android: files made in the page (*Save as file* of the messages, a device's File object, a file an extension hands over) are saved in Downloads; before, *Could not save: unknown protocol: blob*.
- Android: *Print* in the print view opens Android's print dialog, also to save as PDF; before, it did nothing.
- Android: *Stop* in the notification also closes the app; before, the page stayed without BACnetIO behind it, and opening the app again did not start it.
- Android: the app comes back when Android ends the page for lack of memory, and a running recording goes on.
- Android: the port of the page, and with it the settings kept in the page, stays the same when BACnetIO is started again right after *Stop*.
- Android: *Stop* right after the start ends BACnetIO too; before, it could go on unseen, and the app opened next did not start.
- Android: BACnetIO sends through the adapter chosen in the search settings. Before, Android sent everything over the network it prefers: with mobile data on, a plant's Wi-Fi without internet was never asked and the search found nothing. When Wi-Fi was lost and comes back, the open connection goes on in it.
- Android: the app's own dialogs, messages and the notification use the language chosen in the page; a failed export says why, in that language; when BACnetIO does not start, the page shows the end of its log.
- Android: an export that fails leaves no empty file in Downloads; the notification has the BACnetIO icon instead of a black disc.
- Firefox: a menu opened with the mouse and closed with `Esc` gives the keyboard focus back to its button for good; before, the next redraw dropped it.
- Clicking a row and at once another field (such as the filter) no longer lets the list take the focus back, so that what you type goes to the field.
- Going back to the site from a point list with the boxes on no longer leaves the boxes in the device list, where a tap would tick instead of open. Italian *Choose several* is worded for devices as well as points.
- A page in another tab or a minimised window no longer keeps asking the devices: the value and properties of an open point, the watch list and *Live values* wait until the page is in view again. A round over a long watch list stops at the next point instead of asking the rest, and the open point is read again at once when the page comes back, so a write does not decide on priorities that are hours old.
- Loading a site file that is not one (a list, a cut-off file, another program's JSON) says so in the page's language; before, some of these told to restart BACnetIO. `POST /api/site.json` answers `400` with `{ "error": … }` for them ([docs/api.md](docs/api.md)).
- A site file over 64 MB is refused with `413` and `{ "error": "the site file is too large: more than 64 MB" }` instead of the framework's plain text.
- A page left open for days asks for a new version again once a day (before, only when it was loaded), still only while *Look for new versions* is on, also in a browser that keeps nothing.
- Sites (delete, rename, open) and the *Release* of a held value are addressed by name and value, not by their place in a list: when another window changes the list, a click no longer hits another site or releases another value.
- **Writing under strain.** A double click on a button that writes (*Write value*, *Release*, *Write anyway*, *Change …*) sends one write, not two; before, both reached the device and the log. A write or release that gets *no answer* now says *it is not known whether the device took the change* (in the log and the API error too), and the value you typed stays in the field. A *Release* of a slot you hold reads the slot first, as the list of held values does: where another window or system wrote over it meanwhile, it says so, keeps that value and shows the slot as it is now (before, it released the other value). *Change many points* stops at the first point the device does not answer instead of waiting out each of the others (*N not tried*), and the table shows the description as written, so that setting a description and clearing it again in one session works (before, the second change was left out as *already so*). A number that would round down to zero (`1e-400`) is refused instead of written as 0. A very long refusal text wraps inside the details instead of running out of them.
- Recording over hours: the page no longer fetches the whole recording every two seconds. While it runs it asks only for the samples of the last half minute (`GET /api/recording?since=`, new field `count` per point), and the one-by-one charts are drawn from a few hundred values like the compare charts: 8 hours of 20 points at 1 s took a 19 MB answer and 6.5 MB of drawing per redraw before, now a few KB to some 15 KB and 0.3 MB.
- Recording: a device that is off no longer slows the recording of the others. The devices are read side by side; before, one device that did not answer held every round back by seconds. Its points show gaps, the others keep their interval. On an MS/TP bus the devices are still read one after the other, so there a silent device holds up those on its bus.
- Recording: the hours between *Stop* and the next *Start recording* show as a gap; the chart drew a line across them. The figures say *without a value* for gaps, whatever their reason.
- Recording: when the computer's clock is set back (by a person or the network time), the times of the samples go on from the last one instead of running back, so chart and CSV keep their order and no row is merged with an older one.
- Recording: *Clear values* asks before it deletes values and their saved copy for good.
- Recording: when the values cannot be saved to the data folder (disk full, read-only), the recording page says so with the reason, in the interface's language; the recording goes on in memory. Before, only the Messages view said it, in English. `GET /api/recording` has the new field `save_error`.
- CSV exports: a text from a device that begins with `=`, `+`, `-` or `@` (a point named `=HYPERLINK(…)`) no longer runs as a formula in Excel or LibreOffice: an apostrophe is put before it. Numbers, the EDE file and the Excel files are unchanged.
- **A short window is usable.** In a narrow window as low as a phone on its side or a page zoomed to 200 % on a 1366 × 768 screen (up to 600 px high), the head, the title bar and the status bar left the point list a few pixels, so no point could be reached; the page now scrolls as a whole there, and only the status bar stays. The heads *Instance* and *Type* of the point list no longer run into each other in a list under 760 px wide.
- **Everything that opens a device works from the keyboard.** The results of the site search, the problems and the watch list can be reached with `Tab` and opened with `Enter` or `Space`; before, only the mouse opened them.
- **The keyboard focus is no longer lost.** A list with no row chosen shows a focus ring; after *Find devices*, or `Enter` on a device, the focus goes to the list that takes its place (before: to the top of the page); the *Watch* and *Record* switches of a point keep the focus when pressed.
- **Marked text stays marked.** Text marked with the mouse to copy it (in the details, for instance) was taken from under the hand by the next redraw of a poll or of live values; such a redraw now waits until the marking is gone, at most 15 seconds.
- An object or device whose name is only spaces is called by its type and instance (*Analog input 2*), as one without a name; its row looked empty.
- **A second window follows the language and the look** chosen in the first, without a reload.
- **Choices hold where the browser keeps no storage** (full, or blocked in a private window): the theme, the accent colour, the background and *Look for a new version* took no effect at all there; now they hold until the page is reloaded.
- **Typed search settings are kept** when the page is loaded again, also when no search was started from them.

## v0.8.1 (19.12.2026)

### Added

- A plugin package may bring an icon of its own: `manifest.json` takes an optional `icon`, the path of an `.svg` file in the package (at most 32 KB, checked at install and refused in words). It shows in the navigation pane and in *Settings → Extensions* as a one-colour silhouette in the colour of the text around it, in light and dark; without one, or when it cannot be loaded, the puzzle piece stays. Plugin API stays 1; packages and installed plugins without the field load as before, and an older BACnetIO ignores it. `GET /api/plugins` has `icon` where one is named ([docs/plugins.md](docs/plugins.md)).

### Changed

- Command line: `scan`, `read`, `write` and `release` close their connection on every way out, also after an error and on Ctrl+C, so that on an MS/TP trunk bacnetio leaves the token ring in order. Ctrl+C ends the command with exit code 130 (a second one ends it at once); an interrupted `write` or `release` says that it is not known whether the device took the command, and nothing is retried or released. Ctrl+C while the trunk is still being joined lets the join finish and closes it at once, instead of dropping a half-open connection. Closing waits at most 5 s.
- A device that a new search found behind another router, on another network or at another address is asked there from then on; before, requests could still go to the older address. Several devices sharing one ID keep the one that was aimed at.
- On MS/TP and routers, an answer from a network with no station address is no longer listed as a device (a read would have gone to every device on that network); the Messages view tells it as a warning, once per device and network for a search.
- The command line writes the CSV file of `read` and `scan` before the table.

## v0.8.0 (18.12.2026)

### Added

- Device list: *Filters* (network, router, vendor or model, IP address or range, device ID range, answers or not, objects read or not, with alarm or fault, last search) in a panel, shown as chips above the list with a count (*3 of 60 devices (search network 42, filtered)*) and *Reset filters*; a column *Network* between *ID* and *Address* where devices are behind routers; and, after a search narrowed to networks, an address or an ID range, *Only the result of the last search* beside *All devices*, with the marks *new* and *found*. The filter lives in the server once: `GET /api/devices` and the arguments of the AI access tool `devices` use it, which also answers `total`, `last_search` and `new` / `found` per device. `GET /api/scan` and the site file have `last_search`. The exports of the device list (CSV, Excel, site Excel, EDE) take the shown devices while some are hidden, with a tick to take all, and *Read object lists …* offers *Of the shown devices*; the downloads take `?devices=` for it ([concept](docs/concept-device-list.md)).
- **Windows: an icon in the notification area instead of a console window.** BACnetIO shows an icon with the address as tooltip and a menu *Open BACnetIO* (also double click), *Show messages* and *Quit BACnetIO*, in the language of Windows, also for a BACnetIO an AI program started with `bacnetio mcp`. *Quit BACnetIO* asks only when something runs (a search, a reading, a recording, a capture) or values written by BACnetIO are held, with *No* as the default button; held values are named, not released. No autostart. An error before the page exists, a crash and an address nothing can open are shown in a message box and written to `bacnetio.log`.
- **Messages**: a second view of the drawer beside the activity (*Messages*, also from the address `#messages`) lists what BACnetIO tells you besides its pages: where it listens, notes and warnings such as a write log that cannot be saved, with *Copy* and *Save as file*. The same lines are kept in `bacnetio.log` in the data folder (cut at 1 MB, the older one is `bacnetio.log.1`). A warning you have not seen yet shows as a small *● Messages* mark in the status bar. New route `GET /api/messages`; a note of a command run in a terminal still appears there too.
- A website, https://wobi848.github.io/bacnetio/, with screenshots and downloads; a list of what BACnetIO was tried with ([docs/tested-with.md](docs/tested-with.md)) and a *Field report* issue form for your own results.
- A pre-release (such as `0.8.0-beta.1`) is told when the full release of its numbers is out. Pre-releases themselves are never offered.
- AI access: `read_device` narrows the points to an object type, a part of the name or the ones in alarm, fault, overridden or out of service, and pages through them with `offset`; before, the points after the first 500 could not be listed. `request_log` pages through the whole log with `offset` and `limit`, also only its problems.
- AI access: `request_log` refuses a `limit` below 1 with an error instead of taking it as 1, and `devices` carries `station` of a device behind a router, as `GET /api/scan` does.
- The activity shows who asked: the AI, you or BACnetIO itself (column *Source*: *AI*, *By hand*, *Program*). An AI tool call stands as one row with its requests below, folded when it sent more than 5 and none failed; *Only AI* shows just those, and copying a call copies its requests too. *Settings → AI access → What the AI did* shows the latest five calls with what came of them and *Show all in Activity*. In the web API: `source` (now on every entry: `ai`, `hand`, `program`), `call`, the entries of kind `ai_call` with `tool`, `requests` and `decision`, and `dropped` in `GET /api/traffic`; `id`, `result` and `problem` for the `calls` of `GET /api/ai-access`; `source` in a device's request log. The AI's `request_log` has the source of every entry. Before, a single read by the AI was logged as *by hand*.
- MS/TP: **Max_Master** can be set where BACnetIO joins a trunk (1 to 127, at least its own address), filled in with what the stations poll up to where listening showed it. Listening also lists the free addresses. In the web API: `proposed_max_master` of `POST /api/mstp/listen` and `max_master` of `POST /api/mstp/search`.
- A network number that several routers name is warned about, above the device list and in the search notes of the web API, the AI access and the command line (`network_shared`): *Network 42 is behind 5 routers: the network number is probably used twice*.
- The details of a point beside the list have a *Close* button (from 1200 px); the list takes the width back, and the column stays closed until a point is opened by a click. `Esc` works as before. The column's width can be set by dragging its edge or with the arrow keys (as before); this is now described in the manual.
- The commands `scan`, `read`, `write` and `release` work on an MS/TP trunk: `--mstp PORT` (such as `COM7`) with `--baud` and `--station`. As in the program, bacnetio first listens, finds the speed when `--baud` is left out, takes the free address right above the highest station when `--station` is left out, and refuses a station that answered.
- On an MS/TP trunk the navigation pane says whether BACnetIO answers the token in time, with the counts since joining: tokens passed on, answers too late to send, answers sent late, sends that waited for a quiet line, token passes repeated, token made anew, and the longest timer delay. `GET /api/mstp/trunk` has them as `timing`.
- The simulated MS/TP station takes `--fault wrong-baud`, `--fault keeps-token` or `--fault no-answer` to fail the way real stations do; tests show what BACnetIO says in each case.

### Changed

- Device list: *Address* shows only the station of a device behind a router (its router and network are in the tooltip, on a phone the network stands before the station); the network has its own column. Copied rows (`Ctrl+C`) end with the network. The device list as CSV and Excel also holds a device opened with *Device by IP …*. In the search field, a routed device's station is found as the web API words it (`MS/TP 12`) in every language.
- **Windows:** the commands (`scan`, `read`, `write`, `release`, `interfaces`, `mcp`, `--help`, `--version`) print into the terminal they were typed in, and redirects and pipes work as before, but `cmd.exe` and PowerShell no longer wait for them, and `%ERRORLEVEL%` is not the exit code. A batch file that uses the output in the next line must wait: `start /wait "" bacnetio read 19 --csv a.csv`, in PowerShell `Start-Process -Wait` or `| Out-Host`. The console minimised after a double click is gone with the console.
- On an MS/TP trunk a request waits 5 s (before: 3 s) and is sent up to three times (before: twice) when nothing is set; BACnet/IP and BACnet/SC stay at 2 s and one retry. Timeout and retries set under *Waiting for answers* still apply.
- The number of objects per ReadPropertyMultiple that got no answer is no longer cut for the whole session: after four answered requests the next larger size is tried again, a size that failed twice is left alone, and the short rest at the end of a list is not remembered as the size.
- The object list is easier to read: every second row is shaded and the row under the pointer stands out more; the column head says *Instance* where it said *ID*; a state is told by its chips only (*Alarm*, *Fault*, *Overridden*, *Out of service*), no longer also by bold type. A multi-state value shows its state text with the number, such as *None (1)*, and *3 (no state text)* where the device has no text for it. The unit of an angle is shown as °, and more common units have a symbol (m, mm, kg, J, kVA, Ω, kV, psi, cfm …); the full name of a unit is its tooltip and in the details (`units_name` in the web API, `state` gives a multi-state point's number).
- BACnet/SC is marked as experimental in the search settings and the manual: built after the standard (ASHRAE 135 Annex AB) and tried against a simulator, not yet on a real plant. Feedback is welcome in the GitHub issues.
- What the AI reads now also appears in the device list: a value, name or other property of a point read with `read_property` or `object` goes into the device's last reading (shown in the page, *Site problems* and the exports, which count it as read by BACnetIO), and a whole object list read from the device object becomes the device's object list. Before, only `read_device` reached the page. The page draws the device anew when the AI's call ended, keeping focus, typed input and open dialogs.
- The activity keeps the last 5000 entries instead of 2000, so that one reading of a large device without ReadPropertyMultiple fits; the AI's calls are entries of it too. `calls` of `GET /api/ai-access` now lists the calls the activity still keeps instead of the last 500.
- A device behind a BACnet router shows its station address in the form of its network (IP:port, MS/TP station, else hex) instead of the MAC in hex, with network number and router apart in the device list and the device details; the MAC stays in the tooltip. A router on a trunk reads *MS/TP station 1*, and the tree heads its devices *Network 40 behind router …*. `GET /api/scan` has the station address as `station`.
- The routers found stand in one line above the device list (*6 routers: network 42 (5), network 132 (1)*) instead of one line each; *Details* lists every router with its networks, and *Hide* puts the line into the status bar with the notes.
- Reading a device asks as many objects per ReadPropertyMultiple as fit in one answer of the device, also where it says it segments, estimated from the properties asked; a size that got no answer is halved, and the size that worked is where the next reading of the device starts. A device with 480 octets and segmentation was read in 17.7 s before, mostly waiting for timeouts.
- The object list is asked for in one read first also on MS/TP, where the device segments or the list fits in one answer; entry by entry only when that fails.
- Only the properties an object type has are asked: no Units of binary, multi-state, schedule or file objects, no Present_Value of files. On a device without ReadPropertyMultiple that saves one failing request each.
- A failed request is named the same way in the interface, the request log, the activity, the AI access and the command line: *no answer (after 2 tries, 4.0 s)*, *refused by the device (reject or abort: …)*, *error from the device: class / code*. Before, one unanswered read was *silent*, *BACnet abort: reason=10* and *no answer*. In the web API and the AI's tools the texts changed (`error`, `failed`, `result`, the write log), `read-property` also gives `error` when the outcome is `silent`, and a request in the log has the raw code as `code`.
- Object counts include the device object everywhere, as the command line, the AI access, the exports and other BACnet tools count them: a controller with 13 points shows 14 objects. Before, the interface left it out.

### Fixed

- `bacnetio scan --mstp` and the other commands on a trunk no longer say *nothing was heard* when frames came that were damaged (a speed that is not tried, A and B swapped, no termination): they say so and name the speeds, as the program does.
- An object list with entries without an answer says where it goes on: *Goes on after entry …* counts the entries asked for, not only the objects read, and says that the missing ones are asked again when all were asked. The web API has the count as `objects.asked`.
- `bacnetio mcp` writes ASCII only (other characters as `\uXXXX`), so that an AI program on Windows no longer shows `°C`, `…` or `·` garbled.
- Starting a capture that already runs (such as from a second tab) no longer writes every frame twice into the Wireshark file.
- Text in a point's details wraps instead of being cut: the path of the name is shown whole, and the 16 priorities fill as many columns as fit, so words such as the names of priorities no longer end in an ellipsis in a narrow column.
- The device list, the site and the connection agree. Devices remembered after a restart, or found over a connection since left or replaced (another MS/TP trunk, BACnet/SC network, adapter, port or BBMD), are marked *not connected* in the navigation pane and above the list. The AI's `devices` and `status` answer `connected`, and its read tools say *connect to the site first* with what to do instead of *search for devices first*. `GET /api/scan` has `connected`.
- The site shown is always listed and named, also when its file could not be written; before, the pane could say *No site yet* beside its devices.
- Deleting the site shown takes its devices off the screen. Before, they stayed without a site and the site came back at the next start.
- `read` and `scan` with `--csv` save the file before they print, and a console that is gone (a pipe closed by `| head`) ends the output, not the command: the file is written and the exit code is 0. Before, bacnetio stopped with an error and wrote no file.
- One entry of the object list without an answer no longer ends the reading of the whole device: it is asked again at the end, and if it still does not answer, the other objects are read and the points say how many entries are missing. Only three entries in a row without an answer end the list.
- On Windows, BACnetIO answers the MS/TP token in time: while it is on a trunk it holds the system timer at 1 ms (also with its window minimised) and runs the trunk on a thread of its own. Before, Windows woke it only every 15.6 ms, too late for a master asking at 115200 baud, so the ring left it out again and again and reads timed out.
- Devices found through a router stay readable: every read (a single value, a device, *Read object lists …*, the AI's tools) reaches the device at the network and MAC the search or the site found it at, through its router, also when the connection no longer knew the device or the router passes no Who-Is on. Before, reads waited for a Who-Is nobody answered or failed with *encoding error: device N not in device table*, and BACnetIO sent a Who-Is for each such device every minute; now it notes them again at their address instead.
- The AI's search never changes the connection: before, with no connection open (such as after a restart, showing a remembered MS/TP site) it searched over BACnet/IP on the default adapter and replaced the site. Now it is refused until you have searched, and on a joined MS/TP trunk or BACnet/SC network it searches there instead of refusing.
- A request to a device BACnetIO does not know on the open connection says so in plain words, translated in the interface and in English to the AI (*device N is not known on this connection: search for it first*), instead of the library's *encoding error*.

## v0.7.0 (14.12.2026)

### Added

- The status bar opens the *Activity* drawer (also the button *Activity* or the key `T`): each request to a device with how long it took and what came of it, what is waiting now per device, the last minute's ok and problems, and a search's Who-Is with its I-Am. Filter by device or *Only problems*, *Pause*, *Clear*; a line opens its device or copies itself. A phone shows it over the whole screen.
- A wrong network adapter is said before the search: when the BBMD or plant subnet of the search settings is reached over another adapter than the chosen one, whose answers would not arrive, a line below the adapter names both, with *Switch adapter*. The same line stands above the device list after a search that found no device or whose devices did not answer. BACnetIO never switches by itself.
- The navigation tree and the priority array work with the keyboard: `Tab` reaches the tree, the arrows walk, open and close it, and with writing unlocked a priority is chosen with `Enter` or `Space`.
- The AI can propose a write or a release; it only happens when you confirm it in BACnetIO. Off until switched on under AI access.
- The log exports (CSV and Excel) end with a column *Proposed by*, `AI` for a write or release the AI proposed and you confirmed.
- Settings are one list in groups (*Look*, *Program*, *Extensions*, *AI access*, *Tools*), one row per setting with its hint; the explanations are behind *More about this* (open the first time, then remembered in this browser), and from 1000 px a list of the groups jumps to one.
- The web API keeps what BACnetIO does on the network: `GET /api/traffic` lists the last 2000 entries (requests with their time, result and retries, each search's Who-Is with its I-Am, COV notifications per device and minute) and what is waiting now; the MCP tool `request_log` without a device answers the newest 200 of them.

### Changed

Every control stands where it acts; every function, shortcut and context menu entry stays:

- On a device's points the menu *More …* is gone. *Live values*, *Compare ▾*, *Export ▾* (Excel, CSV, with the tick *With priorities* instead of two more entries, EDE, *Print / PDF …*) and *Device data* stand in the title bar; grouping, *Choose several* and *Read priorities* are under *View ▾* beside *Object types ▾*.
- On the device list *Device by IP …*, *Read object lists …* and *Export ▾* stand in the title bar beside *Search again*, which no longer moves, and *Open data points* below the device's name in its column.
- In a window narrower than 1200 px a click on a device only chooses it; *Device data* and *Open data points* stand in the title bar, whose buttons fill their rows from the left.
- In a point's details the value stands directly under its name and type; below it *Change value*, *Watch*, *Record* and *Copy name*.
- *Held by you* and *Recording* have one *Export ▾* in the title bar instead of two buttons.
- The views of a point list become a select field where their buttons do not fit, so the toolbar stays in one row.

Buttons look like what they do, in every theme:

- The one next step is filled in the accent, tools are grey and raised, fields are set into the surface. A button whose click writes to a device (write, release, set the clock, change a name or ID, acknowledge, send a command, confirm an AI proposal) is orange; the final click that deletes for good is red with a ring of its own. One that only asks first is neither.
- The areas stand apart: the *Activity* drawer has a tinted head and a ground of its own, each group of the settings is one box with its name on top.

Others:

- AI access is switched on only in BACnetIO's page: `POST /api/ai-access` with `{ "on": true }` from another program (no `Origin` of this BACnetIO) is refused with `403`. Switching it off works from anywhere, as before.
- The arrow keys in a menu also stop at its tick box, such as *With priorities*.

### Fixed

- A click is no longer lost when the page redraws while the mouse button is down, for example on a device in the tree during a search.
- The keyboard focus stays on a button or link when the page redraws, as it does with every live value. A button that writes or deletes keeps it only while the page is about the same point, device and question, so `Enter` never acts on another one, and a held `Enter` acts once.
- The time of the last reading stands in the title bar and on the printed page also for points read before, by another tab or before a restart, and warns when they are old. Points remembered by an earlier version show no time instead of the time the site was saved.
- A click on the row of the device already open comes back to its points at once; before, they were asked for and drawn again. The list keeps its place, and several chosen rows stay chosen. A device whose reading failed is still read again.
- *Settings → AI access → Connect an AI program* shows commands that work as copied: with the full path of this BACnetIO, its port and, if it is not the usual one, its data folder. Before, they failed where `bacnetio` was not on the PATH. Windows paths with `$` or a backtick are quoted for PowerShell.
- French, Italian and Spanish address you the same way everywhere (*vous*, *voi*, *usted*). In Italian, buttons and menu entries are now infinitives.
- The lists of label and value, as in the right column, no longer break a word in the middle.
- Dragging a column border in a list moves the border with the pointer, as in a spreadsheet: the column left of it grows and the one right of it gives the room. Before, the border stayed and the columns to its left moved.
- The border to widen the details column has a strip of its own beside the list's scroll bar; before, it lay on the scroll bar, and scrolling the list widened the column instead.

For developers: the simulators `simulated_controller` and `simulated_plant` move their values from the clock, the same on every run, so recordings and charts of the examples are no longer flat.

## v0.6.0 (06.12.2026)

### Changed

- In the navigation pane a click on a device's name expands and collapses it, not only the arrow: a device not yet open opens and expands, the open one folds and unfolds and stays open.
- French, Italian and Spanish can be chosen in *Settings → Language*; with the system set to one of them the interface starts in it. A check by someone from the trade is still welcome.
- The product is called BACnetIO wherever a person reads its name: page title, brand, texts and help in all five languages, the Android app label and the documentation. The command `bacnetio`, file names, settings and the API stay as they are.
- In the light theme the navigation pane is light too, a shade darker than the content, in every
  background; in the dark theme it stays dark.
- On the phone the head of the navigation and the opened navigation are tinted like the sidebar in the light theme; the dark theme stays as it is.
- Search settings are shorter. The fields most searches leave empty sit in two groups, *Narrow the
  search* (networks, IP or router, device IDs) and *Slow devices* (object lists, timeout, retries),
  closed while nothing in them is set and open, with what is set in their title, when something is.
  The explanations under the fields are hidden; *Show explanations* in the head of the dialog shows
  them all and is remembered in this browser. *Cancel* and *Search with these settings* (or the MS/TP
  and BACnet/SC buttons) stay at the bottom while the fields scroll.
- *Settings → Look* offers only the backgrounds of the theme shown, the light or the dark ones; with
  *Automatic* those of the system's theme, changing with it. Each theme keeps its chosen background.
- The details column stands apart from the list: its own ground and a clearer border in the light
  and the dark theme. Text, buttons and long state chips in it wrap instead of being cut at the right
  edge, at any window width and on the phone.

### Fixed

- Navigation tree: the toggle closes the open device again; before, it stayed expanded.
- Reads keep working in a bacnetio that runs for long: after ten minutes without an I-Am, or after
  a search with another timeout, a device was "not in device table" and could not be read until
  bacnetio restarted. bacnetio now remembers where it reached each device and uses that address.
  A device it never reached says so in words.

## v0.5.1 (01.12.2026)

### Fixed

- Android: the APK of a release is now signed with one fixed key, so a new version installs over
  the last one. Up to v0.5.0 each release had a key of its own and Android refused the update
  (package conflict). Once more, from v0.5.0 or older: save your sites to a file, uninstall the
  app, install the new one and open the sites again.

## v0.5.0 (01.12.2026)

### Added

- AI access: an AI program on this computer (Claude Code, Claude Desktop and others that speak MCP)
  can read the plant through bacnetio: the status, a search, the devices, a device's points, an
  object's properties and priorities, the site's problems, alarms, the request log, one property, a
  trend log and the values held. It can never write, release, acknowledge, restart, set a clock or
  change communication; its search goes on the connection bacnetio has, so it never registers with a
  BBMD, and on MS/TP or BACnet/SC it reads but does not search. Long lists are cut and say so.
  - Off by default: *Settings → AI access* (*KI-Zugriff*) has the switch, kept over restarts, the
    connection help with *Copy* buttons and *What the AI did* (time, tool, device). The status bar
    shows *AI access on*, and *AI: reading <device> …* while a call runs. A help guide explains it
    in all five languages.
  - Connect with the command `bacnetio mcp` (Claude Code: `claude mcp add bacnetio -- bacnetio
    mcp`; Claude Desktop: command `bacnetio`, argument `mcp`), which forwards to the bacnetio already
    running and starts one without a window if none runs; or over HTTP at
    `http://127.0.0.1:8081/mcp` (8081 unless another program has that port).
  - For scripts: `POST /mcp` and `GET`/`POST /api/ai-access` (docs/api.md).
- Extensions as a package: one file `….bacnetio-plugin`, a ZIP with `manifest.json`, the page and its
  scripts, styles, pictures, fonts and data beside it, installed under *Settings → Extensions* like
  the single page `….bacnetio-plugin.html`, which still works.
  - A package is checked whole before anything is kept and refused in words (no manifest, a path out
    of its folder, too large, a file type a page does not use); an update that fails leaves the old
    one working.
  - A plugin's files are served under a key that changes with every start, so no other web page can
    read them; a page left open over a restart of bacnetio needs a reload for its extensions.
  - Plugin API 1 gains `ask("file", path)`, the text of a file of the plugin's package.
  - Extensions installed earlier move into their own folder at the first start, with their store
    and on/off state.

### Changed

- `--web-port` is accepted after any command (`bacnetio mcp --web-port 8082`).
- A bacnetio started without a window (`--no-browser`) ends with a note when one already serves the
  same data folder, instead of a second one on another port. bacnetio notes its process id in the
  file `pid` of the data folder; after a hard stop such as Ctrl+C the note stays, like the port note,
  and counts only while bacnetio answers.

## v0.4.0 (30.11.2026)

### Changed

- One logo: the Windows program shows the cross with four dots at every size, as the tab, the navigation pane
  and Android do, instead of the network emblem from 48 px.
- The phone: the areas are one button, *Areas* with the name of the current one, that opens the list of areas, instead
  of tabs that scroll sideways (*Watch list* was cut off at 390 px). *Settings* and *Help* stand under the areas in that list, with their words. In a
  device's point list the views (*All*, *Faults*, …) are a select field, so the bar is two lines: the search, then the
  views and *Object types*. The details are full screen in the new order, *Change value* near the top. The desktop is
  unchanged.
- Weight and words: in the settings the version and the packet count of the capture are normal text, and the actions
  (*Look now*, *Start capture*, *Stop capture*) are what stands out. Section heads (navigation pane, settings cards, help, tree)
  are sentence case and semibold instead of capitals. *Leave the site* moved from *Held by you* to the menu of the site
  field in the navigation pane, beside *All sites …*; it asks about held values and writes the log entry as before.
  The empty *Recording* and *Watch list* pages have a button *Open the point list*.
- The notes above the device list (port taken, firewall, self-assigned address, duplicate device ID …) are one line
  each: what happened and what to do. The technical text, such as the system's error message, is behind *Details*.
  *Hide* moves the notes into the status bar as *1 note* / *N notes*, from where they open again; a new search or opening a site
  shows them again. Texts in all five languages.
- The right column opens only when something is chosen: in the device list when a device is chosen, in the point list
  when a point is chosen; until then the list takes the whole width. A device's own data (facts, active alarms, request
  log, commands, BBMD tables, clock, device ID) open in the same column with a click on the device in the navigation
  pane, with *More → Device data* or with the context menu, and close with *Close* (on a phone *← Back*) or Esc. The width you dragged stays
  remembered and returns when the column opens.
- Rows are chosen as in a file manager, in the point list and in the device list: a click chooses one row, Ctrl+click adds
  or takes one away, Shift+click and Shift+arrow choose a range, Ctrl+A all rows shown, Esc clears the choice. A chosen
  row is filled in the accent while its list has the focus and grey when not. In the device list a click now chooses a
  device and shows its details; a double click or Enter opens it (on a touch screen a tap still opens it). This replaces
  the mode *Select*: with several points chosen the details show *N points chosen* with *Change selected …* (the
  form, the unlock and the one more question are unchanged), *Watch all* and *Record all*; *More → Choose
  several* still turns on the boxes, at every width. *Read object lists …* now offers *Of the selected devices (N)* instead of *Of the
  chosen device*, and *Stop* of a whole run says *Stopping after the request in flight …* in the status bar while the requests in flight end.
- A context menu on rows, groups, navigation nodes and devices (right-click, Shift+F10 or the menu key; arrows, Enter and
  Esc work in it): *Open details*, *Change value …* or *Change selected …*, *Watch*, *Record*, *Read again*, *Copy
  rows*, *Copy object ID*, *Device data*. Every entry is reachable without the menu too.
- New keys: F5 reads the open device again, F2 changes the value of the chosen writable point, Ctrl+C copies the chosen
  rows tab-separated (group, name, ID, type, value; in the device list name, ID, address, vendor and
  objects) for Excel. The keys 1–6, `/`, `?` stay; *Help → Keys* lists them all.
- The pale eye and curve icons in the rows are gone, and with them dragging over them to switch many at once: *Watch*
  and *Record* stand in the details (for one point) and for all chosen points (*Watch all*, *Record all*) and in the
  context menu; a row says *watched* or *recorded* in its state column while it is.
- The pointer is the arrow on rows, the navigation tree and tabs (the hand stays on links); buttons and labels are no
  text to select, names and values are.

- One navigation pane instead of two columns: the dark pane on the left holds the site field, the search across the
  site, the devices as a tree (routers and their networks, the plant parts of a device under it, problem counts), then
  *Site problems*, *Watch list*, *Recording* and *Held by you*, and *Settings* and *Help* last; the separate tree
  column is gone and the list gets its width. The tree's choice *By type / Plant* is gone too: the plant parts stand in
  the navigation, the types are the menu *Object types ▾* above the list (a tick box and a count per type), and the list
  can be grouped by object type under *More → Grouping …* (kept in this browser). The keys 1 to 6 are unchanged.
- The page head of two lines is a title bar of one line: the title, the facts beside it in muted text (for a device the
  number of points, the time of its last reading, the address, vendor and model) and *Read again* and *More …* on the
  right. The sentence of explanation left the head of the point list and, once searched, of the device list. Above the point list stand
  only its search (*Ctrl+F* focuses it, as `f` does), the views and *Object types ▾*; *Live values* moved into *More …*,
  next to *Device data* (the device's own data in the right column) and *Choose several* (formerly *Select*).
- The point list is quieter: names and values in normal weight, bold only for a point in fault, overridden or out of
  service; groups are a line of muted text with their count instead of grey bars; the row lines are hair-thin and the
  name column takes the free width.
- A point's details follow the order of the work: the last segment of the object name large (the rest of the path
  small below it, and *Copy name*), then the value with its state chips, then one row of actions: *Change value*
  (filled, only for a writable point; the unlock and the confirmation are as before), *Watch* and *Record* (they stood
  after the facts). *Who sets this value* names the winner in one sentence and lists only the set priorities, each with
  its name, value, holder and *Release*; the grid of all 16 is behind *Show all 16 priorities* and stays as left in this
  browser. *Value updates* (COV or every 2 s) moved into *Technical details* (formerly *Properties*); section heads in the
  details are in sentence case.
- The search finds the devices and stops: *Read the object lists during the search* is now off by default, so a search
  ends after the names, vendors, models, networks and routers instead of waiting for every list. The column *Objects*
  says *not read* until the device is opened, which reads its list; such a device is not offline and not listed in
  *Site problems*. Switch it on in *Search settings* to read every list in the same search; a switch stored on only
  because it was on by default does not count. `POST /api/scan` (and the MS/TP and BACnet/SC searches) without
  `object_lists` no longer read the lists; send `"object_lists": true` for the old behaviour.
- *Only network number* is now *Only networks*: numbers and ranges separated by commas (`166, 170-175`), up to 64
  networks, each asked by its own Who-Is, one after another; the result adds to the site as the search of one network
  does. The same on BACnet/IP, MS/TP and BACnet/SC. `POST /api/scan` takes them as `networks` (a list); `network` with
  one number stays, both at once are refused. `bacnetio scan --network` takes the same list (`--network 166,170-175`).
  The notes `search_adds` and `no_answer_on_network` give `network` as text (`166, 170–175`).
- On Windows and Linux, bacnetio opens in a window of its own (Edge or Chrome, on Linux also Chromium) instead of a
  browser tab, also when a second start opens the running one; `--tab` keeps the tab. Without such a browser the default
  browser opens as before. On Windows, a start by double click minimises the console to the taskbar once the window
  shows the page; closing the console still quits. A terminal bacnetio is started from stays as it is.
- A search of a device ID range (*From device ID*, *To device ID*) now adds to the site's devices, as a search of one
  network, IP or router does: the devices it finds are updated, the others stay. Before, it replaced the device list.
  Leave all narrowing fields (device IDs, networks, address) empty to search anew and drop devices that are gone.
  Devices outside the range that answer when asked directly are no longer asked for their name and object list.

### Added

- *Read object lists …* above the device list: the object lists of all devices, or of the selected ones, read in the
  background after the search, eight devices at a time over BACnet/IP and one at a time on each MS/TP trunk or behind
  the same MS/TP router, each with the pause between requests set in the menu (the same as under *Object list*). The status bar shows *Object lists 7 of 20* with
  *Stop*, and the column *Objects* counts up. *Stop* ends it after the requests in flight; what was read stays, and
  the next run goes on where each list stopped; complete lists are not read again, and a list already being read on its
  own is skipped and counted as such. Opening a device during the run
  reads its list with the points, from where the run got to. `POST /api/object-lists`, `GET /api/object-lists` and
  `POST /api/object-lists/stop`.
- `bacnetio scan --network LIST` (such as `166,170-175`) and `--address IP[:PORT]` search networks behind routers or
  one address, as the web search does, and `--range` now checks the same limits as the server. Wrong input is refused before anything is
  sent, and so are `--no-sweep` and `--subnet` with a network or address, as the sweep is then left out. The first line
  names the ID range searched.
- A device that answered the search but whose requests run into the timeout gets a hint in its details and in the
  problems: it answers the search, not requests; try a longer timeout (*Waiting for answers* in its details) and
  smaller requests (*Read object list*); behind a router, the router may not pass directed requests. The request
  log now also says why the device's limits were not read (e.g. no answer) and, as for every request, how long it
  waited.
- *Send one ReadProperty* in a device's details: one property of one object, by default the device's name, with the
  answer or the refusal, or that none came, and how long it took. It only reads and is in the request log. It tells a
  device that does not answer from one that refuses it or does not take ReadPropertyMultiple.
- *Object list* in a device's details: reads the device's object list on its own, with the entries read of all, a
  settable pause between requests for slow buses (0 to 10 s, default none), *Stop reading the list* (it lets a request
  on its way end and keeps its answer, *Stopping …* meanwhile; in the pause it stops at once), and *Continue object
  list*, which goes on after the last entry read when the device stopped answering, instead of starting again.
  *Read object list again* keeps the complete list until the new one is complete. The list read is kept with the site,
  so its number of entries is still known after a restart. While a list is scanned, the same
  device cannot be read and no new search starts. On MS/TP, with bacnetio on the trunk or a device behind a router on
  an MS/TP network, the list is asked for entry by entry from the start, instead of first waiting for a large request
  to fail. A device that answered the search but whose object list timed out or stopped part way is no longer shown
  offline: the tree and the device list show a chip with the entries read (*97 / 118*) or *not read*, the whole
  sentence (*List incomplete: 97 of 118*, *List not read*) and the reason as its tooltip, and the details say it in
  full. In *Site problems* such a device is listed as *List incomplete …* or *List not read* instead of *Offline*, and
  the filter *Offline* is now *Object list incomplete*. The entries read are kept; opening the device goes on from
  there too, and the request log says *Partial object list from the search, 97 of 118 entries*.
- Reading a device takes an object list that is already complete, from the search or a list scan, and reads only
  the values, also when the device is read again: on a slow bus every request counts. A partial list is read on
  after its last entry. Only *Read object list again* asks the device for the whole list once more, or the first
  reading in a site opened from memory, which keeps the number of entries, not the list. A reading
  stopped while it read the list keeps the entries it added. A site opened from memory says *Remembered with the
  site: 118 entries* in the details instead of *Read completely*, as it keeps the number of entries, not the list.

- Narrower searches for large or slow sites, under *Search settings*: *Only networks* sends the Who-Is to the networks behind
  routers, *Only this IP or router* asks one address instead of the broadcast and every address (a
  router also for the devices behind it), and *Read the object lists during the search* can be switched off, so the
  search ends after the names and each list is read when its device is opened. A search of one network, IP, router or
  device ID range adds to the site's devices: those it finds are updated, the others stay, and stay reachable. A search of one address
  that finds nothing says so, not that a broadcast went unanswered. Device IDs, network number and object lists
  are offered on MS/TP and BACnet/SC too. A device ID range the wrong way round, or an entry that is no whole number, is
  now refused with a message instead of being ignored.

- BACnet/SC (Secure Connect): *Search settings* offer *BACnet/SC* beside *BACnet/IP* and *MS/TP*. Enter the hub's
  address and choose the site's three files: its CA, bacnetio's certificate and its private key, as PEM or DER, in one
  PEM file, as a key with a password or as one PKCS#12 file (`.p12`, `.pfx`), which fills all three lines. Each line
  says in words what was found: valid until, runs out soon, expired, not signed by this CA, key does not match, needs
  its password. *Connect to the hub and search* finds the devices on the SC network, shown as `SC 22:00:00:00:00:01`,
  and they are read, written and recorded as on IP. When the hub cannot be reached, bacnetio says why: no hub answers,
  the hub's certificate is not from this CA, the hub refuses bacnetio's certificate. *Leave the SC network* in the
  navigation pane asks first while you hold values. Connecting and leaving are in the log. The files are kept for the next
  start; the key only when it came without a password or *Remember the key on this computer* is ticked, readable only
  for you (on Windows encrypted for your user); *Settings → BACnet/SC key* deletes it again. A help guide *Open a
  BACnet/SC plant* in every language. The capture for Wireshark records nothing on SC, as its traffic is encrypted, and
  says so.
- A simulated BACnet/SC hub with a device and its certificate files (`cargo run --example simulated_sc`).
- BACnet/SC: an optional *Failover hub*, taken when the first does not answer and left again when it returns. When the
  connection to the hub drops, bacnetio connects again by itself; the navigation pane and the status bar say *connected*,
  *connection lost, connecting again* or *on the failover hub*. A site found on SC remembers its hubs and opens with them
  in the search settings.

- Slow devices: a *Timeout* and *Retries* in the *Search settings*, sent with every search on IP, MS/TP and SC and with
  *Device by IP address*; empty waits as before (2 s on IP and SC, 3 s on MS/TP, 1 retry). A device can keep its own in
  its details under *Waiting for answers*, with the site and its file, for every request to it. A timeout set counts for
  the whole answer, also when it comes in several segments; retries alone keep the wait per answer part and ask the
  whole request again.

### Fixed

- When the server refused a search (for example an invalid subnet), the page showed *Search failed* with an empty
  device list until reload. The list stays and a note above it says why the search was not started.

- bacnetio keeps answering after an internal error in one request: before, a request that broke off while holding
  part of the program's state left every later request on that state failing until a restart.

## v0.3.0 (09.11.2026)

### Added

- *Help* in the sidebar, also with the key `?`: guides for the usual tasks in German and English, and as drafts in French, Italian and Spanish: find the devices, read a device's points, a plant behind a VPN, a BBMD, MS/TP over USB, write and release a value, the watch list, recording, references and comparison, the files bacnetio writes (Excel, CSV, print, EDE), the capture for Wireshark, sites and extensions, with the buttons named as the interface shows them, what to check when it does not work, and a button to the place of the first step. The overview of the keys moved there from *Settings*, which leads to it.
- Excel files beside the CSV exports: the device list, a device's points (also with priorities), the whole site with a sheet per device (devices not read yet are read first), *Held by you* and the recording. The header is bold, stays in view and has Excel's filter, the columns are as wide as their entries, numbers are numbers and times are Excel times, so they work in any region. Column heads and sheet names are in the interface's language, with a title line naming the site, device, time and bacnetio's version. The CSV files are unchanged.
- MS/TP directly over a USB RS-485 adapter (Windows and Linux): *Search settings* choose between *BACnet/IP* and *MS/TP (RS-485)*. With MS/TP, bacnetio lists the serial ports, USB adapters first with their own name. *Listen to the trunk* sends nothing and finds the trunk's speed, the stations on it and a free address for bacnetio, right above the highest station, where a master takes it into the token ring at once. *Join the trunk and search* then searches the trunk; its devices show as `MS/TP 5` and are read, written and recorded as on IP. An address that answered while listening is refused. *Leave the trunk* in the sidebar closes the port; while you hold values it asks first, as leaving bacnetio does. Joining and leaving are in the log.
- A simulated MS/TP device on a pseudo-terminal (`cargo run --example simulated_mstp`, Linux).
- *More → Print …* in a device's point list shows its points as a page to print or to save as PDF from the browser's print dialog: the site, the device, its address and maker, when the values were read, then the points in the list's groups with value, state in words and the priority now. The filter and view of the list stay, and the page says what is shown. Ctrl+P in the list opens it too.
- *More → Grouping …* in a device's point list gives the site its own pattern to group points by, for keys such as `ZUL_VEN_01_TT01` that are no paths: a regular expression whose brackets give the plant part. A preview shows how the open device's points fall and how many go under *Other*. The pattern holds for every device of the site, in the list, the tree and the print view, is kept with the site and over a new search of the same network, and *Group automatically* gives it up.
- *More → Compare with …* in a device's point list shows its points beside those of another device of the site, matched by name without each device's shared start (`AHU-01 Supply temp` meets `AHU-02 Supply temp`). Devices of the same maker and model are offered first; one not read yet is read. The views *Differences*, *Only left* and *Only right* count their rows, a difference in type, value, unit or state is marked in its cell, and *Read both again* reads both devices.
- *Settings → Capture for Wireshark* captures bacnetio's own BACnet traffic, sent and received, on every connection it opens while the capture runs, and saves it as a pcapng file Wireshark opens: on a laptop without administrator rights, where Wireshark cannot capture. On BACnet/IP the IP and UDP headers are built from the addresses; on MS/TP every frame on the line is in it, the token and the other stations' frames too. At most 100 000 packets; while it runs, the status bar shows the count.
- *Select* in a device's point list puts a box on each row and each group: choose points one by one, by group or *All in view*, up to 200. *Change selected …* then sets one property of all of them: the present value at a priority, releasing a priority, out of service, COV increment, description or an alarm limit. A table shows each point's value now and its new one, and leaves out with the reason a point that has no such property, cannot take the value or is already so. After the unlock and one more question naming device, property, value and count, bacnetio writes one point after the other; each is logged like a single write, counted as held where it stays in the plant, and its result shows in the table. *Stop* ends after the point being written.
- *Stop its sending* in a device's commands stops only what the device sends by itself (I-Am, COV, alarms); it still
  answers, and every device takes it. Without a time it is held under *Held by you* until resumed, as a stop of all
  communication is.
- A Trend Log Multiple, the log of several points in one object that many controllers keep, shows its records in its
  details: a chart per point with lowest, highest and mean value, named as the point list read them, and *Export trend
  log (CSV)* with a column per point. Before, only its properties were shown.
- An Event Log, the device's own list of past alarms and events, shows them in its details newest first: when (the
  device's time), which point by its name, into which state or that it was acknowledged, and the device's text, with
  *Export event log (CSV)*. Before, only its properties were shown.
- A File object, where a device keeps programs and parameter sets, has *Save file* in its details: bacnetio reads the
  whole file from the device and saves it on this computer under the object's name, as a copy before a change. Nothing
  is written to the device.

### Changed

- On a phone, the head shows the site's name on a line of its own above how many devices were found, so the name is no longer cut short beside the settings and help buttons.
- *Stop communication* says that devices after ASHRAE 135-2020 refuse it, and a device that does gets the reason in
  words with what works instead (*Stop its sending*), not only "service-request-denied". The standard withdrew this
  stop in 2020.
- In German, the capture for Wireshark is called *Mitschnitt* (*Mitschnitt starten*), so it is no longer confused with the recording of values (*Aufzeichnung starten*).
- EDE files follow layout 2.3 of the B.I.G.-EU: a 17th column *notification-class* with the object's notification class, binary objects refer to their inactive and active text in the state text file (before: no texts), and binary and multi-state texts never share a row. The files are named after the project as the layout asks (`Schulhaus Nord_EDE.csv`, `Schulhaus Nord_StateTexts.csv`; before: `device-1001-ede.csv`, `site-ede.csv`), and *EDE (all devices)* names the project after the site's own name when it has one, not after the network searched. Reading a device asks binary objects for their texts and alarming objects for their notification class too.

### Fixed

- A device whose communication you stopped without a time is listed under *Held by you* and before leaving, also after a restart, with *Resume communication* beside it; before, *Leave the site* said nothing was held while the device stayed silent. Resuming reaches the device at the address it was stopped at, as it answers nothing else.
- Schedules: a day can hold `null`, which lets go at that time (`18:00 null`), and the field says so. Before, such a day could not be changed at all, and a schedule whose default value is NULL could not be changed either: it now takes the kind of the values in its week. Changing a day starts from the day as it is (before: an empty field), and the log keeps the day as it was, so it can be put back.
- A site file brought in under *All sites* no longer replaces your own site of the same network, with what was read, its name and grouping: it is kept beside it as `10.0.0.0/24 (2)`.
- A value written without a priority to an object with a priority array is refused with *choose a priority*: the device would have taken priority 16, and the value would have stayed in the plant without being listed under *Held by you*.
- Excel files: two devices whose names differ only in the case of a letter outside A–Z (*Lüftung*, *LÜFTUNG*) get sheets of their own; Excel took them for the same sheet and reported the file as damaged.
- Android: the *Automatic* theme follows the phone's light or dark mode; the app's own dark theme made the page always dark.
- Android: the navigation bar at the bottom takes the colour of the interface, also with the three-button navigation, which laid a grey veil over it, and the status and navigation bars follow the theme and background chosen in *Settings*, not only the phone's light or dark mode.
- A value held from an earlier session is released from *Held by you* again: the check that the slot is still yours read the device before bacnetio had found it again, and said "search for devices first". A held value on an MS/TP trunk says so (`MS/TP 5`) and asks you to listen to the trunk and join it first, as bacnetio never joins a trunk by itself.
- A search on another adapter, port or trunk no longer fails with "a request is still running" while a request is under way: the old connection waits up to 5 s for it before it closes.
- A search on an MS/TP trunk after one over IP lists only the trunk's devices: the devices found over IP were listed too, and reading them failed with "MS/TP MAC must be 1 byte".
- A search on another network or trunk starts the site without the points read on the last one, as opening a remembered site does: *Whole site* exports and the search across the site had the other site's devices in them.
- The menus of the toolbars (*More …*, *Object types*, *Export …*) fit in a low or narrow window: their lower entries were cut off at the status bar, and their left side when the button had wrapped to a line of its own. A menu now reaches down to the window's edge at most and scrolls inside.
- A search over IP while on an MS/TP trunk leaves the trunk as *Leave the trunk* does: with values held it asks first, leaving is in the log, and the sidebar no longer shows the trunk. Before, the trunk was closed without a word and the sidebar and status bar still showed it.
- The print view no longer shows an empty *Priority now* column before the priorities were read: it offers *Read priorities* instead, and the column follows with what they say.

## v0.2.0 (07.11.2026)

### Added

- The priority grid names every priority under its number, not only the ones holding a value. An installed extension can name the priorities after a standard (plugin API 1, `priorities`); its names show in the grid and in the choice of priority when writing.
- A simulated controller with commands at several priorities (`cargo run --example simulated_commands -- <IP>`).
- Extensions (plugins): one file each, installed, switched and removed under *Settings → Extensions*. An extension gets a page in the sidebar, reads devices, objects and properties through bacnetio, and can mark devices and points in bacnetio's lists. It runs in a sandbox: it cannot write to the plant, reach bacnetio's server or the user's files. How to write one: `docs/plugins.md`.

### Changed

- While a value is held, *Search again* stays beside *Release the held value* at the top, instead of giving way to it.
- The data points page has a clear order (`docs/concept-hierarchy.md`): only the next step is filled; a chosen view or toggle everywhere is a framed light blue instead of a second filled button. The page head says what to do, with the count ("22 data points, 1 of them held by you. Choose one to see its details."). Group heads are quieter than the point names, a row's state and its watch and record buttons stay on one line, and *Object types* sits with the other tools on the right. On a phone the way back and the search share a row, and *Search again* moves from the page head into the toolbar.
- The devices page follows the same order: the device name takes the room first and is shown whole, the vendor gives way in a narrow list (it stays in the device's details); in the tree the device names are a step lighter than in the list, the chosen one bold. A note on what bacnetio already worked around (no answer to the broadcast, devices asked directly) is a blue note now, not an orange warning; orange stays for what the user must act on.
- The sidebar marks the area you are on with a bar, a light ground and the icon in the accent colour instead of a filled block, so the page's next step stays the one filled button. The count of site problems is in the warning colour, like the count of held values.
- The head of the sidebar is one card: the site as a select field with its name, or its network while it has none, never a placeholder; it opens the known sites to switch to and *All sites …* (where a site without a name has its name field ready). Below it the network (when it is not the name) and how the search went (*3 devices found*), beside them *Search settings* as a framed sliders button, with its word where the sidebar is dragged wide. The adapter is chosen in *Search settings* with the other search settings and no longer shown in the sidebar; the status bar no longer repeats it either.
- *Search settings* is a dialog on a dimmed page with a sentence saying what it is for; the focus goes into it, Tab stays inside, Escape or *Cancel* gives it back to the button. The list of sites opens under its field; the arrow keys move through it, Escape closes it.
- The tree names its devices in 600, one step heavier than their groups; the chosen node has the bar in the brand colour.
- *Held by you* follows the same order: the head says how many values you still hold and what to do ("1 value you still hold in the plant. Release it when you are done."), the next step names how many it releases. Each held value shows the point's name first, below it the device, the object and since when it is held, the value with its unit, the priority as a warning chip and *Release*. The log lists the newest write first and gives a chip only to a refused one, with the device's reason beside it, instead of *done* on every line. New: *Export log (CSV)*.
- *Recording* follows the same order: the head says what the page does at the interval it runs at; *Start recording* is the one filled button and, while it runs, *Stop recording* a tool button in the head; the note names the button instead of repeating it. The state stands in the toolbar with a dot (*Running · 2 points · 40 values*), beside *Clear values* and *Export CSV*; *Single* comes before *Compare*; in German the interval reads *Intervall*. Each chart is drawn for its own width, 220 px high, with as many time marks as fit, one per row until 1600 px, and says under it when and how often it was measured.
- *Settings* has no next step, so nothing on it is filled: a chosen language, theme, accent or background is light and framed, *Look now* is a tool button. The version stands large; a failed check says so in plain words and shows the technical text only behind *Show details*. Removing or replacing an extension asks in a dialog. Cards in a row keep their own height.
- Site problems and the watch list say what a click does ("Choose one to open it in its device."), and the point's name takes the free width of the row instead of an empty state column.
- The note of a new version is filled green, so it catches the eye.

### Fixed

- *Held by you* no longer runs a held point's name into "held since" (*Heating valveheld since*).
- The plant tree of a device that has no plant view and no path names no longer says the parts appear once the device is read, when it has been read: it says why there are no plant parts and that all objects are under *By type*, in a sentence that wraps instead of a cut-off heading.
- An extension's page follows a search started after it was opened: it gets the devices found without reloading the page (plugin API 1 gains the event `devices`).
- Releasing from *Held by you* first reads the slot from the device and releases only while it still holds what bacnetio wrote. If another system has written over it or released it since, bacnetio says so and takes nothing away. Each held value shows since when it is held.
- After an update the note no longer offers the version now running: the kept answer of the check counts only for the version that asked.

## v0.1.2 (05.11.2026)

### Changed

- A connected VPN is chosen before mobile data; Wi-Fi and a cable still come first.
- When only direct questions found devices through a VPN, the note names the VPN instead of the firewall.
- On a phone the head folds to one line with the site and its devices; a tap unfolds the adapter, *Change* and the site search. The tabs swipe in one line, and watch and record sit beside the value, so a point takes one line and the list gets most of the screen.
- In the point list, press on a watch or record switch and drag the mouse over other rows: they all take the same state, as in Blender. A plain click still switches one; touch screens scroll as before.
- The top of the device tree is a button, *All devices*, so the way back to the device list is easy to find.
- In the details *Properties* stands apart from *Watch* and *Record*, as a button that opens the properties below.
- Android: the back key steps back (details, device, device list, workspace). With no step left it asks whether to leave bacnetio running in the background or to stop it, and warns of values still held.
- Starting bacnetio a second time opens the one already running in the browser, instead of a second bacnetio that would write the same files and find fewer devices.

### Fixed

- A changed adapter address, a VPN that comes up or a cable plugged in shows without restarting bacnetio; the chosen adapter stays chosen, also under its new address.
- Recording: with nothing recorded the page looks like the empty watch list, without the darker background and the double indent.
- Recording: a click on the page no longer gets lost when it falls into the page's regular refresh.
- Android: when another app holds port 8081, bacnetio takes a free port and keeps it, instead of not starting or showing the other app's page.
- Recording: *Poll* or *COV* and *Remove* sit in one line under the name; the switch lost its double line at the top.
- On a phone the status line keeps what is running readable (*Reading values …*) and shortens the adapter instead.

## v0.1.1 (04.11.2026)

### Changed

- Android: the app icon is the new logo.
- On a phone the site problems show the device above, so a value stays beside its point, and the change log gives the point its own line, so the change itself is no longer cut short.

### Fixed

- Android: the status bar, the camera cutout, the navigation bar and the keyboard no longer cover the interface.
- On a phone the group heads of the point list (*Inputs*, …) no longer stop below the top and cover the rows scrolling under them.
- Mobile data (`ccmni`, `rmnet`, `wwan`, *Cellular*) is no longer chosen by itself before Wi-Fi; it stays in the list to choose.

## v0.1.0 (03.11.2026)

The first release.

### Changed

- A point you open, its properties and its live value go before the reading of the list: the reading pauses between two of its requests while they run. Behind a router to MS/TP, where one request at a time gets through, the details no longer take turns with the list.
- New logo: the emblem in the Windows program and the README, a simplified form of it in the browser tab and the sidebar, where the emblem is too fine.
- Buttons by weight: the page's next step stays filled in the accent colour, tools are neutral with a grey border and take the accent under the mouse.
- The properties of a point are grouped (*Object*, *Value*, *Alarm limits*, *Alarming*, the rest under *More properties*), named in the interface's language and shown by meaning: Yes and No, state and acknowledgements as chips, limits marked *not monitored* when switched off, the last alarm, fault and normal reports with their time, seconds on delays. A search finds a property by either name; *BACnet* switches to the standard's names, the data type and what the device sent, and the browser remembers the choice.
- Recording charts: time marks at round times (every 10 s, 5 min, 1 h, …) instead of only start and end; binary and multi-state points on their states (*inactive / active*, *state 1 …*) instead of numbers, also in the tooltip and the latest value; the comparison is lower (about 220 px for numbers, less for states).
- Site problems and the watch list are tables with the heads *Device · Name · Value · State*, sorted by a click like the point list.
- The sidebar names the network once: under the site's name when it has one; the line below the adapter shows only while the next search would look elsewhere. The site search says *Search the site* and shows its key `/`.
- From 1200 px window width the details of a point stand beside the list instead of covering it (before: from 1400 px). In a narrow list the views wrap onto a second line instead of being cut off, and the state stays in its row.
- The toolbar of the point list is shorter: object types are ticked in a menu *Object types* (before: a row of chips), and *More …* holds the exports and the device details beside the tools it had.
- The kept sites have a page of their own, reached from the top of the sidebar, instead of a card in the settings. Each site can be given a name (*Sample School*) with its network below; the sidebar shows the open one. Each kept site saves to a file on its own; opening, removing and loading from a file work as before.
- The object list: a device opens with values showing instead of closed groups; wider name column, the object ID stays when space is short; numbers line up whatever their unit; group names stay in view while scrolling; rows under a group are indented under its name.
- The details show *Watch*, *Record* and *Properties* as one row of toggles that show whether they are on, instead of three buttons below each other.
- Plant parts hold several points: where every point has a path of its own (such as `001/00/00/P.01/CAI/b`), the group is taken a level higher (`001/00/00`) and the rest of the path stays in the row's name.
- The counts above the list count what the list shows for the chosen plant part.
- Object counts leave out the device object, so the tree, the device list and the table agree.

### Added

- A note when a new version is out: once a day bacnetio asks GitHub for the newest release and shows *New version …* in the sidebar, linked to its download page. *Settings → Version* shows the running version, what the last check found, *Look now*, and a switch to turn the check off; then bacnetio does not go online.
- *Change device name* in the device commands, behind the unlock: the device list, the tree and the details show the new name at once. A device that refuses says so in words.
- Columns to resize in the device list, the point list, site problems and the watch list: drag the border right of a column head (a line shows under the mouse). The first column gives or takes the room; the browser remembers each column's width, also when the details open or close; a double-click returns to the automatic widths. Not in a list as narrow as a phone.
- Site problems and the watch list have the search of the point list (also `#123`, `type:AO`, `value:>50`, and the device's name), the states as views with their counts (*Alarm*, *Fault*, *Read error*, *Offline*, *Overridden*, *Out of service*), and a choice of one device; *Clear all filters* returns to everything.
- The properties API gives list entries one by one (`items`) and bit strings bit by bit (`bits`); notify types and other enumerations named by their property come by name, event time stamps as date and time.
- The borders between sidebar, tree, list and details can be dragged (or moved with the arrow keys when focused); the browser remembers the width, a double-click returns to the automatic width.
- The search of the point list knows `#2796214` (exact instance), `type:AO` (several with commas) and `value:>50` (also `<`, `<=`, `>=`, or a word such as `value:active`); plain words search name and description as before.
- Several object types can be chosen at once (before: one). What narrows the list shows as chips that can be removed one by one, or all at once.
- Views *Alarm*, *Out of service* and *Held by you* beside *Faults* and *Overridden*, shown while some point is in them.
- The recording measures each point by *Poll* (at the interval) or *COV* (every report of the device, with its own time); a device that refuses COV is polled instead, and the point says so. The CSV marks COV columns.
- A COV point's line goes on at its last value until now while recording, since the device reports only changes.
- Each measurement shows as a dot on the line, each one without answer as a red tick, and each point says when it was last measured, flashing once at every new measurement.
- A background to choose per theme in the settings: light *White*, *Grey* or *Warm*, dark *Navy*, *Graphite* or *Black*; each checked for contrast, the sidebar stays darker than the content.
- An accent colour to choose in the settings: blue, crimson, violet or teal; states keep their own colours.
- Each row of the list has two small buttons to watch and to record the point without opening its details; filled when on.
- The list says when its values were read, in orange after 5 minutes.
- Keys: `1` to `6` choose the areas, side by side on the keyboard (before: `0` to `5`); `f` searches the list; Home, End, Page Up and Page Down move through it.
- Integer Value, Positive Integer Value, Large Analog Value, CharacterString Value, Lighting Output and Binary Lighting Output can be written like other values.
- *Stop* in the status bar ends a running search or reading, also *Read all devices*. What was found or read stays, with a note about the rest.
- A priority another system wrote can be released: choose its slot, then *Release priority N*, after a question.
- The details explain *Overridden*: the device reports a local override, such as a hand switch, which the priorities do not show.
- Frequent refusals of a device in words, such as a wrong password or a value it does not allow to be changed, with the BACnet code in brackets.
- Changing a device ID tries the wildcard instance 4194303 when the device does not know the ID it answers under, as happens with IDs set beyond the 4194302 BACnet allows.

### Fixed

- The heads of the point list stand over their columns: the state column took its width from each row's content, so *Description* and the others drifted from the values below.
- The active alarms of a device no longer push its details away: their count in the heading, how many are not acknowledged, the first five and *Show all*. Each alarm by its name where the points were read, its state in words (*Off-normal*, *High limit*), and *Acknowledge* in place of *not acknowledged* where the device allows it.
- Site problems and the watch list keep their columns in line from row to row; *Remove* in the watch list has a column of its own instead of sticking out on the right.
- The device list shows network and MAC of a device behind a router (*network 132 · MAC 07*) instead of a cut-off *behind router 10.3…*; the router is in the tooltip. The column head *Objects* no longer runs into *Vendor*.
- Devices that share a device ID: a new search found a device under an ID where another had been before only after bacnetio was restarted, and a write, such as a new device ID, could reach another of them than the one shown in the details. Each search now starts afresh, and a write goes to the address the details show.
- The tooltips of the areas in the sidebar named the keys of before (0 to 4, settings 5) instead of 1 to 6.
- A search on another adapter or port failed with *a request is still running* once a search had been made: the background task that keeps devices reachable, and a running recording, held the old connection open.
- Devices stay reachable more than 10 minutes after the search. Before, every request to them then failed with "not in device table".
- The priorities in the details show a change by another system as soon as the value changes, not up to 20 s later.
- A priority counts as yours only while it still holds what you wrote; written over by another system, it no longer says *You*.
- A value another system has written over or released leaves *Held by you*, so *Release all* never takes away someone else's value.
- The recording says when it has not been started yet, with a *Start* button in the note, instead of waiting for a first value.
- The technical details of an input offer *Change properties*; before, there was no way to allow changes there.
- The large value in the details has no gaps around the decimal sign.
- The value field of the write form no longer runs under the priority, and a value stays on one line with its unit.
- Chart axes show as many decimals as it takes for their labels to differ.
- Recorded names keep their upper and lower case.
- A point renamed in the details is found by the list's search at once.
- The plant problems show values in the language of the page, such as *inaktiv* instead of *inactive*.
- Toggle buttons (All / Fault / Overridden, By type / Plant, language, theme) stay readable under the mouse.
- A long recording no longer breaks the chart.
- *Held by you* no longer breaks after a device command, an alarm acknowledgement or a schedule change.
- After a restart or opening a kept site, CSV and EDE exports, the device list and reference comparison work on the remembered data; opening a device no longer shows an error.
- A value you wrote no longer jumps back on screen when the device's last COV report was older than your write.
- Changing one time of a schedule day leaves the seconds and decimals of its other entries as they were.
- Reading a trend log stops after a limit if a device never reports the end.
- Entering a device's own ID says so, instead of claiming another device has it.

### Changed

- Setting the clock and acknowledging an alarm ask once more, also when changes are already allowed.
- Setting the clock says the time was sent: the device gives no answer to this request.

### Interface
- New interface: sidebar with adapter, search settings and areas; page head with the
  one next step; lists with details beside them; status bar; light, dark and automatic theme;
  keys `0`–`5`, `/`, arrows, Enter, Escape.
- The interface takes the system's language (English or German) unless one is chosen in Settings.
- French, Italian and Spanish are translated (interface, notes, errors, Android). They are not in
  the menu until someone from the trade has reviewed them; `?lang=fr`, `?lang=it`, `?lang=es` open
  them. Dates follow the language's locale, numbers take a decimal comma in all but English.
- A reload keeps the area, the search result, the open device and the search settings.
- After a restart the last search and the points read show at once, marked as remembered, with
  *Search again* as the next step.
- Data points are grouped by module where controllers name objects as paths
  (`/21/000/09/11/S337.01/5101`), with the description beside the code. Groups show faults,
  overrides and objects out of service while closed.
- Where a device carries a plant view of its own (Structured View objects), the tree shows that
  view instead of the grouping by names: every branch with what hangs below it, views inside views
  indented, a branch's objects in the device's own order, and *Not in the plant view* for the
  objects no branch holds. Objects that a branch names on another device are counted and named as
  such. Nothing is written; the view is only read.
- The recording compares values: a chart per unit on one time axis, the last 5, 15 or 60 minutes or a
  span drawn with the pointer, and each value's lowest, highest and mean, share of time on, changes
  and missing answers. Recorded values can be cleared. Trend logs show the same figures.
- The tree switches between *By type* and *Plant*, and remembers the choice.
- The object list has description and ID in columns of their own, and marks what the search found.
  *Live values* keeps the rows on screen up to date. All groups open or close at once. *Save reference*
  and *Read priorities* moved into *More …*, so that the toolbar stays with what is used all the time.
- Device and point lists sort by any column; numbers and addresses sort as such, and empty cells stay
  last. Points also filter by object type.
- Multi-state values show the device's state texts, also as choices when writing.
- Every object type of the standard has a name in every language, so a meter panel shows
  *Accumulator* in the tree and in the type filter instead of the bare number 23; only objects
  with a value offer to be recorded.
- Setting a device's clock is in the device details and written to the log like every write.
- After a write or release, the list shows the new value at once instead of up to 2 s later.

- New look: one family of cool blue-greys with one blue accent, the current page filled in the
  sidebar, more room in lists and details, cards over the whole width. On the phone all areas stay
  in sight instead of behind a sideways scroll.

- One workspace instead of separate pages: a tree of the site (network, devices behind their router,
  plant parts and object types with marks for faults and overrides), the table of what is chosen in
  it, and the details beside. Old addresses (`#/overview`, `#/devices`, `#/points`) lead there.
- All 16 priorities of a point at once, with who holds what and what wins. A write or release that
  would not act asks first. A value being typed is no longer overwritten by the live update.
- *Site problems*: everything faulty, in alarm, overridden, out of service or offline across the
  devices read, with *Read all devices*.
- Search across the whole site in the sidebar (`/`).
- *Watch list*: points across devices with their values live, kept in this browser.
- *Held by you* replaces *Log* and shows the same, also objects put out of service until taken back, with *Leave the site*, which offers to release
  everything first.

- Technical details: every property with its data type, updated every 10 s with changes marked. Any
  property with a plain value can be changed after the unlock, logged like every write; the device
  decides whether it takes it.
- The technical details say in words what a device can do and who gets its alarms:
  *protocol-services-supported* and *protocol-object-types-supported* as names
  ("subscribe-cov, read-property, read-range") instead of a 60-character bit string, and a
  Notification Class's *recipient-list* as recipient, days, time window, confirmed or not,
  transitions and process instead of "(structured value)". A list cut after 20 entries says in the
  page's language how many are left.
- Device commands in the device details: warm and cold start, stopping and resuming communication,
  each after a warning, with an optional password that is sent but never stored, and logged.
- Alarms can be acknowledged in the device details. Devices that only know GetAlarmSummary show their
  alarms too. Alarm messages devices send to this computer show in *Site problems*.
- Schedule and calendar objects show their week, exceptions and dates in words. A day of the week can
  be changed after the unlock, logged.
- The search can ask the whole network who has an object of a name (Who-Has).
- A point's details choose how its value updates: by COV where the device offers it, or asked every
  2 s.
- *Read priorities* shows the priority that wins on each point.
- Each search is kept as a site of its own. Settings lists them to open again or remove, and a site can be saved
  to a file and loaded from one.
- A site file is checked before it is taken in: anything but numbers where numbers belong, a value,
  state, unit or state text that is not text, a search that is not finished, and more devices than
  a site has are refused, so a broken or hostile file cannot leave the page unusable. A file that
  is no JSON says so in a sentence in the page's language instead of showing the browser's parser
  message.
- A device's ID can be changed in its details, after the unlock and a clear warning, if the device
  allows it. IDs out of range or already taken are refused, and the change is logged.
- All messages for a wrong request now come in the page's language, including what the search
  settings, the address fields and the recording refuse; a test over the whole program keeps them
  complete.
- Messages about an answer that does not fit say it in words instead of Rust's own notation:
  "cannot read weekly-schedule" instead of `cannot read WEEKLY_SCHEDULE`, "the device reports the
  object count as the number 3, not as a whole number" instead of `Real(3.0)`, and the device's
  refusal by class and code in words.
- *Device by IP …* also reaches a device behind a router, with network, MAC and device ID.

### Search and reading
- Devices appear the moment they answer; the direct question to every address runs at the same
  time as Who-Is, and names are read at once.
- The search also reads each device's object list, so the device list shows how many objects a
  device has before anyone opens it, and opening it does not ask for the list again.
- Names and object lists no longer wait for the sweep of a large subnet. It asks 64 addresses at a
  time and gives each 1.5 s, which also shortens a search of a /24 from about 10 s to about 6 s. A
  device answering the direct question later than that is found only through Who-Is.
- Values a device reports unasked (unconfirmed COV) count as live.
- An object list read in one piece is checked against the count the device gives; if entries are
  missing, it is read in parts, so that no objects go missing unnoticed.
- A device that cannot send its object list in one piece is read in parts of as many entries as its
  largest answer holds (38 with a 480-byte APDU, up to 100) instead of one entry per request, which
  is much faster over a VPN.
- Before reading, bacnetio asks the device for its largest answer and whether it segments, and
  sizes every request to fit, instead of trying large requests and waiting for them to fail.
- Points appear while the device is read, with progress ("Values 64 of 170"); each device has a
  request log with the duration and outcome of every request (device details, *Show request log*).
- When another program (such as a BACnet browser running as a service) holds port 47808 on the
  adapter's address, bacnetio takes another port and says so; before, devices seemed silent.
- On Windows, virtual adapters (VirtualBox, Hyper-V, VPNs) are recognised by their description and
  no longer chosen by default; the adapter list shows the description.

- The device details read a BBMD's two tables on request: the broadcast distribution (which BBMDs
  it passes broadcasts to, and whether to each BBMD itself or to its subnet) and the devices
  registered with it, each with the lifetime asked for and what is left of it. A device that is no
  BBMD, or that does not give its tables, says so in words. The tables are only read; bacnetio
  never changes them.

### Exports and alarms
- Point list as EDE file (Engineering Data Exchange, layout 2.2) for management systems, per device
  or for all devices at once; devices not read yet are read first.
- EDE files carry the project name, whether an object type can be written and a reference to a state
  text file, which downloads beside them.
- Point list as CSV with the priority that wins now and every set slot, read from the device.
- The device details show the device's active alarms and faults (GetEventInformation).

### Safety
- Only pages served by bacnetio itself may use its API. A page elsewhere could have reached it
  through DNS rebinding and written to the plant.
