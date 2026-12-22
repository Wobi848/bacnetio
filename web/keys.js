// The keyboard: Escape closes or clears the choice, arrows move through lists and menus (with Shift
// they stretch the choice), digits choose the areas, F5, F2, Ctrl+A and Ctrl+C work the rows.

import { actions } from "./actions.js";
import { toggleActivity } from "./activity-actions.js";
import { changeChosen } from "./change-many-actions.js";
import { closeContextMenu, openContextMenuFromKeyboard } from "./context-actions.js";
import { find, locate } from "./device-actions.js";
import { chooseAllRows, clearChoice, copyRows, moveChoice } from "./selection-actions.js";
import { WRITES_OR_DELETES } from "./focus.js";
import { AREAS, render, state } from "./store.js";
import { showDetails } from "./object-actions.js";
import { closeMenu, closeTopmost, enter, openFound, openPrint, showDevice, showSite } from "./navigation.js";
import { FIELDS } from "./fields.js";
import { errorText } from "./i18n.js";
import { printPage } from "./print.js";
import { inWidget, widgetKey } from "./widget-keys.js";

const PAGE_ROWS = 10;
const MOVE_KEYS = { ArrowDown: 1, ArrowUp: -1, PageDown: PAGE_ROWS, PageUp: -PAGE_ROWS, Home: -Infinity, End: Infinity };

const typing = () => document.activeElement?.matches?.("input, select, textarea");
/** Whether the keys belong to the list: nothing else, such as a button, has the focus. */
const inList = () => document.activeElement === document.body || document.activeElement?.matches?.(".rows");

/** An error of the server in the page's language, for the app's own messages. */
window.bacnetioErrorText = errorText;

/**
 * The Android back key: one step back, from the details to the device to the device list to the
 * workspace. When there is no step left, the app asks whether to leave and warns of held values.
 */
window.bacnetioBack = () => {
  // a context menu (long press) goes first; Esc keeps its meaning in the drawer's fields, the back key does not
  if (state.contextMenu) closeContextMenu();
  else if (closeTopmost(undefined, true)) render();
  else if (state.area === "workspace" && state.device !== null) showSite();
  else if (state.area !== "workspace") enter("workspace");
  else return JSON.stringify({ stepped: false, held: state.held.length });
  return JSON.stringify({ stepped: true, held: state.held.length });
};

/** Up and down move through a list menu, as through the rows of a list. */
function moveInMenu(event) {
  const menu = event.target.closest(".menu[role=listbox], .menu[role=menu], .context-menu");
  if (!menu || (event.key !== "ArrowDown" && event.key !== "ArrowUp")) return false;
  // a disabled entry cannot take the focus: the arrows pass it by
  const items = [...menu.querySelectorAll("button:not(:disabled), a, input:not(:disabled)")];
  const at = items.indexOf(document.activeElement);
  const next = event.key === "ArrowDown" ? Math.min(at + 1, items.length - 1) : Math.max(at - 1, 0);
  items[next]?.focus();
  return true;
}

/** Tab stays inside an open dialog. */
function keepInDialog(event) {
  const box = document.querySelector(".modal-box");
  if (!box || event.key !== "Tab") return false;
  const fields = [...box.querySelectorAll("button, select, input, a[href]")].filter((field) => !field.disabled);
  const [first, last] = [fields[0], fields[fields.length - 1]];
  if (!box.contains(document.activeElement)) first?.focus();
  else if (event.shiftKey && document.activeElement === first) last.focus();
  else if (!event.shiftKey && document.activeElement === last) first.focus();
  else return false;
  return true;
}

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") {
    if (state.contextMenu) closeContextMenu();
    else if (state.menu) closeMenu();
    // the choice of rows goes before the details, which stay open beside the list on a desktop
    else if (closeTopmost(() => !typing() && clearChoice())) render();
    return;
  }
  if (state.contextMenu) {
    if (moveInMenu(event)) event.preventDefault();
    else if (event.key === "Tab") closeContextMenu();
    return;
  }
  // a row that opens a device (a search result, a problem, a watched point) is a button for the keyboard
  if ((event.key === "Enter" || event.key === " ") && event.target.matches?.(".row[data-open-device]")) {
    event.preventDefault();
    openFound(event.target);
    return;
  }
  // the focus stays over redraws (focus.js): a held Enter must not write or delete again and again
  if (event.key === "Enter" && event.repeat && event.target.closest(WRITES_OR_DELETES)) {
    event.preventDefault();
    return;
  }
  if (moveInMenu(event) || keepInDialog(event)) {
    event.preventDefault();
    return;
  }
  if (event.key === "Enter" && typing()) {
    if (event.target.id.startsWith("locate-")) locate();
    else if (FIELDS[event.target.id]) find();
    return;
  }
  // the browser would print the list with bacnetio around it: the print view is made for paper
  if ((event.ctrlKey || event.metaKey) && event.key === "p" && state.area === "workspace" && state.device && state.points && !state.printing) {
    event.preventDefault();
    openPrint();
    printPage();
    return;
  }
  // as in a desktop program: Ctrl+F goes to the search of the list on screen
  if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key === "f") {
    const field = document.getElementById("filter") ?? document.getElementById("device-filter");
    if (!field) return;
    event.preventDefault();
    field.focus();
    field.select();
    return;
  }
  // F5 reads the open device again, as the button does, instead of loading bacnetio anew
  if (event.key === "F5" && state.area === "workspace" && state.device) {
    event.preventDefault();
    if (!state.reading) actions.reload();
    return;
  }
  if ((event.key === "F10" && event.shiftKey) || event.key === "ContextMenu") {
    if (!typing() && openContextMenuFromKeyboard()) event.preventDefault();
    return;
  }
  // a tree row or a priority slot does not address the chosen points: Ctrl+A, Ctrl+C and F2 rest there
  if ((event.ctrlKey || event.metaKey) && !event.altKey && !typing()) {
    if (inWidget()) return;
    if (event.key === "a" && chooseAllRows()) event.preventDefault();
    // text the user marked in the details is copied as text; the rows only when none is marked
    if (event.key === "c" && state.area === "workspace" && !window.getSelection().toString()) {
      event.preventDefault();
      copyRows();
    }
    return;
  }
  if (typing() || event.ctrlKey || event.metaKey || event.altKey) return;
  if (event.key === "F2" && !inWidget() && state.area === "workspace" && state.device && state.selected.length) {
    event.preventDefault();
    changeChosen();
    return;
  }
  if (widgetKey(event)) return;
  // 1 to 6 lie side by side on the keyboard, 0 sits apart
  if (/^[1-6]$/.test(event.key)) { enter(AREAS[Number(event.key) - 1]); return; }
  if (event.key === "?") { enter("help"); return; }
  if (event.key.toLowerCase() === "t") { toggleActivity(); return; }
  if (event.key === "/") {
    event.preventDefault();
    document.getElementById("site-search")?.focus();
    return;
  }
  if (event.key === "f") {
    event.preventDefault();
    document.getElementById("filter")?.focus();
    return;
  }
  if (MOVE_KEYS[event.key] && !document.activeElement?.closest?.("#activity")) {
    event.preventDefault();
    moveChoice(MOVE_KEYS[event.key], event.shiftKey);
    return;
  }
  if (event.key === "Enter" && state.area === "workspace" && !state.device && state.selectedDevice !== null) showDevice(state.selectedDevice);
  // on a phone the details lie over the list: Enter brings them up
  else if (event.key === "Enter" && state.area === "workspace" && state.device && state.selectedPoint && inList()) {
    showDetails();
    render();
  }
});
