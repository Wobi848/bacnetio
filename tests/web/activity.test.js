import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };

const { setLanguage } = await import("../../web/i18n.js");
const { deviceLabel, lineText, linesHtml, newActivity, resultText, shownEntries, takeTraffic, tookText } = await import("../../web/activity.js");

const request = (id, extra = {}) => ({
  id, at: 1765000000123, kind: "request", device: 1001, name: "AHU-01", service: "ReadProperty", what: "Analog value 12 present-value",
  took_ms: 38, open: false, result: "ok", problem: false, retry: null, count: null, ...extra,
});
const answer = (entries, extra = {}) => ({ run: 1, next: 9, waiting: [], last_minute: { ok: 1, problems: 0 }, entries, ...extra });

test("the results read in words of the language, the reasons as the server words them", () => {
  setLanguage("en");
  assert.equal(resultText(request(1)), "ok");
  assert.equal(resultText(request(1, { result: "no answer, asked again (2 of 3)" })), "no answer, asked again (2 of 3)");
  assert.equal(resultText(request(1, { result: "error: property / unknown-property" })), "error: property / unknown-property");
  assert.equal(resultText({ ...request(1), kind: "who_is", result: "3 I-Am", count: 3 }), "3 I-Am");
  setLanguage("de");
  assert.equal(resultText(request(1, { result: "no answer, asked again (2 of 3)" })), "keine Antwort, nochmals gefragt (2 von 3)");
  assert.equal(resultText(request(1, { result: "refused by the device (abort: segmentation not supported)" })), "vom Gerät abgewiesen (Abort: segmentation not supported)");
  assert.equal(resultText(request(1, { result: "no answer (after 3 tries, 6.0 s)" })), "keine Antwort (nach 3 Versuchen, 6.0 s)");
  assert.equal(resultText({ ...request(1), kind: "cov", count: 4 }), "4 erhalten");
  setLanguage("en");
});

test("a line names its device, or the search, or the address alone", () => {
  setLanguage("en");
  assert.equal(deviceLabel(request(1)), "AHU-01");
  assert.equal(deviceLabel(request(1, { name: null })), "Device 1001");
  assert.equal(deviceLabel(request(1, { device: null, name: null })), "(address only)");
  assert.equal(deviceLabel({ ...request(1), kind: "who_is", device: null }), "(search)");
  assert.equal(tookText(request(1)), "38 ms");
  assert.equal(tookText(request(1, { took_ms: 2104 })), "2.1 s");
  assert.equal(tookText({ ...request(1), took_ms: null }), "—");
  assert.match(lineText(request(1)), /AHU-01  ReadProperty Analog value 12 present-value  38 ms  ok$/);
});

test("a request of the AI says so in its line", () => {
  assert.match(lineText(request(1, { source: "ai" })), /present-value, by the AI  38 ms  ok$/);
});

test("a changed entry replaces its line, the newest line comes first", () => {
  const activity = newActivity();
  takeTraffic(activity, answer([request(1, { open: true, result: "waiting" }), request(2)]));
  takeTraffic(activity, answer([request(1)], { next: 10 }));
  assert.deepEqual(shownEntries(activity).map((entry) => [entry.id, entry.result]), [[2, "ok"], [1, "ok"]]);
  assert.equal(activity.next, 10);
});

test("the filters show one device, or only problems", () => {
  const activity = newActivity();
  takeTraffic(activity, answer([request(1), request(2, { device: 1002, name: "AHU-02", problem: true, result: "no answer" })]));
  activity.device = "1002";
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [2]);
  activity.device = "";
  activity.onlyProblems = true;
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [2]);
  assert.match(linesHtml(activity), /act-line problem/);
  activity.device = "1001";
  setLanguage("en");
  assert.match(linesHtml(activity), /No line matches the filter/);
});

test("a server that was started anew drops the lines and is asked from the beginning", () => {
  const activity = newActivity();
  assert.equal(takeTraffic(activity, answer([request(1)])), true);
  assert.equal(takeTraffic(activity, answer([request(1, { took_ms: 5 })], { run: 2, next: 3 })), false);
  assert.equal(activity.entries.size, 0);
  assert.equal(activity.next, 0);
  assert.equal(takeTraffic(activity, answer([request(1, { took_ms: 5 })], { run: 2, next: 3 })), true);
  assert.equal(activity.entries.size, 1);
});

test("lines cleared stay away when the server sends an open one again", () => {
  const activity = newActivity();
  takeTraffic(activity, answer([request(1, { open: true, result: "waiting" })]));
  activity.clearedBefore = 1;
  activity.entries = new Map();
  takeTraffic(activity, answer([request(1, { open: true, result: "waiting" }), request(2)]));
  assert.deepEqual([...activity.entries.keys()], [2]);
});
