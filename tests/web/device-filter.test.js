// The filters of the device list (docs/concept-device-list.md): the query the page asks, what it
// shows of the answer, and the chips, the switch, the count and the panel.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { chosenShown, exportedDevices, filterQuery, filtersSet, lastSearchDivides, noFilters, onlyLastSearch, placesOf, shownDevices } = await import("../../web/device-filter.js");
const { chipsHtml, countHtml, filtersButtonHtml, lastSearchSwitchHtml, nothingShownHtml } = await import("../../web/device-filter-view.js");
const { viewDevices } = await import("../../web/devices.js");
const { setLanguage } = await import("../../web/i18n.js");

const plain = (instance) => ({ instance, name: `Plant ${instance}`, address: "10.0.0.5", network: null, mac: null, vendor: "Acme", model: "X1", found_by: "who_is", objects: { done: true, total: 3 } });
const routed = (instance, network) => ({ ...plain(instance), address: "10.0.0.9", network, mac: "0C", station: "MS/TP 12" });
const devices = [plain(1), routed(4201, 42), routed(4202, 42), routed(17001, 170)];
const lastSearch = { narrowed: true, networks: [42], address: null, id_from: null, id_to: null, found: [4201, 4202], new: [4201] };

const stateOf = (extra = {}) => ({
  area: "devices", activity: { open: false }, menu: null, plugins: [], marks: {}, settings: { subnet: "", bbmd: "", port: "47808" }, sitePoints: {}, sites: [],
  deviceFilter: "", filters: noFilters(), lastView: "all", shown: null, exportShown: true,
  chosenDevices: [], selectedDevice: null, deviceSort: null, link: "ip", reading: false, siteSearch: "",
  scan: { state: "done", devices, notes: [], routers: [], refused: [], last_search: lastSearch },
  ...extra,
});

test("no filter asks nothing; every filter is one parameter, the ticks of one filter joined", () => {
  assert.equal(filterQuery(stateOf()), "");
  const state = stateOf({
    deviceFilter: " ahu 01 ",
    filters: { ...noFilters(), network: ["42", "local"], router: ["10.0.0.9"], vendor: "PXC", address: "10.0.0.0/24", idFrom: "10", idTo: "20", state: ["read", "alarm"], search: ["new"] },
  });
  const query = new URLSearchParams(filterQuery(state));
  assert.deepEqual(Object.fromEntries(query), {
    text: "ahu 01", network: "42,local", router: "10.0.0.9", vendor: "PXC", address: "10.0.0.0/24", id_from: "10", id_to: "20", state: "read,alarm", search: "new",
  });
});

test("the switch asks for the devices the last search found, and only where it divides the list", () => {
  const state = stateOf({ lastView: "found" });
  assert.equal(lastSearchDivides(state.scan), true);
  assert.equal(new URLSearchParams(filterQuery(state)).get("search"), "found");
  // a search that found every device leaves nothing to switch between
  const everything = stateOf({ lastView: "found", scan: { ...state.scan, last_search: { ...lastSearch, found: [1, 4201, 4202, 17001] } } });
  assert.equal(onlyLastSearch(everything), false);
  assert.equal(filterQuery(everything), "");
  assert.equal(lastSearchSwitchHtml(everything), "");
  // a site saved before has no last search
  const old = stateOf({ lastView: "found", scan: { ...state.scan, last_search: undefined } });
  assert.equal(filterQuery(old), "");
  assert.equal(lastSearchSwitchHtml(old), "");
  // a tick of the last search narrows the switch's own result further
  const ticked = stateOf({ lastView: "found", filters: { ...noFilters(), search: ["new"] } });
  assert.equal(new URLSearchParams(filterQuery(ticked)).get("search"), "new");
});

test("the filters set count: a pair ticked twice cancels out, the search text does not count", () => {
  assert.equal(filtersSet(noFilters()), 0);
  assert.equal(filtersSet({ ...noFilters(), state: ["read", "not_read"] }), 0);
  assert.equal(filtersSet({ ...noFilters(), state: ["read", "alarm", "silent"], network: ["42"], idTo: "9" }), 5);
  assert.equal(filtersSet({ ...noFilters(), vendor: "  " }), 0);
});

test("the list shows what the server answered, hidden devices stay chosen", () => {
  const state = stateOf({ filters: { ...noFilters(), network: ["42"] }, chosenDevices: [1, 4201], shown: { key: "k", ids: new Set([4201, 4202]), total: 4 } });
  assert.deepEqual(shownDevices(state).map((device) => device.instance), [4201, 4202]);
  assert.deepEqual(chosenShown(state), [4201]);
  assert.deepEqual(state.chosenDevices, [1, 4201]);
  // without a filter every device is shown, whatever was answered before
  assert.equal(shownDevices({ ...state, filters: noFilters() }).length, 4);
});

test("an export takes the shown devices while some are hidden, unless the tick is off", () => {
  const filtered = stateOf({ filters: { ...noFilters(), network: ["42"] }, shown: { key: "k", ids: new Set([4201, 4202]), total: 4 } });
  assert.deepEqual(exportedDevices(filtered), [4201, 4202]);
  assert.equal(exportedDevices({ ...filtered, exportShown: false }), null);
  assert.equal(exportedDevices(stateOf()), null);
});

test("the networks and routers of the site, with counts; the filters are offered only where they divide", () => {
  const places = placesOf(devices);
  assert.deepEqual(places.networks, [[42, 2], [170, 1]]);
  assert.deepEqual(places.routers, [["10.0.0.9", 3]]);
  assert.equal(places.local, 1);
  setLanguage("en");
  const open = (extra) => stateOf({ menu: "filters", ...extra });
  assert.match(filtersButtonHtml(open()), /Not routed/);
  assert.match(filtersButtonHtml(open()), /Last search/);
  const flat = { ...open().scan, devices: [plain(1), plain(2)], last_search: undefined };
  const html = filtersButtonHtml(open({ scan: flat }));
  assert.doesNotMatch(html, /Not routed|data-filter="network"|data-filter="router"|Last search/);
  // no IP address on a trunk or an SC network
  assert.match(filtersButtonHtml(open()), /filter-address/);
  assert.doesNotMatch(filtersButtonHtml(open({ link: "mstp" })), /filter-address/);
});

test("the button says how many filters are set; the chips name them and remove each", () => {
  setLanguage("en");
  const state = stateOf({ filters: { ...noFilters(), network: ["42", "local"], vendor: "PXC", state: ["not_read"] } });
  assert.match(filtersButtonHtml(state), /Filters \(3\)/);
  const chips = chipsHtml(state);
  assert.match(chips, /Network: 42, Not routed/);
  assert.match(chips, /Vendor or model: PXC/);
  assert.match(chips, /objects not read/);
  assert.equal((chips.match(/data-act="device-filter-remove"/g) ?? []).length, 3);
  assert.match(chips, /title="Remove this filter"/);
  assert.match(chips, /Reset filters/);
  assert.equal(chipsHtml(stateOf()), "");
});

test("the count names what is shown, the search it is narrowed to, and that filters are set", () => {
  setLanguage("en");
  assert.equal(countHtml(stateOf(), 4), "");
  const onlyLast = stateOf({ lastView: "found" });
  assert.match(countHtml(onlyLast, 2), />2 of 4 devices \(search network 42\)</);
  assert.match(countHtml({ ...onlyLast, filters: { ...noFilters(), vendor: "PXC" } }, 1), />1 of 4 devices \(search network 42, filtered\)</);
  assert.match(countHtml(stateOf({ deviceFilter: "ahu" }), 3), />3 of 4 devices \(filtered\)</);
  const many = stateOf({ lastView: "found", scan: { ...onlyLast.scan, last_search: { ...lastSearch, networks: [166, 170] } } });
  assert.match(countHtml(many, 2), /search networks 166, 170/);
  const address = stateOf({ lastView: "found", scan: { ...onlyLast.scan, last_search: { ...lastSearch, networks: [], address: "10.0.0.9" } } });
  assert.match(countHtml(address, 2), /search address 10\.0\.0\.9/);
  const ids = stateOf({ lastView: "found", scan: { ...onlyLast.scan, last_search: { ...lastSearch, networks: [], id_from: 4200, id_to: 4300 } } });
  assert.match(countHtml(ids, 2), /search IDs 4200–4300/);
});

test("the switch has both views with their counts, and the pressed one is the one shown", () => {
  setLanguage("en");
  const html = lastSearchSwitchHtml(stateOf({ lastView: "found" }));
  assert.match(html, /aria-pressed="true">Only the result of the last search <span class="n">2<\/span>/);
  assert.match(html, /aria-pressed="false">All devices <span class="n">4<\/span>/);
  assert.match(lastSearchSwitchHtml(stateOf()), /data-view="all" aria-pressed="true"/);
});

test("a list emptied by the filters, or by a last search that found nothing, says so with the way back", () => {
  setLanguage("en");
  assert.match(nothingShownHtml(stateOf({ filters: { ...noFilters(), vendor: "none" } })), /No device matches the filters\..*Reset filters/s);
  const nothing = stateOf({ lastView: "found", scan: { ...stateOf().scan, last_search: { ...lastSearch, found: [] } } });
  assert.match(nothingShownHtml(nothing), /The last search found no device\..*All devices <span class="n">4<\/span>/s);
});

test("the device list has a column Network only where devices are routed; the rows carry the marks", () => {
  setLanguage("en");
  const html = viewDevices(stateOf()).html;
  assert.match(html, /data-key="network"/);
  assert.match(html, /<span class="mono network">42<\/span>/);
  // a returning or new device is marked new; found shows under All devices, where it tells something
  assert.match(html, /Plant 4201<span class="chip" data-mark="new">new<\/span><span class="chip" data-mark="found">found<\/span>/);
  assert.match(html, /Plant 4202<span class="chip" data-mark="found">found<\/span>/);
  assert.doesNotMatch(html, /Plant 1<span class="chip"/);
  const onlyLast = viewDevices(stateOf({ lastView: "found", filters: { ...noFilters(), vendor: "x" }, shown: { key: "k", ids: new Set([4201, 4202]), total: 4 } })).html;
  assert.doesNotMatch(onlyLast, /data-mark="found"/);
  const flat = viewDevices(stateOf({ scan: { state: "done", devices: [plain(1), plain(2)], notes: [], routers: [], refused: [] } })).html;
  assert.doesNotMatch(flat, /data-key="network"|class="mono network"/);
  assert.match(flat, /rows no-network/);
});

test("the network sorts as a number, devices that are not routed last", () => {
  const state = stateOf({ deviceSort: { key: "network", descending: false } });
  const order = [...viewDevices(state).html.matchAll(/data-device="(\d+)"/g)].map((match) => Number(match[1]));
  assert.deepEqual(order, [4201, 4202, 17001, 1]);
  const down = [...viewDevices({ ...state, deviceSort: { key: "network", descending: true } }).html.matchAll(/data-device="(\d+)"/g)].map((match) => Number(match[1]));
  assert.deepEqual(down, [17001, 4201, 4202, 1]);
});

test("a filter the server refuses keeps no old answer and shows the server's words", async () => {
  const { keepShownCurrent } = await import("../../web/device-filter.js");
  const asked = [];
  const realFetch = globalThis.fetch;
  globalThis.fetch = async (path) => {
    asked.push(path);
    return path.includes("address=192.168.")
      ? { ok: false, status: 400, statusText: "Bad Request", text: async () => JSON.stringify({ error: "192.168. is no address" }) }
      : { ok: true, status: 200, text: async () => JSON.stringify({ total: 4, devices: [{ instance: 1 }] }) };
  };
  try {
    const state = stateOf({ filters: { ...noFilters(), vendor: "Acme" } });
    const drawn = () => new Promise((resolve) => keepShownCurrent(state, resolve));
    await drawn();
    assert.deepEqual([...state.shown.ids], [1]);
    // typing: each key restarts the pause, one request in the end
    state.filters.address = "192.1";
    keepShownCurrent(state, () => {});
    state.filters.address = "192.168.";
    await drawn();
    assert.equal(asked.length, 2, "the first key's request was never sent");
    assert.equal(state.shown, null);
    assert.match(state.shownFailed.message, /no address/);
    assert.equal(shownDevices(state).length, 4, "every device stays in the list");
    // the refused filter is not asked again by each redraw
    keepShownCurrent(state, () => {});
    await new Promise((resolve) => setTimeout(resolve, 300));
    assert.equal(asked.length, 2);
  } finally {
    globalThis.fetch = realFetch;
  }
});
