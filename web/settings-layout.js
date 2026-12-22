// The settings page as a list (docs/concept-settings-page.md): groups of rows, each row with its
// name on the left, its control on the right and one short hint; the long explanations fold behind
// "More about this". A list of the groups beside them (wide windows) jumps to a group.

import { h } from "./html.js";
import { t } from "./i18n.js";
import { saveSettingsFolds } from "./memory.js";

const GROUP_TITLES = { look: "set.look", program: "set.program", extensions: "plugins.title", ai: "ai.title", tools: "set.tools" };
export const GROUPS = Object.keys(GROUP_TITLES);
/** After a jump the group clicked stays marked while the scrolling settles (a last group may not reach the top). */
const JUMP_SETTLE_MS = 600;

/** Whether a fold is open: by the user's choice, else as `openFirst` says (the explanations are open on a first visit). */
export const foldOpen = (state, id, openFirst = true) => state.settingsFolds[id] ?? openFirst;

export function toggleSettingsFold(state, id, openFirst = true) {
  state.settingsFolds[id] = !foldOpen(state, id, openFirst);
  saveSettingsFolds(state.settingsFolds);
}

/** A button that opens or closes text below it; the words come first, the caret follows. */
export function foldButtonHtml(state, id, label, openFirst = true) {
  const open = foldOpen(state, id, openFirst);
  return `<button type="button" class="quiet fold-button" data-act="settings-fold" data-fold="${id}" data-open-first="${openFirst}" aria-expanded="${open}">${label} <span class="caret" aria-hidden="true">${open ? "▾" : "▸"}</span></button>`;
}

/**
 * One row. `stateHtml` and `control` share a line; `hint` is the one short line; `more` is the long
 * explanation, behind the fold of the row's group (`group`). A row without a name uses the full width.
 */
export function settingHtml(state, { id, group, name = "", stateHtml = "", control = "", hint = "", more = "", className = "" }) {
  const nameHtml = name ? `<div class="setting-name" id="setting-${id}-name">${name}</div>` : "";
  const line = stateHtml || control ? `<div class="setting-line">${stateHtml}${control}</div>` : "";
  const fold = more ? foldButtonHtml(state, group, t("set.more")) + (foldOpen(state, group) ? `<div class="setting-more hint">${more}</div>` : "") : "";
  return `<div class="setting${name ? "" : " nameless"}${className ? ` ${className}` : ""}" role="group"${name ? ` aria-labelledby="setting-${id}-name"` : ""}>${nameHtml}
    <div class="setting-body">${line}${hint ? `<p class="hint">${hint}</p>` : ""}${fold}</div></div>`;
}

export const groupHtml = (id, rows) => rows.trim()
  ? `<section class="settings-group" id="settings-${id}" aria-labelledby="settings-${id}-title"><h2 id="settings-${id}-title">${h(t(GROUP_TITLES[id]))}</h2><div class="setting-list">${rows}</div></section>`
  : "";

export const settingsNavHtml = (state) =>
  `<nav class="settings-nav" aria-label="${t("set.nav")}">${GROUPS.filter((id) => id !== "ai" || state.aiAvailable).map((id) =>
    `<button type="button" class="quiet" data-act="settings-jump" data-group="${id}"${state.settingsGroup === id ? ' aria-current="true"' : ""}>${h(t(GROUP_TITLES[id]))}</button>`).join("")}</nav>`;

function markGroup(state, id) {
  state.settingsGroup = id;
  for (const button of document.querySelectorAll(".settings-nav [data-group]")) {
    if (button.dataset.group === id) button.setAttribute("aria-current", "true");
    else button.removeAttribute("aria-current");
  }
}

/** The group a click on the list leads to; the page scrolls there. */
export function jumpToGroup(state, id) {
  document.getElementById(`settings-${id}`)?.scrollIntoView({ block: "start" });
  state.settingsJumpedAt = Date.now();
  markGroup(state, id);
}

/** The last group whose top has passed the top of the page; the last one at the end of the page. */
function groupInView(page) {
  const groups = [...page.querySelectorAll(".settings-group")];
  if (!groups.length) return null;
  if (page.scrollTop + page.clientHeight >= page.scrollHeight - 2) return groups.at(-1).id.replace("settings-", "");
  const top = page.getBoundingClientRect().top + 32;
  const passed = groups.filter((group) => group.getBoundingClientRect().top <= top);
  return (passed.at(-1) ?? groups[0]).id.replace("settings-", "");
}

/** Marks the group in view in the list while the page scrolls; scroll events do not bubble, so it listens while they go down. */
export function installSettingsNav(state) {
  document.addEventListener("scroll", (event) => {
    const page = event.target;
    if (!(page instanceof Element) || !page.matches(".settings-page")) return;
    if (Date.now() - (state.settingsJumpedAt ?? 0) < JUMP_SETTLE_MS) return;
    const id = groupInView(page);
    if (id && id !== state.settingsGroup) markGroup(state, id);
  }, true);
}
