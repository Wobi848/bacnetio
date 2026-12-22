import { assert, open, openDevice } from "./helpers.mjs";

// The adapter pulled out while a value is held over the trunk, then a search over BACnet/IP: it is
// not held back by a question about leaving a trunk that is no longer there (the held value stays
// held and is in the log), and it leaves the lost trunk behind. Linux only, like 37-mstp.
export default {
  name: "MS/TP: adapter pulled out with a value held, then a search over IP",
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
    await openDevice(page, "MSTP-05");
    await page.click(".row[data-point]:has-text('Damper')");
    await page.waitForSelector(".detail .big");
    await page.click("text=Change value");
    await page.click("text=Allow changes for this session");
    await page.fill("#new-value", "40");
    await page.click("button[data-act=write]");
    await page.waitForSelector(".slot-row.mine", { timeout: 15000 });

    unplug();
    await page.waitForSelector("[data-act=mstp-way-back]", { timeout: 20000 });
    assert.match(await page.textContent(".side-trunk"), /You still hold a value\. It stays held\. Releasing it needs the trunk again/);

    await page.click("#search-settings");
    await page.click("#link-ip");
    await page.click("#dialog [data-act=find]");
    await page.waitForSelector(".row[data-device='1001']", { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".side-trunk"));
    assert.equal(await api("mstp/trunk"), null, "the lost trunk is left behind");
    assert.equal((await api("held")).length, 1, "the value stays held");
  },
};
