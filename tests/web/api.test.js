import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.localStorage ??= { getItem: () => null, setItem() {} };
globalThis.document ??= { documentElement: {} };
const { api } = await import("../../web/api.js");

/** Answers the page's requests with `answers` in turn: an Error is a lost request. Returns what was asked. */
function serve(t, ...answers) {
  const asked = [];
  t.mock.method(globalThis, "fetch", async (path, { method }) => {
    asked.push(`${method} ${path}`);
    const answer = answers.shift();
    if (answer instanceof Error) throw answer;
    return new Response(JSON.stringify(answer));
  });
  return asked;
}
const lost = () => new TypeError("Load failed");

test("a reading request the browser lost is asked once more", async (t) => {
  const asked = serve(t, lost(), { points: [] });
  assert.deepEqual(await api.lastPoints(7), { points: [] });
  assert.deepEqual(asked, ["GET /api/devices/7/points/last", "GET /api/devices/7/points/last"]);
});

test("a reading request lost twice fails", async (t) => {
  const asked = serve(t, lost(), lost());
  await assert.rejects(api.scan());
  assert.equal(asked.length, 2);
});

test("a request that changes something is never sent again: it may have arrived", async (t) => {
  const asked = serve(t, lost(), {});
  await assert.rejects(api.write(7, 2, 1, 21, 8));
  assert.equal(asked.length, 1);
});

test("the messages poll is not asked again: its misses tell that bacnetio ended", async (t) => {
  const asked = serve(t, lost(), {});
  await assert.rejects(api.messages(0, 1000));
  assert.equal(asked.length, 1);
});
