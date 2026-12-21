---
name: simulator
description: "Add or extend a simulated BACnet device in bacnetio's examples/ or in a Rust test so that a behaviour seen on a real plant (no segmentation, small APDU, path names, many objects, alarms, schedules, refused services, another program on the port) has a test without a real device. Use when fixing a field problem, when a test needs data no simulator has, or when a browser test needs another device."
---

# Simulators in examples/

Tests never touch real devices (AGENTS.md). Every behaviour from the field gets a simulator that
shows it, then a test against it.

## The simulators

- `simulated_plant.rs`: AHU-01 (1001), mixed object types, trend log, schedule
- `simulated_sc.rs`: a BACnet/SC hub with SC-AHU (5001) on it and the site's certificate files
  written into a folder (docs/concept-sc.md); the browser tests choose those files
- `simulated_site.rs`: ~60 devices on consecutive addresses, four routers (Router-A is the BBMD),
  network 42 named by two routers; the devices behind the routers are library devices with points
  (`tests/common/routed_station.rs`, behind the relay of the slow and lossy links: a slow trunk
  behind Router-B, one station losing every eighth request, device IDs answered twice);
  `tests/simulated_site.rs` starts it in the test process
- `simulated_mstp.rs`: a device on a pseudo-terminal; `--fault wrong-baud|keeps-token|no-answer`
  makes it a raw station that fails like a real one (`tests/mstp_faults.rs`, started through
  `tests/common/pty_trunk.rs`)
- `simulated_controller.rs`: a controller named by paths like a DDC, 170+ points, no segmentation

The current list is `examples/`; the README's table and `docs/manual.md` (Simulators) describe each
one.

Each takes `<IP> [port]`, binds to its own address (`share_port_by_address`), so several share one
host and port; the browser tests run them on `127.0.0.2` / `127.0.0.3`, port 47809
(`tests/ui/helpers.mjs`). Rust tests build devices in code with `tests/common/mod.rs`
(`simulated_device`), each test on its own ports.

## Steps

1. Prefer a device built inside the Rust test (`tests/common`) when only that test needs it.
2. Extend an example when the browser tests or the maintainer's demos need it; a new example only
   for a device that differs in kind.
3. Make the behaviour explicit and commented: `Segmentation::NONE`, a small max APDU, objects out of
   service, state texts, long names, a service the device refuses.
4. Names and numbers are made up; never copy a real site's names or addresses.
5. A new example gets a row in the README's simulator table (`tests/docs.rs` fails otherwise) and in
   `docs/manual.md` (Simulators), with how to start it.
6. Update tests that count objects of the example (`tests/ui/*.test.mjs` match names and counts).
7. Run the full check set (skill browser-tests).
