import { assert, open, openDevice, searchByApi } from "./helpers.mjs";

// bacnetio started again: the page loads the new process, closes what rested on the old one
// (unlock, open object), asks the plant for nothing unasked, and keeps what the person typed and opened.
const POLL_WAIT = 12000;

export default {
  name: "A new bacnetio process: old unlock and object go, typed text and menus stay, nothing is read unasked",
  async run({ page, base, api, restart }) {
    await searchByApi(api);
    await open(page, base, { area: "workspace" });
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".detail .big");
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    await page.waitForSelector("#new-value");
    await page.fill("#filter", "Zone.07");
    await page.fill("#site-search", "AHU");
    await page.click("[data-act=site-menu]");
    await page.waitForSelector(".site-choices");

    // the points the new process remembers are gone: reading would ask the plant unasked
    await page.route("**/api/devices/*/points/last", (route) => route.fulfill({ json: null }));
    const asked = [];
    page.on("request", (request) => { if (request.method() === "POST" && request.url().includes("/api/devices/")) asked.push(request.url()); });
    // the answer that tells the new run is followed by a request that fails once
    let seen = null;
    let abortNext = false;
    await page.route("**/api/messages*", async (route) => {
      if (abortNext) {
        abortNext = false;
        await route.abort();
        return;
      }
      const response = await route.fetch();
      const body = await response.json();
      if (seen !== null && body.run !== seen) abortNext = true;
      seen = body.run;
      await route.fulfill({ response, json: body });
    });
    await page.waitForTimeout(3500);
    await restart();

    await page.waitForFunction(() => /not connected/.test(document.querySelector(".side .site-group .side-detail")?.textContent ?? ""), null, { timeout: 30000 });
    assert.equal(await page.locator("#new-value").count(), 0, "the unlock of the old process is gone");
    assert.equal(await page.locator(".detail .big").count(), 0, "the open point rested on the old process");
    assert.equal(await page.inputValue("#site-search"), "AHU", "the site search stays");
    assert.equal(await page.locator(".site-choices").count(), 1, "the open menu stays");
    await page.fill("#site-search", "");
    assert.equal(await page.textContent(".pagehead h1"), "AHU-01", "the open device stays");
    assert.equal(await page.inputValue("#filter"), "Zone.07", "typed text stays");
    assert.deepEqual(asked, [], "nothing is asked of the plant unasked");
    assert.ok(await page.$eval("#toast", (toast) => toast.hidden), "no error");
    await page.waitForSelector("#outage", { state: "hidden", timeout: POLL_WAIT });
  },
};
