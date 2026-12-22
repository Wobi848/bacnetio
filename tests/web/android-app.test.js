// What the page tells the Android app, and what it offers only there (android/…/MainActivity.kt).

import { test } from "node:test";
import assert from "node:assert/strict";

const told = [];
globalThis.document = { documentElement: { dataset: {} }, addEventListener() {} };
globalThis.window = { addEventListener() {} };
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.bacnetioAndroid = { language: (code) => told.push(code) };
const { currentLanguage, setLanguage } = await import("../../web/i18n.js");
const { newVersionLink } = await import("../../web/settings.js");
const update = { version: "0.9.0", url: "https://github.com/Wobi848/bacnetio/releases/tag/v0.9.0" };

test("the app learns the page's language at the start and when it changes", () => {
  assert.deepEqual(told, [currentLanguage()]);
  setLanguage("it");
  assert.equal(told.at(-1), "it");
  setLanguage("en");
});

test("the app is offered its own file, a browser the page of the release", () => {
  assert.match(newVersionLink(update), /href="https:\/\/github\.com\/Wobi848\/bacnetio\/releases\/download\/v0\.9\.0\/bacnetio-android\.apk"/);
  delete globalThis.bacnetioAndroid;
  assert.match(newVersionLink(update), /href="[^"]*\/releases\/tag\/v0\.9\.0"/);
});
