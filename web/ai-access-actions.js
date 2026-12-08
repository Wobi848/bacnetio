// Switching AI access and keeping what the AI did fresh while it is on.

import { api } from "./api.js";
import { render, state, toast } from "./store.js";

const AI_POLL_MS = 2000;
let polling = false;
/** Counts the switches, so an answer asked for before one does not undo it. */
let switches = 0;

export async function loadAiAccess() {
  try {
    state.ai = await api.aiAccess();
  } catch (error) {
    toast(error.message, true);
  }
  render();
  if (state.ai?.on) pollAiAccess();
}

async function pollAiAccess() {
  if (polling) return;
  polling = true;
  while (state.ai?.on) {
    await new Promise((done) => setTimeout(done, AI_POLL_MS));
    try {
      const asked = switches;
      const ai = await api.aiAccess();
      if (asked !== switches) continue;
      const changed = JSON.stringify(ai) !== JSON.stringify(state.ai);
      state.ai = ai;
      // drawn anew only when something moved: a click that falls into a redraw is lost
      if (changed) render();
    } catch {
      // bacnetio was closed; the next round tries again
    }
  }
  polling = false;
}

export async function switchAiAccess(on) {
  await switchWith(() => api.setAiAccess(on));
}

/** The switch "The AI may propose writes". */
export async function switchAiProposals(on) {
  await switchWith(() => api.setAiProposals(on));
}

async function switchWith(request) {
  switches += 1;
  try {
    state.ai = await request();
  } catch (error) {
    toast(error.message, true);
  }
  render();
  if (state.ai?.on) pollAiAccess();
}

/** After the person decided a proposal of the AI: it no longer waits, the chip and the list follow. */
export async function proposalDone() {
  state.proposal = null;
  await loadAiAccess();
}
