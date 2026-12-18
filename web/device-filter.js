// The filters of the device list (docs/concept-device-list.md): what the page asks `GET /api/devices`
// and how it keeps the answer. The filter itself lives in the server (src/device_filter.rs), so
// the page, the web API and the MCP tool match the same way.

import { api } from "./api.js";
import { isRouted } from "./format.js";

/** The filters set in the panel; the search text stands in `state.deviceFilter`. */
export const noFilters = () => ({ network: [], router: [], vendor: "", address: "", idFrom: "", idTo: "", state: [], search: [] });

/** The state ticks that stand in pairs: one of them alone narrows, both cancel out. */
export const STATE_PAIRS = [["answers", "silent"], ["read", "not_read"]];

/** The last search as the scan holds it, or null in a site saved before. */
export const lastSearchOf = (scan) => scan.last_search ?? null;

/** Whether the last search left devices out of its result, so that *Only the result* tells something. */
export function lastSearchDivides(scan) {
  const last = lastSearchOf(scan);
  return Boolean(last) && last.found.length < (scan.devices ?? []).length;
}

/** The view the switch stands on; *All devices* where the switch is not shown. */
export const onlyLastSearch = (state) => state.lastView === "found" && lastSearchDivides(state.scan);

/** The filters of the panel and the switch as the query of `GET /api/devices`, empty with none set. */
export function filterQuery(state) {
  const { filters } = state;
  const query = new URLSearchParams();
  const put = (name, value) => { if (String(value).trim()) query.set(name, String(value).trim()); };
  put("text", state.deviceFilter);
  put("network", filters.network.join(","));
  put("router", filters.router.join(","));
  put("vendor", filters.vendor);
  put("address", filters.address);
  put("id_from", filters.idFrom);
  put("id_to", filters.idTo);
  put("state", filters.state.join(","));
  // the switch is *found*; ticks of the last search can only narrow that further
  put("search", (filters.search.length ? filters.search : onlyLastSearch(state) ? ["found"] : []).join(","));
  return query.toString();
}

/** How many filters of the panel are set; the search text and the switch have their own places. */
export function filtersSet(filters) {
  const pairs = STATE_PAIRS.filter((pair) => pair.filter((word) => filters.state.includes(word)).length === 1).length;
  return [filters.network.length, filters.router.length, filters.vendor.trim(), filters.address.trim(), filters.idFrom.trim() || filters.idTo.trim()]
    .filter(Boolean).length + pairs + Number(filters.state.includes("alarm")) + Number(filters.search.length > 0);
}

/** The devices that are shown: those the server answered for the filters set, or all. */
export function shownDevices(state) {
  const all = state.scan.devices ?? [];
  if (!filterQuery(state) || !state.shown) return all;
  return all.filter((device) => state.shown.ids.has(device.instance));
}

/** The IDs an export holds: the shown devices while some are hidden and the menu's tick is on, else null for all. */
export function exportedDevices(state) {
  const shown = shownDevices(state);
  return state.exportShown && shown.length < (state.scan.devices ?? []).length ? shown.map((device) => device.instance) : null;
}

/** The chosen devices that are shown; a hidden one stays chosen and counts again when it shows. */
export function chosenShown(state) {
  const shown = new Set(shownDevices(state).map((device) => device.instance));
  return state.chosenDevices.filter((instance) => shown.has(instance));
}

/** Where the site's devices stand: the networks and routers a filter can divide them by, with counts. */
export function placesOf(devices) {
  const networks = new Map();
  const routers = new Map();
  let local = 0;
  for (const device of devices) {
    if (!isRouted(device)) {
      local += 1;
      continue;
    }
    networks.set(device.network, (networks.get(device.network) ?? 0) + 1);
    routers.set(device.address, (routers.get(device.address) ?? 0) + 1);
  }
  return { networks: [...networks].sort(([a], [b]) => a - b), routers: [...routers].sort(([a], [b]) => a.localeCompare(b, undefined, { numeric: true })), local };
}

/** The vendors and models of the site, as suggestions for the field. */
export const makersOf = (devices) => [...new Set(devices.flatMap((device) => [device.vendor, device.model]).filter(Boolean))].sort();

/** Which part of the search the count names: networks, an address or the device IDs it was narrowed to. */
export function lastSearchPart(last) {
  if (last.networks?.length) return { key: "dev.searchNetwork", values: { networks: last.networks.join(", ") } };
  if (last.address) return { key: "dev.searchAddress", values: { address: last.address } };
  if (last.id_from !== null || last.id_to !== null) return { key: "dev.searchIds", values: { from: last.id_from ?? 0, to: last.id_to ?? "…" } };
  return { key: "dev.searchLast", values: {} };
}

/** The filters back to none, and the switch to all devices: opening another site starts there. */
export function resetFilters(state) {
  state.deviceFilter = "";
  state.filters = noFilters();
  state.lastView = "all";
  state.shown = null;
  state.shownFailed = null;
}

let asked = 0;
let waiting = null;

/** Requests for other filters on the same devices closer together than this are of typing: only the last one is sent, after the pause. */
const TYPING_PAUSE_MS = 200;
let lastAsked = { at: 0, devices: "" };

/**
 * Asks the server for the devices that pass the filters whenever the filters or the devices change,
 * after typing rests (a change of the devices, and the first of the filters, at once); until the answer comes the list stands as it was. The page's own state
 * stays the owner of what is shown: the answer is only the IDs. A filter the server refuses (a half
 * typed address) shows the server's words in the panel and the list shows every device, as the
 * downloads and *Read object lists* then take every device too.
 */
export function keepShownCurrent(state, render) {
  const query = filterQuery(state);
  if (!query) {
    clearTimeout(waiting);
    asked += 1;
    const refused = Boolean(state.shownFailed);
    Object.assign(state, { shown: null, shownAsking: null, shownFailed: null });
    // the refusal's words stood in the panel, drawn before this ran
    if (refused) render();
    return;
  }
  const key = `${query}|${fingerprint(state)}`;
  if (state.shown?.key === key || state.shownAsking === key || state.shownFailed?.key === key) return;
  state.shownAsking = key;
  state.shownFailed = null;
  const turn = ++asked;
  clearTimeout(waiting);
  const devices = fingerprint(state);
  const typing = lastAsked.devices === devices && Date.now() - lastAsked.at < TYPING_PAUSE_MS;
  const pause = typing ? TYPING_PAUSE_MS : 0;
  waiting = setTimeout(() => {
    lastAsked = { at: Date.now(), devices };
    api.devices(query).then((answer) => {
      if (turn !== asked) return;
      state.shown = { key, ids: new Set(answer.devices.map((device) => device.instance)), total: answer.total, withoutPoints: answer.without_points ?? null };
      state.shownAsking = null;
      render();
    }).catch((error) => {
      if (turn !== asked) return;
      Object.assign(state, { shown: null, shownAsking: null, shownFailed: { key, message: error.message } });
      render();
    });
  }, pause);
}

/** What changes the answer: the devices, how far their lists are read, the points read, the last search. */
function fingerprint({ scan, sitePoints }) {
  const devices = scan.devices ?? [];
  const read = devices.reduce((sum, device) => sum + Number(device.objects?.done === true) + (device.objects?.read ?? 0), 0);
  return `${scan.state}|${devices.length}|${read}|${Object.keys(sitePoints ?? {}).length}|${lastSearchOf(scan)?.found.join(",") ?? ""}`;
}
