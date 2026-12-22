import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A device goes off while its points are open with live values on. The server answers the round
// (after the device's patience) with every point as "not read"; the page must say so, not leave
// the old values standing as if they were live, and must go on by itself when the device is back.
const VALUES = /\/api\/devices\/\d+\/values$/;
const TOAST = "#toast:not([hidden])";

export default {
  name: "Live values: a device that stops answering is told, and read on when it is back",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "DDC_#21");
    let silent = false;
    await page.route(VALUES, async (route) => {
      const response = await route.fetch();
      const points = await response.json();
      const answer = silent ? points.map((point) => ({ ...point, value: "", state: null, error: "not read: the device stopped answering" })) : points;
      await route.fulfill({ response, json: answer });
    });
    await page.click(".nextbar button[data-act=live-list]");
    await page.waitForSelector(".nextbar button[data-act=live-list][aria-pressed=true]");
    silent = true;
    await page.waitForSelector(TOAST, { timeout: 15000 });
    const toast = await page.textContent("#toast");
    assert.match(toast, /does not answer/i, "the page says the device does not answer");
    assert.ok(await page.isVisible(".nextbar button[data-act=live-list][aria-pressed=true]"), "live values stay on: they go on when the device is back");
    silent = false;
    await page.waitForFunction(() => !document.querySelector(".row[data-point] .chip.err"), null, { timeout: 15000 });
  },
};
