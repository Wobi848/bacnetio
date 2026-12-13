// The network adapters, read again while the page is open: a new address, a VPN that came up or a
// cable plugged in shows without restarting bacnetio.

import { otherAdapter, searchedOtherAdapter } from "./adapter-route.js";
import { api } from "./api.js";
import { chooseAdapter } from "./format.js";
import { saveMemory } from "./memory.js";
import { render, state } from "./store.js";

const ADAPTER_POLL_MS = 5000;

/** Reads the adapters; keeps `wanted` where it is still there. Draws anew only on a change. */
export async function loadAdapters(wanted = state.adapter) {
  const adapters = await api.adapters();
  if (JSON.stringify(adapters) === JSON.stringify(state.adapters)) return;
  state.adapters = adapters;
  state.adapter = chooseAdapter(adapters, wanted);
  render();
}

/** The button of the route notice: chooses the adapter that reaches the plant. */
export function useRouteAdapter() {
  chooseOther(otherAdapter(state));
}

/** The button of the notice after a search: the same, for the adapter that search needed. */
export function useSearchedAdapter() {
  const other = searchedOtherAdapter(state);
  // the notice has done its task
  state.searched = null;
  chooseOther(other);
}

function chooseOther(other) {
  if (!other) return;
  state.adapter = other;
  saveMemory(state);
  render();
  document.getElementById("adapter")?.focus();
}

async function refresh() {
  // an open adapter list would close under the pointer; the next round catches up
  if (document.visibilityState !== "visible" || document.activeElement?.id === "adapter") return;
  try {
    await loadAdapters();
  } catch {
    // bacnetio was closed; the next round tries again
  }
}

/** Every few seconds while the page is in view, and at once when it comes back (another window, the phone's home screen). */
export function watchAdapters() {
  setInterval(refresh, ADAPTER_POLL_MS);
  window.addEventListener("focus", refresh);
  document.addEventListener("visibilitychange", refresh);
}
