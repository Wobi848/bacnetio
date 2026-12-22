import { assert, open, searchInUi } from "./helpers.mjs";

// A phone has a touch screen: no keyboard over the search settings, no redraw when the on-screen
// keyboard changes the height, 40 px to hit, and charts under a finger. The finger is a context
// with a touch screen.

const redraw = (page) => page.evaluate(async () => (await import("./store.js")).render());
const onChart = (page) => page.evaluate(async () => (await import("./store.js")).state.onChart);

const box = (page, selector) => page.locator(selector).first().evaluate((element) => {
  const { left, top, width, height } = element.getBoundingClientRect();
  return { left, top, width, height };
});

/** A synthetic touch on the chart: Playwright cannot drag a finger, and a browser would scroll or cancel by itself. */
const touch = (page, selector, type, fraction) => page.locator(selector).first().evaluate((element, [kind, at]) => {
  const { left, top, width, height } = element.getBoundingClientRect();
  element.dispatchEvent(new PointerEvent(kind, { bubbles: true, pointerType: "touch", pointerId: 7, isPrimary: true, clientX: left + width * at, clientY: top + height / 2 }));
}, [type, fraction]);

export default {
  name: "Phone: touch screen, keyboard, 40 px to hit, charts under a finger",
  async run({ page, base, context }) {
    const finger = await context.browser().newContext({ viewport: { width: 360, height: 740 }, hasTouch: true, locale: "en-US" });
    await finger.route("**/api/update", (route) => route.fulfill({ json: { current: "0.1.0", latest: null, newer: false } }));
    const phone = await finger.newPage();
    try {
      await open(phone, base, { area: "workspace" });
      assert.equal(await phone.evaluate(() => matchMedia("(pointer: coarse)").matches), true, "a touch screen");

      // the keyboard would cover the dialog: no focus in the field at once
      await phone.click("#search-settings");
      await phone.waitForSelector("#subnet");
      assert.notEqual(await phone.evaluate(() => document.activeElement.id), "subnet");
      await phone.keyboard.press("Escape");

      // the on-screen keyboard changes the height alone: no redraw; a change of width redraws
      await phone.evaluate(() => { document.getElementById("work").firstElementChild.dataset.kept = "yes"; });
      await phone.setViewportSize({ width: 360, height: 400 });
      await phone.evaluate(() => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))));
      assert.equal(await phone.evaluate(() => document.getElementById("work").firstElementChild.dataset.kept), "yes", "height alone");
      await phone.setViewportSize({ width: 390, height: 400 });
      await phone.waitForFunction(() => !document.getElementById("work").firstElementChild?.dataset.kept);
      await phone.setViewportSize({ width: 360, height: 740 });

      // 40 px to hit, and nothing sticks out at 360 px
      await searchInUi(phone);
      // a tap on a device opens it on a touch screen
      await phone.tap(".row[data-device]:has-text('AHU-01')");
      await phone.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
      await phone.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
      await phone.click(".toolbar [data-act=types-menu]");
      const tick = await box(phone, ".menu.types input[type=checkbox]");
      assert.ok(tick.width >= 40 && tick.height >= 40, `a tick box is ${tick.width} x ${tick.height}`);
      await phone.click(".menu.types input[type=checkbox]");
      await phone.keyboard.press("Escape");
      await phone.waitForSelector("button.chip.removable");
      const small = await phone.$$eval("#status button, button.chip.removable, .toolbar button", (buttons) => buttons
        .filter((button) => button.getBoundingClientRect().height > 0 && button.getBoundingClientRect().height < 39.5)
        .map((button) => `${button.textContent.trim()} ${button.getBoundingClientRect().height}`));
      assert.deepEqual(small, []);
      assert.equal(await phone.evaluate(() => document.documentElement.scrollWidth <= innerWidth), true, "no sideways scrolling");

      // entries of the context menu and the head of the sidebar, long press included
      await phone.click(".row[data-point]:has-text('Supply air temp') >> nth=0", { button: "right" });
      await phone.waitForSelector(".context-menu button.plain", { state: "visible" });
      await phone.waitForFunction(() => [...document.querySelectorAll(".context-menu button.plain")].every((button) => button.getBoundingClientRect().height > 0));
      const entries = await phone.$$eval(".context-menu button.plain", (buttons) => buttons.map((button) => button.getBoundingClientRect().height));
      assert.ok(entries.every((height) => height >= 39.5), `context menu entries ${entries}`);
      await phone.keyboard.press("Escape");
      // a redraw may replace it between finding and measuring
      await phone.waitForFunction(() => document.querySelector(".side .head-toggle")?.getBoundingClientRect().height > 0);
      const head = await phone.evaluate(() => ({ height: document.querySelector(".side .head-toggle").getBoundingClientRect().height }));
      assert.ok(head.height >= 39.5, `head toggle ${head.height} px`);
      await phone.evaluate(() => { location.hash = "#/sites"; });
      await phone.waitForSelector("label.button");
      const label = await box(phone, "label.button");
      assert.ok(label.height >= 39.5, `file button ${label.height} px`);
      await phone.evaluate(() => { location.hash = "#/workspace"; });
      await phone.waitForSelector("button.chip.removable");

      await phone.click("button.chip.removable");
      await phone.waitForSelector("button.chip.removable", { state: "detached" });

      // a chart: a tap shows the value at that place and keeps it, a vertical drag belongs to the page
      await phone.click(".row[data-point]:has-text('Supply air temp log')");
      await phone.waitForSelector(".detail .chart svg", { timeout: 15000 });
      assert.equal(await phone.evaluate(() => getComputedStyle(document.querySelector(".chart")).touchAction), "pan-y");
      await touch(phone, ".detail .chart svg", "pointerdown", 0.5);
      assert.equal(await onChart(phone), true, "the page waits while the finger is on the chart");
      await touch(phone, ".detail .chart svg", "pointerup", 0.5);
      await touch(phone, ".detail .chart svg", "pointerout", 0.5);
      assert.match(await phone.textContent(".detail .chart .tip"), /\d/);
      assert.equal(await phone.isVisible(".detail .chart .tip"), true, "stays when the finger lifts");
      assert.equal(await onChart(phone), false, "live values go on once the finger lifts");
      const read = await phone.textContent(".detail .chart .tip");
      await redraw(phone);
      assert.equal(await phone.isVisible(".detail .chart .tip"), true, "a redraw keeps the value");
      assert.equal(await phone.textContent(".detail .chart .tip"), read);
      await phone.evaluate(() => document.body.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true, pointerType: "touch", pointerId: 7 })));
      assert.equal(await phone.isVisible(".detail .chart .tip"), false, "a tap elsewhere hides it");
      await redraw(phone);
      assert.equal(await phone.isVisible(".detail .chart .tip"), false, "and a redraw does not bring it back");
      // a scroll: the browser cancels the touch after a first move; no readout, no frozen page
      await touch(phone, ".detail .chart svg", "pointerdown", 0.3);
      await touch(phone, ".detail .chart svg", "pointermove", 0.3);
      await touch(phone, ".detail .chart svg", "pointercancel", 0.3);
      assert.equal(await onChart(phone), false, "a cancelled touch frees the page");
      assert.equal(await phone.isVisible(".detail .chart .tip"), false, "a scroll leaves no value");
      await touch(phone, ".detail .chart svg", "pointermove", 0.6);
      assert.equal(await onChart(phone), false, "moving without a finger down shows nothing");
      await redraw(phone);

      // the compare chart of a recording: a sideways drag zooms, a cancelled one ends the drag
      await phone.evaluate(() => window.bacnetioBack());
      await phone.waitForSelector(".detail.open", { state: "detached" });
      await phone.click(".row[data-point]:has-text('Supply air temp') >> nth=0");
      await phone.click(".detail button[data-act=rec-add]");
      await phone.keyboard.press("4");
      await phone.waitForSelector("button[data-act=rec-view]");
      const mode = await box(phone, ".rec-mode .seg button");
      assert.ok(mode.height >= 40, `recording mode ${mode.height} px`);
      await phone.click("#next");
      await phone.waitForFunction(() => /\d °C/.test(document.querySelector(".stats tbody")?.textContent ?? ""), null, { timeout: 15000 });
      await phone.click("button[data-act=rec-view][data-view=compare]");
      await phone.waitForSelector(".chart.compare svg");
      await touch(phone, ".chart.compare svg", "pointerdown", 0.2);
      await touch(phone, ".chart.compare svg", "pointercancel", 0.2);
      await touch(phone, ".chart.compare svg", "pointermove", 0.7);
      assert.equal(await phone.$eval(".chart.compare .zoom", (zoom) => zoom.hidden), true, "a cancelled drag zooms nothing");
      await touch(phone, ".chart.compare svg", "pointerup", 0.7);
      assert.equal(await phone.$("button[data-act=rec-zoom-out]"), null);
      await touch(phone, ".chart.compare svg", "pointerdown", 0.2);
      await touch(phone, ".chart.compare svg", "pointermove", 0.7);
      await touch(phone, ".chart.compare svg", "pointerup", 0.7);
      await phone.waitForSelector("button[data-act=rec-zoom-out]");
      await phone.click("button[data-act=rec-stop]");
    } finally {
      await finger.close();
    }

    // a desktop has no keyboard: a lower window draws the page again, so a menu fits the window
    await open(page, base, { area: "workspace" });
    await page.setViewportSize({ width: 1200, height: 800 });
    await page.evaluate(() => { document.getElementById("work").firstElementChild.dataset.kept = "yes"; });
    await page.setViewportSize({ width: 1200, height: 500 });
    await page.waitForFunction(() => !document.getElementById("work").firstElementChild?.dataset.kept);
  },
};
