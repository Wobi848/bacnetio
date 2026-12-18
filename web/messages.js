// The Messages view of the drawer (docs/concept-app-window.md section 9.5): what bacnetio tells the
// person besides its pages, newest at the bottom, and the dot of the status bar for warnings not
// seen yet. Pure functions of the state; the polling and the buttons are in messages-actions.js.

import { h } from "./html.js";
import { t } from "./i18n.js";
import { timeText, viewTabsHtml } from "./activity.js";

export const newMessages = () => ({
  /** The `run` of the server the lines come from, and the `next` to ask after. */
  run: null,
  next: 0,
  lines: [],
  /** The lines up to this id were in view; a warning after it is new. */
  seen: 0,
});

/**
 * Takes an answer of `GET /api/messages` in. Returns false when the server was started anew since
 * the last answer: the caller must ask again from the beginning.
 */
export function takeMessages(messages, answer) {
  const restarted = messages.run !== null && messages.run !== answer.run;
  if (messages.run !== answer.run) Object.assign(messages, { run: answer.run, next: 0, lines: [], seen: 0 });
  if (restarted) return false;
  messages.lines.push(...answer.entries.filter((line) => line.id > messages.next));
  messages.lines = messages.lines.slice(-MOST_LINES);
  messages.next = answer.next;
  return true;
}

/** The server keeps this many; so does the page. */
export const MOST_LINES = 500;

const isProblem = (line) => line.level === "warning" || line.level === "error";

/** The warnings and errors that came since the view was last in view. */
export const newWarnings = (messages) => messages.lines.filter((line) => isProblem(line) && line.id > messages.seen).length;

/** Marks everything there as seen; called while the view is open. */
export function markSeen(messages) {
  messages.seen = messages.next;
}

/** The dot in the status bar: only for a warning or error not seen yet. */
export function messagesChipHtml(state) {
  const count = state.messages ? newWarnings(state.messages) : 0;
  if (!count) return "";
  return `<button type="button" class="chip warn" data-act="messages-open" title="${h(t("msg.new", { n: count }))}">● ${t("msg.title")}</button>`;
}

/** A line as text, for the clipboard and the file. */
export const lineText = (line) => `${timeText(line.at)}  ${t(`msg.level.${line.level}`)}  ${line.text}`;

/** All lines as text, oldest first. */
export const linesText = (messages) => messages.lines.map(lineText).join("\n");

function lineHtml(line) {
  return `<div class="msg-line${isProblem(line) ? ` ${line.level}` : ""}" role="row"><span class="msg-time">${timeText(line.at)}</span><span class="msg-level">${t(`msg.level.${line.level}`)}</span><span class="msg-text">${h(line.text)}</span></div>`;
}

/** The lines, oldest first, or the word that there are none. */
export const messageLinesHtml = (messages) => (messages.lines.length
  ? messages.lines.map(lineHtml).join("")
  : `<p class="hint act-empty">${t("msg.empty")}</p>`);

/** The drawer at the Messages view. */
export function messagesHtml(state) {
  return `<div class="act-resize" id="resize-activity" role="separator" aria-orientation="horizontal" tabindex="0" title="${t("act.resize")}" aria-label="${t("act.resize")}"></div>
    <div class="act-head">
      ${viewTabsHtml("messages")}
      <button type="button" class="quiet" data-act="messages-copy">${t("msg.copy")}</button>
      <button type="button" class="quiet" data-act="messages-save">${t("msg.save")}</button>
      <button type="button" class="quiet act-close" data-act="activity-close">${t("act.close")}</button>
    </div>
    <p class="hint act-now">${t("msg.lead")}</p>
    <div class="act-lines msg-lines" id="messages-lines" data-keep="messages-lines" role="table">${messageLinesHtml(state.messages)}</div>`;
}
