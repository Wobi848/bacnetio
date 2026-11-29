// Narrowing the search for large or slow sites, the same over IP, MS/TP and BACnet/SC: device IDs,
// one network number, over IP one address or router, and the object lists left for later.

import { h } from "./html.js";
import { t } from "./i18n.js";

/** Settings typed as whole numbers, by the name the API takes them under. */
const NUMBERS = [["idFrom", "id_from"], ["idTo", "id_to"], ["network", "network"]];

/** The fields of the search settings that narrow the search; `withAddress` over IP only. */
export function narrowFieldsHtml(settings, withAddress) {
  const value = (key) => h(settings[key]);
  const field = (id, label, input) => `<dt><label for="${id}">${label}</label></dt><dd>${input}</dd>`;
  const address = withAddress
    ? `${field("narrow-address", t("narrow.address"), `<input id="narrow-address" class="mono" placeholder="192.168.10.20" value="${value("address")}">`)}
      <dd class="hint">${t("narrow.addressHint")}</dd>`
    : "";
  return `${field("narrow-network", t("narrow.network"), `<input id="narrow-network" class="mono" inputmode="numeric" placeholder="36" value="${value("network")}">`)}
      <dd class="hint">${t("narrow.networkHint")}</dd>
      ${address}
      <dd class="hint">${t(withAddress ? "narrow.addsWithAddress" : "narrow.adds")}</dd>
      ${field("id-from", t("range.from"), `<input id="id-from" class="mono" inputmode="numeric" placeholder="0" value="${value("idFrom")}">`)}
      ${field("id-to", t("range.to"), `<input id="id-to" class="mono" inputmode="numeric" placeholder="4194302" value="${value("idTo")}">`)}
      <dd class="hint">${t("range.hint")}</dd>
      <dd class="narrow-check"><label><input id="object-lists" type="checkbox"${settings.objectLists ? " checked" : ""}> ${t("narrow.objectLists")}</label></dd>
      <dd class="hint">${t("narrow.objectListsHint")}</dd>`;
}

/**
 * The narrowing as the API takes it, or `{ invalid }` with the entry that is no whole number. The
 * server checks the ranges.
 */
export function narrowRequest(settings, withAddress) {
  const request = {};
  for (const [key, name] of NUMBERS) {
    const text = settings[key].trim();
    if (!text) continue;
    if (!/^\d+$/.test(text)) return { invalid: text };
    request[name] = Number(text);
  }
  if (withAddress && settings.address.trim()) request.address = settings.address.trim();
  if (!settings.objectLists) request.object_lists = false;
  return request;
}
