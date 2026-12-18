# Concept: filtering the device list, the result of the last search, a network column

Status: **approved** (18 December 2026, every recommendation of section 8). Being built in the order of section 7.

## 1. Why

Field test of 17 December 2026, 60 devices on BACnet/IP.

- (32) After a search narrowed to network 42 the old list of 60 stays; the note says the result adds
  to the list. One cannot see which devices this search found.
- (34) The list needs filters that combine, and a column *Network*, so that one network's devices
  show without a new search.

Today:

- The list has one field, **Search devices** (that is also its placeholder). It searches **name,
  vendor, model, device ID and address**, ignoring case; every word typed must be somewhere in
  these, as part of the text. It does not search the network number or the MAC. For a routed device
  the address is its router's, although the row shows *net 42 · MAC 12* instead. The search over the
  whole site in the navigation pane uses the same match for devices.
- A list the field empties says *No data point matches.*, the text of the point list.
- The list sorts by name, ID, address, vendor and objects. There are no filters.
- A narrowed search merges what it finds into the site (`narrowing.rs`). Which device came from
  which search is not kept.
- *Device by IP …* adds its device to the page's list and to the devices the server works on, but
  not to the finished search: `GET /api/scan`, the device list CSV and the MCP tool `devices` do not
  have it.
- The MCP tool `devices` takes no arguments and answers at most 500 devices; `truncated` says when
  there are more.

## 2. Proposal

### 2.1 What stands where

```
[Search devices______] [Filters (2)]                                  (wide screen: one row)
Show: [Only the result of the last search (12)] [All devices (60)]
3 of 60 devices (search network 42, filtered)
[Network 42 ×] [Vendor or model: PXC ×]  [Reset filters]
Device            ID      Network   Address        Vendor        Objects
AHU-01  new       #4201   42        MAC 12         Siemens PXC4  170
AHU-02            #4202   42        MAC 13         Siemens PXC4  not read
```

Phone width: the field takes its own row, *Filters* the next, the two switch buttons stand under
each other, chips wrap. A row shows *Network 42 · MAC 12* on one line. Nothing is a symbol only:
the × on a chip stands after its words, and the button is named *Remove this filter*
(`filter.remove`, existing).

### 2.2 The result of the last search

- The switch is a pair of buttons above the list, like the views of *Site problems*.
- It shows only when the last search did not find every device in the list. After a search that
  searched everything anew both sides would be the same.
- After a narrowed search it stands on *Only the result of the last search*; after any other search
  on *All devices*. A site opened from memory, or the page loaded again, starts on *All devices*.
- **found** = answered the last search. **new** = its device ID was not in this site before that
  search. The first search of a site marks nothing as new.
- The row shows the mark *new* as a chip behind the name. The mark *found* shows only under
  *All devices*, where it tells something; under the last result every row has it.
- A search that found nothing: the list says so, with a button *All devices (60)*. The note that
  explains why stays above.
- *Device by IP …* counts its device as found by the last search, so it does not disappear.
- A stopped search: what it had found by then is its result.

The count names what is shown: `12 of 60 devices (search network 42)`,
`7 of 60 devices (filtered)`, `3 of 60 devices (search network 42, filtered)`. The part about the
search names what it was narrowed to: networks, an address, an ID range. With everything shown the
line is left out; the title bar keeps *60 devices in …* as today.

### 2.3 Filters

A button **Filters** beside the search field opens a panel (a dialog like *Device by IP …*; on a
phone the whole width). The number of filters set stands in the button. Filters act at once; the
panel has *Close* and *Reset filters*. Not per column head: the heads are hidden on a phone, and
most filters have no column.

| Filter | Control | Matches |
| --- | --- | --- |
| Network | tick list of the networks in the site, with counts, and *Not routed* | the device's network number |
| Router | tick list of the routers that have devices | the address of a routed device |
| Vendor or model | one text field with suggestions | part of vendor and model, ignoring case |
| IP address or range | text: `192.168.10.20`, `192.168.10.10-192.168.10.50`, `192.168.10.0/24` | the address; for a routed device the router's |
| Device ID from / to | two numbers, one alone is enough | the ID, ends included |
| State: answers / does not answer | tick | *does not answer*: it answered Who-Is but no request (`objects.silent`), or none of its details could be read |
| State: objects read / not read | tick | read: the object list is complete; an incomplete one counts as not read |
| State: with alarm or fault | tick | a point read from it has the flag alarm or fault. Devices whose points are not read cannot match; the panel says how many there are |
| Last search: found / new | tick | section 2.2 |

A filter is offered only when it can divide the list: no *Network* or *Router* without routed
devices (and then no column *Network*), no *IP address* on MS/TP or BACnet/SC.

**How they work together.** Ticks within one filter are *or* (network 42 or 170). Different filters,
the search field and the last-search switch are *and*. Opposite ticks of one pair (read and not
read) are *or*, so they cancel out. Sorting applies to what is left and never changes it. The search
field stays as it is and gets no chip; *Reset filters* clears the filters and its text, not the
switch and not the sort.

Chips stand above the list, one per filter set, each removing its own. A list emptied by search or
filters says *No device matches the filters.* with *Reset filters*.

### 2.4 The column Network

Between *ID* and *Address*, sortable and resizable like the others; devices that are not routed
leave it empty and sort last. *Address* then shows *MAC 12* for a routed device, with the router and
the network in its tooltip as today, so the number does not stand twice.

### 2.5 What acts on the filtered list

- **Read object lists …**: *Of the shown devices (12)* comes first; *Of all devices (60)* and *Of
  the selected devices (N)* stay.
- **Export ▾** (device list CSV and Excel, Excel of the whole site, EDE of the whole site with its
  state texts): while something is hidden, the menu has the tick *Only the 12 shown devices*, on.
  Off exports everything, as today. The EDE export then reads only the devices it exports.
- **Selection**: *Of the selected devices*, *Ctrl+C* and *Copy object ID* take the chosen devices
  that are shown. A hidden device stays chosen and counts again when it shows again. *Ctrl+A*
  chooses the shown ones, as today.
- **Not filtered**: the tree in the navigation pane, *Site problems*, the watch list, the search
  over the site, *Read all devices*, and the details of the device already chosen.

### 2.6 What is kept

- In the saved site: the last search and its marks (section 3.1), because they are facts about the
  site and cannot be derived later.
- In the page only: the switch, the filters, the search text and the sort. Opening another site
  clears the filters.
- In the browser: column widths, as today; the width of *Network* joins them.

## 3. API, MCP, languages

### 3.1 The last search in the scan

`GET /api/scan`, when done, and the site file get one field more:

```json
"last_search": { "narrowed": true, "networks": [42], "address": null, "id_from": null, "id_to": null,
                 "found": [4201, 4202], "new": [4201] }
```

Lists of IDs beside the devices, not fields on each device: a device that is read again or whose
list is read in a run is replaced by a fresh view, and would lose its marks.

`POST /api/devices/locate` also puts its device into the finished search and into `found`, so that
the filter in the server knows every device the page shows. This also adds it to the CSV.

### 3.2 A new route, `GET /api/devices`

The filter exists **once, in Rust** (`src/device_filter.rs`, no HTTP in it). The page asks this
route whenever a filter, the search text or the scan changes, and shows the IDs it answers; the
server is on the same machine. `GET /api/scan` stays unfiltered, because the tree and *Site
problems* need every device.

| Parameter | Value |
| --- | --- |
| `text` | words, all must match (the search field) |
| `network` | `42,170-175`, `local` for not routed |
| `router` | router addresses, commas |
| `vendor` | part of vendor or model |
| `address` | one address, `a-b` or `a.b.c.d/n` |
| `id_from`, `id_to` | device IDs |
| `state` | `answers`, `silent`, `read`, `not_read`, `alarm`, commas |
| `search` | `found`, `new`, commas |

The answer is `{ "total": 60, "devices": [ … ] }`, the devices as in `GET /api/scan`. A value that
cannot be read is `400`, with the value in words.

`/api/devices.csv`, `/api/devices.xlsx`, `/api/site.xlsx`, `/api/site.ede.csv` and
`/api/site.ede-states.csv` take `devices=4201,4202`: only these. The page sends the IDs it shows, so
the file holds exactly what is on the screen, also after the EDE export has read the lists. Without
the parameter they answer as today. `POST /api/object-lists` already takes `devices`.

### 3.3 MCP

The tool `devices` takes the parameters of the table as arguments, with the same names and meaning
(`network`, `state` and `search` as arrays), checked by the same function. Its answer gets `total`
(all devices of the site), `last_search`, and per device `new` and `found` when true. The filters
apply before the limit of 500. Without arguments it answers every device up to that limit, as today.

### 3.4 Languages

All five get every text (`new-text` skill). The main ones:

| en | de | fr | it | es |
| --- | --- | --- | --- | --- |
| Show | Anzeigen | Afficher | Mostra | Mostrar |
| Only the result of the last search | Nur das Ergebnis der letzten Suche | Seulement le résultat de la dernière recherche | Solo il risultato dell'ultima ricerca | Solo el resultado de la última búsqueda |
| All devices | Alle Geräte | Tous les appareils | Tutti i dispositivi | Todos los dispositivos |
| new | neu | nouveau | nuovo | nuevo |
| found | gefunden | trouvé | trovato | encontrado |
| Filters | Filter | Filtres | Filtri | Filtros |
| Reset filters | Filter zurücksetzen | Réinitialiser les filtres | Azzera i filtri | Restablecer filtros |
| Network | Netz | Réseau | Rete | Red |
| Not routed | Ohne Router | Non routé | Non instradato | Sin enrutar |
| Router | Router | Routeur | Router | Router |
| Vendor or model | Hersteller oder Modell | Fabricant ou modèle | Produttore o modello | Fabricante o modelo |
| IP address or range | IP-Adresse oder Bereich | Adresse IP ou plage | Indirizzo IP o intervallo | Dirección IP o rango |
| answers / does not answer | antwortet / antwortet nicht | répond / ne répond pas | risponde / non risponde | responde / no responde |
| objects read / not read | Objekte gelesen / nicht gelesen | objets lus / non lus | oggetti letti / non letti | objetos leídos / no leídos |
| with alarm or fault | mit Alarm oder Störung | avec alarme ou défaut | con allarme o guasto | con alarma o fallo |
| {shown} of {total} devices | {shown} von {total} Geräten | {shown} appareils sur {total} | {shown} dispositivi su {total} | {shown} de {total} dispositivos |
| Of the shown devices ({n}) | Von den angezeigten Geräten ({n}) | Des appareils affichés ({n}) | Dei dispositivi mostrati ({n}) | De los dispositivos mostrados ({n}) |
| Only the {n} shown devices | Nur die {n} angezeigten Geräte | Seulement les {n} appareils affichés | Solo i {n} dispositivi mostrati | Solo los {n} dispositivos mostrados |
| No device matches the filters. | Kein Gerät passt zu den Filtern. | Aucun appareil ne correspond aux filtres. | Nessun dispositivo corrisponde ai filtri. | Ningún dispositivo coincide con los filtros. |

## 4. Writing to plants

Nothing here writes. *Read object lists* and the site EDE export send read requests as today, to
fewer devices when filtered.

## 5. Functions of the device list and where they live on

The list of `docs/concept.md` section 3.3 stays the reference; its rows change when this is built.
No mockup is drawn yet; one in `docs/mockup/device-list.html` can follow before building.

| Function today | After | Test |
| --- | --- | --- |
| Search field: name, vendor, model, ID, address | same field and match, now `text` of the filter; the site search keeps using it for devices | `src/device_filter.rs`, `tests/device_list.rs`, `ui/76-device-filters`, `ui/18-sort-filter` |
| `Ctrl+F` focuses the field | unchanged | `ui/11-keys` |
| Sort by device, ID, address, vendor, objects | unchanged, plus *Network* | `ui/18-sort-filter`, `web/device-filter.test.js` |
| Resize columns, double-click resets | unchanged, plus *Network* | `columns.js` layouts, `web/device-filter.test.js` |
| Row: name, plugin marks, ID, network and MAC or address with router tooltip, vendor and model, objects with *not read* / progress / incomplete | unchanged; the network number moves into its column | `ui/52-narrow-search`, `ui/12-workspace` |
| Choose with click, `Ctrl`, `Shift`, arrows, `Ctrl+A`, `Esc`; `Enter` opens | unchanged, on the shown rows | `ui/56-selection`, `ui/76-device-filters` |
| Context menu: open, read again, copy rows, copy object ID, device data | unchanged; copied rows get the network as a last column | `web/ui.test.js` |
| Details column: data, alarms, object list, timeouts, one ReadProperty, request log, commands, BBMD tables, clock, name, ID | unchanged | `ui/09-device`, `ui/22-commands`, `ui/24-bbmd` |
| *Open points*, *Device data* in the title bar | unchanged | `ui/29-panels` |
| *Search again* in the toolbar, where the title bar has no room for it (phone, values held) | unchanged, in the row of the search field | `ui/69-control-places` |
| *Device by IP …* | unchanged; counts as found, and the server's search has the device too | `ui/10-locate`, `tests/device_list.rs` |
| *Read object lists …*: all, selected, pause | plus *shown* | `ui/55-read-object-lists`, `ui/76-device-filters` |
| *Export ▾*: CSV, Excel, site Excel, site EDE and state texts | plus the tick for the shown devices | `ui/13-exports`, `ui/76-device-filters`, `tests/device_list.rs` |
| Search progress, *Search again*, devices appear while it runs | unchanged; the switch changes when the search ends | `ui/01-search` |
| Strips: remembered site, refused or failed search, adapter route, notes, routers | unchanged | `ui/57-search-refused`, `ui/65-adapter-route` |
| Empty states: not searched, searching, nothing found, other subnet, other adapter | unchanged; *nothing matches* gets its own text and *Reset filters* | `ui/14-details`, `ui/76-device-filters` |

## 6. Compatibility

- Sites saved before have no `last_search`: no switch, no marks, no *Last search* filters, until
  the next search.
- API: one new route, one new field and optional parameters; nothing renamed or removed. The MCP
  tool keeps its name and its answer's fields.
- CSV and Excel columns do not change (*Network* is there already).
- `CHANGELOG.md`: the column, the filters, the switch; that *Address* shows the MAC alone for routed
  devices; that copied rows have a network column at the end; that the CSV also holds a device found
  with *Device by IP …*.
- Docs: `manual.md` (*Searching*, *Exports and sites*), `api.md`, `concept.md` 3.3.

## 7. Order of building

1. Column *Network* and the right text for an emptied list.
2. `last_search` in the scan and the site; marks and switch.
3. Filter in Rust, `GET /api/devices`; the search field uses it.
4. Panel, chips, count.
5. Exports and *Read object lists* on the shown devices.
6. MCP arguments.

## 8. Decided

Approved on 18 December 2026 with every recommendation below. Built in the order of section 7 in one
change; the tests are `tests/device_list.rs`, `src/device_filter.rs`, `tests/web/device-filter.test.js`
and `tests/ui/76-device-filters.test.mjs`. Differences from the proposal: the search field matches
a routed device's station as the web API words it (`MS/TP 12`), not in the page's language; the
site search in the navigation pane keeps its own match in the page (`filterDevices`).

### Open for the decision (as proposed)

| # | Question | Recommendation |
| --- | --- | --- |
| 1 | Filter in the server only, or also in the page? | Server only: one implementation for page, API and MCP. The price is one local request per keystroke. |
| 2 | Filters in a panel behind *Filters*, or a bar with every control always visible? | Panel: nine filters would push the list off a phone and most of a laptop screen. |
| 3 | Does the Excel and EDE export of the whole site follow the filters too? (The field test names CSV.) | Yes, with the tick to take all: a file from a filtered list that holds everything surprises. |
| 4 | Do the search text and the last-search switch count for export and *Read object lists*? | Yes: what is shown is what is taken, and the menu says how many. |
| 5 | Keep the filters in the saved site or the browser? | No: a filter left over from last week hides devices without anyone noticing. |
| 6 | After a page load or a reopened site, start on the last result or on all devices? | All devices. |
| 7 | Does *new* mean "new since the last search" or "not known before the last search", and is a device new that dropped out in a full search and came back? | New = not in the site just before this search; a returning one is new again. No history per device. |
| 8 | Should the tree in the navigation pane follow the filters? | No: it is the way through the whole site. |
| 9 | Network in its own column, *Address* showing only the MAC for routed devices? | Yes. |
| 10 | Should *with alarm or fault* ask devices not read yet (GetEventInformation)? | No: a filter sends nothing to the plant. |
