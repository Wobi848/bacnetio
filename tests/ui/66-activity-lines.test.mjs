import { assert, focusOn, open, openDevice, searchInUi, showSite } from "./helpers.mjs";

// The activity drawer by keyboard and what only shows with a slow device: a line copies itself
// (Ctrl+C and the context menu) and opens its device with Enter, the search has its line, the head
// names the device that holds things up, the height goes by arrow keys and back by a double click.
const height = async (page) => (await page.locator("#activity").boundingBox()).height;

export default {
  name: "Activity drawer: lines, keyboard, waiting",
  async run({ page, base }) {
    let waiting = [];
    await page.route("**/api/traffic*", async (route) => {
      const response = await route.fetch();
      await route.fulfill({ response, json: { ...(await response.json()), waiting } });
    });
    await open(page, base, { area: "workspace" });
    await page.evaluate(() => {
      Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (text) => { window.copied = text; } } });
    });
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    await showSite(page);
    await page.keyboard.press("t");
    await page.waitForSelector("#activity .act-line");

    // the search: its Who-Is with the I-Am it brought
    await page.locator("#activity .act-line:has-text('Who-Is')", { hasText: /\(search\).*\d+ I-Am/s }).first().waitFor();

    // who holds things up now, by name, by number and by address alone
    await page.waitForFunction(() => /nothing waiting/i.test(document.getElementById("activity-now").textContent));
    waiting = [{ device: 21, name: "DDC4000_#21", count: 2 }, { device: 77, name: null, count: 1 }];
    await page.waitForFunction(() => /3 waiting/.test(document.getElementById("activity-now").textContent));
    assert.match(await page.textContent("#activity-now"), /DDC4000_#21 2 · .*77 1/);

    // a line copies itself, by key and from its menu
    const line = page.locator("#activity .act-line:has-text('DDC4000_#21')").first();
    await focusOn(page, line);
    await page.keyboard.press("Control+c");
    await page.waitForFunction(() => window.copied?.includes("DDC4000_#21"));
    assert.match(await page.evaluate(() => window.copied), /^\d\d:\d\d:\d\d\.\d{3} {2}By hand {2}DDC4000_#21 {2}\S+.* {2}(\d+ ms|\d+\.\d s) {2}ok$/);
    await page.evaluate(() => { window.copied = null; });
    await line.click({ button: "right" });
    await page.click(".context-menu >> text=Copy line");
    await page.waitForFunction(() => window.copied?.includes("DDC4000_#21"));

    // the height by the arrow keys at the edge, and back by a double click
    const before = await height(page);
    await focusOn(page, "#activity .act-resize");
    await page.keyboard.press("ArrowUp");
    await page.keyboard.press("ArrowUp");
    assert.ok(Math.abs((await height(page)) - before - 32) <= 2, "two steps higher");
    await page.keyboard.press("ArrowDown");
    assert.ok(Math.abs((await height(page)) - before - 16) <= 2, "one step back");
    await page.dblclick("#activity .act-resize");
    assert.ok(Math.abs((await height(page)) - before) <= 2, "its own height again");

    // Enter on a line opens its device
    await focusOn(page, line);
    await page.keyboard.press("Enter");
    await page.waitForFunction(() => document.querySelector(".pagehead h1")?.textContent.includes("DDC4000_#21"));
  },
};
