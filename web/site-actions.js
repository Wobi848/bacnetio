// The site as a whole: reading every device, exporting them, and the sites kept on disk.

import { exportedDevices, resetFilters } from "./device-filter.js";
import { api } from "./api.js";
import { excelHref } from "./excel.js";
import { saveMemory } from "./memory.js";
import { searchScope } from "./shell.js";
import { takeSiteHubs } from "./sc-actions.js";
import { openSiteOf, siteName } from "./sites.js";
import { forgetDeviceReads, go, render, state, toast } from "./store.js";
import { t } from "./i18n.js";

const READ_POLL_MS = 400;
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

export async function loadSitePoints() {
  try {
    state.sitePoints = await api.sitePoints();
    state.events = await api.events();
  } catch (error) {
    toast(error.message, true);
  }
  render();
}


/** Shows a kept site, or one brought in as a file, as remembered. */
async function showSite(change) {
  try {
    await change();
    await takeSite();
    takeSiteHubs(openSiteOf(state));
    go("workspace");
  } catch (error) {
    toast(error.message, true);
  }
}

/** Another window showed another site: the page shows it too, so that what it exports is what it shows. */
export async function followOpenSite() {
  await takeSite();
  takeSiteHubs(openSiteOf(state));
}

/** Puts what the server shows now on the page, after another site is shown or the shown one went. */
async function takeSite() {
  state.scan = await api.scan();
  resetFilters(state);
  state.searchRefused = null;
  state.notesHidden = false;
  state.noteDetails = [];
  state.device = null;
  state.points = null;
  state.readAt = {};
  state.selectedDevice = null;
  state.chosenDevices = [];
  state.selectedPoint = null;
  state.node = null;
  // the same device ID at another site is another device
  forgetDeviceReads();
  saveMemory(state);
  await Promise.all([loadSitePoints(), loadSites()]);
}

export const openSite = (name) => showSite(() => api.openSite(name));

/** What is in the file, or a sentence of our own: a broken file must not show the engine's
 * parser message, which is English in every language. */
export function siteFromFile(text) {
  try {
    return JSON.parse(text);
  } catch {
    throw new Error(t("sites.notJson"));
  }
}

export async function importSite(file) {
  await showSite(async () => api.importSite(siteFromFile(await file.text())));
}

/** Forgets a kept site for good, which the sites page asks about first. */
export async function deleteSite(name) {
  const shown = openSiteOf(state)?.name === name;
  try {
    await api.deleteSite(name);
    if (shown) await takeSite();
    toast(t("sites.deleted", { name }));
  } catch (error) {
    toast(error.message, true);
  }
  state.deletingSite = null;
  await loadSites();
}

/** Gives a kept site a name of the technician's; an empty name goes back to the network. */
export async function renameSite(name, title) {
  try {
    await api.renameSite(name, title);
    state.renamingSite = null;
  } catch (error) {
    toast(error.message, true);
  }
  await loadSites();
}

/** Keeps a grouping pattern with the open site; none groups by itself again. */
export async function groupSite(name, pattern) {
  try {
    await api.groupSite(name, pattern);
    state.groupingEdit = null;
  } catch (error) {
    toast(error.message, true);
  }
  await loadSites();
}

/** The kept sites, the one shown first, then the latest. */
export async function fetchSites() {
  return (await api.sites()).sort((one, other) => Number(other.open) - Number(one.open));
}

export async function loadSites() {
  try {
    state.sites = await fetchSites();
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

/** Reads every device (or those of `only`) not read yet, one after the other, and says how many could not be read. */
export async function readAllDevices(only = null) {
  state.reading = true;
  state.stopping = false;
  render();
  let failed = 0;
  for (const device of (state.scan.devices ?? []).filter((found) => !only || only.includes(found.instance))) {
    if (state.stopping) break;
    if ((await api.readProgress(device.instance)).state === "done") continue;
    state.readingDevice = device.instance;
    if (!(await readDevice(device.instance))) failed += 1;
  }
  state.reading = false;
  state.readProgress = null;
  await loadSitePoints();
  return failed;
}

/** Stops the search or reading that runs now, and with it the walk over all devices. */
export async function stopRunning() {
  state.stopping = true;
  try {
    if (state.scan.state === "running") await api.stopScan();
    if (state.reading && state.readingDevice !== null) await api.stopRead(state.readingDevice);
  } catch (error) {
    toast(error.message, true);
  }
}

/** Reads what is not read yet, then downloads the site as an Excel file: the devices and a sheet
 * per device. */
export async function exportSiteExcel() {
  try {
    const only = exportedDevices(state);
    const failed = await readAllDevices(only);
    if (state.stopping) return;
    const link = document.createElement("a");
    link.href = excelHref(state, "/api/site.xlsx", [], only);
    link.download = "";
    link.click();
    if (failed) toast(t("ede.siteFailed", { n: failed }), true);
  } catch (error) {
    toast(error.message, true);
  }
}

/** Reads what is not read yet, then downloads the site's EDE file and its state texts. */
export async function exportSiteEde() {
  try {
    const only = exportedDevices(state);
    const failed = await readAllDevices(only);
    if (state.stopping) return;
    // the project an EDE file names: the site's own name, else where it was searched
    const site = openSiteOf(state);
    const project = encodeURIComponent((site && siteName(site)) || searchScope(state));
    const link = document.createElement("a");
    const devices = only ? `&devices=${only.join(",")}` : "";
    link.href = `/api/site.ede.csv?project=${project}${devices}`;
    link.download = "";
    link.click();
    // browsers keep a second download from starting at the same moment
    await pause(300);
    link.href = `/api/site.ede-states.csv?project=${project}${devices}`;
    link.click();
    if (failed) toast(t("ede.siteFailed", { n: failed }), true);
  } catch (error) {
    toast(error.message, true);
  }
}

/** Reads a device's points afresh; true when the reading ended well. */
export async function readDevice(instance) {
  await api.startRead(instance);
  return waitForReading(instance);
}

/** True when the reading of the device ended well. */
async function waitForReading(instance) {
  for (;;) {
    const view = await api.readProgress(instance);
    state.readProgress = view;
    if (view.state !== "running") return view.state === "done";
    render();
    await pause(READ_POLL_MS);
  }
}
