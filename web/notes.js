// The notes above the device list: one line each, the technical text behind Details.

import { h } from "./html.js";
import { noteLine, noteText, t } from "./i18n.js";
import { WORKED_AROUND } from "./format.js";

/** One note: its line (or its whole text, where that already is one line), and the buttons. */
function noteHtml(state, note, index) {
  const line = noteLine(note);
  const open = line !== null && state.noteDetails.includes(index);
  const details = line === null ? "" : `<button type="button" class="quiet" data-act="note-details" data-note="${index}" aria-expanded="${open}">${t("note.details")}</button>`;
  return `<div class="strip note${WORKED_AROUND.includes(note.code) ? " info" : ""}">
    <span class="note-line">${h(line ?? noteText(note))}</span>
    <span class="note-acts">${details}<button type="button" class="quiet" data-act="hide-notes">${t("note.hide")}</button></span>
    ${open ? `<p class="note-technical">${h(noteText(note))}</p>` : ""}
  </div>`;
}

/** The notes of the search above the list; none while they are hidden in the status bar. */
export function noteStripsHtml(state, notes) {
  if (state.notesHidden) return "";
  return notes.map((note, index) => noteHtml(state, note, index)).join("");
}

/** In the status bar: the hidden notes, from where they open again. */
export function hiddenNotesHtml(state) {
  const count = state.scan.notes?.length ?? 0;
  if (!state.notesHidden || !count) return "";
  return `<button type="button" class="quiet side-notes" data-act="show-notes">${count === 1 ? t("notes.one") : t("notes.many", { n: count })}</button>`;
}
