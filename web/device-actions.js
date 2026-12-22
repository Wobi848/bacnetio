// Searching, choosing and opening devices.

import { rememberSearchRoute } from "./adapter-route.js";
import { api } from "./api.js";
import { t } from "./i18n.js";
import { saveMemory } from "./memory.js";
import { narrowRequest } from "./narrowing.js";
import { loadSitePoints, loadSites } from "./site-actions.js";
import { selectPoint } from "./object-actions.js";
import { openSiteOf } from "./sites.js";
import { parseTiming, searchTiming, timingEditOf } from "./waiting.js";
import { go, render, state, toast } from "./store.js";

const SCAN_POLL_MS = 400;
const READ_POLL_MS = 400;
/** Device properties shown in plain words beside the device list. */
const DEVICE_FACTS = [
  ["vendor-name", "fact.vendor"], ["model-name", "fact.model"], ["firmware-revision", "fact.firmware"],
  ["application-software-version", "fact.software"], ["location", "fact.location"], ["description", "description"],
  ["system-status", "fact.systemStatus"], ["local-date", "fact.date"], ["local-time", "fact.time"],
  ["protocol-revision", "fact.protocol"], ["segmentation-supported", "fact.segmentation"], ["max-apdu-length-accepted", "fact.maxApdu"],
];
const DEVICE_TYPE = 8;

/** Adapter, port and BBMD as the API takes them. */
export function networkSettings() {
  const settings = { interface: state.adapter.ip };
  if (state.settings.bbmd.trim()) settings.bbmd = state.settings.bbmd.trim();
  const port = Number(state.settings.port);
  if (port && port !== 47808) settings.port = port;
  return settings;
}

/**
 * A search over IP leaves the trunk bacnetio is on. With values held it asks first, as leaving the
 * trunk does: false then, and the search waits for the answer.
 */
function mayLeaveTrunk() {
  // with the adapter gone there is no trunk to leave, and nothing to ask: held values stay held
  if (!state.mstp?.trunk || state.mstp.trunk.adapter_lost || !state.held.length) return true;
  state.mstp.leaving = true;
  state.menu = null;
  render();
  return false;
}

/** Whether the server left the trunk for the connection over IP: the sidebar and the log say so. */
async function checkTrunk() {
  if (!state.mstp?.trunk) return;
  try {
    state.mstp.trunk = await api.mstpTrunk();
    if (!state.mstp.trunk) state.log = await api.log();
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

/**
 * The timeout and retries of the search settings for a search, kept in this browser with the other
 * settings; null, with a word why, when out of the limits.
 */
export function searchTimingToSend() {
  const timing = searchTiming(state);
  if (!timing) toast(t("wait.invalid"), true);
  else saveMemory(state);
  return timing;
}

/** The narrowing of the search settings, or null after saying which entry is not what its field takes. */
export function narrowing(withAddress) {
  const request = narrowRequest(state.settings, withAddress);
  if (request.invalid === undefined) return request;
  toast(t(request.key, { value: request.invalid }), true);
  return null;
}

export async function find() {
  if (!state.adapter || !mayLeaveTrunk()) return;
  const narrow = narrowing(true);
  if (!narrow) return;
  const timing = searchTimingToSend();
  if (!timing) return;
  const settings = { ...networkSettings(), sweep: true, ...narrow, ...timing };
  if (state.settings.subnet.trim()) settings.subnet = state.settings.subnet.trim();
  saveMemory(state);
  const started = await runSearch(() => api.startScan(settings));
  await checkTrunk();
  return started;
}

/** A new search: the old devices go, the workspace shows the new ones as they come. */
export async function runSearch(start) {
  const before = { scan: state.scan, selectedDevice: state.selectedDevice, chosenDevices: state.chosenDevices, device: state.device, points: state.points, sitePoints: state.sitePoints, readAt: state.readAt, node: state.node };
  state.scan = { state: "running", phase: "who_is", found: 0, asked: 0, total: 0, devices: [] };
  rememberSearchRoute(state, render);
  state.selectedDevice = null;
  state.chosenDevices = [];
  state.device = null;
  state.points = null;
  state.sitePoints = {};
  state.readAt = {};
  state.node = null;
  go("workspace");
  try {
    await start();
  } catch (error) {
    // the server refused (a 400): the devices stay on it, so the list stays here, with the reason above it
    Object.assign(state, before, { searchRefused: error.message });
    render();
    return false;
  }
  state.searchRefused = null;
  state.notesHidden = false;
  state.noteDetails = [];
  pollScan();
  return true;
}

/** Asks again whether the listed devices are connected, after a connection was opened or left. */
export async function refreshConnected() {
  try {
    state.scan.connected = (await api.scan()).connected;
  } catch (error) {
    toast(error.message, true);
  }
}

export async function pollScan() {
  const searching = state.scan.state === "running";
  try {
    state.scan = await api.scan();
  } catch (error) {
    state.scan = { state: "failed", error: error.message };
  }
  // after a narrowed search the list stands on what it found, after any other on all devices
  if (searching && state.scan.state === "done") state.lastView = state.scan.last_search?.narrowed ? "found" : "all";
  render();
  if (state.scan.state === "running") setTimeout(pollScan, SCAN_POLL_MS);
  // a finished search is kept as a site, perhaps a new one
  else loadSites();
}

export async function locate() {
  if (!mayLeaveTrunk()) return;
  const timing = searchTimingToSend();
  if (!timing) return;
  try {
    const request = { ...networkSettings(), ...timing, address: state.settings.locate.trim() };
    if (state.settings.locateNetwork.trim()) {
      request.network = Number(state.settings.locateNetwork);
      request.mac = state.settings.locateMac.trim();
      request.instance = Number(state.settings.locateId);
    }
    const device = await api.locate(request);
    const devices = (state.scan.devices ?? []).filter((known) => known.instance !== device.instance);
    // as the server counts it: the device opened by its address is found by the last search
    const last = state.scan.last_search;
    const found = last && { ...last, found: [...new Set([...last.found, device.instance])].sort((a, b) => a - b) };
    state.scan = { state: "done", notes: [], routers: [], refused: [], ...state.scan, ...(found ? { last_search: found } : {}), connected: true, devices: [...devices, device] };
    await refreshConnected();
    state.menu = null;
    openDevice(device.instance);
  } catch (error) {
    toast(error.message, true);
  }
  await checkTrunk();
}

export async function selectDevice(instance) {
  if (!state.chosenDevices.includes(instance)) state.chosenDevices = [instance];
  if (state.selectedDevice === instance) return;
  state.selectedDevice = instance;
  state.deviceFacts = null;
  state.deviceAlarms = null;
  state.alarmsAll = false;
  state.requestLog = false;
  render();
  loadAlarms(instance);
  try {
    const properties = await api.properties(instance, DEVICE_TYPE, instance);
    if (state.selectedDevice !== instance) return;
    state.deviceFacts = DEVICE_FACTS.flatMap(([property, key]) => {
      const found = properties.find((item) => item.property === property && item.value);
      return found ? [[t(key), found.value]] : [];
    });
  } catch (error) {
    if (state.selectedDevice === instance) state.deviceFacts = [[t("readProblem"), error.message]];
  }
  render();
}

/** The device's active alarms, beside its facts; a device without GetEventInformation says so. */
async function loadAlarms(instance) {
  let alarms;
  try {
    alarms = await api.alarms(instance);
  } catch (error) {
    alarms = { error: error.message };
  }
  if (state.selectedDevice !== instance) return;
  state.deviceAlarms = alarms;
  render();
}

/** Names and units of the points read, so the held values and the log can name them. */
function rememberNames(instance, points) {
  for (const point of points) {
    const key = `${instance}:${point.type}:${point.instance}`;
    if (point.name) state.objectNames[key] = point.name;
    if (point.units) state.objectUnits[key] = point.units;
  }
}

/** The AI's tools that can change what the device list knows: devices found, object lists read. */
const LISTING_TOOLS = new Set(["search", "read_device", "read_property", "object"]);

/**
 * What the AI read, taken into the page once its calls ended (docs/concept-ai-activity.md): the
 * device list, and the points of the open device as the server now has them. A redraw keeps the
 * focus, what is typed and the dialogs open.
 */
export async function takeAiReads(calls) {
  if (calls.some((call) => LISTING_TOOLS.has(call.tool)) && state.scan.state !== "running") {
    state.scan = await api.scan();
    render();
  }
  const instance = state.device?.instance;
  if (instance === undefined || state.reading || !calls.some((call) => call.device === instance)) return;
  if (await takeRememberedPoints(instance)) render();
}

/**
 * Puts the points the server remembers of the open device on the page, without asking the plant.
 * False when there are none, or the page moved on meanwhile.
 */
export async function takeRememberedPoints(instance) {
  const last = await api.lastPoints(instance);
  if (!last || state.device?.instance !== instance || state.reading) return false;
  state.points = last.points;
  state.pointNotes = last.notes;
  noteReadAt(instance, last.read_ms);
  rememberNames(instance, last.points);
  return true;
}

/** When the device's values on screen were read; unknown for points remembered without a time. */
export function noteReadAt(instance, readMs) {
  if (readMs) state.readAt[instance] = readMs;
  else delete state.readAt[instance];
}

/** The opening that came last: an earlier one that ends later must not touch what the page shows now. */
let latestOpening = 0;

/** Opens the device's points; `fresh` asks the device again even if it was read before. */
export async function openDevice(instance, fresh = false) {
  const device = state.scan.devices?.find((found) => found.instance === instance);
  if (!device) return;
  const sameDevice = state.device?.instance === instance;
  // its points are on screen: a click on its row again only comes back to them
  const shown = sameDevice && state.points && !state.reading && !state.readFailed;
  if (!sameDevice) {
    state.filter = "";
    state.pointView = "all";
    state.pointTypes = [];
    state.allRows = false;
    state.groupsDefault = null;
    state.node = null;
    state.winners = {};
    state.winnersRead = false;
    state.groupsOpen = {};
    state.selectedPoint = null;
    state.object = null;
    state.deviceData = false;
    state.points = null;
    state.compare = null;
    state.selecting = false;
    state.selected = [];
    state.changeMany = null;
    // opening a device shows its parts, also one the tree's toggle had closed
    if (state.treeOpen[instance] === false) delete state.treeOpen[instance];
  }
  state.device = device;
  if (shown && !fresh) {
    saveMemory(state);
    go("workspace");
    selectDevice(instance);
    return;
  }
  const opening = ++latestOpening;
  state.reading = true;
  state.readFailed = false;
  state.error = null;
  saveMemory(state);
  go("workspace");
  selectDevice(instance);
  try {
    const last = fresh ? null : await api.lastPoints(instance);
    if (last) {
      state.points = last.points;
      state.pointNotes = last.notes;
      noteReadAt(instance, last.read_ms);
      rememberNames(instance, last.points);
    } else {
      state.readingDevice = instance;
      await api.startRead(instance);
      await followReading(instance);
    }
    if (state.device?.instance === instance) state.reference = await api.reference(instance);
    await loadSitePoints();
  } catch (error) {
    // another device was opened meanwhile: its reading is the one the page shows
    if (opening === latestOpening) {
      state.readFailed = true;
      state.error = error.message;
    }
  }
  if (opening !== latestOpening) return;
  state.reading = false;
  state.readProgress = null;
  render();
}

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** Shows the points as the background reading brings them, until it is done. */
async function followReading(instance) {
  for (;;) {
    const view = await api.readProgress(instance);
    if (state.device?.instance !== instance) return;
    state.readProgress = view;
    // a new reading keeps showing the old points until its object list is known
    if (view.points.length) {
      state.points = view.points;
      rememberNames(instance, view.points);
    }
    if (view.state === "failed") throw new Error(view.error);
    if (view.state !== "running") {
      state.pointNotes = view.notes;
      // a reading stopped before the first values leaves the old ones, with their old time
      if (view.points.length) noteReadAt(instance, Date.now());
      return;
    }
    render();
    await pause(READ_POLL_MS);
  }
}

/** This computer's local time as devices take it. BACnet counts weekdays from Monday = 1. */
export function localClock() {
  const now = new Date();
  const two = (number) => String(number).padStart(2, "0");
  return {
    date: `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`,
    time: `${two(now.getHours())}:${two(now.getMinutes())}:${two(now.getSeconds())}`,
    weekday: now.getDay() === 0 ? 7 : now.getDay(),
  };
}

/**
 * Opens a device and a point on it, from the problems, the search or the watch list. A device that
 * is open already is not read again, but the point's own value is read afresh.
 */
export async function openPointAt(device, key) {
  await openDevice(device);
  if (key) await selectPoint(key, true);
}

/** Shows or hides the request log of the chosen device. */
export async function toggleRequests() {
  state.requestLog = !state.requestLog;
  render();
  if (!state.requestLog) return;
  try {
    state.requests = (await api.readProgress(state.selectedDevice)).requests;
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

export async function saveReference() {
  state.menu = null;
  try {
    state.reference = await api.saveReference(state.device.instance);
    toast(t("ref.saved"));
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

/** Opens the form for the timeout and retries of the device shown, with its own values. */
export function editDeviceTiming() {
  const device = state.selectedDevice;
  state.timingEdit = timingEditOf(device, openSiteOf(state)?.timings?.[device]);
  render();
  document.getElementById("device-timeout")?.focus();
}

/** Keeps the values typed for the device shown, or none with `clear`; the site list brings them back. */
export async function saveDeviceTiming(clear = false) {
  const edit = state.timingEdit;
  const timing = clear ? {} : parseTiming(edit.timeout, edit.retries);
  if (!timing) {
    toast(t("wait.invalid"), true);
    return;
  }
  try {
    const answer = await api.deviceTiming(edit.device, timing);
    state.timingEdit = null;
    if (answer.next_search) toast(t("wait.nextSearch"));
    await loadSites();
  } catch (error) {
    toast(error.message, true);
  }
}
