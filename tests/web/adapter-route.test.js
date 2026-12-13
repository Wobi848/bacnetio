// Saying that the chosen adapter is the wrong one: what is asked, when it is said, and where.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {}, getElementById: () => null };
globalThis.window = { addEventListener() {} };
const { routeTarget, otherAdapter, routeNoticeHtml, searchRouteStripHtml } = await import("../../web/adapter-route.js");
const { setLanguage } = await import("../../web/i18n.js");

const wifi = { name: "wlp0s20f3", ip: "192.168.1.5" };
const wifiSecond = { name: "wlp0s20f3", ip: "10.9.9.5" };
const lo = { name: "lo", ip: "127.0.0.1" };
const state = (changes = {}) => ({
  settings: { subnet: "10.20.0.0/24", bbmd: "" },
  adapters: [wifi, wifiSecond, lo],
  adapter: wifi,
  link: "ip",
  mstp: {},
  sc: {},
  route: { to: "10.20.0.0/24", answer: lo },
  scan: { state: "done", devices: [] },
  ...changes,
});

test("only a finished address is asked, the BBMD before the subnet", () => {
  const target = (subnet, bbmd) => routeTarget({ subnet, bbmd });
  assert.equal(target("192.168.10.0/24", ""), "192.168.10.0/24");
  assert.equal(target(" 192.168.10.0/24 ", " 10.20.0.10 "), "10.20.0.10");
  assert.equal(target("192.168.10.0/24", "10.20.0.10:47809"), "10.20.0.10:47809");
  for (const unfinished of ["", "192.168.10.0", "192.168.10/24", "192.168.10.0/", "192.168.10.0/33"]) {
    assert.equal(target(unfinished, ""), "", unfinished);
  }
  for (const unfinished of ["10.20.0", "10.20.0.", "10.20.0.300", "10.20.0.10:"]) {
    // the BBMD counts: an unfinished one says nothing, also not about the subnet
    assert.equal(target("192.168.10.0/24", unfinished), "", unfinished);
  }
});

test("another adapter is named; the same one by another address, no route and old answers are not", () => {
  assert.equal(otherAdapter(state()), lo);
  assert.equal(otherAdapter(state({ adapter: lo })), null);
  assert.equal(otherAdapter(state({ route: { to: "10.20.0.0/24", answer: wifiSecond } })), null);
  assert.equal(otherAdapter(state({ route: { to: "10.20.0.0/24", answer: null } })), null);
  assert.equal(otherAdapter(state({ route: { to: "10.99.0.0/24", answer: lo } })), null);
  assert.equal(otherAdapter(state({ settings: { subnet: "", bbmd: "" } })), null);
});

test("nothing is said for MS/TP and BACnet/SC", () => {
  for (const other of [{ link: "mstp" }, { link: "sc" }, { mstp: { trunk: {} } }, { sc: { view: { hub: "wss://hub" } } }]) {
    assert.equal(otherAdapter(state(other)), null, JSON.stringify(other));
  }
});

test("the notice names both adapters and has the button, in every language", () => {
  setLanguage("de");
  const html = routeNoticeHtml(state());
  assert.match(html, /Dieses Netz ist über lo · 127\.0\.0\.1 erreichbar, gewählt ist wlp0s20f3 · 192\.168\.1\.5\. Antworten würden nicht ankommen\./);
  assert.match(html, /<button type="button" class="quiet" data-act="use-route-adapter">Adapter wechseln<\/button>/);
  for (const language of ["en", "fr", "it", "es"]) {
    setLanguage(language);
    assert.doesNotMatch(routeNoticeHtml(state()), /route\.|\{/, language);
  }
  assert.equal(routeNoticeHtml(state({ adapter: lo })), "");
});

test("after a search the notice comes only when it found nothing or devices stayed silent", () => {
  setLanguage("en");
  const after = (scan) => searchRouteStripHtml(state({ scan }));
  const device = { objects: { silent: false } };
  assert.match(after({ state: "done", devices: [] }), /use-route-adapter/);
  assert.match(after({ state: "failed", error: "the BBMD does not answer" }), /use-route-adapter/);
  assert.match(after({ state: "done", devices: [{ objects: { silent: true } }] }), /use-route-adapter/);
  // a narrowed search that found nothing keeps the site's devices
  assert.match(after({ state: "done", devices: [device], notes: [{ code: "no_answer_at_address" }] }), /use-route-adapter/);
  assert.equal(after({ state: "done", devices: [device], notes: [] }), "");
  assert.equal(after({ state: "idle" }), "");
  assert.equal(after({ state: "running", devices: [] }), "");
  assert.equal(after({ state: "done", devices: [], remembered_ms: 1 }), "");
  // the server refused to start it, such as a BBMD that did not answer
  assert.match(searchRouteStripHtml(state({ scan: { state: "idle" }, searchRefused: "no answer" })), /use-route-adapter/);
});
