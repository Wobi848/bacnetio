# Concept: the AI proposes a write, the person confirms it in BACnetIO

Date: 2026-12-06 · Status: **approved on 2026-12-06** with every recommendation of the open questions (branch `concept-traffic-drawer`); **built** (server, page, docs; `tests/mcp_write.rs`, `ui/64-ai-proposal`). Besides the concept: a confirmation and switching proposals on must carry the page's `Origin`, which keeps out the MCP channel and other web pages; a proposed release of a value bacnetio does not hold asks first, as by hand; proposal ids count on from the start time, so an id of an earlier run never names a proposal of this one. This does not keep out a program with a shell on this computer: it can send any header, and write through the local API as a person does by hand, without a proposal. So an AI program on the computer that runs BACnetIO for a plant gets no shell.

## 1. Why

The maintainer answered "yes" to "may the AI write in BACnetIO, with a confirmation" (5 December
2026). Today the AI only reads (docs/concept-ai.md, "Writing to plants: none"). A technician who
finds an overridden output with the AI has to write the release by hand, in a second program, from
what the AI said.

## 2. The rule that does not change

**The AI never writes by itself.** It can only *propose* a write. Nothing goes to the plant until a
person confirms that write in BACnetIO's own page, in the same dialog as a write by hand, behind the
same unlock. A prompt or the AI over its MCP connection cannot confirm a write, nor can another web
page. Only a click in BACnetIO's page does. (A program with a shell on this computer can use the
local API as a person does; that is outside what this rule can hold, see the status line.)

## 3. Proposal

1. **A switch of its own:** under *AI access*, *The AI may propose writes*, off by default and kept
   over restarts. While it is off the new tools do not exist for the AI.
2. **Two new MCP tools:**
   - `propose_write` takes a device, object, property, value and priority, with a reason in words.
   - `propose_release` takes a device, object and priority.

   The property is the present value of a commandable object (one with a priority array); other
   properties stay for the person to change in BACnetIO. The server checks each proposal like a
   write from the page: the object exists and has a priority array, the value fits the type and the
   priority is 1 to 16. It answers *proposed, waiting for
   the person* with an id. It never answers *written*.
3. **In the page:**
   - The status bar shows a chip *AI proposes 1 write*, in the colour of a warning.
   - A click opens the write dialog, filled in. It shows the device, object, property, current
     value, new value and priority, with the AI's reason quoted and marked as coming from the AI.
   - The dialog has the same unlock and confirmation as a write by hand, with two buttons:
     *Write* (or *Release*) and *Decline*.
4. **After the decision:**
   - Written values go into the write log and *Held by you* like any other. The entry says
     *proposed by the AI, confirmed by you*, with the time.
   - The AI can ask `proposal_state` and learns *waiting*, *written*, *declined*, *lapsed* or
     *failed* (with the device's refusal as `error`).
5. **Limits:**
   - At most 5 proposals wait at a time; more are refused.
   - A proposal not decided within 10 minutes lapses.
   - Proposals are lost at a restart.
   - Each proposal is one value. The AI cannot propose a write to many points at once, a restart,
     a clock change or an acknowledgement.
6. **On a trunk or SC network** it works the same, through the same write path.

## 4. Writing to plants

- **Unlock:** The write session unlock of the page is required, as for every write. A proposal does
  not unlock anything.
- **Confirmation:** The confirmation is the existing write dialog in the page, showing the current
  and the new value, the priority, and the AI's reason marked as such.
- **Log:** The entry is the existing write log entry, plus *proposed by the AI*, and goes into
  *What the AI did* too.
- **Leaving check:** Values the AI proposed and you wrote are held by you and show in the leaving
  check like any other.
- **Refused at the server:**
  - a proposal while the switch is off;
  - more than 5 waiting;
  - an object that does not exist or has no priority array, or another property than the present
    value;
  - a value of the wrong type;
  - a priority outside 1 to 16;
  - a confirmation that does not come from the page. The confirmation route keeps the page's
    Host/Origin guard and is not reachable through `/mcp`.

## 5. Functions and where they live on

| Function | Old place | New place | Test |
|---|---|---|---|
| AI access, reading only | *Settings → AI access* | unchanged | `ui/59-ai-access`, `tests/mcp.rs` |
| The AI may propose writes (switch) | — (new) | *Settings → AI access* | new `tests/mcp_write.rs`, `ui/64-ai-proposal` |
| Confirm or decline a proposed write | — (new) | status bar chip → write dialog | new `ui/64-ai-proposal` |
| Write and release | details, action row | unchanged; also from a proposal | `ui/03-write` |

## 6. Compatibility

- Stored files only gain fields: `ai-access.json` keeps the new switch as `may_propose`, and a
  write log entry of a confirmed proposal gets `proposed_by_ai`. Files without them load as before;
  the switch defaults to off, so an AI set up today still only reads.
- `docs/api.md` gets the tools and routes.
- `CHANGELOG.md`: "The AI can propose a write or a release; it only happens when you confirm it in
  BACnetIO. Off until switched on under AI access."

## 7. Order of building

1. Server:
   - the switch and the two tools;
   - checks as for a write, the waiting list and the limits;
   - tests showing that nothing is written without the page's confirmation, and that a
     confirmation through `/mcp` or from another origin is refused.
2. Page: the chip, the dialog filled from the proposal, *Write* and *Decline*, the log entry.
   Browser test.
3. Docs:
   - `docs/manual.md`, the help guide for AI access, `docs/concept-ai.md` ("Writing to plants"
     points here);
   - `docs/concept.md` 3.3.

## 8. Open for the decision

1. **A switch of its own**, off by default? *Recommendation:* yes, so that reading stays the safe
   default.
2. **What may be proposed:** only a value and a release of one point? *Recommendation:* yes for
   now. Many points, restart, clock and acknowledgement can come later, each with its own decision.
3. **Lapse after 10 minutes**, at most 5 waiting? *Recommendation:* yes.
