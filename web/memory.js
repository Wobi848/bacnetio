// What survives a reload of the page in this browser: the search settings, the chosen adapter and
// the open device. The search result itself stays on the server.

const KEY = "bacnetio.session";

export function loadMemory() {
  try {
    return JSON.parse(localStorage.getItem(KEY)) ?? {};
  } catch {
    return {};
  }
}

const WATCH_KEY = "bacnetio.watch";

const GROUP_BY_KEY = "bacnetio.groupBy";
const PROPERTY_NAMES_KEY = "bacnetio.propertyNames";
const PRIORITY_GRID_KEY = "bacnetio.priorityGrid";
const DETAIL_SHUT_KEY = "bacnetio.detailShut";
const EXPLANATIONS_KEY = "bacnetio.explanations";
const SETTINGS_FOLDS_KEY = "bacnetio.settingsFolds";

/** A choice kept in this browser: one of `allowed`, the first unless another was chosen. */
function loadChoice(key, allowed) {
  try {
    const chosen = localStorage.getItem(key);
    return allowed.includes(chosen) ? chosen : allowed[0];
  } catch {
    return allowed[0];
  }
}

function saveChoice(key, value) {
  try {
    localStorage.setItem(key, value);
  } catch {
    // without storage the choice lasts until the page is reloaded
  }
}

/** What the point list groups by: plant parts, unless object types were chosen. */
export const loadGroupBy = () => loadChoice(GROUP_BY_KEY, ["plant", "type"]);
export const saveGroupBy = (groupBy) => saveChoice(GROUP_BY_KEY, groupBy);

/** Whether the properties show plain words or the BACnet names. */
export const loadPropertyNames = () => loadChoice(PROPERTY_NAMES_KEY, ["plain", "bacnet"]);
export const savePropertyNames = (names) => saveChoice(PROPERTY_NAMES_KEY, names);

/** Whether the details show all 16 priorities; folded unless the user opened them. */
export const loadPriorityGrid = () => loadChoice(PRIORITY_GRID_KEY, ["hidden", "shown"]) === "shown";
export const savePriorityGrid = (shown) => saveChoice(PRIORITY_GRID_KEY, shown ? "shown" : "hidden");

/** Whether the point's details beside the list were closed; they stay so until a point is opened by a click. */
export const loadDetailShut = () => loadChoice(DETAIL_SHUT_KEY, ["open", "shut"]) === "shut";
export const saveDetailShut = (shut) => saveChoice(DETAIL_SHUT_KEY, shut ? "shut" : "open");

/** Whether the search settings show their explanations: off until chosen (docs/concept-search-settings.md). */
export const loadExplanations = () => loadChoice(EXPLANATIONS_KEY, ["hidden", "shown"]) === "shown";
export const saveExplanations = (shown) => saveChoice(EXPLANATIONS_KEY, shown ? "shown" : "hidden");

/** Which folds of the settings page the user opened or closed, by name (settings-layout.js); a fold not in it is as it is on a first visit. */
export function loadSettingsFolds() {
  try {
    const folds = JSON.parse(localStorage.getItem(SETTINGS_FOLDS_KEY));
    return folds && typeof folds === "object" && !Array.isArray(folds) ? folds : {};
  } catch {
    return {};
  }
}

export const saveSettingsFolds = (folds) => saveChoice(SETTINGS_FOLDS_KEY, JSON.stringify(folds));

export function loadWatch() {
  try {
    return JSON.parse(localStorage.getItem(WATCH_KEY)) ?? [];
  } catch {
    return [];
  }
}

export function saveWatch(watch) {
  try {
    localStorage.setItem(WATCH_KEY, JSON.stringify(watch));
  } catch {
    // without storage the list lasts until the page is reloaded
  }
}

export function saveMemory(state) {
  const memory = { settings: state.settings, adapterIp: state.adapter?.ip ?? null, device: state.device?.instance ?? null };
  try {
    localStorage.setItem(KEY, JSON.stringify(memory));
  } catch {
    // without storage the page starts fresh after a reload, as before
  }
}

const ACTIVITY_KEY = "bacnetio.activity";

/** Whether the activity drawer was open and how high it was dragged, in this browser. */
export function loadActivityLook() {
  try {
    const look = JSON.parse(localStorage.getItem(ACTIVITY_KEY)) ?? {};
    return { open: look.open === true, height: Number.isFinite(look.height) ? look.height : null };
  } catch {
    return { open: false, height: null };
  }
}

export function saveActivityLook({ open, height }) {
  try {
    localStorage.setItem(ACTIVITY_KEY, JSON.stringify({ open, height }));
  } catch {
    // without storage the look lasts until the page is reloaded
  }
}
