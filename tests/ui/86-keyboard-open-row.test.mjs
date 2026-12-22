import { assert, focusOn, open, searchInUi } from "./helpers.mjs";

// A row that opens a device (a search result of the site search, a problem, a watched point) is a
// button for the keyboard too: Tab reaches it, Enter opens the device.
export default {
  name: "A found device opens from the keyboard",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await page.keyboard.press("/");
    await page.keyboard.type("AHU");
    await page.waitForSelector(".row[data-open-device='1001']");
    assert.equal(await page.locator(".row[data-open-device='1001']").evaluate((row) => row.tabIndex), 0, "the row is a stop of the Tab key");
    await focusOn(page, ".row[data-open-device='1001']");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    assert.equal(await page.textContent(".pagehead h1"), "AHU-01");
    assert.equal(await page.locator("#site-search").inputValue(), "", "the search is over once a result is opened");
  },
};
