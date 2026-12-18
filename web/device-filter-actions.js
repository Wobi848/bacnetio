// What the buttons of the device list's filters do (device-filter-view.js).

import { noFilters, STATE_PAIRS } from "./device-filter.js";
import { render, state } from "./store.js";

const toggled = (list, value) => (list.includes(value) ? list.filter((item) => item !== value) : [...list, value]);

/** What removing a chip clears, by the key the chip carries. */
const REMOVE = {
  network: (filters) => { filters.network = []; },
  router: (filters) => { filters.router = []; },
  vendor: (filters) => { filters.vendor = ""; },
  address: (filters) => { filters.address = ""; },
  ids: (filters) => { filters.idFrom = ""; filters.idTo = ""; },
  alarm: (filters) => { filters.state = filters.state.filter((word) => word !== "alarm"); },
  search: (filters) => { filters.search = []; },
  ...Object.fromEntries(STATE_PAIRS.map((pair) => [pair[0], (filters) => { filters.state = filters.state.filter((word) => !pair.includes(word)); }])),
};

export const deviceFilterActions = {
  "filters-menu": () => { state.menu = state.menu === "filters" ? null : "filters"; render(); },
  "device-filter-tick": (element) => {
    const { filter, value } = element.dataset;
    state.filters[filter] = toggled(state.filters[filter], value);
    render();
  },
  "device-filter-remove": (element) => { REMOVE[element.dataset.key](state.filters); render(); },
  // clears the filters and the search text, not the switch and not the sort
  "device-filters-reset": () => { state.deviceFilter = ""; state.filters = noFilters(); render(); },
  "last-view": (element) => { state.lastView = element.dataset.view; render(); },
  "export-shown": () => { state.exportShown = !state.exportShown; render(); },
};

/** The text fields of the panel: typing redraws the list at once. */
export const DEVICE_FILTER_FIELDS = {
  "filter-vendor": (value) => { state.filters.vendor = value; },
  "filter-address": (value) => { state.filters.address = value; },
  "filter-id-from": (value) => { state.filters.idFrom = value; },
  "filter-id-to": (value) => { state.filters.idTo = value; },
};
