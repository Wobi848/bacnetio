import { assert, open, openDevice, reload, searchInUi } from "./helpers.mjs";

// What a phone and the Android app need (docs/manual.md, "On a phone"): devices chosen with a box
// each, so that their object lists can be read without Ctrl and Shift; words given by a tap; and
// no AI access, keyboard shortcuts or MS/TP guide where /api/info says the app has none.
export default {
  name: "Phone: boxes in the device list, words by a tap, nothing a phone cannot use",
  async run({ page, base }) {
    await page.setViewportSize({ width: 390, height: 800 });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);

    // the device list has the same boxes as the point list
    assert.equal(await page.locator(".row.devices input.pick").count(), 0, "no boxes before they are asked for");
    await page.click("[data-act=select-toggle]");
    const boxes = page.locator(".row.devices input.pick");
    assert.equal(await boxes.count(), 2);
    await boxes.nth(0).check();
    await boxes.nth(1).check();
    assert.match(await page.textContent(".pick-bar .chip"), /2 selected/);
    assert.match(await page.textContent(".pick-bar [data-act=lists-chosen]"), /\(2\)/);
    await page.click(".pick-bar [data-act=pick-none]");
    assert.match(await page.textContent(".pick-bar .chip"), /0 selected/);
    await page.click(".pick-bar [data-act=pick-shown]");
    assert.match(await page.textContent(".pick-bar .chip"), /2 selected/);
    await page.click("[data-act=select-toggle]");
    assert.equal(await page.locator(".row.devices input.pick").count(), 0, "the boxes go away again");

    // back to the site from a point list with the boxes on: the device list has none, a tap opens
    await page.setViewportSize({ width: 1400, height: 800 }); // the tree to open a device from
    await openDevice(page, "AHU-01");
    await page.click("[data-act=view-menu]");
    await page.click("[data-act=select-toggle]");
    await page.click("[data-act=tree-site]");
    await page.waitForSelector(".row[data-device]");
    assert.equal(await page.locator(".row.devices input.pick").count(), 0, "no boxes left over from the point list");

    // a mark of an extension in a device row: the mouse still chooses the row, and the tip is only for a tap
    await page.evaluate(() => {
      const mark = document.createElement("span");
      mark.id = "tip-probe";
      mark.className = "chip err";
      mark.dataset.tip = "timeout · abort";
      mark.textContent = "failed";
      // the page draws anew when it likes: the mark is back at once, as one the page draws itself is
      const place = () => { if (!mark.isConnected) document.querySelectorAll(".row[data-device] .name")[1]?.append(mark); };
      new MutationObserver(place).observe(document.body, { childList: true, subtree: true });
      place();
    });
    // the press redraws the row, so the click is made by the mouse at the mark's place
    const clickMark = async () => {
      const place = await page.waitForFunction(() => {
        const { x, y, width, height } = document.querySelector("#tip-probe")?.getBoundingClientRect() ?? { width: 0 };
        return width > 0 && { x: x + width / 2, y: y + height / 2 };
      });
      const { x, y } = await place.jsonValue();
      await page.mouse.click(x, y);
    };
    await clickMark();
    assert.equal(await page.locator(".row.devices.active").count(), 1, "a click on the mark chooses its row");
    assert.equal(await page.locator(".row.devices.active").getAttribute("data-device"), await page.locator(".row[data-device]").nth(1).getAttribute("data-device"));
    assert.ok(!(await page.textContent("#toast")).includes("timeout"), "the mouse has the tooltip, no toast");

    // a tap (a screen that cannot hover) on words that were only a tooltip shows them
    await page.evaluate(() => { window.matchMedia = (query) => ({ matches: query.includes("hover: none"), addEventListener() {} }); });
    await clickMark();
    assert.equal(await page.textContent("#toast"), "timeout · abort");

    // the app: /api/info says there is no AI access and no serial port; it is not a computer
    await page.route("**/api/info", (route) => route.fulfill({ json: { version: "0.8.1", mstp: false, ai: false, android: true, sc: true } }));
    await page.goto(`${base}/#/settings`);
    await reload(page);
    await page.waitForFunction(() => document.querySelector("#settings-tools") && !document.querySelector("#settings-ai"));
    assert.equal(await page.locator("#settings-ai").count(), 0, "no AI access in the settings");
    assert.equal(await page.locator(".settings-nav [data-group=ai]").count(), 0);
    assert.equal(await page.locator("[data-act=help-guide][data-guide=keys]").count(), 0, "no shortcuts");
    await page.goto(`${base}/#/help`);
    await reload(page);
    await page.waitForFunction(() => document.querySelector(".help-list") && !document.querySelector("[data-guide=keys]"));
    const guides = await page.$$eval("button[data-act=help-guide]", (buttons) => buttons.map((button) => button.dataset.guide));
    for (const id of ["mstp", "ai", "keys"]) assert.ok(!guides.includes(id), `no guide ${id}`);
    assert.ok(guides.includes("find") && guides.includes("sc"), guides.join(", "));

    // a computer keeps all of it
    await page.unroute("**/api/info");
    await page.goto(`${base}/#/settings`);
    await reload(page);
    await page.waitForSelector("#settings-ai");
    assert.equal(await page.locator("[data-act=help-guide][data-guide=keys]").count(), 1);
  },
};
