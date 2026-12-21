// The adapter pulled out while bacnetio is on a trunk (docs/concept-mstp.md, "The adapter is pulled
// out"): the sidebar says so in place of the timing, offers the one way back, and says that held
// values stay held.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { trunkHtml } = await import("../../web/mstp.js");
const { viewLog } = await import("../../web/log.js");
const { setLanguage } = await import("../../web/i18n.js");

const timing = { token_rotations: 330, expired_requests: 0, late_replies: 0, deferred_starts: 0, token_retries: 0, token_regenerations: 0, longest_wake_delay_ms: 1.2, dedicated_thread: true };
const trunk = { port: "/dev/ttyUSB0", baud: 38400, station: 9, max_master: 127, timing, adapter_lost: false };
const sidebar = (changes, held = []) => ({ held, mstp: { trunk: { ...trunk, ...changes }, leaving: false } });

test("with the adapter there, the sidebar shows the timing and the way off the trunk", () => {
  setLanguage("en");
  const html = trunkHtml(sidebar({}));
  assert.match(html, /On the trunk as station 9, 38400 baud/);
  assert.match(html, /answered the token in time/i);
  assert.match(html, /data-act="mstp-leave"/);
  assert.doesNotMatch(html, /mstp-way-back/);
});

test("with the adapter gone, the sidebar says so instead of the timing and offers one way back", () => {
  setLanguage("en");
  const html = trunkHtml(sidebar({ adapter_lost: true, timing: null }));
  assert.match(html, /role="alert">The adapter on \/dev\/ttyUSB0 is gone/);
  assert.doesNotMatch(html, /mstp-timing|in time|mstp-leave/);
  assert.equal([...html.matchAll(/<button/g)].length, 1);
  assert.match(html, /<button type="button" data-act="mstp-way-back">Listen to the trunk again<\/button>/);
  assert.doesNotMatch(html, /class="quiet"/, "the next step is filled, not a quiet tool");
});

test("values held stay held, and the page says that releasing them needs the trunk", () => {
  setLanguage("en");
  assert.doesNotMatch(trunkHtml(sidebar({ adapter_lost: true, timing: null })), /still hold/);
  assert.match(trunkHtml(sidebar({ adapter_lost: true, timing: null }, [{}])), /You still hold a value\. It stays held\. Releasing it needs the trunk again/);
  assert.match(trunkHtml(sidebar({ adapter_lost: true, timing: null }, [{}, {}])), /You still hold 2 values\./);
});

test("the log entry of the loss is told in the language of the page", () => {
  const entry = { time: 1, device: 4194303, type: 8, instance: 4194303, object: "device,4194303", priority: null, action: "command", error: null, value: "The adapter on /dev/ttyUSB0 is gone: bacnetio lost the MS/TP trunk it had joined as station 9" };
  const html = (language) => {
    setLanguage(language);
    return viewLog({ held: [], log: [entry], leaving: false, scan: { state: "done", devices: [] }, objectUnits: {}, sitePoints: {}, sites: [] }).html;
  };
  assert.match(html("en"), /The adapter on \/dev\/ttyUSB0 is gone: BACnetIO lost the trunk it had joined as station 9/);
  assert.match(html("de"), /Der Adapter an \/dev\/ttyUSB0 ist weg/);
});
