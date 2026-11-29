# Concept: the search finds what is there, then stops

Status: **approved** on 29 November 2026 with the recommendations of section 8, branch
`search-stages`. Builds on the narrowed search (`guardian/narrow-search`) and the object list scan
per device (`object-list-scan`) of docs/concept.md section 13 item 4, both merged (#87). Steps 1
and 2 of section 6 are built (`search-default`, `read-all-lists`).

## 1. Why

The maintainer: "Versucht der von allen Geräten gleich die Werte zu lesen? … Das macht keinen Sinn
bei grossen Anlagen. Das sollte zuerst mal die Anlage scannen, was gibt es. Fertig." And: "das muss
auch gleich filterbar sein, wenn ich nur Netz 166 scannen will".

A search today has four phases (`src/scan/mod.rs`):

1. Who-Is to everyone, and Who-Is-Router-To-Network at the same time, about 3 s.
2. The sweep: every address of the subnet asked directly, 254 for a /24.
3. Details: the name, vendor and model of each device, 8 devices at a time.
4. Object lists: the list of every device, 8 devices at a time.

The search never reads values; they are read when a device is opened. The wait comes from
phase 4. A list of several hundred entries, read entry by entry over MS/TP or through a router,
takes minutes for each device. On a large site the search is "running" long after every device is
known. In the field (MS/TP at 9600 baud, 20 devices), the lists that timed out marked 15 devices
offline although they had answered.

The narrowed search being built on `slow-devices` already brings:

- one network number (DNET),
- one IP or one router,
- a switch *Read the object lists during the search*.

The switch is **on** by default, so the default search still waits for every list.

## 2. Proposal

### 2.1 The search: devices only, by default

- The switch *Read the object lists during the search* is **off** by default. The search ends after
  phases 1 to 3: devices, names, vendors, models, networks and routers. It stops there and says so.
- The switch stays in the search settings for whoever wants everything in one go. It is remembered
  in the browser as today.
- A device whose list was not read shows *not read* in the column *Objects* (the text `dev.objectsOnOpen`
  of the narrowed search). It is **not** shown offline: offline only means the device did not
  answer.

### 2.2 Object lists: a second step, started by the user

Above the device list, next to the search:

```
[ Search again ]  [ Read object lists ▾ ]
                    ├ of all devices (20)
                    └ of the selected devices (3)
```

- *Read object lists* reads the lists of all devices, or of the selected ones (the selection of
  concept-design-2.md section 3.1; until that is built, all devices or the open device only: the
  menu says *Of the chosen device: NAME*, see section 6).
- It runs in the background. The status bar shows *Object lists 7 of 20*; the column *Objects* of
  each device counts up (`37 / 118`).
- It uses the object list scan per device of the task `object-list-scan` for each device: the
  pause between requests, the small start on MS/TP, and resume after a timeout.
- Parallel: as the search today, 8 devices at a time over BACnet/IP, and one at a time on an MS/TP
  trunk or behind the same MS/TP router, because a slow bus gets slower with every extra request.
- *Stop* ends it after the requests in flight. What was read stays; the next start goes on where
  each list stopped.
- Opening a device whose list is not read reads its list first, as the narrowed search already
  does.
- The lists read are kept with the site, as now.

### 2.3 Narrow by network: several networks at once

The narrowed search takes one network number. On a large site one wants "166" or "166, 170–175".

- The field *Only network number* becomes *Only networks*. It takes numbers and ranges separated
  by commas: `166`, `166, 170-175`. Valid networks are 1 to 65534. A list of up to 64 numbers is
  accepted; a longer one is refused at the server.
- One Who-Is goes to each network (DNET), one after another. Only devices on those networks
  answer.
- As decided for the narrowed search, the result adds to the remembered site.
- The command line gets the same: `bacnetio scan --network 166,170-175` (the narrowed search plans
  `--network` with one number; it takes the list).

### 2.4 Not now: values of the whole site

Reading the values of every device in one run is not built. If a site-wide overview is wanted
later (faults, overrides, out of service across every device, or a point list or EDE export of
the whole site), it gets its own concept. Each of those needs something different: states only,
or names and units of every object.

## 3. Writing to plants

Nothing is written. The search and the reading of object lists only read.

## 4. Functions and where they live on

| Function | Today | After | Test |
|---|---|---|---|
| Search for devices | phases 1–4 | phases 1–3 by default | Rust: a search ends without lists; UI: the column shows *not read* |
| Object lists during the search | always (switch on) | switch, off by default | UI: switch on reads them in the search, as before |
| Read the object lists of all devices | only in the search | *Read object lists → of all devices* | Rust: all lists read, MS/TP one at a time; UI: progress, stop |
| Read the object lists of chosen devices | — | *→ of the selected devices* | UI: only those devices |
| Resume after a stop or timeout | per device (`object-list-scan`) | also for the run over all devices | Rust: stop, start, it goes on at the index |
| A list not read is not offline | marked offline | *not read* | UI: problems page has no offline row for it |
| Narrow to a network | one number | numbers and ranges | Rust: two networks, only their devices; server refuses 0, 65535 and over 64 |
| `bacnetio scan` narrowed by network | one number (planned) | a list | Rust: parse `166,170-175` |

docs/concept.md section 3.3 gets these rows when they are built.

## 5. Compatibility

- API: `POST /api/scan` keeps `object_lists`; leaving it out now means `false`. This is a behaviour
  change, and it goes in CHANGELOG under *Changed*. Before this change the narrowed search was not
  released, so no stored setting comes from an old version. A stored `true` that only stems from
  the earlier default (the maintainer's test browsers) must not keep the old default: only a switch
  the user turned on counts.
- `network` (one number) stays accepted. `networks` (a list of numbers) is new; a request with
  both is refused.
- A new route for the run over all devices goes in docs/api.md (`tests/docs.rs` checks it).
- Sites saved with lists keep them.

## 6. Order of building

After the tasks of section 13 item 4 on `slow-devices` are merged:

1. **search-default (built):** the switch off by default, *not read* instead of offline, the networks
   list (server, UI, command line).
2. **read-all-lists (built):** *Read object lists* over all or the selected devices, with progress, stop
   and resume, on top of the object list scan per device. Until the selection of concept-design-2.md
   exists, the second choice is *Of the chosen device* (the one whose details are shown). The
   command sits in the bar above the device list, as *Read object lists …* beside *Export …*; the
   status bar says *Object lists 7 of 20*. Lists already complete count as read and are not asked
   for again; a list already being read on its own is skipped and counted as skipped. The pause
   between requests is set in the menu, shared with *Object list* in the device details.

## 7. Calls made in the conversation (the maintainer: "mach nach deinen Empfehlungen")

- The search finds devices only by default; the lists are a second step.
- The switch stays for everyone who wants one run.
- Several networks and ranges in the network field.
- Values of the whole site: not now, a concept of its own if wanted.

## 8. Open

Nothing open for the maintainer. The two points left to the builder are decided (section 6): the
command sits in the bar above the device list, and the status bar says *Object lists 7 of 20*.

Left for later: *Stop* of a whole run does not yet say *Stopping …* while the requests in flight
end; the stop of one device's list does.
