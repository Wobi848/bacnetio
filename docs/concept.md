# Concept: bacnetio (BACnet browser)

Updated: 2026-12-01 · Status: **living document**: much is built (section 4 and the function list in
3.3); answers and open questions in section 13, current proposals in section 14

Nothing here is fixed. Every choice below is a proposal with its reason, to be challenged and
replaced if something better turns up. The goal is the best tool, not the most familiar stack.

## 1. Why

There are hardly any usable free BACnet tools. YABE is the best known, but often fails: it finds
nothing, finds only some devices, or aborts while reading. The causes are almost always the same,
and YABE names none of them:

| Cause | What you see |
| --- | --- |
| wrong network adapter (Wi-Fi, VPN, Hyper-V/Docker active) | Who-Is goes to the wrong network, no answers |
| port 47808 taken by another program | starts fine, nothing arrives |
| firewall drops incoming UDP | Who-Is goes out, I-Am never arrives |
| devices in another subnet | broadcasts don't cross routers, devices missing |
| devices behind BACnet routers (MS/TP) | only IP controllers appear, field devices missing |
| large object lists, segmentation, broken ReadPropertyMultiple | aborts while reading |
| duplicate device instances | devices "jump", values belong to the wrong device |

bacnetio is built from the standard (ASHRAE 135, ISO 16484-5), not derived from existing browsers.
License MIT. YABE (GPL) is read for reference only, no code is taken. Commercial browsers are not
decompiled.

## 2. Goal

**A BACnet browser that anyone can use without explanation: it finds devices reliably, reads them
cleanly, and when something fails it says why in plain words.**

Users: service technicians and integrators with a laptop or phone on a building network. Typical
jobs: see what is on the network, check data points, document a point list. No continuous
operation (trending, forwarding) in version 1.

## 3. Design: a work tool

The first field test (1.11.2026, DDC controller over a HOOC VPN, 170 points) showed that
the phone-style flow (one screen per step, big cards) does not hold a real plant: long path names,
points of one plant part torn apart by type, no overview, English on a German PC. bacnetio now
follows the principles below.

### 3.1 Principles

1. **Self-explanatory instead of explained.** State, meaning and next action on the element itself.
2. **Every page says where you are:** a title bar of one line with the title, its facts and the
   commands, the next step on the right; the sentence of explanation lives in empty states and the
   help (concept-design-2.md).
3. **List and details side by side** on the desktop; the phone stacks them.
4. **Working context stays:** selection, filter, scroll and expanded groups survive actions.
5. **Dense, but readable:** 14 px text, compact table rows, frames only around cards.
6. **Buttons in tiers:** one filled button per page or dialog (the next step), every tool grey
   and raised (`quiet`), orange for a write to a device, red for deleting for good
   (concept-design-2.md 3.5a). Every button looks like a button.
7. **Colours for problems:** orange = note, red = fault or danger, green = OK. Never colour alone.
8. **Keyboard:** `1`–`6` for the areas, `/` for the search across the site, arrows in lists, Enter opens, Escape closes.
9. **Language and theme follow the system** until chosen in Settings.
10. **Desktop first**, judged at 1366 and 1920 px; it feels like a desktop program (selection,
    context menu, keys; concept-design-2.md). The phone fully usable, checked last.

### 3.2 Layout

```text
┌──────────────┬────────────────────────────────────────────────────────────────┐
│ bacnetio     │ Data points                                 [Next step: …]     │
│ [Ethernet ▾] │ DDC_#21 · Example DDC · 192.168.10.21            │
│ ● Connected  ├────────────────────────────────────────────────────────────────┤
│   [Change]   │ [Search…] [All 170|Faults 1|Overridden 1]   [Read again] [CSV] │
│──────────────│ ▾ SY_Datsi.01                     │ procBar                    │
│ ▣ Overview 0 │     state      MSI   Running      │ 100 %                      │
│ ⌕ Devices  1 │     procBar    AI    100 %        │ Priority array, write,     │
│ ≡ Points   2 │ ▸ HZ_Kessel.01    12 · 1 fault    │ properties …               │
│ ◷ Recording 3│                                   │                            │
│ ✎ Log      4 │                                   │                            │
│ ⚙ Settings 5 │                                   │                            │
├──────────────┴────────────────────────────────────────────────────────────────┤
│ ● Ready · Ethernet 192.168.10.5/24 · port 47808                               │
└───────────────────────────────────────────────────────────────────────────────┘
```

- **Navigation pane:** one card with the site as a select field (its name, or its network while it has
  none; the known sites and *All sites …*), below it the network once and the state of the search,
  beside them *Search settings* (adapter, plant subnet, BBMD, port, ID range, networks,
  one address, object lists during the search, timeout and retries); then the search
  across the site, the devices as a tree, the areas, Settings and Help at the bottom. Light in the light
  theme, dark in the dark theme (concept-design.md 8). The pages have a title bar of one line (title,
  facts, commands); the layout as built is in
  concept-design-2.md and docs/mockup/design-2.html, the diagram above is the one before it.
- **Overview:** what the network and the open device look like, with the next step.
- **Devices:** the search runs in place with progress; table of devices, details of the chosen one
  beside it (vendor facts, clock, reference), *Open data points* as the next step.
- **Data points:** grouped by the plant part in the object names. Many controllers name objects as
  paths (`/21/000/00/00/SY_Datsi.01/state`); the part common to all is left out, the next segment
  becomes the group, the rest the name. Without paths the groups are the object types. Groups with a
  fault or an override show it while collapsed. Multi-state values show their state texts.
- **Recording, Log:** as before, as pages of their own.
- **Status bar:** what bacnetio is doing right now.

### 3.3 Functions and where they live

The reference for "never lose a function" (AGENTS.md): a change that moves or replaces one updates
its row. UI tests are in `tests/ui/`, Rust tests in `tests/` and next to the code, UI logic in
`tests/web/`.

| Function | Place | Test |
| --- | --- | --- |
| Choose the network adapter | navigation pane, *Search settings*: the adapter by name and address; an empty device list offers it too | `ui/14-details`, `ui/33-adapters`, `interfaces.rs` |
| Search: Who-Is and every address asked directly, at the same time | title bar, next step; while values are held a tool beside it, on a phone in the toolbar | `ui/01-search`, `ui/03-write`, `scan.rs` |
| Devices appear while the search runs, names read at once | table of the site | `scan.rs` (`devices_show_while_the_scan_runs`) |
| Search for devices: Who-Is, sweep, names, vendors, models, networks and routers, then it stops; no object lists by default | table of the site | `narrowed_search.rs` (`a_search_ends_without_the_object_lists_unless_asked`), `ui/52-narrow-search` |
| Object lists read during the search, count and progress per device: switch *Read the object lists during the search*, off by default; a stored on from the earlier default does not count | table of the site, *Objects*; tree; *Search settings*, group *Slow devices* | `ui/01-search`, `ui/16-requests`, `ui/52-narrow-search`, `scan.rs` (`reads_every_object_list_during_the_search_when_asked`), `web/narrowing.test.js` |
| A list not read by the search shows *not read* in *Objects* and is not offline, neither in the tree nor in the problems | table of the site, *Objects*; tree; *Site problems* | `ui/52-narrow-search`, `web/narrowing.test.js` |
| Read the object lists of all devices or of the selected ones after the search, in the background: 8 at a time over BACnet/IP, one at a time on each MS/TP bus; progress in the status bar and in *Objects*; stop after the requests in flight; the next run goes on where each list stopped; kept with the site | table of the site, *Read object lists …* (*Of all devices*, *Of the selected devices (N)*); status bar, *Stopping after the request in flight …* while the requests in flight end | `list_runs.rs` (`one_run_reads_every_list_and_the_site_keeps_them`, `behind_one_mstp_router_one_list_is_read_at_a_time`, `a_stopped_run_goes_on_where_each_list_stopped`, `a_stop_keeps_the_answer_of_the_request_in_flight`), `ui/55-read-object-lists` |
| Opening a device while the run reads its list reads the list first, from where the run got to | table of the site | `list_runs.rs` (`a_device_opened_during_the_run_reads_its_list_first`) |
| Plant subnet (VPN), BBMD, port (BACnet/IP); device ID range | navigation pane, *Search settings*; the range in the group *Narrow the search* | `ui/04-reload`, `bbmd.rs`, `scan.rs` (range) |
| A wrong network adapter said: the BBMD, or else the plant subnet, is reached over another one; *Switch adapter* chooses it, never by itself | below the adapter in *Search settings*; above the device list after a search that missed | `ui/65-adapter-route`, `web/adapter-route.test.js`, `api.rs`, `interfaces.rs` |
| Timeout and retries for every search and per device, kept with the site | navigation pane, *Search settings*, group *Slow devices*; device details, *Waiting for answers* | `ui/52-timeouts`, `read.rs` (`a_slow_device_is_read_with_a_longer_timeout_of_its_own`, retries), `web/waiting.test.js` |
| Search settings in two groups, *Narrow the search* and *Slow devices*, closed while nothing in them is set and named by what is set, kept open or closed by hand while the dialog is open; the explanations hidden until *Show explanations* in the dialog head, remembered in this browser; the buttons stay at the bottom of the dialog | navigation pane, *Search settings* | `ui/60-search-folds`, `ui/52-narrow-search`, `web/lang` (language test) |
| Narrowed search: networks (numbers and ranges such as `166, 170-175`, up to 64, one Who-Is each; `network` with one number stays), one IP or router, a device ID range; it adds to the site | navigation pane, *Search settings*, group *Narrow the search* (*Only networks*, *Only this IP or router*, *Device IDs from / to*); the strip above the list | `ui/52-narrow-search`, `ui/60-search-folds`, `narrowed_search.rs` (`two_networks_reach_only_the_devices_on_them`, `a_search_of_several_networks_adds_to_the_site`, `a_narrowed_search_is_checked_before_it_starts`), `web/narrowing.test.js` |
| Choose BACnet/IP or MS/TP (RS-485) | navigation pane, *Search settings*, first row (not on Android) | `ui/37-mstp` |
| Serial ports, USB adapters first with their name | *Search settings* with MS/TP | `mstp.rs` (`usb_adapters_come_first`), `ui/37-mstp`, `api.rs` |
| Listen to an MS/TP trunk without sending: speed, stations, a free address | *Search settings* with MS/TP, *Listen to the trunk* | `tests/mstp.rs`, `mstp.rs`, `ui/37-mstp` |
| Join an MS/TP trunk and search it; refused before listening, at another speed or an address in use | *Search settings* with MS/TP, *Join the trunk and search*; *Search again* | `tests/mstp.rs` (`joining_a_trunk_finds_its_device_and_reads_it`), `mstp.rs` (`joining_needs_…`), `ui/38-mstp-join` |
| Leave the trunk; asks first while values are held; joining and leaving logged | navigation pane head while on a trunk; *Written* log | `ui/38-mstp-join` |
| A value held on a trunk, after a restart: its address shown, releasing asks to join the trunk first | *Held by you* | `session.rs` (`a_device_is_reached_only_over_the_link_it_was_written_on`), `ui/39-mstp-held` |
| Whether bacnetio answers the MS/TP token in time: the counts since joining (answers dropped or late, starts deferred, token passes repeated, token made anew, longest timer delay); on Windows the 1 ms system timer while on a trunk | navigation pane head while on a trunk; `GET /api/mstp/trunk` | `mstp.rs` (`token_timing_takes_the_counts_that_tell_a_late_answer`), `windows_timer.rs`, `tests/mstp.rs` (`the_trunk_runs_on_a_thread_of_its_own_and_counts_its_timing`), `web/ui.test.js`, `ui/38-mstp-join` |
| Read, write, release, COV over MS/TP | as on IP | `tests/mstp.rs` (`writing_releasing_and_cov_reports_work_over_the_trunk`), `ui/38-mstp-join` |
| Choose BACnet/SC; the hub and the site's three files, each checked in words; a file's password | *Search settings* with BACnet/SC | `sc_files.rs`, `sc_certificates.rs`, `ui/50-sc` |
| Connect to an SC hub and search it; why it failed in words | *Search settings* with BACnet/SC, *Connect to the hub and search*; *Search again* | `tests/sc.rs`, `ui/50-sc` |
| Read, write, release over SC; a value held on an SC device released only over SC | as on IP; *Held by you* | `tests/sc.rs`, `session.rs` (`a_device_is_reached_only_over_the_link_it_was_written_on`), `ui/50-sc` |
| Leave the SC network; asks first while values are held; connecting and leaving logged | navigation pane head while on an SC network; *Written* log | `ui/50-sc` |
| A site found on SC remembers its hubs and opens with them in the search settings | the site field in the navigation pane, *Search settings* | `ui/50-sc`, `site.rs` (file compatibility) |
| A failover hub taken when the primary does not answer; connecting again by itself; the state of the hub connection | *Search settings* with BACnet/SC; navigation pane head and status bar | `tests/sc.rs` (`the_failover_hub_takes_over_…`), `ui/50-sc` |
| The SC files kept for the next start, the key protected | data folder `sc/` | `sc_store.rs`, `ui/50-sc` (reload) |
| Forget the SC key; the certificates stay | *Settings → Tools*, row *BACnet/SC key* | `ui/51-sc-key` |
| The capture records nothing on SC and says so | *Settings → Tools*, row *Capture for Wireshark* | `ui/51-sc-key` |
| BBMD tables read (BDT and FDT), never written; a device that is none says so | device data, *BBMD tables* | `ui/24-bbmd`, `tests/bbmd.rs` (both tables, no BBMD), `web/ui.test.js` |
| Device by IP address; the device counts as found by the last search and is in the CSV | title bar of the device list, *Device by IP …* (BACnet/IP only, not on a trunk or an SC network) | `ui/10-locate`, `ui/38-mstp-join`, `ui/50-sc`, `device_list.rs` |
| Routers and the networks behind them | navigation pane (tree) and strips above the table | `ui/12-workspace`, `scan.rs` (routers) |
| Diagnosis in plain words (firewall, port taken, link-local, duplicates …): one line each, the technical text behind *Details*, *Hide* into the status bar (*N notes*), a new search or opening a site shows them again | notes above the table | `diagnosis.rs`, `scan.rs` (taken port), `ui/01-search` |
| A refused search (400) keeps the device list and says why | strip above the table | `ui/57-search-refused` |
| Device list as CSV; with filters set the shown devices, the tick *Only the n shown devices* takes all (also Excel, site Excel, EDE) | device list, title bar, *Export ▾ → Device list (CSV)* | `ui/13-exports`, `ui/76-device-filters`, `export.rs`, `device_list.rs` |
| Search devices: every word in name, vendor, model, device ID, address (a routed device's station too); sort by device, ID, network, address, vendor, objects; *Filters* (network, router, vendor or model, IP address or range, device ID range, answers, objects read, alarm or fault, last search) with chips, count and *Reset filters*, all in the server (`GET /api/devices`, the MCP tool `devices`) | device list, toolbar | `ui/76-device-filters`, `ui/18-sort-filter`, `web/device-filter.test.js`, `device_filter.rs`, `device_list.rs` |
| Column *Network* of the device list, sortable and resizable, only with routed devices; *Address* of a routed device shows its station, router and network in the tooltip | device list | `web/device-filter.test.js`, `web/ui.test.js`, `ui/76-device-filters` |
| The result of the last search: *Only the result of the last search* / *All devices*, marks *new* and *found*, kept in the site as `last_search` | device list, above the rows | `ui/76-device-filters`, `device_list.rs`, `web/device-filter.test.js` |
| Device facts (vendor, firmware, protocol, clock …) | details of the chosen device | `ui/09-device` |
| Set the device clock to this computer's time, logged | device data, behind the unlock | `ui/09-device`, `storage.rs` |
| Read all points, with fallbacks (object list in parts, no RPM), sized to what fits in one answer of the device also where it segments, the size that worked kept per device, only the properties each object type has, in the background with progress; entries of the list without an answer asked again at the end, a gap left noted ([concept-search-stages.md](concept-search-stages.md) section 9) | table of a device | `read.rs`, `fallback.rs`, `limits.rs`, `read_strategy.rs`, `type_properties.rs`, `ui/02-points` |
| Request log of a reading | device data, *Show request log* | `ui/16-requests`, `read.rs` |
| Send one ReadProperty by hand: answer, refusal or none, time taken | device data, *Send one ReadProperty* | `ui/53-read-one-property`, `api.rs` (`one_read_property_by_hand_says_what_the_device_did`), `web/single-read.test.js` |
| Hint for a device that answers the search but not requests: longer timeout, smaller requests, the router | device data, *Site problems* | `ui/54-no-answer-hint`, `web/no-answer.test.js`, `object_list_scan.rs`, `details.rs` |
| Group points by module (path names) or kind, or by object type; plant parts in the tree | table of a device, navigation pane; by type: *View ▾ → Group the list by*, remembered | `ui/02-points`, `ui/12-workspace`, `ui/43-grouping`, `web/ui.test.js` |
| Plant view from the device's own Structured View objects (type 29, Subordinate_List), nested, with what no view holds; names group where a device has none | navigation pane, table of a device | `ui/23-plant`, `web/ui.test.js`, `tests/structure.rs`, `structure.rs` (decoding) |
| Search points; filter faults, overrides, changes, object type | bar above the list: search (Ctrl+F or `f`), views, *Object types ▾* (tick box and count per type) | `ui/02-points`, `ui/18-sort-filter`, `web/ui.test.js` |
| Object list with description and ID in columns of their own, search marked | table of a device | `ui/25-object-list` |
| Object list of one device read on its own: progress, pause between requests, stop (after the request in flight), continue after the last entry, read again; a complete list stays while it is read again; whole first where it can come, also on MS/TP, else in parts, entry by entry on MS/TP; the count is the entries of the list, the device object included | device data, *Object list* | `object_list_scan.rs`, `web/list-scan.test.js`, `ui/53-object-list-scan` |
| Live values in the list, only for the rows on screen | title bar of a device, *Live values* | `ui/25-object-list` |
| Object types: the menu *Object types ▾* with a tick box and a count per type, the plant parts of a device in the navigation pane, the list grouped by type, remembered | *Object types ▾* above the list; the plant parts: the navigation pane; the list grouped by type: *View ▾ → Group the list by*, remembered | `ui/12-workspace`, `ui/23-plant`, `ui/43-grouping`, `ui/18-sort-filter` |
| Open or close all groups | toolbar of a device, *View ▾* | `ui/25-object-list`, `ui/69-control-places` |
| Sort devices and points by any column | column heads | `ui/18-sort-filter`, `web/ui.test.js` |
| Multi-state values by their state texts | table, details, write field | `ui/02-points`, `read.rs` |
| Read the device again | title bar, *Read again* | `ui/14-details` |
| Time of the last reading of the device | title bar, in the facts beside the device name | `ui/02-points`, `web/ui.test.js` |
| Device data (facts, alarms, request log, commands, BBMD tables, clock, ID); the right column only when something is chosen: in the point list it opens with a click on the device in the navigation pane, *Device data* (a toggle in the title bar) or the context menu, and closes with *Close* (on a phone *← Back*) or Esc; a point replaces it; in the device list the column shows the chosen device and is absent while none is chosen; the width the user dragged returns when it opens | right column, on request | `ui/09-device`, `ui/16-requests`, `ui/21-tools`, `ui/22-commands`, `ui/24-bbmd`, `ui/29-panels`, `ui/14-details` |
| Page title, facts of the page, the next step; the sentence of explanation stays in the empty states and the help | title bar of one line | `ui/27-layout`, `ui/49-help` |
| Point list as CSV | title bar of a device, *Export ▾ → Table → CSV* | `ui/13-exports`, `export.rs` |
| Point list as EDE file | title bar of a device, *Export ▾ → Engineering list → EDE* | `ui/13-exports`, `ede.rs` |
| EDE state text file, per device and for all | title bar of a device, *Export ▾ → EDE state texts*; title bar of the device list | `ui/13-exports`, `ede.rs` |
| EDE file of all devices, reading those not read yet | title bar of the device list, *Export ▾* | `ui/13-exports` |
| Excel files beside each CSV: devices, a device's points (also with priorities), the whole site with a sheet per device, log, recording; heads in the page's language | *Export ▾* in the title bar of each page | `workbook.rs`, `tests/api.rs` (`excel_files_check_what_the_page_sends`), `tests/web/excel.test.js`, `ui/45-excel` |
| Print view of a device's points, with the list's filter and view, saved as PDF by the browser | title bar of a device, *Export ▾ → Print / PDF …*; Ctrl+P in the list | `ui/40-print` |
| Own grouping pattern per site, with a preview; kept with the site and over a new search | toolbar of a device, *View ▾ → Own pattern …* | `ui/43-grouping`, `tests/web/grouping.test.js`, `site.rs` (`a_grouping_pattern_stays_with_its_site`) |
| Compare two devices by point name: differences, only left, only right; read both again | title bar of a device, *Compare ▾ → Choose device …* | `ui/41-compare`, `tests/web/compare.test.js` |
| Capture bacnetio's own traffic and save it as pcapng for Wireshark, MS/TP with every frame on the line | *Settings → Tools*, row *Capture for Wireshark*; status bar while it runs | `tests/capture.rs`, `tests/mstp.rs` (`a_capture_on_a_trunk_holds_whole_frames`), `pcap.rs`, `ui/42-capture` |
| What BACnetIO is doing right now | status bar; the drawer *Activity* (a click on the status bar, its button *Activity* or the key `T`) for details | `ui/26-stop`, `ui/63-activity` |
| A point's details beside the list (from 1200 px): *Close* at their top and Esc close them, the list takes the width back; closed stays closed (kept in this browser) while the arrow keys move, until a click, Enter or *Open* shows them; the width by dragging the edge or by the arrow keys on it, kept in this browser, double click for the automatic width; texts wrap, none is cut | right column | `web/detail-column.test.js`, `ui/74-close-details`, `ui/29-panels` |
| Live traffic of all devices: each request with its time, device, service, duration and result in words, waiting now per device, the last minute's ok and problems, problems in the state colours; a search's Who-Is with its I-Am and COV notifications per minute as summaries; polled about twice a second while the drawer is open, from the bottom (a third of the window, resizable, height and open state kept in this browser), the whole screen on a phone | drawer *Activity* | `traffic.rs`, `web/activity.test.js`, `ui/63-activity` |
| Filter the activity by device (preset to the open device), *Only problems* or *Only AI* (together); *Pause* freezes the list while the counts go on; *Clear*; a line opens its device (click) or copies itself (context menu, Ctrl+C); a restart of the server is noticed by `run` | drawer *Activity* | `traffic.rs` (`run_identifies_this_start_of_the_server`), `web/activity.test.js`, `ui/63-activity`, `ui/66-activity-lines` |
| Who asked, on every entry: *AI*, *By hand* or *Program* (column *Source*, `source`), carried into the tasks a click or a call of the AI starts; a device's request log says *by the AI* and has `source`; the AI's `request_log` has the source of every entry | drawer *Activity*, device data, MCP `request_log` | `activity.rs` (`each_entry_names_who_asked_also_from_a_task_started_for_them`), `tests/mcp.rs`, `web/activity.test.js`, `ui/75-ai-activity` |
| A call of the AI as a head row (tool, requests, duration, *ok* / *error* / *partly* / *running*) with its requests below; folded above 5 requests unless one failed, a click or `Enter` opens or folds it; copy takes its requests along; the ring of 5000 entries with *Older requests are no longer kept* | drawer *Activity* | `activity.rs` (`a_call_counts_its_requests_and_their_failures`, `the_ring_keeps_5000_entries_and_counts_those_it_dropped`), `web/activity.test.js`, `ui/75-ai-activity` |
| What the AI reads with `read_property` or `object` goes into the device's last reading (page, problems, exports, counted as read by BACnetIO), a whole object list into the device's object list; the page draws it anew when the call ended, keeping focus, typed input and dialogs | device list, exports | `tests/mcp.rs` (`what_the_ai_reads_goes_into_the_page`), `web/ai-access.test.js`, `ui/75-ai-activity` |
| The AI narrows a device's points (type, name, status flags) and pages through points and request log | MCP `read_device`, `request_log` | `mcp_answers.rs`, `tests/mcp.rs` |
| Request log of one device | *Device data → Requests*; the drawer filtered to the device | `ui/16-requests`, `ui/63-activity` |
| The activity links to the capture | drawer *Activity*, *Save as Wireshark file …* leads to *Settings → Tools*, row *Capture for Wireshark* | `ui/63-activity`, `ui/42-capture` |
| AI access: an AI program reads through the MCP endpoint `/mcp` (status, search, devices, read a device, object, priorities, problems, alarms, request log, ReadProperty, trend, held values), only reading, and, while switched on, proposals (row below); off by default, kept over restarts; the AI's calls of the session listed (the latest five with what came of them, *Show all in Activity* for the rest) | `/mcp`, `/api/ai-access`; *Settings → AI access* (switch, connection help with Copy under *Connect an AI program*, *What the AI did*); status bar chip *AI access on* / *AI: reading …*; help guide; `bacnetio mcp` (stdio forwarded to the running bacnetio, started without a window if none runs, one server when two bridges start at once, one answer line per request) | `tests/mcp.rs`, `api.rs` (`foreign_pages_cannot_reach_the_mcp_endpoint`), `mcp_answers.rs`, `tests/mcp_bridge.rs`, `tests/web/ai-access.test.js`, `ui/59-ai-access`, `ui/58-ai-on-trunk`, `ui/49-help`, `ui/75-ai-activity` |
| The AI may propose writes: a switch, off by default, kept over restarts; the MCP tools `propose_write`, `propose_release`, `proposal_state`, there only while it is on, checked at the server like a write from the page; at most 5 waiting, lapse after 10 minutes ([concept-ai-write.md](concept-ai-write.md)) | *Settings → AI access → The AI may propose writes*; `POST /api/ai-access/proposals`; `/mcp` | `tests/mcp_write.rs`, `ui/64-ai-proposal` |
| Confirm or decline a proposed write: only in the page, behind the session unlock; logged as proposed by the AI, held by you | status bar chip *AI proposes N write(s)* → the point's write dialog (*Write*/*Release*, *Decline*); the write and release routes with `proposal`; `POST /api/ai-proposals/{id}/decline` | `tests/mcp_write.rs` (`a_confirmation_comes_only_from_the_page`), `ui/64-ai-proposal` |
| Choose points and change one property of all at once: present value with priority, release, out of service, COV increment, description, alarm limits; behind the unlock, one more question, each write logged and held (the old mode *Select* is now *View ▾ → Choose several*; the choice is made as in a file manager, next row) | point details with several points chosen, *Change selected …*; context menu; *View ▾ → Choose several* | `tests/web/change-many.test.js`, `ui/44-change-many`, `ui/56-selection` |
| Choose rows as in a file manager: click, Ctrl+click adds or takes away, Shift+click and Shift+arrow a range, Ctrl+A all shown, Esc clears; a chosen row is filled in the accent while its list has the focus and grey when not; in the device list a click chooses and shows the device's details, a double click or Enter opens it | point list, device list | `tests/web/selection.test.js`, `ui/56-selection`, `ui/11-keys` |
| *N points chosen* with *Change selected …*, *Watch all*, *Record all*; *N devices chosen* with the object lists of them | details beside the list | `ui/56-selection`, `ui/44-change-many` |
| Boxes on the rows and the groups for choosing without Ctrl and Shift, with *All in view* | toolbar, *View ▾ → Choose several*, at every width | `ui/44-change-many` |
| Context menu: *Open details*, *Change value …* / *Change selected …*, *Watch*, *Record*, *Read again*, *Copy rows*, *Copy object ID*, *Device data*; right-click, or Shift+F10 / the menu key; arrows, Enter, Esc | rows, groups (choose their points), navigation nodes, devices | `ui/56-selection` |
| Keys of a desktop program: F5 read again, F2 change the value of the chosen writable point, Ctrl+C copies the chosen rows tab-separated (group, name, ID, type, value; in the device list name, ID, address, vendor, objects, network; for a spreadsheet), Ctrl+A, Shift+arrow; the overview in *Help → Keys* | everywhere | `ui/56-selection`, `ui/11-keys` |
| *Watch* and *Record* of a point or of all chosen; the row says *watched* / *recorded* in its state column, no button in a row (the eye and curve icons and dragging over them are gone, replaced by the choice with Ctrl and Shift and *Watch all* / *Record all*) | point details, context menu | `ui/28-quick`, `ui/05-recording`, `ui/56-selection` |
| Buttons raised, fields set in, what is chosen in the tint of the accent; drawer, settings groups and status bar on grounds of their own; readable in every theme, background and accent | everywhere | `ui/67-grounds`, `ui/62-sidebar` |
| The arrow as pointer on rows, tree and tabs; labels and buttons are no text to select, names and values are | everywhere | `ui/56-selection` |
| Point list as CSV with the winning priority and set slots | title bar of a device, *Export ▾*, tick *With priorities* | `ui/13-exports`, `export.rs` |
| Moved from the former menu *More …* (docs/concept-control-places.md): *Compare ▾* (*Choose device …*, *Save reference* / *New reference*), *Export ▾* (tick *With priorities*, Excel, CSV, EDE, EDE state texts, *Print / PDF …*), *View ▾* (*Group the list by*, *Own pattern …*, *Open all groups*, *Close all groups*, *Choose several*, *Read priorities*), *Live values*, *Device data* | title bar of a device, toolbar of its list | `ui/69-control-places`, `ui/02-points` |
| *Device by IP …*, *Read object lists …*, *Export ▾* beside *Search again*, which never moves; *Open data points* below name and maker in the chosen device's column (below 1200 px in the title bar left of *Search again*) | title bar of the device list, column | `ui/69-control-places`, `ui/10-locate`, `ui/55-read-object-lists` |
| *Export ▾* (CSV, Excel) of *Held by you* and of *Recording* | title bar | `ui/13-exports` |
| Active alarms of a device (GetEventInformation) | device details | `ui/09-device`, `alarms.rs` (test) |
| Save a reference, show what changed since | table of a device, toolbar | `ui/06-reference`, `reference.rs` |
| Value live: COV where offered or asked every 2 s, chosen per point | point details, *Technical details* (the live chip stays beside the value) | `ui/14-details`, `watch.rs` |
| All 16 priorities: who holds what, what wins | point details: the winner in a sentence, the set slots as rows, the grid behind *Show all 16 priorities* (remembered in the browser) | `ui/03-write`, `ui/19-priorities` |
| Write and release with priority, after the session unlock | point details: *Change value …* in the action row, *Release* in the slot rows | `ui/03-write`, `write.rs`, `typed.rs` (what was typed) |
| Every property of an object | point details, *Technical details* | `ui/14-details`, `read.rs` |
| Copy an object's whole name (*Copy name* with the buttons below the value of its details); says so where the browser has no clipboard | point details | `ui/14-details` |
| Trend logs of the device as chart and CSV | point details of a trend log | `ui/08-trend`, `trend.rs` |
| Trend Log Multiple: a chart per point it logs, CSV with a column per point | point details of a trend log multiple | `ui/08-trend`, `trend.rs` |
| Event Log: past alarms and events newest first, CSV | point details of an event log | `ui/08-trend`, `event_log.rs` |
| File object saved whole on this computer, never written back | point details of a file | `ui/08-trend`, `file_object.rs` |
| Recording compared: one time axis, a chart per unit, window and zoom, lowest, highest, mean, on-share, changes, gaps | *Recording* | `ui/05-recording`, `web/ui.test.js` |
| Recording: add, interval, start, stop, remove, clear, CSV, backup | point details (*Record* in the action row), *Recording* | `ui/05-recording`, `ui/13-exports`, `record.rs` |
| Values of an earlier recording after a restart or crash: what they cover, CSV, discard after a question, never overwritten by a new recording (5 kept), a cut-off line skipped; never resumed by itself | *Recording* | `ui/05-recording-restart`, `record.rs`, `recording_backup.rs` |
| The open page follows what changes outside it: BACnetIO ending, hanging and starting again, another window's site, alarms, held values, log, recording ([concept](concept-follow-outside.md)) | every page | `ui/78-outside` to `ui/83-outside-restart-writes`, `ui/89-hanging`, `web/outside` |
| Values still held, release one or all, also after a restart | *Held by you*, status bar | `ui/03-write`, `storage.rs` |
| Log of every write, release and clock setting; refused ones with the reason; as CSV | *Held by you*, *Export log (CSV)* | `ui/03-write`, `ui/09-device`, `ui/21-tools`, `export.rs` |
| Warning before closing while values are held; *Leave the site* offers to release them | browser; site field in the navigation pane (its menu, beside *All sites …*) | `ui/15-leaving`, `ui/20-site` |
| The site at a glance: navigation pane with marks, next step | navigation pane, title bar | `ui/12-workspace` |
| Language and theme, following the system; the backgrounds of the theme shown | *Settings → Look*, one row each | `ui/07-settings`, `web/background` |
| Keys `1`–`6`, `/`, `?`, arrows, Enter, Escape (and the keys of a desktop program, see above) | everywhere; the overview in *Help → Keys*, reached from *Settings → Tools*, row *Keyboard shortcuts*, too | `ui/11-keys`, `ui/49-help` |
| Navigation tree with keys: one `Tab` stop, arrows, `Home`/`End`, open and close, `Enter`/`Space` opens in the list with the focus staying (concept-keyboard.md step 1) | navigation pane | `ui/66-keyboard-tree` |
| Choose the priority to write at with keys (`Tab`, `Enter`/`Space`), only while writing is unlocked | point details, *Show all 16 priorities* | `ui/66-keyboard-tree` |
| Help: guides for the usual tasks with the interface's button names, each leading to its first step | navigation pane under *Settings*, key `?` (concept-help.md) | `web/help.test.js`, `ui/49-help` |
| Install an extension from one file: a package `….bacnetio-plugin` (a ZIP with `manifest.json`) or a single page `….bacnetio-plugin.html`; refused in words before anything is kept (no manifest, bad manifest, a path out of the folder, too large, a file type a page does not use) | *Settings → Extensions*, *Install extension …* | `tests/plugins.rs`, `src/plugin_package.rs` (test), `ui/34-plugins` |
| Replace an extension after asking, with the new version; a failed update leaves the old one working | *Settings → Extensions* | `tests/plugins.rs` (`a_package_is_installed_served_replaced_and_removed`), `ui/34-plugins` |
| Switch an extension on and off, remove it with its folder and store | *Settings → Extensions* | `tests/plugins.rs`, `ui/34-plugins` |
| Version, look for new versions on or off, look now | *Settings → Program*, rows *Version* and *Look for new versions* | `ui/07-settings`, `ui/30-update` |
| The settings as one list in groups, the explanations behind *More about this* (open on a first visit, then remembered), the list of groups from 1000 px marking the one in view (concept-settings-page.md) | *Settings* | `ui/07-settings` |
| An extension's page in a sandbox, its files served beside it only while it is on, no requests; plugin API 1 with `ask("file", path)` | navigation pane, one entry per extension | `tests/plugins.rs`, `tests/web/plugin-files.test.js`, `ui/34-plugins` |
| Extensions kept as one page by an earlier version move into their folder at the start, with store and state | data folder `plugins/` | `tests/plugins.rs` (`an_old_installed_plugin_moves_into_its_folder`) |
| A reload keeps area, devices, open device, settings | browser | `ui/04-reload` |
| Last search and points read stay after a restart, marked as remembered | devices, data points | `ui/17-site-memory`, `site.rs` (test) |
| Only pages of this bacnetio may use the API | server | `api.rs` (`foreign_pages_are_refused`) |
| Layout: nothing clipped in any language, width or theme | every page | `ui/27-layout` |
| Command line: `scan` (also narrowed: `--network` with a list such as `166,170-175`, `--address`, `--range`), `read`, `write`, `release`, `interfaces`, `mcp` (for AI programs) | terminal | `scan.rs`, `scan_narrowed.rs` (`the_command_line_takes_a_list_of_networks`), `read.rs`, `write.rs`, `mcp_bridge.rs` |
| The start opens the interface in a window of its own (Edge, Chrome, Chromium), else in the default browser; a second start opens the running one the same way ([concept-app-window.md](concept-app-window.md)); on Windows without a console, an icon in the notification area (section 9 there, built) | start without a command | `server/window.rs`, `running.rs`; the Windows window by hand |
| `--tab`: a tab in the default browser; `--no-browser`: nothing opens | command line | `main.rs`, `server/window.rs`; every UI test starts with `--no-browser` |
| Quit: on Linux and macOS by closing the terminal; on Windows *Quit BACnetIO* in the menu of the icon, which asks first only when something runs (default *No*; a held value is named, not released), and ends the server gracefully | tray icon (Windows) | `server/busy.rs`, `tray_text.rs` (tests); `tests/shutdown.rs`; the icon and the question by hand on Windows (`docs/field-test.md` section 11) |
| The icon in the notification area with a tooltip naming the address; *Open BACnetIO* (also double click), *Show messages*, *Quit BACnetIO*, in the language of Windows; also for a bacnetio that `bacnetio mcp` started; no autostart | Windows | `tray.rs`, `tray_text.rs` (texts and language, tests); by hand |
| Messages (notes, warnings, where it listens) in a second view of the drawer, in `bacnetio.log` in the data folder, and as a dot in the status bar for a warning not seen yet; `#messages` opens the view | drawer, status bar | `messages.rs` (tests), `tests/api.rs`, `tests/web/messages.test.js`, `ui/77-messages` |
| No console on Windows: the program is a window program that attaches to the console it was typed in for `scan`, `read`, `write`, `release`, `interfaces`, `mcp`, `--help` and `--version`; redirects and pipes work; the terminal does not wait | command line (Windows) | `console.rs`; the command tests on Windows CI; by hand |
| An error before the page exists, a panic, and an address nothing can open, in a message box and the log | Windows | `dialog.rs`; by hand |
| Warning before a write or release that would not act | point details | `ui/19-priorities` |
| Problems across the devices read: faults, alarms, overrides, out of service, object lists incomplete or not read; read all devices | *Site problems* | `ui/20-site`, `ui/53-object-list-scan` |
| Search across the site | navigation pane | `ui/20-site` |
| Stop a running search or reading | status bar | `ui/26-stop` |
| Watch list: points across devices with live values | *Watch list* | `ui/20-site` |
| Change a device's ID, after the unlock, logged, with the search following | device details | `ui/21-tools`, the field checklist for a device that allows it |
| Warm and cold start, stop communication or only its sending, resume it, with password, logged | device details, *Device commands* | `ui/22-commands`, the field checklist |
| Acknowledge an alarm | device details, *Active alarms* | the field checklist (the simulators report no alarms) |
| Schedule and calendar in words; a day of the week changed after the unlock, logged | point details of such an object | `ui/22-commands`, `tests/schedule.rs`, `schedule.rs`, the field checklist |
| Ask the network who has an object of a name (Who-Has) | search, *Ask the network …* | `ui/22-commands` |
| Alarm messages from devices (event notifications), and GetAlarmSummary for older devices | *Site problems*, device details | `alarms.rs` (test), the field checklist |
| Device behind a router by network and MAC | *Device by IP …* | `ui/21-tools` (input), `locate.rs`; the field checklist for the real thing |
| Properties with data type, updated every 10 s, changes marked | point details, *Technical details* | `ui/21-tools` |
| Change any property with a plain value, logged; the device decides | technical details, after the unlock | `ui/21-tools`, `ui/22-commands`, `storage.rs` |
| The priority that wins on each point | table of a device, *Read priorities* | `ui/21-tools` |
| Values reported unasked (unconfirmed COV) count as live | point details | `watch.rs` |
| Several sites kept, opened again, named, removed, saved to and loaded from a file | the site field in the navigation pane (known sites, *All sites …*); a site without a name: *All sites …* opens its name field | `ui/21-tools`, `site.rs`, `site_file.rs` (the file checked) |
| Android app with the same UI | phone | not automated (concept section 9) |

## 4. Scope

### Version 1

- BACnet/IP (UDP, Annex J) over IPv4
- Find devices: Who-Is/I-Am, also with range, local, directed to an IP, and via BBMD (foreign
  device)
- Devices behind BACnet routers: discover networks (Who-Is-Router-To-Network), address devices by
  network number and MAC
- Read: object list, object properties (name, description, present value, units, status flags,
  …), ReadProperty and ReadPropertyMultiple, with segmentation
- Plain-word diagnosis (section 7)
- Write: WriteProperty with priority, relinquish, show the priority array (section 6)
- UI in English, German, French, Italian and Spanish, the system's language by default; French,
  Italian and Spanish enter the menu after a review ([concept-languages.md](concept-languages.md));
  point list export as CSV
- Windows and Linux, **without administrator rights** (section 7.4)
- BACnet MS/TP directly over a USB RS-485 adapter, as its own connection type, not on Android
  ([concept-mstp.md](concept-mstp.md))

### Later (in this order, section 12)

Built since: recording (polled or COV, chart, CSV), the Android app, COV live values, sites kept
and compared with a reference, trend logs, alarms and events, and Excel files beside the CSV
([concept-excel.md](concept-excel.md)). Nothing of this list is open.

### Later or never

- Raspberry Pi: not a target
- BACnet/IPv6, BACnet Ethernet: not planned
- BACnet/SC: built ([concept-sc.md](concept-sc.md))
- Acting as a BACnet server: only the minimum (a device object for devices that ask back)

### Approved and built (1 December 2026)

- AI access: bacnetio's reading functions as an MCP server for AI programs, read only, off by
  default ([concept-ai.md](concept-ai.md)): built; the hand test with an AI program is open
- The AI proposes a write or a release, the person confirms it in BACnetIO
  ([concept-ai-write.md](concept-ai-write.md)): approved on 6 December 2026, built
- What the AI does, visible in the activity: a column *Source*, tool calls as head rows, *Only AI*,
  what the AI reads taken into the page ([concept-ai-activity.md](concept-ai-activity.md)): decided
  on 15 December 2026, built
- Plugins as a package (a ZIP with a manifest) beside the single HTML file
  ([concept-plugin-package.md](concept-plugin-package.md)): built

- Filtering the device list, the result of the last search, a column *Network*
  ([concept-device-list.md](concept-device-list.md)): decided on 18 December 2026, built

## 5. Stack (open)

### 5.1 Requirements that drive the choice

- One codebase for Windows, Linux and Android
- Single file, no installation on the desktop
- Usable from a phone on the same network (laptop on the plant network, phone in hand)
- Raw UDP sockets with control over binding and broadcast
- Easy to test the protocol without a network

### 5.2 Core language

| Option | For | Against |
| --- | --- | --- |
| **Rust** (chosen 2026-11-01) | single static binary, cross-compiles to Windows/Android, fine-grained socket control, strong typing for a binary protocol | slower to write than Go/C# |
| Go | very easy cross-compile, simple concurrency | Android only via gomobile, weaker typing for protocol enums |
| C# / .NET | YABE lives here, good tooling | larger runtime, Android via MAUI is heavy |

### 5.3 UI technology

| Option | For | Against |
| --- | --- | --- |
| **Local web server + web UI** (chosen 2026-11-01) | same UI on desktop, from any phone, and in an Android WebView | needs a browser tab on desktop (removed by the app window, [concept-app-window.md](concept-app-window.md)) |
| Tauri 2 | native window on desktop, also Android | Linux needs WebKitGTK, no access from a phone |
| egui (native Rust UI) | one binary, no web stack | looks technical, poor on phones, no remote access |
| Flutter | great mobile UI | second language (Dart) plus FFI to the core |

The web UI can still be wrapped in a native window later if a desktop window is wanted; that does
not change the core.

### 5.4 Frontend

Open, to be decided with the UI concept before M2. Plain JavaScript modules without a build step
keep tooling minimal but make a consistent simple UI harder as it grows. Candidates: plain JS again, Preact + htm (no build step, components), Svelte (build
step, very little code). Criterion: which one makes a simple, consistent UI easiest to keep simple.

### 5.5 Protocol library

**rusty-bacnet** (github.com/jscott3201/rusty-bacnet, MIT, version 0.15, active) is a large crate
family: `bacnet-encoding`, `bacnet-services`, `bacnet-types`, `bacnet-bip-core` (sans-IO BACnet/IP,
BBMD), `bacnet-client` (TSM, segmentation, discovery), even an MS/TP core.

| | own encoding | rusty-bacnet |
| --- | --- | --- |
| time to discovery | weeks | days |
| control over fallbacks and error cases | full | through their API |
| risk | own bugs, but testable | pre-1.0, fast changes, essentially one maintainer |

Proposal: in M0, test rusty-bacnet for a day against captures and `bacserv` (section 11). If it
holds up, use its encoding crates with a pinned version and write transactions, fallbacks and
diagnosis ourselves, because that is what makes bacnetio better than YABE. Otherwise write the
encoding ourselves.

**M0 result (2026-11-01, local spike, rusty-bacnet 0.15.0):**

- Client and its own simulated server (`bacnet-server`) talk over real UDP on Linux: directed
  Who-Is/I-Am, ReadProperty, wildcard probe (Device 4194303) for the firewall-friendly sweep
  (section 7.4) all work.
- Segmentation works: an object list of 10,001 entries (50 KB) arrives whole in about 7 ms.
  Without server segmentation the device answers abort "segmentation not supported"; reading
  index 0 and element by element then works, so the fallback in section 6 is possible.
- The transport already handles the per-OS socket rules from section 7 (Linux broadcast
  listeners, Windows `SO_EXCLUSIVEADDRUSE`, port sharing by address), with design notes and tests.
- The client covers far more than the encoding: TSM, segmentation, routed devices (DNET/DADR),
  COV renewal, ReadRange, write priority. Using `bacnet-client` as a whole is realistic.
- **Android build fails** in `bacnet-transport` (`ipi6_ifindex` is `i32` on Android, `u32`
  expected). A one-line cast fixes it; everything then compiles for `aarch64-linux-android`.
  Needs an upstream fix or a `[patch]` until then.
- Loopback quirk: a server bound to `0.0.0.0` answers from `127.0.0.1`, so tests on one host use
  one IP with different ports.
- Windows: not built here (no MinGW). Windows builds run in GitHub Actions (MSVC).

Still open for M0: a real site, and the user's Windows laptop without admin rights (section 7.4).

**M1 status (2026-11-01):** `bacnetio scan` (Who-Is, direct sweep, diagnosis) and `bacnetio read`
(object list with entry-by-entry fallback, ReadPropertyMultiple with shrinking batches and
single-read fallback, CSV export) and `--bbmd` (foreign device registration, refusal and silence
reported in words) work against simulated devices. Not yet: Who-Is-Router-To-Network (a list of
networks; routed devices already appear through the global Who-Is), field test. The ReadPropertyMultiple fallback has no automated test,
because the simulated server always supports it.

**M2 backend status (2026-11-01):** `bacnetio` without a command serves the JSON API from
[api.md](api.md) on 127.0.0.1:8081 and opens the browser: adapters, scan with progress (polling,
no server-sent events yet), points, CSV, one object with priority array, write, release, held
values and a write log. The UI goes into `web/` and is served by bacnetio itself; there is
deliberately no CORS, because any web page could otherwise write to the plant through the API.
The held values are derived from the write log, not kept separately. Writing is tested against a
simulated analog output (priority 8, release to relinquish default).

**Status 2026-11-01, later:** web UI built from the prototype (English and German), routers
listed via Who-Is-Router-To-Network during the Who-Is wait, recording of chosen points (polled,
kept in memory, one chart per point, CSV with local times). Recording moved into version 1
because the user asked for it. Notes from the core are enums with codes, so the UI translates them.

**Status 2026-11-01, evening:** Android app (foreground service + WebView, multicast lock,
bacnet-transport patched at build time only), write log on disk (`writes.jsonl`, held values
survive restarts), device list CSV, point search, live object value, German texts for notes and
known errors. Tests: unit, loopback integration (scan, read, write, BBMD, routers, recording,
ReadPropertyMultiple fallback via a rejecting proxy), API without network, UI logic under
`node --test`. Still untested: Windows, a real site, a phone, reading devices behind a real router.

**Status 2026-11-01, end of the day:** also trend logs read from devices (ReadRange via the
library's log reader), references per device to compare with later (JSON files in the data
folder instead of SQLite: one file per device is all that is needed so far), device details and
setting the device clock, writing objects without priority array, CLI `write`/`release`, scan by
device ID range, opening a device by address, recording backup, held values releasable after a
restart (the write log keeps each device's address). Not built then: Who-Has search, a packet
console, alarms (GetEventInformation), devices behind routers for trend logs. Built since: Who-Has
and active alarms with acknowledging; instead of a packet console, the capture for Wireshark
(concept-toolbox.md part 3).

Revised proposal: use `bacnet-client` and `bacnet-transport` (pinned), build discovery strategy,
fallbacks, throttling and diagnosis on top. Keep rusty-bacnet types out of the UI-facing API, so
a swap stays possible.

### 5.6 Layers

```text
 shells     Windows · Linux · Android app
 app        HTTP server, REST + server-sent events, embedded UI
 browser    discovery, reading, fallbacks, throttling, diagnosis, export
 net        UDP sockets, adapter selection, BBMD registration (per platform)
 protocol   BVLC / NPDU / APDU encoding, services, transactions, segmentation — no I/O
```

`protocol` knows no sockets, no async runtime and no clock: it gets bytes and "now is t" and
returns bytes and events (sans-IO), so it is fully testable with captures and simulated time. Only
`net` touches sockets. `browser` holds the tool's logic and knows nothing about HTTP. Dependencies
point down only. One crate with modules at first; split only when a part is needed elsewhere.

## 6. Protocol

| Part | Content | Note |
| --- | --- | --- |
| BVLC (Annex J) | Original-Unicast/-Broadcast, Forwarded-NPDU, Register-Foreign-Device, Distribute-Broadcast-To-Network, Result, Read-BDT/-FDT | In a Forwarded-NPDU the real sender is the address **inside** the packet, not the UDP sender (the BBMD). Replies go to the real sender. |
| NPDU (clause 6) | DNET/DADR, SNET/SADR, hop count, network messages | Who-Is-Router-To-Network, I-Am-Router-To-Network, Reject-Message-To-Network |
| APDU | confirmed/unconfirmed request, simple/complex ACK, segment ACK, error, reject, abort | error/reject/abort reasons in words |
| Services v1 | Who-Is, I-Am, Who-Has, I-Have, ReadProperty, ReadPropertyMultiple | |
| Services later | WriteProperty, SubscribeCOV, COV notification, ReadRange, GetEventInformation | |
| Segmentation | receive segmented replies with window; sending not needed yet | respect max APDU and segmentation from I-Am |
| Transactions | invoke IDs per device, timeout, retries | longer timeouts for MS/TP behind routers |

**Principles for reading:**

- **Gentle:** few parallel requests per device and per routed network. Small controllers and MS/TP
  devices choke on floods. Slower but complete beats fast and broken.
- **Fall back, don't abort:** object list whole first; on error or "segmentation not supported",
  read index 0 (length), then element by element. ReadPropertyMultiple first; on reject/error, single
  ReadProperty. What a device can't do is remembered for that device.
- **Writing is deliberate.** A wrong value in a running plant does real damage. Writing must be
  unlocked per session, shows the priority array before and after, and every write is logged.
  Before leaving, bacnetio lists every value it wrote and has not relinquished yet.

## 7. Network

### 7.1 Ports and sockets

Many devices send I-Am as a broadcast to port 47808, even if the Who-Is came from another port.
Not listening on 47808 means missing them. But 47808 may be taken by another BACnet program.

Proposal (verify in M0):

- Socket A on 47808 with address reuse (SO_REUSEADDR, plus SO_REUSEPORT on Linux) to receive
  broadcasts. If that fails: say "port 47808 is used by …" where the program can be found.
- If the port is exclusive, use socket A for requests too. If shared, use a separate port (e.g.
  47809) for requests, because confirmed replies go to the sender port.
- Port configurable under *Advanced* (some sites use 47809+ for separate BACnet networks).

### 7.2 Adapter selection

Picked automatically, changeable in one click (section 3.2). Broadcasts go to the directed
broadcast address of the chosen network (e.g. 192.168.10.255), not 255.255.255.255, which leaves
through only one adapter when there are several.

| Platform | Behaviour |
| --- | --- |
| Windows | binding to the adapter IP still receives broadcasts. Firewall prompts on first start; diagnosis checks whether incoming UDP arrives and otherwise shows how to allow it |
| Linux | binding to a specific IP receives **no** broadcasts. Bind to 0.0.0.0 and assign packets to the chosen network by source address |
| Android | section 9 |

### 7.3 Other subnets

- **Foreign device:** register with the BBMD with a TTL, renew in time; Who-Is goes as
  Distribute-Broadcast-To-Network to the BBMD; a NAK is shown in words.
- **Directed:** Who-Is as unicast to an IP or IP range, for networks without a BBMD.
- **Read BDT/FDT:** shows which BBMDs exist and who is registered.

### 7.4 Without administrator rights

YABE finds no devices on the user's Windows laptop unless run as administrator. Most likely cause:
without admin rights nobody can allow the firewall prompt, so Windows drops incoming UDP that does
not answer something we sent. bacnetio must work without admin rights and without a firewall rule.

The Windows firewall lets through UDP replies from an address and port we sent to, and (by
default) unicast replies to our own broadcasts for a few seconds. Broadcast I-Am answers are
dropped. Proposal (verify on the user's laptop in M0):

1. Try the normal way: Who-Is broadcast, listen.
2. If no I-Am arrives, or in addition: **unicast sweep** of the chosen subnet with
   ReadProperty(Device 4194303, Object_Identifier). 4194303 is the wildcard every device must
   accept. The reply comes from the IP and port we asked, so the firewall lets it through.
3. Behind routers: requests go to the router's IP, replies come from it, also let through.
4. With a BBMD: register as foreign device; everything arrives from the BBMD we talk to.
5. The diagnosis says what happened: "Broadcast answers are blocked by the firewall; found 12
   devices by asking each address directly."

## 8. Diagnosis

Shown where the problem happens (principle 5), not in a separate area.

| Observation | Message (roughly) |
| --- | --- |
| bind on 47808 fails | "Port 47808 is used by X. Close the other BACnet program or …" |
| own Who-Is broadcast not seen as echo | "Broadcast does not arrive: wrong adapter or firewall." |
| I-Am from outside the chosen network | "Answers from 10.1.2.0/24: that network is on another adapter, or the mask is wrong." |
| no answer, but other BACnet traffic seen | "There is BACnet here, but nobody answers Who-Is: check range, port or BBMD." |
| no BACnet traffic at all | "No BACnet traffic on this network. Check cable, VLAN, port." |
| same device instance from two addresses | "Device ID 1001 appears twice: 192.168.1.20 and network 5 / MAC 12." |
| same network number from two routers | "Network 5 is behind 2 routers: the network number is probably used twice." |
| router reports network unreachable | "Network 7 behind router 192.168.1.5 unreachable (MS/TP trunk?)." |
| error / reject / abort | class and code in words with a hint, not as a number |

A packet console (live, decoded, click a packet to see every field) is not built; the request log
per device (concept-explorer section 2, point 5) says what was asked and what came back, and
bacnetio's own traffic is captured for Wireshark under *Settings* (concept-toolbox.md part 3).

## 9. Android

The Android app is a Kotlin app that ships bacnetio (Rust, `aarch64-linux-android`)
as `libbacnetio.so`, runs it as a separate process in a foreground service, and shows the web UI
in a WebView on `127.0.0.1`. A crash of the core does not take the app down.

The Kotlin side additionally has to:

1. **Hold a MulticastLock** while searching. Without it Wi-Fi drops broadcasts and no I-Am arrives.
   The lock is device-wide, so it covers the Rust process too.
2. **Pick the network (Ethernet via USB-C):** Android routes traffic over Wi-Fi or mobile data by
   default, not over an Ethernet without internet. `Network.bindSocket` only works in-process.
   *Open (M4):* is binding to the Ethernet adapter's IP in the Rust process enough? If not, Kotlin
   opens the UDP socket via `Network.bindSocket` and passes the file descriptor over a local socket
   (SCM_RIGHTS).
3. **Static IP:** building networks often have no DHCP, and many phones offer no static IP for
   Ethernet. *Open (M4):* check on the actual phone; otherwise Wi-Fi via an access point in the
   building network.

Port 47808 is above 1024, no root needed.

## 10. Data and reuse

Version 1 stores no site: found devices and read values live in memory and can be exported.
Settings (adapter, port, BBMD, language) live in a file in the data directory. Saving and comparing
sites comes later (SQLite).

Patterns: server with embedded UI, command line flags
(`--lan`, `--token`, `--no-browser`, `--data-dir`), CSV export, light/dark theme, the Android shell.
Default web port not 8080, so bacnetio can run beside other local web tools.

## 11. Testing

1. **Captures as test cases:** Wireshark captures from real sites, split into packets. Each case:
   bytes → expected decoding, and back. Every field problem (abort, odd device) becomes a capture
   and a test case.
2. **Logic without a network:** since `protocol` and `browser` have no I/O, discovery and fallbacks
   run against a simulated device with simulated time (timeouts without waiting).
3. **Real counterpart:** `bacserv` from bacnet-stack as a test device (separate program, no license
   issue), plus a routed setup with two instances in Docker networks for routing and BBMD.
4. **Field test** before each milestone in at least one real site, side by side with YABE.
5. **Usability test** before M3: a first-time user, no help, acceptance test from section 3.1.

## 12. Milestones

| | Goal | Done when |
| --- | --- | --- |
| M0 | decide protocol library (5.5) and sockets (7.1) | rusty-bacnet evaluated; Who-Is/I-Am as CLI on Linux and Windows, also with port taken |
| M1 | CLI: find and read | `bacnetio scan` lists devices (local, directed, BBMD, behind routers); `bacnetio read <device>` reads object list and values with fallbacks and segmentation; diagnosis as text |
| M2 | UI concept, then web UI | clickable mockups agreed; flow from section 3.2; CSV export; write with unlock, priority, relinquish, log; Windows/Linux builds |
| M3 | field-ready | field and usability tests passed; first public release |
| M4 | Android | app as in section 9, open points solved |
| M5 | record, COV | record chosen points (poll/COV), chart, CSV; live values |
| M6 | save sites, trends | SQLite, compare two snapshots, Excel export, ReadRange |

## 13. Answers and open questions

Answered 2026-11-01:

- YABE finds no devices without administrator rights → section 7.4.
- Tests on real sites and on a certified BACnet DDC controller are possible.
- All kinds of vendors in the field; MS/TP trunks behind routers are common.
- No Raspberry Pi.
- Writing in version 1.

Open:

1. A Wireshark capture of YABE finding nothing (and one of a working discovery) as first test cases.
2. Android: which phone, is there an Ethernet adapter? Is Wi-Fi in the building network realistic?
3. ~~Recording values: needed in version 1, or right after?~~ In version 1 (built).
4. **Slow devices: better search, object list scan, timeouts (in progress, the maintainer,
   2026-11-26).**
   Found in the field: devices answer the search, but reading their object list times out. Most
   likely a slow bus whose answer comes after the fixed timeout (then 2 s, and 3 s for MS/TP, whose default is now 5 s with 2 retries;
   rusty-bacnet has one timeout per client). The screenshot
   (`docs/field/2026-11-26-mstp-9600-object-lists.png`): bacnetio as station 0 directly on an MS/TP
   trunk at 9600 baud (COM6), 20 WRF06/07 room controllers found; 3 read completely (118 objects),
   2 stopped part way (97 and 93 of 118), 15 "not read" and marked offline although they answered
   the search (counted again on 2026-11-29; the problems badge shows 15). So a device that answered must not be shown offline after a timeout, and a read
   that stopped must go on where it stopped. To do, in this order:
   - **Timeouts and retries settable (built):** APDU timeout and retries in the settings, and per device
     (kept with it), defaults as today. Later adaptive: from the time the device took for its first
     answers, e.g. three times that, never below the default. Needs a timeout per request in
     rusty-bacnet, or a way around it; check first.
   - **Object list scan of its own (built):** a command per device, with progress, a pause between requests
     for slow buses, cancel, and resume at the last index after a timeout instead of starting again.
     Start small on routed MS/TP devices (index 0, then entry by entry, small APDU), as the fallback
     already does, but without first waiting for the large request to fail.
   - **Narrow the search (built):** a range of device instances (Who-Is with limits), one network number
     (DNET) only, one IP or router; and the search without reading object lists, which are read when a
     device is opened. Since then a list of networks, and the lists off by default
     ([concept-search-stages.md](concept-search-stages.md)).
   - **Say why (built):** the request log shows how long each request waited, and a device that
     answers Who-Is but not ReadProperty gets a hint: longer timeout, smaller requests.
   - **Send one request by hand (built):** a single ReadProperty (one property of one object, such as the
     object name) to a device from its details, with the answer or the error and the time it took,
     to tell a device that does not answer from one that does not take ReadPropertyMultiple. Asked
     for in `docs/field/2026-11-26-mstp-net36-devices-18-19.md` (devices 18 and 19 behind a DDC in
     network 36: I-Am arrives, every directed request fails).
   - Then a line in `field-test.md`: the two devices read completely with a longer timeout.

   **Decisions (the maintainer, 2026-11-28 and 2026-11-29):**
   - *Timeouts (built):* without a value of its own everything stays as before: the client's
     timeout and retries, per answer part. bacnetio's own wait around a request applies only when a
     timeout or retries are set, in the search settings (sent with every search: IP, MS/TP, SC,
     *Device by IP address*) or for the device. A set timeout counts for the whole answer, not per
     segment; the setting says so. Limits 0.5–60 s and 0–5 retries, checked at the server. Retries
     alone keep the client's wait per part and repeat the whole request, so "0 retries" without a
     timeout means "as before". A device with a longer timeout makes the client wait that long per
     part for every device: rusty-bacnet has one timeout per client. Kept on purpose: cutting the
     other devices at their default for the whole answer would break long segmented answers that
     work today. A timeout per request in rusty-bacnet is not built here; it becomes an issue there
     (text in the report of the task `settable-timeouts`), opened by the maintainer.
   - *Narrowed search (built):* a search narrowed to one network, one IP, one router or a device ID range adds to the
     remembered site: devices found are updated, the others stay and stay reachable; they are asked
     again right after the search so their own limits from I-Am return. "Only this router": the
     library cannot send Who-Is through one router alone, so it goes to each network of the router
     (DNET) and only answers through that router are listed; other routers to the same networks see
     it too. Accepted.
   - *Send one ReadProperty (built):* it only reads, so it needs no unlock and makes no journal
     entry; it goes into the device's request log (which starts again at the device's next read),
     uses the device's timeout and retries, and answers 200 also when the device refuses or stays
     silent.
   - *Object list scan (built):* *Object list* in the device's details, with a pause between
     requests of 0 to 10 s (default 0) for a slow bus. A stop or a timeout keeps the entries read,
     and the next scan, reading or search goes on after the last one instead of starting again. A
     complete list is read again from the start, but stays the device's list until the new one is
     complete. On MS/TP (bacnetio on the trunk) and behind a router at a one-octet MAC (an MS/TP
     station) a list read in parts is read entry by entry; since the field test of 15 December 2026
     the whole list is asked for first where it can come (concept-search-stages.md section 9). A device
     that answered the search is never offline for its list: it shows the entries read (97 / 118)
     or "not read", and keeps the partial list. A list scan, a reading of the same device and a new
     search exclude each other. A reading takes a list that is already complete (from the search
     or a scan) and reads only the values, every time; a partial one it reads on from its last
     entry, and a stopped reading keeps the entries it added. The whole list is asked for again
     only by *Read object list again*, without a setting (maintainer, 2026-11-29). A site opened
     from memory keeps the number of entries, not the list, and says so until the list is read; its
     first reading or *Read object list* asks the device for the list.
   - *Read object lists … (built):* the lists of all devices, or of the selected ones, in the
     background after the search ([concept-search-stages.md](concept-search-stages.md) section
     2.2). A run excludes a new search and a reading of its devices the same way; a list already
     scanned on its own is skipped.
   - *Device ID range:* adds to the site like the other narrowings, instead of replacing the list
     (built). It says above the list what it asked and that the list is added to (note
     `search_adds`), and an empty answer names the range (`no_answer_in_id_range`).
   - *Command line (built):* `bacnetio scan` gets the same narrowing: `--network` (since then a list),
     `--address` and `--range`, checked by the same function as the server; `--no-sweep` and `--subnet` are refused
     with a network or address. `scan` never reads object lists, so it needs no option for that.
   - *Say why (built):* the hint stands in the device's details and in Site problems, for a device
     found by Who-Is whose object list got no answer at all (`objects.silent` of the API, set from
     the error itself, not from its text). A list that stopped part way has none, and neither has a
     device only found by asking its address. The request log times every request, also one without
     an answer, and says why the limits were not read.
   - *Tests:* browser tests of several worktrees at once use the same simulator ports and disturb
     each other; tasks with browser tests run one after another.

## 14. Current proposals

All open; each can be overturned with a better reason.

| # | Proposal | Reason |
| --- | --- | --- |
| 1 | Build from the standard, don't decompile | open standard; licenses (GPL, commercial) |
| 2 | Simple-first UI, one thing per screen (section 3) | a plant tool that shows too much at once overwhelms |
| 3 | Rust core, local web UI (**chosen**) | one codebase for desktop, phone and Android |
| 4 | Sans-IO protocol core | testable with captures and simulated time |
| 5 | Android as a Kotlin shell around the Rust core, no Tauri | Kotlin code needed anyway; proven setup |
| 6 | Routing (devices behind routers) in version 1 | otherwise most field devices are missing |
| 7 | Write in version 1, unlocked per session and logged | needed for commissioning; avoid accidental damage |
| 8 | English everywhere, German as UI translation | code, docs, commits, GitHub, CLI and UI default in English |
