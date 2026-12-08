// The status bar chip of AI access (docs/concept-ai.md): none while off, "on" while on, and the
// device by name while a call of the AI runs.

import { test } from "node:test";
import assert from "node:assert/strict";

globalThis.document = { documentElement: {}, addEventListener() {} };
globalThis.window = { addEventListener() {} };
const { aiChipHtml, aiProposalChipHtml } = await import("../../web/ai-access.js");
const { setLanguage } = await import("../../web/i18n.js");

const chip = (ai) => aiChipHtml({ ai, scan: { devices: [{ instance: 1001, name: "AHU-01" }] } }).replace(/<[^>]*>/g, "");

test("the chip says whether AI access is on and what the AI is reading", () => {
  setLanguage("en");
  assert.equal(chip(null), "");
  assert.equal(chip({ on: false, reading: null }), "");
  assert.equal(chip({ on: true, reading: null }), "AI access on");
  assert.equal(chip({ on: true, reading: { tool: "read_device", device: 1001 } }), "AI: reading AHU-01 …");
  assert.equal(chip({ on: true, reading: { tool: "trend", device: 7 } }), "AI: reading #7 …");
  assert.equal(chip({ on: true, reading: { tool: "search", device: null } }), "AI: reading …");
});

test("a chip in the warning colour counts the AI's proposals while AI access is on", () => {
  setLanguage("en");
  const proposals = [{ id: 3 }, { id: 4 }];
  assert.equal(aiProposalChipHtml({ ai: { on: true, proposals: [] } }), "");
  assert.equal(aiProposalChipHtml({ ai: { on: false, proposals } }), "");
  assert.match(aiProposalChipHtml({ ai: { on: true, proposals: [{ id: 3 }] } }), /class="chip warn".*data-id="3">AI proposes 1 write</);
  assert.match(aiProposalChipHtml({ ai: { on: true, proposals } }), />AI proposes 2 writes</);
});
