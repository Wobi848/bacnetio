// A write or release the AI proposed (docs/concept-ai-write.md): opened in the write dialog of its
// point, written there behind the same unlock as by hand, or declined.

import { api } from "./api.js";
import { proposalDone } from "./ai-access-actions.js";
import { waitingProposals } from "./ai-access.js";
import { openPointAt } from "./device-actions.js";
import { t } from "./i18n.js";
import { render, state, toast } from "./store.js";

/** Opens the point of the proposal with the proposal in its write dialog. */
export async function openProposal(id) {
  const proposal = waitingProposals(state).find((waiting) => waiting.id === id);
  if (!proposal) return;
  if (!state.scan.devices?.some((device) => device.instance === proposal.device)) {
    toast(t("ai.pr.noDevice", { device: proposal.device }), true);
    return;
  }
  await openPointAt(proposal.device, `${proposal.type}:${proposal.instance}`);
  state.proposal = id;
  render();
}

export async function declineProposal(id) {
  try {
    await api.declineProposal(id);
    toast(t("ai.pr.declined"));
  } catch (error) {
    toast(error.message, true);
  }
  await proposalDone();
}
