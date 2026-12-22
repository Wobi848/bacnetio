// What a finger can reach: words that were only a tooltip are also given by a tap (data-tip), and
// what a phone cannot use (AI access, keyboard shortcuts, MS/TP) is left out of the settings and
// the help where /api/info says so.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {}, matchMedia: () => ({ matches: false, addEventListener() {} }) };
globalThis.activeTheme = () => "light";
globalThis.location = { port: "18080" };
const { requestsHtml } = await import("../../web/devices.js");
const { sideHtml } = await import("../../web/compare.js");
const { modeHtml } = await import("../../web/recording.js");
const { pluginMarksHtml } = await import("../../web/plugins.js");
const { GUIDES, guidesFor, helpText, HELP_FILES } = await import("../../web/help.js");
const { activityHtml, newActivity } = await import("../../web/activity.js");
const { viewSettings } = await import("../../web/settings.js");
const { setLanguage, LANGUAGE_FILES } = await import("../../web/i18n.js");
const { tipAttributes } = await import("../../web/html.js");

setLanguage("en");

/** The value of `data-tip` in a piece of HTML, or null. */
const tipOf = (html) => html.match(/data-tip="([^"]*)"/)?.[1] ?? null;

test("tipAttributes gives the tooltip and the tap the same escaped words", () => {
  assert.equal(tipAttributes('a "b" <c>'), 'title="a &quot;b&quot; &lt;c&gt;" data-tip="a &quot;b&quot; &lt;c&gt;"');
});

test("why a request failed is given by a tap as well as by the tooltip", () => {
  const html = requestsHtml([{ at_ms: 1200, what: "ReadProperty", took_ms: 30, failed: "timeout", code: "abort" }]);
  assert.ok(tipOf(html)?.includes("abort"), html);
});

test("what an extension found is given by a tap", () => {
  const state = { plugins: [{ id: "p", name: "Check", on: true }], marks: { p: [{ device: 7, text: "Name too long" }] } };
  assert.equal(tipOf(pluginMarksHtml(state, 7)), "Check: Name too long");
});

test("what differs in a comparison is given by a tap", () => {
  const point = { type: 0, instance: 1, name: "T", value: "1", units: null, status: "" };
  const html = sideHtml({ instance: 5 }, point, ["value"]);
  assert.equal(tipOf(html), "another value");
  assert.equal(tipOf(sideHtml({ instance: 5 }, point, [])), null, "nothing to tell, no tap");
});

test("a refused COV is explained by a tap", () => {
  const html = modeHtml({ device: 1, type: 0, instance: 1, mode: "cov", cov_refused: true });
  assert.ok(tipOf(html), html);
});

const settingsState = (extra) => ({
  version: "0.8.1", scan: {}, ai: null, plugins: [], update: null, capture: null, sc: { view: null }, scAvailable: true, settingsFolds: {}, ...extra,
});

test("settings: the app has no AI access and no keyboard shortcuts, a computer has both", () => {
  const phone = viewSettings(settingsState({ aiAvailable: false, android: true })).html;
  assert.doesNotMatch(phone, /id="settings-ai"/);
  assert.doesNotMatch(phone, /data-group="ai"/);
  assert.doesNotMatch(phone, /data-guide="keys"/);
  const computer = viewSettings(settingsState({ aiAvailable: true, android: false })).html;
  assert.match(computer, /id="settings-ai"/);
  assert.match(computer, /data-group="ai"/);
  assert.match(computer, /data-guide="keys"/);
});

test("help: the guides on MS/TP, AI access and keys are left out where they do not apply", () => {
  const ids = (state) => guidesFor(state).map((guide) => guide.id);
  const computer = { mstpAvailable: true, aiAvailable: true, android: false };
  assert.deepEqual(ids(computer), GUIDES.map((guide) => guide.id), "nothing changes on a computer");
  const phone = ids({ mstpAvailable: false, aiAvailable: false, android: true });
  for (const id of ["mstp", "ai", "keys"]) assert.ok(!phone.includes(id), id);
  assert.equal(phone.length, GUIDES.length - 3);
});

test("no text says a computer where a phone is meant", () => {
  const texts = (language) => Object.entries(LANGUAGE_FILES[language].texts);
  const computer = { en: /this computer/, de: /diesem Computer\b|dieses Computers\b/, fr: /cet ordinateur/, it: /questo computer/, es: /este ordenador/ };
  // the clock and the saved file are about the BACnet device, so they name this computer or phone
  const both = /or phone|oder Telefon|ou téléphone|o telefono|o teléfono/;
  const allowed = new Set(["ai.lead", "clock.set", "clock.confirm", "file.hint", "sc.keyKept", "sc.keyNotKept", "sc.rememberKey", "sc.filesHint", "scNoHub"]);
  for (const language of Object.keys(computer)) {
    for (const [key, text] of texts(language)) {
      if (typeof text !== "string" || !computer[language].test(text)) continue;
      assert.ok(allowed.has(key) && (key === "ai.lead" || both.test(text)), `${language} ${key}: ${text}`);
    }
  }
});

test("activity: the filter for AI is left out where there is no AI access", () => {
  const html = (aiAvailable) => activityHtml({ aiAvailable, activity: { ...newActivity(), open: true }, scan: { devices: [] } });
  assert.match(html(true), /data-act="activity-ai"/);
  assert.doesNotMatch(html(false), /data-act="activity-ai"/);
});

test("help: no guide names Ctrl or a key where there is no keyboard, in any language", () => {
  assert.equal(helpText("choose {pick} now.{keys: Ctrl+F searches.}"), "choose with Ctrl + click now. Ctrl+F searches.");
  const touch = helpText("choose {pick} now.{keys: Ctrl+F searches.}", true);
  assert.match(touch, /boxes of <b>Choose several<\/b> now\.$/);
  for (const [language, guides] of Object.entries(HELP_FILES)) {
    setLanguage(language);
    for (const id of GUIDES.map((guide) => guide.id).filter((id) => id !== "keys")) {
      const texts = [guides[id].intro, ...(guides[id].steps ?? []), ...(guides[id].causes ?? [])];
      for (const text of texts) assert.doesNotMatch(helpText(text, true), /Ctrl|Strg/, `${language} ${id}: ${text}`);
    }
  }
  setLanguage("en");
});
