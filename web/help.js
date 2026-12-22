// The help: guides for the usual tasks, in the interface's language (docs/concept-help.md).

import { h } from "./html.js";
import { currentLanguage, t } from "./i18n.js";
import de from "./help/de.js";
import en from "./help/en.js";
import es from "./help/es.js";
import fr from "./help/fr.js";
import it from "./help/it.js";

/** The guides in every language of the interface; French, Italian and Spanish are drafts like their other texts. */
export const HELP_FILES = { en, de, fr, it, es };

/** The guides in the order of the list, each with its group and the place its first step is. */
export const GUIDES = [
  { id: "find", group: "start", target: "network" },
  { id: "filters", group: "start" },
  { id: "points", group: "start" },
  { id: "vpn", group: "site", target: "network" },
  { id: "bbmd", group: "site", target: "network" },
  { id: "mstp", group: "site", target: "network" },
  { id: "sc", group: "site", target: "network" },
  { id: "write", group: "values", target: "log" },
  { id: "watch", group: "values", target: "watch" },
  { id: "record", group: "values", target: "recording" },
  { id: "reference", group: "values" },
  { id: "exports", group: "exports" },
  { id: "capture", group: "exports", target: "settings" },
  { id: "sites", group: "more", target: "sites" },
  { id: "plugins", group: "more", target: "settings" },
  { id: "ai", group: "more", target: "settings" },
  { id: "keys", group: "more" },
];

/** The guides that apply here: none on MS/TP without a serial port, on AI access that is not there, or on keys without a keyboard. */
export function guidesFor(state) {
  const missing = new Set([...(state.mstpAvailable ? [] : ["mstp"]), ...(state.aiAvailable ? [] : ["ai"]), ...(state.android ? ["keys"] : [])]);
  return GUIDES.filter((guide) => !missing.has(guide.id));
}

/** Where a guide's button leads, and its words. */
export const TARGETS = {
  network: "help.goNetwork", log: "help.goLog", watch: "help.goWatch", recording: "help.goRecording",
  settings: "help.goSettings", sites: "help.goSites",
};

const words = () => HELP_FILES[currentLanguage()];

/**
 * A guide's text with the interface's own names of buttons and fields, a number in them as "…", and other guides' titles.
 * `{pick}` is the way to choose several (Ctrl + click, or the boxes where there is no Ctrl key) and
 * `{keys:...}` stands only where there is a keyboard.
 */
export function helpText(text, android = false) {
  return h(text)
    .replace(/\{pick\}/g, h(t(android ? "help.pick.touch" : "help.pick.keys")))
    .replace(/\{keys:([^}]*)\}/g, android ? "" : "$1")
    .replace(/\{btn:([\w.]+)\}/g, (_, key) => `<b>${h(t(key, { n: "…" }))}</b>`)
    .replace(/\{guide:(\w+)\}/g, (_, id) => `«${h(words()[id].title)}»`);
}

/** The keys and what they do, in the order of the keyboard's use. */
function keysHtml() {
  const keys = [["1 – 5", t("keys.areas")], ["6", t("tab.settings")], ["?", t("help.title")], ["/", t("keys.search")], ["f", t("keys.filter")], ["Ctrl + F", t("keys.findInList")], ["↑ ↓", t("keys.move")], ["Home End ⇞ ⇟", t("keys.jump")], ["Enter", t("keys.open")], ["Esc", t("keys.close")],
    ["Ctrl + A", t("keys.all")], ["Click · Shift + ↑ ↓", t("keys.choose")], ["Ctrl + C", t("keys.copy")], ["F5", t("keys.reread")], ["F2", t("keys.change")], ["Shift + F10", t("keys.menu")], ["T", t("keys.activity")],
    ["↑ ↓ Home End", t("keys.tree.move")], ["→ ←", t("keys.tree.fold")], ["Enter", t("keys.tree.open")]];
  return `<dl class="facts">${keys.map(([key, what]) => `<dt><kbd>${key}</kbd></dt><dd>${what}</dd>`).join("")}</dl>`;
}

function listHtml(state, chosen) {
  const guides = guidesFor(state);
  const groups = [...new Set(guides.map((guide) => guide.group))];
  return groups.map((group) => {
    const buttons = guides.filter((guide) => guide.group === group).map((guide) =>
      `<button type="button" class="quiet" data-act="help-guide" data-guide="${guide.id}" aria-pressed="${guide.id === chosen}">${h(words()[guide.id].title)}</button>`).join("");
    return `<h3 class="cap">${t(`help.group.${group}`)}</h3>${buttons}`;
  }).join("");
}

function guideHtml(guide, android) {
  const text = words()[guide.id];
  const steps = text.steps ? `<ol class="help-steps">${text.steps.map((step) => `<li>${helpText(step, android)}</li>`).join("")}</ol>` : "";
  const causes = text.causes ? `<h3>${t("help.causes")}</h3><ul class="help-causes">${text.causes.map((cause) => `<li>${helpText(cause, android)}</li>`).join("")}</ul>` : "";
  const target = guide.target ? `<div class="acts"><button type="button" data-act="help-go" data-target="${guide.target}">${t(TARGETS[guide.target])}</button></div>` : "";
  const keys = guide.id === "keys" ? keysHtml() : "";
  return `<article class="card help-guide" id="help-guide" aria-labelledby="help-guide-title">
    <h2 id="help-guide-title">${h(text.title)}</h2>
    <p>${helpText(text.intro, android)}</p>${steps}${keys}${target}${causes}</article>`;
}

export function viewHelp(state) {
  const guides = guidesFor(state);
  const guide = guides.find((one) => one.id === state.helpGuide) ?? guides[0];
  return {
    title: t("help.title"),
    lead: t("help.lead"),
    next: null,
    html: `<div class="page"><div class="help">
      <nav class="card help-list" aria-label="${t("help.guides")}">${listHtml(state, guide.id)}</nav>
      ${guideHtml(guide, state.android)}
    </div></div>`,
  };
}
