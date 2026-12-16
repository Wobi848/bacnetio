# Concept: an AI that reads the plant with bacnetio

Status: approved on 1 December 2026. Decided with the recommendations: the AI may search and read devices; *AI access* (*KI-Zugriff*); not on Android for now; own MCP code on axum. Steps 1 to 4 built (the endpoint `/mcp` with every tool, the switch and the list of calls under `/api/ai-access`, docs/api.md; the settings card and the status bar chip; the command `bacnetio mcp`); step 5: README and manual are written, the hand test with Claude Code is open.

## Why

The maintainer asked for "eine KI-Schnittstelle … das für uns gleich da mitscannen kann und das
Netzwerk analysiert. Im bacnetio Tool selber" (1 December 2026). Today an AI can only see what the
user copies out of bacnetio: a CSV, a screenshot, a log. It cannot look further on its own ("why
does device 1200 not answer?", "which outputs are overridden, by whom, and since when?").

bacnetio already has every reading function behind its local web API, checked at the server, queued
by `src/precedence.rs`, with the diagnosis in plain words. An AI needs the same functions as tools.

## Proposal

bacnetio offers its reading functions as an **MCP server** (Model Context Protocol, the open
standard AI programs use for tools). The AI program the user already has (Claude Desktop, Claude
Code, others) connects to the bacnetio that is running, and asks it what it needs.

```
AI program (Claude Desktop, Claude Code …)
   │  MCP
   ▼
bacnetio (running, 127.0.0.1)  ──  same functions as the interface  ──  BACnet  ──  plant
```

bacnetio holds no AI itself, no API key and no account. Nothing goes online from bacnetio.

### Switching it on

**Settings → AI access**, off by default:

```
┌ AI access ───────────────────────────────────────────────┐
│ An AI program on this computer can read what bacnetio     │
│ reads: devices, points, values, alarms, logs. It never    │
│ writes to the plant by itself.                            │
│ What it reads goes to the AI's provider.                  │
│                                                           │
│ [ Allow AI access ]                                       │
│                                                           │
│ Connect your AI program:                                  │
│  Claude Code: claude mcp add bacnetio -- <command>  [Copy]│
│  Others:      <path> mcp --web-port 8081           [Copy] │
│  Over HTTP:   http://127.0.0.1:8081/mcp            [Copy] │
└───────────────────────────────────────────────────────────┘
```

- Off: the MCP endpoint refuses every call and says how to switch it on.
- On: the switch stays on over restarts; the status bar shows **AI access on**.
- While the AI reads, the status bar says so (*AI: reading AHU-01 …*), as for a search; it reads
  `reading` from `GET /api/ai-access`.

### How the AI program connects

The commands name the program's full path (it need not be on the PATH), the port of this bacnetio and, for another than the usual data folder, `--data-dir`; a path with a blank or a special character is put in quotes (`<command>` above is the one under *Others*).

- **`bacnetio mcp`**: a command the AI program starts (stdio, which every MCP client supports). It
  does not open BACnet itself: it forwards to the bacnetio already running, and starts one without a
  window if none runs. So there is still one bacnetio on port 47808, and the user sees in the
  interface what the AI found.
- **`http://127.0.0.1:8081/mcp`**: the same, for AI programs that speak MCP over HTTP. Behind the same
  Host/Origin guard as the web API.

### Reading tools

The tools that propose a write or a release are in
[concept-ai-write.md](concept-ai-write.md).

| Tool | What it gives | Through |
|---|---|---|
| `status` | bacnetio's version, the connection (IP, MS/TP, SC), the open site, what is running | `/api/info`, `GET /api/scan`, `GET /api/object-lists` |
| `search` | starts a search with the given settings (subnet, address, networks, ID range, object lists) on the open connection (IP, MS/TP trunk or SC hub), opening none itself, and returns the devices and notes; no adapter, port or BBMD of its own, so it never registers with a BBMD | `POST /api/scan` |
| `devices` | the devices of the open site with address, vendor, model, object count, state | `/api/scan` |
| `read_device` | reads one device; returns its points with value, unit, state, flags, narrowed by type, name or status and paged by `offset` | `POST` and `GET /api/devices/{d}/read` |
| `object` | every property of one object, as the details show it | `GET /api/devices/{d}/objects/{t}/{i}/properties` |
| `priorities` | who holds a commandable value: the set priorities, value and holder | `GET /api/devices/{d}/objects/{t}/{i}` |
| `problems` | faults, alarms, overrides, out of service, incomplete lists, devices that do not answer | the data of *Site problems*: `GET /api/scan`, `/api/site/points`, `/api/held`, `/api/events` |
| `alarms` | active alarms of a device | `/api/devices/{d}/alarms` |
| `request_log` | the device's request log: requests, answers, refusals, times; without a device the entries of `GET /api/traffic`; 200 a call, the newest first paged back by `offset`, or only the problems | `GET /api/devices/{d}/read` |
| `read_property` | one property of one object, with the answer time or the refusal | `/api/devices/{d}/read-property` |
| `trend` | a trend log's records | `GET /api/devices/{d}/objects/20/{i}/trend` |
| `held` | values held by this bacnetio and the write log | `/api/held`, `/api/log` |

Each tool goes through the same server function as the interface, so the same checks, limits and
queue apply. Answers are compact JSON with the interface's words for states and errors, in English.

What the AI does with it is the AI's: "find what is wrong on this site", "compare AHU-01 with
AHU-02", "explain this request log".

## Writing to plants

None. No tool writes, releases, acknowledges, restarts or sets a clock. The MCP endpoint has no
route to those functions, so a prompt cannot reach them. Writing stays in the interface, behind the
unlock, with its confirmation and log. Since 6 December 2026 the AI may *propose* a write or a
release that only the person carries out in the page:
[concept-ai-write.md](concept-ai-write.md).

## Traffic on the plant

`search`, `read_device`, `read_property` and `trend` send requests, as the same buttons do. They
take the timeouts, retries and pauses of the search settings and the device's own. A second search
while one runs is refused as in the interface. Every call of the AI goes into a list under *Settings
→ AI access → What the AI did* (time, tool, device), kept for the session.

## Data leaving the computer

bacnetio sends nothing anywhere. But what the AI program reads, it sends to its provider. The text
at the switch says so, and the switch is off by default. On a site whose data must stay there, the
user leaves it off.

## Functions and where they live on

Nothing moves. New: *Settings → AI access* (switch, connection help, what the AI did), the status
bar chip, `bacnetio mcp`, `/mcp`. Each enters `docs/concept.md` 3.3 with its test when built.

## Compatibility

New setting, off, kept in a new file `ai-access.json` in the data folder; no other stored data
changes. `CHANGELOG.md`: Added, *AI access*. `docs/api.md`: the
`/mcp` endpoint and its tools; `docs/manual.md`: a section *AI access*.

## Order of building

1. [x] MCP over HTTP at `/mcp` (the protocol's JSON-RPC: `initialize`, `tools/list`, `tools/call`), off
   by default, with `status` and `devices`. A Rust test calls it as a client would (`tests/mcp.rs`).
2. [x] The other tools, each with a test against the simulators (`tests/mcp.rs`). The switch is
   `POST /api/ai-access`; `GET /api/ai-access` gives the calls of the session and the one under way
   (`reading`) for the settings page and the status bar chip of step 3.
3. [x] *Settings → AI access*: switch, connection help, status bar, what the AI did. Browser test `ui/59-ai-access`.
4. [x] `bacnetio mcp`: stdio forwarded to the running bacnetio, started without a window if needed (`src/mcp_bridge.rs`, `tests/mcp_bridge.rs`).
5. [ ] A hand test with Claude Code against the simulators; README and manual. The manual has a
   section *AI access* since step 2, the README line came with step 3, `bacnetio mcp` is in both.

## Open for the decision

1. **May the AI start a search and read devices**, or only read what bacnetio already has?
   Recommendation: it may, as the buttons do, with the status bar showing it; otherwise it can
   find nothing new.
2. **The name in the interface**: *AI access* (*KI-Zugriff*)? Recommendation: yes.
3. **Android**: leave out for now (no AI program on the phone talks to a local MCP server).
   Recommendation: leave out.
4. **A small library or own code for MCP**: the protocol part needed is small (three JSON-RPC
   methods). Recommendation: own code on axum, no new dependency, unless the stdio bridge needs
   more.
