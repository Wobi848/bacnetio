import { assert, open, searchByApi } from "./helpers.mjs";

// The AI proposes a write or a release, the person confirms it in the page
// (docs/concept-ai-write.md): the switch in Settings → AI access, the chip in the status bar, the
// write dialog filled from the proposal behind the unlock, Write and Decline, the log entry, the
// question before releasing another system's value. A confirmation from outside the page (an AI
// program sends no Origin) is refused.

const VALVE = "devices/1001/objects/1/1";
const chip = "#status .chip.warn[data-act=ai-proposal-open]";

/** One MCP tool call as an AI program sends it: no Origin, JSON-RPC over POST /mcp. */
async function tool(base, name, args) {
  const response = await fetch(`${base}/mcp`, {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
  });
  const result = (await response.json()).result;
  assert.equal(result.isError, false, JSON.stringify(result));
  return JSON.parse(result.content[0].text);
}

const slot8 = async (api) => (await api(VALVE)).priority_array[7].value;

export default {
  name: "AI proposal: switch, chip, write dialog behind the unlock, write and decline",
  async run({ page, base, api, another }) {
    await searchByApi(api);
    await open(page, base, { area: "settings" });
    await page.click("[data-act=ai-switch]");
    assert.equal(await page.textContent("[data-act=ai-propose-switch]"), "Let the AI propose writes", "off by default");
    await page.click("[data-act=ai-propose-switch]");
    await page.waitForSelector("[data-act=ai-propose-switch][data-on=false]");
    assert.equal(await page.textContent("[data-act=ai-propose-switch]"), "Switch off proposals");

    const proposed = await tool(base, "propose_write", { device: 1001, type: 1, instance: 1, property: "present-value", value: "77", priority: 8, reason: "The supply air is too cold; open the heating valve." });
    assert.equal(proposed.state, "waiting");
    await page.waitForSelector(chip, { timeout: 10000 });
    assert.equal((await page.textContent(chip)).trim(), "AI proposes 1 write");
    assert.equal(await slot8(api), null, "the AI wrote nothing");

    // a program outside the page cannot confirm it: no Origin, refused
    const outside = await fetch(`${base}/api/${VALVE}/write`, {
      method: "POST",
      headers: { "content-type": "application/json" },
      body: JSON.stringify({ value: "77", priority: 8, proposal: proposed.id }),
    });
    assert.equal(outside.status, 403);
    assert.equal(await slot8(api), null);

    // the chip opens the point with the proposal in its write dialog, behind the unlock
    await page.click(chip);
    await page.waitForSelector(".detail .ai-proposal");
    assert.equal(await page.textContent(".dhead b"), "Heating valve");
    const dialog = await page.textContent(".ai-proposal");
    assert.match(dialog, /The AI proposes this write/);
    assert.match(dialog, /New value\s*77 %/);
    assert.match(dialog, /Priority\s*8/);
    assert.match(dialog, /The AI's reason, in its own words:/);
    assert.equal(await page.textContent(".ai-proposal .ai-reason"), "The supply air is too cold; open the heating valve.");
    assert.equal(await page.locator(".ai-proposal [data-act=ai-proposal-write]").count(), 0, "not before the unlock");
    await page.click(".ai-proposal [data-act=unlock]");
    assert.equal(await page.textContent(".ai-proposal [data-act=ai-proposal-write]"), "Write");
    assert.equal(await page.textContent(".ai-proposal [data-act=ai-proposal-decline]"), "Decline");
    await page.click(".ai-proposal [data-act=ai-proposal-write]");
    await page.waitForSelector(".slot-row.mine");
    await page.waitForFunction((selector) => !document.querySelector(selector), chip);
    assert.match(await slot8(api), /^77/);
    assert.equal((await tool(base, "proposal_state", { id: proposed.id })).state, "written");
    const [entry] = await api("log");
    assert.equal(entry.proposed_by_ai, true);
    assert.match(await page.textContent("#status .chips"), /1 held/, "held by you like any other");

    // a release, proposed and declined: nothing changes
    const release = await tool(base, "propose_release", { device: 1001, type: 1, instance: 1, priority: 8, reason: "Back to automatic." });
    await page.waitForSelector(chip, { timeout: 10000 });
    await page.click(chip);
    await page.waitForSelector(".ai-proposal");
    assert.match(await page.textContent(".ai-proposal"), /The AI proposes this release/);
    assert.equal(await page.textContent(".ai-proposal [data-act=ai-proposal-write]"), "Release");
    await page.click(".ai-proposal [data-act=ai-proposal-decline]");
    await page.waitForFunction((selector) => !document.querySelector(selector), chip);
    assert.equal(await page.locator(".ai-proposal").count(), 0);
    assert.equal((await tool(base, "proposal_state", { id: release.id })).state, "declined");
    assert.match(await slot8(api), /^77/);

    // the log and What the AI did say who proposed and who decided
    await page.click("#status [data-area-go=log]");
    await page.waitForSelector(".row.log");
    assert.match(await page.textContent(".row.log"), /proposed by the AI, confirmed by you/);
    await open(page, base, { area: "settings" });
    await page.waitForSelector("#settings-ai .ai-calls");
    const did = await page.textContent("#settings-ai .ai-calls");
    assert.match(did, /propose_write.*proposed by the AI, confirmed by you/);
    assert.match(did, /propose_release.*declined by you/);

    // the release of a value another system wrote asks first, as a release by hand does
    const other = await another();
    await searchByApi(other.api);
    await other.api(`${VALVE}/write`, "POST", { value: "60", priority: 3 });
    const foreign = await tool(base, "propose_release", { device: 1001, type: 1, instance: 1, priority: 3, reason: "An old override." });
    await page.waitForSelector(chip, { timeout: 10000 });
    await page.click(chip);
    await page.waitForSelector(".ai-proposal [data-act=ai-proposal-write]");
    await page.click(".ai-proposal [data-act=ai-proposal-write]");
    await page.waitForSelector(".detail .ask:not(.ai-proposal)");
    assert.match(await page.textContent(".detail .ask:not(.ai-proposal)"), /Priority 3 holds .* written by another system/);
    assert.match((await api(VALVE)).priority_array[2].value, /^60/, "not released before the answer");
    await page.click("button[data-act=confirm-yes]");
    await page.waitForFunction((selector) => !document.querySelector(selector), chip);
    assert.equal((await api(VALVE)).priority_array[2].value, null);
    assert.equal((await tool(base, "proposal_state", { id: foreign.id })).state, "written");

    // the simulators are shared by every test: the value goes back
    await api(`${VALVE}/release`, "POST", { priority: 8 });
  },
};
