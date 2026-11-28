// The timeout and retries typed in the search settings or for a device, as the API takes them.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { parseTiming } = await import("../../web/waiting.js");

test("empty fields leave the waiting to the client", () => {
  assert.deepEqual(parseTiming("", " "), {});
});

test("seconds go to the server as milliseconds, with a comma as well", () => {
  assert.deepEqual(parseTiming("8", "0"), { timeout_ms: 8000, retries: 0 });
  assert.deepEqual(parseTiming("0,5", ""), { timeout_ms: 500 });
  assert.deepEqual(parseTiming("", "3"), { retries: 3 });
});

test("a value out of the limits or not a number is refused", () => {
  for (const [timeout, retries] of [["0.4", ""], ["61", ""], ["abc", ""], ["", "6"], ["", "1.5"], ["", "-1"]]) {
    assert.equal(parseTiming(timeout, retries), null, `${timeout} / ${retries}`);
  }
});
