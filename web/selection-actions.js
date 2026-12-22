// Choosing rows as in a file manager, in the point list and the device list, and what acts on the
// choice: copy, watch, record. The logic of a choice is in selection.js.

import { api } from "./api.js";
import { copyText } from "./clipboard.js";
import { selectDevice } from "./device-actions.js";
import { shownDevices } from "./device-filter.js";
import { deviceRowsText } from "./devices.js";
import { DEVICE_TYPE, RECORDABLE, isRecorded, isWatched, pointKey } from "./format.js";
import { objectIdText } from "./grouping.js";
import { t } from "./i18n.js";
import { selectPoint, showDetails, unshutDetails } from "./object-actions.js";
import { groupPointKeys, rowsText, visiblePoints } from "./points.js";
import { recordingRequest } from "./recording-actions.js";
import { choose, modifiersOf, moveFrom } from "./selection.js";
import { render, state, toast } from "./store.js";
import { unwatchPoints, watchPoints } from "./watch-actions.js";

const rowKeys = (selector, name) => [...document.querySelectorAll(selector)].map((row) => row.dataset[name]);
const shownPointKeys = () => rowKeys(".rows[data-list=points] .row[data-point]", "point");
const shownDeviceKeys = () => rowKeys(".rows[data-list=devices] .row[data-device]", "device").map(Number);

export const devicePoints = () => (state.points ?? []).filter((point) => point.type !== DEVICE_TYPE);

/** The points chosen, in the order the list shows them; those in closed groups follow. */
export function chosenPoints() {
  const chosen = new Map(devicePoints().filter((point) => state.selected.includes(pointKey(point))).map((point) => [pointKey(point), point]));
  const shown = shownPointKeys().filter((key) => chosen.has(key));
  return [...new Set([...shown, ...chosen.keys()])].map((key) => chosen.get(key));
}

/** Makes these points the choice: one shows its details, several show how many are chosen. */
export function choosePoints(keys, anchor, cursor = anchor) {
  if (keys.length === 1 && !state.selecting) {
    selectPoint(keys[0]);
  } else {
    state.selected = keys;
    state.deviceData = false;
    state.selectedPoint = null;
    state.object = null;
    state.asking = false;
    state.confirm = null;
    // with the boxes on (a phone) the bar above the list works the choice; details would only cover the list
    state.detailOpen = keys.length > 1 && !state.selecting;
    render();
  }
  state.anchor = anchor;
  state.cursor = cursor;
}

/** A click on a point's row: Ctrl adds or takes away one, Shift chooses a range; with the boxes on, a click is a tick. */
export function clickPoint(key, event) {
  const keys = modifiersOf(event);
  if (state.selecting && !keys.range) keys.toggle = true;
  // a click opens the column the user had closed; the arrow keys do not
  unshutDetails();
  const next = choose({ shown: shownPointKeys(), chosen: state.selected, anchor: state.anchor }, key, keys);
  choosePoints(next.chosen, next.anchor, key);
}

export function togglePicked(key) {
  const next = choose({ shown: shownPointKeys(), chosen: state.selected, anchor: state.anchor }, key, { toggle: true });
  choosePoints(next.chosen, next.anchor, key);
}

/** Ctrl+A and *All in view*: every point the search, the view and the types let through. */
export function chooseAllShown() {
  const keys = visiblePoints(state).map(pointKey);
  choosePoints(keys, keys[0] ?? null, keys.at(-1) ?? null);
}

/** A group's box: all of its points shown, or none of them when all were chosen. */
export function pickGroup(groupKey) {
  const keys = groupPointKeys(state, groupKey);
  const all = keys.every((key) => state.selected.includes(key));
  const rest = state.selected.filter((key) => !keys.includes(key));
  choosePoints(all ? rest : [...new Set([...state.selected, ...keys])], keys[0] ?? null, keys.at(-1) ?? null);
}

/** Chooses a group's points, as a right-click on the group does. */
export function chooseGroup(groupKey) {
  const keys = groupPointKeys(state, groupKey);
  if (keys.length) choosePoints(keys, keys[0], keys.at(-1));
}

export const pickNone = () => (state.device ? choosePoints([], null, null) : chooseDevices([], null, null));

/** The boxes on each row, for choosing without Ctrl and Shift. */
export function toggleSelecting() {
  state.selecting = !state.selecting;
  state.menu = null;
  if (state.selecting) render();
  else pickNone();
}

/** *All in view* of the list on screen: every point or device the search and the filters let through. */
export function pickShown() {
  if (state.device) {
    chooseAllShown();
    return;
  }
  const keys = shownDeviceKeys();
  chooseDevices(keys, keys[0] ?? null, keys.at(-1) ?? null);
}

/** The device list: the devices chosen, and the one whose details are shown. */
export function chooseDevices(instances, anchor, cursor = anchor) {
  state.chosenDevices = instances;
  state.deviceAnchor = anchor;
  const shown = instances.includes(cursor) ? cursor : instances.at(-1) ?? null;
  if (shown === null) state.selectedDevice = null;
  else selectDevice(shown);
  render();
}

/** A click on a device's row: as for points, with the boxes on a click is a tick. */
export function clickDevice(instance, event) {
  const keys = modifiersOf(event);
  if (state.selecting && !keys.range) keys.toggle = true;
  const next = choose({ shown: shownDeviceKeys(), chosen: state.chosenDevices, anchor: state.deviceAnchor }, instance, keys);
  chooseDevices(next.chosen, next.anchor, instance);
}

/** A device's box. */
export function togglePickedDevice(instance) {
  const next = choose({ shown: shownDeviceKeys(), chosen: state.chosenDevices, anchor: state.deviceAnchor }, instance, { toggle: true });
  chooseDevices(next.chosen, next.anchor, instance);
}

/** Arrow, Page and Home/End keys: move the choice, or with Shift stretch it from where it began. */
export function moveChoice(step, extend) {
  const inPoints = Boolean(document.querySelector(".rows[data-list=points]"));
  const shown = inPoints ? shownPointKeys() : shownDeviceKeys();
  const next = moveFrom(shown, inPoints ? state.cursor : state.selectedDevice, step);
  if (next === null) return;
  document.querySelector(`.row[data-${inPoints ? "point" : "device"}="${CSS.escape(String(next))}"]`)?.scrollIntoView({ block: "nearest" });
  const current = inPoints ? { chosen: state.selected, anchor: state.anchor } : { chosen: state.chosenDevices, anchor: state.deviceAnchor };
  const result = choose({ shown, ...current }, next, { range: extend });
  if (inPoints) choosePoints(result.chosen, result.anchor, next);
  else chooseDevices(result.chosen, result.anchor, next);
}

/** Ctrl+A in the list on screen. */
export function chooseAllRows() {
  if (document.querySelector(".rows[data-list=points]")) {
    chooseAllShown();
    return true;
  }
  const keys = shownDeviceKeys();
  if (!keys.length) return false;
  chooseDevices(keys, keys[0], keys.at(-1));
  return true;
}

/** Esc: clears the choice of the list on screen; false when nothing is chosen. */
export function clearChoice() {
  if (state.area !== "workspace") return false;
  if (state.device) {
    if (!state.selected.length) return false;
    pickNone();
    return true;
  }
  if (state.selectedDevice === null) return false;
  chooseDevices([], null, null);
  return true;
}

/** The device's own data in the details, instead of a point. */
export function showDeviceData() {
  state.menu = null;
  state.selected = [];
  state.selectedPoint = null;
  state.object = null;
  showDetails();
  state.deviceData = true;
  render();
}

const chosenDevicesNow = () => shownDevices(state).filter((device) => state.chosenDevices.includes(device.instance));

/** Ctrl+C: the chosen rows as tab-separated lines, which a spreadsheet takes as cells. */
export function copyRows() {
  if (state.device) {
    const points = chosenPoints();
    if (points.length) copyText(rowsText(state, points), t("ctx.copiedRows", { n: points.length }));
    return;
  }
  const devices = chosenDevicesNow();
  if (devices.length) copyText(deviceRowsText(devices), t("ctx.copiedRows", { n: devices.length }));
}

/** The object identifiers of the chosen points, or the chosen devices, one per line. */
export function copyObjectIds() {
  const ids = state.device
    ? chosenPoints().map((point) => objectIdText(point.type, point.instance))
    : chosenDevicesNow().map((device) => objectIdText(DEVICE_TYPE, device.instance));
  if (ids.length) copyText(ids.join("\n"), t("ctx.copiedId"));
}

const chosenRecordable = () => chosenPoints().filter((point) => RECORDABLE.includes(point.type));

/** Watch all: on for all chosen, or off when all of them are on already. */
export function watchChosen() {
  const device = state.device.instance;
  const points = chosenRecordable();
  if (points.every((point) => isWatched(state, device, point))) {
    unwatchPoints(device, points);
    return;
  }
  watchPoints(device, points);
  toast(t("watch.added"));
}

/** Record all, the same way; the server takes one request after the other. */
export async function recordChosen() {
  const device = state.device.instance;
  const points = chosenRecordable();
  const on = !points.every((point) => isRecorded(state, device, point));
  for (const { type, instance } of points.filter((point) => isRecorded(state, device, point) !== on)) {
    await recordingRequest(() => (on ? api.recordAdd(device, type, instance) : api.recordRemove(device, type, instance)));
  }
  if (on) toast(t("rec.added"));
}
