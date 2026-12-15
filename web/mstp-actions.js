// MS/TP in the search settings (docs/concept-mstp.md): choosing the connection, the serial
// ports, and listening to a trunk, which sends nothing.

import { api } from "./api.js";
import { narrowing, runSearch, searchTimingToSend } from "./device-actions.js";
import { saveMemory } from "./memory.js";
import { loadSc } from "./sc-actions.js";
import { render, state, toast } from "./store.js";

/** BACnet/IP, MS/TP or BACnet/SC; the serial ports or the certificate lines are asked for the first time. */
export function chooseLink(link) {
  state.link = link;
  render();
  if (link === "mstp" && state.mstp.ports === null) loadSerialPorts();
  if (link === "sc" && state.sc.view === null) loadSc();
}

/** The serial ports, the chosen one kept while it is still there, else the first (USB first). */
export async function loadSerialPorts() {
  const mstp = state.mstp;
  mstp.ports = null;
  render();
  try {
    mstp.ports = await api.serialPorts();
    mstp.error = null;
  } catch (error) {
    mstp.ports = [];
    mstp.error = error.message;
  }
  if (!mstp.ports.some((port) => port.name === mstp.port)) mstp.port = mstp.ports[0]?.name ?? "";
  render();
}

/** Listens to the trunk on the chosen port, at the chosen speed or each in turn. */
export async function listenToTrunk() {
  const mstp = state.mstp;
  if (!mstp.port || mstp.listening) return;
  mstp.listening = true;
  mstp.heard = null;
  mstp.error = null;
  render();
  try {
    mstp.heard = await api.mstpListen(mstp.port, mstp.baud ? Number(mstp.baud) : undefined);
    mstp.heardOn = mstp.port;
    mstp.station = mstp.heard.proposed_station === null ? "" : String(mstp.heard.proposed_station);
  } catch (error) {
    mstp.error = error.message;
  }
  mstp.listening = false;
  render();
}

/** Joins the trunk heard as the station in the field and searches it; the server checks again. */
export async function searchOnTrunk() {
  const mstp = state.mstp;
  const station = Number(mstp.station);
  if (!mstp.heard?.baud || mstp.station.trim() === "" || !Number.isInteger(station)) return;
  const narrow = narrowing(false);
  if (!narrow) return;
  const timing = searchTimingToSend();
  if (!timing) return;
  state.menu = null;
  saveMemory(state);
  const joined = await runSearch(() => api.mstpSearch(mstp.port, mstp.heard.baud, station, { ...narrow, ...timing }));
  if (joined) await loadTrunk();
}

/** Searches the trunk bacnetio is on again, as it joined it. */
export async function searchTrunkAgain() {
  // bacnetio may have been restarted meanwhile and be on no trunk: then listening comes first
  await loadTrunk();
  const trunk = state.mstp.trunk;
  if (!trunk) {
    state.menu = "network";
    chooseLink("mstp");
    return;
  }
  const narrow = narrowing(false);
  if (!narrow) return;
  const timing = searchTimingToSend();
  if (!timing) return;
  await runSearch(() => api.mstpSearch(trunk.port, trunk.baud, trunk.station, { ...narrow, ...timing }));
}

/** Leaves the trunk; its port is free again for listening. */
export async function leaveTrunk() {
  try {
    await api.mstpLeave();
    state.mstp.trunk = null;
    state.mstp.leaving = false;
    state.log = await api.log();
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

/** Whether bacnetio is on a trunk, also after a reload of the page: MS/TP is chosen then. */
export async function loadTrunk() {
  const trunk = await api.mstpTrunk().catch((error) => {
    toast(error.message, true);
    return state.mstp.trunk;
  });
  state.mstp.trunk = trunk;
  if (trunk) {
    pollTrunk();
    state.link = "mstp";
    state.mstp.port = trunk.port;
    // the port list belongs to MS/TP: without it the dialog would listen on a port it does not show
    if (state.mstp.ports === null) loadSerialPorts();
  }
  render();
}

/** How often the sidebar asks how bacnetio keeps the token ring's timing. */
const TRUNK_POLL_MS = 5000;
let pollingTrunk = false;

/** While bacnetio is on a trunk, its token timing in the sidebar follows; it stops once it left. */
function pollTrunk() {
  if (pollingTrunk) return;
  pollingTrunk = true;
  (async () => {
    while (state.mstp.trunk) {
      await new Promise((done) => setTimeout(done, TRUNK_POLL_MS));
      if (!state.mstp.trunk) break;
      const before = JSON.stringify(state.mstp.trunk);
      try {
        state.mstp.trunk = await api.mstpTrunk();
      } catch (error) {
        toast(error.message, true);
        break;
      }
      if (JSON.stringify(state.mstp.trunk) !== before) render();
    }
    pollingTrunk = false;
  })();
}
