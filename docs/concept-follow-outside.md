# Concept: the open page follows what changes outside it

Built on 22 December 2026 (branch `safe-values`). The page is often left open for hours while
something else changes: BACnetIO is ended or started again, a second window opens another site or
releases a value, the AI access writes, an alarm message comes in. Before, the page went on showing
what it had, and a person could write on the strength of it.

## How it works

- The page asks `GET /api/messages` every few seconds anyway. The answer carries `run` (which start
  of BACnetIO answers) and `changes`, a counter for each part: alarm messages, log, held values,
  recording, sites. Only a part whose counter moved is loaded, from BACnetIO, never from the plant.
- No answer: one miss is not an end. After that a notice above the page says that BACnetIO is not
  running and that the values are old.
- An answer that does not come within 8 s counts as missed too: BACnetIO hangs, and the notice says
  that in other words. A browser sends only six requests to a server at a time; while slow ones (a
  silent device) hold all of them, more misses are needed, since the question may still wait in the
  browser. Only requests about devices count for that; the others are answered from memory, and one
  left open is itself a sign that BACnetIO hangs.
- Another `run`: the page loads the new process. The area, the open device where it is still known,
  filters and typed text stay. The unlock and every open question about writing, releasing, leaving
  or discarding close, since they rested on the old process; so does a change of many points, which
  says how many it had written.
- Another window shows another site: this page shows it too, once it is complete, so that what it
  exports is what it shows.
- A redraw from outside waits while a list field is in use or the pointer is on a chart.

## Decisions

- Polling and not a push channel: the page has the poll already, and it also notices the end.
- What is written, released or deleted is named by site, device, object and value, never by its
  place in a list, as another window may have changed the list.

Tests: `tests/web/outside.test.js`, `tests/web/places-taken.test.js`, `tests/ui/78-outside` to `83-outside-restart-writes`,
`ui/89-hanging`, `ui/05-recording-restart` (the recording set aside shows by itself).
