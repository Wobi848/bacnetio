import { assert, open, openDevice, readListsInSearch, searchInUi, showSite } from "./helpers.mjs";

const rowNames = (page) => page.$$eval(".row[data-point] .name", (cells) => cells.map((cell) => cell.textContent));

// Navigation pane, table and details: the site, a device, its plant parts; the types through the list's
// Object types menu; old addresses lead here.
export default {
  name: "Workspace: navigation, table and details",
  async run({ page, base }) {
    await open(page, base, { area: "overview" });
    assert.equal(await page.evaluate(() => location.hash), "#/overview");
    assert.equal(await page.textContent("#next"), "Find devices");
    await readListsInSearch(page);
    await searchInUi(page);
    const devices = await page.$$eval(".node[data-act=tree-device] .label", (cells) => cells.map((cell) => cell.textContent));
    assert.deepEqual(devices.sort(), ["AHU-01", "DDC4000_#21"]);
    // a device not opened shows no parts yet, and opening the tree does not open the device
    await page.click(".node:has-text('DDC4000') [data-act=tree-toggle]");
    assert.match(await page.textContent(".tree"), /Plant parts show once the device is read/);
    // the types are known from the search, without opening the device
    assert.match(await page.textContent(".tree"), /Binary output/);
    assert.equal(await page.$("h1:has-text('DDC4000')"), null, "showing the parts and types does not open the device");
    await openDevice(page, "DDC4000_#21");
    assert.equal(await page.textContent(".pagehead h1"), "DDC4000_#21");
    // the toggle closes and opens the open device, each time
    const toggle = ".node:has-text('DDC4000') [data-act=tree-toggle]";
    const part = ".node[data-node='part:HZ_Kessel.01']";
    for (const shown of [false, true, false]) {
      await page.click(toggle);
      assert.equal(await page.getAttribute(toggle, "aria-expanded"), String(shown));
      assert.equal(Boolean(await page.$(part)), shown);
    }
    // the toggle left it closed; a click on its row expands it, a second one closes it again, and
    // the device stays open in the workspace each time
    const row = ".node[data-act=tree-device]:has-text('DDC4000')";
    for (const shown of [true, false]) {
      await page.click(row);
      assert.equal(await page.getAttribute(toggle, "aria-expanded"), String(shown));
      assert.equal(Boolean(await page.$(part)), shown);
      assert.equal(await page.textContent(".pagehead h1"), "DDC4000_#21");
    }
    // Open in the context menu of the open device opens it and leaves it as it is, closed here
    await page.click(row, { button: "right" });
    await page.click(".context-menu button:has-text('Open details')");
    await page.waitForFunction(() => !document.querySelector(".context-menu"));
    assert.equal(await page.getAttribute(toggle, "aria-expanded"), "false");
    // closed while it was the open one, it shows its parts again when opened anew
    await showSite(page);
    await openDevice(page, "DDC4000_#21");
    assert.ok(await page.$(part), "opening a device shows its parts");
    // a plant part from the names: the table shows only its points, the details the device's facts
    await page.click(".node[data-node='part:HZ_Kessel.01']");
    assert.equal((await rowNames(page)).length, 4);
    await page.waitForFunction(() => document.querySelector(".detail .facts")?.textContent.includes("Firmware"));
    // no choice between a tree by type and by plant any more, and no type nodes in the tree
    assert.equal(await page.$("[data-act=tree-view]"), null);
    assert.equal(await page.$(".node[data-node^='type:']"), null);
    // an object type: the menu above the list, a tick box and a count per type
    await page.click(".node[data-act=tree-device]:has-text('DDC4000')");
    await page.waitForSelector(".row.group");
    await page.click("button[data-act=types-menu]");
    assert.match(await page.textContent(".menu.types label:has-text('Binary output')"), /Binary output\s*\d+/);
    await page.check(".menu.types input[data-type='4']");
    const types = await page.$$eval(".row[data-point] .type", (cells) => cells.map((cell) => cell.textContent));
    assert.ok(types.length && types.every((type) => type === "BO"), types.join());
    // the device again: all its points in groups, and back to the site
    await page.click(".node[data-act=tree-device]:has-text('DDC4000')");
    await page.waitForSelector(".row.group");
    await showSite(page);
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2);
  },
};
