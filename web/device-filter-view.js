// What the device list shows of its filters: the button and its panel, the chips, the switch
// between the result of the last search and all devices, and the count (docs/concept-device-list.md).

import { h } from "./html.js";
import { t } from "./i18n.js";
import { filtersSet, lastSearchDivides, lastSearchOf, lastSearchPart, makersOf, onlyLastSearch, placesOf, STATE_PAIRS } from "./device-filter.js";

const STATE_TEXT = { answers: "dfilter.answers", silent: "dfilter.silent", read: "dfilter.read", not_read: "dfilter.notRead", alarm: "dfilter.alarm" };

/** The chip of one filter, or "" while it is not set: its name, what it asks, and a button that removes it. */
const chip = (key, text) => `<button type="button" class="chip removable" data-act="device-filter-remove" data-key="${key}" title="${t("filter.remove")}">${h(text)} <span aria-hidden="true">×</span></button>`;
const named = (name, value) => t("dfilter.chip", { name: t(name), value });

/** One chip for each filter set: ticks of one filter stand together, both ticks of a pair cancel out. */
export function chipsHtml(state) {
  const { filters } = state;
  const chips = [];
  if (filters.network.length) chips.push(chip("network", named("dfilter.network", filters.network.map((value) => (value === "local" ? t("dfilter.local") : value)).join(", "))));
  if (filters.router.length) chips.push(chip("router", named("dfilter.router", filters.router.join(", "))));
  if (filters.vendor.trim()) chips.push(chip("vendor", named("dfilter.vendor", filters.vendor.trim())));
  if (filters.address.trim()) chips.push(chip("address", named("dfilter.address", filters.address.trim())));
  if (filters.idFrom.trim() || filters.idTo.trim()) chips.push(chip("ids", named("dfilter.id", `${filters.idFrom.trim() || "0"}–${filters.idTo.trim() || "…"}`)));
  for (const pair of STATE_PAIRS) {
    const ticked = pair.filter((word) => filters.state.includes(word));
    if (ticked.length === 1) chips.push(chip(pair[0], t(STATE_TEXT[ticked[0]])));
  }
  if (filters.state.includes("alarm")) chips.push(chip("alarm", t(STATE_TEXT.alarm)));
  if (filters.search.length) chips.push(chip("search", named("dfilter.search", filters.search.map((word) => t(`dfilter.${word}`)).join(", "))));
  if (!chips.length) return "";
  return `<div class="filters">${chips.join("")}<button type="button" class="quiet" data-act="device-filters-reset">${t("dfilter.reset")}</button></div>`;
}

/** Only an address or a number is set in the monospace face; a state or a word is plain text. */
const tick = (filter, value, label, count, checked, address = false) =>
  `<label class="check"><input type="checkbox" data-act="device-filter-tick" data-filter="${filter}" data-value="${h(value)}"${checked ? " checked" : ""}><span class="${address ? "mono cut" : "cut"}">${h(label)}</span>${count === null ? "" : `<span class="n">${count}</span>`}</label>`;

const group = (name, body) => `<fieldset class="filter-group"><legend>${t(name)}</legend>${body}</fieldset>`;

const field = (id, name, value, extra = "") =>
  `<label class="row"><span>${t(name)}</span><input id="${id}" class="mono" value="${h(value)}" autocomplete="off"${extra}></label>`;

function routedGroups(state, places) {
  if (!places.networks.length) return "";
  const { filters } = state;
  const networks = places.networks.map(([number, count]) => tick("network", String(number), String(number), count, filters.network.includes(String(number)), true)).join("")
    + (places.local ? tick("network", "local", t("dfilter.local"), places.local, filters.network.includes("local")) : "");
  const routers = places.routers.map(([address, count]) => tick("router", address, address, count, filters.router.includes(address), true)).join("");
  return group("dfilter.network", networks) + group("dfilter.router", routers);
}

/** Only what can divide this list is offered: no network or router without routed devices, no IP address on MS/TP or SC. */
function panelHtml(state) {
  const devices = state.scan.devices ?? [];
  const { filters } = state;
  const makers = makersOf(devices);
  const ticks = (name, words) => group(name, words.map((word) => tick("state", word, t(STATE_TEXT[word]), null, filters.state.includes(word))).join(""));
  const withoutPoints = state.shown?.withoutPoints;
  const alarmNote = filters.state.includes("alarm") && withoutPoints ? `<p class="hint">${t(withoutPoints === 1 ? "dfilter.alarmUnreadOne" : "dfilter.alarmUnread", { n: withoutPoints })}</p>` : "";
  const refused = state.shownFailed ? `<p class="hint" role="alert">${h(state.shownFailed.message)}</p>` : "";
  const address = state.link === "mstp" || state.link === "sc" ? "" : field("filter-address", "dfilter.address", filters.address, ' placeholder="192.168.10.0/24"');
  const last = lastSearchDivides(state.scan)
    ? group("dfilter.search", ["found", "new"].map((word) => tick("search", word, t(`dfilter.${word}`), null, filters.search.includes(word))).join("")) : "";
  return `<div class="menu dialog end device-filters" role="dialog" aria-label="${t("dfilter.button")}">
    <h3>${t("dfilter.button")}</h3>
    <div class="filter-body" data-keep="device-filters">
    ${refused}
    ${routedGroups(state, placesOf(devices))}
    <label class="row"><span>${t("dfilter.vendor")}</span><input id="filter-vendor" list="filter-makers" value="${h(filters.vendor)}" autocomplete="off"></label>
    <datalist id="filter-makers">${makers.map((maker) => `<option value="${h(maker)}">`).join("")}</datalist>
    ${address}
    ${field("filter-id-from", "dfilter.idFrom", filters.idFrom, ' inputmode="numeric"')}
    ${field("filter-id-to", "dfilter.idTo", filters.idTo, ' inputmode="numeric"')}
    ${ticks("dfilter.state", ["answers", "silent", "read", "not_read", "alarm"])}${alarmNote}
    ${last}
    </div>
    <div class="row end"><button type="button" class="quiet" data-act="device-filters-reset">${t("dfilter.reset")}</button><button type="button" data-act="close-menu">${t("close")}</button></div></div>`;
}

/** *Filters (2)*, with the number of filters set, and the panel under it while it is open. */
export function filtersButtonHtml(state) {
  const open = state.menu === "filters";
  const set = filtersSet(state.filters);
  return `<span class="menu-host"><button type="button" class="quiet${set ? " chosen" : ""}" data-act="filters-menu" aria-haspopup="dialog" aria-expanded="${open}">${t("dfilter.button")}${set ? ` (${set})` : ""}</button>${open ? panelHtml(state) : ""}</span>`;
}

/** The pair of buttons above the list, only where the last search did not find every device. */
export function lastSearchSwitchHtml(state) {
  if (!lastSearchDivides(state.scan)) return "";
  const found = lastSearchOf(state.scan).found.length;
  const button = (view, label, count) => `<button type="button" data-act="last-view" data-view="${view}" aria-pressed="${onlyLastSearch(state) === (view === "found")}">${t(label)} <span class="n">${count}</span></button>`;
  return `<div class="last-view"><span class="sub">${t("dfilter.show")}</span><span class="seg">${button("found", "dfilter.onlyLast", found)}${button("all", "dfilter.all", state.scan.devices.length)}</span></div>`;
}

/** What the shown number names: the search it is narrowed to, and that filters are set. Empty with everything shown. */
export function countHtml(state, shownCount) {
  const total = state.scan.devices?.length ?? 0;
  if (shownCount === total) return "";
  const filtered = Boolean(state.deviceFilter.trim()) || filtersSet(state.filters) > 0;
  const last = onlyLastSearch(state) ? lastSearchPart(lastSearchOf(state.scan)) : null;
  const search = last ? t(last.key === "dev.searchNetwork" && last.values.networks.includes(",") ? "dev.searchNetworks" : last.key, last.values) : "";
  const key = last ? (filtered ? "dev.shownSearchFiltered" : "dev.shownSearch") : "dev.shownFiltered";
  return `<p class="hint device-count" role="status">${t(key, { shown: shownCount, total, search })}</p>`;
}

/** The list emptied by the search or the filters, or by a last search that found nothing. */
export function nothingShownHtml(state) {
  const total = state.scan.devices?.length ?? 0;
  const filtersOnly = !state.deviceFilter.trim() && filtersSet(state.filters) === 0;
  if (onlyLastSearch(state) && filtersOnly) {
    return `<div class="empty"><p>${t("dfilter.lastNone")}</p><div class="actions"><button type="button" class="quiet" data-act="last-view" data-view="all">${t("dfilter.all")} <span class="n">${total}</span></button></div></div>`;
  }
  return `<div class="empty"><p>${t("dfilter.none")}</p><div class="actions"><button type="button" class="quiet" data-act="device-filters-reset">${t("dfilter.reset")}</button></div></div>`;
}
