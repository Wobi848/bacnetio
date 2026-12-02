# Concept: shorter search settings

Status: approved on 2 December 2026 (the maintainer chose "groups + short hints"); **built** on 2 December 2026, all three steps.

## Why

The maintainer, on the phone (2 December 2026): "Ist da nicht immer einfach viel zu viel Text für
nichts? Kann man das nicht ausklappbar machen". The dialog *Search settings* shows every field with
a hint of two to four lines under it: on a phone the fields drown in text, and *Search with these
settings* is far below. Most fields are for large or slow sites and stay empty on most searches;
their hints are needed once.

## Proposal

The same on every width and for BACnet/IP, MS/TP and BACnet/SC:

```
Search settings
Where bacnetio looks for devices. Changes apply to the next search.

Connection   [BACnet/IP | MS/TP | BACnet/SC]
Adapter      [Wi-Fi 192.168.10.5        v]
  The adapter on the plant's network. More
Plant subnet [192.168.10.0/24           ]
  For a plant behind a VPN. More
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
2. **One line per hint.** Each hint says in one short line what the field is for; the rest of
   today's text is behind *More* beside it (a small fold of its own, closed by default). No hint
   loses its words: today's text is the long one.
3. **The buttons stay visible**: *Cancel* and *Search with these settings* (or the MS/TP and SC
   buttons) stand at the bottom of the dialog and do not scroll away.

Nothing else changes: the same fields, the same checks, the same keys (Enter searches, Esc closes).

## Functions and where they live on

| Function | Today | Afterwards | Test |
|---|---|---|---|
| Only networks, only this IP or router, device ID range | in the dialog, always open | group *Narrow the search*, open when set | `ui/` search settings tests (opened first where needed), new test for the groups |
| Read the object lists during the search | in the dialog | group *Slow devices* | as above |
| Timeout, retries of the search | in the dialog | group *Slow devices* | as above |
| Hints of every field | 2–4 lines | one line, *More* for the rest | language test: both texts in five languages |

`docs/concept.md` 3.3 rows of these functions name the group as their place.

## Compatibility

No stored setting changes. `CHANGELOG.md`: Changed, the search settings shorter.

## Order of building

1. ✓ The groups with their open state and titles; tests that open them (`ui/60-search-folds`).
2. ✓ Short hints with *More*; texts in five languages.
3. ✓ The buttons at the bottom; screenshots at 390, 1366 and 1920 px, light and dark, for IP, MS/TP
   and SC.
