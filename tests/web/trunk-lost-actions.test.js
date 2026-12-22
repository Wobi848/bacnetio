// With the adapter of the trunk pulled out, nothing in the page takes the trunk as connected
// (docs/concept-mstp.md, "The adapter is pulled out"): the status bar says it and a plugged-in adapter shows
// (Search and the search over IP are in tests/ui/78 and 79).

import { test } from "node:test";
import assert from "node:assert/strict";

const calls = [];
globalThis.document = { documentElement: {}, addEventListener() {}, getElementById: () => ({ classList: { toggle() {}, add() {}, remove() {} }, set textContent(text) { console.log("toast:", text); } }), querySelector: () => null, querySelectorAll: () => [], visibilityState: "visible", hidden: false };
globalThis.window = { addEventListener() {} };
globalThis.fetch = async (path, options) => {
  calls.push(`${options.method} ${path}`);
  const answers = { "/api/serial-ports": [{ name: "/dev/ttyUSB1", usb: true }], "/api/scan": { state: "idle", connected: false }, "/api/log": [] };
  const body = answers[path] ?? null;
  return { ok: true, status: 200, text: async () => (body ? JSON.stringify(body) : "") };
};
const { state } = await import("../../web/store.js");
const { statusHtml, searchScope } = await import("../../web/shell.js");
const { refreshSerialPorts } = await import("../../web/mstp-actions.js");
const { setLanguage } = await import("../../web/i18n.js");

const lost = { port: "/dev/ttyUSB0", baud: 38400, station: 9, max_master: 127, timing: null, adapter_lost: true };

test("the status bar says that the adapter is gone, not the speed of the trunk", () => {
  setLanguage("en");
  state.mstp.trunk = lost;
  assert.match(statusHtml(state), /MS\/TP: adapter gone/);
  assert.doesNotMatch(statusHtml(state), /38400/);
  assert.equal(searchScope(state), "/dev/ttyUSB0");
  state.mstp.trunk = { ...lost, adapter_lost: false };
  assert.match(statusHtml(state), /MS\/TP 38400 baud/);
});

test("the port can be chosen with the adapter gone: an adapter plugged in shows", async () => {
  state.mstp.trunk = lost;
  state.link = "mstp";
  state.menu = "network";
  state.mstp.listening = false;
  state.mstp.ports = [];
  await refreshSerialPorts();
  assert.deepEqual(state.mstp.ports.map((port) => port.name), ["/dev/ttyUSB1"]);
  state.mstp.trunk = { ...lost, adapter_lost: false };
  state.mstp.ports = [];
  await refreshSerialPorts();
  assert.deepEqual(state.mstp.ports, [], "on a trunk the port is in use");
});
