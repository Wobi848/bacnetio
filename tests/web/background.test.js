// Settings → Look offers the backgrounds of the active theme only; each theme keeps its own choice.

import { test } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInThisContext } from "node:vm";

const stored = new Map();
const system = { matches: false, addEventListener() {} };
globalThis.localStorage = { getItem: (key) => stored.get(key) ?? null, setItem: (key, value) => stored.set(key, value) };
globalThis.matchMedia = () => system;
globalThis.document = { documentElement: { dataset: {} }, addEventListener() {} };
globalThis.window = { addEventListener() {} };
globalThis.getComputedStyle = () => ({ getPropertyValue: () => "" });
// theme.js is a plain script in <head>, not a module
runInThisContext(readFileSync(new URL("../../web/theme.js", import.meta.url), "utf8"));
const { backgroundsHtml, setBackground, setTheme } = await import("../../web/settings.js");

const offered = () => [...backgroundsHtml().matchAll(/data-background="(\w+)"/g)].map((match) => match[1]);
const pressed = () => backgroundsHtml().match(/data-background="(\w+)" aria-pressed="true"/)[1];
const LIGHT = ["white", "grey", "warm"];
const DARK = ["navy", "graphite", "black"];

test("a chosen theme offers its own backgrounds, whatever the system uses", () => {
  for (const systemDark of [false, true]) {
    system.matches = systemDark;
    setTheme("light");
    assert.deepEqual(offered(), LIGHT);
    setTheme("dark");
    assert.deepEqual(offered(), DARK);
  }
});

test("Automatic offers the backgrounds of the theme the system uses now", () => {
  setTheme("auto");
  system.matches = false;
  assert.deepEqual(offered(), LIGHT);
  system.matches = true;
  assert.deepEqual(offered(), DARK);
});

test("each theme keeps the background stored for it", () => {
  stored.set("bacnetio.background.light", "warm");
  stored.set("bacnetio.background.dark", "black");
  setTheme("light");
  assert.equal(pressed(), "warm");
  setTheme("dark");
  assert.equal(pressed(), "black");
  setBackground("dark", "graphite");
  assert.equal(pressed(), "graphite");
  assert.equal(stored.get("bacnetio.background.light"), "warm");
});
