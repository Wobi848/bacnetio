import { assert, open, searchByApi } from "./helpers.mjs";

// bacnetio hangs: it keeps its port but answers nothing. The page says so, in other words than for
// an ended program, and takes the notice away by itself when the answers come again.
const NOTICE = "#outage:not([hidden])";
/** Two questions given up, each after the page's limit, and the pauses between them. */
const TOLD_WITHIN = 40000;

export default {
  name: "A bacnetio that hangs is told, and the notice goes when it answers again",
  async run({ page, base, api, hang, goOn }) {
    if (process.platform === "win32") return;
    await searchByApi(api);
    // it hangs while the page loads: what the page asked for by then stays open too, and must not
    // be taken for slow devices that hold up the question
    await page.route(/\/api\/(sites|held|log|recording|info)$/, async (route) => {
      hang();
      await route.continue();
    });
    await open(page, base, { area: "workspace" });
    await page.waitForSelector(".row[data-device]");
    await page.waitForSelector(NOTICE, { timeout: TOLD_WITHIN });
    assert.match(await page.textContent("#outage"), /BACnetIO does not answer.*still running.*old/s);
    assert.ok(await page.$eval("#toast", (toast) => toast.hidden), "a notice, not a toast");
    await page.unroute(/\/api\/(sites|held|log|recording|info)$/);
    goOn();
    await page.waitForSelector("#outage", { state: "hidden", timeout: TOLD_WITHIN });
    assert.equal(await page.locator(".row[data-device]").count(), 2, "the page is as it was");
  },
};
