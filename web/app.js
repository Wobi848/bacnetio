// Starts the page and hands clicks to the actions (actions.js). The areas are addressed by the
// hash (#/devices), so the browser's back button and a reload keep the place.

import { loadAdapters, watchAdapters } from "./adapter-actions.js";
import { api } from "./api.js";
import { pollScan } from "./device-actions.js";
import { loadSitePoints, loadSites, renameSite } from "./site-actions.js";
import { resumeRun } from "./list-scan-actions.js";
import { loadMemory, loadPriorityGrid, loadGroupBy, loadPropertyNames, loadWatch } from "./memory.js";
import { installColumns } from "./columns.js";
import { installPanels } from "./panels.js";
import { closeContextMenu, openContextMenuFor, runContextItem } from "./context-actions.js";
import { selectPoint } from "./object-actions.js";
import { clickDevice, clickPoint } from "./selection-actions.js";
import { installPluginBridge, loadPlugins, pluginsMayAsk } from "./plugin-actions.js";
import { pollRecording } from "./recording-actions.js";
import { loadTrunk } from "./mstp-actions.js";
import { loadSc } from "./sc-actions.js";
import { loadCapture } from "./capture-actions.js";
import { checkForUpdate } from "./update.js";
import { areaOfHash, go, refreshHeld, render, state } from "./store.js";
import { pollWatch } from "./watch-actions.js";
import { enter, openFound, showDevice } from "./navigation.js";
import { actions } from "./actions.js";
import "./fields.js";
import "./keys.js";
import "./chart-pointer.js";

function toggleGroup(row) {
  state.groupsOpen[row.dataset.group] = row.getAttribute("aria-expanded") !== "true";
  render();
}

/** The longest time between two clicks that make a double click. */
const DOUBLE_CLICK_MS = 500;
let lastRowClick = null;

/**
 * Whether this press is the second on the same row, which opens it as in a file manager. The
 * redraw after the first press replaces the row, so the browser's own double click event is not
 * reliable: the row and the time tell. With the boxes on, rows are ticked, never opened.
 */
function isSecondClick(row, event) {
  const second = lastRowClick?.row === row && event.timeStamp - lastRowClick.time < DOUBLE_CLICK_MS && !event.ctrlKey && !event.metaKey && !event.shiftKey && !state.selecting;
  lastRowClick = second ? null : { row, time: event.timeStamp };
  return second;
}

/** A screen that cannot hover has no double click and no Ctrl key: a tap on a device opens it. */
const touchOnly = () => window.matchMedia("(hover: none)").matches;

document.addEventListener("click", (event) => {
  const target = event.target;
  const entry = target.closest(".context-menu [data-ctx]");
  if (entry) { runContextItem(Number(entry.dataset.ctx)); return; }
  if (state.contextMenu && !target.closest(".context-menu")) { state.contextMenu = null; render(); }
  if (state.menu && !target.closest(".menu, .modal-box, [data-act=network], [data-act=site-menu], [data-act=areas-menu], [data-act=locate-menu], [data-act=export-menu], [data-act=more-menu], [data-act=types-menu]")) {
    // an area chosen from the phone's list: the focus goes to the button, which then names that area
    // and keeps the focus over the redraws (by its id)
    const fromAreas = state.menu === "areas" && target.closest(".tabs a, .side-foot a");
    state.menu = null;
    render();
    if (fromAreas) document.getElementById("areas-button")?.focus();
  }
  const element = target.closest("[data-act]");
  if (element) { actions[element.dataset.act]?.(element); return; }
  const chip = target.closest("[data-area-go]");
  if (chip) { enter(chip.dataset.areaGo); return; }
  const found = target.closest(".row[data-open-device]");
  if (found) { openFound(found); return; }
  const group = target.closest(".row[data-group]");
  if (group) toggleGroup(group);
});

document.addEventListener("contextmenu", (event) => {
  if (openContextMenuFor(event)) event.preventDefault();
  else closeContextMenu();
});

/** Opens the row as a double click does, or chooses it as a click does. */
function pressRow(event) {
  const device = event.target.closest(".row[data-device]");
  if (device) {
    const instance = Number(device.dataset.device);
    if (touchOnly() || isSecondClick(`device:${instance}`, event)) showDevice(instance);
    else clickDevice(instance, event);
    return;
  }
  const point = event.target.closest(".row[data-point]");
  if (!point) return;
  clickPoint(point.dataset.point, event);
  if (isSecondClick(`point:${point.dataset.point}`, event)) { state.detailOpen = true; render(); }
}

// Rows are chosen when the mouse goes down, as in a file manager: a list redrawn between press and
// release (live values, a reading) would swallow the click, in Firefox the click does not happen at
// all. Shift+click chooses a range: the browser would select the text between the rows instead.
document.addEventListener("mousedown", (event) => {
  if (event.button !== 0 || !event.target.closest(".rows .row")) return;
  if (event.shiftKey) event.preventDefault();
  if (event.target.closest("[data-act], input, button, a")) return;
  // the redraw below also closes the menus, which the click that follows would no longer find to do
  const menuOpen = Boolean(state.menu || state.contextMenu);
  state.menu = null;
  state.contextMenu = null;
  pressRow(event);
  if (menuOpen && !event.target.closest(".row[data-device], .row[data-point]")) render();
  // the redraw has replaced the list: the focus, which makes the chosen rows accent-filled, goes back to it
  setTimeout(() => document.querySelector(".rows[data-list]")?.focus({ preventScroll: true }));
});

document.addEventListener("submit", (event) => {
  const form = event.target.closest(".site-rename");
  if (!form) return;
  event.preventDefault();
  renameSite(state.sites[Number(form.dataset.index)].name, state.siteTitle);
});

window.addEventListener("hashchange", () => {
  const area = areaOfHash(location.hash);
  if (area !== state.area) enter(area);
});
window.addEventListener("beforeunload", (event) => {
  if (state.held.length) event.preventDefault();
});

/** Back to where the page was before a reload: settings, adapter, search result, open device. */
async function start() {
  const memory = loadMemory();
  Object.assign(state.settings, memory.settings ?? {});
  // kept under its old name, the switch is on only because it was once on by default; now off by
  // default, it counts only when turned on (concept-search-stages.md section 5)
  delete state.settings.objectLists;
  state.watch = loadWatch();
  state.groupBy = loadGroupBy();
  state.propertyNames = loadPropertyNames();
  state.priorityGrid = loadPriorityGrid();
  state.area = areaOfHash(location.hash);
  installPanels();
  installColumns();
  installPluginBridge();
  await loadPlugins();
  render();
  try {
    await loadAdapters({ ip: memory.adapterIp });
    state.scan = await api.scan();
  } catch (error) {
    state.error = error.message;
  }
  pluginsMayAsk();
  render();
  if (state.scan.state === "running") pollScan();
  resumeRun();
  const known = state.scan.devices?.some((device) => device.instance === memory.device);
  if (known) {
    const keepArea = state.area;
    await showDevice(memory.device);
    if (keepArea !== "workspace") go(keepArea);
  }
  await loadSitePoints();
  if (state.area === "watch") pollWatch();
  await Promise.all([
    loadSites(),
    refreshHeld(),
    api.log().then((log) => { state.log = log; }),
    api.recording().then((recording) => { state.recording = recording; }),
    api.info().then((info) => {
      state.version = info.version;
      state.mstpAvailable = Boolean(info.mstp);
      state.scAvailable = Boolean(info.sc);
      return Promise.all([state.mstpAvailable ? loadTrunk() : null, state.scAvailable ? loadSc() : null]);
    }),
  ]).catch((error) => { state.error = error.message; });
  render();
  pollRecording();
  loadCapture();
  watchAdapters();
  checkForUpdate();
}

start();

// a chart is drawn for its width: a wider or narrower window draws the page again
let resizing = 0;
window.addEventListener("resize", () => {
  cancelAnimationFrame(resizing);
  resizing = requestAnimationFrame(() => render());
});
