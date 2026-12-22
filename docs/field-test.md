# Field test checklist

What the maintainer checks on real plants, because the simulators cannot show it. Run each test side
by side with the vendor's BACnet browser or YABE and note the result here. Before a first release, every
line needs a result.

Reading is safe. **Sections 5, 8 and 8b write to a device**: do them on a point you may change, and
release what you wrote before you leave.

## 1. A controller over VPN

| Check | Expected | Result |
| --- | --- | --- |
| Search on the plant subnet, with a stopwatch | Device shows within 1 s; devices within 10 s, their object counts *not read*; with *Read the object lists during the search* on, devices and object count within 10 s, as fast as the vendor browser | |
| Compare the object types with the vendor browser | Same counts. **Done 1.11.2026 at the controller: all 11 types and the sum of 170 match** | yes |
| Open the device, then *Device data* in the title bar, then *Show request log* in it | No line says timeout; the object list is read when the device is opened (with *Read the object lists during the search* on, the first line after the limits says the list came from the search) | |
| *Read again*, then the request log | The object list is read from the device, without a timeout | |
| A trend log: chart and CSV | Reads without "abort reason=10" | |
| Open every group | Names and values complete, grouped by plant part as in the vendor browser | |

Counts are the entries of the object list, the device object included, so a device of 170 objects plus its device object shows 171 everywhere (since the field test of 15 December 2026; before, the interface left the device object out). If a count ever differs, keep the request log of *Read again* and a Wireshark capture.

**Adaptive timeouts are not built.** rusty-bacnet has one timeout per client, not per device or
request. Without a value of its own every request waits 2 s with one retry (5 s with two on MS/TP); *Search settings* and
*Waiting for answers* in a device's data set a longer timeout and retries. If the request log shows that a VPN needs more, or that requests
routinely take longer than that, this has to be solved in the library first. A request that fails is
made smaller at once, which is built.

**A slow direct answer:** while searching, each address gets 1.5 s to answer the direct question. A
device that answers later, and does not answer Who-Is either, is not found. Note it here if that
happens over the VPN; *Device by IP* still finds it.

## 2. Windows with the other BACnet service on port 47808

| Check | Expected | Result |
| --- | --- | --- |
| Search while the other BACnet service runs | The note says that another program holds the port and that devices answering by broadcast may be missing, *Details* that another port was used; bacnetio takes that port and does not stop | |
| Devices that only answer by broadcast | Named as missing in that note; devices found directly still work | |
| Stop the other BACnet service, search again | The note is gone; the devices also answer Who-Is | |
| Without administrator rights, firewall on | Devices are found by asking directly, and a note says broadcast answers are blocked | |
| Virtual adapters (VirtualBox, Hyper-V, VPN) | Not the default adapter; the list shows their description | |

## 3. Certified BACnet controller

| Check | Expected | Result |
| --- | --- | --- |
| Object count and names | Same as the vendor browser or YABE | |
| Values, units, state texts, status flags | Same as the vendor browser or YABE | |
| *Technical details* in a point's details | All properties, none shown as unreadable by mistake | |
| Active alarms (device data) | The same alarms as the vendor browser, or a clear sentence that the device gives none | |
| Live value | Says *Live*, changes when the plant changes; COV where the controller offers it | |
| Trend log | Same records as the vendor browser | |

## 4. MS/TP behind BACnet routers

| Check | Expected | Result |
| --- | --- | --- |
| Search | Routers and their networks are listed; devices show with network number and MAC | |
| Several routers naming the same network number (field test 17 December 2026: one number behind five routers) | A warning names the network and, in its details, the routers; every device opens and reads behind the router it answered through; a search of that network finds the devices behind all of them | Proven against two simulated routers (`tests/shared_network.rs`): search of everything and of the network, reads, writes and object lists through the own router, also two devices with the same MAC. Open on the plant. Known limit of the BACnet library: two devices with the same network and MAC share its note of the largest APDU and segmentation, so a long request to one may be sized for the other |
| Object lists during the search (*Read the object lists during the search* on) | Several slow devices do not stall the list; the count fills in device by device | |
| Time for a search with many MS/TP devices | Note the time; a device that stays silent shows *not read* and does not stop the search | |
| *Read object lists …* of all devices after the search, with a pause | The status bar counts up (*Object lists 7 of 20*), one device at a time on each MS/TP trunk; *Stop* ends it after the requests in flight, and a new run goes on where each list stopped | |
| Open a device behind a router, read and search its points | Complete, without timeouts | |
| Traffic while the search reads object lists (*Read the object lists during the search* on) | The MS/TP trunk stays usable for the plant; note it if not | |
| Devices 18 and 19 on network 36 (`docs/field/2026-11-26-mstp-net36-devices-18-19.md`), and the WRF06/07 at 9600 baud | With a longer timeout under *Waiting for answers* and, if needed, *Object list* with a pause, both read completely; the request log shows no timeout | Slow trunk and lost requests, simulated only: against the simulated site (`tests/simulated_site.rs`: a quarter of a second per answer, one request in eight lost, read completely); open on the real trunk |
| Reading a device that segments with a small APDU (480), over IP and over MS/TP | The request log shows no ReadPropertyMultiple that runs into the timeout; the object list comes in one read; a second reading starts with the size that worked | |
| Reading a large device without ReadPropertyMultiple | No Units asked of binary, multi-state, schedule or file objects, no Present_Value of files; an entry of the list without an answer is asked again at the end and does not end the device | |
| Object count of a device | The device list, the tree, the command line and another tool show the same number (device object included) | |
| *Device by IP …* with router address, network, MAC and device ID | The device opens and reads; this has only been tested on its input so far | |
| Reads after the search, bacnetio on the trunk behind the only router to a BACnet/IP network (field test 15 December 2026), also 15 minutes later | *Read object lists …*, opening a device and the AI's `read_device` and `read_property` send ReadProperty to the router at once, addressed to the device's network and MAC; a capture shows no Who-Is per read and none every minute for the devices behind the router. A device bacnetio does not know says *search first* in words | Proven against a simulated router that passes no Who-Is, over BACnet/IP, after the connection's device table lost the devices (`tests/device_table.rs`); open on a real MS/TP trunk |

## 4b. MS/TP directly over a USB RS-485 adapter

Listening sends nothing. **Joining takes part in the trunk's timing**: do it on a trunk where a
short disturbance does no harm, and leave the trunk when done (`docs/concept-mstp.md`). The
maintainer's adapter: WCH CH343 (`/dev/ttyACM0` on Linux, a COM port on Windows).

| Check | Expected | Result |
| --- | --- | --- |
| *Search settings → MS/TP*: the port list | The adapter first, with its name | |
| *Listen to the trunk*, speed found by listening | The trunk's speed within 10 s; the stations as YABE or the vendor browser show them | |
| Listen with A and B swapped, or the wrong speed chosen | "Only damaged frames …" or "Nothing heard …", nothing sent | |
| *Join the trunk and search* at the proposed address, with a stopwatch | In the ring within a few seconds; every device of the trunk found | |
| Open a device, read all its points | Complete, without timeouts in the request log | |
| Write and release a point you may change | As on IP; the value held while written, gone after the release | |
| *Leave the trunk*, then listen again | The port is free; the stations as before, bacnetio's address no longer heard | |
| On Windows: the same on a COM port | As on Linux, without administrator rights | |
| On the trunk, the navigation pane after a minute, also with BACnetIO's window minimised; a capture (YABE, Wireshark) beside it | *Answered the token in time since joining*, *Answers too late to send* 0, *Longest timer delay since joining* about 1 ms; in the capture BACnetIO answers the token under 15 ms, and no master sends a Poll For Master to BACnetIO's address once it is in the ring | |
| In the same capture: tokens from BACnetIO's own station to the next master (`docs/concept-mstp.md`, *Doubled frames in the capture*) | Note whether BACnetIO's own tokens appear twice with the same time, or only the router's tokens to BACnetIO. Only the router's: a retry on the line (Clause 9.5.6), as assumed. Both: bacnetio's capture still doubles frames | |

## 4c. BACnet/SC

Tried against the simulator only (`examples/simulated_sc.rs`, `tests/sc.rs`, `tests/ui/50-sc` and
`51-sc-key`); the maintainer has no SC plant, so every line below is open. It needs the hub's
address and the site's three files from the integrator, who also has to admit bacnetio at the hub.
The writing line follows section 5.

| Check | Expected | Result |
| --- | --- | --- |
| Choose the integrator's files (PEM, DER or PKCS#12, with password) | Every line names what it found; no usual form of the vendor's tool is refused | |
| *Connect to the hub and search* on the plant's hub (not the simulator's) | The hub admits bacnetio; status *connected*; the devices as in the vendor's tool or YABE | |
| A hub that does not admit bacnetio, or a wrong CA file | The reason in words, matching what is wrong | |
| Open a device, read all its points; a large one | Complete, without timeouts in the request log | |
| Live values, trend log, alarms, schedules | As on IP; COV arrives through the hub | |
| Write and release a point you may change | The value held while written, gone after the release; both in the log | |
| Hub or network gone for some minutes, then back | *connection lost, connecting again …*, then *connected* by itself; reads work again | |
| Failover hub: the primary stopped, then started again | *on the failover hub*, the devices still read; note whether it goes back to the primary | |
| Restart bacnetio with the key remembered | The same hub and files offered; the hub knows bacnetio again | |
| Windows: connect to a hub | As on Linux; so far only built in CI | |
| Android: choose the files and connect | As on Linux; so far not run on a phone | |

## 5. Writing, on a point you may change

| Check | Expected | Result |
| --- | --- | --- |
| Write without the unlock | Not possible; the unlock explains what happens | |
| An Integer Value, Large Analog Value or CharacterString Value object, if the plant has one | Takes the value and releases it; only tested on its encoding so far | |
| Write at priority 8 | The priority array, the details and the list show the new value at once; the log has an entry | |
| Close the page while holding a value | A warning appears | |
| Restart bacnetio | The value is still listed as held and can be released | |
| Release | The value returns to what the plant sets; the log has an entry | |
| *Export ▾*, tick *With priorities*, then *CSV* | The winning priority and every set slot match the vendor browser | |
| *Read priorities* | The same winners as the vendor browser | |
| Change out of service in the technical details, and back | The device takes it; the log has both entries | |
| A device that reports COV unasked | Its value says *Live* without a subscription | |

## 6. Exports

| Check | Expected | Result |
| --- | --- | --- |
| *EDE* for one device | Opens in the management system or tool you use for EDE files | |
| *EDE state texts* with the EDE file | The tool shows the multi-state texts | |
| *EDE (all devices)* | Contains every device; names a number of devices if some could not be read | |
| CSV in Excel | Umlauts and units read correctly, in your Excel's language | |

## 6b. Navigation and tree

| Check | Expected | Result |
| --- | --- | --- |
| Tree on a real site: plant parts from the names | Grouped as in the vendor browser's name view | |
| Write at a priority below one that is set | The warning names the priority that wins | |
| *Site problems* after *Read all devices* | The same faults and overrides as the vendor browser | |
| *Read all devices* on a large site, MS/TP too | Note the time; the plant stays usable | |
| Search across the site, watch list over a shift | Finds what you look for; values stay live | |

## 7. Site memory

| Check | Expected | Result |
| --- | --- | --- |
| Search and open a device, close bacnetio, start it again | Devices and points show at once, marked as remembered | |
| *Search again* | The mark disappears, values are live | |
| A second subnet, then *All sites …* under the site's name | Both listed; opening one shows it as remembered | |
| Save a site to a file, load it on another computer | The same devices and points, marked as remembered | |

## 8. Device clock, on a device whose clock you may set

| Check | Expected | Result |
| --- | --- | --- |
| Send the time | Device time matches this computer; the log has an entry. The device does not answer this request, so check its time | |

## 8b. Device ID, on a device whose ID you may change

| Check | Expected | Result |
| --- | --- | --- |
| Change the ID in the device data (*Device data* in the title bar) | The device takes it, the search runs, the device shows under the new ID, the log has an entry. Or it refuses, and the reason shows | |
| Change it back | Same, and the management system still finds the device | |

## 8c. Commands, on a device you may restart

| Check | Expected | Result |
| --- | --- | --- |
| Warm start, cold start, with the device's password | The device restarts; a wrong password shows the refusal | |
| Stop communication for 2 minutes, resume | The device goes silent and comes back; a device after ASHRAE 135-2020 refuses and says to stop its sending instead | |
| *Stop its sending* for 2 minutes, resume | The device still answers reads; no COV or alarms come from it until resumed | |
| Acknowledge an alarm | It no longer says not acknowledged, in the vendor browser too | |
| A device with this computer in a notification class | Its alarm messages show in *Site problems* | |
| A schedule and a calendar | Week, exceptions and dates as in the vendor browser | |
| Change a day of a schedule, and back | The device runs by it; the vendor browser shows the same | |
| Who-Has by a name on a device not read yet | The device answers; a click opens the point | |
| Change a property such as COV increment | Taken or refused with the reason; logged | |

## 9. Usability

| Check | Expected | Result |
| --- | --- | --- |
| A colleague without help: find a device, read a value, write and release it (concept section 3.1) | Done without asking | |

## 10. Other things only real use can show

| Check | Expected | Result |
| --- | --- | --- |
| Android: phone, USB or Ethernet adapter (concept section 9) | Same interface; finds a device | |
| French, Italian and Spanish: someone from the trade reviews `?lang=fr`, `?lang=it`, `?lang=es` | Terms are right; only then do they enter the menu | |

## 11. Windows: the icon in the notification area

Windows 10 and 11, the release `.exe` (concept-app-window.md section 9.9). These cannot be tried
on Linux; the tests cover the messages, the question and the shutdown.

| Check | Expected | Result |
| --- | --- | --- |
| A double click on the `.exe` | No console flashes; the app window opens; the icon is in the notification area (and in the list under ^); the tooltip names the address | |
| The menu and a double click on the icon, in light and dark mode and at 150 % scaling | *Open BACnetIO*, *Show messages*, *Quit BACnetIO*; the double click opens the window; the menu is readable | |
| *Show messages*; then force a warning (a data folder that cannot be written) | The window opens at the Messages view; the warning is listed and marked; the status bar shows *● Messages* until the view was open | |
| *Quit BACnetIO* with nothing running | Quits at once; the port 47808 is free afterwards | |
| *Quit BACnetIO* with a search, a recording, a capture and a held value running (one after the other) | The question names what runs; *No* is the default and leaves everything; *Yes* quits; the held value stays in the device; the port 47808 is free afterwards | |
| The icon after Explorer restarts (end *Windows Explorer* in the task manager and start it again) | The icon comes back | |
| `cmd.exe`, PowerShell and Windows Terminal: `bacnetio scan`, `read 19`, `--help`, `--version`, a redirect to a file, a pipe to `more`; a batch file with `start /wait` | Output in the terminal, the file complete, the pipe works; the prompt may return early (see the manual) | |
| `bacnetio.exe mcp` started by a real AI program (Claude Desktop, VS Code), with no bacnetio running | The AI reads; an icon with the tooltip appears for the bacnetio it started, and *Quit* ends it | |
| A second double click while it runs | The running window is brought to the front, no second one, no second icon | |
| A start with Edge missing (Chrome, then the default browser), and with no data folder | The page opens as written in the manual; without a data folder only the Messages view keeps lines; if nothing opens, a message box names the address | |
| A fatal start error (a data folder that cannot be written) | A message box with the text, and the line in `bacnetio.log` | |
| The system language set to German, French, Italian and Spanish (French, Italian and Spanish by someone from the trade) | The menu, the question and the tooltip in that language | |
| Windows Defender and SmartScreen on the first download | No stronger warning than for the console version | |
