// A redraw waits for the release and its click (web/redraw.js).

import { test } from "node:test";
import assert from "node:assert/strict";

const listeners = {};
const listen = (type, listener) => { listeners[type] = listener; };
globalThis.document = { addEventListener: listen };
globalThis.window = { addEventListener: listen };
const { installRedraw, putOff } = await import("../../web/redraw.js");
installRedraw();

const pointer = (type, pointerType) => listeners[type]({ type, pointerType, isPrimary: true, button: 0 });

test("a redraw that throws is reported and does not stop the others", (context) => {
  context.mock.timers.enable({ apis: ["setTimeout"] });
  const drawn = [];
  pointer("pointerdown", "mouse");
  assert.ok(putOff("first", () => { throw new Error("broken"); }));
  assert.ok(putOff("second", () => drawn.push("second")));
  pointer("pointerup", "mouse");
  // the error is thrown by a task that release() queued, which the same tick runs
  assert.throws(() => context.mock.timers.tick(50), /broken/);
  assert.deepEqual(drawn, ["second"]);
});

test("a tap's click is waited for longer than the mouse's", (context) => {
  context.mock.timers.enable({ apis: ["setTimeout"] });
  for (const [pointerType, wait] of [["mouse", 50], ["touch", 300]]) {
    let drawn = 0;
    pointer("pointerdown", pointerType);
    putOff("page", () => drawn++);
    pointer("pointerup", pointerType);
    context.mock.timers.tick(wait - 1);
    assert.equal(drawn, 0, pointerType);
    context.mock.timers.tick(1);
    assert.equal(drawn, 1, pointerType);
  }
});
