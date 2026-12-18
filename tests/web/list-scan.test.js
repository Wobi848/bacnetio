// A device whose object list did not come complete: what the tree, the device list and the
// problems say of it, and the pause typed for a scan of its list.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { listGap, listRunMenuHtml, listRunText, listScanHtml, parsePause } = await import("../../web/list-scan.js");
const { treeHtml } = await import("../../web/tree.js");
const { setLanguage } = await import("../../web/i18n.js");
const { noFilters } = await import("../../web/device-filter.js");

const device = (objects) => ({ instance: 18, name: "Room 18", address: "10.0.0.5", network: 36, mac: "12", found_by: "who_is", objects });
const listState = { scan: { state: "done", devices: [] }, filters: noFilters(), lastView: "all", shown: null, listRun: null, menu: "lists" };
const stopped = { read: 98, total: 119, asked: 98, done: false, error: "the scan of the object list was stopped", types: {} };
const failed = { read: 0, total: null, done: false, error: "timeout", types: {} };

test("a list that stopped part way says how far it got, one never read says so", () => {
  assert.deepEqual(listGap(stopped), { kind: "incomplete", read: 98, total: 119 });
  assert.deepEqual(listGap(failed), { kind: "notRead" });
  assert.equal(listGap({ read: 119, total: 119, done: true, error: null }), null);
  assert.equal(listGap(undefined), null);
});

test("a device that answered the search is not offline in the tree", () => {
  setLanguage("en");
  const state = { scan: { devices: [device(stopped), { ...device(failed), instance: 19 }] }, device: null, sitePoints: {}, treeOpen: {}, structure: {}, held: [], marks: {}, plugins: [], treeView: "type", settings: { subnet: "10.0.0.0/24", bbmd: "" }, sites: [] };
  const html = treeHtml(state);
  assert.doesNotMatch(html, /Offline/);
  assert.match(html, /title="List incomplete: 98 of 119: The scan of the object list was stopped.">98 \/ 119</);
  assert.match(html, /title="List not read: timeout">not read</);
});

test("a device counts the entries of its object list, the device object included", () => {
  setLanguage("en");
  const complete = { read: 119, total: 119, done: true, error: null, types: {} };
  const state = { scan: { devices: [device(complete)] }, device: null, sitePoints: {}, treeOpen: {}, structure: {}, held: [], marks: {}, plugins: [], treeView: "type", settings: { subnet: "10.0.0.0/24", bbmd: "" }, sites: [] };
  assert.match(treeHtml(state), /<span class="count">119<\/span>/);
});

test("the details offer to go on where the list stopped", () => {
  setLanguage("en");
  const state = { listScan: null, listPause: "0" };
  const html = listScanHtml(state, device(stopped));
  assert.match(html, /data-act="list-scan">Continue object list</);
  assert.match(html, /Goes on after entry 98/);
  const running = listScanHtml({ listScan: { device: 18, view: { state: "running", read: 11, total: 119 } }, listPause: "500" }, device(stopped));
  assert.match(running, /data-act="list-stop">Stop reading the list</);
  assert.match(running, /11 of 119 entries/);
  // a stop waits for the request in flight, and says so meanwhile
  const stopping = listScanHtml({ listScan: { device: 18, stopping: true, view: { state: "running", read: 11, total: 119 } }, listPause: "500" }, device(stopped));
  assert.match(stopping, /data-act="list-stop" disabled>Stopping after the request in flight …</);
});

test("with gaps in the list, the objects read and the entry to go on after are told apart", () => {
  setLanguage("en");
  const state = { listScan: null, listPause: "0" };
  const gaps = listScanHtml(state, device({ ...stopped, asked: 100 }));
  assert.match(gaps, /List incomplete: 98 of 119/);
  assert.match(gaps, /Goes on after entry 100 /);
  const allAsked = listScanHtml(state, device({ ...stopped, read: 117, asked: 119 }));
  assert.match(allAsked, /List incomplete: 117 of 119/);
  assert.match(allAsked, /Asks again for the entries without an answer/);
  assert.doesNotMatch(allAsked, /Goes on after entry/);
});

test("the menu over many lists sets the same pause as the details, and the run tells what it skipped", () => {
  setLanguage("en");
  const state = { ...listState, chosenDevices: [], listPause: "750" };
  const menu = listRunMenuHtml(state, [device(stopped)]);
  assert.match(menu, /Pause between requests \(ms\)<input id="lists-pause" class="mono" inputmode="numeric" value="750">/);
  assert.match(listScanHtml(state, device(stopped)), /id="list-pause" class="mono" inputmode="numeric" value="750"/);
  assert.equal(listRunText({ ended: 3, total: 5, skipped: [] }), "Object lists 3 of 5");
  assert.equal(listRunText({ ended: 3, total: 5, skipped: [18] }), "Object lists 3 of 5 · 1 skipped, being read already");
});

test("the menu offers the selected devices with their number, and nothing when none is selected", () => {
  setLanguage("en");
  const state = { ...listState, scan: { state: "done", devices: [device(stopped), { ...device(stopped), instance: 19 }] }, chosenDevices: [18, 19], listPause: "0" };
  assert.match(listRunMenuHtml(state, [device(stopped)]), /data-act="lists-chosen">Of the selected devices \(2\)</);
  assert.doesNotMatch(listRunMenuHtml({ ...state, chosenDevices: [] }, [device(stopped)]), /lists-chosen/);
});

test("a complete list read again that stopped stays, and the details say so", () => {
  setLanguage("en");
  const complete = { read: 119, total: 119, done: true, error: null, types: {} };
  const stoppedAgain = { listScan: { device: 18, view: { state: "stopped", read: 4, total: 119, error: null } }, listPause: "0" };
  const html = listScanHtml(stoppedAgain, device(complete));
  assert.match(html, /data-state="done">Read completely: 119 entries Reading it again did not finish; the complete list read before stays\.</);
  assert.match(html, /data-act="list-scan">Read object list again</);
  assert.doesNotMatch(listScanHtml({ listScan: null, listPause: "0" }, device(complete)), /did not finish/);
});

test("a list of a site opened from memory is not called complete before it is read", () => {
  setLanguage("en");
  const remembered = { read: 119, total: 119, done: true, error: null, types: {}, remembered: true };
  const html = listScanHtml({ listScan: null, listPause: "0" }, device(remembered));
  assert.match(html, /data-state="remembered">Remembered with the site: 119 entries\./);
  assert.doesNotMatch(html, /Read completely/);
  assert.match(html, /data-act="list-scan">Read object list</);
});

test("the pause is a whole number of milliseconds up to ten seconds", () => {
  assert.equal(parsePause(""), 0);
  assert.equal(parsePause(" 250 "), 250);
  assert.equal(parsePause("10000"), 10000);
  for (const typed of ["10001", "-1", "0.5", "abc"]) assert.equal(parsePause(typed), null, typed);
});

test("a list left part way by a stopped reading says why in the user's language", () => {
  setLanguage("de");
  const byReading = { read: 41, total: 119, done: false, error: "the reading of the device was stopped", types: {} };
  const state = { scan: { devices: [device(byReading)] }, device: null, sitePoints: {}, treeOpen: {}, structure: {}, held: [], marks: {}, plugins: [], treeView: "type", settings: { subnet: "10.0.0.0/24", bbmd: "" }, sites: [] };
  const html = treeHtml(state);
  assert.match(html, /Das Lesen des Geräts wurde abgebrochen\./);
  assert.doesNotMatch(html, /the reading of the device was stopped/);
  setLanguage("en");
});

test("a list whose length could not be read says so in the user's language", () => {
  setLanguage("de");
  const noLength = { read: 0, total: null, done: false, error: "cannot read the length of the object list: no answer", types: {} };
  const html = listScanHtml({ listScan: null, listPause: "0" }, device(noLength));
  assert.match(html, /Die Länge der Objektliste lässt sich nicht lesen: keine Antwort/);
  setLanguage("en");
});
