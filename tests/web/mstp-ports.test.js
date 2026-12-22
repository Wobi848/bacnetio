// The serial ports of MS/TP follow what is plugged in while the search settings are open.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {}, getElementById: () => null, visibilityState: "visible" };
globalThis.window = { addEventListener() {} };
const { portToChoose } = await import("../../web/mstp.js");

const com1 = { name: "COM1", usb: false };
const com7 = { name: "COM7", usb: true };
const com8 = { name: "COM8", usb: true };

test("a USB adapter just plugged in is chosen", () => {
  assert.equal(portToChoose([com1], [com7, com1], "COM1"), "COM7");
});

test("a USB adapter already chosen stays when another is plugged in", () => {
  assert.equal(portToChoose([com7, com1], [com7, com8, com1], "COM7"), "COM7");
});

test("pulled out, the next port is chosen, and the adapter again once it is back", () => {
  assert.equal(portToChoose([com7, com1], [com1], "COM7"), "COM1");
  assert.equal(portToChoose([com1], [com7, com1], "COM1"), "COM7");
  assert.equal(portToChoose([com7], [], "COM7"), "");
});

test("the first list keeps the port chosen before, else takes its first", () => {
  assert.equal(portToChoose([], [com7, com1], "COM1"), "COM1");
  assert.equal(portToChoose([], [com7, com1], ""), "COM7");
});
