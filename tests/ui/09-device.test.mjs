import { assert, open, searchInUi } from "./helpers.mjs";

// The chosen device's facts stand beside the list, or cover it at phone width; setting its clock needs the unlock.
export default {
  name: "Device details and clock",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await page.setViewportSize({ width: 1400, height: 900 });
    assert.equal(await page.locator(".detail").count(), 0, "no column until a device is chosen");
    assert.equal(await page.locator(".resize[data-panel=detail]").isVisible(), false, "no border without a column");
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForFunction(() => document.querySelector(".detail .facts")?.textContent.includes("Firmware"));
    // the simulators with objects refuse GetEventInformation, but know GetAlarmSummary: an empty list
    // (a refusal in words is tested in tests/alarms.rs)
    await page.waitForFunction(() => /No active alarms|does not give its active alarms/.test(document.querySelector(".detail").textContent));
    await page.click("button[data-act=toggle-commands]");
    await page.click("button[data-act=ask-clock]");
    await page.click("text=Allow changes for this session");
    await page.click("button[data-act=set-clock]");
    await page.waitForFunction(() => /sent to the device/.test(document.getElementById("toast").textContent));
    // like every write, setting the clock is logged
    await page.keyboard.press("5");
    await page.waitForFunction(() => /sent the time \d{4}-\d\d-\d\d/.test(document.querySelector(".rows")?.textContent));
    assert.doesNotMatch(await page.textContent(".rows"), /AHU-01 · /);
    assert.match(await page.textContent(".rows"), /AHU-01\s*sent the time/);

    // the point list: no column until a point is chosen; the device's data open from three places
    await page.keyboard.press("1");
    await page.dblclick(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector(".row[data-point], .row.group");
    assert.equal(await page.locator(".detail").count(), 0, "no column with no point chosen");
    await page.click("[data-act=more-menu]");
    await page.click("[data-act=device-details]");
    await page.waitForSelector(".detail .facts");
    await page.click(".detail [data-act=close-device-data]");
    assert.equal(await page.locator(".detail").count(), 0, "Close shuts the column");
    await page.click(".node[data-act=tree-device]:has-text('AHU-01')");
    await page.waitForSelector(".detail .facts");
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".detail").count(), 0, "Esc shuts the column");
    await page.click(".node[data-act=tree-device]:has-text('AHU-01')", { button: "right" });
    await page.click(".context-menu button:has-text('Device data')");
    await page.waitForSelector(".detail .facts");
    await page.click(".row[data-point] >> nth=0");
    await page.waitForSelector(".detail .big");
    assert.equal(await page.locator(".detail [data-act=close-device-data]").count(), 0, "a point replaces the device data");

    // at phone width the device data cover the list from More → Device data, and Back shuts them for
    // good: a wider window afterwards shows no column either
    await page.keyboard.press("Escape");
    await page.setViewportSize({ width: 390, height: 844 });
    await page.click("[data-act=more-menu]");
    await page.click("[data-act=device-details]");
    await page.waitForSelector(".detail.open .facts");
    assert.equal(await page.locator(".detail.open .back").isVisible(), true, "Back closes the data on a phone");
    await page.click(".detail.open .back");
    await page.waitForFunction(() => !document.querySelector(".detail.open"));
    await page.setViewportSize({ width: 1400, height: 900 });
    assert.equal(await page.locator(".detail .facts").count(), 0, "the data closed by Back stay closed when the window widens");

  },
};
