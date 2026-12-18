import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {} };

const { setLanguage } = await import("../../web/i18n.js");
const { lineText, markSeen, messageLinesHtml, messagesChipHtml, newMessages, newWarnings, takeMessages } = await import("../../web/messages.js");

const line = (id, level, text = `line ${id}`) => ({ id, at: 1765000000123, level, text });
const answer = (entries, extra = {}) => ({ run: 1, next: entries.at(-1)?.id ?? 0, entries, ...extra });

test("only warnings and errors that came since the view was in view are new", () => {
  const messages = newMessages();
  takeMessages(messages, answer([line(1, "info"), line(2, "warning"), line(3, "error")]));
  assert.equal(newWarnings(messages), 2);
  markSeen(messages);
  assert.equal(newWarnings(messages), 0);
  takeMessages(messages, answer([line(4, "info")]));
  assert.equal(newWarnings(messages), 0);
  takeMessages(messages, answer([line(5, "warning")]));
  assert.equal(newWarnings(messages), 1);
});

test("the dot of the status bar shows only for a new warning", () => {
  setLanguage("en");
  const state = { messages: newMessages() };
  assert.equal(messagesChipHtml(state), "");
  takeMessages(state.messages, answer([line(1, "info")]));
  assert.equal(messagesChipHtml(state), "");
  takeMessages(state.messages, answer([line(2, "warning")]));
  assert.match(messagesChipHtml(state), /data-act="messages-open".*●.*Messages/s);
  markSeen(state.messages);
  assert.equal(messagesChipHtml(state), "");
});

test("a line the page has already is not taken twice, and a restarted server starts the lines anew", () => {
  const messages = newMessages();
  takeMessages(messages, answer([line(1, "info"), line(2, "info")]));
  takeMessages(messages, answer([line(2, "info"), line(3, "info")]));
  assert.deepEqual(messages.lines.map((entry) => entry.id), [1, 2, 3]);
  assert.equal(takeMessages(messages, answer([line(1, "info")], { run: 2 })), false);
  assert.deepEqual(messages.lines, []);
  assert.equal(takeMessages(messages, answer([line(1, "info", "after")], { run: 2 })), true);
  assert.deepEqual(messages.lines.map((entry) => entry.text), ["after"]);
});

test("the lines read oldest first, with their level in words, and the text of the server is escaped", () => {
  setLanguage("en");
  const messages = newMessages();
  assert.match(messageLinesHtml(messages), /No messages/);
  takeMessages(messages, answer([line(1, "warning", "Warning: <b>x</b>")]));
  assert.match(messageLinesHtml(messages), /msg-line warning.*Warning.*&lt;b&gt;x&lt;\/b&gt;/s);
  assert.match(lineText(messages.lines[0]), /^\d\d:\d\d:\d\d\.\d{3} {2}Warning {2}Warning: <b>x<\/b>$/);
  setLanguage("de");
  assert.match(lineText(messages.lines[0]), /Warnung/);
  setLanguage("en");
});
