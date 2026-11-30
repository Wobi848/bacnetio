<img src="assets/logo.png" alt="" width="96" align="right">

# bacnetio

BACnet browser that finds devices reliably, also without administrator rights, and says in plain
words why when it cannot. Work in progress; see [docs/concept.md](docs/concept.md).

## Download

[Releases](https://github.com/Wobi848/bacnetio/releases/latest): `bacnetio-windows-x86_64.exe`,
`bacnetio-linux-x86_64` and `bacnetio-android.apk`. Nothing to install: start the program, and its
window opens. On Android, allow installing from this source.

## Usage

`bacnetio` without a command starts the local web server on http://127.0.0.1:8081/ and opens the
page in a window of its own, without address bar and tabs: with Microsoft Edge or Google Chrome on
Windows, with Google Chrome or Chromium on Linux (`google-chrome`, `chromium` or `chromium-browser`
on the PATH), in the browser's normal profile, so the settings stay as in a tab. Without one of
them, on macOS, or when the browser does not start, the page opens in a tab of the default browser,
and the console says so. `--tab` always opens a tab in the default browser, `--no-browser` opens
nothing. A second start opens the running bacnetio again. Closing the window leaves bacnetio
running; it quits when its console is closed. Started by double click on Windows, the console is
minimised to the taskbar once the window shows the page. Further flags: `--web-port`, and
`--data-dir` for the write log, recording backup and references.

The interface follows mbusio's: a navigation pane with the site, the search settings, a search across the
site, the devices as a tree and the areas, a title bar of one line with the one next step, the table with
its details beside it once a point or a device is chosen,
a status bar (on a phone the areas, *Settings* and *Help* fold into one *Areas* button with the current
area's name, and the views of a point list into a select field), light and dark theme, the system's language (English, German, French, Italian or
Spanish), keys `1`–`6`, `/`, `?` (help), arrows. Rows are chosen as in a file manager: click, Ctrl+click, Shift+click or
Shift+arrow, Ctrl+A for all shown, Esc to clear; a right-click (or Shift+F10) opens the menu of what can be done there,
F5 reads the open device again, F2 changes the value of the chosen point, Ctrl+C copies the chosen rows for a
spreadsheet. A double click or Enter opens a device or a point.

- **Devices**: the devices in the navigation pane beside the table of what is chosen in them, and its details. A device's
  title bar names its points, the time of the last reading, address and vendor, with *Read again* and *More …*; the list
  has its search (Ctrl+F), the views and *Object types ▾*, and can be grouped by object type under *More → Grouping …*. With
  the site chosen, the table is the device list: Who-Is plus every address asked directly; plant subnet (VPN), BBMD, port and a
  device ID range under *Search settings* in the navigation pane; routers and their networks, diagnosis in plain words (one line each, the technical text behind
  *Details*, *Hide* puts them into the status bar until the next search; a refused search keeps the list
  and says why above it). Large or
  slow sites are searched in parts: *Only networks* (numbers and ranges such as `166, 170-175`, up to 64 networks behind
  routers, one Who-Is each) and *Only this IP or router* (on BACnet/IP only). The search finds the devices, their names
  and networks and stops: the column *Objects* says *not read* until a device is opened, which reads its list, and such
  a device is not offline. *Read the object lists during the search* (off by default, remembered in the browser) reads
  every list in the same search. *Read object lists …* above the device list reads them after the search, in the
  background: *Of all devices* or *Of the selected devices*, eight devices at a time over BACnet/IP and one at a time on
  each MS/TP bus, with the pause set under *Object list*. The status bar says how far it is (*Object lists 7 of 20*)
  and stops it; the column *Objects* counts up. A stop keeps what was read, and the next run goes on where each list
  stopped; complete lists are not read again. Opening a device during the run reads its list first. A search of a device ID range, networks, an IP or a router adds to the site's devices: those it finds
  are updated, the others stay; a line above the list says so, and a search with all narrowing fields empty
  searches anew and drops devices that are gone. Device IDs, networks and object lists work the same on MS/TP and BACnet/SC. The chosen
  device's facts (vendor, firmware, clock …) beside the list, its clock set to this computer's
  time. In a device's point list its device data (facts, alarms, request log, commands, BBMD tables,
  clock, ID) open beside the points with a click on the device in the navigation pane, with *More →
  Device data* or from the context menu, and close with *Close* (on a phone *← Back*) or Esc. Each device's object count shows once its list is read: from the search with the switch on, by *Read object lists …*, else when
  the device is opened. A device the search does not reach
  opens by its IP address. For slow devices, such as on a busy MS/TP trunk, the search settings
  take a timeout and retries, and a device keeps its own under *Waiting for answers* in its details.
  *Send one ReadProperty* in the details reads one property of one object, by default the device's
  name, and shows the answer or the refusal and how long it took: it tells a device that does not
  answer from one that does not take ReadPropertyMultiple.
  *Object list* in a device's details reads its list on its own: entries read of all, a pause
  between requests for a slow bus, *Stop reading the list*, and *Continue object list* goes on
  after the last entry read instead of starting again. *Read object list again* keeps the complete
  list until the new one is complete. On MS/TP the list is asked for entry by entry from the start.
  A device that answered the search but whose list stopped is never shown offline: the tree and the
  device list show a chip with the entries read, such as *97 / 118*, or *not read*, with the whole
  sentence (*List incomplete: 97 of 118*) and the reason as its tooltip; the details and *Site
  problems* say it in full. Reading a device takes a list that is already complete and reads only
  the values; only *Read object list again* asks the device for the whole list once more. A site
  opened from memory keeps only the number of entries, so its first reading asks for the list. The number of entries
  of every list read is kept with the site.
- **MS/TP** (Windows and Linux): a USB RS-485 adapter on an MS/TP trunk, chosen under *Search
  settings*. bacnetio first listens, sending nothing: the trunk's speed, the stations on it, a free
  address. Then it joins the trunk and searches it; its devices are read, written and recorded as
  on IP. *Leave the trunk* in the navigation pane frees the port. On Linux the user must be in the group
  `dialout` once.
- **BACnet/SC** (every platform): a plant whose devices talk through a hub over TLS, chosen under
  *Search settings*. Enter the hub's address and the site's three files: its CA, bacnetio's
  certificate and its key, as PEM, DER or one PKCS#12 file, each checked in words (valid until,
  not from this CA, key does not match, needs its password). Then the devices on the SC network
  are read, written and recorded as on IP; *Leave the SC network* in the navigation pane ends it. The files
  are kept for the next start, the key readable only for you; *Settings* forgets it again.
- **A device** under *Devices*, its points: grouped by plant part where the names are paths (`/21/000/00/00/HZ_Kessel.01/temp`),
  otherwise by kind; search, filters for faults, overrides and changes since a saved reference,
  CSV, a page to print, a comparison with another device by point name, one property changed at
  many points at once behind the unlock. The chosen point beside the list: value live (COV where offered), state texts, who holds it
  (priority array), write and release after unlocking, every property, trend logs as chart and CSV.
- **Recording**: chosen values every 5 s to 1 min as charts and CSV, backed up every minute.
- **Capture for Wireshark** (*Settings*): bacnetio's own BACnet traffic as a pcapng file, without
  installing anything; on MS/TP every frame on the trunk.
- **Site problems**: everything faulty, in alarm, overridden or out of service across the devices
  read, devices whose object list is incomplete or not read, and a search across the site in the
  navigation pane. A device that answered the search but not requests says so, with what to try: a longer
  timeout, smaller requests, and behind a router that it may not pass directed requests.
- **Watch list**: points across devices with their values live.
- **Held by you**: values you still hold, also after a restart, with their unit and priority; every
  write, with the device's reason where it refused, also as CSV; leaving the site with what you
  hold released.
- **Exports**: device list and points as CSV and as Excel files, also with priorities; the whole
  site in one Excel file; EDE files with state texts, per device or for the whole site. A device's points as a page to print or save as PDF, with the
  list's filter.
- **Sites**: each site searched is kept, named by you, opened again, saved to and read from a file;
  its points grouped by the paths in their names or by your own pattern.
- **Help**: guides for the usual tasks in the program, under *Settings* in the navigation pane or with the
  key `?`; each names the buttons as the interface shows them and leads to the first step.
- **Extensions**: plugins installed from one file each under *Settings → Extensions*; each gets a
  page in the navigation pane and can mark devices and points in the lists. A plugin reads only, it can
  never write to the plant. Writing a plugin: [docs/plugins.md](docs/plugins.md).

A reload keeps the area, the search result, the open device and the search settings. A changed
adapter address, a VPN coming up or a cable plugged in shows without a restart. Starting bacnetio
a second time opens the one already running. Rows are chosen as in a file manager (click, Ctrl+click,
Shift+click, Ctrl+A); *Watch* and *Record* stand in the details, for several chosen points as *Watch
all* and *Record all*.

The user interface lives in `web/` (plain HTML, CSS and JavaScript, no build step); the JSON API it
uses is described in [docs/api.md](docs/api.md).

To try it without a plant: `cargo run --example simulated_plant -- <IP>` starts a simulated device
on that address; `simulated_controller` is one named by paths with about a hundred points, and
`simulated_commands` a controller whose outputs are held at several priorities. They have to run
on another machine or network namespace than bacnetio, because two programs on one host cannot
both use port 47808 properly; the browser tests run them on loopback addresses with port 47809.
On Linux, `cargo run --example simulated_mstp -- [station]` is an MS/TP device on a
pseudo-terminal: it prints the terminal's name (`/dev/pts/7`), which bacnetio opens like a USB
RS-485 adapter. `cargo run --example simulated_sc -- <folder> [port]` is a BACnet/SC hub on
`wss://localhost:47443/` with a device on it; it writes the certificate files bacnetio needs into
the folder (`ca.pem`, `bacnetio.pem`, `bacnetio.key`, and the same with the password `demo` in
`bacnetio.p12` and `bacnetio-locked.key`).

```text
bacnetio interfaces                   list network adapters (* = used by default)
bacnetio scan                         find BACnet devices
bacnetio scan --no-sweep              Who-Is only, do not ask each address directly
bacnetio scan --csv devices.csv       also save the device list for Excel
bacnetio scan --range 1000-1999       only devices with an ID in this range
bacnetio scan --subnet 192.168.10.0/24  ask this subnet, e.g. a plant behind a VPN
bacnetio scan --network 36            only the devices on network 36 behind a router (1 to 65534)
bacnetio scan --network 166,170-175   only the devices on these networks (at most 64)
bacnetio scan --address 192.168.10.2  ask only this address, a device or a router
bacnetio read 1001                    read all data points of device 1001
bacnetio read --address 192.168.10.20 read the device at that address
bacnetio read 1001 --csv points.csv   also save the point list for Excel
bacnetio write 1001 ao:1 42.5 --priority 8   write a present value
bacnetio release 1001 ao:1 --priority 8      release it again
```

All commands take `--interface IP` (adapter), `--port` (default 47808), `--wait` (seconds for
Who-Is answers) and `--bbmd IP[:PORT]` (register as foreign device at a BBMD to reach devices in
other subnets).

Over a VPN, Who-Is does not arrive (VPNs do not pass on broadcasts) and the adapter's own subnet is
the VPN's, not the plant's. Choose the VPN adapter with `--interface` and give the plant's subnet
with `--subnet`, or register at the plant's BBMD with `--bbmd`; opening a device by address works
too.

`write` and `release` change one present value (objects as `ai ao av bi bo bv msi mso msv` and the
instance, or a type number). They use the same write log as the UI, so the UI lists values the
command line still holds.

`read` gets the object list and name, value, unit, status and description of every object. If
the device cannot send its object list in one piece, it is read in parts (32 entries per
ReadPropertyMultiple, one by one only without it); if it cannot
handle ReadPropertyMultiple, values are read one by one. The output says when that happened.

`scan` sends a Who-Is broadcast, then asks every address of the subnet directly (up to /22).
Direct answers get through the Windows firewall even when broadcast answers are dropped, which
is the usual reason other tools find nothing without administrator rights.

`scan --network`, `--address` and `--range` narrow the search like the web search does, for large or
slow sites such as an MS/TP trunk behind a router: the Who-Is goes to those networks, one after
another, or to that address only (a router at the address and the devices behind it are listed),
and `--range` limits the device IDs. `--network` takes numbers and ranges separated by commas, up to
64 networks. Networks or one address, not both; the subnet sweep is then left out, so `--no-sweep` and
`--subnet` are refused with them. `scan` never reads object lists, so there
is no option for that; `read` does.

### New versions

Once a day bacnetio asks GitHub whether a newer release is out and, if so, shows a link to it in
the navigation pane. GitHub sees the computer's internet address, nothing else; bacnetio never downloads
or installs anything by itself. *Settings → Version* switches the check off, and then bacnetio
does not go online at all. Without internet, as on most plants, nothing is shown.

## Build

```sh
cargo build --release
cargo test
node --test tests/web/*.test.js   # UI logic, no browser needed
```

To try the UI without a plant, run `cargo run --example simulated_plant` on another machine or in a
network namespace (see Usage).

Windows and Linux binaries of any commit: GitHub Actions → Build → Run workflow, then download the
artifact. A tag `v…` builds them and publishes a release.

Windows binary locally on Linux, without MinGW: install [zig](https://ziglang.org) (e.g.
`pip install ziglang`) and `cargo install cargo-zigbuild`, then

```sh
cargo zigbuild --release --target x86_64-pc-windows-gnu
```

## Android

The app in [android/](android/README.md) runs the same program with the same UI on a phone.

## Protocol stack

BACnet encoding, transactions, segmentation and the BACnet/IP transport come from
[rusty-bacnet](https://github.com/jscott3201/rusty-bacnet) (MIT), pinned to an exact version.
Discovery strategy, fallbacks and diagnosis are bacnetio's own (concept section 5.5).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md); security problems please as described in
[SECURITY.md](SECURITY.md), not as a public issue.
