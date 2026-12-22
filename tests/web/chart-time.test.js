// The time marks of a chart sit on round local times, also across the change between summer and
// winter time. `node --test tests/web/*.test.js`.

process.env.TZ = "Europe/Zurich";

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };
const { timeTicks } = await import("../../web/chart.js");

const localHours = (ticks) => ticks.map(({ ms }) => {
  const time = new Date(ms);
  return `${String(time.getHours()).padStart(2, "0")}:${String(time.getMinutes()).padStart(2, "0")}`;
});

test("marks stay on round local hours after the clock went back", () => {
  // 24 October 2026, 00:00 local (summer time) to 26 October: winter time begins on the 25th at 03:00
  const from = Date.parse("2026-10-23T22:00:00Z");
  const ticks = timeTicks(from, from + 48 * 3600e3, 5);
  assert.deepEqual(localHours(ticks).filter((hour) => !["00:00", "12:00"].includes(hour)), [], localHours(ticks).join(" "));
});

test("marks stay in order and a day mark is midnight, also in the 23 and 25 hours days", () => {
  const from = Date.parse("2026-03-27T23:00:00Z");
  const ticks = timeTicks(from, from + 5 * 24 * 3600e3, 6);
  assert.ok(ticks.every((tick, index) => index === 0 || tick.ms > ticks[index - 1].ms));
  assert.ok(localHours(ticks).every((hour) => hour === "00:00"), localHours(ticks).join(" "));
});
