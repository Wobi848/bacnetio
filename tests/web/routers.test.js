import assert from "node:assert/strict";
import { test } from "node:test";

globalThis.document = { documentElement: {} };
const { setLanguage } = await import("../../web/i18n.js");
const { hiddenNotesHtml, noteStripsHtml } = await import("../../web/notes.js");

const router = (address, ...networks) => ({ address, networks });
const ROUTERS = [router("10.0.0.1", 42), router("10.0.0.2", 42), router("10.0.0.3", 132, 7)];
const SHARED = { code: "network_shared", network: 42, count: 2, routers: ["10.0.0.1", "10.0.0.2"], text: "whole text" };
const state = (more = {}) => ({ noteDetails: [], notesHidden: false, scan: { notes: [], routers: ROUTERS }, ...more });

test("all routers stand in one line, each network with its number of routers", () => {
  const html = noteStripsHtml(state(), state().scan);
  assert.equal(html.match(/class="strip/g).length, 1);
  assert.match(html, /3 routers: network 7 \(1\), network 42 \(2\), network 132 \(1\)/);
  assert.doesNotMatch(html, /10\.0\.0\./);
  assert.match(html, /data-act="note-details"/);
  assert.match(html, /data-act="hide-notes"/);
});

test("the details name every router with its networks", () => {
  const open = state({ noteDetails: ["routers"] });
  const html = noteStripsHtml(open, open.scan);
  for (const own of ["Router 10.0.0.1 → network 42", "Router 10.0.0.2 → network 42", "Router 10.0.0.3 → network 132, 7"]) {
    assert.ok(html.includes(own), own);
  }
});

test("router addresses from a site file are escaped", () => {
  const scan = { routers: [router("<img>", 5)] };
  assert.doesNotMatch(noteStripsHtml(state({ noteDetails: ["routers"] }), scan), /<img>/);
});

test("a shared network is a warning of its own, with the routers in its details", () => {
  const scan = { notes: [SHARED], routers: ROUTERS };
  const html = noteStripsHtml(state(), scan);
  assert.equal(html.match(/class="strip/g).length, 2);
  assert.match(html, /class="strip note">\s*<span class="note-line">Network 42 is behind 2 routers: the network number is probably used twice\./);
  setLanguage("de");
  const german = noteStripsHtml(state({ noteDetails: [JSON.stringify({ code: "network_shared", network: 42, count: 2, routers: SHARED.routers })] }), scan);
  setLanguage("en");
  assert.match(german, /\(10\.0\.0\.1, 10\.0\.0\.2\)/);
});

test("hidden notes count the router line and no router line stays", () => {
  const hidden = state({ notesHidden: true, scan: { notes: [SHARED], routers: ROUTERS } });
  assert.equal(noteStripsHtml(hidden, hidden.scan), "");
  assert.match(hiddenNotesHtml(hidden), /2 notes/);
  assert.match(hiddenNotesHtml(state({ notesHidden: true })), /1 note/);
});
