import { assert, open, searchInUi } from "./helpers.mjs";

// One ReadProperty by hand from a device's details: the answer or the refusal with the time it took,
// without an unlock, and in the request log (docs/field/2026-11-26-mstp-net36-devices-18-19.md).
export default {
  name: "One ReadProperty by hand",
  async run({ page, base, api }) {
    await open(page, base);
    await searchInUi(page);
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.click("button[data-act=requests]");
    await page.click("button[data-act=one-open]");
    // the device object's name to start with
    assert.equal(await page.inputValue("#one-type"), "8");
    assert.equal(await page.inputValue("#one-instance"), "1001");
    assert.equal(await page.inputValue("#one-property"), "object-name");
    assert.equal(await page.inputValue("#one-index"), "");
    await page.click("button[data-act=one-send]");
    await page.waitForSelector(".single-result[data-outcome=value]");
    assert.match(await page.textContent(".single-result"), /AHU-01[\s\S]*\d+ ms/);
    await page.waitForFunction(() => /ReadProperty object-name of Device 1001, by hand/.test(document.querySelector(".detail .requests")?.textContent ?? ""));
    // a refusal is the device's answer, in words
    await page.fill("#one-property", "present-value");
    await page.click("button[data-act=one-send]");
    await page.waitForSelector(".single-result[data-outcome=refused]");
    assert.match(await page.textContent(".single-result"), /does not have this property[\s\S]*\d+ ms/);
    // another object, by property number
    await page.selectOption("#one-type", "0");
    await page.fill("#one-instance", "1");
    await page.fill("#one-property", "77");
    await page.click("button[data-act=one-send]");
    await page.waitForSelector(".single-result[data-outcome=value]");
    assert.match(await page.textContent(".single-result"), /Supply air temp/);
    // no number, nothing sent; a name that is none is refused by the server in words
    await page.fill("#one-instance", "one");
    await page.click("button[data-act=one-send]");
    await page.waitForSelector("#toast:has-text('whole numbers')");
    await page.fill("#one-instance", "1");
    await page.fill("#one-property", "colour");
    await page.click("button[data-act=one-send]");
    await page.waitForSelector(".single-result[data-outcome=failed]");
    assert.match(await page.textContent(".single-result"), /colour is no property/);
    // it only reads: nothing to unlock and nothing in the log of changes
    assert.equal((await api("log")).length, 0);
    await page.click("button[data-act=one-close]");
    assert.equal(await page.$("#one-property"), null);
  },
};
