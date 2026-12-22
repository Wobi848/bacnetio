// The daily look for a new version: asked at most once a day, also where the browser keeps nothing.

import { test } from "node:test";
import assert from "node:assert/strict";

// the redraw is not under test: every element it asks for is one that accepts anything
const sink = new Proxy(function sink() {}, { get: (_, key) => (key === Symbol.toPrimitive ? () => "" : sink), set: () => true, apply: () => sink });
globalThis.document = { documentElement: {}, body: sink, title: "", addEventListener() {}, getElementById: () => sink, querySelectorAll: () => [], querySelector: () => null, activeElement: null };
globalThis.window = { addEventListener() {}, matchMedia: () => ({ matches: false }) };
globalThis.ResizeObserver = class { observe() {} disconnect() {} };
globalThis.localStorage = {
  getItem() { throw new Error("storage blocked"); },
  setItem() { throw new Error("storage blocked"); },
  removeItem() { throw new Error("storage blocked"); },
};
let asked = 0;
globalThis.fetch = async () => {
  asked += 1;
  return { ok: true, text: async () => JSON.stringify({ current: "1.0.0", latest: null, newer: false }) };
};
const { state } = await import("../../web/store.js");
const { checkForUpdate, updateCheckDue } = await import("../../web/update.js");

test("with the browser's storage blocked the check is asked once, not at every poll", async () => {
  state.version = "1.0.0";
  assert.equal(updateCheckDue(), true);
  await checkForUpdate();
  assert.equal(asked, 1);
  assert.equal(updateCheckDue(), false, "the answer is kept in memory");
  await checkForUpdate();
  assert.equal(asked, 1);
});
