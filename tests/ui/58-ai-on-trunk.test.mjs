import { assert, open, reload, tool, waitForSearch } from "./helpers.mjs";

// AI access on an MS/TP trunk (docs/concept-ai.md): the AI's search goes on the trunk bacnetio
// is on; the connection and the site stay. Linux only, like 37-mstp.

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

export default {
  name: "AI access: a search on an MS/TP trunk stays on the trunk",
  async run({ page, base, api }) {
    const ports = await api("serial-ports");
    if (!ports.some((port) => port.description === "Simulator")) return;
    await open(page, base);
    await joinTrunk(page);
    await page.waitForSelector(".row[data-device='2005']", { timeout: 30000 });
    await waitForSearch(api);
    await api("ai-access", "POST", { on: true });

    const site = (await tool(base, "status", {})).content[0].text;
    const found = await tool(base, "search", {});
    assert.equal(found.isError, false, JSON.stringify(found));
    assert.match(found.content[0].text, /2005/);
    const status = JSON.parse((await tool(base, "status", {})).content[0].text);
    assert.equal(status.connection, "MS/TP");
    assert.deepEqual(status.site, JSON.parse(site).site);
    const refused = await tool(base, "search", { address: "127.0.0.1" });
    assert.equal(refused.isError, true, JSON.stringify(refused));
    assert.match(refused.content[0].text, /BACnet\/IP/);

    const trunk = await api("mstp/trunk");
    assert.ok(trunk, "still on the trunk");
    await reload(page);
    await page.waitForSelector(".side-trunk");
    await api("ai-access", "POST", { on: false });
  },
};
