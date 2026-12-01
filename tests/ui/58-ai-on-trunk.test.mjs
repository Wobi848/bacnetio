import { assert, open } from "./helpers.mjs";

// AI access on an MS/TP trunk (docs/concept-ai.md): the AI may not search there, as its search
// would leave the trunk for BACnet/IP; it is told so in words, and the trunk stays. Linux only,
// like 37-mstp.

/** Listens to the simulator's trunk and joins it at the address proposed. */
async function joinTrunk(page) {
  await page.click("#search-settings");
  await page.click("#link-mstp");
  await page.waitForSelector("#mstp-port");
  await page.click("[data-act=mstp-listen]");
  await page.waitForSelector("#mstp-station", { timeout: 15000 });
  await page.click("[data-act=mstp-search]");
  await page.waitForSelector(".side-trunk", { timeout: 30000 });
}

/** One MCP tool call as an AI program sends it: no Origin, JSON-RPC over POST /mcp. */
async function tool(base, name, args) {
  const response = await fetch(`${base}/mcp`, {
    method: "POST",
    headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
    body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/call", params: { name, arguments: args } }),
  });
  const answer = await response.json();
  return answer.result;
}

export default {
  name: "AI access: no search on an MS/TP trunk, the trunk stays",
  async run({ page, base, api }) {
    const ports = await api("serial-ports");
    if (!ports.some((port) => port.description === "Simulator")) return;
    await open(page, base);
    await joinTrunk(page);
    await page.waitForSelector(".row[data-device='2005']", { timeout: 30000 });
    await api("ai-access", "POST", { on: true });

    const refused = await tool(base, "search", {});
    assert.equal(refused.isError, true, JSON.stringify(refused));
    assert.match(refused.content[0].text, /MS\/TP|BACnet\/SC/);
    // reading still works on the trunk
    const devices = await tool(base, "devices", {});
    assert.equal(devices.isError, false, JSON.stringify(devices));
    assert.match(devices.content[0].text, /2005/);

    const trunk = await api("mstp/trunk");
    assert.ok(trunk, "still on the trunk");
    await page.reload();
    await page.waitForSelector(".side-trunk");
    await api("ai-access", "POST", { on: false });
  },
};
