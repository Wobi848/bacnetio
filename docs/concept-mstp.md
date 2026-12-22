# Concept: BACnet MS/TP over a USB RS-485 adapter

Approved on 7 November 2026 (branch `concept-mstp`). Steps 1 to 4 of the building order are built; the field test is open.

## Why

Many field devices sit on MS/TP trunks. Today bacnetio only reaches them through a BACnet router
on IP. Without a router, or when the router is the problem, the technician needs a second tool
(YABE with an MS/TP port). The maintainer wants this as a topic of its own (7 November 2026: "jo
das wäre ein thema"). `docs/concept.md` section 4 lists it under *Later or never*.

## What the library already has

`bacnet-transport` 0.15, feature `serial` (tokio-serial):

- `MstpTransport`: a master node after Clause 9. It takes the token, polls for masters, uses
  extended frames on request, and allows for the latency of USB adapters.
- `TokioSerialPort`: the serial port. A USB adapter switches direction on its own (FTDI, CH340,
  CP2102). `available_port_infos()` lists the ports and says which are USB.
- `mstp::monitor`: listens to a trunk **without joining it** and counts frames and errors per
  station.
- `MstpDiagnostics`: counters and the node's place in the token ring.
- `LoopbackSerial`: an in-memory port for tests.
- `BACnetClient::generic_builder()` takes any transport. `AnyTransport::Mstp` exists.

So bacnetio does not implement Clause 9 itself; it only needs to connect it.

## What has to change in bacnetio

Today every device address is an IP address (`SocketAddrV4` in `scan`, `storage`, `server`). The
client type is `BACnetClient<BipTransport>`. Changes:

1. **One address type:** an IP device or an MS/TP station. Files keep IP addresses as text
   (`10.0.0.20:47808`); an MS/TP station is written `mstp:12`. Old files load unchanged.
2. **The client over either transport** (`AnyTransport`). BBMD, foreign device registration, port
   choice and the sweep of IP addresses stay IP-only and are not offered on MS/TP.
3. **A site on MS/TP** is named after its port and speed until the user names it
   (`COM3 · 38400`).

## Proposal: what the user sees

### Choose the connection

*Search settings* gets the connection type first, as a segmented control:

```text
┌ Search settings ─────────────────────────────────────────┐
│ Connection   [ BACnet/IP ] [ MS/TP (RS-485) ]           │
│                                                          │
│ Port         [ COM3 · USB Serial (FTDI)          ▾ ]     │
│ Speed        [ Find out by listening             ▾ ]     │
│ Own address  [ 127                                ]      │
│              Free on this trunk: 1–4, 9–127. Found: 5,   │
│              6, 7, 8.                                    │
│                                                          │
│                  [ Cancel ] [ Listen to the trunk ]      │
└──────────────────────────────────────────────────────────┘
```

- **Port:** only serial ports. USB ones come first, with the name the system gives them. No
  adapter plugged in: a sentence saying so, and *Look again*.
- **Speed:** 9600, 19200, 38400, 76800, 115200, or *Find out by listening* (the default).
- **Own address:** bacnetio's MAC address on the trunk. A free one is proposed after listening.

### Step 1: listen (changes nothing on the trunk)

*Listen to the trunk* opens the port receive-only (`mstp::monitor`). For each speed, bacnetio
listens about two seconds until valid frames arrive. Then it shows:

- the speed found, or "No frames at any speed: check wiring A/B, termination and the adapter"
- the stations heard passing the token (5, 6, 7, 8) and the highest address polled
- errors in words: "Many damaged frames at 38400: possibly wrong speed, wiring or no
  termination."

Listening is a diagnosis of its own. It helps even when bacnetio never joins.

### Step 2: join and search

*Join the trunk and search* is the next step, with a sentence: "bacnetio joins the token ring as
station 127 at 38400. A station already using 127 would disturb the trunk." Then:

- bacnetio enters the ring and sends Who-Is
- devices appear in the same table as on IP, with the MAC instead of the IP address
- objects, points, writing, recording and plugins work as on IP

*Leave the trunk* (in the sidebar head, beside the site) closes the port. Leaving bacnetio leaves
it too.

### On a phone

The Android app gets no MS/TP for now: an Android phone has no serial port, only USB host access
with a driver of its own per adapter chip. See *Open for the decision*.

## Joining a trunk is an intervention

Reading on IP disturbs no one. On MS/TP, a station in the token ring takes part in the bus timing.
Joining with the wrong speed or an address in use disturbs every device on that trunk. So:

- bacnetio always listens first. *Join* is offered only after a speed was found.
- An address that answered while listening cannot be chosen. The server refuses it as well, not
  only the page.
- Joining asks in the page, as above. It needs no unlock, because it writes no value. The log gets
  an entry: joined and left, port, speed, address.
- Writing values stays as it is: unlock, confirmation, log.
- When the token is lost or the ring breaks after joining, bacnetio says so in words and offers
  *Leave the trunk*.

## Platforms

| Platform | Port | Rights |
| --- | --- | --- |
| Windows | `COM3` | none; the adapter's driver comes with Windows or the vendor |
| Linux | `/dev/ttyUSB0`, `/dev/ttyACM0` | the user must be in the group `dialout` once (administrator). Without it bacnetio says so with the command to type |
| Android | – | not in this step |

## Functions and where they live

New rows for `docs/concept.md` section 3.3. No existing function moves or goes away.

| Function | Place | Test |
| --- | --- | --- |
| Choose BACnet/IP or MS/TP | *Search settings*, first row | `ui/` new, `web/ui.test.js` |
| List serial ports, USB first | *Search settings* | `serial.rs` (list sorted), `ui/` new |
| Listen to a trunk: speed, stations heard, errors | *Search settings*, *Listen to the trunk* | `mstp.rs` with `LoopbackSerial`, simulator |
| Join, search, leave | next step; sidebar head | simulator `simulated_mstp`, `ui/` new |
| Refuse an own address already in use | server and page | `mstp.rs`, `ui/` new |
| Log entry for joining and leaving | *Written* log | `storage.rs` |
| Devices with MAC instead of IP | table of the site, device details, CSV | `scan.rs`, `ui/13-exports` |
| Whether bacnetio answers the token in time, with the counts | navigation pane head, below the trunk | `mstp.rs`, `tests/mstp.rs`, `web/ui.test.js`, `ui/38-mstp-join` |
| Say that the adapter was pulled out, close the dead port, offer the way back | navigation pane head, instead of the timing | `tests/mstp_unplugged.rs`, `web/trunk-lost.test.js`, `ui/77-mstp-unplugged` |

For the functions that stay IP-only (BBMD, foreign device, *Device by IP …*, port, sweep), the
search settings show them only with BACnet/IP chosen. Their rows in 3.3 get the note "BACnet/IP".

## Tests without hardware

- Rust tests: `LoopbackSerial` between the client and a server from `bacnet-server`.
- Simulator `examples/simulated_mstp`: a device with a few objects on a pseudo-terminal (Linux).
  It prints the port's name (`/dev/pts/7`), and bacnetio opens it like an adapter. With this the
  browser tests run on CI (Linux). Windows has no pseudo-terminals; there the Rust tests cover
  the logic.
  With `--fault wrong-baud|keeps-token|no-answer` it is a raw station that fails like a real
  one (`tests/mstp_faults.rs`).
- A real adapter and a real trunk only in the maintainer's field test. `docs/field-test.md` gets
  a section on MS/TP.

## Compatibility

- Saved sites, logs, recordings and settings keep loading: IP addresses stay as they are written.
- The web API only gains fields and routes: `link` in the search settings (default `ip`),
  `GET /api/serial-ports`, `POST /api/mstp/listen`, `POST /api/mstp/leave`. Described in
  `docs/api.md`.
- The plugin API: a device gets `address` as text as before; on MS/TP it is `mstp:12`. Noted in
  `docs/plugins.md`.
- `CHANGELOG.md`: "MS/TP directly over a USB RS-485 adapter (Windows, Linux)".

## Order of building

Each step leaves everything working and is its own pull request:

1. **Client over `AnyTransport`.** Nothing visible changes, all tests stay green. Built on
   7 November 2026 (`src/connection.rs`).
2. **Serial ports and listening**: `GET /api/serial-ports`, the monitor, speed detection,
   simulator `simulated_mstp`. The page shows the result of listening. Built on 7 November 2026
   (`src/mstp.rs`, `src/server/serial.rs`, `web/mstp.js`, `examples/simulated_mstp.rs`). A
   pseudo-terminal has no speed of its own, so the simulator is heard at the first speed tried;
   the choice of speed is tested in `tests/mstp.rs`. The maintainer's CH343 opens and listens at
   every speed.
3. **Join and search**: the address type for IP and MS/TP, the transport in the client, Who-Is,
   the device table with MACs, the log entry, address refusal. The address type comes here, with
   the first MS/TP device, not before. Built on 7 November 2026 (`src/address.rs`,
   `connection::open_mstp`, `src/server/serial.rs`, `web/mstp-actions.js`). bacnetio waits after
   joining until it has held the token (passed it on, or took it alone on a quiet trunk), up to
   20 s, then sends Who-Is, which waits 5 s on MS/TP. Joining and leaving are logged as commands
   under device 4194303. *Device by IP …* is not offered on a trunk; BBMD tables are refused for an
   MS/TP device.
4. **Everything else on MS/TP**: points, writing, recording, exports and plugins checked one by
   one against the simulator. Done on 7 November 2026: reading points, writing and releasing, COV
   reports (`tests/mstp.rs`), the device list and its CSV with `MS/TP 5`, writing in the page and
   leaving the trunk while a value is held, which asks first (`ui/38-mstp-join`). Recording polls
   and plugins read through the same client calls by device ID, which the trunk serves like IP.
   Closing a connection now waits up to 5 s for the requests under way: on MS/TP one is often
   waiting for the token, and leaving failed with "a request is still running".
5. **Field test** with the maintainer's adapter, then fixes.

After step 4 (7 November 2026): a value held over a trunk, after a restart. Releasing it asks to
listen and join first (`409`, `session::other_link`), because bacnetio joins a trunk only after
listening, never by itself; on the trunk it is released as on IP. *Held by you* shows the station of a
value on a trunk. The simulator clears the exclusive mark a killed bacnetio leaves on its pseudo-terminal,
as the system does for a real adapter (`ui/39-mstp-held`).

## Waiting for answers

Built on 28 November 2026 after the field report of 26 November (`docs/field/`): on a trunk at
9600 baud 20 devices answered Who-Is; 3 were read completely, 2 stopped part way, and 15 were
"not read" and marked offline although they answered the search. The client waited as before:
2 s over IP and SC, 3 s on MS/TP, and one retry, each for every part of an answer
(`src/waiting.rs`). Since December 2026 MS/TP waits 5 s and retries twice (concept-search-stages.md
section 9.3).

The *search settings* now take a timeout and a number of retries, sent with every search (IP,
MS/TP, SC and *Device by IP address*); empty is the wait of the connection as before. A device keeps its
own in its details, with the site (`timings` in the site file), for every request to it; empty
fields take the search settings.

rusty-bacnet (bacnet-client 0.15) takes one timeout for all requests, fixed when the client is
built, and has no timeout per request. So without a value set nothing changes: the client waits,
per answer part, as before. With a timeout set, globally or for the device, bacnetio runs its own
timer and retries around each request, and builds the client with the longest timeout that applies,
so that its own timer is the one that ends a request. That timer counts for the **whole answer**,
not per segment: a long object list in many segments needs a longer value; the settings say so in
their hint. With only retries set, no timer cuts the answer: the client keeps its wait and its own
retry per answer part, and bacnetio asks the whole request again that many times after the client
found no answer, so a long answer that comes through today still does. An attempt cut short is
dropped, and bacnet-client frees its transaction with it, so it sends nothing more (`tests/read.rs`). While another device of the site has a longer timeout of its own, the client of that
connection waits that long per answer part for every device without a value. A timeout longer than
the open connection's applies in full from the next search, which opens the connection again; the
page says so. The client's own retry of an answer part is left as it was; bacnetio's retries send
the request anew. The one request to a device outside bacnetio's timer is TimeSynchronization
(setting the clock): it is unconfirmed, nothing answers it. A connection opened without a search
(a device opened before any search, or after leaving a trunk) takes the values of the last search.
Adaptive timeouts are not part of this. A request by address while searching (the
sweep) keeps its own short wait.

The object lists on such a trunk (built 29 November 2026): a device on MS/TP, with bacnetio on the
trunk or behind a router at a one-octet MAC, reads a list that has to come in parts entry by entry,
so no long answer runs into the timeout before it could fail. Since the field test of 15 December
2026 the whole list is asked for first where the device segments or the list fits in one answer,
and an entry without an answer is asked again at the end instead of ending the list
(concept-search-stages.md section 9). A list that stops part way keeps its entries; *Object list* in the device's details goes on
after the last one, with a pause between requests (0 to 10 s) for a bus that cannot take them one
after another, and a complete list read again stays until the new one is complete. A device that
answered the search is no longer offline because of its list: the tree and the device list show
the entries read (97 / 118) or "not read" (`docs/api.md`, *Object list of one device*). A reading
takes a complete list as it is and asks the trunk only for the values; only *Read object list
again* asks the device for the list once more (`docs/concept.md`, section 13, item 4).

## Answering the token in time

Built on 15 December 2026 after a field test on Windows 11 (bacnetio 0.7.0, CH343 adapter, 115200
baud, one router as the only other master). In a capture of 60 s the router passed the token to
bacnetio 330 times; 138 times nothing came back, so the router polled for bacnetio's address again
and the ring broke all the time. bacnetio's answers came after 15 ms in the median, 22 ms at most;
reads ended in "abort reason=10" or took 1.6 to 23 s. YABE on the same adapter and trunk worked.

**Cause.** bacnet-transport 0.15 waits T_turnaround (40 bit times, 0.35 ms at 115200 baud) before
every frame of its own with a Tokio timer. Windows wakes a sleeping thread only at its system timer
resolution, 15.6 ms by default, so the short wait lasted up to 15.6 ms. bacnet-mstp-core drops a
Reply To Poll For Master that cannot start within 20 ms less one octet and 1 ms, as the asking
master has stopped waiting. Nothing in the chain (bacnetio, bacnet-transport, Tokio, mio-serial)
raised the resolution. On top of that the MAC loop ran on the application's runtime, beside the web
server, the AI access and reading.

**Decided.**

1. While an MS/TP connection is open on Windows, bacnetio holds the system timer at 1 ms
   (`timeBeginPeriod(1)`), ended by a guard when the connection closes, also on every error path
   (`src/windows_timer.rs`). The client holds the guard and drops it after its transport, so the
   period ends only once the MAC loop has stopped, also when a scan still holds the client after
   the connection was closed. Windows 11 ignores a raised resolution for a
   process whose windows are minimised or hidden, so bacnetio also opts out of timer-resolution
   throttling (`SetProcessInformation`, `PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION`). It
   costs some power while on a trunk only. Other systems wake at once; there the guard does nothing.
2. The MAC loop runs on a thread of its own (`MstpExecutionMode::dedicated_thread()`), so a busy
   moment of the application cannot hold an answer back. No real-time priority: it would need
   rights bacnetio does not ask for.
3. The navigation pane shows, every 5 s, the library's counts that tell this problem: answers
   dropped unsent (`expired_requests`) and sent late, starts deferred, token passes repeated,
   tokens made anew, and the longest timer delay (about 15 ms without the fine timer, about 1 ms
   with it); `GET /api/mstp/trunk` has them as `timing`. *Answered the token in time since
   joining* while no answer was dropped or late since joining; like the longest timer delay, one
   late answer stays shown until bacnetio leaves the trunk, and only the counts are drawn again,
   so the focus and an open dialog stay. The next field test shows at a glance whether bacnetio answers in
   time (`docs/field-test.md`, 4b).

Tests: the guard's begin and end without Windows (`src/windows_timer.rs`), the thread and the counts
on an in-memory trunk (`tests/mstp.rs`), the counts in the sidebar (`web/ui.test.js`,
`ui/38-mstp-join`). Windows itself is checked by `cargo check` and `cargo clippy` for
`x86_64-pc-windows-gnu` and by CI on Windows; the timing only on a real trunk.

## The adapter is pulled out

A USB adapter can be pulled out while bacnetio is on the trunk, or the computer's USB port can
reset. The library then ends its MAC loop at the first failed read (or the end of file, three empty
reads in a row), counts it in `serial_read_errors` and refuses every send; requests would only fail
with "no answer", and the page would go on saying that bacnetio answers in time.

1. The server looks at that count every half second while it is on a trunk (a count in the
   library, no request on the trunk; also with no page open), and at every ask of the trunk.
2. At the first failed read it ends the connection: the dead port is closed, so that the adapter
   has its name again when it is plugged in (under another name too: the ports are looked up anew),
   and the log gets an entry ("The adapter on … is gone"). It never joins again by itself.
3. `GET /api/mstp/trunk` still names the trunk, with `adapter_lost: true` and `timing: null`, until
   the way back is taken or bacnetio joins a connection again. Requests fail at once with
   "the adapter on … is gone: plug it in, then listen to the trunk and join it again", in the
   search and in values held. What was heard before is forgotten: joining needs listening again.
4. The navigation pane says that the adapter is gone instead of the timing, with one button
   *Listen to the trunk again*: it clears the loss and opens the search settings on MS/TP, with
   the ports looked up anew. Joining is the next step of the user, as always.
5. Values held stay listed as held (they are in the plant): releasing them needs the trunk again,
   and the pane says so.
6. A running recording goes on and records a gap (no value) every round, also while the user
   listens (the way back does not end the outage), until bacnetio is on a connection again. The
   last values before the loss are saved to the backup file at once. COV subscriptions belong
   to the connection: after joining again they are made anew, and each point is read once.
   The status bar says that the adapter is gone, *Search* leads to listening, and a search over
   BACnet/IP leaves the lost trunk without the question about held values (held values stay
   held). The port can be chosen again while the adapter is lost, so that one plugged in shows.
7. The page sees the loss with its existing poll of the trunk (every 5 s; nothing is asked while
   the page is out of view), and draws only on the change.

Not tried: a real adapter, Windows (there the system's error may differ; only a failed read
counts, so a port that fails only on writing is not noticed) and a computer that slept (the adapter
usually comes back with the same name and the port stays open, or the read fails and the above
applies).

## Decided (7 November 2026)

1. **Android:** left out for now. Windows and Linux first.
2. **Joining:** listen first, then join after a confirmation in the page, without the unlock. The
   log records joining and leaving.
3. **Own address proposed:** first decided as the highest free one. Changed on 7 November 2026
   after the test: a master polls the addresses after its own one by one, in a ring only one
   every 50 token passes, so at 127 bacnetio waited for minutes, right above a station half a
   second. Now the first free address right above the highest station heard, up to Max_Master.
4. **One connection at a time:** BACnet/IP or MS/TP, switched in *Search settings*. A trunk
   behind a router is already reached over IP.
5. **The maintainer's adapter:** a QinHeng CH343 (USB `1a86:55d3`), on Linux `/dev/ttyACM0`
   (driver `cdc_acm`). No MS/TP devices at hand: the adapter checks opening and naming the port,
   a real trunk waits for the field test.

## Max_Master and free addresses

Built on 16 December 2026 after a field test with one router (MAC 1) and bacnetio (MAC 2): bacnetio
polled every address from 0 to 127.

- Max_Master is a field where bacnetio joins, 1 to 127 and at least its own address, checked at the
  server. It is filled in with the highest address at which the stations' polls wrapped to 0.
  `bacnet-transport`'s monitor otherwise only knows a lower bound (the highest address polled while
  listening), and polling up to that alone could leave masters above it out; then 127 is proposed.
  Listening takes 2 s per speed (`LISTEN_PER_SPEED` in `src/mstp.rs`), up to 10 s with automatic speed;
  that rarely sees a wrap, so 127 is the usual value.
- Listening lists the free addresses up to the proposed Max_Master, as ranges.
- The command line (`--mstp`) still polls up to 127.

## Doubled frames in the capture

Field test of 15 December 2026: in the Wireshark file a token from MAC 1 to MAC 2 often appeared
twice with the same time.

- One subscription gets each frame once. The library's tap reports a received frame from the octets
  its core is fed and a sent frame as it was written; an adapter's echo of bacnetio's own frames is
  not fed twice. bacnetio's capture only takes what the tap hands over.
- bacnetio did double frames in one case: *Start capture* while a capture already ran (a second tab,
  a page that had not seen the first start) subscribed a second time. Fixed; then **every** frame of
  the connection is there twice, bacnetio's own included (`tests/capture.rs`).
- Where only the router's tokens to bacnetio are doubled, that is on the line: a master that hears
  nothing after passing the token passes it once more (Clause 9.5.6, one retry), and 0.7.0 on
  Windows often answered too late (*Answering the token in time*). The time in the file is when
  bacnetio read the frame, not when it was on the line, so two frames read together can show the
  same time. This is the likely reading, not proven without the file: check in the next field test
  whether bacnetio's own tokens are doubled too.
