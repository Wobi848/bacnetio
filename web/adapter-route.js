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

/**
 * The adapter to switch to when the answer `view` ({ answer, adapter }) names another one than the
 * chosen `view.adapter`, else null. Two adapters in the same subnet stay a mismatch when the system
 * sends from the other one: the answers are dropped then.
 */
function otherThan(state, view) {
  if (!view?.answer || !view.adapter) return null;
  // another address of the chosen adapter is the same adapter
  if (view.answer.name === view.adapter.name) return null;
  return state.adapters.find((adapter) => adapter.name === view.answer.name && adapter.ip === view.answer.ip) ?? null;
}

/**
 * The adapter to switch to for the settings as they are typed, or null while the chosen one is right
 * or nothing is known. The last answer stays while a changed address waits for its own.
 */
export function otherAdapter(state) {
  if (!overIp(state) || !routeTarget(state.settings)) return null;
  return otherThan(state, { answer: state.route.answer, adapter: state.adapter });
}

/** The adapter to switch to for the search as it ran, whatever the settings are now. */
export const searchedOtherAdapter = (state) => otherThan(state, state.searched);

function noticeHtml(state, other, chosen, act) {
  if (!other) return "";
  const named = (adapter) => `${adapter.name} · ${adapter.ip}`;
  const text = t("route.other", { via: named(other), chosen: named(chosen) });
  return `<div class="strip note"><span class="note-line">${h(text)}</span><span class="note-acts"><button type="button" class="quiet" data-act="${act}">${t("route.switch")}</button></span></div>`;
}

/** The notice of the search settings; "" while there is nothing to say. */
export const routeNoticeHtml = (state) => noticeHtml(state, otherAdapter(state), state.adapter, "use-route-adapter");

/** Whether the last search found nothing, could not start, or found devices that stay silent. */
function searchMissed(state) {
  const scan = state.scan;
  if (state.searchRefused || scan.state === "failed") return true;
  if (scan.state !== "done" || scan.remembered_ms) return false;
  // a narrowed search that found nothing keeps the site's devices, and says so in its note
  return scan.devices?.length === 0
    || Boolean(scan.devices?.some((device) => device.objects?.silent))
    || Boolean(scan.notes?.some((note) => note.code?.startsWith("no_answer")));
}

/**
 * The notice above the device list, before the search's general notes. It judges what the search
 * ran with (`state.searched`), so changing the settings afterwards neither makes nor hides it.
 */
export function searchRouteStripHtml(state) {
  if (!searchMissed(state)) return "";
  return noticeHtml(state, searchedOtherAdapter(state), state.searched?.adapter, "use-searched-adapter");
}

/** Keeps the adapter and route a search starts with; `redraw` shows the notice once it is known. */
export async function rememberSearchRoute(state, redraw) {
  const to = overIp(state) ? routeTarget(state.settings) : "";
  const searched = to ? { adapter: state.adapter, answer: null } : null;
  state.searched = searched;
  if (!searched) return;
  searched.answer = await api.adapterRoute(to).catch(() => null);
  if (state.searched === searched) redraw();
}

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
  // the old notice stays until the new answer is there, unless this input can have none
  if (!to) state.route = { to: "", answer: null };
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
