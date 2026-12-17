import { assert, focusOn, open, openDevice, searchInUi } from "./helpers.mjs";

// The point's details beside the list can be closed with a button: the list takes the width back, the
// arrow keys do not bring the column back, a click does, and a click does.
// Esc still clears the choice and closes the column. The width of the column can be set with the keys.

const POINT = ".row[data-point]:has-text('Zuluft_Temperatur')";
const width = (page, selector) => page.evaluate((query) => Math.round(document.querySelector(query).getBoundingClientRect().width), selector);
const shown = (page) => page.locator(".detail").isVisible();

export default {
  name: "Details beside the list: Close, Esc, remembered, width by keys",
  async run({ page, base }) {
    await page.setViewportSize({ width: 1250, height: 800 });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    await page.click(POINT);
    await page.waitForSelector(".detail .big");

    // nothing in the column runs out of it, at its narrowest too
    await focusOn(page, ".resize[data-panel=detail]");
    for (let step = 0; step < 40; step += 1) await page.keyboard.press("ArrowRight");
    assert.equal(await width(page, ".detail"), 280, "the keys narrow the column down to its limit");
    const overflowing = await page.evaluate(() => [...document.querySelectorAll(".detail, .detail *")]
      .filter((element) => element.scrollWidth > element.clientWidth + 1 && getComputedStyle(element).display !== "inline")
      .map((element) => `${element.tagName}.${element.className}`));
    assert.deepEqual(overflowing, [], "nothing in the details is cut or runs out at the narrowest column");
    await page.keyboard.press("ArrowLeft");
    assert.equal(await width(page, ".detail"), 296, "the keys widen the column");
    await page.evaluate(() => localStorage.removeItem("bacnetio.panels"));
    await page.reload();
    await page.waitForSelector(".tree");
    await page.click(POINT);
    await page.waitForSelector(".detail .big");

    const narrow = await width(page, ".listwrap");
    const close = page.locator(".detail button[data-act=shut-detail]");
    assert.equal(await close.isVisible(), true, "a Close button at the top of the details");
    assert.equal((await close.textContent()).trim(), "Close");
    await close.click();
    assert.equal(await shown(page), false, "the column is closed");
    assert.ok((await width(page, ".listwrap")) > narrow + 200, "the list takes the width back");

    // the choice stays but the arrow keys do not open the column again
    await focusOn(page, "#points-list");
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".row[data-point][aria-selected=true]");
    assert.equal(await shown(page), false, "arrow keys leave it closed");

    await page.click(POINT);
    await page.waitForSelector(".detail .big");
    await close.click();
    await page.click(POINT);
    await page.waitForSelector(".detail .big");
    assert.equal(await shown(page), true, "a click on a point opens the details again");

    // Esc, as before: the choice goes and so does the column
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".detail").count(), 0, "Esc clears the choice and the column");

    // F2 on a writable point needs the form: it brings the closed column back with the question visible
    await open(page, base, { area: "workspace" });
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".detail .big");
    await page.click(".detail button[data-act=shut-detail]");
    assert.equal(await shown(page), false);
    await focusOn(page, "#points-list");
    await page.keyboard.press("F2");
    assert.equal(await page.locator(".detail .ask").isVisible(), true, "F2 shows the closed column with the question to unlock");
  },
};
