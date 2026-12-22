// What the context menu holds for each place it opens at, and what its entries do. Every entry is
// also reachable without the menu (a button, a key); the menu is a shortcut.

import { focusBack } from "./focus.js";
import { actions } from "./actions.js";
import { activityLineItems } from "./activity-actions.js";
import { changeChosen } from "./change-many-actions.js";
import { SEPARATOR } from "./context-menu.js";
import { copyText } from "./clipboard.js";
import { MOST_POINTS } from "./change-many.js";
import { DEVICE_TYPE, RECORDABLE, isRecorded, isWatched } from "./format.js";
import { objectIdText } from "./grouping.js";
import { t } from "./i18n.js";
import { showDevice } from "./navigation.js";
import { showDetails } from "./object-actions.js";
import { isWritable } from "./point-detail.js";
import { chooseGroup, chosenPoints, clickDevice, clickPoint, copyObjectIds, copyRows, recordChosen, showDeviceData, watchChosen } from "./selection-actions.js";
import { render, state } from "./store.js";

/**
 * Gives the focus back to where it was when the menu opened: a tree row, found again by its id as
 * the page redraws; otherwise (the menu was opened on the list) the list.
 */
function returnFocus(from) {
  const row = from ? document.getElementById(from) : null;
  focusBack(row ?? document.querySelector(".rows[data-list]"));
}

export function openContextMenu(x, y, items) {
  const focused = document.activeElement;
  const from = focused?.matches?.(".tree [role=treeitem]") ? focused.id : null;
  state.contextMenu = { x, y, items, from };
  render();
  document.querySelector(".context-menu button:not(:disabled)")?.focus();
}

export function closeContextMenu() {
  if (!state.contextMenu) return;
  const { from } = state.contextMenu;
  state.contextMenu = null;
  render();
  returnFocus(from);
}

export function runContextItem(index) {
  const item = state.contextMenu?.items[index];
  if (!item || item === SEPARATOR || item.disabled?.()) return;
  const { from } = state.contextMenu;
  state.contextMenu = null;
  // the focus goes back first, so that the redraw of the entry keeps it there
  returnFocus(from);
  item.run();
  render();
}

const readAgain = (instance) => showDevice(instance, true);

/** The chosen points: details, change, watch, record, read, copy. */
function pointItems() {
  const many = state.selected.length > 1;
  const recordable = () => chosenPoints().filter((point) => RECORDABLE.includes(point.type));
  const allOn = (isOn) => () => recordable().length > 0 && recordable().every((point) => isOn(state, state.device.instance, point));
  const canChange = () => (many ? state.selected.length <= MOST_POINTS : Boolean(state.object && isWritable(state.object)));
  return [
    ...(many ? [] : [{ label: t("ctx.open"), hint: "Enter", run: showDetails }]),
    { label: t(many ? "many.open" : "ctx.changeValue"), hint: "F2", disabled: () => !canChange(), run: changeChosen },
    SEPARATOR,
    { label: t("act.watch"), checked: allOn(isWatched), disabled: () => !recordable().length, run: watchChosen },
    { label: t("act.record"), checked: allOn(isRecorded), disabled: () => !recordable().length, run: recordChosen },
    SEPARATOR,
    { label: t("readAgain"), hint: "F5", disabled: () => state.reading, run: () => readAgain(state.device.instance) },
    { label: t("ctx.copyRows"), hint: "Ctrl+C", run: copyRows },
    { label: t("ctx.copyId"), run: copyObjectIds },
    SEPARATOR,
    { label: t("dev.details"), run: showDeviceData },
  ];
}

/** The chosen devices of the device list. */
function deviceItems() {
  const many = state.chosenDevices.length > 1;
  return [
    ...(many ? [] : [{ label: t("ctx.open"), hint: "Enter", run: () => showDevice(state.chosenDevices[0]) }]),
    { label: t("readAgain"), disabled: () => many, run: () => readAgain(state.chosenDevices[0]) },
    SEPARATOR,
    { label: t("ctx.copyRows"), hint: "Ctrl+C", run: copyRows },
    { label: t("ctx.copyId"), run: copyObjectIds },
    SEPARATOR,
    { label: t("dev.details"), run: showDeviceData },
  ];
}

/** A node of the navigation tree: a device, one of its plant parts or one of its types. */
function treeItems(node) {
  const { dataset } = node;
  const instance = Number(dataset.device);
  const open = { dataset: { ...dataset }, onlyOpen: true };
  return [
    { label: t("ctx.open"), run: () => actions[dataset.act](open) },
    { label: t("readAgain"), run: () => readAgain(instance) },
    SEPARATOR,
    { label: t("ctx.copyId"), run: () => copyText(objectIdText(DEVICE_TYPE, instance), t("ctx.copiedId")) },
    { label: t("dev.details"), run: async () => { if (state.device?.instance !== instance) await showDevice(instance); showDeviceData(); } },
  ];
}

const TREE_ACTS = ["tree-device", "tree-node", "tree-type"];

/** Opens the menu of what the right click is on; false where the browser's own menu stays. */
export function openContextMenuFor(event) {
  const target = event.target;
  if (target.closest("input, textarea, select, .context-menu")) return false;
  const point = target.closest(".row[data-point]");
  const group = target.closest(".row[data-group]");
  const device = target.closest(".row[data-device]");
  const node = target.closest(".node[data-act]");
  const line = target.closest(".act-line");
  if (line) {
    openContextMenu(event.clientX, event.clientY, activityLineItems(line));
  } else if (point) {
    if (!state.selected.includes(point.dataset.point)) clickPoint(point.dataset.point, {});
    openContextMenu(event.clientX, event.clientY, pointItems());
  } else if (group) {
    chooseGroup(group.dataset.group);
    openContextMenu(event.clientX, event.clientY, pointItems());
  } else if (device) {
    if (!state.chosenDevices.includes(Number(device.dataset.device))) clickDevice(Number(device.dataset.device), {});
    openContextMenu(event.clientX, event.clientY, deviceItems());
  } else if (node && TREE_ACTS.includes(node.dataset.act)) {
    openContextMenu(event.clientX, event.clientY, treeItems(node));
  } else {
    return false;
  }
  return true;
}

/** Shift+F10 and the menu key: the menu of the chosen row, below that row. */
export function openContextMenuFromKeyboard() {
  // on a tree row the menu of that row; on a priority slot there is none
  const focused = document.activeElement;
  if (focused?.matches?.(".tree [role=treeitem], .slot[role=button]")) {
    if (!TREE_ACTS.includes(focused.dataset.act)) return false;
    const box = focused.getBoundingClientRect();
    openContextMenu(box.left + 40, box.bottom, treeItems(focused));
    return true;
  }
  const inPoints = Boolean(document.querySelector(".rows[data-list=points]"));
  const key = inPoints ? state.cursor : state.selectedDevice;
  const row = document.querySelector(`.rows .row[data-${inPoints ? "point" : "device"}="${CSS.escape(String(key))}"]`);
  const chosen = inPoints ? state.selected.length : state.chosenDevices.length;
  if (!row || !chosen) return false;
  const box = row.getBoundingClientRect();
  openContextMenu(box.left + 40, box.bottom, inPoints ? pointItems() : deviceItems());
  return true;
}
