// Whether a new version is out (docs/concept-update-check.md): asked at most once a day and only
// while the user lets it; the answer is kept in this browser until the next check.

import { api } from "./api.js";
import { UPDATE_CHOICE_KEY, updateCheckOn } from "./settings.js";
import { render, state } from "./store.js";

const RESULT_KEY = "bacnetio.update";
const DAY_MS = 24 * 60 * 60 * 1000;

/** The last answer also in memory: where the browser keeps nothing, the page must not ask again at every poll. */
let remembered = null;

function keep(key, value) {
  if (key === RESULT_KEY) remembered = value === null ? null : JSON.parse(value);
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // without storage the page asks again at the next start; the answer in memory holds till then
  }
}

function lastResult() {
  try {
    return JSON.parse(localStorage.getItem(RESULT_KEY)) ?? remembered;
  } catch {
    return remembered;
  }
}

/** Whether the kept answer is missing, from another version or a day old, and the user lets the page ask. */
export function updateCheckDue() {
  if (!updateCheckOn() || !state.version) return false;
  const kept = lastResult();
  return !kept || kept.current !== state.version || Date.now() - kept.at >= DAY_MS;
}

let asking = false;

/** Asks the server unless a check of the last day by this version is kept, or `now` is set by the user. */
export async function checkForUpdate(now = false) {
  if (!updateCheckOn()) return;
  const kept = lastResult();
  // after an update the kept answer is the old version's: it would offer the version now running
  if (!now && kept && kept.current === state.version && Date.now() - kept.at < DAY_MS) {
    state.update = kept;
    render();
    return;
  }
  if (asking) return;
  asking = true;
  state.update = { ...state.update, checking: true };
  render();
  try {
    const answer = await api.update();
    state.update = { at: Date.now(), current: state.version, newer: answer.newer, version: answer.latest?.version ?? null, url: answer.latest?.url ?? null };
  } catch (error) {
    state.update = { at: Date.now(), current: state.version, error: error.message };
  }
  asking = false;
  keep(RESULT_KEY, JSON.stringify(state.update));
  render();
}

export function setUpdateCheck(on) {
  keep(UPDATE_CHOICE_KEY, on ? null : "off");
  if (on) {
    checkForUpdate(true);
    return;
  }
  keep(RESULT_KEY, null);
  state.update = null;
  render();
}
