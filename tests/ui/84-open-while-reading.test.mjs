import { assert, open, searchInUi } from "./helpers.mjs";

// A technician opens a second device while the first is still being read. The end of the first
// reading must not tell the page that nothing is read any more: the second is, and its Stop stays.
const reading = { state: "running", phase: "limits", listed: 0, total: null, read: 0, points: [], notes: [], error: null, requests: [] };

export default {
  name: "Open another device while the first is still read",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    // both readings run on and on: the page asks for their progress and is told "still running"
    let releaseFirst;
    const firstMayEnd = new Promise((release) => { releaseFirst = release; });
    await page.route("**/points/last", (route) => route.fulfill({ json: null }));
    await page.route("**/api/devices/*/read", async (route) => {
      if (route.request().method() === "POST") return route.fulfill({ status: 202, body: "" });
      if (route.request().url().includes("/devices/1001/")) await firstMayEnd;
      return route.fulfill({ json: reading });
    });
    const stop = "button[data-act=stop-running]";
    await page.click('.node[data-act=tree-device]:has-text("AHU-01")');
    await page.waitForSelector(stop);
    await page.click('.node[data-act=tree-device]:has-text("DDC_#21")');

    // the first reading's last answer comes now, after the page moved on; its tail ends with the site's events
    const tailEnds = page.waitForResponse((response) => response.url().endsWith("/api/events"));
    releaseFirst();
    await tailEnds;
    await page.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
    assert.ok(await page.isVisible(stop), "the second device is still being read: Stop stays");
    assert.ok(await page.isVisible(".status .dot.busy"), "the status says so");
  },
};
