import { assert, open, reload } from "./helpers.mjs";

// The activity drawer out of sight and across a reload: hidden page asks nothing and asks again
// when shown; a drag of the top edge that ends in pointercancel is over; open state and height are
// kept over a reload, the filter is not (memory.js keeps only these two).
const hide = (page, hidden) => page.evaluate((value) => {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => value });
  document.dispatchEvent(new Event("visibilitychange"));
}, hidden);
const height = async (page) => (await page.locator("#activity").boundingBox()).height;

export default {
  name: "Activity drawer: hidden page, cancelled drag, reload",
  async run({ page, base }) {
    let asked = 0;
    page.on("request", (request) => { if (request.url().includes("/api/traffic")) asked++; });
    await open(page, base, { area: "workspace" });
    await page.keyboard.press("t");
    await page.waitForSelector("#activity .act-resize");
    await page.waitForFunction(() => document.querySelector("#activity-now"));

    // out of view nothing is asked; in view again, it is
    await hide(page, true);
    await page.waitForTimeout(700); // a question already on its way may still count
    const before = asked;
    await page.waitForTimeout(1500);
    assert.equal(asked, before, "a hidden page asks nothing");
    const again = page.waitForRequest("**/api/traffic*");
    await hide(page, false);
    await again; // asks again once visible

    // a drag that ends in pointercancel is over: a later move does not resize
    const edge = await page.locator("#activity .act-resize").boundingBox();
    const x = edge.x + edge.width / 2;
    const y = edge.y + edge.height / 2;
    await page.mouse.move(x, y);
    await page.mouse.down();
    await page.mouse.move(x, y - 60);
    const dragged = await height(page);
    await page.evaluate(() => document.dispatchEvent(new PointerEvent("pointercancel", { bubbles: true })));
    assert.equal(await page.evaluate(() => document.documentElement.classList.contains("resizing")), false);
    await page.mouse.move(x, y - 160);
    assert.ok(Math.abs((await height(page)) - dragged) <= 1, "no drag runs after the cancel");
    await page.mouse.up();

    // open state and height come back after a reload; the filter does not
    await page.click("[data-act=activity-problems]");
    assert.equal(await page.getAttribute("[data-act=activity-problems]", "aria-pressed"), "true");
    const kept = await height(page);
    await reload(page);
    await page.waitForSelector("#activity .act-resize");
    assert.ok(Math.abs((await height(page)) - kept) <= 1, "the height is kept");
    assert.equal(await page.getAttribute("[data-act=activity-problems]", "aria-pressed"), "false", "the filter is not kept");
  },
};
