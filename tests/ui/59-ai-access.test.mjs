import { spawnSync } from "node:child_process";
import os from "node:os";
import { assert, open, searchByApi } from "./helpers.mjs";

// AI access (docs/concept-ai.md): off by default; switched on in the settings, an AI program's
// calls (sent from here as it would, with no Origin) are listed and the status bar shows it;
// switched off, a call is refused.

/** One MCP tool call as an AI program sends it: JSON-RPC over POST /mcp. */
async function tool(page, base, name) {
  const response = await page.request.post(`${base}/mcp`, {
    headers: { accept: "application/json, text/event-stream" },
    data: { jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: {} } },
  });
  return (await response.json()).result;
}

const chip = "#status .chip.accent[data-area-go=settings]";

export default {
  name: "AI access: switch, connection help, what the AI did, status bar",
  async run({ page, base, api }) {
    await searchByApi(api);
    await open(page, base, { area: "settings" });
    await page.waitForSelector(".setting.ai-access");
    assert.equal((await page.textContent("#settings-ai h2")).trim(), "AI access");
    assert.equal(await page.locator("[data-act=ai-switch]").textContent(), "Allow AI access");
    assert.equal(await page.locator(chip).count(), 0, "off by default: no chip");
    assert.match(await page.textContent("#settings-ai .ai-none"), /not read anything/);

    // the connection help, each with a Copy button
    // folded under "Connect an AI program" until opened
    assert.equal(await page.locator("#settings-ai [data-act=copy-text]").count(), 0);
    await page.click("#settings-ai [data-act=settings-fold][data-fold=ai-connect]");
    const help = await page.textContent("#settings-ai");
    const [claudeCode, command] = await page.locator("#settings-ai .copy-line code").allTextContents();
    assert.equal(claudeCode, `claude mcp add bacnetio -- ${command}`);
    // the command as shown reaches this bacnetio: started in another folder, as an AI program does
    const initialize = { jsonrpc: "2.0", id: 1, method: "initialize", params: { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "test", version: "1" } } };
    const bridge = spawnSync(command, { shell: true, cwd: os.tmpdir(), input: `${JSON.stringify(initialize)}\n`, encoding: "utf8", timeout: 20000 });
    assert.equal(JSON.parse(bridge.stdout).result?.serverInfo?.name, "bacnetio", `${command}: ${bridge.stdout}${bridge.stderr}`);
    assert.ok(command.includes(`--web-port ${new URL(base).port}`), command);
    assert.match(help, /http:\/\/127\.0\.0\.1:\d+\/mcp/);
    assert.equal(await page.locator("#settings-ai [data-act=copy-text]").count(), 3);

    // refused while off
    const refused = await tool(page, base, "status");
    assert.equal(refused.isError, true);
    assert.match(refused.content[0].text, /AI access is off/);

    await page.click("[data-act=ai-switch]");
    await page.waitForSelector(chip);
    assert.equal((await page.textContent(chip)).trim(), "AI access on");
    assert.equal(await page.locator("[data-act=ai-switch]").textContent(), "Switch off AI access");

    for (const name of ["status", "devices"]) {
      const answer = await tool(page, base, name);
      assert.equal(answer.isError, false, JSON.stringify(answer));
    }
    await page.waitForSelector("#settings-ai .ai-calls dd:has-text('devices')", { timeout: 10000 });
    const calls = await page.locator("#settings-ai .ai-calls dd").allTextContents();
    assert.equal(calls.length, 2);
    // newest first
    assert.match(calls[0], /devices/);
    assert.match(calls[1], /status/);

    await page.click("[data-act=ai-switch]");
    await page.waitForFunction((selector) => !document.querySelector(selector), chip);
    assert.equal(await page.locator("[data-act=ai-switch]").textContent(), "Allow AI access");
    const after = await tool(page, base, "devices");
    assert.equal(after.isError, true);
    assert.match(after.content[0].text, /AI access is off/);
  },
};
