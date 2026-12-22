// The page follows what changes outside it: it loads again what the answers of the messages poll say
// changed, and everything when bacnetio was started anew. No poll of its own: messages-actions.js
// hands over each answer.

import { loadAdapters } from "./adapter-actions.js";
import { api } from "./api.js";
import { loadAiAccess } from "./ai-access-actions.js";
import { loadCapture } from "./capture-actions.js";
import { pollScan, refreshConnected, takeRememberedPoints } from "./device-actions.js";
import { loadTrunk } from "./mstp-actions.js";
import { takeRecording } from "./recording-actions.js";
import { loadSc } from "./sc-actions.js";
import { fetchSites, followOpenSite, loadSitePoints } from "./site-actions.js";
import { openSiteOf } from "./sites.js";
import { restartLoaded } from "./outside.js";
import { forgetDeviceReads, refreshHeld, render, renderIfWanted, renderWhenSafe, state, toast } from "./store.js";
import { checkForUpdate } from "./update.js";

/** Replaces `state[key]` and says whether it differed: the page is drawn only on a real change. */
function take(key, value) {
  if (JSON.stringify(state[key]) === JSON.stringify(value)) return false;
  state[key] = value;
  return true;
}

async function loadEvents() {
  if (take("events", await api.events())) renderWhenSafe();
}

/** The held values are what the write log says is not released; they change with it. */
async function loadHeldAndLog() {
  const [held, log] = await Promise.all([api.held(), api.log()]);
  const changed = [take("held", held), take("log", log)];
  if (changed.some(Boolean)) renderWhenSafe();
}

/**
 * Whether the server shows other devices than the page: another window opened another site. A
 * search of this page that just ended also changes which site is open, but the page has its result.
 */
async function showsAnotherSite() {
  if (state.scan.state === "running") return false;
  const scan = await api.scan();
  return scan.state !== "running" && JSON.stringify(scan) !== JSON.stringify(state.scan);
}

/** The kept sites; another window that showed another site is followed with everything it shows. */
async function loadSites() {
  const shown = openSiteOf(state)?.name;
  const sites = await fetchSites();
  if (!take("sites", sites)) return;
  if (state.deletingSite && !sites.some((site) => site.name === state.deletingSite)) state.deletingSite = null;
  if (openSiteOf(state)?.name !== shown && await showsAnotherSite()) await followOpenSite();
  else renderWhenSafe();
}

async function loadRecording() {
  takeRecording(await api.recording());
}

const LOADERS = { events: loadEvents, log: loadHeldAndLog, held: loadHeldAndLog, recording: loadRecording, sites: loadSites };

/** Parts to load, kept until they were: a load that failed is tried again with the next answer. */
const pending = new Set();
let working = false;

async function loadPending() {
  const loaders = new Map();
  for (const part of pending) if (LOADERS[part]) loaders.set(LOADERS[part], part);
  pending.clear();
  await Promise.all([...loaders].map(async ([load, part]) => {
    try {
      await load();
    } catch (error) {
      pending.add(part);
      toast(error.message, true);
    }
  }));
}

/**
 * bacnetio was started again: what the old process had is gone. The unlock, the questions and the
 * open point rested on it; they close. The values on the page stay, with the time they were read.
 */
function dropWhatRestedOnOldProcess() {
  Object.assign(state, {
    writeUnlocked: false, asking: false, confirm: null, editProperty: null, editDay: null, proposal: null,
    object: null, selectedPoint: null, properties: null, winners: {}, winnersRead: false,
  });
  forgetDeviceReads();
}

let dropped = false;

/**
 * Loads the new process. The area, the open device where the new process still knows it, the
 * filters, the menus and what is typed stay (they are not part of what is loaded), and the plant is
 * asked for nothing: points are those the new process remembers.
 */
async function loadAnew() {
  if (!dropped) {
    dropWhatRestedOnOldProcess();
    dropped = true;
    render();
  }
  const open = state.device?.instance;
  const info = await api.info();
  state.version = info.version;
  state.mstpAvailable = Boolean(info.mstp);
  state.scAvailable = Boolean(info.sc);
  await loadAdapters();
  state.scan = await api.scan();
  if (state.scan.state === "running") pollScan();
  const device = open === undefined ? null : state.scan.devices?.find((found) => found.instance === open);
  if (device) {
    state.device = device;
    await takeRememberedPoints(open);
  } else if (open !== undefined) {
    Object.assign(state, { device: null, points: null, selectedDevice: null });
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
  dropped = false;
  restartLoaded(state.outside);
  renderWhenSafe();
  checkForUpdate();
}

/**
 * Takes in one answer of the messages poll: what changed outside, or that bacnetio is a new
 * process. Not waited for by the poll, which must go on asking while this loads; a load already
 * running takes the new parts too.
 */
export async function followOutside({ due }) {
  due.forEach((part) => pending.add(part));
  if (working) return;
  working = true;
  try {
    renderIfWanted();
    if (state.outside.restarting) await loadAnew();
    else await loadPending();
  } catch (error) {
    toast(error.message, true);
  } finally {
    working = false;
  }
}
