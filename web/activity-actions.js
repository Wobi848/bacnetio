// The activity drawer: opening and closing it, polling the server while it is open, its filters,
// pause and clear, its height, and what a line does (open the device, copy itself; a call of the AI
// opens or folds its requests and copies them with it).

import { api } from "./api.js";
import { callOpen, callText, newActivity, lineText, takeTraffic } from "./activity.js";
import { copyText } from "./clipboard.js";
import { loadActivityLook, saveActivityLook } from "./memory.js";
import { t } from "./i18n.js";
import { showDevice } from "./navigation.js";
import { render, renderActivity, renderActivityLive, state } from "./store.js";

/** How often the server is asked while the drawer is open. */
const POLL_MS = 500;
/** The drawer keeps room for this much of the window above it, and is never lower than this. */
const MOST_OF_WINDOW = 0.8;
const LEAST_HEIGHT = 140;
const KEY_STEP = 16;
/** Below this width the drawer covers the screen, as the details do (layout.css). */
const phone = () => window.matchMedia("(max-width: 999px)").matches;

let polling = false;

const keep = () => saveActivityLook(state.activity);

function applyHeight() {
  const style = document.documentElement.style;
  if (state.activity.height) style.setProperty("--activity-height", `${state.activity.height}px`);
  else style.removeProperty("--activity-height");
}

/** Sets the drawer as this browser remembers it; once, when the page starts. It is drawn and asked with the first render of the page. */
export function startActivity() {
  state.activity = Object.assign(newActivity(), loadActivityLook());
  applyHeight();
}

/** Starts asking, if the page was left with the drawer open; called after the first render. */
export function resumeActivity() {
  if (state.activity.open) pollActivity();
}

export function openActivity() {
  const activity = state.activity;
  activity.open = true;
  // preset to the device open in the workspace
  activity.device = state.device ? String(state.device.instance) : "";
  keep();
  render();
  pollActivity();
}

/** Opens the drawer with only the AI's calls, of every device: *Show all in Activity* in the settings. */
export function showAiActivity() {
  openActivity();
  state.activity.onlyAi = true;
  state.activity.device = "";
  renderActivity();
}

export function closeActivity() {
  state.activity.open = false;
  keep();
}

export function toggleActivity() {
  if (state.activity.open) {
    closeActivity();
    render();
  } else {
    openActivity();
  }
}

/** One question to the server; asks again from the beginning when the server was started anew. */
async function fetchTraffic() {
  const activity = state.activity;
  const answer = await api.traffic(activity.next);
  if (takeTraffic(activity, answer)) return answer.entries.length > 0;
  takeTraffic(activity, await api.traffic(0));
  return true;
}

export async function pollActivity() {
  if (polling) return;
  polling = true;
  // out of view, nothing is asked; visibilitychange starts again
  while (state.activity.open && state.activity.view === "activity" && !document.hidden) {
    try {
      const changed = await fetchTraffic();
      renderActivityLive(changed && state.activity.frozen === null);
    } catch {
      // bacnetio was closed; the next round tries again
    }
    await new Promise((done) => setTimeout(done, POLL_MS));
  }
  polling = false;
}

document.addEventListener("visibilitychange", resumeActivity);

const newestFirst = () => [...state.activity.entries.values()].sort((a, b) => b.id - a.id);

function pause() {
  state.activity.frozen = state.activity.frozen ? null : newestFirst();
  renderActivity();
}

function clear() {
  const activity = state.activity;
  activity.clearedBefore = Math.max(activity.clearedBefore, ...activity.entries.keys());
  activity.entries = new Map();
  if (activity.frozen) activity.frozen = [];
  renderActivity();
}

function onlyProblems() {
  state.activity.onlyProblems = !state.activity.onlyProblems;
  renderActivity();
}

function onlyAi() {
  state.activity.onlyAi = !state.activity.onlyAi;
  renderActivity();
}

export const activityActions = {
  activity: () => toggleActivity(),
  "activity-close": () => { closeActivity(); render(); },
  "activity-pause": pause,
  "activity-clear": clear,
  "activity-problems": onlyProblems,
  "activity-ai": onlyAi,
};

/** An entry kept, also one whose call is folded. */
const lineOf = (id) => (state.activity.frozen ?? [...state.activity.entries.values()]).find((entry) => entry.id === Number(id));

/** Opens or folds the requests of a call of the AI. */
function toggleCall(id) {
  const call = lineOf(id);
  if (!call) return;
  state.activity.folds[call.id] = !callOpen(state.activity, call);
  renderActivity();
  document.getElementById(`act-line-${call.id}`)?.focus();
}

function openLineDevice(line) {
  if (!line.dataset.device) return;
  // on a phone the drawer covers the details the device opens in
  if (phone()) closeActivity();
  showDevice(Number(line.dataset.device));
}

async function copyLine(id) {
  const entry = lineOf(id);
  if (!entry) return;
  await copyText(entry.kind === "ai_call" ? callText(state.activity, entry) : lineText(entry), t("act.copied"));
}

/** The context menu of a line. */
export function activityLineItems(line) {
  const hasDevice = Boolean(line.dataset.device);
  const fold = line.dataset.call ? [{ label: t("act.fold"), hint: "Enter", run: () => toggleCall(line.dataset.call) }] : [];
  const copy = line.classList.contains("act-call") ? t("act.copyCall") : t("act.copyLine");
  return [
    ...fold,
    { label: t("act.openDevice"), disabled: () => !hasDevice, run: () => openLineDevice(line) },
    { label: copy, hint: "Ctrl+C", run: () => copyLine(line.dataset.line) },
  ];
}

// the whole status bar opens the drawer; its own buttons and chips do their own work
document.addEventListener("click", (event) => {
  const target = event.target;
  if (target.closest("#status") && !target.closest("button, a, [data-act], [data-area-go]")) {
    toggleActivity();
    return;
  }
  const line = target.closest(".act-line");
  if (line?.dataset.call) toggleCall(line.dataset.call);
  else if (line) openLineDevice(line);
  // on a phone the drawer covers the settings the link leads to
  if (target.closest("#activity [data-area-go]") && phone()) {
    closeActivity();
    render();
  }
});

document.addEventListener("change", (event) => {
  if (event.target.id !== "activity-device") return;
  state.activity.device = event.target.value;
  renderActivity();
});

// a line copies itself, and opens its device with Enter; the capture phase goes before the rows' Ctrl+C
document.addEventListener("keydown", (event) => {
  const line = document.activeElement?.closest?.(".act-line");
  if (!line) return;
  if (event.key === "Enter") {
    event.preventDefault();
    if (line.dataset.call) toggleCall(line.dataset.call);
    else openLineDevice(line);
  } else if ((event.ctrlKey || event.metaKey) && !event.altKey && event.key === "c" && !window.getSelection().toString()) {
    event.preventDefault();
    event.stopPropagation();
    copyLine(line.dataset.line);
  }
}, true);

/** Sets the height from the pointer, as far as the window allows. */
function dragTo(clientY) {
  const drawer = document.getElementById("activity");
  const height = drawer.getBoundingClientRect().bottom - clientY;
  setHeight(height);
}

function setHeight(height) {
  const most = window.innerHeight * MOST_OF_WINDOW;
  state.activity.height = Math.round(Math.max(LEAST_HEIGHT, Math.min(height, most)));
  applyHeight();
}

let dragging = false;
document.addEventListener("pointerdown", (event) => {
  const edge = event.target.closest?.(".act-resize");
  if (event.button !== 0 || !edge) return;
  event.preventDefault();
  dragging = true;
  // the edge keeps the pointer when it leaves the window or the drawer is drawn anew; without a
  // pointerup (the browser takes the pointer for a gesture: pointercancel) the drag still ends
  edge.setPointerCapture?.(event.pointerId);
  document.documentElement.classList.add("resizing");
});
document.addEventListener("pointermove", (event) => {
  if (dragging) dragTo(event.clientY);
});
function endDrag() {
  if (!dragging) return;
  dragging = false;
  document.documentElement.classList.remove("resizing");
  keep();
}
document.addEventListener("pointerup", endDrag);
document.addEventListener("pointercancel", endDrag);
document.addEventListener("dblclick", (event) => {
  if (!event.target.closest?.(".act-resize")) return;
  state.activity.height = null;
  applyHeight();
  keep();
});
document.addEventListener("keydown", (event) => {
  if (!event.target.closest?.(".act-resize") || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
  event.preventDefault();
  const current = document.getElementById("activity").getBoundingClientRect().height;
  setHeight(current + (event.key === "ArrowUp" ? KEY_STEP : -KEY_STEP));
  keep();
});
