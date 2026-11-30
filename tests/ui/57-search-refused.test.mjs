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
    // a network error does the same: the list is back, nothing stays "running"
    await page.route("**/api/scan", (route) => (route.request().method() === "POST" ? route.abort() : route.continue()));
    await page.click("#search-settings");
    await page.click(".search-settings [data-act=find]");
    await page.waitForSelector(".strip.err");
    assert.equal(await page.locator(".row[data-device]").count(), 2);
    assert.equal(await page.locator(".progress").count(), 0);
    await page.unroute("**/api/scan");
    // showing a site is no refused search: the message goes; a second site makes the first one openable
    await page.click("#search-settings");
    await page.fill("#subnet", "127.0.0.8/29");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 0 && !document.querySelector(".progress") && !document.querySelector(".strip.err"), null, { timeout: 30000 });
    await page.route("**/api/scan", (route) => (route.request().method() === "POST"
      ? route.fulfill({ status: 400, json: { error: "the subnet is not valid" } })
      : route.continue()));
    await page.click("#search-settings");
    await page.click(".search-settings [data-act=find]");
    await page.waitForSelector(".strip.err");
    await page.unroute("**/api/scan");
    await page.click(".side .site-switch");
    await page.click(".site-choices [data-act=site-open]");
    await page.waitForFunction(() => !document.querySelector(".strip.err"));
    assert.equal(await page.locator(".row[data-device]").count(), 2);
  },
};
