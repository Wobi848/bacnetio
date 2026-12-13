// Saying that the chosen adapter does not reach the plant (docs/concept-search-settings.md): the
// system then sends from another adapter's address, and the answers to it are not taken. Said below
// the adapter in the search settings, and above the device list after a search that missed.

import { api } from "./api.js";
import { h } from "./html.js";
import { t } from "./i18n.js";

/** How long typing rests before the route is asked. */
const ASK_AFTER_MS = 400;

const PART = "(25[0-5]|2[0-4]\\d|1?\\d?\\d)";
const IPV4 = `(${PART}\\.){3}${PART}`;
const BBMD = new RegExp(`^${IPV4}(:\\d{1,5})?$`);
const SUBNET = new RegExp(`^${IPV4}/(3[0-2]|[12]?\\d)$`);

/**
 * Where the search's packets go first, as far as it is typed to the end: the BBMD, at which the
 * search registers before it asks anyone, or else the plant subnet. "" while there is none.
 */
export function routeTarget(settings) {
  const bbmd = settings.bbmd.trim();
  if (bbmd) return BBMD.test(bbmd) ? bbmd : "";
  const subnet = settings.subnet.trim();
  return SUBNET.test(subnet) ? subnet : "";
}

/** Whether the next search goes over BACnet/IP; MS/TP and BACnet/SC have no adapter to choose. */
const overIp = (state) => state.link === "ip" && !state.mstp?.trunk && !state.sc?.view?.hub;

/** The adapter to switch to, or null while the chosen one is right or nothing is known. */
export function otherAdapter(state) {
  const { to, answer } = state.route;
  if (!overIp(state) || !state.adapter || !answer || to !== routeTarget(state.settings)) return null;
  // another address of the chosen adapter is the same adapter
  if (answer.name === state.adapter.name) return null;
  return state.adapters.find((adapter) => adapter.name === answer.name && adapter.ip === answer.ip) ?? null;
}

/** The notice with its button; "" while there is nothing to say. */
export function routeNoticeHtml(state) {
  const other = otherAdapter(state);
  if (!other) return "";
  const named = (adapter) => `${adapter.name} · ${adapter.ip}`;
  const text = t("route.other", { via: named(other), chosen: named(state.adapter) });
  return `<div class="strip note"><span class="note-line">${h(text)}</span><span class="note-acts"><button type="button" class="quiet" data-act="use-route-adapter">${t("route.switch")}</button></span></div>`;
}

/** Whether the last search found nothing, could not start, or found devices that stay silent. */
function searchMissed(state) {
  const scan = state.scan;
  if (state.searchRefused || scan.state === "failed") return true;
  if (scan.state !== "done" || scan.remembered_ms) return false;
  // a narrowed search that found nothing keeps the site's devices, and says so in its note
  return scan.devices?.length === 0
    || Boolean(scan.devices?.some((device) => device.objects?.silent))
    || Boolean(scan.notes?.some((note) => note.code.startsWith("no_answer")));
}

/** The notice above the device list, before the search's general notes. */
export const searchRouteStripHtml = (state) => (searchMissed(state) ? routeNoticeHtml(state) : "");

function showInDialog(state) {
  const slot = document.getElementById("adapter-route");
  if (slot) slot.innerHTML = routeNoticeHtml(state);
}

let askedFor = null;
let round = 0;
let timer = null;

/**
 * Asks the route anew when the address, the adapters, the search or the dialog changed. The dialog
 * is filled in place, so that the field being typed in stays; `redraw` draws the page otherwise.
 */
export function followRoute(state, redraw) {
  const to = overIp(state) ? routeTarget(state.settings) : "";
  const key = JSON.stringify([to, state.adapters, state.scan.state, state.menu === "network"]);
  if (key === askedFor) return;
  askedFor = key;
  const mine = ++round;
  clearTimeout(timer);
  showInDialog(state);
  if (!to) return;
  timer = setTimeout(async () => {
    // only a hint: a bacnetio that was closed shows elsewhere
    const answer = await api.adapterRoute(to).catch(() => null);
    if (mine !== round) return;
    const before = routeNoticeHtml(state);
    state.route = { to, answer };
    if (state.menu === "network") showInDialog(state);
    else if (routeNoticeHtml(state) !== before) redraw();
  }, ASK_AFTER_MS);
}
