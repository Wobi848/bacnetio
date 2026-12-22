// The page follows what changes outside it: it loads again what the answers of the messages poll say
// changed, and everything when bacnetio was started anew. No poll of its own: messages-actions.js
// hands over each answer.

import { loadAdapters } from "./adapter-actions.js";
import { api } from "./api.js";
import { loadAiAccess } from "./ai-access-actions.js";
import { loadCapture } from "./capture-actions.js";
import { pollScan, refreshConnected, takeRememberedPoints } from "./device-actions.js";
import { loadTrunk } from "./mstp-actions.js";
import { loadEarlier, takeRecording } from "./recording-actions.js";
import { loadSc } from "./sc-actions.js";
import { fetchSites, followOpenSite, loadSitePoints } from "./site-actions.js";
import { openSiteOf } from "./sites.js";
import { dropDue, restartLoaded } from "./outside.js";
import { isViewNode } from "./structure.js";
import { forgetDeviceReads, loadFromOutside, refreshHeld, render, renderIfWanted, renderWhenSafe, state, toast } from "./store.js";
import { t } from "./i18n.js";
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
 * What the server shows now, when another window made it show other devices than the page; null
 * when the page has it. A search of this page that just ended also changes which site is open, but
 * the page has its result.
 */
async function scanOfAnotherWindow() {
  if (state.scan.state === "running") return null;
  const scan = await api.scan();
  return JSON.stringify(scan) === JSON.stringify(state.scan) ? null : scan;
}

/**
 * The kept sites; another window that showed another site is followed with everything it shows. The
 * new list is taken only once that worked, so that a failed or delayed follow is tried again and
 * the page never names one site over the devices of another. False: try again with the next answer.
 */
async function loadSites() {
  const sites = await fetchSites();
  if (JSON.stringify(sites) === JSON.stringify(state.sites)) return true;
  const opened = sites.find((site) => site.open)?.name;
  const scan = opened === openSiteOf(state)?.name ? null : await scanOfAnotherWindow();
  // the other window still searches: its devices are not all there
  if (scan?.state === "running") return false;
  if (scan) await followOpenSite();
  else state.sites = sites;
  if (state.deletingSite && !state.sites.some((site) => site.name === state.deletingSite)) state.deletingSite = null;
  renderWhenSafe();
  return true;
}

async function loadRecording() {
  takeRecording(await api.recording());
  // a stop or a change of points can have set values aside
  await loadEarlier();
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
      if (await load() === false) pending.add(part);
    } catch (error) {
      pending.add(part);
      toast(error.message, true);
    }
  }));
}

/** The change of many points ends with the old process; says how many were written when it was writing. */
function closeChangeMany() {
  const many = state.changeMany;
  if (!many) return;
  state.changeMany = null;
  if (many.phase !== "writing") return;
  const done = Object.values(many.results).filter((result) => result.state === "done").length;
  toast(t("many.restarted", { done }), true);
}

/**
 * bacnetio was started again: what the old process had is gone. The unlock, every question about
 * writing, releasing or leaving, the change of many points, the proposal of the AI and the open
 * point rested on it; they close. The values on the page stay, with the time they were read.
 */
function dropWhatRestedOnOldProcess() {
  closeChangeMany();
  Object.assign(state, {
    writeUnlocked: false, asking: false, confirm: null, editProperty: null, editDay: null, proposal: null, leaving: false, earlierAsking: null, clearAsking: false,
    object: null, selectedPoint: null, properties: null, winners: {}, winnersRead: false, listRun: null, listScan: null,
  });
  state.mstp.leaving = false;
  state.sc.leaving = false;
  forgetDeviceReads();
}

/**
 * Loads the new process. The area, the open device where the new process still knows it, the
 * filters, the menus and what is typed stay (they are not part of what is loaded), and the plant is
 * asked for nothing: points are those the new process remembers.
 */
async function loadAnew() {
  const generation = state.outside.restarts;
  if (dropDue(state.outside)) {
    dropWhatRestedOnOldProcess();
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
  // the plant view of the device is read from the plant, which the load does not ask
  if (isViewNode(state.node)) state.node = null;
  await Promise.all([
    loadSitePoints(),
    refreshHeld(),
    api.log().then((log) => { state.log = log; }),
    api.recording().then((recording) => { state.recording = recording; }),
    // the recording of the old process is an earlier one now
    loadEarlier(),
    fetchSites().then((sites) => { state.sites = sites; }),
    state.mstpAvailable ? loadTrunk() : null,
    state.scAvailable ? loadSc() : null,
    refreshConnected(),
    loadCapture(),
    loadAiAccess(),
  ]);
  if (state.deletingSite && !state.sites.some((site) => site.name === state.deletingSite)) state.deletingSite = null;
  // another start meanwhile leaves it open: it is loaded in turn
  restartLoaded(state.outside, generation);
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
    await loadFromOutside(async () => {
      if (!state.outside.restarting) await loadPending();
      while (state.outside.restarting) await loadAnew();
    });
  } catch (error) {
    toast(error.message, true);
  } finally {
    working = false;
  }
}
