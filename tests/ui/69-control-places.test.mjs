import { assert, focusOn, open, openDevice, searchInUi, showSite } from "./helpers.mjs";

// docs/concept-control-places.md section 5: every control stands where it acts. The test goes
// through the table of that section and finds each function at its new place, working.

const bar = ".nextbar";
const menu = ".menu.exports";

/** Opens a menu from its button, runs `inside`, closes it with Esc and sees the focus back on the button. */
async function inMenu(page, place, opener, inside) {
  await page.click(`${place} button[data-act=${opener}]`);
  await page.waitForSelector(menu);
  assert.equal(await page.getAttribute(`${place} button[data-act=${opener}]`, "aria-expanded"), "true");
  await inside();
  if (await page.$(menu)) await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector(".menu.exports"));
  // and stays there when the page draws anew
  await page.evaluate(async () => (await import("/store.js")).render());
  assert.equal(await page.evaluate(() => document.activeElement?.dataset.act), opener, `${opener}: the focus returns to its button`);
}

const pressed = (page, selector) => page.getAttribute(selector, "aria-pressed");

/** The functions of the old menu More …, each at its new place. */
async function throughTable(page, width) {
  const where = `at ${width} px`;
  assert.equal(await page.$("[data-act=more-menu]"), null, `no menu More … ${where}`);
  // the facts of the title bar: no count of points and no maker
  assert.doesNotMatch(await page.textContent(".pagehead p"), /data points|Acme|Vendor/);

  // title bar: Live values, a toggle
  assert.equal(await pressed(page, `${bar} [data-act=live-list]`), "false");
  await page.click(`${bar} [data-act=live-list]`);
  assert.equal(await pressed(page, `${bar} [data-act=live-list]`), "true", `live values on ${where}`);
  await page.click(`${bar} [data-act=live-list]`);
  assert.equal(await pressed(page, `${bar} [data-act=live-list]`), "false");

  // Compare ▾: with another device, with an earlier state
  await inMenu(page, bar, "compare-menu", async () => {
    assert.ok(await page.isVisible(`${menu} [data-act=compare-start]`));
    assert.ok(await page.isVisible(`${menu} [data-act=ref-save]`));
    assert.match(await page.textContent(menu), /With another device[\s\S]*With an earlier state/);
  });
  await page.click(`${bar} [data-act=compare-menu]`);
  await page.click(`${menu} [data-act=ref-save]`);
  await page.waitForSelector("[data-view=changed]", { state: "attached" });
  await inMenu(page, bar, "compare-menu", async () => {
    assert.match(await page.textContent(`${menu} [data-act=ref-save]`), /New reference/);
  });
  await page.click(`${bar} [data-act=compare-menu]`);
  await page.click(`${menu} [data-act=compare-start]`);
  await page.waitForSelector(".compare-choices");
  await page.keyboard.press("Escape");
  await page.waitForFunction(() => !document.querySelector(".compare-choices"));

  // Export ▾: the tick turns the two table files into the ones with priorities and keeps the menu open
  await inMenu(page, bar, "export-menu", async () => {
    const link = (end) => `${menu} a[href^='/api/devices/1001/points${end}']`;
    assert.ok(await page.isVisible(link(".xlsx")) && await page.isVisible(link(".csv")));
    assert.equal(await page.isChecked("#export-priorities"), false, "off by default");
    await page.check("#export-priorities");
    assert.ok(await page.isVisible(menu), "the tick keeps the menu open");
    assert.ok(await page.isVisible(link("-priorities.xlsx")) && await page.isVisible(link("-priorities.csv")));
    assert.equal(await page.$(link(".csv")), null);
    assert.ok(await page.getAttribute("#export-priorities", "id"));
    await page.uncheck("#export-priorities");
    for (const href of ["points.ede.csv", "points.ede-states.csv"]) assert.ok(await page.isVisible(`${menu} a[href$='${href}']`), href);
    assert.ok(await page.isVisible(`${menu} [data-act=print-open]`));
    await focusOn(page, page.locator(`${menu} a, ${menu} button`).last());
    const stops = new Set();
    for (let step = 0; step < 12; step += 1) {
      await page.keyboard.press("ArrowUp");
      stops.add(await page.evaluate(() => document.activeElement?.id));
    }
    assert.ok(stops.has("export-priorities"), "the arrow keys stop at the tick box");
  });

  // the list's own tools under View ▾, in the toolbar
  assert.equal(await page.$(`${bar} [data-act=view-menu]`), null);
  await inMenu(page, ".toolbar", "view-menu", async () => {
    await page.click("[data-act=group-by][data-by=type]");
    assert.equal(await pressed(page, "[data-act=group-by][data-by=type]"), "true");
    assert.ok(await page.isVisible(menu), "the choice keeps the menu open");
    await page.waitForSelector(".row.group[data-group^='bytype:']");
    await page.click("[data-act=group-by][data-by=plant]");
    await page.waitForSelector(".row.group[data-group^='kind:'], .row.group[data-group^='part:']");
  });
  await page.click(".toolbar [data-act=view-menu]");
  await page.click(`${menu} [data-act=groups-all][data-open=false]`);
  assert.equal(await page.$(".row[data-point]"), null, `all groups closed ${where}`);
  await page.click(".toolbar [data-act=view-menu]");
  await page.click(`${menu} [data-act=groups-all][data-open=true]`);
  await page.waitForSelector(".row[data-point]");
  await page.click(".toolbar [data-act=view-menu]");
  await page.click(`${menu} [data-act=grouping-edit]`);
  await page.waitForSelector("#grouping-pattern");
  assert.equal(await page.$(".grouping-panel [data-act=group-by]"), null, "the choice by type is in the menu, not in the panel");
  await page.click("[data-act=grouping-cancel]");
  await page.click(".toolbar [data-act=view-menu]");
  await page.click(`${menu} [data-act=select-toggle]`);
  await page.waitForSelector(".pick-bar");
  await page.click(".toolbar [data-act=view-menu]");
  assert.equal(await pressed(page, `${menu} [data-act=select-toggle]`), "true");
  assert.equal(await page.isDisabled(`${menu} [data-act=read-winners]`), false);
  await page.click(`${menu} [data-act=select-toggle]`);
  assert.equal(await page.$(".pick-bar"), null);
}


/** Below 1200 px a click only chooses; Open data points stands left of Search again, from 1200 px only in the column. */
async function openDeviceListChecks(page) {
  const devices = { 1100: "title bar", 1366: "column", 390: "title bar" };
  for (const [width, place] of Object.entries(devices)) {
    await page.setViewportSize({ width: Number(width), height: 800 });
    const where = `at ${width} px`;
    await page.waitForSelector(".row[data-device]");
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.click(".row[data-device]:has-text('DDC')", { modifiers: ["Control"] });
    assert.equal(await page.locator(".row[data-device].active").count(), 2, `Ctrl chooses several ${where}`);
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.click(".row[data-device]:has-text('AHU-01')", { button: "right" });
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".detail.open").count(), 0, `a click and a right click only choose ${where}`);
    const inBar = await page.isVisible(`${bar} [data-act=open-device]`);
    assert.equal(inBar, place === "title bar", `Open data points in the ${place} ${where}`);
    assert.equal(await page.locator(".detail [data-act=open-device]").isVisible(), place === "column", `Open data points in the column ${where}`);
    assert.equal(await page.isVisible(`${bar} [data-act=device-details]`), place === "title bar", `Device data in the ${place} ${where}`);
    if (inBar) {
      const order = await page.$$eval(`${bar} .bar-acts > *, ${bar} #next`, (nodes) => nodes.map((node) => (node.id === "next" ? "next" : node.dataset.act)));
      assert.deepEqual(order.slice(-3), ["device-details", "open-device", "next"], `Device data, Open data points, Search again ${where}`);
      await page.click(`${bar} [data-act=device-details]`);
      await page.waitForSelector(".detail.open .facts");
      assert.ok(await page.isVisible(".detail.open .open-points"), `Open data points in the column over the list ${where}`);
      await page.click(".detail.open [data-act=close-detail]");
      assert.equal(await page.locator(".detail.open").count(), 0);
      const { rows, room } = await page.evaluate(() => {
        const acts = document.querySelector(".nextbar .next-acts");
        const items = [...acts.querySelectorAll(":scope > *, :scope > .bar-acts > *")].filter((node) => node.getBoundingClientRect().width > 0 && !node.classList.contains("gap"));
        const boxes = items.map((node) => { const box = node.getBoundingClientRect(); return { act: node.id === "next" ? "next" : node.dataset.act, left: box.left, right: box.right, top: Math.round(box.top) }; });
        const rows = [];
        for (const box of boxes) {
          const row = rows.find((candidate) => Math.abs(candidate[0].top - box.top) < 6);
          if (row) row.push(box); else rows.push([box]);
        }
        return { rows, room: acts.getBoundingClientRect().right };
      });
      const rowOf = (act) => rows.findIndex((row) => row.some((box) => box.act === act));
      const open = rows.flat().find((box) => box.act === "open-device");
      const next = rows.flat().find((box) => box.act === "next");
      if (open.right + 8 + (next.right - next.left) <= room) assert.equal(rowOf("open-device"), rowOf("next"), `Open data points and Search again in one row ${where}`);
      rows.slice(0, -1).forEach((row, index) => {
        const follower = rows[index + 1][0];
        assert.ok(row.at(-1).right + 8 + (follower.right - follower.left) > room, `row ${index} has no room for ${follower.act} ${where}`);
      });
    }
  }
}

export default {
  name: "Every control stands where it acts",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);

    // device list: what acts on the list is in the title bar; Search again never moves
    for (const act of ["locate-menu", "lists-menu", "export-menu"]) {
      assert.ok(await page.isVisible(`${bar} [data-act=${act}]`), act);
      assert.equal(await page.$(`.toolbar [data-act=${act}]`), null, `${act} is not in the toolbar`);
    }
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    // found and measured in one step: the page redraws between two calls
    const search = async () => {
      const handle = await page.waitForFunction(() => {
        const box = document.querySelector("#next")?.getBoundingClientRect();
        return box?.width ? { x: box.x, y: box.y, width: box.width, height: box.height } : null;
      });
      return handle.jsonValue();
    };
    assert.equal(await page.textContent("#next"), "Search again");
    const before = await search();
    await openDeviceListChecks(page);
    await page.setViewportSize({ width: 1500, height: 900 });
    await page.keyboard.press("Escape");
    await page.click(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector(".detail [data-act=open-device]");
    assert.deepEqual(await search(), before, "Search again keeps its place when a device is chosen");
    assert.equal(await page.isVisible(`${bar} [data-act=open-device]`), false, "from 1200 px Open data points is only in the column");
    assert.equal(await page.$(".toolbar [data-act=find]"), null);
    assert.equal(await page.getAttribute(".detail .dhead + *", "data-act"), "open-device", "below the name and maker in the column");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    await showSite(page);
    await page.dblclick(".row[data-device]:has-text('AHU-01')");
    await page.waitForSelector(".row[data-point], .row.group");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });

    // points page at a wide and a phone window
    await page.setViewportSize({ width: 1366, height: 800 });
    await throughTable(page, 1366);

    // Device data: a toggle at the far right of the title bar, above its column
    const toggle = `${bar} [data-act=device-details]`;
    assert.equal(await pressed(page, toggle), "false");
    assert.ok(await page.isVisible(".toolbar .seg") && !(await page.isVisible("#view-select")), "without the column the views are buttons at 1366 px");
    await page.click(toggle);
    await page.waitForSelector(".detail .facts");
    assert.equal(await pressed(page, toggle), "true");
    const last = await page.$$eval(`${bar} .bar-acts > *`, (nodes) => nodes.at(-1).dataset.act);
    assert.equal(last, "device-details", "the far right of the buttons");
    // with the column open the views are a select field and the toolbar stays in one row
    assert.ok(await page.isVisible("#view-select"));
    assert.equal(await page.isVisible(".toolbar .seg"), false);
    assert.ok(await page.evaluate(() => document.querySelector(".toolbar").getBoundingClientRect().height < 60), "the toolbar is one row");
    await page.click(toggle);
    assert.equal(await page.locator(".detail").count(), 0, "the toggle closes the column");
    assert.equal(await pressed(page, toggle), "false");

    // the point's details: value right under name and type, Watch and Record as whole buttons
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await page.waitForSelector(".detail .big");
    const gap = await page.evaluate(() => document.querySelector(".detail .big").getBoundingClientRect().top - document.querySelector(".detail .dhead").getBoundingClientRect().bottom);
    assert.ok(gap < 24, "the value stands directly under the head");
    assert.equal(await page.$(".dhead [data-act=copy-name]"), null, "Copy name is not in the head");
    assert.equal(await page.$(".act-row .seg"), null);
    const buttons = await page.$$eval(".act-row .toggles button", (nodes) => nodes.map((node) => ({ act: node.dataset.act, radius: getComputedStyle(node).borderTopLeftRadius, right: getComputedStyle(node).borderTopRightRadius })));
    assert.deepEqual(buttons.map((button) => button.act), ["watch-add", "rec-add", "copy-name"], "Copy name after Watch and Record");
    for (const button of buttons) assert.equal(button.radius, button.right, "a whole button, no cut corner");

    // the head of the table: Description as large as the other heads
    const sizes = await page.$$eval(".row.points.head [role=columnheader] .sort", (nodes) => nodes.map((node) => getComputedStyle(node).fontSize));
    assert.ok(sizes.length >= 5 && new Set(sizes).size === 1, `the heads share one size: ${sizes}`);

    // the navigation pane: Settings and Help look like the other rows
    const look = (selector) => page.$eval(selector, (node) => { const style = getComputedStyle(node); return [style.borderTopWidth, style.boxShadow, style.fontWeight, style.height, style.borderRadius].join("|"); });
    const row = await look(".tabs a[data-area=log]");
    assert.equal(await look("a.settings-link:not(.help-link)"), row, "Settings");
    assert.equal(await look("a.help-link"), row, "Help");

    // the phone: the same functions, nothing scrolls sideways
    await page.setViewportSize({ width: 390, height: 844 });
    await page.keyboard.press("Escape");
    await throughTable(page, 390);
    await page.click(toggle);
    await page.waitForSelector(".detail.open .facts");
    assert.equal(await pressed(page, toggle), "true");
    await page.click(".detail.open .back");
    await page.waitForFunction(() => !document.querySelector(".detail.open"));
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "nothing scrolls sideways at 390 px");
  },
};
