// In the Android app a file made in the page is handed over by its address (web/download.js).

import { afterEach, test } from "node:test";
import assert from "node:assert/strict";

const clicked = [];
globalThis.document = { createElement: () => ({ click() { clicked.push({ href: this.href, name: this.download }); } }) };
globalThis.FileReader = class {
  async readAsDataURL(blob) {
    this.result = `data:${blob.type};base64,${Buffer.from(await blob.arrayBuffer()).toString("base64")}`;
    this.onload();
  }
};
const { download, saveBlob } = await import("../../web/download.js");

afterEach(() => { clicked.length = 0; delete globalThis.bacnetioAndroid; });

test("the app gets each file once, by the address it was told, with name and content", async () => {
  globalThis.bacnetioAndroid = {};
  await Promise.all([download("a/b.txt", "Zürich"), saveBlob("c.bin", new Blob([Uint8Array.of(0, 255)]))]);
  const first = clicked.find((file) => file.name === "a_b.txt");
  const second = clicked.find((file) => file.name === "c.bin");
  const file = globalThis.bacnetioTakeFile(first.href);
  assert.equal(file.name, "a_b.txt");
  assert.equal(Buffer.from(file.data, "base64").toString(), "Zürich");
  assert.deepEqual([...Buffer.from(globalThis.bacnetioTakeFile(second.href).data, "base64")], [0, 255]);
  assert.equal(globalThis.bacnetioTakeFile(first.href), null);
});

test("a browser keeps nothing back", async () => {
  await download("a.txt", "x");
  assert.equal(clicked.length, 1);
  assert.equal(globalThis.bacnetioTakeFile(clicked[0].href), null);
});
