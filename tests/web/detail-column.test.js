// The point's details beside the list: closed by the user and remembered, the path never cut.
// `node --test tests/web/*.test.js`; a stub stands in for the document and the browser storage.

import { test } from "node:test";
import assert from "node:assert/strict";

const stored = new Map();
globalThis.document = { documentElement: {} };
globalThis.localStorage = { getItem: (key) => stored.get(key) ?? null, setItem: (key, value) => stored.set(key, value) };
const { loadDetailShut, saveDetailShut } = await import("../../web/memory.js");
const { detailHtml } = await import("../../web/point-detail.js");

const longPath = "Building A/Floor 2/Plant room/Air handling unit 3/Supply air";
const stateWith = (extra) => ({
  detailOpen: false, detailShut: false, held: [], watch: [], recording: null, device: { instance: 1 }, objectNames: {}, pointNames: {},
  writeUnlocked: false, asking: false, points: [], error: null, properties: null, priorityGrid: false,
  object: { type: 0, instance: 1, name: `${longPath}/Min`, description: "", present_value: "29.4", units: "%", status: "", priority_array: null },
  ...extra,
});

test("the closed details are remembered in the browser", () => {
  assert.equal(loadDetailShut(), false);
  saveDetailShut(true);
  assert.equal(loadDetailShut(), true);
  saveDetailShut(false);
  assert.equal(loadDetailShut(), false);
});

test("the details offer Close as a button and carry the shut mark only once closed", () => {
  const open = detailHtml(stateWith({}));
  assert.match(open, /<button type="button" class="quiet close-data" data-act="shut-detail">Close<\/button>/);
  assert.doesNotMatch(open, /class="detail[^"]*shut/);
  assert.match(detailHtml(stateWith({ detailShut: true })), /class="detail shut"/);
});

test("the path of the name is shown whole, to wrap instead of being cut", () => {
  assert.ok(detailHtml(stateWith({})).includes(`<span class="path" title="${longPath}/Min">${longPath}</span>`));
});
