import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };

const { setLanguage } = await import("../../web/i18n.js");
const { callText, deviceLabel, lineText, linesHtml, newActivity, nowHtml, resultText, shownEntries, shownLines, takeTraffic, tookText } = await import("../../web/activity.js");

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

test("a line says who asked: the AI, the person or bacnetio itself", () => {
  setLanguage("en");
  assert.match(lineText(request(1, { source: "ai" })), /\.123  AI  AHU-01  ReadProperty/);
  assert.match(lineText(request(1, { source: "hand" })), /  By hand  AHU-01/);
  assert.match(lineText(request(1, { source: "program" })), /  Program  AHU-01/);
  setLanguage("de");
  assert.match(lineText(request(1, { source: "ai" })), /  KI  AHU-01/);
  assert.match(linesHtml(withLines([request(1, { source: "hand" })])), /<span class="act-source">Von Hand<\/span>/);
  setLanguage("en");
});

const call = (id, extra = {}) => ({
  id, at: 1765000000100, kind: "ai_call", source: "ai", device: 1001, name: "AHU-01", service: "read_property", what: "",
  tool: "read_property", requests: 0, took_ms: 1200, open: false, result: "ok", problem: false, retry: null, count: null, ...extra,
});
const below = (id, callId, extra = {}) => request(id, { source: "ai", call: callId, ...extra });

function withLines(entries) {
  const activity = newActivity();
  takeTraffic(activity, answer(entries));
  return activity;
}

test("a call of the AI is a head with its requests below, folded when it has more than five", () => {
  const few = withLines([call(1, { requests: 2 }), below(2, 1), below(3, 1), request(4, { source: "hand" })]);
  assert.deepEqual(shownLines(few).map((line) => [line.entry.id, line.child]), [[4, false], [1, false], [3, true], [2, true]]);
  const many = [call(1, { requests: 6 }), ...[2, 3, 4, 5, 6, 7].map((id) => below(id, 1))];
  const folded = withLines(many);
  assert.deepEqual(shownEntries(folded).map((entry) => entry.id), [1]);
  assert.match(linesHtml(folded), /aria-expanded="false"/);
  setLanguage("en");
  assert.match(linesHtml(folded), /<code>read_property<\/code> Read property · 6 requests/);
  folded.folds[1] = true;
  assert.equal(shownEntries(folded).length, 7);
  // a failed request keeps its call open, so the problem shows at once
  const failed = withLines([call(1, { requests: 6, problem: true, result: "partly: 1 of 6 failed" }), ...many.slice(1, 6), below(7, 1, { problem: true, result: "no answer" })]);
  assert.equal(shownEntries(failed).length, 7);
  assert.equal(resultText(failed.entries.get(1)), "partly: 1 of 6 failed");
  setLanguage("de");
  assert.equal(resultText(failed.entries.get(1)), "teilweise: 1 von 6 fehlgeschlagen");
  assert.equal(resultText(call(1, { open: true, result: "running" })), "läuft");
  assert.equal(resultText(call(1, { decision: "declined" })), "von dir abgelehnt");
  setLanguage("en");
  assert.equal(resultText(call(1, { result: "error: device 5 is not known" })), "error: device 5 is not known");
});

test("Only AI shows the AI's calls with their requests, and combines with the other filters", () => {
  const activity = withLines([call(1, { requests: 2, device: null }), below(2, 1, { device: 1002, problem: true }), below(3, 1), request(4, { source: "hand", problem: true }), request(5, { source: "program" })]);
  activity.onlyAi = true;
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [1, 3, 2]);
  activity.onlyProblems = true;
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [1, 2], "the call stands for its failed request");
  activity.onlyProblems = false;
  activity.device = "1002";
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [1, 2]);
  activity.onlyAi = false;
  activity.device = "";
  assert.deepEqual(shownEntries(activity).map((entry) => entry.id), [5, 4, 1, 3, 2]);
});

test("a call copies itself with its requests, also while folded", () => {
  setLanguage("en");
  const activity = withLines([call(1, { requests: 6 }), ...[2, 3, 4, 5, 6, 7].map((id) => below(id, 1))]);
  const text = callText(activity, activity.entries.get(1)).split("\n");
  assert.equal(text.length, 7);
  assert.match(text[0], /AI  AHU-01  read_property · Read property · 6 requests  1\.2 s  ok$/);
  assert.match(text[1], /^  ↳ .*AI  AHU-01  ReadProperty/);
});

test("the head says when older entries are no longer kept", () => {
  setLanguage("en");
  const activity = withLines([request(1)]);
  assert.doesNotMatch(nowHtml(activity), /no longer kept/);
  takeTraffic(activity, answer([], { dropped: 3 }));
  assert.match(nowHtml(activity), /Older requests are no longer kept/);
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
