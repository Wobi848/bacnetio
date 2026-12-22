// A redraw replaces the page's elements, and with them the text the user has just marked with the
// mouse to copy it. While marked text stands, a redraw nobody asked for (a poll, a live value) waits;
// the person's own next press or key other than to copy ends the wait, and so does a quarter of a minute, so that a
// selection left behind never keeps the page from showing what the plant does.

const HOLD_MS = 15000;
let heldUntil = 0;

/** Whether text outside a field is marked, and was a moment ago. */
export function textSelected() {
  if (Date.now() >= heldUntil) return false;
  const selection = window.getSelection();
  return Boolean(selection) && !selection.isCollapsed && !document.activeElement?.matches?.("input, textarea");
}

/** How long a redraw may wait for marked text, in milliseconds. */
export const SELECTION_HOLD_MS = HOLD_MS;

/** The presses on the way to copying: Ctrl or Cmd (and what is pressed with it), Shift, the right button. */
const isCopying = (event) => (event.type === "pointerdown" ? event.button !== 0 : event.ctrlKey || event.metaKey || event.key === "Shift");

/** Watches the selection; once, when the page starts. `onEnd` draws what waited, once no text is marked. */
export function installTextSelection(onEnd) {
  document.addEventListener("selectionchange", () => {
    heldUntil = Date.now() + HOLD_MS;
    if (!textSelected()) onEnd();
  });
  // before the handlers of the press: what they draw is asked for
  for (const type of ["pointerdown", "keydown"]) {
    document.addEventListener(type, (event) => { if (!isCopying(event)) heldUntil = 0; }, true);
  }
}
