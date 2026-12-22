// The recording's poll fetches only the newer samples: they must fit what the page holds, or the
// page asks for everything. `node --test tests/web/*.test.js`.

import { test } from "node:test";
import assert from "node:assert/strict";

const { askAfter, mergedRecording } = await import("../../web/recording-merge.js");

const point = (instance, samples, count = samples.length) => ({ device: 1, type: 0, instance, samples, count, mode: "poll" });
const recording = (...points) => ({ running: true, interval_s: 1, points });

test("newer samples are put behind the held ones", () => {
  const held = recording(point(1, [[1000, 1], [2000, 2]]), point(2, [[1000, 5], [2000, null]]));
  const answer = recording(point(1, [[3000, 3]], 3), point(2, [[3000, 6]], 3));
  const merged = mergedRecording(held, answer);
  assert.deepEqual(merged.points.map((each) => each.samples.map(([ms]) => ms)), [[1000, 2000, 3000], [1000, 2000, 3000]]);
});

test("a value that comes late from a slow device is added, and nothing twice", () => {
  const held = recording(point(1, [[101_000, 1], [102_000, 2]]), point(2, [[101_000, 5]]));
  assert.equal(askAfter(held), 72_000, "asked again from before the newest one");
  const answer = recording(point(1, [[101_000, 1], [102_000, 2], [103_000, 3]], 3), point(2, [[101_000, 5], [102_000, 6]], 2));
  assert.deepEqual(mergedRecording(held, answer).points.map((each) => each.samples), [
    [[101_000, 1], [102_000, 2], [103_000, 3]], [[101_000, 5], [102_000, 6]],
  ]);
});

test("the oldest go when the server dropped them", () => {
  const held = recording(point(1, [[1000, 1], [2000, 2]]));
  const merged = mergedRecording(held, recording(point(1, [[3000, 3]], 2)));
  assert.deepEqual(merged.points[0].samples, [[2000, 2], [3000, 3]]);
});

test("a cleared recording, a changed set of points or a clock set back ask for everything", () => {
  const held = recording(point(1, [[1000, 1], [2000, 2]]));
  // cleared, and one new sample: the server holds 1, the page would hold 3
  assert.deepEqual(mergedRecording(held, recording(point(1, [[3000, 3]], 1))).points[0].samples, [[3000, 3]]);
  // cleared and nothing newer yet is the same as 0 held
  assert.deepEqual(mergedRecording(held, recording(point(1, [], 0))).points[0].samples, []);
  // a point added or replaced
  assert.equal(mergedRecording(held, recording(point(1, []), point(2, []))), null);
  assert.equal(mergedRecording(held, recording(point(2, [[3000, 3]], 3))), null);
  // the server holds samples this page has not got (a clock set back: older times came in)
  assert.equal(mergedRecording(held, recording(point(1, [], 3))), null);
  assert.equal(mergedRecording(null, recording(point(1, []))), null);
});

test("no sample yet: nothing to ask after", () => {
  assert.equal(askAfter(recording(point(1, []))), null);
  assert.equal(askAfter(null), null);
});
