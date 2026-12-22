import { assert, open } from "./helpers.mjs";

// The USB adapter pulled out while bacnetio is on the trunk (docs/concept-mstp.md, "The adapter is
// pulled out"): the sidebar says so in place of the timing, requests fail with the cause, a running
// recording shows gaps, typing and focus stay, and the one way back leads to listening: bacnetio
// never joins by itself. Linux only, like 37-mstp; the simulator is ended as the adapter is pulled.
export default {
  name: "MS/TP: the adapter pulled out, and the way back",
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
    await page.waitForSelector("#mstp-timing .mstp-timing-state", { timeout: 30000 });
    await page.waitForSelector(".row[data-device='2005']", { timeout: 30000 });
    await api("recording/points", "POST", { device: 2005, type: 1, instance: 1 });
    await api("recording/start", "POST", { interval_s: 1 });
    // someone is typing when the adapter goes
    await page.click("#site-search");
    await page.keyboard.type("Dam");
    await api("mstp/trunk");

    unplug();
    await page.waitForSelector("[data-act=mstp-way-back]", { timeout: 20000 });
    const gone = await page.textContent(".side-trunk .strip");
    assert.match(gone, /The adapter on \S+ is gone/);
    assert.equal(await page.locator("#mstp-timing").count(), 0, "no timing of a trunk that is not there");
    assert.equal(await page.locator("[data-act=mstp-leave]").count(), 0);
    assert.equal(await page.locator(".side-trunk button").count(), 1, "one way back");
    assert.equal(await page.evaluate(() => document.activeElement.id), "site-search", "the focus stays");
    assert.equal(await page.inputValue("#site-search"), "Dam", "what was typed stays");

    // requests fail at once and name the cause
    const begun = Date.now();
    await assert.rejects(() => api("devices/2005/points"), /adapter on \S+ is gone/);
    assert.ok(Date.now() - begun < 3000, "no waiting for an answer that cannot come");
    // the recording goes on, with gaps
    await page.waitForFunction(async () => (await (await fetch("/api/recording")).json()).points[0].samples.some(([, value]) => value === null), null, { timeout: 15000 });
    const log = await api("log");
    assert.ok(log.some((entry) => /The adapter on \S+ is gone/.test(entry.value ?? "")), "the log tells it");

    // the way back: the settings open on MS/TP, listening is the next step; nothing joins by itself
    await page.click("[data-act=mstp-way-back]");
    await page.waitForSelector(".search-settings #mstp-port");
    assert.equal(await page.getAttribute("#link-mstp", "aria-pressed"), "true");
    assert.equal(await page.locator("[data-act=mstp-listen]").count(), 1);
    assert.equal(await page.locator("#mstp-station").count(), 0, "joining needs listening first");
    assert.equal(await page.locator(".side-trunk").count(), 0);
    assert.equal(await api("mstp/trunk"), null);
  },
};
