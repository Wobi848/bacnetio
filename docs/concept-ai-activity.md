# Concept: what the AI does, visible in the GUI

Date: 2026-12-15 · Status: **built** (decided by the maintainer on 15 December 2026, section 7;
built on 18 December 2026 as decided, in the order of section 6).

As built: the source is a task-local value (`src/activity/source.rs`): every route of the page runs
*By hand* (a layer of the router), a call of the AI *AI* with its call's id, and the tasks a click
or a call starts take it along (`carried`); what runs outside both is *Program*. A call is an entry
of kind `ai_call` in the same ring (5000 entries); `calls` of `/api/ai-access` is read from it. The
AI's reads go into the page through `src/server/ai_reads.rs`; the page takes them in when the AI
access poll sees a call end. Beyond the concept: the drawer has a row of column titles (hidden on
a phone), and *Older requests are no longer kept* stands in the drawer's head when the ring dropped
entries (`dropped`), since a head always outlives its requests in the ring.

## 1. Why

Field test of 15 December 2026 (bacnetio 0.7.0, an AI assistant over MCP). Three findings:

1. **The AI's requests look like the user's.** What the AI asks over MCP is logged in the activity as
   *by hand*. Nobody can tell which line the AI caused.
2. **What the AI reads does not reach the page.** `read_property`, for example over a whole object
   list, answers the AI but the page stays as it was: the objects still say *not read*. Only a
   successful `read_device` fills the table. The user watches the AI work and sees nothing arrive.
3. **Two lists for one thing.** *Settings → AI access → What the AI did* lists tool, device and
   time only (`calls` of `GET /api/ai-access`, `web/ai-access.js`). Apart from it the drawer
   *Activity* lists the BACnet requests (`GET /api/traffic`, `src/activity.rs`,
   `web/activity.js`). Nothing links a tool call to the requests it caused.

The tester's idea: a column *Source* (AI / by hand / program); an AI tool call as a head row with
the requests it caused indented below (time and outcome); a filter *Only AI* beside *Only
problems*; the separate list goes, or stays only as a short view.

What exists today (read in the code):
- `Activity::asking(device, asked, patience)` records each request without any notion of who
  asked. All requests go through the `Client` (`src/waiting/client.rs`), which does not know
  whether the page, the search or an MCP tool called it.
- `mcp_tools::call` runs each tool through the same server function as the page. `AiAccess::begin`
  notes the call (time, tool, device) in a list of the session, kept
  separately from the activity ring.
- `read_device` fills the page because it goes through `reading::start`, which the page also
  uses. `read_property` goes through `single_read::read_property`, which only answers.

## 2. Proposal

### 2.1 What the user sees

The drawer *Activity* gets a column **Source** and a filter **Only AI** beside *Only problems*.

```
├─ Activity ─── [All devices ▾] [Only problems] [Only AI] [Pause] [Clear] [×] ┤
│ Now: 1 waiting · AHU-01 1                    last minute: 412 ok · 3 problems │
│ Time          Source    Device    What                              Took  Result │
│ 14:02:11.204  AI        AHU-01    read_property AHU-01 · 40 objects  1.2 s  ok, 40 of 40 │
│ 14:02:11.190    ↳       AHU-01    ReadProperty AI 1 object-name      38 ms  ok │
│ 14:02:11.152    ↳       AHU-01    ReadProperty AI 0 object-name      41 ms  ok │
│ 14:02:10.950  Program   (search)  Who-Is 127.0.0.0/29                 —      3 I-Am │
│ 14:02:10.400  By hand   DDC4000   WriteProperty BO 2 present-value @8 41 ms  ok │
```

- **Source** has three values: *AI*, *By hand* (a click or key in the page, the command line) and
  *Program* (what bacnetio does on its own: search, live values, COV, polling after a search).
  The words are short and the same in every language.
- **A tool call is a head row**, in the *AI* colour of the chip (the status bar's *AI access on*).
  Its requests stand indented below it, newest on top as in the rest of the list, each with time and
  outcome. The head's *Took* and *Result* are those of the call: the whole duration, and *ok*,
  *error*, or *partly: 3 of 40 failed*. While it runs it says *running*.
- **A problem in a request marks its head too**, so *Only problems* finds the call even when its
  lines are folded.
- **A head can be folded.** A call with more than a few requests (a whole object list) is shown
  folded to its head row with the count (*40 requests*) and opens with a click on the row. A call
  with up to 5 requests is open.
- **Only AI** shows the AI's heads with their requests and nothing else. It combines with the
  device filter and *Only problems*.
- **Copy** of a head copies the head and its requests as text, for a message to a colleague.
- The list *What the AI did* in *Settings → AI access* becomes a **short view**: the last five
  calls, one line each (time, tool, device, outcome), with a button *Show all in Activity* that
  opens the drawer with *Only AI* on. It stays because the settings page is where the person
  decides on the switch, and where they look to see that the AI did nothing.
- The decisions about proposals (*accepted* / *declined*, concept-ai-write.md) stay in the same
  short view and in the activity as heads without requests.

### 2.2 What the AI reads goes into the page

Today the page learns only from its own reads. Proposal: **values and object lists read over MCP are
taken in as if the page had read them.**

- `read_property` of an object's `present-value` (and the other properties the table shows, such as
  name, units, status flags) fills the cell of that object in the open device list. An object list
  (property 76) read by the AI fills the device's object list as the page's own read does.
- The object no longer says *not read* once the AI read it; the cell carries its age, like every
  value (the age of values, 0.7.0).
- The same applies to `object` and `read_device` (the latter already does).
- Where the server keeps what it reads (the device's last read in `reading`), a read over MCP
  writes into the same place under the same rules: a partial read never replaces a complete one;
  a refusal fills nothing.
- The page learns it as it learns of the page's own reads (its next poll of the device's read
  state), so a table can change under the user's hands while the AI works. The *AI* source in the
  drawer says why; the status bar already says *AI: reading …*.

### 2.3 Where it comes from (data model)

1. **Source of an entry.** `Entry` in `src/activity.rs` gets `source: Source` (`Hand`, `Ai`,
   `Program`) and `call: Option<u64>`.
2. **How the source reaches the `Client`.** Not as a new parameter on every request: the server
   sets the source for the work of one HTTP request or tool call (a task-local value in the
   server), and `Client::ask` takes it where it calls `activity.asking`. Default is *Program* for
   work the server starts itself, *By hand* for a route of the page. A tool call sets *AI* and its
   call number. Background tasks that a tool starts (`reading::start` spawns a task) must carry the
   value along; a test for each such tool says that no request of an AI call ends as *By hand*.
3. **Link from call to requests.** `AiAccess::begin` already numbers calls. The number moves into
   the ring: the call becomes an entry of kind `ai_call` (tool, device, result, start, end) beside
   the entries of kind `request`, `who_is` and `cov`; each request of the call carries `call`. One
   ring (the last 5000, section 7 question 6) keeps both, so a head and its requests age out together; a call whose
   requests were pushed out shows *older requests are no longer kept*.
4. **`calls` of `/api/ai-access` stays as it is** and is filled from the ring, so that nothing
   reading it breaks.

### 2.4 API change (`docs/api.md` later)

- `GET /api/traffic`: every entry gets `source` (`"ai"`, `"hand"`, `"program"`); an entry of a
  call has `kind: "ai_call"`, `tool`, and `requests` (their number); a request caused by a call
  has `call` with the call's id. All new fields; no field is renamed or removed. A reader that
  knows only the old fields still works.
- `GET /api/traffic?source=ai` could filter at the server; not needed, the page filters
  (as it does the device).
- `GET /api/ai-access`: unchanged (`calls`, `reading`). Optionally each call gets the `id` it has
  in the traffic, so the short view can link to its head.
- MCP `request_log` without a device (newest 200 of the traffic) gains `source` per entry, so the
  AI can tell its own requests from the user's. Tool descriptions stay English.
- Writes: nothing new. `propose_write` and `propose_release` stay proposals; a confirmed write is
  a request *By hand* (the person confirmed it), the head *propose_write* says *accepted*.

### 2.5 Languages

New texts in all five languages (`web/lang/en, de, fr, it, es`; the `new-text` skill; a test fails
otherwise): the column title and the three sources, *Only AI*, *Show all in Activity*, *running*,
*partly: {n} of {total} failed*, *{n} requests* (fold), *older requests are no longer kept*, and
the head row's wording for each tool (*Read property*, *Read device*, *Search*, …). Tool names
stay in code font as the AI knows them (`read_property`), with the interface's words beside them.
French, Italian and Spanish need the usual check by someone from the trade.

## 3. Writing to plants

Nothing new writes. The AI still only proposes (concept-ai-write.md); the unlock, the confirmation,
the log entry and the server's checks stay. A write the person confirms from a proposal is *By
hand*, with the note *proposed by the AI* the write log already carries. Taking read values into
the page changes no device and no stored file.

## 4. Functions and where they live on

| Function | Old place | New place | Test |
|---|---|---|---|
| The drawer's lines, filters (*Device*, *Only problems*), *Pause*, *Clear*, copy a line, click opens the device, `run` restart notice | drawer *Activity* | unchanged; lines gain the column *Source* | `ui/63-activity`, `ui/66-activity-lines`, `web/activity.test.js`, `traffic.rs` |
| What the AI did: time, tool, device, decision on proposals | *Settings → AI access → What the AI did*, `calls` | short view (last 5) there, all in the drawer as head rows; `calls` of the API unchanged | `ui/59-ai-access`, `web/ai-access.test.js`, new test in `ui/` for heads |
| The status bar's *AI: reading …* and *AI proposes N write(s)* | status bar | unchanged | `ui/58-ai-on-trunk`, `ui/64-ai-proposal` |
| Request log of one device (*Device data → Requests*), MCP `request_log` | page, MCP | unchanged; MCP entries gain `source` | `ui/16-requests`, `tests/mcp.rs` |
| Capture for Wireshark link | drawer | unchanged | `ui/42-capture` |
| `read_device` fills the table | `reading::start` | unchanged | `tests/mcp.rs` |
| `read_property`, `object` over MCP | answer to the AI only | also fill the page's values and object list | new in `tests/mcp.rs`, new `ui/` test |
| New: source of every entry, tool-call heads, *Only AI* | — | drawer *Activity* | `traffic.rs`, `tests/mcp.rs`, `web/activity.test.js`, `ui/` |

When built, the rows go into `docs/concept.md` section 3.3 (the rows for the drawer and for AI
access change; no second list).

## 5. Compatibility

- Nothing stored changes: the ring is in memory; `ai-access.json` keeps its two switches.
- No API field is renamed or removed; the new ones are additions. Old readers of `GET
  /api/traffic` and `GET /api/ai-access` work as before.
- `CHANGELOG.md`, Unreleased: "The activity shows who asked: the AI, you or bacnetio itself. An
  AI tool call stands as one row with its requests below; *Only AI* shows just those. What the AI
  reads now also appears in the device list." The change to `read_property` filling the page is a
  deliberate change of behaviour and is named as such.
- Manual (`docs/manual.md`), *Activity* and *AI access*, change in the same pull request.

## 6. Order of building

1. Source on the entry (task-local, default by route), in `GET /api/traffic`; tests that a
   request of every MCP tool carries *AI*, a page read *By hand*, the search *Program*.
2. Calls as entries of the ring with the link `call`; the short view reads from it.
3. The drawer: column, heads with folded requests, *Only AI*; five languages; browser tests in
   Chromium, Firefox and WebKit, at phone width too.
4. Values and object lists of MCP reads into the page.
5. Docs, manual, CHANGELOG, function list.

Each step leaves everything working; step 1 alone already answers finding 1.

## 7. Decisions

Decided by the maintainer on 15 December 2026.

1. **Three sources:** *AI*, *By hand*, *Program*. A request a person's click causes in the
   background (a list run after *Read*) is *By hand*; *Program* only for what runs without a click
   (asking known devices again, the update check).
2. **The separate list** *What the AI did* stays as a short view of the last five calls, with a link
   *All in the activity*: no function is lost.
3. **Folding:** heads with more than 5 requests are folded by default; a head with a failed request
   is always open, so problems show at once.
4. **What the AI reads goes into the page:** all reads over MCP, no switch. A redraw must keep the
   focus, typed input and open dialogs (as since #108); the age of the value and the source *AI*
   say where it comes from.
5. **Exports:** a value read by the AI counts as read by bacnetio, with the same age; the export
   says nothing about who read it.
6. **Ring size:** raised from 2000 to 5000 entries (about 2.5 MB): a device of 1246 objects without
   ReadPropertyMultiple makes several thousand requests, and 2000 would lose one run. Older entries
   show *older requests are no longer kept*.
7. **Name of the column:** *Source* (*Quelle*, *Source*, *Origine*, *Origen*).
8. **MCP `request_log`:** the AI sees the `source` of every entry, the person's own requests
   included, read-only.
