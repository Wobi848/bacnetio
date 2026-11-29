// One ReadProperty by hand: what was typed in the form, as the API takes it.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { singleReadOf, singleReadRequest } = await import("../../web/single-read.js");

test("the form starts with the device object's name", () => {
  assert.deepEqual(singleReadRequest(singleReadOf(1001)), { type: 8, instance: 1001, property: "object-name" });
});

test("an array index goes only when given, and entry 0 counts", () => {
  assert.equal(singleReadRequest({ ...singleReadOf(7), index: " 0 " }).array_index, 0);
});

test("a missing or no whole number sends nothing", () => {
  for (const change of [{ instance: "" }, { instance: "1.5" }, { instance: "-1" }, { property: " " }, { index: "x" }]) {
    assert.equal(singleReadRequest({ ...singleReadOf(7), ...change }), null, JSON.stringify(change));
  }
});
