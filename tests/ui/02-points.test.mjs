import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A controller with 170+ points named as paths: grouped by module, groups closed, search opens
// the matching ones, multi-state values show their texts.
export default {
  name: "Points: groups by module, search, state texts, details",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    const count = Number(await page.textContent(".seg [data-view=all] .n"));
    assert.ok(count >= 170, `${count} points`);
    assert.ok(await page.$$eval(".row[data-point]", (rows) => rows.length) >= 170, "a device opens showing its values");
    // keys: to the last row and back, and into the list's own search
    await page.keyboard.press("End");
    await page.waitForFunction(() => [...document.querySelectorAll(".row[data-point]")].at(-1).classList.contains("active"));
    await page.keyboard.press("Home");
    await page.waitForFunction(() => document.querySelector(".row[data-point]").classList.contains("active"));
    await page.keyboard.press("f");
    assert.equal(await page.evaluate(() => document.activeElement.id), "filter");
    await page.evaluate(() => document.activeElement.blur());
    await page.keyboard.press("Control+f");
    assert.equal(await page.evaluate(() => document.activeElement.id), "filter", "Ctrl+F goes to the search of the list");
    await page.evaluate(() => document.activeElement.blur());
    // the title bar: one line with the device, its facts and the two buttons of the device
    const bar = await page.locator(".nextbar").boundingBox();
    assert.ok(bar.height <= 48, `title bar ${bar.height} px`);
    assert.equal(await page.textContent(".pagehead h1"), "DDC4000_#21");
    assert.match(await page.textContent(".pagehead p"), /^Read \d\d:\d\d · 127\.0\.0\.3:\d+$/);
    assert.ok(await page.isVisible(".nextbar button[data-act=reload]"));
    // what acts on the device stands in the title bar, what acts on the list above the list
    for (const act of ["live-list", "compare-menu", "export-menu", "device-details"]) assert.ok(await page.isVisible(`.nextbar button[data-act=${act}]`), act);
    assert.equal(await page.$("[data-act=more-menu]"), null, "no menu More … any more");
    const toolbar = await page.textContent(".toolbar");
    assert.doesNotMatch(toolbar, /Read again|Live values|Device data|Read \d/);
    assert.equal(await page.$(".toolbar .chip"), null, "the time of the reading is no chip above the list");
    await page.click(".toolbar button[data-act=view-menu]");
    for (const act of ["group-by", "grouping-edit", "groups-all", "select-toggle", "read-winners"]) assert.ok(await page.isVisible(`.menu [data-act=${act}]`), act);
    await page.click(".toolbar button[data-act=view-menu]");
    // a quiet list: every row in normal weight, a point's state is told by its chips only
    const weight = (selector) => page.$eval(selector, (element) => Number(getComputedStyle(element).fontWeight));
    assert.equal(await weight(".row[data-point]:has-text('state') .name"), 400);
    assert.equal(await weight(".row.points:has(.chip) .name"), 400);
    // the heads name the number as the instance; the state text comes with its number, also when it is "None"
    assert.equal(await page.textContent(".row.points.head [data-key=id]"), "Instance ↕");
    assert.equal((await page.textContent(".row[data-point]:has-text('command') .value")).trim(), "None (1)");
    // every second row stands apart: neighbouring point rows have different grounds
    // counted over the point rows alone, so a group head in between does not repeat a shade
    const neighbours = await page.$$eval(".row.points:not(.head)", (rows) => rows.slice(1)
      .map((row, index) => getComputedStyle(row).backgroundColor !== getComputedStyle(rows[index]).backgroundColor));
    assert.ok(neighbours.length > 10 && neighbours.every(Boolean), "rows alternate");
    const groups = await page.$$eval(".row.group .name", (cells) => cells.map((cell) => cell.textContent));
    assert.ok(groups.includes("SY_Datsi.01"), groups.join(", "));
    await page.click(".row[data-point]:has-text('state')");
    await page.waitForSelector(".detail .big");
    assert.equal((await page.textContent(".detail .big")).trim(), "Running (2)");
    // by key there is no hover: the chosen row's description is shown whole
    await page.focus("#points-list");
    await page.keyboard.press("ArrowDown");
    await page.waitForFunction(() => {
      const desc = document.querySelector("#points-list:focus-visible .row.active .desc");
      return desc && getComputedStyle(desc).whiteSpace === "normal";
    });
    await page.fill("#filter", "Zone.07 temp");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-point]").length === 1);
    assert.match(await page.textContent(".row[data-point]"), /Out of service/);
  },
};
