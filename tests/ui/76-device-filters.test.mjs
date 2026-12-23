import { assert, open, openFold, reload, SIM_PORT } from "./helpers.mjs";

async function searchAddress(page, address) {
  await page.click("#search-settings");
  await openFold(page, "narrow");
  await page.fill("#narrow-address", address);
  await page.click(".search-settings [data-act=find]");
}

const rows = (page) => page.$$eval(".row[data-device] .name", (cells) => cells.map((cell) => cell.firstChild.textContent.trim()).sort());
const waitForRows = (page, count) => page.waitForFunction((wanted) => document.querySelectorAll(".row[data-device]").length === wanted && !document.querySelector(".progress"), count, { timeout: 30000 });

// The device list (docs/concept-device-list.md): the result of the last search, the filters in
// their panel, the count, and what the exports and *Read object lists* take. The column Network
// stands in tests/web/device-filter.test.js (the simulators have no router).
export default {
  name: "Device list: result of the last search, filters, count, exports",
  async run({ page, base, api }) {
    await open(page, base);
    await searchAddress(page, `127.0.0.2:${SIM_PORT}`);
    await waitForRows(page, 1);
    // the first search of a site marks nothing new, and has no switch: every device answered it
    assert.equal(await page.$(".last-view"), null);
    assert.equal(await page.$(".row[data-device] [data-mark]"), null);
    assert.equal(await page.$("[data-key=network]"), null, "no routed device, no column Network");

    // a narrowed search adds to the list and stands on its own result
    await searchAddress(page, `127.0.0.3:${SIM_PORT}`);
    await waitForRows(page, 1);
    const found = rows(page);
    assert.equal((await found).length, 1);
    assert.match(await page.textContent(".last-view"), /Only the result of the last search 1\s*All devices 2/);
    assert.equal(await page.getAttribute(".last-view button[data-view=found]", "aria-pressed"), "true");
    assert.equal(await page.$$eval(".row[data-device] [data-mark=new]", (marks) => marks.length), 1);
    assert.equal(await page.$("[data-mark=found]"), null, "under the last result every row has it, so it is left out");
    assert.match(await page.textContent(".device-count"), new RegExp(`^1 of 2 devices \\(search address 127\\.0\\.0\\.3:${SIM_PORT}\\)$`));

    await page.click(".last-view button[data-view=all]");
    await waitForRows(page, 2);
    assert.equal(await page.$$eval(".row[data-device] [data-mark=found]", (marks) => marks.length), 1, "under All devices the found one is marked");
    assert.equal(await page.$(".device-count"), null, "everything is shown, so there is no count");

    // the search text: a word of one device
    await page.fill("#device-filter", "ahu");
    await waitForRows(page, 1);
    assert.deepEqual(await rows(page), ["AHU-01"]);
    assert.match(await page.textContent(".device-count"), /^1 of 2 devices \(filtered\)$/);

    // what is shown is what the exports and the object lists take, and the menu says how many
    await page.click("[data-act=export-menu]");
    assert.match(await page.textContent(".menu.exports .check"), /Only the 1 shown devices/);
    assert.match(await page.getAttribute(".menu.exports a[href^='/api/devices.csv']", "href"), /\/api\/devices\.csv\?devices=\d+$/);
    await page.click(".menu.exports .check input");
    assert.equal(await page.getAttribute(".menu.exports a[href^='/api/devices.csv']", "href"), "/api/devices.csv", "the tick off takes everything");
    await page.click(".menu.exports .check input");
    await page.keyboard.press("Escape");
    await page.click("[data-act=lists-menu]");
    assert.match(await page.textContent("[data-act=lists-shown]"), /Of the shown devices \(1\)/);
    assert.match(await page.textContent("[data-act=lists-all]"), /Of all devices \(2\)/);
    await page.keyboard.press("Escape");

    await page.fill("#device-filter", "");
    await waitForRows(page, 2);
    // a hidden device stays chosen: *Of the selected devices* counts the shown ones, and both again when both show
    await page.click("#devices-list .row[data-device] >> nth=0");
    await page.click("#devices-list .row[data-device] >> nth=1", { modifiers: ["Control"] });
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device].active").length === 2);
    await page.fill("#device-filter", "ahu");
    await waitForRows(page, 1);
    await page.click("[data-act=lists-menu]");
    assert.match(await page.textContent("[data-act=lists-chosen]"), /Of the selected devices \(1\)/);
    await page.keyboard.press("Escape");
    await page.fill("#device-filter", "");
    await waitForRows(page, 2);
    await page.click("[data-act=lists-menu]");
    assert.match(await page.textContent("[data-act=lists-chosen]"), /Of the selected devices \(2\)/);
    await page.keyboard.press("Escape");

    // the panel: filters act at once, each stands as a chip, a list emptied says so
    await page.fill("#device-filter", "");
    await waitForRows(page, 2);
    await page.click("[data-act=filters-menu]");
    await page.fill("#filter-vendor", "no such maker");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 0);
    assert.match(await page.textContent("[data-act=filters-menu]"), /Filters \(1\)/);
    assert.match(await page.textContent(".toolbar .filters"), /Vendor or model: no such maker/);
    assert.match(await page.textContent("#devices-list .empty"), /No device matches the filters\./);
    await page.click(".menu.device-filters [data-act=close-menu]");
    await page.click("#devices-list [data-act=device-filters-reset]");
    await waitForRows(page, 2);
    assert.equal(await page.$(".toolbar .filters"), null);

    await page.click("[data-act=filters-menu]");
    await page.check("input[data-filter=state][data-value=read]");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 0);
    await page.check("input[data-filter=state][data-value=not_read]");
    await waitForRows(page, 2);
    assert.equal(await page.$(".toolbar .filters"), null, "both of a pair cancel out");
    await page.uncheck("input[data-filter=state][data-value=read]");
    await waitForRows(page, 2);
    await page.click(".menu.device-filters [data-act=device-filters-reset]");
    await page.keyboard.press("Escape");

    // the panel's title stands above its first group, and its foot buttons stay in the window while the groups scroll
    const original = page.viewportSize();
    for (const [width, height] of [[1366, 800], [390, 844]]) {
      await page.setViewportSize({ width, height });
      await page.click("[data-act=filters-menu]");
      const layout = await page.evaluate(() => {
        const box = (selector) => document.querySelector(selector).getBoundingClientRect();
        const title = box(".menu.device-filters h3");
        const first = box(".menu.device-filters .filter-group");
        const foot = box(".menu.device-filters .row.end");
        return { titleBottom: title.bottom, titleLeft: title.left, firstTop: first.top, firstLeft: first.left, footBottom: foot.bottom, footTop: foot.top, window: innerHeight };
      });
      const where = `at ${width}x${height}`;
      assert.ok(layout.titleBottom <= layout.firstTop + 1, `the title stands above the first group ${where}`);
      assert.ok(Math.abs(layout.titleLeft - layout.firstLeft) <= 2, `the title and the first group start at the same edge ${where}`);
      assert.ok(layout.footBottom <= layout.window && layout.footTop >= 0, `the foot buttons are inside the window ${where}`);
      await page.keyboard.press("Escape");
    }
    // too low for all groups: they scroll in one column between the title and the foot buttons, and
    // a tick further down leaves them where they were
    await page.setViewportSize({ width: 1366, height: 340 });
    await page.click("[data-act=filters-menu]");
    const low = await page.evaluate(() => {
      const box = (selector) => document.querySelector(`.menu.device-filters ${selector}`).getBoundingClientRect();
      const panel = document.querySelector(".menu.device-filters").getBoundingClientRect();
      const body = document.querySelector(".menu.device-filters .filter-body");
      return { panel, title: box("h3"), body: box(".filter-body"), foot: box(".row.end"), scrolls: body.scrollHeight > body.clientHeight };
    });
    assert.ok(low.scrolls, "the groups scroll in a low window");
    assert.ok(low.title.bottom <= low.body.top + 1 && low.body.bottom <= low.foot.top + 1, `one column: ${JSON.stringify(low)}`);
    assert.ok(low.foot.right <= low.panel.right && low.foot.bottom <= low.panel.bottom, `the foot buttons are inside the panel: ${JSON.stringify(low)}`);
    const alarmTick = "input[data-filter=state][data-value=alarm]";
    await page.locator(alarmTick).scrollIntoViewIfNeeded();
    const scrolled = await page.$eval(".filter-body", (body) => body.scrollTop);
    assert.ok(scrolled > 0, "the last ticks are further down");
    await page.check(alarmTick);
    await page.waitForFunction(() => document.querySelector(".toolbar .filters"));
    assert.equal(await page.$eval(".filter-body", (body) => body.scrollTop), scrolled, "a tick keeps the scroll position");
    await page.uncheck(alarmTick);
    await page.keyboard.press("Escape");
    await page.setViewportSize(original);
    // the words of a tick are plain words, only addresses are set in the monospace face
    await page.click("[data-act=filters-menu]");
    const family = (selector) => page.locator(selector).evaluate((element) => getComputedStyle(element).fontFamily);
    assert.notEqual(await family(".device-filters input[data-value=answers] ~ span"), await family(".device-filters #filter-address"), "a state word is no address");
    await page.keyboard.press("Escape");

    // a half-typed address is refused by the server: its words stand in the panel, and the list keeps every device
    await page.click("[data-act=filters-menu]");
    await page.fill("#filter-address", "192.168.");
    await page.waitForSelector(".menu.device-filters [role=alert]");
    assert.notEqual((await page.textContent(".menu.device-filters [role=alert]")).trim(), "");
    assert.equal((await rows(page)).length, 2);
    await page.fill("#filter-address", "");
    await page.waitForFunction(() => !document.querySelector(".menu.device-filters [role=alert]"));
    await page.keyboard.press("Escape");

    // a result of the last search that found nothing among the shown: the way back to all
    await page.click(".last-view button[data-view=found]");
    await waitForRows(page, 1);
    await page.fill("#device-filter", "ahu");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 0);
    assert.match(await page.textContent("#devices-list .empty"), /No device matches the filters\./);
    await page.fill("#device-filter", "");
    await waitForRows(page, 1);

    // the filters are not kept: a page loaded again starts on all devices
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    await waitForRows(page, 2);
    assert.equal(await page.getAttribute(".last-view button[data-view=all]", "aria-pressed"), "true");
    const scan = await api("scan");
    assert.deepEqual(scan.last_search.found.length, 1, "the site keeps the last search");

    // the phone: the filters stay reachable and nothing scrolls sideways
    await page.setViewportSize({ width: 390, height: 800 });
    await page.click("[data-act=filters-menu]");
    const panel = await page.locator(".menu.device-filters").boundingBox();
    assert.ok(panel.x >= 0 && panel.x + panel.width <= 390, `the panel fits the phone: ${JSON.stringify(panel)}`);
    await page.keyboard.press("Escape");
    assert.equal(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), true);
  },
};
