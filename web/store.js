// The UI state and how it reaches the screen, shared by the action modules. Each page view returns
// { title, lead, next, html }; the shell draws the sidebar, page head and status bar around it.

import { api } from "./api.js";
import { keepShownCurrent, noFilters } from "./device-filter.js";
import { t } from "./i18n.js";
import { rememberFocus, restoreFocus } from "./focus.js";
import { viewHelp } from "./help.js";
import { leaveHtml, viewLog } from "./log.js";
import { syncFrames } from "./plugin-frames.js";
import { newOutside } from "./outside.js";
import { fromPerson, putOff, selectInUse } from "./redraw.js";
import { SELECTION_HOLD_MS, textSelected } from "./text-selection.js";
import { isPluginArea, pluginDialogHtml, viewPlugin } from "./plugins.js";
import { viewProblems } from "./problems.js";
import { viewRecording } from "./recording.js";
import { viewSettings } from "./settings.js";
import { viewSites } from "./sites.js";
import { viewSearch } from "./site-search.js";
import { viewWatch } from "./watch.js";
import { viewWorkspace } from "./workspace.js";
import { activityHtml, newActivity, nowHtml, updateLines } from "./activity.js";
import { messagesHtml, newMessages } from "./messages.js";
import { measureCharts } from "./chart.js";
import { contextMenuHtml, placeContextMenu } from "./context-menu.js";
import { placeMenus } from "./menus.js";
import { fitViews } from "./view-fit.js";
import { followRoute } from "./adapter-route.js";
import { nextbarHtml, outageHtml, searchDialog, sideHtml, statusHtml } from "./shell.js";

/** The areas in the order of their keys 1 to 6; the sites are reached from the top of the sidebar,
 * the help from its foot and with the key ?. */
export const AREAS = ["workspace", "problems", "watch", "recording", "log", "settings", "sites", "help"];
/** Addresses of the pages the workspace replaced, so that old links and bookmarks still lead there. */
const FORMER_AREAS = ["overview", "devices", "points"];

/** The area an address in the browser means. */
export function areaOfHash(hash) {
  const area = hash.replace("#/", "");
  if (FORMER_AREAS.includes(area)) return "workspace";
  if (isPluginArea(area)) return area;
  return AREAS.includes(area) ? area : "workspace";
}


export const state = {
  area: "workspace",
  adapters: [],
  adapter: null,
  /** Search settings from the "Change" form in the sidebar. */
  settings: { bbmd: "", port: "47808", locate: "", locateNetwork: "", locateMac: "", locateId: "", idFrom: "", idTo: "", subnet: "", timeout: "", retries: "", network: "", address: "", listsInSearch: false },
  /** How the search reaches devices: "ip", "mstp" over a serial port (docs/concept-mstp.md), or "sc" through a hub (docs/concept-sc.md). */
  link: "ip",
  /** The adapter that reaches the BBMD or plant subnet `to`, as last answered (adapter-route.js). */
  route: { to: "", answer: null },
  /** The adapter and its route as the last search started with them, so that a notice after it does not follow later changes (adapter-route.js). */
  searched: null,
  /** Whether this bacnetio can use MS/TP at all (not on Android), from /api/info. */
  mstpAvailable: false,
  /** MS/TP: the serial ports (null until asked), the chosen one and speed ("" = find out), and what listening heard. */
  mstp: { ports: null, port: "", baud: "", listening: false, heard: null, heardOn: "", error: null, station: "", maxMaster: "", trunk: null, leaving: false },
  /** Whether AI access exists in this bacnetio (not on Android), from /api/info; on until told otherwise, as desktops have it. */
  aiAvailable: true,
  /** Whether this is the Android app, from /api/info: it has no keyboard shortcuts to show. */
  android: false,
  /** Whether this bacnetio has BACnet/SC at all, from /api/info. */
  scAvailable: false,
  /** BACnet/SC: the hub typed, the certificate lines as the server checked them, passwords typed for a waiting file. */
  sc: { hub: "", failoverHub: "", view: null, passwords: {}, rememberKey: false, leaving: false },
  /** Which menu is open: "network", "locate" or "export". */
  menu: null,
  /** Which folds of the search settings the user opened or closed by hand, by name (search-folds.js); reset when the dialog closes. */
  /** Whether the search settings show their explanations; set from this browser at start (app.js). */
  explanations: false,
  searchFolds: {},
  /** The folds of the settings page opened or closed by hand (settings-layout.js), the group in view and when a jump to a group began. */
  settingsFolds: {},
  settingsGroup: "look",
  settingsJumpedAt: 0,
  scan: { state: "idle" },
  /** On a narrow screen: the site, adapter and site search are unfolded; null while the user has not chosen (open before the first search). */
  headOpen: null,
  deviceFilter: "",
  /** The filters of the device list's panel (device-filter.js), kept in the page only: not in the site and not in the browser. */
  filters: noFilters(),
  /** *Only the result of the last search* (\"found\") or *All devices* (\"all\"); a site opened or a page loaded starts on all. */
  lastView: "all",
  /** The devices the server answered for the filters, `{ key, ids, total, withoutPoints }`, or null with no filter set; the key that is being asked. */
  shown: null,
  shownAsking: null,
  /** The filters the server refused, with its words: `{ key, message }`. */
  shownFailed: null,
  /** With devices hidden, the export and *Read object lists* take only the shown ones; the tick in the menu turns it off. */
  exportShown: true,
  /** How the lists are sorted: { key, descending }, or null for the device's own order. */
  deviceSort: null,
  pointSort: null,
  problemSort: null,
  watchSort: null,
  /** Search, view and device of the site problems and the watch list (table-filter.js). */
  problemFilter: { text: "", view: "all", device: null },
  watchFilter: { text: "", view: "all", device: null },
  /** Points set to be asked each time instead of following COV, by "device:type:instance". */
  liveModes: {},
  /** The rows on screen update by themselves. */
  liveList: false,
  /** The export menu of the points page: the files with the priorities of the writable objects. */
  exportPriorities: false,
  /** When each device's points were last read here. */
  readAt: {},
  /** All groups open or closed by choice; groups clicked since stand apart. */
  groupsDefault: null,
  /** The flat point list shows all its rows, however many. */
  allRows: false,
  /** Chosen row in the device list, and what is known about it beyond the scan. */
  selectedDevice: null,
  deviceFacts: null,
  /** The chosen device's active alarms: null while read, a list, or { error }. */
  deviceAlarms: null,
  /** All active alarms of the device in its details, not only the first. */
  alarmsAll: false,
  /** The BBMD tables read for a device, by device ID, and the device being read right now. */
  bbmd: {},
  bbmdReading: null,
  /** The search over the whole site, from the sidebar; while it holds text, it is the page. */
  siteSearch: "",
  /** Points of the devices read, by device ID, for the problems and the search. */
  sitePoints: {},
  /** Alarm messages devices sent by themselves. */
  events: [],
  /** Whether bacnetio answers, and what the last answer said had changed outside the page (outside.js). */
  outside: newOutside(),
  /** The point list groups by "plant" part or by object "type" (View ▾ → Group the list by). */
  groupBy: "plant",
  /** Devices whose plant parts the tree shows without their being open. */
  treeOpen: {},
  /** The id of the tree row last focused: where Tab enters the tree. */
  treeCurrent: null,
  /** The node of the open device the table shows: "part:…", "kind:…", "view:…", or null for all. */
  node: null,
  /** The plant view a device carries itself (Structured View objects), by device ID. */
  structure: {},
  /** Sites kept in the data folder, the one whose removal is being asked about, and the one being
   * renamed with the name typed for it. */
  sites: [],
  deletingSite: null,
  renamingSite: null,
  siteTitle: "",
  /** The points chosen in the list (keys), where a Shift range starts, and the row the keys move from (selection-actions.js). */
  selected: [],
  anchor: null,
  cursor: null,
  /** The devices chosen in the device list, and where a Shift range starts; `selectedDevice` is the one shown in the details. */
  chosenDevices: [],
  deviceAnchor: null,
  /** Whether the list shows a box on each row, for choosing without Ctrl and Shift (a phone). */
  selecting: false,
  /** The open context menu: `{ x, y, items, from }`, or null (context-menu.js). */
  contextMenu: null,
  /** One property changed at the points chosen: `{ kind, value, priority, phase, results }`. */
  changeMany: null,
  /** The open device compared with another: `{ other, view, reading }`, or null (compare.js). */
  compare: null,
  /** The grouping pattern being typed above the point list, or null (grouping-panel.js). */
  groupingEdit: null,
  /** The timeout and retries of a device being typed in its details, `{ device, timeout, retries }`, or null (waiting.js). */
  timingEdit: null,
  /** One ReadProperty by hand being typed in a device's details, with its last answer, or null (single-read.js). */
  singleRead: null,
  /** The scan of one device's object list followed in its details, `{ device, view }`, and the pause typed for it (list-scan.js). */
  listScan: null,
  listPause: "0",
  /** The run over the object lists of many devices, as the server tells it, or null (list-scan.js). */
  listRun: null,
  /** The priority that wins on each object of the open device, once asked for. */
  winners: {},
  /** Whether the priorities of the open device were read: a point without an entry then has none held. */
  winnersRead: false,
  readingWinners: false,
  /** The property being changed in the technical details, and what is typed for it. */
  editProperty: null,
  editValue: "",
  /** Properties whose value changed while the technical details were open. */
  changedProperties: {},
  /** Points to keep an eye on across devices: { device, type, instance, name, value, status }. */
  watch: [],
  /** The device whose points are open. */
  device: null,
  points: null,
  pointNotes: [],
  /** The notes above the device list are hidden in the status bar; which ones show their technical text. */
  notesHidden: false,
  noteDetails: [],
  /** Why the server refused the last search (the list stays as it was), or null. */
  searchRefused: null,
  reading: false,
  /** The last reading of the open device failed: its points may be incomplete, and opening it reads again. */
  readFailed: false,
  /** The background reading's state while it runs: phase, counts. */
  readProgress: null,
  /** The chosen device's request log is shown, and its entries. */
  requestLog: false,
  requests: [],
  filter: "",
  /** "all", "faults", "overridden", "alarm", "outOfService", "held" or "changed". */
  pointView: "all",
  /** The object types chosen, as numbers; none chosen shows all. */
  pointTypes: [],
  /** Groups the user opened or closed, by key; others follow the default. */
  groupsOpen: {},
  /** The open device against its saved reference. */
  reference: null,
  /** Object names by "device:type:instance", to name held values. */
  objectNames: {},
  objectUnits: {},
  /** Chosen point and its details read from the device. */
  selectedPoint: null,
  object: null,
  objectError: null,
  /** The column shows the open device's own data instead of a point. */
  deviceData: false,
  /** The details are shown over the list (phone). */
  detailOpen: false,
  /** The user closed the point's details beside the list (from 1200 px); a click on a point opens them again. Remembered in the browser. */
  detailShut: false,
  writeUnlocked: false,
  // the device being read now, and whether someone asked to stop
  readingDevice: null,
  stopping: false,
  /** What is typed or chosen for the next write, so that a redraw does not take it away. */
  newValue: null,
  writePriority: 8,
  /** A write or release that would not act, waiting for "anyway". */
  confirm: null,
  /** The device's commands are shown in its details. */
  commandsOpen: false,
  /** What is typed for a command to the device; the password is never kept beyond it. */
  commandPassword: "",
  commandMinutes: "",
  /** What is typed for the device's new ID. */
  newInstance: "",
  newName: "",
  /** The question before leaving the site with values held. */
  leaving: false,
  asking: false,
  technical: false,
  properties: null,
  /** The properties in plain words or by their BACnet names (properties.js). */
  propertyNames: "plain",
  /** The details list all 16 priorities, not only the set ones; remembered in the browser. */
  priorityGrid: false,
  propertyFilter: "",
  /** The properties outside the sections are shown. */
  propertiesOther: false,
  liveSource: null,
  trend: null,
  /** The chosen Event Log's records, or `{ error }`. */
  eventLog: null,
  /** A File object is being read to save it. */
  savingFile: false,
  /** A schedule's week or a calendar's dates: null while read, or { error }. */
  times: null,
  /** The day of the schedule being changed, 0 is Monday, and what is typed for it. */
  editDay: null,
  editDayText: "",
  /** Answers to the question who has an object of a name; null before it was asked. */
  whoHas: null,
  held: [],
  log: [],
  recording: null,
  /** The values of earlier recordings kept over a restart, as GET /api/recording/earlier gives them (recording-earlier.js), and the id of the one being asked about. */
  earlier: [],
  earlierAsking: null,
  /** *Clear values* asked the question and waits for the answer (recording.js). */
  clearAsking: false,
  /** The activity drawer: the lines of the server's traffic, its filters and height (activity.js). */
  activity: newActivity(),
  /** What bacnetio tells the person: its lines and which are seen (messages.js). */
  messages: newMessages(),
  /** The capture for Wireshark: `{ running, frames, overflowed }` (capture.js). */
  capture: null,
  /** AI access: `{ on, may_propose, reading, calls, proposals, connect }` as GET /api/ai-access gives it (ai-access.js). */
  ai: null,
  /** The id of the AI's proposal shown in the write dialog of its point (docs/concept-ai-write.md). */
  proposal: null,
  recordInterval: 10,
  /** How the recording is looked at: "compare" or "cards"; the last minutes, or a span drawn with the pointer. */
  recView: "compare",
  recWindow: null,
  recZoom: null,
  /** The colour of each recorded point, kept for as long as the page is open. */
  recColors: {},
  version: null,
  /** The open device's points shown as a page to print (print.js). */
  printing: false,
  /** What the last look for a new version found (update.js). */
  update: null,
  /** The technical text of a failed check for a new version, shown on request. */
  updateDetails: false,
  /** The pointer is on a chart; a redraw would drop the crosshair. */
  onChart: false,
  /** Installed plugins (plugins.js), the marks each one set, and the questions asked about them. */
  plugins: [],
  marks: {},
  /** Names plugins give the 16 priorities, by plugin. */
  priorityNames: {},
  pluginReplacing: null,
  pluginRemoving: null,
  /** The guide open in the help (help.js). */
  helpGuide: "find",
  error: null,
};

const VIEWS = { workspace: viewWorkspace, problems: viewProblems, watch: viewWatch, recording: viewRecording, log: viewLog, settings: viewSettings, sites: viewSites, help: viewHelp };

/** What the page is about: what a button that writes or deletes would act on (focus.js). */
function subject() {
  const { area, device, selectedDevice, chosenDevices, selectedPoint, selected, deviceData, object, proposal, asking, confirm, editProperty, editDay, deletingSite } = state;
  return JSON.stringify([area, device?.instance, selectedDevice, chosenDevices, selectedPoint, selected, deviceData,
    object?.type, object?.instance, proposal, asking, confirm, editProperty, editDay, deletingSite]);
}

/** The subject of the page as it was last drawn; the state may have moved on since. */
let drawnSubject = subject();

/** Scroll positions and the focus survive a redraw: the working context stays. */
function remember() {
  const scroll = [...document.querySelectorAll("[data-keep]")].map((element) => [element.dataset.keep, element.scrollTop]);
  return { scroll, focus: rememberFocus(drawnSubject) };
}

function restore({ scroll, focus }) {
  for (const [key, top] of scroll) {
    const element = document.querySelector(`[data-keep="${key}"]`);
    if (element) element.scrollTop = top;
  }
  restoreFocus(focus, subject());
}

/** The drawer, redrawn whole: it keeps its scroll position and focus like the rest of the page. */
export function renderActivity() {
  if (putOff("activity", renderActivity)) return;
  const kept = remember();
  const host = document.getElementById("activity");
  host.hidden = !state.activity.open;
  host.setAttribute("aria-label", t("act.title"));
  host.innerHTML = state.activity.view === "messages" ? messagesHtml(state) : activityHtml(state);
  restore(kept);
}

/** The status bar alone, for what changes while the page stands still. */
export function renderStatus() {
  document.getElementById("status").innerHTML = statusHtml(state);
}

/** The notice above the page while bacnetio does not answer. */
export function renderOutage() {
  const host = document.getElementById("outage");
  host.hidden = !state.outside.ended;
  host.innerHTML = outageHtml(state);
}

/** What the poll changes: the head's facts and, unless it stands still, the lines. */
export function renderActivityLive(withLines) {
  // new lines move the others: they wait like a redraw of the page
  if (putOff(withLines ? "activity-lines" : "activity-now", () => renderActivityLive(withLines))) return;
  const now = document.getElementById("activity-now");
  if (!now) return;
  now.innerHTML = nowHtml(state.activity);
  if (!withLines) return;
  const kept = remember();
  updateLines(document.getElementById("activity-lines"), state.activity);
  restore(kept);
}

export function render() {
  if (putOff("page", render)) return;
  if (!fromPerson() && (outsideLoads ? heldBack() : textSelected())) {
    drawWanted = true;
    // marked text is held for a while only
    clearTimeout(holdTimer);
    holdTimer = setTimeout(renderIfWanted, SELECTION_HOLD_MS + 50);
    return;
  }
  drawWanted = false;
  if (state.menu !== "network") state.searchFolds = {};
  const kept = remember();
  const view = state.siteSearch.trim() ? viewSearch(state) : (isPluginArea(state.area) ? viewPlugin : VIEWS[state.area])(state);
  document.getElementById("side").innerHTML = sideHtml(state);
  document.getElementById("nextbar").innerHTML = nextbarHtml(view);
  document.getElementById("work").innerHTML = view.html;
  document.body.classList.toggle("printing", Boolean(view.printing));
  document.getElementById("status").innerHTML = statusHtml(state);
  renderOutage();
  renderActivity();
  document.getElementById("dialog").innerHTML = searchDialog(state) + leaveHtml(state) + pluginDialogHtml(state) + contextMenuHtml(state);
  document.title = `${view.title} · BACnetIO`;
  syncFrames(state);
  placeMenus();
  placeContextMenu();
  // before the focus returns: it may have been on the select field, shown only once fitted
  fitViews();
  restore(kept);
  drawnSubject = subject();
  keepShownCurrent(state, render);
  followRoute(state, render);
  // a chart drawn at a guessed width is drawn again at its own, once
  if (measureCharts()) render();
}

let drawWanted = false;
let holdTimer;
let outsideLoads = 0;

/** A select field in use, the pointer on a chart or text marked: a redraw would fold the field, drop the crosshair or the marking. */
const heldBack = () => selectInUse() || state.onChart || textSelected();

/**
 * A redraw caused from outside the page: it waits while a select field is in use or the pointer is
 * on a chart, and `renderIfWanted` draws it once that is over.
 */
export function renderWhenSafe() {
  drawWanted = heldBack();
  if (!drawWanted) render();
}

export function renderIfWanted() {
  if (drawWanted) renderWhenSafe();
}

/**
 * Runs a load started from outside the page. The loaders draw as they like; here every redraw of
 * them waits like `renderWhenSafe`, so that all of them are guarded by this one place.
 */
export async function loadFromOutside(load) {
  outsideLoads += 1;
  try {
    await load();
  } finally {
    outsideLoads -= 1;
    if (!outsideLoads) renderIfWanted();
  }
}

export function go(area) {
  // the page opens at its top, so the list of groups starts at the first one
  if (area !== state.area) state.settingsGroup = "look";
  state.area = area;
  state.menu = null;
  state.printing = false;
  state.error = null;
  state.detailOpen = false;
  state.siteSearch = "";
  if (location.hash !== `#/${area}`) history.replaceState(null, "", `#/${area}`);
  render();
  if (area === "log") api.log().then((log) => { state.log = log; render(); }, (error) => toast(error.message, true));
}

let toastTimer;
export function toast(text, error = false, milliseconds = 3500) {
  const element = document.getElementById("toast");
  element.textContent = text;
  element.classList.toggle("error", error);
  element.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { element.hidden = true; }, milliseconds);
}

export async function refreshHeld() {
  state.held = await api.held();
}

/**
 * What was read about the devices themselves and kept by device ID: after a new search or another
 * site the same ID can be another device, so it must be read again.
 */
export function forgetDeviceReads() {
  state.structure = {};
  state.bbmd = {};
}
