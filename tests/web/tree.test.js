// Opening and closing a device in the navigation tree.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { deviceExpanded, treeHtml } = await import("../../web/tree.js");
const { setLanguage } = await import("../../web/i18n.js");

const device = { instance: 18, name: "Room 18", address: "10.0.0.5", network: null, objects: { read: 2, total: 2, done: true, error: null, types: { 2: 2 } } };

/** The tree with one device, which is the open one while its points are still being read. */
function tree({ open, treeOpen = {}, treeCurrent = null }) {
  setLanguage("en");
  return treeHtml({ scan: { devices: [device] }, device: open ? device : null, points: null, reading: open, sitePoints: {}, treeOpen, treeCurrent, structure: {}, held: [], marks: {}, plugins: [], sites: [] });
}

const expanded = (html) => /data-act="tree-toggle"[^>]*aria-expanded="true"/.test(html);
const showsParts = (html) => html.includes("Plant parts show once the device is read");

test("a device is closed until it is opened or expanded", () => {
  for (const [state, shown] of [[{ open: false }, false], [{ open: true }, true], [{ open: false, treeOpen: { 18: true } }, true]]) {
    assert.equal(expanded(tree(state)), shown, JSON.stringify(state));
    assert.equal(showsParts(tree(state)), shown, JSON.stringify(state));
  }
});

test("the toggle closes the open device too, also while its points are read", () => {
  const html = tree({ open: true, treeOpen: { 18: false } });
  assert.equal(expanded(html), false);
  assert.equal(showsParts(html), false);
  assert.equal(expanded(tree({ open: true, treeOpen: { 18: true } })), true);
});

test("a device is expanded when the open one is not closed, or any one is expanded", () => {
  const open = { device, treeOpen: {} };
  assert.equal(deviceExpanded(open, 18), true);
  assert.equal(deviceExpanded({ ...open, treeOpen: { 18: false } }, 18), false);
  assert.equal(deviceExpanded({ device: null, treeOpen: {} }, 18), false);
  assert.equal(deviceExpanded({ device: null, treeOpen: { 18: true } }, 18), true);
});

test("the tree has one focus stop: the row last focused, else the open device, else the first", () => {
  const stop = (html) => [...html.matchAll(/<div[^>]*tabindex="0"[^>]*>/g)].map((match) => /id="([^"]*)"/.exec(match[0])[1]);
  assert.deepEqual(stop(tree({ open: false })), ["tree:18"]);
  assert.deepEqual(stop(tree({ open: false, treeOpen: { 18: true } })), ["tree:18"]);
  assert.deepEqual(stop(tree({ open: true })), ["tree:18"]);
  assert.deepEqual(stop(tree({ open: false, treeOpen: { 18: true }, treeCurrent: "tree:18:type:2" })), ["tree:18:type:2"]);
  assert.deepEqual(stop(tree({ open: false, treeCurrent: "tree:99" })), ["tree:18"]);
});
