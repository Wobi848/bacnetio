# BACnetIO manual

Every function in detail. The short overview is in the [README](../README.md); the guides in the
program (key `?`) lead through the usual tasks step by step.

- [Starting](#starting)
- [The screen](#the-screen)
- [Searching](#searching)
- [Object lists](#object-lists)
- [Slow devices](#slow-devices)
- [MS/TP](#mstp)
- [BACnet/SC](#bacnetsc)
- [A device and its points](#a-device-and-its-points)
- [Choosing rows and keys](#choosing-rows-and-keys)
- [Site problems, watch list, recording](#site-problems-watch-list-recording)
- [Writing and held values](#writing-and-held-values)
- [Exports and sites](#exports-and-sites)
- [Capture, help, extensions](#capture-help-extensions)
- [New versions](#new-versions)
- [Command line](#command-line)
- [Simulators](#simulators)
- [Windows binary on Linux](#windows-binary-on-linux)

## Starting

`bacnetio` without a command starts the local web server on http://127.0.0.1:8081/ (another free
port when 8081 is taken) and opens the
page in a window of its own, without address bar and tabs:

- **Windows:** Microsoft Edge or Google Chrome.
- **Linux:** Google Chrome or Chromium (`google-chrome`, `chromium` or `chromium-browser` on the
  PATH).
- **Otherwise** (none of them, macOS, or the browser does not start): a tab of the default browser;
  the Messages view says so (see below).

The window uses the browser's normal profile, so the settings stay as in a tab.

- A second start opens the running BACnetIO again.
- Closing the window leaves BACnetIO running. **On Windows** there is no console window: BACnetIO
  shows an icon in the notification area (possibly under the ^ arrow until you pin it), also when
  an AI program started it with `bacnetio mcp`. The tooltip names the address. Double click on the
  icon, or *Open BACnetIO* in its menu, opens the window again; *Show messages* opens it at the
  Messages view; *Quit BACnetIO* ends the program. The menu is in the language of Windows. There is
  no autostart; put a shortcut in the Startup folder if you want one.
- *Quit BACnetIO* quits at once when nothing runs. When a search, a reading, a reading of object
  lists, a recording or a capture runs, or when values written by BACnetIO are still held, it names
  them and asks first; the button *No* is the default. Held values are not released by quitting;
  they stay in the device until you release them in the page.
- **Linux and macOS** keep the terminal: the program quits when its terminal is closed or with
  Ctrl+C.
- **Messages:** what BACnetIO tells you besides its pages (where it listens, notes and warnings such
  as a write log that cannot be saved) is in the drawer of the status bar, in its second view
  *Messages* beside *Activity*, newest at the bottom, with *Copy* and *Save as file*. A warning you
  have not seen yet shows as a small *● Messages* mark in the status bar. The same lines are kept in
  `bacnetio.log` in the data folder (cut at 1 MB; the older one is `bacnetio.log.1`), which also
  holds an error before the page exists. On Linux and macOS they are printed in the terminal too.
- A reload keeps the area, the search result, the open device and the search settings, also those typed but not yet searched with.
- A changed adapter address, a VPN coming up or a cable plugged in shows without a restart.
- **A page left open follows what happens outside it.** When BACnetIO ends (closed, crashed,
  killed), a red notice above the page says that it is not running and that what is shown is old;
  it stays until BACnetIO answers again, and one missed answer is not yet an end. When BACnetIO hangs
  (it still runs but gives no answer), the notice says that instead, after about 20 seconds; should it
  stay, end BACnetIO and start it again. When BACnetIO is
  started again, the page loads everything anew and stays where it is: the same area, the open device
  if the new start still knows it, the filters, open menus and what you were typing. What rested on
  the old start closes: the unlock for changes, every question about writing, releasing or leaving,
  a change of many points (a running one ends and says how many points it wrote) and the open point; the values on the page keep the time they were read, and nothing is asked of the plant until
  you ask. If another window shows another site, the page shows that site too, once its search is over. Alarm messages devices send
  by themselves, values held, the log, the recording and the sites changed in a second window (or
  by an AI program after your confirmation) show in the first one within seconds, also the count at
  *Problems*. A page in a background tab or a minimised window asks for nothing and catches up when it
  is in view again. A redraw caused from outside waits while a list field is open (or was touched a moment ago) or the
  pointer is on a chart. *Release* in the list of held values goes to the value it stands at; one already released
  in another window is told, and nothing else is released instead.

| Flag | Effect |
|------|--------|
| `--tab` | always a tab in the default browser |
| `--no-browser` | open nothing |
| `--web-port N` | another port than 8081 |
| `--data-dir DIR` | folder for the write log, recording backup and references |

## The screen

The layout:

- **Navigation pane** (left): the site, the search settings, a search across the site, the devices
  as a tree (routers and their networks, the plant parts of a device; a click on a device's name
  or its arrow expands and collapses it, the name also opens it), then *Site problems*,
  *Watch list*, *Recording*, *Held by you*, and *Settings* and *Help* last.
- **Title bar**: one line with the title, its facts and what acts on the page: on the device list
  *Device by IP …*, *Read object lists …*, *Export ▾* and the next step *Search again*; on a
  device's points *Read again*, *Live values*, *Compare ▾*, *Export ▾* and *Device data*; on *Held by
  you* and *Recording* *Export ▾*. Controls that act on the list stand above the list.
- **Table**: the device list or a device's points, with the details beside it once a row is
  chosen. From 1200 px the details of a point have the button *Close* at their top; `Esc` closes
  them too (it first clears the choice of rows). The list then takes the whole width. A closed column
  stays closed while you move through the points with the arrow keys; a click
  on a point, Enter on a chosen point or *Open* in the context menu brings it back. A reload of the page opens the details again with the next point you click. Drag the edge
  between list and details to set the column's width (280 to 640 px; the list keeps at least
  360 px), or focus the edge with Tab and use the left and right arrow keys; a double click
  returns to the automatic width. The width is kept in this browser. Texts in the details wrap
  instead of being cut, and no field runs out of the column. On a phone the details cover the list
  as before, with *← Back*; a phone in landscape (441 to 999 px) fills the window the same way.
  On the device list a chosen device shows *Open data points* below its name in its column (Enter or a
  double click do the same). Where the column does not stand beside the list (window narrower than 1200 px)
  a click only chooses; with one device chosen the title bar has *Device data* (its column with facts, alarms and commands) and *Open data points* left of *Search again*, which stays where it is.
- **Status bar**: what is running, hidden notes, the connection. A click on it, its button
  *Activity* (German *Aktivität*) or the key `T` opens the activity drawer.

Light and dark theme; the system's language (English, German, French, Italian or Spanish).
*Settings* is one list in groups, in the order of use: *Look*, *Program*, *Extensions*, *AI access*
and *Tools*. Each row has its name on the left, its control on the right and one short hint; the
long explanations are behind *More about this ▸*. They are open the first time and then stay open or
closed as you left them, in this browser. From a window 1000 px wide a list of the groups on the
left jumps to a group and marks the one in view; on a phone the groups follow one another.
Under *Settings → Look*: the theme (*Automatic* follows the system), the accent colour and the
background of the theme shown, *White*, *Grey* or *Warm* when light, *Navy*, *Graphite* or *Black*
when dark. Each theme keeps its own background. In the light theme the navigation pane is light
too; in the dark theme it stays dark.

On a phone the areas, *Settings* and *Help* fold into one *Areas* button with the current area's
name. The views of a point list become a select field there, and wherever their buttons do not fit.
Before the first search the head with the site, the adapter and the site search stands open; a tap on
it folds it. The status bar breaks into lines, so every chip can be reached. The Android back key
steps back one thing at a time: an open context menu, then the Activity drawer (also with a field of
it focused, where `Esc` leaves it open), the details, the device. On a touch screen buttons, removable
chips, tick boxes, menu entries, file buttons and the head of the sidebar are at least 40 px high; the search settings do not open the keyboard by
themselves; a tap on a chart shows the value at that place until the next tap elsewhere, a sideways drag zooms a chart that zooms
with the mouse, and a vertical drag scrolls the page.

In a window under 1000 px wide and up to 600 px high (a phone on its side, a page zoomed to 200 % on
a 1366 × 768 screen) the page scrolls as a whole, so the list is not squeezed between the head, the
title bar and the status bar; the status bar stays at the bottom. Text marked with the mouse in the
details is held: a redraw by a poll waits until the marking is gone (at most 15 seconds). Rows of
the site search, of *Site problems* and of the watch list are reached with `Tab` and opened with
`Enter` or `Space`. A language or look chosen in one window is taken over by every other window of
the same browser; where the browser keeps no storage (full, or blocked in a private window) the
choices hold only until the page is reloaded.

### Activity

What BACnetIO asks the devices, live. A click on the status bar, its button *Activity* or the key
`T` opens a drawer from the bottom, about a third of the window high; drag its top edge to resize
it (kept in this browser, as is whether it is open). *Close*, `Esc` or a second click on the status
bar shuts it; `Esc` first closes an open menu or dialog and clears the choice of rows, and only then
the drawer, and does nothing to it while you type in a field. On a phone it covers the screen like
the details. While it is open the page asks the
server about twice a second; shut, it asks nothing.

- The head says what waits now, per device (which one holds things up), and how the last minute
  went: requests *ok* and *problems*.
- A line is one request to a device: time, who asked (*Source*), device, service and what it asked,
  how long it took (or has waited so far) and what came of it in words: *ok*, *no answer, asked
  again (2 of 3)* while it still asks, else how it failed (see [When a request fails](#when-a-request-fails)). Problems
  stand in red. A search shows its Who-Is with the I-Am it brought, and COV notifications come as
  one line per device and minute. The last 5000 entries (requests, searches, COV counts, the AI's
  calls) are kept in memory, whether the drawer is open or not; once older ones were dropped, the
  head says *Older requests are no longer kept*.
- *Source* says who asked: *AI* for a call of the AI over [AI access](#ai-access), *By hand* for
  what your click or key caused (also what runs on after it, such as a reading or a search), and
  *Program* for what BACnetIO does on its own (asking known devices again, COV notifications).
- A call of the AI is one row of its own in the colour of the AI chip: the tool (`read_property`)
  with its name (*Read property*), how many requests it sent, how long the whole call took and what
  came of it (*ok*, *error: …*, *partly: 3 of 40 failed*, *running* while it runs). Its requests
  stand indented below it. A call with more than 5 requests is folded to its row; a click or
  `Enter` on the row opens or folds it. A call with a failed request is open from the start, and
  counts as a problem, so *Only problems* finds it.
- A click on a line opens its device; the context menu and `Ctrl+C` copy the line for a message to
  a colleague, on a call of the AI the call with all its requests.
- *All devices* chooses one device (preset to the open one); *Only problems* hides the rest; *Only
  AI* shows only the AI's calls with their requests, and works together with the other two;
  *Pause* freezes the list while the counts go on; *Clear* empties it.
- *Save as Wireshark file …* leads to the capture in *Settings*, which has every frame.

## Searching

With the site chosen, the table is the device list. A search sends a Who-Is and also asks every
address of the subnet directly (up to /22): direct answers get through the Windows firewall even
when broadcast answers are dropped.

After a start, the devices of the last site show as remembered, and BACnetIO connects nothing by
itself: the navigation pane says *not connected* until you search again. It says the same after you
leave an MS/TP trunk or a BACnet/SC network. A search that finds devices keeps them as a site, on
BACnet/IP, MS/TP and BACnet/SC alike.

Under *Search settings* in the navigation pane:

- **Plant subnet** for a plant behind a VPN, **BBMD**, **port**. When the computer reaches the BBMD,
  or without one the plant subnet, over another adapter than the chosen one, a line below the adapter
  says so: the answers would not arrive. **Switch adapter** chooses the right one; BACnetIO never
  switches by itself. The same line stands above the device list after a search that found no device
  or whose devices did not answer; it names what that search ran with, so changing the settings
  afterwards does not change it.
- The group **Narrow the search**:
  - **Only networks**: numbers and ranges such as `166, 170-175`, up to 64 networks behind routers,
    one Who-Is each.
  - **Only this IP or router** (BACnet/IP only): a device, or a router with the devices behind it.
  - **Device IDs from** and **to**.
- The group **Slow devices**:
  - **Read the object lists during the search** (off by default, remembered in the browser).
  - **Timeout** and **Retries**.

The two groups are closed while nothing in them is set. When something is set, the group is open
and its title names it (*Narrow the search · networks 166, 170-175*, *Slow devices · timeout 5 s,
lists read*). Opened or closed by hand, a group stays so while the dialog is open. The explanations
under the fields are hidden at first: *Show explanations* in the head of the dialog shows them all,
and this browser remembers the choice. *Cancel* and *Search with these settings* stay at the bottom
of the dialog while the fields scroll.

What the search does:

- A device behind a BACnet router shows its station address as its network writes it (IP:port on
  BACnet/IP, *MS/TP station 5* on a trunk, else the MAC in hex) in the column *Address*; its network
  number stands in the column *Network* (on a phone before the station), and the router that
  reaches it in the tooltip of the address. *Device data* has router,
  network and station address as separate fields; the MAC in hex shows when the pointer rests on
  the address. The kind of a network behind a router is not asked: six octets are taken for IP:port.
- It finds the devices, their names, networks and routers, and stops. The column *Objects* says
  *not read* until a device is opened; such a device is not offline.
- A search of a device ID range, networks, an IP or a router **adds** to the site's devices: those
  it finds are updated, the others stay. A line above the list says so.
- A search with all narrowing fields empty searches anew and drops devices that are gone.
- Device IDs, networks and object lists work the same on MS/TP and BACnet/SC.
- A device the search does not reach opens by its IP address (*Device by IP …*).

Notes above the list (port taken, firewall, self-assigned address, duplicate device ID …) are one
line each: what happened and what to do.

When two or more devices answer with one device ID, the note names the ID and every place it
answers from (*Details*): the address, and for a device behind a router the router, the network and
the station as the list writes it (*10.0.0.5 → 132:MS/TP 3*). The search tells of it whether the
devices answered the broadcast, were found by asking each address, or sit behind one router or
several. Both devices stay in the list, but BACnetIO works with **one device per ID**: the first row
of the list (the lowest address). Every reading, live value, recording, object list and write by
that ID goes to it, so a value you read and a value you write always belong to the same device;
opening the other row opens that same device, and the note says which address it is. Give each
device its own ID on the plant, then search again. A device that only took another address since the
last search is no duplicate.

One station of one network that two routers both reach (the same network number and station behind
two routers) is not told as two devices: the note about a network behind several routers says it.

All BACnet routers that answered share one line, each network with the number of routers that
reach it (*6 routers: network 42 (5), network 132 (1)*); *Details* lists every router with its
networks. When several routers name the same network, a warning of its own says so (*Network 42 is
behind 5 routers: the network number is probably used twice*), with the router addresses in its
*Details*. Each device is still asked through the router it answered through, so two devices with
the same MAC behind two routers are two devices.

- *Details* shows the technical text.
- *Hide* moves them into the status bar until the next search.
- A refused search keeps the list and says why above it.

### Filtering the device list

The field *Search devices* finds words in name, vendor, model, device ID and address. Beside it,
*Filters* opens a panel (title on top, *Reset filters* and *Close* always in view); each filter set stands as a chip above the list, which removes it, and
*Reset filters* clears the filters and the search text. Filters act at once and never send anything
to the plant.

- *Network* and *Router*: tick the networks or routers of the site, with the number of devices;
  *Not routed* takes the devices on the local network. Offered only when devices are behind
  routers; then the list has a column *Network* between *ID* and *Address*, which sorts like the
  others, and *Address* shows only the station of a routed device (its router and network stand in
  the tooltip, and on a phone in front of the station).
- *Vendor or model*, *IP address or range* (`192.168.10.20`, `192.168.10.10-192.168.10.50`,
  `192.168.10.0/24`; a routed device has its router's address; not on MS/TP or BACnet/SC) and
  *Device ID from / to*.
- *State*: *answers* or *does not answer* (it answered Who-Is but no request, or none of its
  details could be read), *objects read* or *not read* (an incomplete list counts as not read),
  *with alarm or fault* (a point read from the device has the flag; devices whose points are not
  read cannot match, and the panel says how many there are). Ticking both of a pair cancels it.
- *Last search*: *found* or *new*.

Ticks within one filter are *or*; different filters, the search field and the switch are *and*.
Sorting never changes what is shown. A line above the list says how many are shown (*3 of 60
devices (search network 42, filtered)*).

**The result of the last search.** After a search narrowed to networks, an address or an ID range,
the list stands on *Only the result of the last search*; *All devices* shows the whole site. The
two buttons appear only when the last search did not find every device. A device is *new* when it
was not in the site just before that search (the first search of a site marks nothing; a device
that dropped out of a search of everything and came back is new again); under *All devices* the
devices of the last search are marked *found*. A device opened with *Device by IP …* counts as
found. A page loaded again or a site opened starts on *All devices* without filters: filters are
not kept.

**What follows the filters.** *Export ▾* (device list as CSV and Excel, the whole site as Excel,
EDE with its state texts) and *Read object lists …* take the shown devices while some are hidden:
the export menu has the tick *Only the 12 shown devices*, on; off exports everything, and *Read
object lists …* offers *Of the shown devices* first. The EDE and site exports read only the devices
they export. *Of the selected devices*, `Ctrl+C` and *Copy object ID* take the chosen devices that
are shown; a hidden device stays chosen. The tree in the navigation pane, *Site problems*, the
watch list and the search across the site do not follow the filters.

## Object lists

*Read object lists …* in the title bar of the device list reads the lists after the search, in the background:

- *Of all devices* or *Of the selected devices*.
- Eight devices at a time over BACnet/IP, one at a time on each MS/TP bus, with the pause set under
  *Object list*.
- The status bar says how far it is (*Object lists 7 of 20*) and stops it. The column *Objects*
  counts up.
- A stop keeps what was read; the next run goes on where each list stopped. Complete lists are not
  read again.
- Opening a device during the run reads its list first.

*Object list* in a device's details reads its list on its own:

- entries read of all, and a pause between requests for a slow bus;
- *Stop reading the list*, and *Continue object list* goes on after the last entry read;
- *Read object list again* keeps the complete list until the new one is complete.

The whole list is asked for in one read first where the device can send it (it segments, or the list
fits in one answer), also on MS/TP. When that fails it is read in parts; on MS/TP entry by entry.
An entry that gets no answer does not end the list: it is asked again at the end. If it still gets
none, the device is read with the objects that came, and the points say how many entries are
missing; the next reading asks them again.

**Object counts** are the entries of the object list, the device object included, everywhere: the
device list, the tree, the object list in the details, the command line, the AI access and the
exports, as other BACnet tools count them. A controller with 13 points shows 14 objects. The point
list shows the points without the device object, whose data are under *Device data*.

A device that answered the search but whose list stopped is never shown offline. The tree and the
device list show a chip with the entries read, such as *97 / 118*, or *not read*, with the whole
sentence (*List incomplete: 97 of 118*) and the reason as its tooltip; the details and *Site
problems* say it in full.

Reading a device takes a list that is already complete and reads only the values; only *Read
object list again* asks the device for the whole list once more. The number of entries of every
list read is kept with the site; a site opened from memory asks for the list at its first reading.

## Slow devices

- The search settings take a **timeout** and **retries**, such as for a busy MS/TP trunk; a device
  keeps its own under *Waiting for answers* in its details. Without a value a request waits 2 s
  over IP and BACnet/SC and is sent once more; on an MS/TP trunk it waits 5 s and is sent twice
  more (three tries). Behind an IP router an MS/TP device waits as IP does: one that takes longer
  than about 4 s to answer needs a longer timeout of its own.
- Requests are sized to what the device takes in one answer, also where it says it can send
  segments, and a size that got no answer is halved; the size that worked is kept for the device
  until the connection changes. After four answered requests of that size the next larger one is
  tried again, so that one lost packet does not slow the whole session; a size that got no answer
  twice is left alone. Only the properties an object type has are asked (no units of a
  binary value, no value of a file). One request without an answer does not end the reading.
- *Send one ReadProperty* in the details reads one property of one object (by default the device's
  name) and shows the answer or how it failed and how long it took. It tells a device that does not
  answer from one that does not take ReadPropertyMultiple.
- A device that answered the search but not requests says so in *Site problems*, with what to try:
  a longer timeout, smaller requests, and behind a router that it may not pass directed requests.

## When a request fails

The interface, the request log, the AI access and the command line name a failure the same way:

- *no answer (after 2 tries, 4.0 s)*: nothing came back. Where only the fact matters, *no answer*.
  A write, release or change of a property that gets no answer says *it is not known whether the
  device took the change*: the device may have taken it and lost the answer, so read the point
  again before writing a second time.
- *refused by the device (reject: …)* or *(abort: …)*: the device turned the request down as a
  whole, for example a service it does not have. An *abort: buffer overflow* reads the same also
  where BACnetIO's own BACnet library gave up on an answer too large for it.
- *error from the device: property / unknown-property*: the device answered with an error class and
  code, for example that the object does not have this property.

The request log of a device keeps the raw code (such as *BACnet abort: reason=10*) in the tooltip
of *failed*. Words that are otherwise only a tooltip (why a request failed, what an extension
found, what differs in a comparison, why a COV was refused) also show when you tap them, as a
short message at the bottom; the mouse keeps its tooltip.

## MS/TP

Windows and Linux, with a USB RS-485 adapter on an MS/TP trunk, chosen under *Search settings*.
The list of ports follows what is plugged in while the settings are open; an adapter just plugged in
is chosen.

1. BACnetIO first **listens**, sending nothing: the trunk's speed, the stations on it, the free
   addresses and one proposed for BACnetIO.
2. Then it **joins** the trunk and searches it. **Max_Master** is the highest address BACnetIO
   polls for, to let other masters into the token ring: 1 to 127, at least BACnetIO's own address.
   It is filled in with what the stations poll up to where listening showed that, else 127. Set it
   too low and masters above it may be left out. Its devices are read, written and recorded as on IP.
3. *Leave the trunk* in the navigation pane frees the port.

While BACnetIO is on a trunk, the navigation pane says whether it **answered the token in time**
since it joined, with the counts since then, updated every 5 s. A single late answer keeps the
warning until BACnetIO leaves the trunk; to watch a change, leave the trunk and join it again.

| Count | What it means |
| --- | --- |
| Tokens passed on | BACnetIO is in the ring; it grows all the time |
| Answers too late to send | answers dropped because the asking station had stopped waiting; above 0 the ring leaves BACnetIO out |
| Answers sent late | answers that started after their send-by time; they still went out |
| Sends that waited for a quiet line | frames held back because the line had just been busy; normal now and then |
| Token passes repeated | the next station did not take the token at the first pass |
| Token made anew | the token was lost and BACnetIO made a new one: the ring broke, or BACnetIO is alone on the trunk |
| Longest timer delay since joining | how late the system woke BACnetIO at most since it joined; about 1 ms is right, about 15 ms means the fine timer is missing |

**If the adapter is pulled out** while BACnetIO is on the trunk, the navigation pane says *The adapter
on … is gone* instead of the timing, within a few seconds, and the log has an entry. BACnetIO is
then no longer on the trunk: requests fail at once with that reason, and the port is closed, so
the adapter has its name again when you plug it in, also if it comes back under another name. The
one button *Listen to the trunk again* opens the search settings on MS/TP with the ports looked
up anew; BACnetIO never joins a trunk by itself, so listening and *Join the trunk and search*
follow as the first time. Values you hold stay held, and releasing them needs the trunk again.
The status bar says *MS/TP: adapter gone*, and *Search* leads to listening. A running recording goes on with gaps, also while you listen, and continues once you joined a trunk again; the last values before the loss are saved at once.

On Windows BACnetIO holds the system timer at 1 ms while it is on a trunk, also with its window
minimised, and gives it back when it leaves.

On Linux the user must be in the group `dialout` once.

## BACnet/SC

Every platform: a plant whose devices talk through a hub over TLS, chosen under *Search settings*.

**Experimental:** built after the standard (ASHRAE 135 Annex AB) and tried against a simulator, not
yet on a real plant. Tell us how it goes on yours, in the
[GitHub issues](https://github.com/Wobi848/bacnetio/issues).

1. Enter the hub's address, and optionally a *Failover hub*.
2. Choose the site's three files: its CA, BACnetIO's certificate and its key, as PEM, DER or one
   PKCS#12 file. Each is checked in words (valid until, not from this CA, key does not match,
   needs its password).
3. The devices on the SC network are read, written and recorded as on IP.
4. *Leave the SC network* in the navigation pane ends it.

The files are kept for the next start, the key readable only for you; *Settings → Tools → BACnet/SC
key* forgets it again.

On Android, a hub in the plant's own Wi-Fi is meant to be reached also while mobile data is on and
the Wi-Fi has no internet: BACnetIO first dials the hub over the network Android prefers, and when
that does not answer, in each other network of the phone, and uses the one that worked first the
next time and when the connection drops. If the hub answers but refuses (certificate, name), it does
not try further. This is built and checked for the Android build, but not yet tried on a phone.

## A device and its points

A device's title bar names the device, the time of the last reading and its address (the number of
points is in the view *All*, the vendor in the device data; while the points are read, or after an
error, the count stands there too). The time of the last reading is that of the reading itself, also
after a restart, and turns into the warning colour with its age in minutes after five minutes;
points remembered by an earlier version show none. The buttons from left to right:

- *Read again* (`F5`) and *Live values* (a toggle: the rows on screen are read every 5 s, but only while
  the page is in view: in another tab or a minimised window nothing is asked of the devices, in the
  details of a point, the watch list and the live values alike, and it goes on when you come back; an
  open point is read again at once then, so that its priorities are not as old as the time away). A
  device that goes off while live values are on is told once (*The device does not answer*) when a
  round brings no value at all, with the default waiting time about 10 seconds after it went off
  (on MS/TP, where an answer may take longer, about half a minute); its rows say *Read error*, the toggle stays on, and the values come
  back by themselves when the device answers again;
- *Compare ▾*: *Choose device …* compares with another device by point name; *Save reference* (then
  *New reference*) remembers all values to see later what changed;
- *Export ▾*: under *Table* the tick *With priorities* (off; it reads the priority array of every
  commandable object, so it takes a moment) and *Excel* and *CSV*, which then are the files with the
  priorities; under *Engineering list* *EDE* and *EDE state texts*; then *Print / PDF …*;
- *Device data* at the far right, above its column: opens and closes the device's own data.

The point list:

- grouped by plant part where the names are paths (`/21/000/00/00/HZ_Kessel.01/temp`), otherwise
  by kind; by object type under *View ▾ → Group the list by*;
- its search (Ctrl+F), the views (faults, overrides, changes since a saved reference) and *Object
  types ▾*;
- *View ▾* beside *Object types ▾*: *Group the list by* plant part or object type (kept in this
  browser), *Own pattern …* (the site's own grouping), *Open all groups*, *Close all groups*,
  *Choose several* and *Read priorities*;
- one property changed at many points at once, behind the unlock. The points are written one after
  the other; *Stop* ends after the point being written, and a device that does not answer ends the
  change at once (the rest is *not tried*).

The list has a head row that stays at the top (name, description, *Instance*, type, value, state);
a click on a head sorts by it, as in the device list. Every second row is shaded. Units are shown
as symbols where there is one (°, m³/h, Pa, %, kW …); the tooltip and the details add the name in
the interface's language for the units common in building automation (*% (Prozent)*), and for any
other unit the symbol alone (the English BACnet name only where there is no symbol). A multi-state value reads as its state text with the number, *None (1)*, or *3 (no
state text)* where the device gave none. A state is shown only as a chip: *Alarm*, *Fault*,
*Overridden*, *Out of service*. A cut description shows in
full in its tooltip, and in the chosen row while the list is worked by key.

The chosen point beside the list: its value live (COV where offered), state texts, who holds it
(priority array), write and release after unlocking, every property, trend logs as chart and CSV.

The device's own data (facts, alarms, request log, commands, BBMD tables, clock, device ID) open
beside the points with a click on the device in the navigation pane, with *Device data* in the title bar or
from the context menu, and close with *Device data* again, *Close* (on a phone *← Back*) or Esc. The clock can be set to
the time of this computer or phone. A click on the row of the device that is already open only shows its data
again: the list keeps its place and several chosen rows stay chosen.

A jump to a point of the device that is already open (from *Site problems*, the watch list, the
search or the activity) shows the point without reading the whole device again; the point's own
value is read afresh from the device.

## Choosing rows and keys

Rows are chosen as in a file manager:

| Action | Effect |
|--------|--------|
| Click | choose one row |
| Ctrl+click | add or take away one |
| Shift+click, Shift+arrow | choose a range |
| Ctrl+A | all rows shown |
| Esc | clear the choice (and so close the details beside the list) |
| Double click, Enter | open a device or a point |
| Right-click, Shift+F10 | the menu of what can be done there |
| F5 | read the open device again |
| F2 | change the value of the chosen point |
| Ctrl+C | copy the chosen rows for a spreadsheet |
| `1`–`6`, `/`, `?` | areas, search, help |
| `T` | open or close the activity drawer |

The **navigation tree** is one `Tab` stop. In it `↑` `↓` move, `Home` `End` go to the first and last
row, `→` opens a device or goes into it, `←` closes it or goes to the one above, and `Enter` or
`Space` does what a click on the row does; the focus stays in the tree, and the keys above for the
list, `1`–`6`, `/` and `T` rest meanwhile, as do `F2`, `Ctrl`+`A` and `Ctrl`+`C`, which work on the
chosen points of the list. `Shift`+`F10` or the menu key opens the menu of the row. `F5`, `Ctrl`+`P`,
`Ctrl`+`F` and `?` work page-wide on purpose: without bacnetio's `F5` the browser would load the page
anew. In the *16 priorities* of a point, with writing unlocked, each slot takes the focus; `↑` `↓`
`Home` `End` move between the slots and `Enter` or `Space` chooses one for the next write. Writing
still goes through the write dialog.

*Watch* and *Record* stand in the details; for several chosen points as *Watch all* and *Record
all*. *View ▾ → Choose several* turns on tick boxes.

The device list has the same boxes: *Choose several* in the title bar puts a box on each device,
and above the list stand the count, *All in view*, *None* and *Of the selected devices (n)* to read
their object lists. This is the way to choose several devices by touch, where there is no `Ctrl`
or `Shift`.

In the Android app the settings and the help leave out what a phone cannot use: AI access, the
keyboard shortcuts, the *Only AI* filter of the activity and the guides on AI access, MS/TP and the keys (`GET /api/info` says `ai: false`
and `mstp: false`). The guides that name `Ctrl + click` or `Ctrl+F` name the boxes of *Choose several* instead, and leave
the shortcut out. Nothing changes on a computer, and the mouse keeps its tooltips and its clicks on marks in rows.

The app keeps the phone awake only while it is on the screen or something runs (a search, a reading,
a recording, a capture). When a recording is started, it asks once whether BACnetIO may go on with
the screen off: without that Android cuts the network after a while, and the recording has gaps.

## Site problems, watch list, recording

- **Site problems**: everything faulty, in alarm, overridden or out of service across the devices
  read, and devices whose object list is incomplete or not read.
- **Watch list**: points across devices with their values live.
- **Recording**: chosen values every 5 s to 1 min as charts and CSV, backed up every minute (and
  when you stop it or at its first round). After a restart or a crash BACnetIO does not go on
  recording: it reads the plant again only when you press *Start recording*. The values of the
  earlier recording show at the top of the page with the time they cover and how many values of
  how many points they hold, with *Export CSV* (the same file the page exports) and *Discard these
  values …*, which asks once more. A new recording does not overwrite them: they stay under their
  own name in the data folder until you discard them, at most the 5 newest (older ones are
  deleted when another is kept); the same goes for the values of points you removed from the
  recording before starting it again. A file BACnetIO cannot read as a recording is kept under
  another name, not deleted. *Clear values* asks first, then deletes the values on the page and
  their backup, but not the earlier recordings. A
  line cut off by a crash is left out; the rest is kept. On Android, where the folder cannot be
  reached, this page is the way to the values.
  A device that does not answer leaves gaps in its own points only; the others go on at their
  interval. On an MS/TP bus the devices are read one after the other, so there a silent device
  holds up those on its bus. The time between *Stop* and the next start is a gap, no line is drawn
  across it. When the clock of the computer is set back, the times go on from the last one
  and never run back, so chart and CSV keep their order. When the values cannot be saved (disk
  full, data folder read-only), the page says so with the reason; the recording goes on in memory,
  so export the CSV before closing BACnetIO. Eight hours of 20 points at 1 s are drawn from a few
  hundred values per chart, and the page fetches only the new values while it runs. In the CSV
  exports a text from a device that begins with `=`, `+`, `-` or `@` (a point named `=1+1`) gets an
  apostrophe before it, so Excel and LibreOffice show it as text and do not run it as a formula;
  numbers are untouched, and the Excel files hold the texts as text anyway.

## Writing and held values

Every write from the program stays behind *Allow changes for this session*, asks once more and is
logged.

Buttons show what a click does: the one next step is blue (the accent), tools are grey and raised,
a button that writes to a device (*Write value*, *Release*, *Set the clock* and the like) is orange,
and the final click that deletes something kept (*Remove for good*, clearing the capture) is red.
The button that only asks first, such as *Change value …* or *Release* beside another system's
value, is not orange. A double click on a button that writes writes once. *Release* of a slot you
hold reads the slot first: if another window or system wrote over it meanwhile, nothing is released
and the page shows what the slot holds now.

**Held by you** lists:

- the values you still hold, also after a restart, with their unit and priority;
- every write, with the device's reason where it refused, also as CSV and Excel. A write the AI
  proposed and you confirmed is marked `AI` in the column *Proposed by*.

*Leave the site* (in the menu of the site field) releases what you hold first.

## Exports and sites

- Device list and points as CSV and as Excel files, also with priorities; every page with a table
  has them under *Export ▾* in its title bar (the device list, a device's points, *Held by you*,
  *Recording*). With filters set, the device list's exports hold the shown devices (a tick in the
  menu takes all).
- The whole site in one Excel file.
- EDE files with state texts, per device or for the whole site.
- A device's points as a page to print or save as PDF, with the list's filter.

**Sites**: each site searched is kept, named by you, opened again, saved to and read from a file;
its points grouped by the paths in their names or by your own pattern. Deleting the site shown
takes its devices off the screen too.

## Capture, help, extensions

- **Capture for Wireshark** (*Settings → Tools*): BACnetIO's own BACnet traffic as a pcapng file, without
  installing anything (not on BACnet/SC, which is encrypted); on MS/TP every frame on the trunk.
- **Help** (*Help* in the navigation pane or the key `?`): guides for the usual tasks. Each names
  the buttons as the program shows them and leads to the first step.
- **Extensions** (*Settings → Extensions*): plugins installed from one file each, a package
  `….bacnetio-plugin` or a single page `….bacnetio-plugin.html`. A file that is no safe plugin is
  refused with the reason, before anything is kept; installing one that is there already asks first,
  and an update that fails leaves the old one working. Each gets a page in the navigation pane (with
  its own icon in the colour of the text if its package brings one, else a puzzle piece) and
  can mark devices and points in the lists. A plugin reads only, it can never write to the plant.
  Its files are served under a key that changes with every start, so no other web page can read
  them; a page left open while BACnetIO restarts needs a reload for its extensions. Writing one:
  [plugins.md](plugins.md).

The user interface lives in `web/` (plain HTML, CSS and JavaScript, no build step); the JSON API it
uses is in [api.md](api.md).

## AI access

Not in the Android app.

An AI program on this computer (Claude Desktop, Claude Code and others that speak the Model Context
Protocol, MCP) can read what BACnetIO reads: devices, points, values, alarms, logs. It asks BACnetIO
through `http://127.0.0.1:<port>/mcp` and can start a search or read a device as the buttons do.
The port is 8081 unless another program has it; *Connect an AI program* shows the real address. A
search of the AI goes on the connection BACnetIO has open: on BACnet/IP with the adapter, port and
BBMD you last searched with, on an MS/TP trunk or a BACnet/SC network on that trunk or hub. The AI
cannot choose or change the connection; while none is open (such as right after a start, with only
the remembered site shown) it is told to connect the site first (search again; on an MS/TP trunk listen and join first). It can never write to the plant: no tool writes, releases,
acknowledges, restarts, sets a clock or changes communication. Where you allow it, it can propose a
write that only you carry out (see below).

AI access is **off** by default. While it is off, BACnetIO answers every request of the AI with
*AI access is off; switch it on in BACnetIO under Settings → AI access.* There, the row
*AI access* has the button *Allow AI access* (*Switch off AI access* while it is on). Once on, it
stays on over restarts, and the status bar shows the chip *AI access on* (in German *KI-Zugriff an*);
while the AI reads it says *AI: reading <device> …*. The same switch is the web API's `POST
/api/ai-access` ([api.md](api.md#ai-access)); it is switched on only in BACnetIO's page, off from
anywhere. BACnetIO itself sends nothing anywhere, but what the
AI program reads goes to that program's provider: on a site whose data must stay there, leave it
off. *What the AI did* in the same group lists the AI's latest five calls, newest first, one line
each (time, tool, device, what came of it, or what you decided about a proposal); *Show all in
Activity* opens the [activity](#activity) with *Only AI* on, where every call stands with the
requests it sent.

What the AI reads also reaches the page: a value or a name it reads with `read_property` or
`object` shows in the device's list (open or opened later), in *Site problems* and in the exports,
as if BACnetIO had read it, and a whole object list it reads becomes the device's object list. The
list is drawn anew when the AI's call ended; what you type, the field you are in and an open dialog
stay. The time of the device's last reading in the title bar does not change for a single value.

To connect an AI program, *Connect an AI program* shows the command for Claude Code (`claude mcp add
bacnetio --
<path>/bacnetio mcp --web-port <port>`), the command other programs start (the part after `--`) and
the address `http://127.0.0.1:<port>/mcp`, each with a *Copy* button. The commands name this
BACnetIO with its full path, its port and, if it is not the usual one, its data folder, so they
work as copied.

### Large devices and long logs

One answer holds at most 500 points and 200 log entries. The AI gets the rest by itself: it narrows
the points of a device to an object type, a part of the name or the ones in alarm, fault,
overridden or out of service, and it pages through the points and through the request log or the
activity, also only its problems. In the activity, what the AI asked has the source *AI*; in the
request log of a device it says *by the AI*. The AI sees the source of every entry, yours included.

### The AI proposes a write

An AI that finds an overridden output can propose the write or the release for you, instead of you
typing it by hand from what it said. The AI never writes: nothing reaches the plant until you
confirm it in BACnetIO's own page, in the same write dialog and behind the same unlock as a write by
hand. The AI program cannot confirm it over its MCP connection, and another web page cannot
confirm it either. A program that has a shell on this computer can use BACnetIO's local API as you
do and write without any proposal, so do not give an AI program a shell on the computer that runs
BACnetIO for a plant.

- **Switch:** *Settings → AI access → The AI may propose writes*, with the button *Let the AI
  propose writes* (*Switch off proposals* while it is on). Off by default, kept over restarts, and it
  acts only while AI access is on. It is switched on only in BACnetIO's page. While it is off the AI
  has no tool to propose with.
- **What it may propose:** the present value of one commandable point at a priority 1 to 16, with
  its reason in words, or the release of one priority. BACnetIO checks it as a write from the page
  (the object exists and has a priority array, the value fits its type, the priority is 1 to 16) and
  tells the AI *proposed, waiting for the person*. No writes to many points, restarts, clock or
  acknowledgement.
- **In the page:** the status bar shows *AI proposes 1 write* in the warning colour. A click opens
  the point's details with the proposal in the write dialog: the current value, what the priority
  holds now, the new value (or *free* for a release), the priority, and the AI's reason quoted under
  *The AI's reason, in its own words*. After *Allow changes for this session* the buttons are
  *Write* (or *Release*) and *Decline*. A higher priority that holds another value asks first, as
  for a write by hand, and so does the release of a value another system wrote.
- **Afterwards:** the value is held by you like any other, shows in the leaving check, and the log
  entry says *proposed by the AI, confirmed by you*; *What the AI did* lists the decision too. The AI
  can ask whether its proposal still waits, was written, declined, has lapsed, or failed (then with
  the device's refusal).
- **Limits:** at most 5 proposals wait at a time; one not decided within 10 minutes lapses;
  switching off either switch lets the waiting ones lapse; a restart loses them.

### `bacnetio mcp`

`bacnetio mcp` is the command an AI program starts (MCP over stdin and stdout, which every MCP
client supports). It opens no BACnet connection itself: it forwards each message to the BACnetIO
already running, found by the data folder or on `--web-port` (default 8081), so there is still one
BACnetIO on port 47808 and you see in its window what the AI found. If none runs, it starts one
without a window, which goes on after the AI program ends, and waits up to 15 seconds for it; two
AI programs starting at once share that one. A request that BACnetIO does not answer within two
minutes, or answers with an error status, gets an error in words. If BACnetIO cannot be started or
reached, every request of the AI is answered with an error that says so. Messages for people go
to stderr; stdout carries protocol lines only. AI access must be on (see above), or the AI is told
how to switch it on.

The commands below are for a `bacnetio` on the PATH; *Settings → AI access → Connect an AI program*
shows them with the full path, port and data folder of the running BACnetIO.

- **Claude Code**: `claude mcp add bacnetio -- bacnetio mcp`
- **Claude Desktop**: in its configuration file (*Settings → Developer → Edit Config*), under
  `mcpServers`:

  ```json
  { "mcpServers": { "bacnetio": { "command": "bacnetio", "args": ["mcp"] } } }
  ```

  If `bacnetio` is not on the PATH, give its full path as `command`.
- **Other programs**: a server with the command `bacnetio mcp`; or, if they speak MCP over HTTP,
  the address *Settings → AI access → Connect an AI program* shows (`http://127.0.0.1:8081/mcp`
  unless 8081 was taken).

Add `--web-port` or `--data-dir` to the arguments if BACnetIO runs on another port or folder.

## New versions

Once a day (also in a page left open for days) BACnetIO asks GitHub whether a newer release is out and, if so, shows a link to it in the
navigation pane. GitHub sees the computer's internet address, nothing else; BACnetIO never
downloads or installs anything by itself. *Settings → Program → Look for new versions* switches the
check off, and then
BACnetIO does not go online at all. Without internet, as on most plants, nothing is shown. A beta
such as 0.8.0-beta.1 is told of the release of its numbers; betas themselves are never offered.

## Command line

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
bacnetio scan --mstp COM7             find the devices on an MS/TP trunk
bacnetio scan --mstp COM7 --baud 76800 --station 127  with the speed and own address given
bacnetio read 1001                    read all data points of device 1001
bacnetio read --address 192.168.10.20 read the device at that address
bacnetio read 1001 --csv points.csv   also save the point list for Excel
bacnetio read 1001 --mstp /dev/ttyUSB0  read a device on an MS/TP trunk
bacnetio write 1001 ao:1 42.5 --priority 8   write a present value
bacnetio release 1001 ao:1 --priority 8      release it again
bacnetio mcp                          for AI programs: MCP over stdin and stdout (see AI access)
```

All commands take:

| Option | Meaning |
|--------|---------|
| `--interface IP` | the network adapter |
| `--port` | the BACnet port (default 47808) |
| `--wait` | seconds for Who-Is answers |
| `--bbmd IP[:PORT]` | register as foreign device at a BBMD, to reach devices in other subnets |

**On an MS/TP trunk** (Windows and Linux) `scan`, `read`, `write` and `release` take `--mstp PORT`
(`COM7`, `/dev/ttyUSB0`) instead of the IP options (`--interface`, `--port`, `--bbmd`, `--address`,
`--subnet`, `--no-sweep` are refused with it):

| Option | Meaning |
|--------|---------|
| `--baud` | the trunk's speed: 9600, 19200, 38400, 76800 or 115200. Left out, bacnetio listens at each speed in turn (2 s each) and takes the one with clean frames |
| `--station` | bacnetio's own address, 0 to 127. Left out, the free one right above the highest station heard |

Like the program, the command first **listens** and sends nothing. It joins only at the speed it
heard, and refuses a station that answered (`another device uses it`) or when nothing was heard.
`--wait` is 5 s on MS/TP unless given. `--network` works on a trunk behind a router; `scan` prints
no IP notes there.

**Ctrl+C** ends a command at once, after it closed its connection (on an MS/TP trunk it leaves the
token ring in order; closing waits at most 5 s). Ctrl+C while the trunk is being joined lets the
join finish first, so that the connection can be closed, not dropped half open. The exit code is 130. A second Ctrl+C ends the
program without waiting. When `write` or `release` is interrupted on its way to the device, the
message says that it is not known whether the device took the command; the write log records it
the same way. Nothing is retried or released by itself: read the value to see. After any other end
of a command, an error as well, the connection is closed too.

**Over a VPN** Who-Is does not arrive (VPNs do not pass on broadcasts), and the adapter's own subnet
is the VPN's, not the plant's. Choose the VPN adapter with `--interface` and give the plant's subnet
with `--subnet`, or register at the plant's BBMD with `--bbmd`; opening a device by address works
too.

**`scan`** sends a Who-Is broadcast, then asks every address of the subnet directly (up to /22).

- `--network`, `--address` and `--range` narrow the search as the program does: the Who-Is goes to
  those networks one after another, or to that address only (a router there and the devices behind
  it are listed); `--range` limits the device IDs.
- Networks or one address, not both. The subnet sweep is then left out, so `--no-sweep` and
  `--subnet` are refused with them.
- `scan` never reads object lists; `read` does.

**`read`** gets the object list and the name, value, unit, status and description of every object.
A list that does not fit in one answer is read in parts (32 entries per ReadPropertyMultiple, one by
one only without it); a device without ReadPropertyMultiple is read value by value. The output says
when that happened.

**On Windows**, `bacnetio.exe` is a program with a window, not a console program. A command typed in
`cmd.exe`, PowerShell or Windows Terminal prints into that terminal, and redirects and pipes
(`read 19 | more`, `scan --csv`, `> file.txt`) and the pipes of `mcp` work as before. But the
terminal does not wait for the program: the prompt can return before the output is complete, and
`%ERRORLEVEL%` is not the exit code. A batch file that uses what a command wrote on the next line
must wait: `start /wait "" bacnetio read 19 --csv a.csv`; in PowerShell `bacnetio read 19 --csv
a.csv | Out-Host`, or `Start-Process -Wait`.

**`--csv`** is written as soon as the data is read, before the table is printed. When the console is
gone (`bacnetio read 19 --csv points.csv | head`: the reader closed the pipe), the output ends there
and the command finishes: the file is complete and the exit code is 0.

**`write`** and **`release`** change one present value (objects as `ai ao av bi bo bv msi mso msv`
and the instance, or a type number). They use the same write log as the program, so the program
lists values the command line still holds.

## Simulators

Simulated devices to try BACnetIO without a plant:

| Command | What it is |
|---------|------------|
| `cargo run --example simulated_plant -- <IP>` | a device on that address (AHU-01) |
| `cargo run --example simulated_controller -- <IP>` | a controller named by paths, about a hundred points |
| `cargo run --example simulated_commands -- <IP>` | a controller whose outputs are held at several priorities |
| `cargo run --example simulated_many -- <IP> [port] [count] [first]` | a device with 1000 analog values (or `count`, numbered from `first`), to try long lists and a restart with other objects |
| `cargo run --example simulated_mstp -- [station] [--fault KIND]` | Linux: an MS/TP device on a pseudo-terminal, or a station that fails (below) |
| `cargo run --example simulated_site -- <first IP> [port]` | a whole site on consecutive addresses: AHUs, VAV controllers and four routers with room controllers behind them |
| `cargo run --example simulated_sc -- <folder> [port]` | a BACnet/SC hub on `wss://localhost:47443/` with a device |

- The IP simulators have to run on another machine or network namespace than BACnetIO: two
  programs on one host cannot both use port 47808 properly. The browser tests run them on loopback
  addresses with port 47809.
- The simulators' values move from the clock, the same on every run: temperatures follow a slow day
  curve with a little fixed noise, `simulated_controller` also lets its valves follow the room
  temperature with a lag, switches a boiler pump on a schedule and counts a progress value up, so
  charts and recordings are not flat. The heating valve and supply fan of `simulated_plant` stay as
  they are, because tests write them.
- `simulated_site` needs about fifty addresses in one /24 from the first one on, so it is meant for
  loopback (`127.0.1.1`). Search the subnet `127.0.1.0/24` and use Router-A (`127.0.1.47`) as the
  BBMD: it passes the search on to the other routers. Two of them, Router-C and Router-D, both name
  network 42, which BACnetIO reports as a shared network. The VAV controllers have state texts,
  points out of service, with a fault and in alarm, angles in degrees and long descriptions.
  The devices behind the routers are room controllers with 480 octets and no segmentation, as on
  MS/TP: a room temperature with its unit, a setpoint to write and release at a priority, a fan
  command with texts and an operating mode with state texts; an answer that does not fit in 480
  octets is an Abort. Behind Router-B (network 12) the trunk is slow, like 9600 baud: every answer
  takes a quarter of a second and only one crosses at a time, and the station with device ID 1203
  loses every eighth request it is sent, so that retries show in the request log. Behind Router-A
  two stations answer with the unconfigured ID 4194303 and one with ID 1190, which a station
  behind Router-C answers with as well. BACnetIO warns of such an ID and names both places, and
  reads and writes only one of the two; it cannot read a device with ID 4194303 (the BACnet library
  takes it for the wildcard).
- `simulated_mstp` prints the terminal's name (`/dev/pts/7`), which BACnetIO opens like a USB
  RS-485 adapter. With `--fault KIND` the station fails the way real ones do, and nothing of a
  device is behind it: `wrong-baud` sends garbage at the trunk's speed (listening counts damaged
  frames and names no station), `keeps-token` answers Poll For Master, takes the token and does not
  pass it on (BACnetIO makes the token anew: *Token made anew* counts up), `no-answer` answers Poll
  For Master and passes the token back but never answers a request (a reading ends with *no
  answer*).
- `simulated_sc` writes the certificate files BACnetIO needs into the folder: `ca.pem`,
  `bacnetio.pem`, `bacnetio.key`, and the same with the password `demo` in `bacnetio.p12` and
  `bacnetio-locked.key`.

## Windows binary on Linux

Without MinGW: install [zig](https://ziglang.org) (for example `pip install ziglang`) and
`cargo install cargo-zigbuild`, then

```sh
cargo zigbuild --release --target x86_64-pc-windows-gnu
```

A tag `v…` builds the Windows and Linux binaries on GitHub and publishes a release.
