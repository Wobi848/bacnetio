// Starts the page and hands clicks to the actions (actions.js). The areas are addressed by the
// hash (#/devices), so the browser's back button and a reload keep the place.

import { loadAdapters, watchAdapters } from "./adapter-actions.js";
import { api } from "./api.js";
import { pollScan, takeAiReads } from "./device-actions.js";
import { loadSitePoints, loadSites, renameSite } from "./site-actions.js";
import { resumeRun } from "./list-scan-actions.js";
import { loadExplanations, loadMemory, loadSettingsFolds, loadPriorityGrid, loadGroupBy, loadPropertyNames, loadWatch } from "./memory.js";
import { installColumns } from "./columns.js";
import { installPanels } from "./panels.js";
import { installRedraw } from "./redraw.js";
import { installSettingsNav } from "./settings-layout.js";
import { closeContextMenu, openContextMenuFor, runContextItem } from "./context-actions.js";
import { selectPoint, showDetails } from "./object-actions.js";
import { clickDevice, clickPoint } from "./selection-actions.js";
import { installPluginBridge, loadPlugins, pluginsMayAsk } from "./plugin-actions.js";
import { loadEarlier, pollRecording } from "./recording-actions.js";
import { loadTrunk, watchSerialPorts } from "./mstp-actions.js";
import { loadSc } from "./sc-actions.js";
import { loadAiAccess } from "./ai-access-actions.js";
import { resumeActivity, startActivity } from "./activity-actions.js";
import { openMessagesFromAddress, pollMessages } from "./messages-actions.js";
import { loadCapture } from "./capture-actions.js";
import { checkForUpdate } from "./update.js";
import { showTip } from "./tip.js";
import { followOtherWindow } from "./i18n.js";
import { areaOfHash, go, refreshHeld, render, renderIfWanted, state, toast } from "./store.js";
import { installTextSelection } from "./text-selection.js";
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

/** The longest time between two clicks that make a double click, and how far the mouse may move. */
const DOUBLE_CLICK_MS = 500;
const DOUBLE_CLICK_PX = 6;
let lastRowClick = null;
let swallowClick = false;

/**
 * The row a press opens as the second of a double click, as in a file manager: two presses at the
 * same place within the time. The redraw after the first press replaces the row and can move it (a
 * column opens, notes above the list wrap anew), so neither the browser's own double click event nor
 * the element under the mouse is reliable: the place and the time tell. With the boxes on, rows are
 * ticked, never opened.
 */
function secondClickRow(event) {
  const first = lastRowClick;
  lastRowClick = null;
  if (!first || event.ctrlKey || event.metaKey || event.shiftKey || state.selecting) return null;
  const near = Math.abs(event.clientX - first.x) <= DOUBLE_CLICK_PX && Math.abs(event.clientY - first.y) <= DOUBLE_CLICK_PX;
  return near && event.timeStamp - first.time < DOUBLE_CLICK_MS ? first.row : null;
}

/** Opens a row named by the first press of a double click. */
function openRow(row) {
  const [kind, key] = row.split(/:(.*)/s);
  if (kind === "device") showDevice(Number(key));
  else { showDetails(); render(); }
}

/** A screen that cannot hover has no double click and no Ctrl key: a tap on a device opens it. */
const touchOnly = () => window.matchMedia("(hover: none)").matches;

// the click of a double click's second press has done its work on mouse down
document.addEventListener("click", (event) => {
  if (!swallowClick) return;
  swallowClick = false;
  event.stopPropagation();
  event.preventDefault();
}, true);
document.addEventListener("mousedown", () => { swallowClick = false; }, true);
// what the AI read goes into the page once its calls ended (ai-access-actions.js tells of them)
document.addEventListener("ai-calls-ended", (event) => {
  takeAiReads(event.detail).catch((error) => toast(error.message, true));
});
// a key between two presses (Esc clears the choice) makes them two clicks, not a double click
document.addEventListener("keydown", () => { lastRowClick = null; }, true);

document.addEventListener("click", (event) => {
  const target = event.target;
  const entry = target.closest(".context-menu [data-ctx]");
  if (entry) { runContextItem(Number(entry.dataset.ctx)); return; }
  if (state.contextMenu && !target.closest(".context-menu")) { state.contextMenu = null; render(); }
  if (state.menu && !target.closest(".menu, .modal-box, [data-act=network], [data-act=site-menu], [data-act=areas-menu], [data-act=locate-menu], [data-act=export-menu], [data-act=compare-menu], [data-act=view-menu], [data-act=lists-menu], [data-act=types-menu], [data-act=filters-menu]")) {
    // an area chosen from the phone's list: the focus goes to the button, which then names that area
    // and keeps the focus over the redraws (by its id)
    const fromAreas = state.menu === "areas" && target.closest(".tabs a, .side-foot a");
    state.menu = null;
    render();
    if (fromAreas) document.getElementById("areas-button")?.focus();
  }
  const element = target.closest("[data-act]");
  if (element) { actions[element.dataset.act]?.(element); return; }
  // the mouse has the tooltip and keeps its click: a mark in a row still chooses the row
  const tip = touchOnly() ? target.closest("[data-tip]") : null;
  if (tip) { showTip(tip); return; }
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

/** Chooses the row as a click does (a tap on a touch screen opens a device), and keeps the press for a double click. */
function pressRow(event) {
  const device = event.target.closest(".row[data-device]");
  const point = event.target.closest(".row[data-point]");
  if (device && touchOnly() && !state.selecting) { showDevice(Number(device.dataset.device)); return; }
  if (device) clickDevice(Number(device.dataset.device), event);
  else if (point) clickPoint(point.dataset.point, event);
  else return;
  const row = device ? `device:${device.dataset.device}` : `point:${point.dataset.point}`;
  lastRowClick = { row, time: event.timeStamp, x: event.clientX, y: event.clientY };
}

// Rows are chosen when the mouse goes down, as in a file manager: a list redrawn between press and
// release (live values, a reading) would swallow the click, in Firefox the click does not happen at
// all. Shift+click chooses a range: the browser would select the text between the rows instead.
document.addEventListener("mousedown", (event) => {
  if (event.button !== 0) return;
  const again = secondClickRow(event);
  if (again) {
    // the click that follows lands on whatever moved under the mouse, such as a column head
    event.preventDefault();
    swallowClick = true;
    openRow(again);
    return;
  }
  if (!event.target.closest(".rows .row")) return;
  if (event.shiftKey) event.preventDefault();
  // a tap on a mark shows its words (the click does) and does not open the row; the mouse chooses the row
  const marks = touchOnly() ? ", [data-tip]" : "";
  if (event.target.closest(`[data-act], input, button, a${marks}`)) return;
  // the redraw below also closes the menus, which the click that follows would no longer find to do
  const menuOpen = Boolean(state.menu || state.contextMenu);
  state.menu = null;
  state.contextMenu = null;
  pressRow(event);
  if (menuOpen && !event.target.closest(".row[data-device], .row[data-point]")) render();
  // the redraw has replaced the list: the focus, which makes the chosen rows accent-filled, goes back to it;
  // unless the person went on to ANOTHER field in the meantime, which keeps what it has (a field that
  // already had the focus when the row was pressed, and keeps it through a Shift+click, is not another)
  const before = document.activeElement;
  const sameAsBefore = (element) => element === before || Boolean(element.id && element.id === before?.id);
  setTimeout(() => {
    const active = document.activeElement;
    if (active && active !== document.body && !active.closest(".rows") && !sameAsBefore(active)) return;
    document.querySelector(".rows[data-list]")?.focus({ preventScroll: true });
  });
});

document.addEventListener("submit", (event) => {
  const form = event.target.closest(".site-rename");
  if (!form) return;
  event.preventDefault();
  renameSite(form.dataset.name, state.siteTitle);
});

window.addEventListener("hashchange", () => {
  const area = areaOfHash(location.hash);
  if (area !== state.area) enter(area);
});
// another window of this browser chose a language or a look: this one follows (theme.js has applied the look)
window.addEventListener("storage", (event) => {
  if (followOtherWindow(event.key) || /^bacnetio\.(theme|accent|background)/.test(event.key ?? "")) render();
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
  state.explanations = loadExplanations();
  state.settingsFolds = loadSettingsFolds();
  installSettingsNav(state);
  state.area = areaOfHash(location.hash);
  installRedraw();
  installTextSelection(renderIfWanted);
  installPanels();
  startActivity();
  installColumns();
  installPluginBridge();
  await loadPlugins();
  render();
  resumeActivity();
  openMessagesFromAddress();
  pollMessages();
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
      // a server before 0.8.2 says nothing: AI access is there, and it is not the app
      state.aiAvailable = info.ai !== false;
      state.android = info.android === true;
      return Promise.all([state.mstpAvailable ? loadTrunk() : null, state.scAvailable ? loadSc() : null]);
    }),
  ]).catch((error) => { state.error = error.message; });
  render();
  loadEarlier();
  pollRecording();
  loadCapture();
  if (state.aiAvailable) loadAiAccess();
  watchAdapters();
  if (state.mstpAvailable) watchSerialPorts();
  checkForUpdate();
}

start();

// a chart is drawn for its width: a wider or narrower window draws the page again
// with a finger only a change of width: the on-screen keyboard changes the height alone and must not
// redraw; on a desktop a lower window draws again, for a menu is as high as the window
let resizing = 0;
let drawnWidth = window.innerWidth;
let drawnHeight = window.innerHeight;
window.addEventListener("resize", () => {
  cancelAnimationFrame(resizing);
  resizing = requestAnimationFrame(() => {
    const heightMatters = !matchMedia("(pointer: coarse)").matches;
    if (window.innerWidth === drawnWidth && (!heightMatters || window.innerHeight === drawnHeight)) return;
    drawnWidth = window.innerWidth;
    drawnHeight = window.innerHeight;
    render();
  });
});

// Settings offers the backgrounds of the theme shown; theme.js, listening first, has switched it
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => render());
