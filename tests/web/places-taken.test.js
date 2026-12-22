import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };
const { api, placesTaken } = await import("../../web/api.js");

test("only requests about devices count as slow ones that hold the browser's places", async (context) => {
  const answers = [];
  context.mock.method(globalThis, "fetch", () => new Promise((answer) => answers.push(() => answer(new Response("null")))));
  const fromMemory = [api.sites(), api.held(), api.log(), api.recording(), api.info(), api.scan(), api.events()];
  assert.equal(placesTaken(), false, "left open by a bacnetio that hangs");
  const fromDevices = [1, 2, 3, 4, 5, 6].map((instance) => api.object(1001, 0, instance));
  assert.equal(placesTaken(), true);
  answers.forEach((answer) => answer());
  await Promise.all([...fromMemory, ...fromDevices]);
  assert.equal(placesTaken(), false);
});
