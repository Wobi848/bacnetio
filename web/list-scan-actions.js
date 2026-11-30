// Scanning one device's object list from its details: start or go on, follow it, stop it.

import { api } from "./api.js";
import { t } from "./i18n.js";
import { parsePause } from "./list-scan.js";
import { render, state, toast } from "./store.js";

const LIST_POLL_MS = 400;

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** The device as the scan left it, in the device list, the tree and the problems. */
function showDevice(device) {
  if (!device || !state.scan.devices) return;
  state.scan = { ...state.scan, devices: state.scan.devices.map((known) => (known.instance === device.instance ? device : known)) };
}

/** Starts scanning the list of the device shown, or goes on where it stopped, and follows it. */
export async function scanList() {
  const instance = state.selectedDevice;
  const pauseMs = parsePause(state.listPause);
  if (pauseMs === null) {
    toast(t("list.pauseInvalid"), true);
    return;
  }
  try {
    state.listScan = { device: instance, view: await api.scanList(instance, { pause_ms: pauseMs }) };
    render();
    await followList(instance);
  } catch (error) {
    toast(error.message, true);
  }
}

async function followList(instance) {
  for (;;) {
    const view = await api.listProgress(instance);
    if (state.listScan?.device !== instance) return;
    state.listScan.view = view;
    showDevice(view.device);
    render();
    if (view.state !== "running") return;
    await pause(LIST_POLL_MS);
  }
}

export async function stopList() {
  if (state.listScan?.device === state.selectedDevice) {
    state.listScan.stopping = true;
    render();
  }
  try {
    await api.stopList(state.selectedDevice);
  } catch (error) {
    if (state.listScan) state.listScan.stopping = false;
    render();
    toast(error.message, true);
  }
}

const RUN_POLL_MS = 700;

/** Reads the object lists of these devices, or of all with none given, and follows the run. */
export async function readLists(devices = null) {
  const pauseMs = parsePause(state.listPause);
  if (pauseMs === null) {
    toast(t("list.pauseInvalid"), true);
    return;
  }
  state.menu = null;
  try {
    state.listRun = await api.readLists(devices ? { devices, pause_ms: pauseMs } : { pause_ms: pauseMs });
    render();
    await followRun();
  } catch (error) {
    toast(error.message, true);
  }
}

/**
 * Shows how far the run is, in the status bar and the column Objects, until it ends. When the
 * server cannot be asked, the run is no longer shown: the status bar would claim it goes on.
 */
export async function followRun() {
  for (;;) {
    let run;
    try {
      run = await api.listsProgress();
    } catch (error) {
      state.listRun = null;
      render();
      toast(error.message, true);
      return;
    }
    state.listRun = { ...run, stopping: Boolean(state.listRun?.stopping) && run.state === "running" };
    for (const device of run.devices) showDevice(device);
    render();
    if (run.state !== "running") {
      if (run.skipped.length) toast(t("lists.skippedDone", { n: run.skipped.length }));
      return;
    }
    await pause(RUN_POLL_MS);
  }
}

/** Stops the run after the requests in flight, which on a slow bus takes a while: the status bar says so meanwhile. */
export async function stopLists() {
  if (state.listRun) {
    state.listRun.stopping = true;
    render();
  }
  try {
    await api.stopLists();
  } catch (error) {
    if (state.listRun) state.listRun.stopping = false;
    render();
    toast(error.message, true);
  }
}

/** After a reload: follows a run that is still running. */
export async function resumeRun() {
  try {
    const run = await api.listsProgress();
    if (run.state === "running") await followRun();
  } catch (error) {
    toast(error.message, true);
  }
}
