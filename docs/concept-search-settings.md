# Concept: shorter search settings

Status: built on 2 December 2026 (branch `search-settings-short`), the adapter notice on 13 December 2026; approved the same day (the maintainer chose the groups, then: explanations off by
default, one switch in the dialog head, "die comments sind eh unnötig wenn der user die app kennt").

## Why

The maintainer, on the phone (2 December 2026): "Ist da nicht immer einfach viel zu viel Text für
nichts? Kann man das nicht ausklappbar machen". The dialog *Search settings* shows every field with
a hint of two to four lines under it: on a phone the fields drown in text, and *Search with these
settings* is far below. Most fields are for large or slow sites and stay empty on most searches;
their hints are needed once.

## Proposal

The same on every width and for BACnet/IP, MS/TP and BACnet/SC:

```
Search settings                               [Show explanations]

Connection   [BACnet/IP | MS/TP | BACnet/SC]
Adapter      [Wi-Fi 192.168.10.5        v]
Plant subnet [192.168.10.0/24           ]
BBMD         [                          ]
Port         [47808                     ]

> Narrow the search                      (closed)
> Slow devices · timeout 5 s             (open: something is set in it)

                 [Cancel] [Search with these settings]   (always visible at the bottom)
```

1. **Two foldable groups** for the fields most searches leave empty:
   - *Narrow the search*: *Only networks*, *Only this IP or router* (BACnet/IP), *Device IDs from
     / to*, and the line that such a search adds to the site's devices.
   - *Slow devices*: *Read the object lists during the search*, *Timeout*, *Retries*.

   A group is closed while nothing in it is set, and open when something is; its title then names
   what is set (*Narrow the search · networks 166, 170-175*, *Slow devices · timeout 5 s, lists
   read*), so nothing set is ever hidden. Opened or closed by hand, it stays so while the dialog is
   open, also when the page is drawn anew.
2. **Explanations off by default.** The lead line and the hints under the fields are hidden. A
   button in the dialog head, *Show explanations* / *Hide explanations*, shows or hides all of them
   at once, with today's full words; the choice is remembered in this browser. The in-app help (key
   `?`) and the manual explain the fields as well.
3. **The buttons stay visible**: *Cancel* and *Search with these settings* (or the MS/TP and SC
   buttons) stand at the bottom of the dialog and do not scroll away.

Nothing else changes: the same fields, the same checks, the same keys (Enter searches, Esc closes).

## Functions and where they live on

| Function | Today | Afterwards | Test |
|---|---|---|---|
| Only networks, only this IP or router, device ID range | in the dialog, always open | group *Narrow the search*, open when set | `ui/` search settings tests (opened first where needed), new test for the groups |
| Read the object lists during the search | in the dialog | group *Slow devices* | as above |
| Timeout, retries of the search | in the dialog | group *Slow devices* | as above |
| Hints of every field and the lead line | always shown | hidden; *Show explanations* in the dialog head shows all, remembered | browser test; texts of the button in five languages |

`docs/concept.md` 3.3 rows of these functions name the group as their place.

## Compatibility

No stored setting changes. `CHANGELOG.md`: Changed, the search settings shorter.

## Order of building

1. ✓ The groups with their open state and titles; tests that open them (`ui/60-search-folds`).
2. ✓ The switch *Show explanations*, remembered (`web/memory.js`); its texts in five languages.
3. ✓ The buttons at the bottom; screenshots at 390, 1366 and 1920 px, light and dark, for IP, MS/TP
   and SC.

## The wrong network adapter, said before the search

Status: approved by the maintainer on 13 December 2026; built the same day (branch
`guardian/adapter-hint`).

With a plant subnet or BBMD that the chosen adapter does not reach (Wi-Fi chosen, the plant behind a
VPN or on `lo`), the system sends from another adapter's address. The devices answer to that
address, and the BACnet library takes unicast only for the chosen adapter's address: every device
looks like *no answer* although the plant answers.

- `GET /api/adapters/route?to=` answers which listed adapter the system sends from to an address. It
  connects a UDP socket, which looks the route up and sends nothing.
- When that is another adapter than the chosen one, a notice directly below the adapter field names
  both, with the button *Switch adapter*. It never switches by itself and never blocks the search.
- **Which field counts:** the BBMD before the plant subnet. A search first registers at the BBMD
  (`src/connection.rs`) and sends nothing else before the BBMD has accepted, so the answer of the
  BBMD is the first one that has to arrive.
- The same notice stands above the device list, before the general notes, after a search that found
  no device, could not start (a BBMD that seems not to answer) or found devices that answer no
  request. The page makes it, not `src/diagnosis.rs`: it has to appear when the search failed and so
  has no notes, and to go as soon as the adapter is switched.
- The notice after a search judges what the search started with (adapter, BBMD or subnet), not the
  settings of now, so changing them afterwards neither makes nor hides it; the button clears it. In
  the dialog, the last notice stays while a changed complete address waits for its answer, and goes
  at once for an empty or unfinished one.
- Two adapters in the same subnet stay a mismatch when the system sends from the other one, as the
  answers really are dropped then.
- Not for MS/TP and BACnet/SC. Another address of the chosen adapter is not said. A plant behind a
  router in the adapter's own subnet goes out over that adapter, so there is nothing to say.
- *Only this IP or router* is not looked at.
