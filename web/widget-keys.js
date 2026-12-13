// Keys of what takes the focus without being a <button>: the navigation tree (the WAI-ARIA tree
// pattern, one focus stop) and the priority slots. The mouse does not leave the focus on them, so
// that after a click the keys belong to the list as before.

import { state } from "./store.js";

const ROW = ".tree [role=treeitem]";
const SLOT = ".slot[role=button]";
/** Keys of the list and the areas, which do nothing while the tree has the focus. */
const LIST_KEYS = /^([1-6/ft]|T|PageUp|PageDown)$/;

document.addEventListener("focusin", (event) => {
  if (!event.target.matches?.(ROW)) return;
  state.treeCurrent = event.target.id;
  for (const row of document.querySelectorAll(ROW)) row.tabIndex = row === event.target ? 0 : -1;
});

document.addEventListener("mouseup", () => {
  if (document.activeElement?.matches?.(`${ROW}, ${SLOT}`)) document.activeElement.blur();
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
  moves[event.key]();
  return true;
}

/** Whether the focused tree row or priority slot took the key, so that it does nothing else. */
export function widgetKey(event) {
  const target = event.target;
  if (target.matches?.(ROW)) return treeKey(event, target);
  if (!target.matches?.(SLOT) || (event.key !== "Enter" && event.key !== " ")) return false;
  event.preventDefault();
  target.click();
  return true;
}
