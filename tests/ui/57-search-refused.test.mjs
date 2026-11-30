import { assert, open, searchInUi } from "./helpers.mjs";

// The server refuses a search (400): the devices found before stay listed, and the page says why.
export default {
  name: "A refused search keeps the device list and says why",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await page.route("**/api/scan", (route) => (route.request().method() === "POST"
      ? route.fulfill({ status: 400, json: { error: "the subnet is not valid" } })
      : route.continue()));
    await page.click("#search-settings");
    await page.click(".search-settings [data-act=find]");
    await page.waitForSelector(".strip.err");
    assert.match(await page.textContent(".strip.err"), /not started: the subnet is not valid/);
    assert.equal(await page.locator(".row[data-device]").count(), 2);
    assert.doesNotMatch(await page.textContent(".side-card"), /Search failed/);
    // a search that is accepted clears the message
    await page.unroute("**/api/scan");
    await page.click("#search-settings");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => !document.querySelector(".strip.err") && document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress"), null, { timeout: 30000 });
  },
};
