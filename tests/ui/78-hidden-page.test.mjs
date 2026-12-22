import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A technician puts the laptop aside with the page in another tab: nothing may keep asking the
// plant while the page is out of view, and everything goes on when it comes back.
const DEVICE_ASKS = /\/api\/devices\/\d+\/(objects\/[^/]+\/[^/]+\/(value|properties)|values)|\/api\/devices\/\d+\/objects\/\d+\/\d+(\?|$)/;

/** Pretends the page is in another tab (or in view again) the way the browser tells it. */
const setHidden = (page, hidden) => page.evaluate((isHidden) => {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden });
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => (isHidden ? "hidden" : "visible") });
  document.dispatchEvent(new Event("visibilitychange"));
}, hidden);

export default {
  name: "Nothing asks a device while the page is out of view",
  async run({ page, base }) {
    const asked = [];
    page.on("request", (request) => { if (DEVICE_ASKS.test(request.url())) asked.push(request.url()); });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await page.waitForSelector(".detail.open");
    // the details of an open point ask for its value now and then
    await page.click(".detail .act-row button[data-act=watch-add]");
    await page.waitForSelector(".detail .act-row button[data-act=watch-remove-here][aria-pressed=true]");
    await page.keyboard.press("3");
    await page.waitForSelector("[data-keep=watch], .row.problem");

    await setHidden(page, true);
    // a round that was on its way may still land
    await page.waitForTimeout(2500);
    asked.length = 0;
    await page.waitForTimeout(5000);
    assert.deepEqual(asked, [], "asked while hidden");

    await setHidden(page, false);
    await page.waitForTimeout(3000);
    assert.ok(asked.length > 0, "the polls go on when the page comes back");
  },
};
