// The notes above the device list: one line each, the technical text behind Details.

import { h } from "./html.js";
import { noteLine, noteText, t } from "./i18n.js";
import { WORKED_AROUND, linkText } from "./format.js";

/** What names a note across searches and redraws: its code with its values, not its place in the list. */
export function noteKey(note) {
  const { text, ...own } = note;
  return JSON.stringify(own);
}

/** One note: its line (or its whole text, where that already is one line), and the buttons. */
function noteHtml(state, note) {
  const line = noteLine(note);
  const key = noteKey(note);
  const open = line !== null && state.noteDetails.includes(key);
  const details = line === null ? "" : `<button type="button" class="quiet" data-act="note-details" data-note="${h(key)}" aria-expanded="${open}">${t("note.details")}</button>`;
  return `<div class="strip note${WORKED_AROUND.includes(note.code) ? " info" : ""}">
    <span class="note-line">${h(line ?? noteText(note))}</span>
    <span class="note-acts">${details}<button type="button" class="quiet" data-act="hide-notes">${t("note.hide")}</button></span>
    ${open ? `<p class="note-technical">${h(noteText(note))}</p>` : ""}
  </div>`;
}

/** What names the routers' line among the notes, whose *Details* are open. */
const ROUTERS_KEY = "routers";

/** "6 routers: network 42 (5), network 132 (1)": each network with the number of routers to it. */
function routersLine(routers) {
  const count = new Map();
  for (const router of routers) for (const network of router.networks) count.set(network, (count.get(network) ?? 0) + 1);
  const networks = [...count].sort(([a], [b]) => a - b)
    .map(([network, n]) => t("router.network", { network, n })).join(", ");
  return t(routers.length === 1 ? "router.one" : "router.many", { n: routers.length, networks });
}

/** All routers in one line; which router reaches which networks is behind *Details*. */
function routersHtml(state, routers) {
  if (!routers.length) return "";
  const open = state.noteDetails.includes(ROUTERS_KEY);
  const each = () => routers.map((router) => `<div>${t("router.networks", { address: h(linkText(router.address)), networks: router.networks.join(", ") })}</div>`).join("");
  return `<div class="strip note info">
    <span class="note-line">${routersLine(routers)}</span>
    <span class="note-acts"><button type="button" class="quiet" data-act="note-details" data-note="${ROUTERS_KEY}" aria-expanded="${open}">${t("note.details")}</button><button type="button" class="quiet" data-act="hide-notes">${t("note.hide")}</button></span>
    ${open ? `<div class="note-technical">${each()}</div>` : ""}
  </div>`;
}

/** The notes of the search and its routers above the list; none while they are hidden in the status bar. */
export function noteStripsHtml(state, scan) {
  if (state.notesHidden) return "";
  return (scan.notes ?? []).map((note) => noteHtml(state, note)).join("") + routersHtml(state, scan.routers ?? []);
}

/** In the status bar: the hidden notes, from where they open again. */
export function hiddenNotesHtml(state) {
  const count = (state.scan.notes?.length ?? 0) + (state.scan.routers?.length ? 1 : 0);
  if (!state.notesHidden || !count) return "";
  return `<button type="button" class="chip warn notes-chip" data-act="show-notes">${count === 1 ? t("notes.one") : t("notes.many", { n: count })}</button>`;
}
