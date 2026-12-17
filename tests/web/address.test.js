// Addresses of devices behind a router: the station in the form of its network, the router apart.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { isRouted, linkText, stationText } = await import("../../web/format.js");
const { setLanguage } = await import("../../web/i18n.js");

test("a station address reads in the form of its network", () => {
  setLanguage("en");
  assert.equal(stationText("C0A80A13BAC0"), "192.168.10.19:47808");
  assert.equal(stationText("0A000005BAC1"), "10.0.0.5:47809");
  assert.equal(stationText("0C"), "MS/TP station 12");
  assert.equal(stationText("001A"), "001A");
  assert.equal(stationText(""), "");
});

test("a router on a trunk is named as an MS/TP station, one on IP by its address", () => {
  setLanguage("en");
  assert.equal(linkText("MS/TP 1"), "MS/TP station 1");
  assert.equal(linkText("192.168.10.5"), "192.168.10.5");
  setLanguage("de");
  assert.equal(linkText("MS/TP 1"), "MS/TP-Station 1");
});

test("a device is routed when it has a network number", () => {
  assert.equal(isRouted({ network: 40 }), true);
  assert.equal(isRouted({ network: null }), false);
  assert.equal(isRouted({}), false);
});
