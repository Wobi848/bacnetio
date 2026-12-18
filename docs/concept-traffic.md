# Concept: what BACnetIO is doing, live, from the status bar

Date: 2026-12-06 · Status: **approved on 2026-12-06** with every recommendation of section 8 (branch `concept-traffic-drawer`)

Built: steps 1 to 5. The ring keeps 5000 entries since the AI activity (docs/concept-ai-activity.md, section 6). The ring in `src/activity.rs`, written by the `Client`, `GET /api/traffic`
(docs/api.md, *Activity*, with `run` to notice a restart of the server) and `request_log` without a
device; the drawer *Activity* (`web/activity.js`, `web/activity-actions.js`): opened by the status
bar, its button or the key `T`, resizable, remembered, the whole screen on a phone; the head with
waiting now and the last minute; the filters (device, preset to the open device; *Only problems*),
*Pause*, *Clear*, the link *Save as Wireshark file …*; lines in words, problems in the state
colours, a click opens the device, the context menu and Ctrl+C copy a line; the summaries of Who-Is
with its I-Am and of COV. The test is `ui/63-activity`.

## 1. Why

The maintainer, on a site: "was genau passiert weiss niemand". The status bar says one thing,
such as *Reading DDC4000_#21 …*. Behind it a reading sends hundreds of requests. A search waits for
I-Am, a list run reads eight devices at once and live values poll every 2 s. When something is slow
or stops, nobody sees which device does not answer, which request waits and what timed out.

What exists today, and why it is not enough:

- **Request log per device** (`requests` of `GET /api/devices/{d}/read`, *Device data → Requests*):
  - It only covers readings and requests sent by hand, and only for one device.
  - The search, list runs, live values, writes and alarms are missing.
- **Capture for Wireshark** (*Settings*): every frame, but only as a file for another program, and
  only after *Start capture*.

## 2. Proposal

### 2.1 The status bar opens a drawer

A click on the status bar (or the button *Traffic* at its right, or the key `T`) opens a drawer
from the bottom, over the list, about a third of the window high and resizable at its top edge. A
second click, `Esc` or *Close* shuts it. It stays open across pages and is remembered in this
browser. On the phone it covers the screen like the details.

```
┌ list … ───────────────────────────────────────────────────────────────────┐
│                                                                           │
├─ Traffic ──────────── [All devices ▾] [Only problems] [Pause] [Clear] [×] ┤
│ Now: 3 waiting · DDC4000_#21 2 · AHU-01 1          last minute: 412 ok · 3 timeouts │
│ 14:02:11.204  DDC4000_#21  ReadPropertyMultiple AI 3–AI 9, 6 properties    38 ms  ok   │
│ 14:02:11.199  AHU-01       ReadProperty AV 12 present-value         2000 ms  no answer, asked again (2 of 3) │
│ 14:02:10.950  (search)     Who-Is 127.0.0.0/29                       —      3 I-Am     │
│ 14:02:10.400  DDC4000_#21  WriteProperty BO 2 present-value @8      41 ms  ok   │
├───────────────────────────────────────────────────────────────────────────┤
│ ● Reading DDC4000_#21 … 64 of 170   port 47809           ▲ Traffic (3 waiting) │
└───────────────────────────────────────────────────────────────────────────┘
```

### 2.2 What a line says

One line per confirmed request, in words before codes:
- time, device name (or *(search)*), service and what it asked (object, property, how many);
- how long it took, or how long it has waited so far while still open;
- the result: *ok*, *no answer, asked again (2 of 3)* while it still asks, else how it failed
  (see [api.md, Failures](api.md#failures)).

Unconfirmed traffic is summed up rather than listed line by line: Who-Is with the I-Am it brought,
and COV notifications per device each minute. Everything else that the drawer does not list stays
available through the capture.

- **Problems** (timeouts, errors, aborts) are marked in the colour of states.
- A line opens the device (click) or copies itself (context menu, Ctrl+C), for a message to a
  colleague.

### 2.3 The head: what runs now

- **Waiting now:** the requests sent and not yet answered, per device. This is where it shows
  which device holds things up.
- **Last minute:** the number of requests that went ok and the number of problems.
- **Filters:**
  - a device (*All devices ▾*), preset to the device open in *Devices*;
  - *Only problems*;
  - *Pause*, which freezes the list while new traffic is still counted;
  - *Clear*.

### 2.4 Where it comes from

- One place in the server sees every confirmed request: the `Client` in `src/waiting/client.rs`,
  through which all requests to a device go. It writes each request to a ring of the last 2000:
  start, device, service, what, end, result and retry.
- The per-device request log stays as it is; it becomes a filtered view of the same entries where
  that is simpler.
- Who-Is/I-Am come from the search. COV notifications come from the existing subscription.
- The page reads `GET /api/traffic?after=<id>` while the drawer is open, about twice a second. While
  it is closed the page asks nothing, and the server keeps the ring anyway, so the drawer shows the
  last minutes when opened.
- `GET /api/traffic` answers `{ "next": id, "waiting": [...], "last_minute": { "ok", "problems" },
  "entries": [{ id, at, device, name, service, what, took_ms, result, retry }] }`. The route is
  described in `docs/api.md` with its Host/Origin guard like the others.
- MCP: the existing tool `request_log` could take an optional device, so the AI sees the same.
  Only if the maintainer wants it (8).

## 3. Writing to plants

Nothing new writes. Writes appear in the drawer as lines, like every other request. The unlock, the
confirmation, the log entry (*Held by you*) and the server's checks stay as they are.

## 4. Functions and where they live on

| Function | Old place | New place | Test |
|---|---|---|---|
| What BACnetIO is doing right now | status bar | status bar; the drawer for details | `ui/26-stop`, new `ui/63-traffic` |
| Request log of one device | *Device data → Requests* | unchanged; the drawer filtered to the device shows the same and more | `ui/16-requests`, new `ui/63-traffic` |
| Capture for Wireshark | *Settings* | unchanged; the drawer links to it (*Save as Wireshark file …*) | `ui/42-capture` |
| Live traffic of all devices, waiting requests, timeouts | — (new) | drawer from the status bar | new `tests/traffic.rs`, `ui/63-traffic` |

Rows go into `docs/concept.md` section 3.3 when built.

## 5. Compatibility

- Nothing stored changes, and no API field is renamed.
- `GET /api/traffic` is new; the per-device `requests` stay.
- The ring lives in memory and is lost at a restart.
- `CHANGELOG.md`: "The status bar opens a list of the traffic: each request, how long it took,
  what timed out and what is waiting now."

## 6. Order of building

1. The server ring in the `Client`, with `GET /api/traffic` and tests against the simulators:
   - a reading;
   - a device that does not answer, with its retries;
   - a write.
2. The drawer: head, lines, open and close, remembered; the phone; tests in Chromium, Firefox and
   WebKit.
3. Filters (device, *Only problems*), *Pause*, *Clear*, copy a line.
4. Search and COV summaries.
5. MCP, if wanted.

Each step leaves everything working; step 1 alone already helps through the API.

## 7. Cost

- Recording a request costs a few hundred bytes in memory and no extra traffic. 5000 entries stay
  at about 2.5 MB.
- The page polls only while the drawer is open.

## 8. Decided (6 December 2026, the recommendations)

1. **Opening:** with a click on the whole status bar, or only on its button *Traffic*?
   *Recommendation:* the whole bar plus the button, since the bar is where one looks when
   something hangs.
2. **How much is kept:** the last 2000 requests in memory? *Recommendation:* yes, as with the
   capture. A long site visit belongs in the capture.
3. **Unconfirmed traffic:** I-Am and COV as summaries (proposed) or each as a line?
   *Recommendation:* summaries, otherwise COV floods the list.
4. **AI access:** should the AI see the traffic too (MCP `request_log` without device)?
   *Recommendation:* yes, read-only. It helps when the maintainer asks the AI why something is
   slow.
5. **Name:** *Traffic*, *Activity* or *Requests* (German *Verkehr*, *Aktivität*, *Anfragen*)?
   *Recommendation:* *Activity / Aktivität*, the word a technician uses for "what is happening".
