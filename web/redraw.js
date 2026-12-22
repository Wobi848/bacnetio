// A redraw waits while the mouse button or a finger is down on the page. It replaces the pressed
// element, and the browser then sends the click elsewhere or not at all. What the user's own input
// draws (a click, a key, a choice, a drag) happens at once: it asked for it.

/** A button held, as in a drag, must not freeze live values for long. */
const LONGEST_HOLD_MS = 1000;
/** How long a release waits for its click; a drag has none. */
const CLICK_FOLLOWS_MS = 50;
/** A tap's click comes in a later task, well after the release when the page is busy. */
const TAP_FOLLOWS_MS = 300;
const USER_EVENTS = new Set(["pointerdown", "pointermove", "pointerup", "mousedown", "mouseup", "click", "dblclick", "contextmenu", "keydown", "keyup", "input", "change", "submit"]);

/** A select field the person touched this recently may still be open. */
const SELECT_IN_USE_MS = 4000;
const INPUT_EVENTS = ["pointerdown", "keydown", "input", "change"];

let held = false;
let lastInputAt = 0;
let timer;
/** The redraws put off, one per name. */
const waiting = new Map();

/**
 * Whether the redraw called `name` has to wait; if so, `draw` is called after the release. The
 * caller returns then, otherwise it draws, which also settles an earlier one that still waits.
 */
export function putOff(name, draw) {
  // window.event is the event being handled, undefined in timers and after a fetch
  if (held && !USER_EVENTS.has(window.event?.type)) {
    waiting.set(name, draw);
    return true;
  }
  waiting.delete(name);
  return false;
}

/** Whether a select field is open, or was used a moment ago (not every browser tells whether it is open). */
export function selectInUse() {
  const active = document.activeElement;
  if (!active?.matches?.("select")) return false;
  return (CSS.supports("selector(:open)") && active.matches(":open")) || Date.now() - lastInputAt < SELECT_IN_USE_MS;
}

/** Whether the event being handled is the person's own input. */
export const fromPerson = () => USER_EVENTS.has(window.event?.type);

function release() {
  clearTimeout(timer);
  held = false;
  const draws = [...waiting.values()];
  waiting.clear();
  for (const draw of draws) {
    try {
      draw();
    } catch (error) {
      // reported as any uncaught error, in a task of its own: the other redraws still happen
      setTimeout(() => { throw error; });
    }
  }
}

const primary = (event) => event.isPrimary && event.button === 0;

function releaseSoon(event) {
  if (!held || !event.isPrimary) return;
  clearTimeout(timer);
  timer = setTimeout(release, event.pointerType === "touch" ? TAP_FOLLOWS_MS : CLICK_FOLLOWS_MS);
}

// The click has arrived: nothing is held any more, so that what its handler draws later (after a
// request, on a new address) is drawn at once. What waits is drawn after the handler.
function clicked() {
  if (!held) return;
  clearTimeout(timer);
  held = false;
  timer = setTimeout(release);
}

/** Watches the pointer; once, when the page starts. */
export function installRedraw() {
  for (const type of INPUT_EVENTS) document.addEventListener(type, () => { lastInputAt = Date.now(); }, true);
  // in the capture phase: before any handler that draws or stops the event
  document.addEventListener("pointerdown", (event) => {
    if (!primary(event)) return;
    clearTimeout(timer);
    held = true;
    timer = setTimeout(release, LONGEST_HOLD_MS);
  }, true);
  document.addEventListener("pointerup", releaseSoon, true);
  document.addEventListener("pointercancel", releaseSoon, true);
  document.addEventListener("click", clicked, true);
  window.addEventListener("blur", release);
}
