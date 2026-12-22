import { test } from "node:test";
import assert from "node:assert/strict";

const { MISSES_FOR_END, answered, missed, newOutside, restartLoaded, restartSeen } = await import("../../web/outside.js");

const changes = (overrides = {}) => ({ events: 0, log: 0, held: 0, recording: 1, sites: 2, ...overrides });

test("one missed answer is not an end, several in a row are", () => {
  const outside = newOutside();
  for (let miss = 1; miss < MISSES_FOR_END; miss++) {
    assert.equal(missed(outside), false);
    assert.equal(outside.ended, false);
  }
  assert.equal(missed(outside), true, "the miss that makes the end says so once");
  assert.equal(outside.ended, true);
  assert.equal(missed(outside), false, "later misses are not news");
});

test("an answer between two misses starts the count again", () => {
  const outside = newOutside();
  missed(outside);
  answered(outside, changes());
  assert.equal(missed(outside), false);
  assert.equal(outside.ended, false);
});

test("the first answer is the baseline; later answers name the parts that differ", () => {
  const outside = newOutside();
  assert.deepEqual(answered(outside, changes()).due, []);
  assert.deepEqual(answered(outside, changes()).due, []);
  assert.deepEqual(answered(outside, changes({ events: 1, held: 3 })).due, ["events", "held"]);
  assert.deepEqual(answered(outside, changes({ events: 1, held: 3 })).due, []);
});

test("an answer after an end says that bacnetio is back", () => {
  const outside = newOutside();
  answered(outside, changes());
  for (let miss = 0; miss < MISSES_FOR_END; miss++) missed(outside);
  const result = answered(outside, changes({ sites: 5 }));
  assert.equal(result.back, true);
  assert.deepEqual(result.due, ["sites"], "what changed meanwhile is loaded");
  assert.equal(outside.ended, false);
  assert.equal(answered(outside, changes({ sites: 5 })).back, false);
});

test("a server that sends no counters asks for nothing", () => {
  const outside = newOutside();
  answered(outside, changes());
  assert.deepEqual(answered(outside, undefined).due, []);
  assert.deepEqual(answered(outside, changes()).due, [], "the baseline is kept");
});

test("after a new process the counters are not compared with the old ones, and its first answer is the base", () => {
  const outside = newOutside();
  answered(outside, changes({ events: 7 }));
  const result = answered(outside, changes({ events: 0 }), true);
  assert.deepEqual(result.due, []);
  assert.deepEqual(answered(outside, changes({ events: 1 })).due, ["events"], "a change after the restart answer is not lost");
});

test("a restart counts as handled only after its state was loaded", () => {
  const outside = newOutside();
  assert.equal(outside.restarting, false);
  restartSeen(outside);
  // the next answer finds the same run again: the restart is still open
  assert.equal(answered(outside, changes()).restarting, true);
  restartLoaded(outside);
  assert.equal(answered(outside, changes()).restarting, false);
});
