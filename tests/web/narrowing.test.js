// The search settings that narrow a search: the networks field and the switch for the object
// lists, and what the site says of a device whose list the search left out.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { narrowRequest, parseNetworks } = await import("../../web/narrowing.js");
const { state } = await import("../../web/store.js");
const { siteProblems } = await import("../../web/problems.js");
const { treeHtml } = await import("../../web/tree.js");
const { setLanguage } = await import("../../web/i18n.js");

const settings = (changed) => ({ ...state.settings, ...changed });

test("the networks field takes numbers and ranges separated by commas", () => {
  assert.deepEqual(parseNetworks("166"), [166]);
  assert.deepEqual(parseNetworks("166, 170-173"), [166, 170, 171, 172, 173]);
  assert.deepEqual(parseNetworks(" 5 - 6 ,7"), [5, 6, 7]);
  for (const wrong of ["thirty", "166,", "175-170", "1-70000", "36;37"]) assert.equal(parseNetworks(wrong), null, wrong);
  assert.deepEqual(narrowRequest(settings({ network: "166, 170-171" }), true), { networks: [166, 170, 171] });
  assert.deepEqual(narrowRequest(settings({ network: "36-" }), true), { invalid: "36-", key: "narrow.notNetworks" });
  assert.deepEqual(narrowRequest(settings({ idFrom: "x" }), true), { invalid: "x", key: "narrow.notNumber" });
});

test("the search reads no object lists unless the switch is turned on", () => {
  assert.equal(state.settings.listsInSearch, false);
  assert.deepEqual(narrowRequest(settings({}), true), {});
  assert.deepEqual(narrowRequest(settings({ listsInSearch: true }), true), { object_lists: true });
});

test("a device whose list the search did not read is neither offline nor a problem", () => {
  setLanguage("en");
  const unread = { instance: 18, name: "Room 18", address: "10.0.0.5", network: null, mac: null, found_by: "who_is", objects: { read: 0, total: null, done: false, error: null, silent: false, types: {} } };
  const site = { scan: { devices: [unread] }, device: null, sitePoints: {}, treeOpen: {}, structure: {}, held: [], marks: {}, plugins: [], treeView: "type", settings: { subnet: "10.0.0.0/24", bbmd: "" }, sites: [] };
  assert.deepEqual(siteProblems(site), []);
  const tree = treeHtml(site);
  assert.match(tree, /Room 18/);
  assert.doesNotMatch(tree, /Offline|not read|chip/);
});
