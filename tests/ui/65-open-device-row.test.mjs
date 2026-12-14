import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A click on the row of the device that is already open comes back to its points without asking for
// them again; a device whose reading failed is read again.
const tree = (page, name) => page.locator(`.node[data-act=tree-device]:has-text("${name}")`);

export default {
  name: "Row of the open device",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    const asked = [];
    page.on("request", (request) => {
      if (/\/api\/devices\/\d+\/(read|points\/last)/.test(request.url())) asked.push(`${request.method()} ${new URL(request.url()).pathname}`);
    });
    const rows = await page.locator(".row[data-point], .row.group").count();

    await tree(page, "DDC4000_#21").click();
    await page.waitForTimeout(400);
    assert.deepEqual(asked, [], "the points are there already");
    assert.equal(await page.locator(".row[data-point], .row.group").count(), rows);
    assert.ok(await page.isVisible(".detail"), "its data show beside the list");

    // the list stays where it was, and several chosen rows stay chosen
    await page.setViewportSize({ width: 1400, height: 500 });
    const list = page.locator("#points-list");
    await page.waitForFunction(() => { const rows = document.getElementById("points-list"); return rows.scrollHeight > rows.clientHeight + 40; });
    const rowsOf = ".rows[data-list=points] .row[data-point]";
    await page.click(`${rowsOf} >> nth=0`);
    await page.click(`${rowsOf} >> nth=1`, { modifiers: ["Control"] });
    await list.evaluate((element) => { element.scrollTop = 40; });
    const top = await list.evaluate((element) => element.scrollTop);
    assert.ok(top > 0);
    await tree(page, "DDC4000_#21").click();
    assert.equal(await list.evaluate((element) => element.scrollTop), top, "the scroll position stays");
    assert.equal(await page.locator(".rows .row.active").count(), 2, "the chosen rows stay");
    // one chosen row is the point shown: the device data replace it
    await page.click(`${rowsOf} >> nth=0`);
    await tree(page, "DDC4000_#21").click();
    assert.equal(await page.locator(".rows .row.active").count(), 0);
    assert.ok(await page.isVisible(".detail .dhead"));

    // from another page the click leads back to the points, still without a question
    await page.click("[data-area=settings], a[href='#/settings']");
    await page.waitForSelector(".settings-group");
    await tree(page, "DDC4000_#21").click();
    await page.waitForSelector(".row[data-point], .row.group");
    assert.deepEqual(asked, []);

    // another device and back: that one is opened as before
    await openDevice(page, "AHU-01");
    // the rows of the device before are still there for a moment
    await page.waitForFunction(() => document.querySelector(".pagehead h1")?.textContent.includes("AHU-01"));
    assert.ok(asked.length > 0, "a device not open is asked for");

    // a reading that failed is tried again with the next click
    await page.route("**/api/devices/21/points/last", (route) => route.fulfill({ status: 502, json: { error: "no answer" } }));
    await tree(page, "DDC4000_#21").click();
    await page.waitForFunction(() => document.body.textContent.includes("no answer"));
    await page.unroute("**/api/devices/21/points/last");
    asked.length = 0;
    await openDevice(page, "DDC4000_#21");
    assert.ok(asked.some((request) => request.includes("/devices/21/")), "asked again after a failure");
  },
};
