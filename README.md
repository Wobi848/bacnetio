<img src="web/icon.svg" alt="" width="96" align="right">

# BACnetIO

A free BACnet explorer and browser, an open source tool for the work on a plant: it finds the
devices, shows their points in plain words and writes only when you allow it.

[**Download**](https://github.com/Wobi848/bacnetio/releases/latest) for Windows, Linux or Android
· [Website](https://wobi848.github.io/bacnetio/) · [Manual](docs/manual.md)

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/walkthrough-dark.gif">
  <img src="docs/screenshots/walkthrough-light.gif" alt="BACnetIO searching a network, listing the devices found, opening one and showing the value of a point">
</picture>

## What it does

- **Finds devices without administrator rights**, and says in plain words why when it cannot.
- **BACnet/IP, BACnet/SC (experimental) and MS/TP** (over a USB RS-485 adapter, on Windows and Linux), also
  devices behind BACnet routers.
- **Reads large devices that cannot segment**, in parts.
- **Writes with priorities** only behind an unlock, after a confirmation, with a log of every write.
- **Shows what is going on**: faults, alarms, overrides, trend logs and schedules; records values as
  charts.
- **Exports** CSV, Excel and EDE files and a page to print; keeps your sites.
- **Captures its own traffic for Wireshark**, without installing anything (not on BACnet/SC, which
  is encrypted).
- **Plugins** that can only read ([docs/plugins.md](docs/plugins.md)).
- **AI access over MCP**, off by default: an AI program reads; a write it can only propose, and only
  you confirm it in BACnetIO.
- **Nothing to install** on Windows and Linux. On Windows an icon in the notification area instead of
  a console window, with *Open*, *Show messages* and *Quit*; the commands print into the terminal
  they are typed in (the terminal does not wait for them; see the manual). In English, German, French, Italian and Spanish,
  light and dark.

## Download

Get the latest [release](https://github.com/Wobi848/bacnetio/releases/latest):

| System  | File                          |
|---------|-------------------------------|
| Windows | `bacnetio-windows-x86_64.exe` |
| Linux   | `bacnetio-linux-x86_64`       |
| Android | `bacnetio-android.apk`        |

On Windows also with [Scoop](https://scoop.sh):

```powershell
scoop bucket add wobi848 https://github.com/Wobi848/scoop-bucket
scoop install wobi848/bacnetio
```

Start the program and its window opens. On Android, install the APK and allow installing from this
source once.

## First steps

1. **Start BACnetIO.** It opens in a window of its own (Edge or Chrome), else in a browser tab.
2. **Search.** Click *Find devices*. Behind a VPN, enter the plant's subnet under *Search settings*
   first.
3. **Open a device.** Double-click it in the list. Its points show grouped by plant part.
4. **Look at a point.** Click it. The details show its value, who holds it and its properties.
5. **Change a value** only after *Allow changes for this session*. Every write asks once more and
   is logged under *Held by you*.

Press `?` in the program for guides to the usual tasks.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/priorities-dark.png">
  <img src="docs/screenshots/priorities-light.png" alt="A device's points and, beside them, who sets the chosen value: the priorities in use and which one wins">
</picture>

Every function in detail: **[docs/manual.md](docs/manual.md)**.

## Tested with

What was tried on real equipment, and what only against the simulators:
**[docs/tested-with.md](docs/tested-with.md)**.

## Help test it

BACnetIO needs people with real plants. Most wanted:

- **BACnet/SC on a real hub**: so far only tried against the simulator.
- **MS/TP** with other USB RS-485 adapters, on Windows and Linux.
- **Devices behind several routers**, and slow MS/TP trunks behind a router.
- **Large devices without segmentation.**
- **Devices of other vendors**: values, units, alarms, trend logs, schedules.
- **Writing and releasing**, only on a point you may change, and release it before you leave.
- **EDE files** in your tools, **Android** on a phone, and the **French, Italian and Spanish** words.

Reading is safe. Tell us how it went with a
[field report](https://github.com/Wobi848/bacnetio/issues/new?template=field-report.yml): the
version, the system, the connection, what you expected and what happened, and if possible the
request log (*Device data → Show request log*) or a capture.

**Never post real site addresses, names or passwords.** In a text or log, replace addresses with
examples such as `192.168.10.20` and names with `Device A`, and black them out in screenshots. A
capture holds addresses and names inside its packets: attach one only from a test bench, else just
say that you have it. Security problems go as described in [SECURITY.md](SECURITY.md).

## Status and roadmap

BACnetIO is not BTL certified. What it supports is in the [manual](docs/manual.md); what it was tried
with is in [Tested with](docs/tested-with.md). BACnet/SC was built after the standard but has only
been tried against the simulator. Planned work is in the
[open issues](https://github.com/Wobi848/bacnetio/issues). Releases have no dates: a release ships
when its planned work is done.

## When nothing is found

| Situation | What to do |
|-----------|------------|
| Behind a VPN | VPNs do not pass broadcasts. Enter the plant's subnet, or register at its BBMD. |
| Windows firewall | Nothing to do: BACnetIO asks every address directly, and those answers get through. |
| Large or slow site | Search *Only networks* or *Only this IP or router*; raise the timeout. |
| Device not found | Open it by its IP address. |

BACnetIO explains each case in the program as well.

## Command line

`bacnetio` alone starts the program. Commands for scripts and quick checks:

| Command | What it does |
|---------|--------------|
| `bacnetio interfaces` | list the network adapters |
| `bacnetio scan` | find devices |
| `bacnetio scan --subnet 192.168.10.0/24` | also ask this subnet, such as behind a VPN |
| `bacnetio scan --network 166,170-175` | only these networks behind routers |
| `bacnetio scan --mstp COM7` | find devices on an MS/TP trunk (also `read`, `write`, `release`) |
| `bacnetio read 1001 --csv points.csv` | read the points of device 1001 |
| `bacnetio write 1001 ao:1 42.5 --priority 8` | write a value |
| `bacnetio release 1001 ao:1 --priority 8` | release it again |
| `bacnetio mcp` | for AI programs: MCP over stdin and stdout, forwarded to the running BACnetIO |

All options: [docs/manual.md](docs/manual.md#command-line).

## Try it without a plant

Simulated devices in `examples/`:

| Simulator | What it is |
|-----------|------------|
| `simulated_plant` | an air handling unit (AHU-01) |
| `simulated_controller` | a controller with about a hundred points named by paths |
| `simulated_commands` | outputs held at several priorities |
| `simulated_many` | a device with 1000 points, to try long lists and a restart with other objects |
| `simulated_mstp` | an MS/TP device on a pseudo-terminal (Linux); `--fault` makes it a failing station |
| `simulated_site` | a whole site: about sixty devices, four routers with room controllers behind them (one slow, lossy trunk), a network number named twice, a device ID answered twice |
| `simulated_sc` | a BACnet/SC hub with a device and its certificate files |

How to start them: [docs/manual.md](docs/manual.md#simulators).

## Build

```sh
cargo build --release
cargo test
node --test tests/web/*.test.js   # UI logic, no browser needed
```

The Android app is in [android/](android/README.md). Builds of any commit: GitHub Actions → Build
→ Run workflow.

## More

- [docs/manual.md](docs/manual.md): every function in detail
- [docs/api.md](docs/api.md): the local web API
- [docs/concept.md](docs/concept.md): the concept and its state
- [CONTRIBUTING.md](CONTRIBUTING.md); security problems as described in [SECURITY.md](SECURITY.md),
  not as a public issue

BACnet encoding, transactions, segmentation and the BACnet/IP transport come from
[rusty-bacnet](https://github.com/jscott3201/rusty-bacnet) (MIT), pinned to an exact version.
Discovery, fallbacks and diagnosis are BACnetIO's own.
