// Narrowing the search for large or slow sites, the same over IP, MS/TP and BACnet/SC: device IDs,
// network numbers, over IP one address or router, and whether the object lists are read too.

import { h } from "./html.js";
import { t } from "./i18n.js";
import { foldGroupHtml, hintHtml } from "./search-folds.js";

/** Settings typed as whole numbers, by the name the API takes them under. */
const NUMBERS = [["idFrom", "id_from"], ["idTo", "id_to"]];

/** The highest number a network can be typed with; the server says which ones it takes. */
const HIGHEST_TYPED = 65535;

/** The lowest and highest device ID, shown where one end of the range is left empty. */
const LOWEST_ID = 0;
const HIGHEST_ID = 4194302;

/** The fields of the search settings that narrow the search; `withAddress` over IP only. */
function narrowFields(state, withAddress) {
  const settings = state.settings;
  const value = (key) => h(settings[key]);
  const field = (id, label, input) => `<dt><label for="${id}">${label}</label></dt><dd>${input}</dd>`;
  const address = withAddress
    ? `${field("narrow-address", t("narrow.address"), `<input id="narrow-address" class="mono" placeholder="192.168.10.20" value="${value("address")}">`)}
      ${hintHtml(state, "address", t("narrow.addressShort"), t("narrow.addressHint"))}`
    : "";
  return `${field("narrow-network", t("narrow.network"), `<input id="narrow-network" class="mono" inputmode="numeric" placeholder="166, 170-175" value="${value("network")}">`)}
      ${hintHtml(state, "network", t("narrow.networkShort"), t("narrow.networkHint"))}
      ${address}
      ${field("id-from", t("range.from"), `<input id="id-from" class="mono" inputmode="numeric" placeholder="${LOWEST_ID}" value="${value("idFrom")}">`)}
      ${field("id-to", t("range.to"), `<input id="id-to" class="mono" inputmode="numeric" placeholder="${HIGHEST_ID}" value="${value("idTo")}">`)}
      ${hintHtml(state, "range", t("range.short"), t("range.hint"))}
      ${hintHtml(state, "adds", t("narrow.addsShort"), t(withAddress ? "narrow.addsWithAddress" : "narrow.adds"))}`;
}

/** What is set in the group, for its title: "networks 166, 170-175", "address …", "IDs 5–9". */
function narrowSummary(settings, withAddress) {
  const parts = [];
  if (settings.network.trim()) parts.push(t("fold.networks", { networks: settings.network.trim() }));
  if (withAddress && settings.address.trim()) parts.push(t("fold.address", { address: settings.address.trim() }));
  if (settings.idFrom.trim() || settings.idTo.trim()) {
    parts.push(t("narrow.scopeIds", { from: settings.idFrom.trim() || LOWEST_ID, to: settings.idTo.trim() || HIGHEST_ID }));
  }
  return parts;
}

/** The group "Narrow the search" of the search settings; `withAddress` over IP only. */
export function narrowGroupHtml(state, withAddress) {
  return foldGroupHtml(state, "narrow", t("fold.narrow"), narrowSummary(state.settings, withAddress), narrowFields(state, withAddress));
}

/** The switch for reading the object lists in the search itself, a field of the group "Slow devices". */
export function objectListsFieldHtml(state) {
  return `<dd class="narrow-check"><label><input id="object-lists" type="checkbox"${state.settings.listsInSearch ? " checked" : ""}> ${t("narrow.objectLists")}</label></dd>
      ${hintHtml(state, "lists", t("narrow.objectListsShort"), t("narrow.objectListsHint"))}`;
}

/**
 * The networks typed, numbers and ranges separated by commas ("166, 170-175"), or null when the
 * text is no such list. The server checks the numbers and how many.
 */
export function parseNetworks(text) {
  const networks = [];
  for (const part of text.split(",")) {
    const range = /^\s*(\d+)\s*(?:-\s*(\d+)\s*)?$/.exec(part);
    if (!range) return null;
    const [from, to] = [Number(range[1]), Number(range[2] ?? range[1])];
    if (from > to || to > HIGHEST_TYPED) return null;
    for (let network = from; network <= to; network++) networks.push(network);
  }
  return networks;
}

/**
 * The narrowing as the API takes it, or `{ invalid, key }` with the entry that is not what its
 * field takes and the text that says so. The server checks the ranges.
 */
export function narrowRequest(settings, withAddress) {
  const request = {};
  for (const [key, name] of NUMBERS) {
    const text = settings[key].trim();
    if (!text) continue;
    if (!/^\d+$/.test(text)) return { invalid: text, key: "narrow.notNumber" };
    request[name] = Number(text);
  }
  const networks = settings.network.trim();
  if (networks) {
    request.networks = parseNetworks(networks);
    if (!request.networks) return { invalid: networks, key: "narrow.notNetworks" };
  }
  if (withAddress && settings.address.trim()) request.address = settings.address.trim();
  if (settings.listsInSearch) request.object_lists = true;
  return request;
}
