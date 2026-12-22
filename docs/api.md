# BACnetIO HTTP API

`bacnetio` without a command starts a local web server on `http://127.0.0.1:8081/` (next free
port if taken, `--web-port` to choose) and opens the page in a window of its own (a tab with
`--tab`, nothing with `--no-browser`). The server serves the user interface
from `web/`, this JSON API under `/api/` and, for AI programs, the MCP endpoint `/mcp` (see
[AI access](#ai-access)).

- Only `127.0.0.1` is served, because the API can write to the plant. There is no CORS: the UI
  has to be served by BACnetIO itself (put it into `web/`, `index.html` is the start page).
  Every request must name this server as `Host` (`127.0.0.1:PORT` or `localhost:PORT`), and an
  `Origin`, when sent, must be this server too; otherwise `403`. This keeps pages elsewhere out,
  also through DNS rebinding.
- In debug builds (`cargo run`) files in `web/` are read from disk on every request, so editing
  the UI needs no rebuild. Release builds embed them.
- Errors come as `{"error": "text in plain words"}` with status
  - `400`: the request is wrong (bad value, priority out of range, unknown adapter)
  - `403`: the request did not come from a page of this server
  - `409`: not possible now (no scan yet, a scan is already running, a device neither the search
    nor the open connection knows: `device N is not known on this connection: search for it first`)
  - `502`: the network or a device did not do what was asked
- Texts (`value`, `status`, `object`, notes, errors) are English and ready to show. Notes also
  carry a `code` to translate by.

## Version

`GET /api/info`: `{ "version": "0.1.0", "mstp": true, "ai": true, "android": false, "sc": true }`.
`mstp` says whether this BACnetIO can use MS/TP over a serial port (not the Android app), `ai`
whether it has AI access (`docs/concept-ai.md`; not the Android app, whose page then leaves out its
settings and guide), `android` whether this is the Android app (the page then shows no keyboard
shortcuts), `sc` whether it was built with BACnet/SC (every release is). A page that finds `ai` or
`android` missing (an older BACnetIO) takes it as a computer.

`GET /api/update` asks GitHub for the newest release (docs/concept-update-check.md):
`{ "current": "0.1.0", "latest": { "version": "0.2.0", "url": "https://github.com/…/releases/tag/v0.2.0" }, "newer": true }`.
`latest` is `null` while nothing is published. Without an answer from GitHub: 502 with `error`.

`GET /api/busy` says what runs now and would end with BACnetIO: `{ "search": false, "reading":
false, "object_lists": false, "recording": true, "capture": false, "held": 0 }`. `held` counts the
values written and not released. The Android app keeps the device awake while something runs.

## Failures

A request that failed is named the same way in every answer (`error`, `failed`, `result`, the
journal):

- `no answer (after 2 tries, 4.0 s)`, or `no answer` where the tries are not told; a write,
  release or property change without an answer reads `no answer: it is not known whether the
  device took the change`
- `refused by the device (reject: unrecognized service)`, `refused by the device (abort:
  segmentation not supported)`
- `error from the device: property / unknown-property` (error class and code)

Other text means the request could not be sent or the answer not be read.

## Adapters

`GET /api/adapters`

```json
[
  { "name": "Ethernet", "ip": "192.168.10.5", "prefix_len": 24, "kind": "cable", "default": true },
  { "name": "WLAN", "ip": "10.0.0.7", "prefix_len": 24, "kind": "wireless", "default": false }
]
```

`kind` is `cable`, `wireless` or `virtual` (VPN, VM, container). `default` marks the adapter
BACnetIO would pick. `description` is the system's adapter description where it has one apart
from the name (Windows: `"VirtualBox Host-Only Ethernet Adapter"` behind `"Ethernet 2"`), else
`null`.

`GET /api/adapters/route?to=10.20.0.0/24`: the listed adapter the system sends from to `to`, an IP,
IP:PORT or subnet (for a subnet, its first host is looked up). Nothing is sent to the network.

```json
{ "ip": "10.8.0.2", "name": "tun0" }
```

`null` without a route there, or when the system would send from an address that no listed adapter
has. `400` when `to` is missing or is no address or subnet.


## MS/TP over a serial port

Windows and Linux only; the Android app has no serial port (`docs/concept-mstp.md`).

`GET /api/serial-ports`: the serial ports of this computer, USB adapters first. `description` is
the adapter's own name, when it gives one.

```json
[
  { "name": "/dev/ttyACM0", "description": "USB Single Serial", "usb": true },
  { "name": "/dev/ttyS0", "description": null, "usb": false }
]
```

`POST /api/mstp/listen` `{ "port": "/dev/ttyACM0", "baud": 38400 }`: listens to the trunk on that
port without joining it; nothing is sent. Without `baud`, it listens about two seconds at each
speed (38400, 76800, 19200, 9600, 115200) until one gives clean frames. The answer:

```json
{
  "baud": 38400,
  "trials": [{ "baud": 38400, "frames": 212, "damaged": 0 }],
  "stations": [5, 6, 7, 8],
  "max_master": 127,
  "proposed_max_master": 127,
  "lost_tokens": 0,
  "proposed_station": 9
}
```

`baud` is `null` when no speed gave clean frames; `trials` then says what each speed heard
(`damaged`: broken CRC, cut-off frames, octets that make no frame). `stations` sent a frame,
`max_master` is the highest address their polls reach. `proposed_max_master` is the Max_Master
proposed for BACnetIO: what the stations poll up to where their polls wrapped to 0 and so showed
it, else 127. `proposed_station` is the address proposed: the first free one right above a station
heard, up to `proposed_max_master`, else the highest free one. `400` for a port the
system does not list or a speed MS/TP does not use, `409` when the port cannot be opened (in use, no
permission: the text says what to do) or BACnetIO is on that trunk already.

`POST /api/mstp/search` `{ "port": "/dev/ttyACM0", "baud": 38400, "station": 9, "max_master": 127 }`:
joins the trunk as that station, polling for masters up to `max_master` (1 to 127, at least
`station`, else `400`; left out, the one of the trunk BACnetIO is on, else `proposed_max_master`),
and searches it like `POST /api/scan` (Who-Is; no sweep, no BBMD); the progress
and the result come from `GET /api/scan`. It takes `id_from`, `id_to`, `network`, `networks` and
`object_lists` as `POST /api/scan` does, checked the same way; without `"object_lists": true` the
search ends after the names. BACnetIO first waits until a master has taken it into the
token ring. `202` when the search runs. `409` before listening to that port, at another speed than
the one heard, or at an address that answered while listening: joining a trunk takes part in its
timing (`docs/concept-mstp.md`). `502` when no master takes BACnetIO into the ring. Joining is
logged (`GET /api/log`, under device 4194303, action `command`).

`GET /api/mstp/trunk`: the trunk BACnetIO is on, or `null`:

```json
{ "port": "/dev/ttyACM0", "baud": 38400, "station": 9, "max_master": 127,
  "timing": { "token_rotations": 330, "expired_requests": 0, "late_replies": 0,
              "deferred_starts": 2, "token_retries": 0, "token_regenerations": 0,
              "longest_wake_delay_ms": 1.1, "dedicated_thread": true } }
```

`timing` counts since joining whether BACnetIO keeps the token ring's timing (`docs/concept-mstp.md`,
*Answering the token in time*): tokens passed on, answers dropped because they could no longer
start in time (`expired_requests`, above 0 the ring leaves BACnetIO out), answers sent after their
send-by time, own frames that waited for a quiet line, token passes repeated, tokens made anew
after the token was lost, the longest delay of a timer wake since joining in ms, and whether the trunk runs on a
thread of its own.

`adapter_lost` is `false` while BACnetIO is on the trunk. It is `true` once the serial adapter was
pulled out (the library's `serial_read_errors` went above 0): BACnetIO is then on no trunk, its
port is closed, `timing` is `null`, the trunk's fields are the ones it had, the log has an entry
and every request on the trunk answers `409` with "the adapter on … is gone: plug it in, then
listen to the trunk and join it again". It stays so until `POST /api/mstp/leave` or a new
connection; `POST /api/mstp/search` without listening again is refused (`409`).

`POST /api/mstp/leave`: leaves the trunk and closes its port; logged like joining. `204`, also when
BACnetIO is on no trunk. After the adapter was pulled out it clears `adapter_lost` and logs nothing.

Devices on a trunk have the `address` `MS/TP 5`. Written entries keep it as `mstp:5`; IP addresses
stay as they were.
## BACnet/SC through a hub

In builds with the feature `sc`, which every release has (`docs/concept-sc.md`).

`GET /api/sc`: the three certificate lines as BACnetIO checked them, the hub BACnetIO is connected
to (`hub`, its failover hub in `failover_hub`, else `null`), how that connection stands (`link`), and
the hubs of the last connection (`last_hub`, `last_failover_hub`), kept in the data folder:

```json
{
  "certificates": {
    "ca": { "file": "ca.pem", "state": "valid", "from": 1762732800, "until": 1920499200, "days": null },
    "own": { "file": "site.p12", "state": "expires_soon", "from": 1762732800, "until": 1765324800, "days": 12 },
    "key": { "file": "site.p12", "state": "matches", "from": null, "until": null, "days": null },
    "ready": true,
    "key_password": true
  },
  "hub": null,
  "failover_hub": null,
  "link": { "connected": true, "failover": false },
  "last_hub": "wss://hub.example:443/",
  "last_failover_hub": null,
  "key_kept": true
}
```

`state` says in a code what the line holds: `missing`, `valid`, `expires_soon` (within 30 days,
`days` left), `expired`, `not_yet_valid`, `not_from_ca` (BACnetIO's certificate is not signed by the
CA chosen), `matches` and `mismatch` (the key against the certificate), `unusable`, `chosen`
(nothing to check it against yet), or why the file gave nothing: `needs_password`,
`wrong_password`, `old_encrypted_pem`, `too_large`, `nothing`, `no_key`, `no_certificate`. `from`
and `until` are Unix seconds. `ready`: all three lines filled and the key fits. `key_password`: the
key came with a password and is kept on this computer only with `remember_key`.

`POST /api/sc/file?line=ca&name=ca.pem` with the file's bytes as the body
(`application/octet-stream`): reads the file for that line (`ca`, `own` or `key`) and answers like
`GET /api/sc`. PEM or DER, certificate and key in one PEM file, an encrypted key or a PKCS#12 file;
a file with more in it fills every line it holds. At most 1 MB.

`POST /api/sc/password` `{ "line": "key", "password": "…" }`: opens the file waiting on that line
with its password; answers like `GET /api/sc`. The password is not kept. `409` when no file waits
for one.

`link.connected` is false while the connection dropped and BACnetIO connects again by itself (after
1 s, then up to every 30 s, for as long as it stays on the network); `link.failover` while it is on
the failover hub, where the primary did not answer. `link` is `null` on another kind of link.

`POST /api/sc/search` `{ "hub": "wss://hub.example:443/", "failover_hub": null, "remember_key": false }`: connects to the
hub with the certificates chosen and searches the SC network like `POST /api/scan` (Who-Is through
the hub; no sweep, no BBMD); the progress and the result come from `GET /api/scan`. It takes
`id_from`, `id_to`, `network`, `networks` and `object_lists` as `POST /api/scan` does. `202` when the
search runs. `400` for an address that is no `wss://` URL, `409` while a line is missing, `502` when
the hub cannot be reached, with the reason in words (no hub answers, the hub's certificate is not
from the CA chosen or made out to another name, the hub refuses BACnetIO's certificate). The files
are then kept in the data folder for the next start, the key only when it came without a password
or `remember_key` is set: readable only for the user, on Windows encrypted for the user with DPAPI.
Connecting is logged (`GET /api/log`, under device 4194303, action `command`).

`key_kept`: a private key is kept in the data folder. `POST /api/sc/forget-key` deletes it and
empties the key line; the certificates stay, a connection open now keeps running until it is left.
Answers like `GET /api/sc`.

`POST /api/sc/leave`: leaves the SC network; logged like connecting. `204`, also when BACnetIO is on
none.

Devices on an SC network have the `address` `SC 22:00:00:00:00:01` (their VMAC). Written entries keep
it as `sc:22:00:00:00:00:01`.

## Search for devices

`POST /api/scan/stop` stops a running search (`204`); it ends as done, with the devices found so far.

`POST /api/scan` starts a search and answers `202` at once. All fields are optional:

```json
{ "interface": "192.168.10.5", "port": 47808, "bbmd": "10.1.0.1:47808", "sweep": true }
```

- `interface`: adapter IP; default adapter if missing
- `port`: BACnet UDP port, default 47808
- `bbmd`: register as foreign device at this BBMD to reach other subnets (IP or IP:PORT)
- `subnet`: ask every address of this subnet (e.g. `192.168.10.0/24`) instead of the adapter's own;
  for a plant behind a VPN, which does not pass on broadcasts
- `id_from`, `id_to`: only devices with an ID in this range (Who-Is with range; on large sites
  this keeps the answers from flooding the network). One alone counts from 0 or up to 4194302.
  `400` for an ID above 4194302 or `id_from` above `id_to`
- `sweep`: also ask every address of the subnet directly (finds devices behind a firewall that
  drops broadcast answers); default `true`
- `networks`: only these network numbers, a list such as `[166, 170, 171]`, each 1 to 65534, at
  most 64 different ones: a Who-Is goes to each network (DNET), one after another, so only the
  devices on them behind a router answer; no sweep. `400` for another number or more than 64
- `network`: one network number, as `"networks": [number]`; `400` together with `networks`
- `address`: only this IP or IP:PORT, instead of the broadcast and the sweep: a directed Who-Is and
  a direct question to that address. When a router answers Who-Is-Router-To-Network there, the
  Who-Is also goes to each of its networks, and only the devices behind that router are listed.
  `400` with `network` or `networks` as well
- `object_lists`: read each device's object list during the search; default `false`: the search
  ends after the names, `objects` stays empty (`read` 0, `done` false, no `error`), and each list
  is read when its device is opened. With `true` the search waits for every list

A search with `id_from`, `id_to`, `network`, `networks` or `address` adds to the site of the same network
searched before (`subnet`, `BBMD …` or the adapter; the trunk or hub for `POST /api/mstp/search`
and `POST /api/sc/search`): the devices it finds are updated, the others stay as they were,
with the points read of them. A device counts as the same by its ID. Routers and refused addresses
are added the same way; the notes are those of the narrowed search, led by `search_adds`. A search
without any of these replaces the list and removes devices that are gone.
- `timeout_ms`, `retries`: how long to wait for an answer (500 to 60000 ms) and how often to ask
  again (0 to 5), for every device without values of its own; missing is the client's own wait as
  before (2000 ms and 1 retry over IP and SC, 5000 ms and 2 retries on MS/TP, per answer part). A timeout set counts
  for the whole answer, not per segment; retries alone keep the wait per answer part and ask the
  whole request again (`docs/concept-mstp.md`, "Waiting for answers"). `400` out
  of these limits. The same two fields go with `POST /api/mstp/search`, `POST /api/sc/search` and
  `POST /api/devices/locate`.

The first search opens the BACnet connection. Later searches reuse it, or replace it when
interface, port or BBMD change, or when the timeouts set need the client to wait longer or shorter. A BBMD that refuses or does not answer gives `502` with the reason.

`GET /api/scan`: poll this (e.g. every 500 ms) while `state` is `running`.

```json
{ "state": "running", "phase": "sweep", "asked": 120, "total": 254, "found": 3, "error": null }
```

- `state`: `idle`, `running`, `done`, `failed`
- `connected`: whether the open connection is one the listed devices are reached over (without
  devices, whether one is open); `true` while a search runs. `false` for a remembered site after a
  start, and after leaving its MS/TP trunk or SC network.
- `phase` while running: `who_is` (about 3 s), `sweep` (with `asked` of `total`), `details`
  (reading names of the devices found), `objects` (only object lists are still being read). Devices
  come with their name and object list as soon as they are read, in any phase.
- `failed`: `error` says why
- `objects`: how far the object list of the device is read, with the device object itself, as
  identifiers only. `error` says why it could not be read; the search goes on without it. Every
  reading of the device takes a complete list as it is and reads only the values; a partial one
  it reads on after its last entry; a list remembered with the site (`remembered`) has no entries,
  so the reading asks the device for it. Otherwise only a scan of the list (`POST
  /api/devices/{instance}/object-list`) asks the device for a complete list again.

When `done`, the result is added:

```json
{
  "state": "done", "found": 1, "error": null, "phase": null, "asked": 0, "total": 0,
  "devices": [
    {
      "instance": 1001, "address": "192.168.10.20", "network": null, "mac": null, "station": null,
      "name": "AHU-01", "vendor": "Acme", "model": "X1", "found_by": "who_is", "error": null,
      "objects": { "read": 170, "total": 170, "asked": 170, "done": true, "error": null, "silent": false }
    }
  ],
  "notes": [{ "code": "broadcast_blocked", "direct": 1, "text": "No device answered the Who-Is broadcast, but 1 answered ..." }],
  "refused": [{ "address": "192.168.10.30", "reason": "..." }]
}
```

Before the first search after a start, the answer is the last finished search from the data folder
(`site.json`), marked with `remembered_ms` (when it was saved, milliseconds since 1970). Each search
is also kept as a site of its own (see below); searching the same site again replaces it. A site
keeps how many entries an object list had, not the entries: the `objects` of a device whose list
was not read since carry `"remembered": true` (`read`, `total` and `types` as remembered), and a
reading or scan of the device asks it for the list. A list scanned or read since shows as it is
now.

- `address`: IP, or IP:PORT when not 47808. For a device behind a BACnet router it is the router;
  `network` and `mac` (hex) then say where the device sits.
- `found_by`: `who_is` or `direct` (only found by asking its address)
- `error`: some details (name, vendor, model) could not be read
- `objects`: how far its object list is read: `read` of `total` entries, `done` when complete.
  `error` says why it stopped; `read` and `total` then tell how many objects it got, `asked` how
  many entries were asked for, those without an answer included (where it goes on), and the
  entries read are kept for going on (`POST /api/devices/{instance}/object-list`). A device that answered the
  search is not offline because its list failed. `silent` is true when no request for the list got
  any answer; with `found_by` `who_is` the device answered the search, but not requests. The
  whole list is asked for first where the device segments or the list fits in one answer; on MS/TP
  (BACnetIO on the trunk, or a device behind a router with a one-octet MAC) a list read in parts is
  read entry by entry. `total` counts the entries of the object list, the device object included.
- `notes`: diagnosis, worth showing prominently when no device was found. Each note has a `code`,
  its values (e.g. `direct`, `addresses`) and `text`, the English sentence. A UI in another
  language translates by `code` and falls back to `text`. Codes: `link_local`, `port_in_use`
  (`reason`), `subnet_too_large` (`prefix_len`, `max_prefix_len`), `no_answer`,
  `no_answer_sweep_disabled`, `no_answer_subnet_too_large`, `no_answer_on_network` (`network`: the
  networks searched as text, such as `166, 170–175`; a search of networks found nothing), `no_answer_in_id_range` (`id_from`, `id_to`: a search
  of a device ID range found nothing; the devices found before stay), `search_adds` (`ids`,
  `network`, the networks as text like `166, 170–175`, `address`: first note of every search that adds to the site, see below),
  `no_answer_at_address` (`address`: a search of one
  address found nothing; that search sends no broadcast, so it gives no `broadcast_blocked`,
  `broadcast_not_passed` or `some_only_direct`), `none_identified`, `broadcast_blocked`
  (`direct`), `broadcast_not_passed` (`direct`; the same on a VPN or other virtual adapter),
  `some_only_direct` (`direct`, `total`), `duplicate_id` (`instance`, `addresses`: every place the ID answers from, a device behind a
  router as `router → network:station`, the station as the device list writes it, such as
  `10.0.0.5 → 132:MS/TP 3`; `used`: the first of them, the one device every request by that ID
  reaches),
  `refused` (`addresses`), `network_shared` (`network`, `count`, `routers`: several routers name the same network, its number
  is probably used twice), `silent_networks` (`networks`: a router reaches them, but no device
  there answered)
- `refused`: addresses that speak BACnet but would not tell their device ID
- `routers`: `[{ "address": "192.168.10.5", "networks": [5, 7] }]`, the BACnet routers that answered
  Who-Is-Router-To-Network and the networks they reach

A device behind a BACnet router has the router's `address`, its `network`, its `mac` in hex and
`station`, the same MAC in the form of its network: `192.168.10.19:47808` for six octets (BACnet/IP),
`MS/TP 5` for one, else hex. `station` is `null` for a device without a router, and missing in a site
kept by an earlier version.

`last_search` (missing in a site saved before the device list had filters) says what the last
search asked and which devices it found:

```json
"last_search": { "narrowed": true, "networks": [42], "address": null, "id_from": null, "id_to": null,
                 "found": [4201, 4202], "new": [4201] }
```

`narrowed` is true when the search only added to the site, `found` are the devices that answered it,
`new` those of them that were not in the site just before it. The first search of a site marks nothing
as new; a device that dropped out of a search of everything and came back is new again. A device
opened with `POST /api/devices/locate` counts as found.

`GET /api/devices.csv` downloads the devices of the last finished scan as CSV (ID, name, vendor,
model, address, network, MAC, found by), for the site documentation. With `?devices=4201,4202` only
these devices; the same parameter goes with `devices.xlsx`, `site.xlsx`, `site.ede.csv` and
`site.ede-states.csv`, where it also leaves out the points of the other devices. A value that is no
device ID answers `400`; without the parameter the files hold everything.

`GET /api/devices` answers the devices that pass a filter, the one the device list and the MCP tool
`devices` use (`src/device_filter.rs`). It sends nothing to the plant. `GET /api/scan` stays
unfiltered. All parameters are optional and combine with *and*; the values of one parameter are *or*.

| Parameter | Value |
| --- | --- |
| `text` | words, all must be in name, vendor, model, device ID or address (a routed device's station too), whatever the case |
| `network` | `42,170-175`; `local` for the devices that are not routed |
| `router` | addresses of routers, commas; the devices behind them |
| `vendor` | part of vendor or model |
| `address` | one IP address, a range `192.168.10.10-192.168.10.50` or a subnet `192.168.10.0/24`; a routed device has its router's |
| `id_from`, `id_to` | device IDs, the ends included; one alone is enough |
| `state` | commas of `answers`, `silent` (answered Who-Is but no request, or none of its details could be read), `read`, `not_read` (the object list is complete or not), `alarm` (a point read from it has the flag alarm or fault). Both of a pair cancel out |
| `search` | `found`, `new`: as `last_search` says |

```json
{ "total": 60, "devices": [ { "instance": 4201, "found": true, "new": true, "...": "as in GET /api/scan" } ] }
```

`total` is the number of devices of the site; `found` and `new` stand on a device only when true.
With `state=alarm` the answer also has `without_points`, how many devices have no points read and so
cannot match. `400` names a value that cannot be read.

`POST /api/devices/locate` `{ "address": "192.168.20.15", "instance": 1001 }` opens one device by
its address (IP, or IP:PORT), for when a scan does not reach it, e.g. another subnet without BBMD.
`instance` is needed only if the device refuses to tell its ID. A device behind a BACnet router takes
the router as `address`, plus `network`, `mac` (`12`, or bytes in hex such as `00:1a`) and `instance`. Takes the same optional
`interface`, `port` and `bbmd` as the scan and answers with the device as in the scan list; `502`
with the reason when nothing answers there.

## Points of a device

`GET /api/devices/{instance}/points` reads the object list and name, value, unit and status of
every object. This can take a while on large or slow devices (seconds to a minute); the request
simply waits.

```json
{
  "points": [
    {
      "type": 0, "instance": 1, "object": "Analog input 1",
      "name": "Supply air temp", "description": "AHU-01 supply",
      "value": "21.4 °C", "units": "°C", "status": "", "state_texts": [], "error": null
    },
    {
      "type": 19, "instance": 1, "object": "Multi-state value 1",
      "name": "Operating mode", "description": "",
      "value": "Day", "units": null, "status": "", "state_texts": ["Off", "Day", "Night"], "error": null
    }
  ],
  "notes": [{ "code": "no_read_property_multiple", "text": "The device does not handle ReadPropertyMultiple; values were read one by one." }]
}
```

- `state_texts`: texts of a multi-state object's states, from state 1 on; `value` already shows
  the text. Values from other calls still say `"state 2"`, so the UI looks the text up here.
- `units_name`: the unit spelled out ("degrees angular"), where `units` is a symbol ("°"); always English, the interface translates the common ones itself
- `state`: a multi-state object's present value as its number of state, from 1, so that a text such
  as "None" can be told from the number behind it; `null` for other objects
- `binary_texts`: a binary object's inactive and active text, in this order; empty when it has none
- `notification_class`: the notification class of an object that reports alarms by itself (analog,
  binary, multi-state and loop objects are asked), or `null`
- `type`: BACnet object type number (0 analog input, 1 analog output, 2 analog value, 3 binary
  input, 4 binary output, 5 binary value, 13/14/19 multi-state input/output/value, ...)
- `status`: set status flags in words (`alarm`, `fault`, `overridden`, `out of service`); empty
  when all is well
- `error`: what could not be read for this object
- `notes` as in the scan, codes: `object_list_entry_by_entry`, `object_list_gaps` (`missing`:
  entries of the object list that got no answer, also when asked again; the other objects are
  read), `no_read_property_multiple`, `stopped_answering` (`unread`)

`POST /api/devices/{instance}/read/stop` stops a reading and answers (`204`) once what was read is
kept. The values read stay, with the note `stopped_by_user`; entries the reading added to a
partial object list stay with the device, for the next reading or scan to go on from. Opening
another site stops every reading without writing into the new site.

`POST /api/devices/{instance}/read` starts reading the device in the background (unless that
already runs; `409` while its object list is scanned) and answers like
`GET /api/devices/{instance}/read`, which tells how far it is:

```json
{
  "state": "running", "phase": "values", "listed": 170, "total": 170, "read": 64,
  "points": [ … as above, names and values only for the first 64 … ],
  "notes": [], "error": null,
  "requests": [
    { "at_ms": 0, "what": "ReadPropertyMultiple, max-apdu-length-accepted and segmentation-supported", "took_ms": 38, "failed": null },
    { "at_ms": 41, "what": "ReadProperty object-list[0]", "took_ms": 35, "failed": null }
  ]
}
```

- `state`: `idle`, `running`, `done` or `failed` (`error` says why)
- `phase` while running: `limits` (asking the device for its largest answer and segmentation),
  `list` (object list, `listed` of `total`), `values` (`read` of `total`)
- `requests`: the request log, every request of the reading with its time since the start, its
  duration (also of a request that got no answer: how long it waited), why it failed (`failed`, see
  [Failures](#failures)) and the raw BACnet code of the failure (`code`, such as `BACnet abort:
  reason=10`, else `null`), who asked (`source`, as in [the activity](#activity)), and the
  requests sent by hand (`read-property`; without a reading the time counts from the first of them);
  the last 500 are kept. Request sizes follow the device's limits.

`GET /api/devices/{instance}/points/last` answers the last reading of the device without asking
it again, with empty `notes`. After a restart it answers the points remembered in `site.json`;
`null` if the device was not read since the last search. The UI uses it after a reload.
`read_ms` says when the device was read (milliseconds since 1970), kept in `site.json` and site
files; points remembered by an older version have none.

`GET /api/devices/{instance}/points.ede.csv` downloads the last reading as EDE file (Engineering
Data Exchange, B.I.G.-EU layout 2.3, semicolon, UTF-8) for management systems
(docs/concept-ede.md). `409` if the points were not read yet.

`?project=` gives the file's project name (default: the device's name); the files are named after
it, `<project>_EDE.csv` and `<project>_StateTexts.csv`, as the layout asks. `settable` says what the
object type allows (`Y` for outputs and values, `N` otherwise). `state-text-reference` points into
`GET /api/devices/{instance}/points.ede-states.csv` (same `?project=`), the state text file that
goes with it: multi-state texts and binary inactive and active texts, never in the same row.
`notification-class` is the object's Notification_Class, empty for one that does not report alarms.
`supports COV` and the limits stay empty, because reading them would take many more requests.

`POST /api/devices/{instance}/instance` `{ "instance": 1234 }` gives the device a new device ID, logged
like a write. `400` for an ID out of range or one another device of the last search has, `502` with
the reason when the device refuses, as many do. Afterwards the device answers under the new ID only,
so search again.

`POST /api/devices/{instance}/values` `{ "objects": [{ "type": 0, "instance": 1 }] }` reads up to 200
objects again and answers them as in the point list. The UI uses it for what is on screen. A device
that answers neither the question for its limits nor a single small request is asked no further:
every object then has `error` "not read: the device stopped answering".

`GET .../objects/{type}/{instance}/value?mode=read` asks the device instead of following its COV
reports. Without it, COV is used where the device offers it.

`GET /api/devices/{instance}/priorities` reads which priority wins on each commandable object, one
request per object: `[{ "type": 1, "instance": 1, "winner": 8 }]`, objects without a set priority left
out. `409` if the points were not read yet.

`GET /api/devices/{instance}/structure` reads the plant view the device carries itself: its
Structured View objects (type 29) with their Subordinate_List and Subordinate_Annotations, one
request per property. `409` if the points were not read yet, because the views are taken from the
last reading's object list.

```json
{
  "views": [
    {
      "type": 29, "instance": 1, "object": "Structured view 1", "name": "AHU-01 plant",
      "subordinates": [
        { "type": 29, "instance": 2, "object": "Structured view 2", "device": null, "annotation": "Air handling", "name": "Air handling" },
        { "type": 0, "instance": 7, "object": "Analog input 7", "device": 1002, "annotation": "Weather station", "name": null }
      ],
      "error": null
    }
  ]
}
```

- `views` is empty when the device has no such objects; the UI then groups by object names.
- `device` is the device that holds the subordinate, or `null` for this device; `name` is the
  object's name from the last reading, and `null` for an object on another device.
- `annotation` is what the view says about the entry, `null` without Subordinate_Annotations.
- `error` on a view says why its subordinate list could not be read; the view keeps its place.
- A view that names another view builds the tree. Views that hold each other are each read once.
- Nothing is written: the tables are read only.

`GET /api/devices/{instance}/bbmd` reads the two tables of a BBMD at the device's address, with
Read-Broadcast-Distribution-Table and Read-Foreign-Device-Table (Annex J): which BBMDs it
distributes broadcasts to, and which devices are registered with it. `409` before the first
search, because the address comes from it. Nothing is ever written to a BBMD.

```json
{
  "is_bbmd": true,
  "bdt": [
    { "address": "10.0.0.1", "mask": "255.255.255.255", "own": true },
    { "address": "10.1.0.1", "mask": "255.255.255.0", "own": false }
  ],
  "fdt": [{ "address": "10.2.0.9:47809", "ttl_s": 300, "seconds_left": 262 }],
  "bdt_note": null,
  "fdt_note": null
}
```

- `is_bbmd`: the device gave its Broadcast Distribution Table, which only a BBMD does.
- `mask` all ones means the broadcast goes to that BBMD itself (two-hop), else to its subnet;
  `own` marks the asked device's own row.
- `ttl_s` is the lifetime the foreign device asked for, `seconds_left` what the BBMD says is left
  of it (grace period included).
- A table that could not be read is `null` and its note says why, as a code with English text:
  `no_bbmd` (it refused, as every node that is no BBMD does), `silent` (no answer at all),
  `failed` (`reason`). A device that is no BBMD is an answer, not an error: the call still gives
  `200`.

`POST /api/devices/{instance}/objects/{type}/{instance}/property` `{ "property_id": 81, "data_type":
"boolean", "value": "true" }` writes a property with a plain value, logged like a write, and answers
the object as read again. `GET .../properties` gives each property's `id`, `data_type` and whether it
is `writable` this way; the device decides whether it takes it. The present value and the object's
identity are not written this way.

`POST /api/devices/{instance}/restart` `{ "kind": "warm", "password": "…" }` (`warm`, `cold`) and
`POST /api/devices/{instance}/communication` `{ "enable": false, "sending_only": true, "minutes": 10,
"password": "…" }` send those commands, logged; the password is never stored. `sending_only` stops
only what the device sends by itself (DISABLE_INITIATION: I-Am, COV, alarms); it still answers, and
every device takes it. Without it, the stop is of all communication (DISABLE), which ASHRAE 135-2020
withdrew: a device that refuses it with `service-request-denied` gets `502` "the device no longer
takes this stop (withdrawn in ASHRAE 135-2020): stop its sending instead". `POST /api/devices/{instance}/alarms/acknowledge`
`{ "type": 0, "instance": 3 }` acknowledges what the device reports for the object now.

`GET .../objects/{type}/{instance}/schedule` answers `{ "week": [[{ "time", "value", "exact" }], …], "exceptions":
[{ "when", "priority", "changes" }] }`, `GET .../calendar` the dates in words. `exact` is the change
as it is typed to write the day again, nothing rounded: `06:30:30 21.456`, `18:00 null`.

`GET /api/events` answers the alarm messages devices sent to this computer since the start, the last
500: `[{ "time", "device", "type", "instance", "object", "from", "to", "text" }]`. A device sends them
only to computers listed in its notification classes.

`GET .../alarms` also falls back on GetAlarmSummary where a device knows nothing newer. `can_acknowledge`
says whether the device told what an acknowledgement has to refer to.

`POST .../objects/{type}/{instance}/schedule` `{ "day": 0, "changes": "06:00 21.5; 18:00 17" }` writes
one day of the week (0 is Monday). The values take the kind of the schedule's default value, or of
the first value in its week where the default is NULL; `null` at a time lets go. The log keeps the
day as it was: `day 1 of the week: 06:00 21.5; 18:00 17 (before: 06:00 21; 18:00 null)`. `400` when
the day is typed wrong, `409` when the kind cannot be told, `502` when the device refuses.

`POST /api/who-has` `{ "name": "…" }` asks the whole network for 3 s and answers `[{ "device", "type",
"instance", "name" }]`.

`GET /api/sites` lists the sites kept (`{ name, title, saved_ms, devices, read, open, sc_hub,
sc_failover_hub, timings }`), one per subnet, BBMD, adapter or SC hub searched; `name` is that network, `title`
the name the technician gave it or `null`, `open` whether it is the site shown, `sc_hub` and
`sc_failover_hub` the hubs a site on BACnet/SC was found through (else `null`), which the page puts
back into the search settings when the site is opened. `POST /api/sites/open` `{ "name": "…" }` shows one as
remembered. `POST /api/sites/rename` `{ "name": "…", "title": "…" }` names one (at most 80
characters; empty goes back to the network); a new search of the same network keeps the name.
`POST /api/sites/grouping` `{ "name": "…", "pattern": "…" }` gives one its own grouping pattern, a
JavaScript regular expression the page applies to the point names (at most 200 characters, spaces
count; empty or `null` groups by itself again); a new search of the same network keeps it, and
`GET /api/sites` lists it as `grouping`.
`POST /api/sites/delete` `{ "name": "…" }` forgets one; the site shown goes with its devices. `GET /api/site.json` downloads the remembered
site as a file, `GET /api/site.json?name=…` a kept one, `POST /api/site.json` takes such a file
back, keeps it and shows it; anything else (a list, a cut-off file, another program's JSON) gets `400`
with `{ "error": "this is not a bacnetio site file" }`, never the framework's plain text; a file over 64 MB gets `413` with `{ "error": "the site file is too large: more than 64 MB" }`. Where another site of the same network is
kept already, the file is kept beside it as `10.0.0.0/24 (2)` and never replaces it; the same file
brought in again (same `saved_ms`) replaces itself.

`GET /api/site/points` answers the points of every device read, by device ID:
`{ "21": { "points": [ … ], "read_ms": 1765700000000 } }` (`read_ms` where known, as above), read
since the start or else as remembered, without asking a device.
A finished search on another network or trunk, like opening another site, starts without the
points read before.

`GET /api/site.ede.csv` and `GET /api/site.ede-states.csv` download the same for all devices read
since BACnetIO started, sorted by device (with `?devices=4201,4202` only these); without `?project=` the files are `site_EDE.csv` and
`site_StateTexts.csv`. `409` if none was read. The interface reads the devices not read yet before it asks for it.

`GET /api/devices/{instance}/points-priorities.csv` downloads the point list CSV with two more
columns: `Winning priority` and `Set priorities` (`8=21.5 °C | 16=0`). It reads the priority array of
each commandable object from the device, one object after the other. `409` if the points were not
read yet.

`GET /api/devices/{instance}/alarms` reads the device's active alarms and faults
(GetEventInformation): `[{ "type": 0, "instance": 3, "object": "Analog input 3", "name": "…",
"state": "high limit", "unacknowledged": true }]`, an empty list when all is normal, `502` with the
reason when the device refuses.

`GET /api/devices/{instance}/points.csv` downloads the last reading as CSV for Excel (semicolon,
UTF-8 with BOM). `409` if the points were not read yet.

## Reference

`POST /api/devices/{instance}/reference` saves the device's last point reading as its reference
(one per device, in `references/` in the data folder), e.g. before a commissioning.

`GET /api/devices/{instance}/reference` compares the last reading with it:

```json
{
  "time_ms": 1793534400000,
  "changes": [
    { "object_type": 4, "instance": 1, "name": "Supply fan enable", "kind": "value", "was": "inactive", "drift": false },
    { "object_type": 0, "instance": 1, "name": "Supply air temp", "kind": "value", "was": "21.4 °C", "drift": true },
    { "object_type": 2, "instance": 9, "name": "New setpoint", "kind": "added", "drift": false }
  ]
}
```

`kind` is `value`, `status` (both with `was`), `added` or `removed`. `drift` marks analog values,
which change by themselves; a UI shows them but does not count them as changes. `time_ms` is
`null` when the device has no reference. Both need the points read first (`409` otherwise).

## Object list of one device

`POST /api/devices/{instance}/object-list` `{ "pause_ms": 500 }` scans the object list of a device
of the last search in the background, unless that already runs. A list that stopped part way, in
the search, in an earlier scan or in a reading, goes on after its last entry; a complete one is
read again from the start and stays the device's list until the new one is complete, so a scan
that stops or fails loses nothing. `pause_ms` (default `0`, at most `10000`) is waited before each
request for entries, for a slow bus. On MS/TP it starts small, as in the search. `400` for a pause
out of range, `404` for a device not in the last search (so also before any search), `409` while a
search runs or the device is being read (`POST /api/devices/{instance}/read`). While a scan runs, a
reading of the same device and a new search answer `409` as well: the search would replace the
devices the scan writes into. During a run of `POST /api/object-lists` it starts a scan of its own
when the run has not reached the device yet; the run then skips that device. Answers like
`GET /api/devices/{instance}/object-list`, which tells how far it is:

```json
{
  "state": "stopped", "read": 97, "total": 118, "pause_ms": 500, "error": null,
  "device": { … as in the scan, with "objects": { "read": 97, "total": 118, "asked": 97, "done": false, "error": "the scan of the object list was stopped" } … }
}
```

- `state`: `idle`, `running`, `done`, `stopped` (by `stop`) or `failed` (`error` says why, such as
  a timeout); `read` of `total` entries
- `device`: the device as the device list shows it now; the scan's result also lands in the
  `devices` of `GET /api/scan`. Opening the device afterwards reads the points of this list.

`POST /api/devices/{instance}/object-list/stop` stops the scan (`204`). What was read stays, and the
next scan goes on from there; a complete list that was being read again stays as it was. Opening
another remembered site stops every scan without writing into the new site.

A stop ends a scan after the request in flight, so its answer is kept; in the pause between two
requests it ends at once. The list as it ends up is kept with
the site (`site.json`, and the kept site of that name under `sites/`): how many entries of each type
it has.

## Object lists of many devices

`POST /api/object-lists` `{ "devices": [2801, 2803], "pause_ms": 500 }` reads the object lists of
these devices, or of all devices of the site when `devices` is left out, in one run in the
background (docs/concept-search-stages.md section 2.2). Each list is read as by
`POST /api/devices/{instance}/object-list`, with the same `pause_ms`: small on MS/TP, going on
after the last entry of a list that stopped. A list that is complete already counts as read at once
and is not asked for again. Eight devices are read at a time over BACnet/IP, and one at a time on
each MS/TP bus: the trunk BACnetIO is on, or behind the same router to MS/TP. `400` for a pause
out of range or an empty `devices`, `404` for a device not in the site, `409` while a search or
another run runs, or when the site has no devices. While the run runs, a new search answers `409`.
Opening a device during the run (`POST /api/devices/{instance}/read`) ends the run's scan of its
list after the request in flight and reads the rest of the list with the points. Answers like
`GET /api/object-lists`, which tells how far it is:

```json
{
  "state": "running", "total": 20, "ended": 7, "skipped": [2805],
  "devices": [ { … as in the scan, with "objects": { "read": 37, "total": 118, "done": false, … } … } ]
}
```

- `state`: `idle` (no run yet), `running`, `done`, or `stopped` (by `stop`)
- `ended` of `total` devices: lists that are complete, failed or stopped in this run, and those that
  were complete before it
- `skipped`: the device instances whose list was being read on its own or with a reading of the
  device when the run reached it; they do not count in `ended`
- `devices`: the devices of the run as the device list shows them now; each list read also lands
  in the `devices` of `GET /api/scan` and in the site

`POST /api/object-lists/stop` stops the run (`204`): no further list starts, and each running one
ends after its request in flight, or at once in a pause. What was read stays; the next run goes on where each list
stopped. Opening another remembered site stops the run without writing into the new site.

## Waiting for one device

`POST /api/devices/{instance}/timing` `{ "timeout_ms": 8000, "retries": 0 }` gives a device of the
site shown its own timeout and retries, for every request to it; either may be left out or `null`
for the value of the search, both empty go back to it. They are kept with the site, carried over a
new search of the same network, and listed by `GET /api/sites` as `timings`
(`{ "1001": { "timeout_ms": 8000, "retries": 0 } }`). Answers `{ "next_search": false }`, or `true`
when the open connection waits less than this timeout, which then applies in full from the next
search. `400` out of the limits of `POST /api/scan`, `404` for a device not in the site, `409`
before a search.

## One ReadProperty by hand

`POST /api/devices/{instance}/read-property` `{ "type": 8, "instance": 1001, "property": "object-name" }`
sends one ReadProperty to the device, for one property of one object, to tell a device that does not
answer from one that refuses or does not take ReadPropertyMultiple. `property` is the name or the
number (`"object-name"` or `"77"`), `array_index` is optional. It only reads. The timeout and retries
of the device and the search apply. It answers `200` whatever the device did:

```json
{ "outcome": "value", "value": "AHU-01", "error": null, "took_ms": 12 }
```

`outcome` is `value` (`value` in words, lists cut after 20 entries), `refused` (the device answered
with an Error, Reject or Abort), `silent` (no answer, retries included) or `failed` (not sent, or
the answer not readable). All but `value` say why in `error`, see [Failures](#failures). `took_ms` counts the whole request with its retries.
The request goes into the device's request log (`requests` of `GET /api/devices/{instance}/read`);
the next reading of the device starts the log anew. `400` for a property, type or instance that is
none, `409` before a search.

## Device clock

`POST /api/devices/{instance}/clock` `{ "date": "2026-11-01", "time": "09:30:05", "weekday": 7 }`
sets the device's clock to the viewer's local time (TimeSynchronization; weekday 1 is Monday).
The service is unconfirmed: `204` means it was sent. Read the device's `local-time` afterwards to
see whether it took it. Like every write it goes into the log (`action` `clock`).

## One object

`GET /api/devices/{instance}/objects/{type}/{instance}`

```json
{
  "type": 1, "instance": 1, "object": "Analog output 1",
  "name": "Heating valve", "description": "", "value": "42.5 %", "units": "%",
  "status": "", "error": null,
  "commandable": true,
  "priority_array": [
    { "priority": 1, "value": null, "mine": false },
    { "priority": 8, "value": "42.5 %", "mine": true }
  ],
  "relinquish_default": "10 %"
}
```

- `commandable`: the object has a priority array; writes need a priority
- `priority_array`: always 16 slots, priority 1 first; `value: null` is free; `mine` means BACnetIO
  wrote it and has not released it yet. `null` as a whole when not commandable.
- `relinquish_default`: the value when all slots are free

`GET /api/devices/{instance}/objects/{type}/{instance}/value`: the present value, cheap enough to
poll every 2 s: `{ "value": "42.5", "status": "overridden", "source": "cov" }`. The first call
subscribes to changes (SubscribeCOV, unconfirmed, 5 min, renewed after 4); while the device
reports, the value comes from its reports without any request to it (`source: "cov"`). A device that
refuses the subscription is read each time (`source: "read"`, `status` then `null`). `value` has
no unit.

`GET /api/devices/{instance}/objects/{type}/{instance}/properties`: every property of the object,
for the technical details: `[{ "property": "present-value", "value": "21.4 °C", "error": null }]`.
Read with ReadPropertyMultiple for ALL properties; a device that cannot do that gets the common
properties one by one. Enumerations come by name (`no fault detected`, `alarm` for a notify type)
wherever the property alone names them, lists are cut after 20 entries. Event time stamps come as
`2026-11-02 14:03:00`, `never` when unset. Two fields only where they apply:

- `items`: a list or array entry by entry, in words: `["never", "never", "never"]` for event
  time stamps, `["too hot", "", ""]` for message texts.
- `bits`: a bit string bit by bit, first first: `[false, false, true, false]` for status flags
  (in alarm, fault, overridden, out of service).

`GET /api/devices/{instance}/objects/20/{instance}/trend`: the records of a Trend Log object, read
page by page with ReadRange: `{ "records": [["2026-11-01T09:30:00", 21.4]], "gaps": false,
"truncated": false }`. Times are the device's local time, without zone; `null` values are logged
failures. At most 20 000 records (`truncated` then true); `gaps` means the device dropped records.
Devices behind a router are not supported yet. `.../trend.csv` downloads the same as CSV.

The same route reads a Trend Log Multiple (`objects/27/{instance}/trend`): each record holds one
value per point it logs, `["2026-11-01T09:30:00", 21.4, 35, 1]`, and `columns` names them in that
order, `[{ "name": "Supply air temp", "units": "°C" }, …]`, from its Log_DeviceObjectProperty: the
name the point list read, else the object; the property when it is not the present value, and the
device when it is another one. The CSV has a column per point.

`GET /api/devices/{instance}/objects/25/{instance}/events`: the past alarms and events an Event Log
object keeps, read page by page with ReadRange, oldest first: `{ "records": [{ "time":
"2026-11-01T03:40:00", "type": 0, "instance": 1, "object": "Analog input 1", "name": "Supply air
temp", "from": "normal", "to": "high limit", "acknowledged": false, "text": "Supply air too warm" }],
"gaps": false, "truncated": false }`. `time` is the device's local time; `name` the name the point
list read, else the object. An acknowledgement is its own record with `acknowledged` true. Status
changes of the log and clock changes are left out; at most 20 000 records, as for a trend log.
`.../events.csv` downloads the same as CSV. Nothing is acknowledged from here.

`GET /api/devices/{instance}/objects/10/{instance}/file`: the whole file a File object holds, read
with AtomicReadFile in pieces that fit one answer, as a download under the object's name. A record
file's records each end with a line break. At most 16 MB; `502` when the device refuses or the file
is larger. Files are only read: nothing is ever written to a device's files.

## Write and release

Writing changes a running plant. The concept (section 6) asks the UI to unlock writing per
session and to show the priority array before and after; both endpoints answer with the object as
read again after the write.

`POST /api/devices/{instance}/objects/{type}/{instance}/write`

```json
{ "value": "21.5", "priority": 8 }
```

- `value` as typed: a number for analog objects (`,` or `.`), `active`/`inactive` (or `on`/`off`,
  `1`/`0`) for binary objects, a state number from 1 for multi-state objects. Other object types
  are refused for now.
- `priority`: 1 to 16. Leave it out only for objects that are not commandable: without it, the
  device is asked whether the object has a priority array, and if it has, the write is refused with
  `400` (`this object has a priority array: choose a priority`), as the device would take 16 and
  the value would not be held. 8 (manual operator) is the usual choice for a technician.

`POST /api/devices/{instance}/objects/{type}/{instance}/release`

```json
{ "priority": 8, "only_mine": true }
```

Frees the slot (writes NULL), so the next lower priority or the relinquish default takes over.
With `only_mine` (as the list of held values sends it) the slot is read first and released only
while it still holds what BACnetIO wrote; otherwise `409`, e.g. `priority 8 holds 60 % now, not
what BACnetIO wrote: another system wrote over it, so it was not released`, and the value drops
out of the held values. Without it the slot is released as it is.

A refused write gives `502` with the device's reason, e.g. `error from the device: property /
write-access-denied`. Every attempt, refused or not, lands in the log.

Both take `"proposal": 7`, the id of a write or release the AI proposed (see
[The AI proposes a write](#the-ai-proposes-a-write)), when the person confirms it in the page. The
request must then be exactly what the proposal says (`400` otherwise, nothing written) and carry
this BACnetIO's `Origin`, as the browser sends it with every `POST` and `/mcp` does not pass on
(`403` without). This keeps the MCP channel and other web pages from confirming; it does not keep
out a program with a shell on this computer, which can set any header and write without a
proposal, as a person can through this API. `404` for an unknown proposal, `409` for one that no
longer waits (decided, lapsed, or the AI may no longer propose). The log entry gets `proposed_by_ai: true`.

## Held values and log

`GET /api/held`: what BACnetIO left in the plant: values written at a priority and not released,
objects put out of service and not taken back, and devices whose communication was stopped without
end and not resumed. Show these before the user leaves, with a way to release each: a stop is
taken back with `POST .../communication` and `"enable": true`, which reaches the silent device at
the address it was stopped at without asking it first.

`GET /api/log`: every write and release, oldest first, including earlier sessions. The log is
appended to `writes.jsonl` in the data folder (`--data-dir`, default `%LOCALAPPDATA%\bacnetio` on
Windows, `~/.local/state/bacnetio` on Linux) and read again at start, so values still held survive
a crash or restart. Each entry keeps the device's address, so a write or release of a device the
connection does not know yet (after a restart, before any scan) opens a connection on the default
adapter and finds the device there, or by Who-Is if it sits behind a router.

Both return the same entries:

```json
[
  {
    "time": 1793534400, "device": 3001, "type": 1, "instance": 1, "object": "Analog output 1",
    "priority": 8, "action": "write", "value": "42.5", "error": null, "address": "10.0.0.20",
    "stops_communication": false, "sending_only": false, "proposed_by_ai": false
  }
]
```

`time` is seconds since 1970 (UTC). `value` is `null` for a release. `stops_communication` is
`true` for a stop of the device's communication without end, which stays held until it is resumed;
`sending_only` is `true` when that stop is of its sending only. `proposed_by_ai` is `true` for a
write or release the AI proposed and the person confirmed in the page. `address` is where the device
was reached (`10.0.0.20`, `MS/TP 5`), `null` behind a router. A device on an MS/TP trunk is written
and released only while BACnetIO is on a trunk, one on BACnet/IP only while it is not: `409` says
which, as BACnetIO never joins a trunk by itself. `action` is one of five:

- `write` — a value written at a priority, or directly on an object without a priority array.
- `release` — a priority given up again.
- `clock` — the device's clock was set. `value` is the date and time sent, the object is the device.
- `property` — any property written through `.../property`. `value` is the property and the value,
  such as `out-of-service = true`.
- `command` — a device command (warm or cold start, stopping or resuming communication), an
  acknowledged alarm or a changed day of a schedule. `value` says which, and the object is what the
  command acted on: the device, the object in alarm, or the schedule.

`GET /api/log.csv?offset_min=60` downloads the same entries as CSV for Excel (semicolon, UTF-8 with
BOM): time at the viewer's offset from UTC, device, object type, instance, priority, action, value
why the device refused, if it did, and, as the last column, `Proposed by` with `AI` for an entry
the AI proposed and the person confirmed (empty otherwise).

A page that shows the log has to take all five; the list grows with what BACnetIO can change.

## Recording

Chosen points are read at a fixed interval and kept in memory (at most 32 points, 100 000 samples
per point, oldest dropped), with a backup file in the data folder (below).

`GET /api/recording`

```json
{
  "running": true, "interval_s": 10, "save_error": null,
  "points": [
    {
      "device": 1001, "type": 1, "instance": 1, "object": "Analog output 1",
      "name": "Heating valve", "units": "%",
      "samples": [[1793534400000, 35.0], [1793534410000, null]], "count": 2
    }
  ]
}
```

`samples` are `[milliseconds since 1970, value]`, oldest first. `null` means the device did not
answer or the value is not a number. Binary values are 0 and 1, multi-state values their state
number. All write requests below answer with this same object. `count` is how many samples the
point holds. `GET /api/recording?since=1793534400000` answers only the samples after that time
(milliseconds since 1970), so a page that has the earlier ones does not fetch hours of values every
two seconds. A slow device's sample comes later than newer ones of other devices, so the page asks
from half a minute back, adds what it does not hold and asks for everything when `count` does not
fit.
`save_error` is why the last save to the data folder failed (disk full, folder read-only), until a
save works again; `null` otherwise. The recording goes on in memory. Samples never run back in
time: when the computer's clock is set back, the times go on from the last one. `start` after
a `stop` adds a `null` sample right after the last value of every point, so the time in between is a
gap.

- `POST /api/recording/points` `{ "device": 1001, "type": 1, "instance": 1 }`: add a point; name
  and unit are read from the device once. `409` when 32 points are recorded already.
- `POST /api/recording/points/remove` with the same body: remove a point and its samples.
- `POST /api/recording/start` `{ "interval_s": 10 }`: start sampling, or change the interval of a
  running recording. At least 1 s; `409` without points.
- `POST /api/recording/mode` `{ "device": 1001, "type": 0, "instance": 1, "mode": "cov" }`: record
  the point by the device's change reports (`cov`) instead of polling it at the interval (`poll`,
  the default). `400` when the point is not in the recording.
- `POST /api/recording/stop`: stop sampling; the samples stay.
- `POST /api/recording/clear`: drop all samples, keep the points.
- While sampling, the recording is also saved every minute to `recording-utc.csv` in the data
  folder (times in UTC), so a crash or an empty battery loses at most a minute. The first round,
  `stop` and `clear` save as well; a recording without values leaves no file. A file never holds
  a half-written line: it is written aside and renamed.
- `GET /api/recording.csv?offset_min=60`: CSV for Excel, one row per sampling round, one column
  per point. `offset_min` is the viewer's offset from UTC (`-new Date().getTimezoneOffset()`), so
  times are local. In all CSV exports (not the EDE file) a text beginning with `=`, `+`, `-` or `@`
  (or a tab) has an apostrophe put before it, so a spreadsheet program does not run it as a
  formula; a number such as `-4.5` stays as it is.

### Earlier recordings

Values that were not saved or discarded are never deleted. When BACnetIO starts, the
`recording-utc.csv` of the session before is set aside as `recording-earlier-<id>.csv` in the data
folder (`id`: a number counting up with every recording set aside, not a time), so a new recording
never overwrites it. The same happens in a session when the recording to save no longer holds the
points of the file (a point removed, then *Start recording*). Nothing is resumed: the recording
stays empty and stopped until the person starts it. At most 5 earlier recordings are kept; beyond
that the oldest (the lowest `id`) go. A file that cannot be read as a recording (saved by another
program, say) is set aside as `recording-unreadable-<number>.csv`, 5 at most as well, and is not
listed. If a file cannot be set aside the backup is not written (a warning in the Messages view and in `bacnetio.log`) and the
file is left as it is. A line cut off by a crash is left out and the rest is read; lines may end
with a line feed alone. *Clear values* (`POST /api/recording/clear`) deletes the backup of the
cleared values, but no earlier recording.

- `GET /api/recording/earlier`: the earlier recordings, newest first; `[]` without a data folder.

  ```json
  [{ "id": 1, "from_ms": 1798000000000, "to_ms": 1798000020000, "rows": 3, "points": 1 }]
  ```

  `rows` are the sampling rounds, `points` the recorded points.
- `GET /api/recording/earlier/{id}/csv?offset_min=60`: the same CSV as `/api/recording.csv`, with
  the times at the viewer's offset. `404` for an `id` that is not listed.
- `POST /api/recording/earlier/{id}/discard`: deletes it for good, answers the list that is left.
  `404` for an `id` that is not listed. The page asks first.

## Activity

What BACnetIO is doing on the network, live (docs/concept-traffic.md), and who asked for it
(docs/concept-ai-activity.md). The server keeps the last 5000 entries in memory, whether the page
asks or not; they are lost at a restart.

`GET /api/traffic?after=<n>` answers what changed after `n`, the `next` of the previous answer
(without `after`, every entry kept). An `after` beyond the last change is from before a restart
of the server: the answer then holds every entry kept, as without `after`. `run` identifies this
start of the server (its start time in milliseconds since 1970 UTC); the page clears its lines and
asks again from the beginning when `run` changes, so a restart is never missed.

```json
{ "run": 1765000000000, "next": 412, "dropped": 0,
  "waiting": [{ "device": 1001, "name": "AHU-01", "count": 2 }],
  "last_minute": { "ok": 380, "problems": 3 },
  "entries": [{ "id": 405, "at": 1765000000123, "kind": "request", "device": 1001, "name": "AHU-01",
                "service": "ReadProperty", "what": "Analog value 12 present-value", "took_ms": 2104,
                "open": true, "result": "no answer, asked again (1 of 1)", "problem": false,
                "retry": { "number": 1, "of": 1 }, "count": null, "source": "ai", "call": 404 }] }
```

- `waiting`: the requests sent and not answered yet, per device (`device` `null` for a request to
  an address the client knows no device at).
- `last_minute`: the requests that ended in the last minute, answered (`ok`) or not (`problems`).
- `dropped`: the entries of this start of the server the ring no longer keeps, the oldest ones; the
  drawer then says that older requests are no longer kept.
- `entries`, oldest first, each with an `id` it keeps, and `source`, who asked: `"ai"` for what
  was sent for a call of the [AI's tools](#ai-access-mcp) (also by a reading or search it started),
  `"hand"` for what a route of the page caused (also what runs on after the click: a reading, a
  search, a run of object lists, a recording), `"program"` for what BACnetIO does by itself (asking
  known devices again, COV notifications). A request or Who-Is sent for a call of the AI has `call`,
  the `id` of the call's entry; other entries leave `call` out.
  - `kind` `ai_call`: one call of the AI's tools, before the requests it sent. `tool` (also in
    `service`), `device` as the call named it, `requests` the requests and Who-Is sent for it (also
    those no longer kept), `took_ms` the whole call. `result`: `running` while `open`, then `ok`,
    `error: <reason>` when the tool answered with an error, `partly: <n> of <total> failed` when
    some of its requests failed, or `stopped` when the AI program went away before the answer.
    `problem` is true for an error or a failed request. What the person decided about a proposal
    of the AI is an `ai_call` too, ended, without requests, with `decision` (`written`, `declined`
    or `failed`).
  - `kind` `request`: one confirmed request to a device, as the client sent it, with `service`
    and `what` it asked in words. `took_ms` is how long it took, or has waited so far while `open`.
    `result`: `waiting`, `ok`, a failure (see [Failures](#failures)), or `stopped` when BACnetIO gave it up (a reading
    stopped). A retry adds `, asked again (n of m)` and `retry` `{ number, of }`; `of` counts the
    client's own retry too. The client's retry is counted from the time waited while a request is
    open, and in full when no answer came; an answer after it reads `ok`. With a timeout set for
    the device or the connection, a retry the client makes by itself within one attempt (its own
    wait is shorter) is not counted. `problem` is true for no answer, an error, an abort or a
    reject.
  - `kind` `who_is`: the Who-Is of a search, `what` where it went (`everywhere`, `networks 1, 2`,
    `to 192.168.1.20`, with `IDs 1–100` when narrowed), or for one device (`everywhere, ID 1001`)
    when BACnetIO looks for a device it is to talk to. `result` is `searching` while the search
    runs (`open` true), then `n I-Am` with `count` the devices that answered, `search failed`
    (`problem` true) or `stopped`. A device asked to announce itself again reads `sent, answer not
    awaited`. `device` and `took_ms` are `null`, `count` too until the search ended.
  - `kind` `cov`: the COV notifications of one device in one minute from `at`, `count` of them.
- An entry comes again when it changed after `n` (it ended, was asked again, or counted one more),
  and an open request comes with every answer; the page replaces the line of the same `id`.
- Requests a search sends to each address of a subnet and the BBMD tables are not listed; the
  capture has them.


### Messages

What bacnetio tells the person besides the answers of its pages (docs/concept-app-window.md
section 9.5): where it listens, notes and warnings such as a write log that cannot be saved. The
server keeps the last 500 lines in memory and appends each to `bacnetio.log` in the data folder (cut
at 1 MB, the older one is `bacnetio.log.1`). Reading only; nothing is written to a device.

`GET /api/messages?after=<n>` answers the lines after `n`, the `next` of the previous answer
(without `after`, every line kept). An `after` beyond the last line is from before a restart of the
server: the answer then holds every line kept. `run` identifies this start of the server; the page
asks again from the beginning when it changes.

```json
{ "run": 1765000000000, "next": 7,
  "entries": [{ "id": 7, "at": 1765000000123, "level": "warning",
                "text": "Warning: cannot save the write log: disk full" }] }
```

- `level`: `info`, `warning` or `error`, as the line starts ("Warning: ...", "Error: ...").
- `text`: in English, as the server words it.

### Changes

The answer also holds `changes`, one cheap set of counters that tells a page what changed outside
it (a second window, a device's alarm, an AI program's confirmed write), so that the poll that runs
anyway keeps it current; the page asks again only for the part whose value differs from the last
answer, and loads everything again when `run` changes (a new start of the server).

```json
"changes": { "events": 3, "log": 12, "held": 2, "recording": 1234567890, "sites": 987654321 }
```

- `events`: alarm messages received since the start (`GET /api/events`).
- `log`: entries of the write log (`GET /api/log`); `held`: values held (`GET /api/held`).
- `recording`: changes with the recording's points, modes, running or stopped and cleared samples,
  not with each sample (`GET /api/recording`).
- `sites`: changes when a site is kept, changed, forgotten or shown (`GET /api/sites`).

Only the change of a number means something; its size does not.

## Capture for Wireshark

BACnetIO's own BACnet traffic, captured on request (docs/concept-toolbox.md part 3). Each answer
but the file is the capture's state `{ "running": true, "frames": 1234, "overflowed": 0 }`;
`overflowed` counts the oldest frames left out past 100 000.

- `GET /api/capture`: the state.
- `POST /api/capture/start`: capture from the connection open now and every one opened while it
  runs. Nothing is captured before.
- `POST /api/capture/stop`: stop; what was captured stays.
- `POST /api/capture/clear`: forget what was captured.
- `GET /api/capture.pcapng`: what was captured, as a pcapng file (`bacnetio.pcapng`): BACnet/IP as
  IPv4/UDP packets whose headers are built from the addresses, MS/TP frames as on the line.

## AI access

An AI program on this computer can read what BACnetIO reads through the MCP endpoint `/mcp`
(docs/concept-ai.md). It is off by default; the switch is kept in the data folder
(`ai-access.json`) over restarts. *Settings → AI access* uses the routes below.

- `GET /api/ai-access`: `{ "on": false, "may_propose": false, "reading": null, "calls": [],
  "proposals": [], "connect": { "program": "/usr/bin/bacnetio", "data_dir": null } }`. `reading` is the tool call
  under way (the latest if several are), `{ "time", "tool", "device" }`, or `null`; the settings page and
  the status bar poll it to show that the AI is reading. `calls` lists the AI's calls of this session, oldest first, as
  far as the activity still keeps them: `time` (seconds since 1970, UTC), `tool`, `device` (`null`
  for a call about no device), for what the person decided about a proposal `decision`: `written`,
  `declined` or `failed`; and `id` (its entry in [the activity](#activity)), `result` and `problem`
  as that entry has them. `reading` has the same fields.
  `connect` is what an AI program needs to start `bacnetio mcp` for this BACnetIO: the full path of
  the program (`null` only if the operating system does not tell it, which it does also when the
  server runs without a data folder) and the data folder, `null` for the usual one.
  `may_propose` and `proposals` are explained under [The AI proposes a
  write](#the-ai-proposes-a-write).
- `POST /api/ai-access` `{ "on": true }`: switches it on or off; answers as `GET`. On only with this
  BACnetIO's `Origin` (`403` without), as the switch for proposals; off from anywhere. `500` when
  the data folder cannot be written. Off, the waiting proposals lapse.

`POST /mcp` is a Model Context Protocol server (JSON-RPC 2.0 over the Streamable HTTP transport),
behind the same `Host`/`Origin` guard as `/api/`. Each request is one JSON-RPC message, each answer
one `application/json` body (no event stream); `GET /mcp` answers `405`. Methods:

- `initialize`: `{ "protocolVersion", "capabilities": { "tools": {} }, "serverInfo": { "name":
  "bacnetio", "version" }, "instructions" }`, `instructions` a sentence for the AI that no tool
  writes and a proposal is only carried out by the person. `protocolVersion` is the one the client
  asks for when BACnetIO speaks it (`2025-06-18`, `2025-03-26`, `2024-11-05`), else `2025-06-18`.
- `notifications/initialized` and every other notification: `202` without a body.
- `ping`: `{}`.
- `tools/list`: the tools below, each with `name`, `description`, `inputSchema` (JSON Schema) and
  `annotations: { "readOnlyHint": true, "destructiveHint": false }`; the three proposal tools only
  while *The AI may propose writes* is on, with `readOnlyHint: false`.
- `tools/call` `{ "name", "arguments" }`: `{ "content": [{ "type": "text", "text": "…" }], "isError":
  false }`, the text compact JSON in English. A refusal by BACnetIO or the device is a result with
  `isError: true` and the reason as text, and so are arguments that do not fit (a missing or
  unknown argument, a number out of the schema's range, a bad search setting), so that the AI can
  correct them. While AI access is off every call is refused so: *AI access is off; switch it on in
  BACnetIO under Settings → AI access.*
  `initialize` and `tools/list` work while off.

JSON-RPC errors: `-32700` the body is no JSON; `-32600` no single JSON-RPC 2.0 message (a batch
array, an `id` that is not a string, number or `null`, an `id` without a `method`); `-32601` no such
method; `-32602` no such tool, or `arguments` that is not an object.

`bacnetio mcp` writes its lines in ASCII only: every other character stands as `\uXXXX`, so that no
console code page on the way garbles `°C` or `…`.

A list longer than an answer holds is cut, and the answer says so under `truncated`, by the list's
key: `"truncated": { "devices": { "shown": 500, "total": 1234 } }`. Lists hold at most 500 items
unless the table names another number; a property value of `object` at most 2000 characters, with
its own `truncated` in characters.

No tool writes, releases, acknowledges, restarts, sets a clock or changes communication; the
proposal tools only keep a write or release for the person. Each goes through the handler of the
route named, so the same checks, limits and queue apply.

| Tool | Arguments | Answer | Through |
|---|---|---|---|
| `status` | none | `version`, `mstp` and `sc` (built in), `connection` (`BACnet/IP`, `MS/TP`, `BACnet/SC` or `null`), `connected` (as in `GET /api/scan`), `site`, `search` state, `remembered_site` (the devices shown come from the remembered site), device count, devices being read, the object list run, held values | `/api/info`, `GET /api/scan`, `GET /api/object-lists` |
| `search` | as `POST /api/scan`: `subnet`, `address`, `networks`, `id_from`, `id_to`, `object_lists` | on the open connection only, which it never opens, changes or leaves: BACnet/IP with its adapter, port and BBMD, the joined MS/TP trunk or the SC network (there `subnet` and `address` are refused). Refused while no connection is open. The AI cannot choose them, so it never registers BACnetIO with a BBMD. It takes no `timeout_ms` or `retries`: on BACnet/IP it asks with the defaults and the devices' own values, on MS/TP and SC with those the open connection has. Waits for the search (at most 2 minutes), then the devices as `devices` with `notes`, `routers`, `refused`; refused while a search runs | `POST /api/scan`, `/api/mstp/search`, `/api/sc/search` |
| `devices` | as `GET /api/devices`, which it checks the same way: `text`, `network` (a list), `router` (a list), `vendor`, `address`, `id_from`, `id_to`, `state` (a list), `search` (a list); none without | `{ "search", "connected", "total", "last_search", "devices": [{ instance, address, network, mac, station, name, vendor, model, objects, object_list, no_answer, found, new, error }] }`; `total` is the site's, the filters apply before the limit of 500; `station` as in `GET /api/scan`; `found` and `new` as in `GET /api/devices`; `object_list` says what is wrong with the list, `no_answer` that the device answered the search but no request. With `connected` false, `hint` says to connect first, as the read tools then do | `GET /api/scan` |
| `read_device` | `device`; filters `type` (object type number), `name` (part of the name, any case), `status` (array of `alarm`, `fault`, `overridden`, `out of service`; a point with any of them); `offset` | waits for the reading (at most 2 minutes), then `{ device, state, points: [{ object, type, instance, name, value, units, status, error }], notes, total, next_offset }`: at most 500 of the `total` points the filters let through, from `offset` on; `next_offset` while more follow, with a `note`; while a reading still runs, offsets may shift between calls. A call with `offset` above 0 pages the last reading and sends nothing; without one, or after a failed one, it reads | `POST` and `GET /api/devices/{d}/read` |
| `object` | `device`, `type` (0 to 1023), `instance` | every property: `{ properties: [{ property, value, error }] }` | `GET .../objects/{t}/{i}/properties` |
| `priorities` | `device`, `type`, `instance` | `{ value, status, commandable, relinquish_default, priorities: [{ priority, value, held_by_bacnetio }] }`, the set ones | `GET .../objects/{t}/{i}` |
| `problems` | none | what *Site problems* shows: `points` (fault or alarm, then overridden or held, then out of service), `object_lists` that are incomplete or not read with `no_answer`, `devices_not_read`, the last 50 `alarm_messages` | `/api/site/points`, `/api/held`, `/api/events` |
| `alarms` | `device` | `{ device, alarms: [{ object, type, instance, name, state, unacknowledged }] }` | `GET /api/devices/{d}/alarms` |
| `request_log` | `device`, `problems` (only unanswered, refused or failed), `offset`, `limit` (1 to 200, 200 without; 0 is refused), all optional | with `device`: `{ device, requests: [{ at_ms, what, took_ms, failed, source }] }`, its request log (500 kept); without: the activity of all devices, `{ waiting, last_minute, entries }` as `GET /api/traffic` (5000 kept), the AI's own calls and the person's requests included, each with its `source`. The latest `limit`, oldest first, `offset` leaving out that many of the latest; with `total` and, while older ones follow, `next_offset` | `GET /api/devices/{d}/read`, `GET /api/traffic` |
| `read_property` | `device`, `type`, `instance`, `property`, `array_index` | as `POST /api/devices/{d}/read-property` | `POST /api/devices/{d}/read-property` |
| `trend` | `device`, `instance` (a Trend Log), `count` (1 to 1000, 100 without) | `{ columns, records, records_read, gaps, truncated }`, the latest `count` records; `truncated` here is the trend route's own: more than 20 000 records, the rest not read | `GET .../objects/20/{i}/trend` |
| `held` | none | `{ held, log }`: the values held as `/api/held`, the last 100 entries of `/api/log` | `/api/held`, `/api/log` |
| `propose_write` | `device`, `type`, `instance`, `property` (only `present-value`, the default), `value` (text or number, as `.../write` takes it), `priority` (1 to 16), `reason` (words, at most 1000 characters) | `{ id, state: "waiting", answer: "proposed, waiting for the person: …", lapses_after_minutes: 10 }`; writes nothing | `GET .../objects/{t}/{i}` (the object read to check it) |
| `propose_release` | `device`, `type`, `instance`, `priority`, `reason` (optional) | as `propose_write`; releases nothing | `GET .../objects/{t}/{i}` |
| `proposal_state` | `id` | `{ id, state }`, `state` one of `waiting`, `written`, `declined`, `lapsed`, `failed` (with `error`, the device's refusal) | — |

What the AI reads goes into what the page shows (docs/concept-ai-activity.md): a property a point
keeps (name, present value, units, status flags, description, state and binary texts, notification
class) read with `read_property` or `object` goes into the device's last reading, which `GET
.../points/last`, the site problems and the exports use; the whole `object-list` of the device
object read with `read_property` becomes the device's object list. A refusal, an error and one
element (`array_index`) change nothing. The same reads by hand (`POST .../read-property`, `GET
.../properties`) only answer, as before.

### The AI proposes a write

The AI never writes (docs/concept-ai-write.md). With *The AI may propose writes* on, it can propose
the write of one present value or the release of one priority; only the person carries it out, in
the page's write dialog behind the session unlock, through the write and release routes above.

- `POST /api/ai-access/proposals` `{ "on": true }`: the switch, off by default, kept in
  `ai-access.json` with AI access; answers as `GET /api/ai-access`. On only with this BACnetIO's
  `Origin` (`403` without), as a confirmation; off from anywhere. It acts only while AI access is
  on. Off, the proposal tools are missing from `tools/list` and refused (*The AI may not propose
  writes; …*), and the waiting proposals lapse.
- `proposals` in `GET /api/ai-access`: the proposals that wait, oldest first, `{ id, time, device,
  type, instance, object, name, kind: "write" | "release", value, priority, reason }`; `value` as
  the write route takes it, `null` for a release.
- `POST /api/ai-proposals/{id}/decline`: the person declines it; nothing is written. `204`; `403`
  without this BACnetIO's `Origin`, `404` and `409` as for a confirmation.

The server checks a proposal as it checks a write from the page and refuses it as a tool result
with `isError: true`: while the switch is off; when 5 proposals wait already; an object that cannot
be read or has no priority array (not commandable); another property than the present value; a
value of the wrong type for the object; a priority outside 1 to 16; a write without a reason. Any
argument the tool does not name is refused, so a proposal is always one value of one point: no many
points, restart, clock or acknowledgement. A proposal not decided within 10 minutes lapses;
proposals live in memory only and are lost at a restart. Ids count on from the start time in
microseconds, so an id of an earlier run is unknown (`there is no proposal …`), never another
proposal, as long as the computer's clock is not set back between the two runs. Nothing under
`/mcp` confirms or declines a proposal.

## Excel files

The lists as `.xlsx` beside their CSV (docs/concept-excel.md), with the same rows: the header bold,
frozen and filtered, numbers as numbers and times as Excel times. Each takes `?heads=` (a JSON
object of column heads and sheet names by their English names, such as `{"Device ID":"Geräte-ID"}`;
heads not given stay English), `?title=` (a line above the header) and `?offset_min=` (as for the
CSV). Heads of more than 80 characters, more than 100 of them, a title of more than 300 characters
or heads that are no JSON object of texts answer `400`.

- `GET /api/devices.xlsx`: the devices of the last finished scan; `?devices=4201,4202` only these, also for `site.xlsx`.
- `GET /api/devices/{instance}/points.xlsx`: the last reading of a device; `409` before one.
- `GET /api/devices/{instance}/points-priorities.xlsx`: the same with the priority arrays read now,
  as `points-priorities.csv`.
- `GET /api/site.xlsx`: the device list, then a sheet per device read, by device ID; `409` before
  any device was read.
- `GET /api/log.xlsx`: the log, as `log.csv` (the head `Proposed by` can be translated like the others).
- `GET /api/recording.xlsx`: the recording, as `recording.csv`.

## Plugins

Plugins (docs/concept-plugins.md, docs/concept-plugin-package.md, docs/plugins.md) are kept in the
data folder, each in its own folder `plugins/<id>/` with its `manifest.json`, its store beside it as
`plugins/<id>.store.json`. Without a data folder every request answers `409` `plugins need a data
folder`. Plugins kept by an earlier version as `plugins/<id>.bacnetio-plugin.html` move into their
folder at the start, with their store and on/off state.

- `GET /api/plugins`: `[{ "id": "check", "name": "Site check", "version": "1.0.0", "api": 1, "description": "…", "entry": "index.html", "icon": "icon.svg", "on": true, "files": "/api/plugins/check/files/<token>/" }]`,
  by name. `icon` is there only when the package names one (an `.svg` of the package, served under
  `files` also while the plugin is off). `files` is where the plugin's files are served; its token is new at each start and only
  given here, to BACnetIO's own page.
- `POST /api/plugins` with the plugin file as the body, up to 8 MB: a package (a ZIP, told by its
  first bytes) or a single page. Checked whole before anything is kept (docs/plugins.md lists the
  checks), then unpacked beside the plugin's folder and put in its place in one step; installed and
  switched on, answers the plugin as above. `400` with the reason when it is not a plugin BACnetIO
  can run (`not a bacnetio plugin: manifest.json is missing`, `the package holds a path outside
  itself: ../x.js`, `the package is too large: more than 32 MB unpacked`, `a file of this type is
  not allowed: run.exe`, `the plugin's icon icon.svg is larger than 32 KB`, a wrong description, another API version). `409` when the id is taken:
  `{ "error": "plugin Site check 1.0.0 is installed already", "plugin": { …the new one… } }`.
  `POST /api/plugins?replace=true` replaces it; a refused package leaves the old one as it was.
- `POST /api/plugins/{id}/switch` `{ "on": false }`: switch off or on.
- `POST /api/plugins/{id}/remove`: remove the plugin's folder and its store.
- `GET /api/plugins/{id}/files/{token}/{path}`: a file of the plugin's package, such as
  `/api/plugins/check/files/<token>/texts/de.json`, by its type (`text/javascript`, `image/svg+xml`, …),
  with `X-Content-Type-Options: nosniff`, `Access-Control-Allow-Origin: *` (fonts and module
  scripts from the frame's opaque origin) and the policy `sandbox allow-scripts; default-src
  'none'; script-src 'unsafe-inline' http://<host>/api/plugins/<id>/files/<token>/; …;
  connect-src 'none'`: the page runs its own scripts, styles, pictures and fonts and reaches
  nothing. Only this route takes `Origin: null`, the sandbox's origin, and only with the token: a
  page elsewhere can frame BACnetIO's address too, but cannot guess it. `404` without the valid
  token, whatever else (not even whether the plugin is there or on); with it, `400` for a path out
  of the folder, `404` for a file that is not there or of another type, `409` while the plugin is
  switched off.
- `GET /api/plugins/{id}/page`: the plugin's entry page, as `files/` serves it, to BACnetIO's own
  page only (no `Access-Control-Allow-Origin`).
- `GET /api/plugins/{id}/store` and `POST` with JSON (up to 1 MB): the plugin's own store,
  `null` until it saved something.

`404` `no plugin … is installed` for an unknown id.
