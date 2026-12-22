// MS/TP in the search settings (docs/concept-mstp.md): choosing the connection, the serial
// ports, and listening to a trunk, which sends nothing.

import { api } from "./api.js";
import { narrowing, refreshConnected, runSearch, searchTimingToSend } from "./device-actions.js";
import { saveMemory } from "./memory.js";
import { portToChoose, tokenTimingHtml } from "./mstp.js";
import { putOff } from "./redraw.js";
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
  mstp.port = portToChoose([], mstp.ports, mstp.port);
  render();
}

const PORT_POLL_MS = 2000;

/** Whether the port can be chosen now: in the search settings, not while bacnetio uses it. */
const choosingPort = () => state.menu === "network" && state.link === "mstp" && state.mstp.ports !== null && !state.mstp.listening && (!state.mstp.trunk || state.mstp.trunk.adapter_lost);

/** Reads the ports again without a word; draws anew only on a change. */
export async function refreshSerialPorts() {
  if (document.visibilityState !== "visible" || !choosingPort()) return;
  const mstp = state.mstp;
  try {
    const ports = await api.serialPorts();
    // listening or joining may have begun meanwhile
    if (!choosingPort() || JSON.stringify(ports) === JSON.stringify(mstp.ports)) return;
    mstp.port = portToChoose(mstp.ports, ports, mstp.port);
    mstp.ports = ports;
    mstp.error = null;
    render();
  } catch {
    // bacnetio was closed; the next round tries again
  }
}

/** A USB adapter plugged in or pulled out shows in the open search settings by itself. */
export function watchSerialPorts() {
  setInterval(refreshSerialPorts, PORT_POLL_MS);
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
    mstp.maxMaster = String(mstp.heard.proposed_max_master);
  } catch (error) {
    mstp.error = error.message;
  }
  mstp.listening = false;
  render();
}

/** The number typed in a field, or `null` when it holds none. */
function wholeNumber(text) {
  const value = Number(text);
  return text.trim() !== "" && Number.isInteger(value) ? value : null;
}

/** Joins the trunk heard as the station in the field and searches it; the server checks again. */
export async function searchOnTrunk() {
  const mstp = state.mstp;
  const station = wholeNumber(mstp.station);
  const maxMaster = wholeNumber(mstp.maxMaster);
  if (!mstp.heard?.baud || station === null || maxMaster === null) return;
  const narrow = narrowing(false);
  if (!narrow) return;
  const timing = searchTimingToSend();
  if (!timing) return;
  state.menu = null;
  saveMemory(state);
  const joined = await runSearch(() => api.mstpSearch(mstp.port, mstp.heard.baud, station, maxMaster, { ...narrow, ...timing }));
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
  await runSearch(() => api.mstpSearch(trunk.port, trunk.baud, trunk.station, trunk.max_master, { ...narrow, ...timing }));
}

/** Leaves the trunk; its port is free again for listening. */
export async function leaveTrunk() {
  try {
    await api.mstpLeave();
    state.mstp.trunk = null;
    state.mstp.leaving = false;
    state.log = await api.log();
    await refreshConnected();
  } catch (error) {
    toast(error.message, true);
  }
  render();
}

/**
 * The way back after the adapter was pulled out: to listening, with the ports looked up anew, as
 * the adapter may come back under another name. Joining is the next step, never taken here.
 */
export async function listenAgainAfterLoss() {
  await leaveTrunk();
  const mstp = state.mstp;
  mstp.heard = null;
  state.link = "mstp";
  state.menu = "network";
  await loadSerialPorts();
  document.querySelector("[data-act=mstp-listen]")?.focus();
}

/** Whether bacnetio is on a trunk, also after a reload of the page: MS/TP is chosen then. */
export async function loadTrunk() {
  const trunk = await api.mstpTrunk().catch((error) => {
    toast(error.message, true);
    return state.mstp.trunk;
  });
  state.mstp.trunk = trunk;
  await refreshConnected();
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

/**
 * While bacnetio is on a trunk, its token timing in the sidebar follows; it stops once it left. A
 * failed ask is told once and the next one tried: a short hiccup must not end the counts.
 */
function pollTrunk() {
  if (pollingTrunk) return;
  pollingTrunk = true;
  (async () => {
    let failing = false;
    try {
      while (state.mstp.trunk) {
        await new Promise((done) => setTimeout(done, TRUNK_POLL_MS));
        const before = state.mstp.trunk;
        if (!before) break;
        // out of view, nothing is asked
        if (document.hidden) continue;
        let now;
        try {
          now = await api.mstpTrunk();
          failing = false;
        } catch (error) {
          if (!failing) toast(error.message, true);
          failing = true;
          continue;
        }
        // left or joined anew meanwhile: that answer is out of date
        if (state.mstp.trunk !== before) continue;
        state.mstp.trunk = now;
        if (sameTrunk(before, now)) {
          if (!now?.adapter_lost) renderTokenTiming();
          continue;
        }
        // the server forgets what it heard with the adapter: joining needs listening first
        if (now?.adapter_lost) state.mstp.heard = null;
        // the adapter was pulled out, or the trunk changed: the list of devices is no longer
        // connected, or connected anew
        await refreshConnected();
        render();
      }
    } finally {
      // a drawing that throws must not leave the poll marked as running for good
      pollingTrunk = false;
    }
  })();
}

const sameTrunk = (one, other) =>
  Boolean(one && other) && ["port", "baud", "station", "max_master", "adapter_lost"].every((key) => one[key] === other[key]);

/** Only the counts are drawn again: the focus, a value being typed and an open dialog stay. */
function renderTokenTiming() {
  if (putOff("mstp-timing", renderTokenTiming)) return;
  const slot = document.getElementById("mstp-timing");
  if (slot && state.mstp.trunk) slot.innerHTML = tokenTimingHtml(state.mstp.trunk.timing);
}
