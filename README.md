<img src="web/icon.svg" alt="" width="96" align="right">

# BACnetIO

A BACnet browser for the work on a plant. It finds the devices reliably, also without
administrator rights, and says in plain words why when it cannot.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/points-dark.png">
  <img src="docs/screenshots/points-light.png" alt="A device's data points grouped by plant part, the chosen point's value and who sets it beside the list">
</picture>

## Download

Get the latest [release](https://github.com/Wobi848/bacnetio/releases/latest):

| System  | File                          |
|---------|-------------------------------|
| Windows | `bacnetio-windows-x86_64.exe` |
| Linux   | `bacnetio-linux-x86_64`       |
| Android | `bacnetio-android.apk`        |

Nothing to install. Start the program and its window opens. On Android, allow installing from this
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

## What it does

- **Search** BACnet/IP, MS/TP (USB RS-485 adapter) and BACnet/SC (hub over TLS).
- **Read** devices and points with live values, priorities, alarms and trend logs.
- **Write and release** values, behind an unlock, with a confirmation and a log.
- **Find problems** across the site: faults, alarms, overrides, devices that do not answer.
- **Watch and record** points across devices, as charts and CSV.
- **Export** CSV, Excel, EDE files and a page to print.
- **Keep sites** with their devices, named by you, also as a file.
- **AI access**: an AI program on this computer can read what BACnetIO reads, never write; off by default. Where you allow it, it can propose a write that only you confirm in BACnetIO.
- **Capture** BACnetIO's traffic for Wireshark, without installing anything.
- **Extend** with plugins that read only ([docs/plugins.md](docs/plugins.md)).

In English, German, French, Italian and Spanish, light and dark.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshots/devices-dark.png">
  <img src="docs/screenshots/devices-light.png" alt="The device list of a site with the chosen device's facts beside it">
</picture>

Every function in detail: **[docs/manual.md](docs/manual.md)**.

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
| `simulated_mstp` | an MS/TP device on a pseudo-terminal (Linux) |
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
