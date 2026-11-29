// Narrowing the search for large or slow sites, the same over IP, MS/TP and BACnet/SC: device IDs,
// network numbers, over IP one address or router, and whether the object lists are read too.

import { h } from "./html.js";
import { t } from "./i18n.js";

/** Settings typed as whole numbers, by the name the API takes them under. */
const NUMBERS = [["idFrom", "id_from"], ["idTo", "id_to"]];

/** The highest number a network can be typed with; the server says which ones it takes. */
const HIGHEST_TYPED = 65535;

/** The fields of the search settings that narrow the search; `withAddress` over IP only. */
export function narrowFieldsHtml(settings, withAddress) {
  const value = (key) => h(settings[key]);
  const field = (id, label, input) => `<dt><label for="${id}">${label}</label></dt><dd>${input}</dd>`;
  const address = withAddress
    ? `${field("narrow-address", t("narrow.address"), `<input id="narrow-address" class="mono" placeholder="192.168.10.20" value="${value("address")}">`)}
      <dd class="hint">${t("narrow.addressHint")}</dd>`
    : "";
  return `${field("narrow-network", t("narrow.network"), `<input id="narrow-network" class="mono" inputmode="numeric" placeholder="166, 170-175" value="${value("network")}">`)}
      <dd class="hint">${t("narrow.networkHint")}</dd>
      ${address}
      ${field("id-from", t("range.from"), `<input id="id-from" class="mono" inputmode="numeric" placeholder="0" value="${value("idFrom")}">`)}
      ${field("id-to", t("range.to"), `<input id="id-to" class="mono" inputmode="numeric" placeholder="4194302" value="${value("idTo")}">`)}
      <dd class="hint">${t("range.hint")}</dd>
      <dd class="hint">${t(withAddress ? "narrow.addsWithAddress" : "narrow.adds")}</dd>
      <dd class="narrow-check"><label><input id="object-lists" type="checkbox"${settings.listsInSearch ? " checked" : ""}> ${t("narrow.objectLists")}</label></dd>
      <dd class="hint">${t("narrow.objectListsHint")}</dd>`;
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
