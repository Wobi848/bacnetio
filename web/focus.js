// The keyboard focus survives a redraw, which replaces the elements. One with an id is found by it;
// any other by what it is (tag, data-* attributes, address) and its place among those alike.

/** The parts of the shell that are drawn apart. */
const REGIONS = "#side, #nextbar, #work, #activity, #status, #dialog";

const likeness = (element) => JSON.stringify([element.tagName, element.getAttribute("href"), Object.entries(element.dataset).sort()]);
const alikeIn = (region, like) => [...region.querySelectorAll("*")].filter((element) => likeness(element) === like);

/** Where the focused element is, to find it again after the redraw; null when there is none to keep. */
export function rememberFocus() {
  const active = document.activeElement;
  if (!active) return null;
  const kept = { start: active.selectionStart, end: active.selectionEnd };
  if (active.id) return { ...kept, id: active.id, fallback: active.dataset.fallback };
  // only what the keyboard focused: a click of the mouse leaves no focus behind
  const region = active.closest(REGIONS);
  if (!region || !active.matches(":focus-visible")) return null;
  const like = likeness(active);
  return { ...kept, region: region.id, like, at: alikeIn(region, like).indexOf(active) };
}

function find({ id, fallback, region, like, at }) {
  // a tree row that is gone (a type, once its device is open) hands the focus to its device
  if (id) return document.getElementById(id) ?? document.getElementById(fallback);
  return alikeIn(document.getElementById(region), like)[at];
}

export function restoreFocus(kept) {
  const element = kept && find(kept);
  if (!element) return;
  // a tree row or a slot scrolled out of view stays there: a redraw must not jump to it
  element.focus({ preventScroll: !kept.id || element.matches("[role=treeitem], .slot"), focusVisible: true });
  if (kept.start !== null && typeof element.setSelectionRange === "function") {
    try {
      element.setSelectionRange(kept.start, kept.end);
    } catch {
      // fields like number inputs have no caret to put back
    }
  }
}
