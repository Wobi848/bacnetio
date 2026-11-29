// A device that answered the search but whose requests time out: the hint in its details and in the
// problems, in the words of the controls it points to.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { answersNoRequests, noAnswerHint, noAnswerHtml } = await import("../../web/no-answer.js");
const { viewProblems } = await import("../../web/problems.js");
const { setLanguage } = await import("../../web/i18n.js");

const silent = { read: 0, total: null, done: false, error: "cannot read the length of the object list: BACnet abort: reason=10", silent: true, types: {} };
const stopped = { read: 98, total: 119, done: false, error: "the scan of the object list was stopped", types: {} };
const device = (objects, network = null) => ({ instance: 18, name: "Room 18", address: "10.0.0.5", network, mac: network === null ? "" : "12", found_by: "who_is", objects });
const problemState = (devices) => ({ scan: { devices }, sitePoints: {}, held: [], events: [], problemFilter: { text: "", view: "all", device: null }, problemSort: null, reading: false });

test("only a request without an answer is called that", () => {
  assert.equal(answersNoRequests(device(silent)), true);
  assert.equal(answersNoRequests(device(stopped)), false);
  assert.equal(answersNoRequests(device({ read: 5, total: 5, done: true, error: null })), false);
  assert.equal(answersNoRequests(device(undefined)), false);
  // 97 entries answered, then one timed out: the device does answer requests
  const partWay = { read: 97, total: 118, done: false, error: "cannot read entry 98 of 118 of the object list: BACnet abort: reason=10", silent: false, types: {} };
  assert.equal(answersNoRequests(device(partWay)), false);
  // one asked by its address never answered a Who-Is
  assert.equal(answersNoRequests({ ...device(silent), found_by: "direct" }), false);
});

test("the hint names the controls: timeout of the device, smaller requests; the router only behind one", () => {
  setLanguage("en");
  const direct = noAnswerHint(device(silent));
  assert.match(direct, /Answers the search, but not requests/);
  assert.match(direct, /longer timeout \(under «Waiting for answers» in its details: «Timeout \(s\)»\)/);
  assert.match(direct, /«Read object list» under «Object list» asks for the object list entry by entry/);
  assert.doesNotMatch(direct, /router/);
  assert.match(noAnswerHint(device(silent, 36)), /behind a router, the router may not pass directed requests/);
  assert.equal(noAnswerHint(device(stopped)), "");
  assert.equal(noAnswerHtml(device(stopped)), "");
});

test("the problems carry the hint of a silent device, none for one whose list merely stopped", () => {
  setLanguage("en");
  const { html } = viewProblems(problemState([device(silent, 36), { ...device(stopped), instance: 19 }]));
  assert.equal(html.match(/class="hint no-answer"/g).length, 1);
  assert.match(html, /Answers the search, but not requests/);
});

test("the hint comes in every language", async () => {
  for (const language of ["de", "fr", "it", "es"]) {
    setLanguage(language);
    const hint = noAnswerHint(device(silent, 36));
    assert.doesNotMatch(hint, /Answers the search|noanswer\./, language);
    assert.doesNotMatch(hint, /\{/, language);
  }
});
