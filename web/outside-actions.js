// The page follows what changes outside it: it loads again what the answers of the messages poll say
// changed, and everything when bacnetio was started anew. No poll of its own: messages-actions.js
// hands over each answer.

import { loadAdapters } from "./adapter-actions.js";
import { api } from "./api.js";
import { loadAiAccess } from "./ai-access-actions.js";
import { loadCapture } from "./capture-actions.js";
import { pollScan, refreshConnected } from "./device-actions.js";
import { loadTrunk } from "./mstp-actions.js";
import { showDevice } from "./navigation.js";
import { takeRecording } from "./recording-actions.js";
import { loadSc } from "./sc-actions.js";
import { fetchSites, loadSitePoints } from "./site-actions.js";
import { forgetChanges } from "./outside.js";
import { go, refreshHeld, render, state, toast } from "./store.js";
import { checkForUpdate } from "./update.js";

/** Replaces `state[key]` and says whether it differed: the page is drawn only on a real change. */
function take(key, value) {
  if (JSON.stringify(state[key]) === JSON.stringify(value)) return false;
  state[key] = value;
  return true;
}

async function loadEvents() {
  if (take("events", await api.events())) render();
}

/** The held values are what the write log says is not released; they change with it. */
async function loadHeldAndLog() {
  const [held, log] = await Promise.all([api.held(), api.log()]);
  const changed = [take("held", held), take("log", log)];
  if (changed.some(Boolean)) render();
}

async function loadSites() {
  if (take("sites", await fetchSites())) render();
}

async function loadRecording() {
  takeRecording(await api.recording());
}

const LOADERS = { events: loadEvents, log: loadHeldAndLog, held: loadHeldAndLog, recording: loadRecording, sites: loadSites };

/** Loads what the parts named by the answer's `changes` show, each once. */
async function reload(parts) {
  const loaders = new Set(parts.map((part) => LOADERS[part]).filter(Boolean));
  await Promise.all([...loaders].map((load) => load()));
}

let loadingAnew = false;

/**
 * bacnetio was started again: everything the page holds of the old process is the old one's. Loads
 * it anew and keeps the area, the open device where the new one still knows it, the filters and
 * what is typed (they are not part of what is loaded).
 */
async function loadAnew() {
  if (loadingAnew) return;
  loadingAnew = true;
  try {
    const keepArea = state.area;
    const open = state.device?.instance;
    const info = await api.info();
    state.version = info.version;
    state.mstpAvailable = Boolean(info.mstp);
    state.scAvailable = Boolean(info.sc);
    await loadAdapters();
    state.scan = await api.scan();
    if (state.scan.state === "running") pollScan();
    if (open !== undefined && state.scan.devices?.some((device) => device.instance === open)) {
      // the points the new process remembers; a reading would ask the plant for what the page has
      state.points = null;
      await showDevice(open);
      if (keepArea !== "workspace") go(keepArea);
    } else if (open !== undefined) {
      Object.assign(state, { device: null, points: null, selectedDevice: null, object: null, selectedPoint: null });
    }
    await Promise.all([
      loadSitePoints(),
      refreshHeld(),
      api.log().then((log) => { state.log = log; }),
      api.recording().then((recording) => { state.recording = recording; }),
      fetchSites().then((sites) => { state.sites = sites; }),
      state.mstpAvailable ? loadTrunk() : null,
      state.scAvailable ? loadSc() : null,
      refreshConnected(),
      loadCapture(),
      loadAiAccess(),
    ]);
    forgetChanges(state.outside);
    render();
    checkForUpdate();
  } catch (error) {
    toast(error.message, true);
  } finally {
    loadingAnew = false;
  }
}

/** Takes in one answer of the messages poll: what changed outside, or that bacnetio is a new process. */
export async function followOutside({ due, restarted }) {
  try {
    if (restarted) await loadAnew();
    else await reload(due);
  } catch (error) {
    toast(error.message, true);
  }
}
