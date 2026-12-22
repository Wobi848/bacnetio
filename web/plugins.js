// Plugins in the interface (docs/concept-plugins.md): its rows in the settings, the entries in the
// sidebar, a plugin's page and the marks plugins put on devices and objects.

import { priorityName } from "./format.js";
import { h, tipAttributes } from "./html.js";
import { t } from "./i18n.js";
import { settingHtml } from "./settings-layout.js";

export const PLUGIN_AREA = "plugin/";
const PLUGIN_ICON = '<svg class="nav-i" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 4a2 2 0 1 1 4 0v2h4v4h-2a2 2 0 1 0 0 4h2v4h-4v-2a2 2 0 1 0-4 0v2H6v-4h2a2 2 0 1 0 0-4H6V6h4z"/></svg>';

/** Characters that would end a quoted CSS url() early; `encodeURIComponent` leaves them. */
const cssUrl = (url) => `url('${url.replace(/['()\\]/g, (c) => `%${c.charCodeAt(0).toString(16)}`)}')`;

/**
 * A plugin's icon: its own `.svg` as a mask over the text colour, so it is one colour that follows
 * the theme, hover and the current entry. The file is never put into the page, so nothing in it
 * runs. Without one, or when it did not load, the puzzle piece.
 */
export function pluginIconHtml(plugin) {
  if (!plugin.iconUrl || plugin.iconFailed) return PLUGIN_ICON;
  return `<span class="nav-i plugin-icon" style="--plugin-icon:${h(cssUrl(plugin.iconUrl))}" aria-hidden="true"></span>`;
}

export const isPluginArea = (area) => area.startsWith(PLUGIN_AREA);
export const pluginOfArea = (state) => (isPluginArea(state.area) ? state.plugins.find((plugin) => `${PLUGIN_AREA}${plugin.id}` === state.area && plugin.on) : null);

/** One entry per plugin switched on, below the areas. */
export function pluginTabsHtml(state) {
  return state.plugins.filter((plugin) => plugin.on).map((plugin) => {
    const area = `${PLUGIN_AREA}${plugin.id}`;
    const current = state.area === area ? ' aria-current="page"' : "";
    return `<a href="#/${area}" data-area="${area}"${current} title="${h(plugin.description || plugin.name)}">${pluginIconHtml(plugin)}<span>${h(plugin.name)}</span></a>`;
  }).join("");
}

/** The plugin's own page runs in a frame beside the work area (plugin-frames.js); this is its head. */
export function viewPlugin(state) {
  const plugin = pluginOfArea(state);
  if (!plugin) return { title: t("plugins.title"), lead: "", next: null, html: `<div class="split single"><section class="listwrap"><div class="rows"><div class="empty"><p>${t("plugins.gone")}</p></div></div></section></div>` };
  // the plugin's page says what it does in the interface's language; its description is one language
  return { title: plugin.name, lead: "", next: null, html: "" };
}

function pluginRow(state, plugin) {
  const name = `<span class="plugin-name">${pluginIconHtml(plugin)}<b>${h(plugin.name)}</b> <span class="sub mono">${h(plugin.version)}</span></span>`;
  return `<li class="plugin">${name}${plugin.description ? `<p class="hint">${h(plugin.description)}</p>` : ""}
    <span class="acts"><span class="seg"><button type="button" data-act="plugin-switch" data-id="${h(plugin.id)}" data-on="true" aria-pressed="${plugin.on}">${t("update.on")}</button><button type="button" data-act="plugin-switch" data-id="${h(plugin.id)}" data-on="false" aria-pressed="${!plugin.on}">${t("update.off")}</button></span>
    <button type="button" class="quiet" data-act="plugin-remove" data-id="${h(plugin.id)}">${t("plugins.remove")}</button></span></li>`;
}

/** A decision about a plugin (Dialog): removing it, or replacing it with the file just chosen. */
export function pluginDialogHtml(state) {
  const removing = state.plugins.find((plugin) => plugin.id === state.pluginRemoving);
  const replacing = state.pluginReplacing;
  if (!removing && !replacing) return "";
  const [question, yes, no] = removing
    ? [t("plugins.removeAsk", { name: h(removing.name) }), `<button type="button" class="removes" data-act="plugin-remove-yes" data-id="${h(removing.id)}">${t("plugins.remove")}</button>`, "plugin-remove-no"]
    : [t("plugins.replaceAsk", { name: h(replacing.name), version: h(replacing.version) }), `<button type="button" data-act="plugin-replace-yes">${t("plugins.replace")}</button>`, "plugin-replace-no"];
  return `<div class="modal"><div class="modal-box" role="dialog" aria-modal="true" aria-labelledby="plugin-ask">
    <h2 id="plugin-ask">${question}</h2>
    <div class="acts"><button type="button" class="quiet" data-act="${no}">${t("cancel")}</button>${yes}</div></div></div>`;
}

/** Settings → Extensions: the list and the way to install one. */
export function pluginsRowHtml(state) {
  const list = state.plugins.length ? `<ul class="plugins">${state.plugins.map((plugin) => pluginRow(state, plugin)).join("")}</ul>` : `<p class="update-status">${t("plugins.none")}</p>`;
  const install = `<label class="button">${t("plugins.install")}<input id="plugin-file" type="file" accept=".bacnetio-plugin,.html,text/html" hidden></label>`;
  return settingHtml(state, { id: "plugins", group: "extensions", stateHtml: list, control: install, hint: t("plugins.safety") });
}

/** The marks of every plugin switched on, for a device (no type) or one of its objects. */
export function pluginMarksHtml(state, device, type = null, instance = null) {
  const shown = state.plugins.filter((plugin) => plugin.on).flatMap((plugin) =>
    (state.marks[plugin.id] ?? [])
      .filter((mark) => mark.device === device && (type === null ? mark.type === undefined : mark.type === type && mark.instance === instance))
      .map((mark) => ({ plugin, mark })));
  return shown.map(({ plugin, mark }) =>
    `<span class="chip mark${mark.state ? ` ${mark.state}` : ""}" ${tipAttributes(`${plugin.name}: ${mark.text}`)}>${h(mark.label ?? plugin.name)}</span>`).join("");
}

/** A priority's name: a plugin's (a standard's use of it) before BACnet's own, and which plugin gave it. */
export function priorityLabel(state, priority) {
  for (const plugin of state.plugins.filter((entry) => entry.on)) {
    const name = state.priorityNames[plugin.id]?.[priority];
    if (name) return { name, by: plugin.name };
  }
  return { name: priorityName(priority), by: "" };
}
