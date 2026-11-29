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
  try {
    await api.stopList(state.selectedDevice);
  } catch (error) {
    toast(error.message, true);
  }
}
