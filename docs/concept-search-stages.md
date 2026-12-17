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
  concept-design-2.md section 2.2, built: the menu says *Of the selected devices (N)*).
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
   and resume, on top of the object list scan per device. The second choice is
   *Of the selected devices (N)*, the devices chosen in the list as in a file manager. The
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

## 9. Reading order after the field test of 15 December 2026

Status: **built** on branch `guardian/read-strategy`. Field test with bacnetio 0.7.0 and two
controllers of one vendor: device A with 14 objects, max APDU 480 and segmentation *both*; device B
with 1246 objects and no ReadPropertyMultiple.

### 9.1 What the field showed

| | Seen | Cause |
|---|---|---|
| a | Reading A over BACnet/IP took 17.7 s: ReadPropertyMultiple for 14 and for 8 objects each ran into the timeout (8.1 s), 4 objects then came in 27 to 43 ms | a device that segments got 16 objects per request; its segmented answer never came |
| b | Over MS/TP the list of A was read entry by entry, and the device was given up at the first timeout (entry 2 of 14); the whole list in one read came in 4.3 s. B's 1246 entries one by one take hours | MS/TP asked small from the start; one unanswered entry ended the list and the reading |
| c | On B 38 of 200 requests failed for certain: Units of binary value, multi-state value, schedule and file objects, Present_Value of file objects | every object was asked for the same five properties |
| d | The interface counted 13 and 1245 objects, the command line and another tool 14 and 1246 | the interface left out the device object |
| e | Requests to B took 1.5 to 20 s | |

### 9.2 What changes

- **Requests that fit in one answer, also on a device that segments** (`limits.rs`). The objects
  per ReadPropertyMultiple come from the device's max APDU and an estimate of each object's answer
  from the properties asked of it (texts 40 octets, state texts 160, numbers and flags 6, plus the
  frame around each result), at most 16. A 480-octet device gets 3 analog objects per request
  (the field: 4 came, 8 did not); 1476 octets give 10. The same holds for the entries of an object
  list read in parts: 38 at 480 octets, at most 100.
- **The size that worked is remembered.** When a request gets no answer it is halved. Once
  smaller requests got every object of the failed one, half its size is kept per device for the
  connection (`Client::request_size` and `remember_request_size`, rules in `request_size.rs`), and
  the next reading starts there instead of waiting for the same timeouts. An object that gets no
  answer even alone was the cause, so no size is booked for it. The size grows again: after four
  answered requests of the remembered size in a row the next larger one is tried (not counting the
  remainder at the end of a list), but never a size that failed twice, or one above it.
- **The whole object list first, also on MS/TP**, where the device segments, or where it does not
  but the list fits in one answer. Entry by entry only when that fails: refused, aborted
  (segmentation not supported, buffer overflow) or no answer to the whole list. *Small* on MS/TP
  now only means: a list read in parts is read entry by entry, without ReadPropertyMultiple.
- **One unanswered entry does not end the device.** An entry without an answer is noted
  (`Partial::missing`) and the list goes on; at the end each missing entry is asked once more and
  put in its place. Only three entries in a row without an answer (`SILENT_IN_A_ROW`, the same
  rule as for the values) end the list as *stopped answering*; the next reading goes on at the
  first of them. Entries still missing after the second ask leave a gap: the reading goes on with
  the objects that came and says *N entries of the object list got no answer, also when asked
  again; their objects were not read.* The list stays incomplete with the reason, and the next
  scan or reading asks the missing entries again.
- **Only properties the type has** (`type_properties.rs`). Present_Value, Units and Status_Flags
  are asked only of the standard types whose clause 12 definition has them; Object_Name and
  Description of every object, as before, and a type bacnetio does not know (proprietary) is asked
  for everything. The table is transcribed by machine from the clause 12 property tables as
  bacnet-objects 0.15 states them, and a test compares the two for every type. Not compared
  against the standard's text itself, which is not in the repository.
- **One count everywhere:** the number of entries of the object list, the device object included,
  in the device list, the tree, the object list details, the command line, MCP and the exports. It
  is what other tools show. The point list lists the device's points without the device object,
  whose data are under *Device data*.

### 9.3 Waiting for answers (e)

Without a value set a request waits 2 s over BACnet/IP and BACnet/SC with one retry, and 5 s on
MS/TP with two (three tries), per answer part (first checked and left at 3 s and one retry; changed
after the field test, where devices behind a router on an MS/TP trunk answered slowly and often
only on the second or third try). The default goes by the connection: an MS/TP device behind an IP
router waits as IP does, since the client of rusty-bacnet takes one timeout for all requests of a
connection and a longer one for routed MS/TP devices alone would make every request on IP wait
longer. One unanswered request no longer ends a device: the list asks the entry again at the end,
the values give up only after three objects in a row without an answer. A slow routed device gets
its own timeout under *Waiting for answers* in its details (the manual says so).

### 9.4 Functions and where they live on

| Function | Before | After | Test |
|---|---|---|---|
| Points per ReadPropertyMultiple | 16 on a device that segments, else what fits | what fits in one answer, estimated per object and property, at most 16 | `limits.rs`, `read_strategy.rs` (`a_device_that_segments_is_asked_what_fits_in_one_answer`) |
| Smaller requests after a timeout | halved, per reading | halved, the size that worked kept for the device | `read_strategy.rs` (`the_size_that_worked_is_where_the_next_reading_starts`) |
| Object list on MS/TP | entry by entry from the start | whole first where it can come; entry by entry when that fails | `read_strategy.rs` (`on_mstp_the_list_of_a_segmenting_device_comes_in_one_piece`), `object_list_scan.rs` |
| An entry without an answer | ended the list and the reading | asked again at the end; a gap left is noted, the other objects are read | `read_strategy.rs` (`an_entry_without_an_answer_is_asked_again_at_the_end`, `an_entry_that_never_answers_does_not_end_the_device`) |
| A list that stopped part way goes on | after the last entry | after the last entry asked; missing ones asked again | `object_list_scan.rs` (`a_list_that_stopped_part_way_goes_on_at_its_last_entry`) |
| Properties asked per object | five for every object | those the type has | `type_properties.rs`, `points.rs` (`only_properties_the_type_has_are_asked`) |
| Object count | without the device object in the interface | with it, everywhere | `web/list-scan.test.js` |
