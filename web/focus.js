// The keyboard focus survives a redraw, which replaces the elements. One with an id is found by it;
// any other by what it is (tag, data-* attributes, address) and its place among those alike.

// A button that writes or deletes mostly does not say what it acts on: it gets the focus back only
// while the page is still about the same, so that Enter never writes to another point or device.

/** The buttons that write to the plant or delete for good. */
export const WRITES_OR_DELETES = ".to-plant, .removes";

/** The parts of the shell that are drawn apart. */
const REGIONS = "#side, #nextbar, #work, #activity, #status, #dialog";

const likeness = (element) => JSON.stringify([element.tagName, element.getAttribute("href"), Object.entries(element.dataset).sort()]);
const alikeIn = (region, like) => [...region.querySelectorAll("*")].filter((element) => likeness(element) === like);

/** How long a list that is not drawn yet may still take the focus of what the keyboard was on. */
const LIST_TAKES_FOCUS_MS = 5000;
let listTakesFocusUntil = 0;

/** Focuses a field only where a keyboard is at hand: on a touch screen the on-screen keyboard would cover the dialog. */
export function focusWithKeyboard(id) {
  if (matchMedia("(pointer: fine)").matches) document.getElementById(id)?.focus();
}

/**
 * Gives the focus back to what a menu was opened from. After a key it is the keyboard's focus, also
 * where the menu was opened with the mouse: Firefox would not count it as such by itself, and the
 * next redraw would drop it.
 */
export function focusBack(element) {
  element?.focus(window.event?.type === "keydown" ? { focusVisible: true } : undefined);
}

/**
 * Where the focused element is, to find it again after the redraw; null when there is none to keep.
 * `subject` is what the page about to be replaced was drawn about.
 */
export function rememberFocus(subject) {
  const active = document.activeElement;
  if (!active) return null;
  const kept = { subject, start: active.selectionStart, end: active.selectionEnd, keyboard: active.matches(":focus-visible") };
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

/** Gives the focus back after the redraw; `subject` is what the page is about now. */
export function restoreFocus(kept, subject) {
  const list = document.querySelector("#work .rows[data-list]");
  let element = kept ? find(kept) : null;
  // what the keyboard was on is gone (Find devices once the devices are listed, a device list once a
  // device is open): the focus goes to the list that takes its place, which may be drawn a little
  // later, not to the top of the page
  if (kept?.keyboard && !element) {
    element = list;
    listTakesFocusUntil = list ? 0 : Date.now() + LIST_TAKES_FOCUS_MS;
  } else if (!kept && list && Date.now() < listTakesFocusUntil) {
    element = list;
    listTakesFocusUntil = 0;
  } else if (kept) {
    listTakesFocusUntil = 0;
  }
  if (!element || (kept && element.matches(WRITES_OR_DELETES) && kept.subject !== subject)) return;
  // a tree row or a slot scrolled out of view stays there: a redraw must not jump to it
  element.focus({ preventScroll: !kept?.id || element.matches("[role=treeitem], .slot"), focusVisible: true });
  if (kept?.start !== null && kept?.start !== undefined && typeof element.setSelectionRange === "function") {
    try {
      element.setSelectionRange(kept.start, kept.end);
    } catch {
      // fields like number inputs have no caret to put back
    }
  }
}
