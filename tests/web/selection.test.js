// Choosing rows as in a file manager (web/selection.js).

import { test } from "node:test";
import assert from "node:assert/strict";
import { choose, moveFrom, rangeBetween } from "../../web/selection.js";

const shown = ["a", "b", "c", "d", "e"];

test("a click chooses one row and makes it the anchor", () => {
  assert.deepEqual(choose({ shown, chosen: ["a", "b"], anchor: "a" }, "d"), { chosen: ["d"], anchor: "d" });
});

test("Ctrl+click adds a row and takes it away again", () => {
  const added = choose({ shown, chosen: ["a"], anchor: "a" }, "c", { toggle: true });
  assert.deepEqual(added, { chosen: ["a", "c"], anchor: "c" });
  assert.deepEqual(choose({ shown, ...added }, "a", { toggle: true }), { chosen: ["c"], anchor: "a" });
});

test("Shift+click chooses the range from the anchor, in either direction, and keeps the anchor", () => {
  assert.deepEqual(choose({ shown, chosen: ["b"], anchor: "b" }, "d", { range: true }), { chosen: ["b", "c", "d"], anchor: "b" });
  assert.deepEqual(choose({ shown, chosen: ["d"], anchor: "d" }, "b", { range: true }), { chosen: ["b", "c", "d"], anchor: "d" });
});

test("Ctrl+Shift+click adds the range to what was chosen", () => {
  assert.deepEqual(choose({ shown, chosen: ["a", "b"], anchor: "b" }, "d", { toggle: true, range: true }), { chosen: ["a", "b", "c", "d"], anchor: "b" });
});

test("Shift+click without an anchor chooses the row, an anchor no longer shown too", () => {
  assert.deepEqual(choose({ shown, chosen: [], anchor: null }, "c", { range: true }), { chosen: ["c"], anchor: "c" });
  assert.deepEqual(choose({ shown, chosen: ["x"], anchor: "x" }, "c", { range: true }), { chosen: ["c"], anchor: "c" });
});

test("a range of a row not shown is that row alone", () => {
  assert.deepEqual(rangeBetween(shown, "a", "x"), ["x"]);
});

test("moving stays inside the list and starts at the first row, End at the last, when nothing is chosen yet", () => {
  assert.equal(moveFrom(shown, "b", 1), "c");
  assert.equal(moveFrom(shown, "a", -1), "a");
  assert.equal(moveFrom(shown, "d", 10), "e");
  assert.equal(moveFrom(shown, "b", -Infinity), "a");
  assert.equal(moveFrom(shown, null, 1), "a");
  assert.equal(moveFrom(shown, null, -1), "a");
  assert.equal(moveFrom(shown, null, Infinity), "e");
  assert.equal(moveFrom([], "a", 1), null);
});
