// Keys of what takes the focus without being a <button>: the navigation tree (the WAI-ARIA tree
// pattern, one focus stop) and the priority slots. The mouse does not leave the focus on them, so
// that after a click the keys belong to the list as before.

import { state } from "./store.js";

const ROW = ".tree [role=treeitem]";
const SLOT = ".slot[role=button]";
/** Keys of the list and the areas, which do nothing while the tree has the focus. */
const LIST_KEYS = /^([1-6/ft]|T|PageUp|PageDown)$/;

/** The row or slot this very mouse press focused; only that focus is released again. */
let focusedByMouse = null;
let mouseDown = false;

// the focus a press gives comes in the same task, so the flag is not kept longer: a press whose release
// never arrives (the pointer let go outside the window) must not make later keyboard focus a mouse focus
document.addEventListener("mousedown", () => {
  mouseDown = true;
  setTimeout(() => { mouseDown = false; });
}, true);

document.addEventListener("focusin", (event) => {
  // a click on a heading or free space lands on the scrolling tree itself, which is no stop
  if (event.target.matches?.(".tree")) event.target.blur();
  if (mouseDown && event.target.matches?.(`${ROW}, ${SLOT}`)) focusedByMouse = event.target;
  if (!event.target.matches?.(ROW)) return;
  state.treeCurrent = event.target.id;
  for (const row of document.querySelectorAll(ROW)) row.tabIndex = row === event.target ? 0 : -1;
});

document.addEventListener("mouseup", () => {
  mouseDown = false;
  if (focusedByMouse && document.activeElement === focusedByMouse) focusedByMouse.blur();
  focusedByMouse = null;
}, true);

const level = (row) => Number(row.getAttribute("aria-level"));

/** Opens or closes a device as its arrow does. */
const toggle = (row) => row.querySelector("[data-act=tree-toggle]").click();

function openOrEnter(row, next) {
  if (row.getAttribute("aria-expanded") === "false") toggle(row);
  else if (next && level(next) > level(row)) next.focus();
}

function closeOrLeave(row, before) {
  if (row.getAttribute("aria-expanded") === "true") toggle(row);
  else before.findLast((other) => level(other) < level(row))?.focus();
}

function treeKey(event, row) {
  const rows = [...row.closest(".tree").querySelectorAll("[role=treeitem]")];
  const at = rows.indexOf(row);
  const moves = {
    ArrowUp: () => rows[at - 1]?.focus(),
    ArrowDown: () => rows[at + 1]?.focus(),
    Home: () => rows[0].focus(),
    End: () => rows.at(-1).focus(),
    ArrowRight: () => openOrEnter(row, rows[at + 1]),
    ArrowLeft: () => closeOrLeave(row, rows.slice(0, at)),
    Enter: () => row.click(),
    " ": () => row.click(),
  };
  if (!moves[event.key]) return LIST_KEYS.test(event.key);
  event.preventDefault();
  // a held key must not open again and again
  if (!event.repeat || !(event.key === "Enter" || event.key === " ")) moves[event.key]();
  return true;
}

/** Up, down, Home and End move between the slots; Enter and Space choose one. */
function slotKey(event, slot) {
  const slots = [...slot.closest(".slots").querySelectorAll(SLOT)];
  const at = slots.indexOf(slot);
  const moves = {
    ArrowUp: () => slots[at - 1]?.focus(),
    ArrowDown: () => slots[at + 1]?.focus(),
    Home: () => slots[0].focus(),
    End: () => slots.at(-1).focus(),
    Enter: () => slot.click(),
    " ": () => slot.click(),
  };
  if (!moves[event.key]) return LIST_KEYS.test(event.key);
  event.preventDefault();
  // a held key must not choose again and again
  if (!event.repeat || !(event.key === "Enter" || event.key === " ")) moves[event.key]();
  return true;
}

/** Whether a tree row or a priority slot has the focus: the list's keys on chosen points do not apply. */
export const inWidget = () => Boolean(document.activeElement?.matches?.(`${ROW}, ${SLOT}`));

/** Whether the focused tree row or priority slot took the key, so that it does nothing else. */
export function widgetKey(event) {
  const target = event.target;
  if (target.matches?.(ROW)) return treeKey(event, target);
  return target.matches?.(SLOT) ? slotKey(event, target) : false;
}
