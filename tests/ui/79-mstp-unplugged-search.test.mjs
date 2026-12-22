import { assert, open } from "./helpers.mjs";

// The adapter pulled out: the status bar says so, and Search leads to listening instead of asking a
// trunk that is not there; nothing joins by itself. Linux only, like 37-mstp.
export default {
  name: "MS/TP: adapter pulled out, the status bar says so and Search leads to listening",
  ownTrunk: true,
  async run({ page, base, api, unplug }) {
    const ports = await api("serial-ports");
    if (!ports.some((port) => port.description === "Simulator")) return;
    await open(page, base);
    await page.click("#search-settings");
    await page.click("#link-mstp");
    await page.waitForSelector("#mstp-port");
    await page.click("[data-act=mstp-listen]");
    await page.waitForSelector("#mstp-station", { timeout: 15000 });
    await page.click("[data-act=mstp-search]");
    await page.waitForSelector(".row[data-device='2005']", { timeout: 30000 });

    unplug();
    await page.waitForSelector("[data-act=mstp-way-back]", { timeout: 20000 });
    assert.match(await page.textContent("#status"), /MS\/TP: adapter gone/);
    assert.doesNotMatch(await page.textContent("#status"), /38400/);

    // the settings opened by hand do not offer to join with what was heard before the loss
    await page.click("#search-settings");
    await page.waitForSelector(".search-settings #mstp-port");
    assert.equal(await page.locator(".search-settings [data-act=mstp-search]").count(), 0, "no joining on the old result");
    await page.click(".search-settings [data-act=close-menu]");
    await page.waitForSelector(".search-settings", { state: "detached" });

    await page.click("[data-act=find] >> visible=true");
    await page.waitForSelector(".search-settings #mstp-port");
    assert.equal(await page.getAttribute("#link-mstp", "aria-pressed"), "true");
    assert.equal(await page.locator("#mstp-station").count(), 0, "joining needs listening first");
    assert.equal(await api("mstp/trunk"), null);
  },
};
