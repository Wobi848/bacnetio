import { assert, focusOn, load, open, openDevice, searchInUi } from "./helpers.mjs";

// The Android back key calls bacnetioBack: one step back each time, and only with no step left
// does the app ask whether to leave.
const back = (page) => page.evaluate(() => JSON.parse(window.bacnetioBack()));

export default {
  name: "Back key steps back before the app asks to leave",
  async run({ page, base }) {
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await load(page, `${base}/#/problems`);
    await page.waitForSelector("[data-keep=problems]");

    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await page.waitForSelector(".detail.open");
    // a context menu (a long press) closes first; the details stay
    await page.click(".row[data-point]:has-text('Supply air temp')", { button: "right" });
    await page.waitForSelector(".context-menu");
    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    await page.waitForSelector(".context-menu", { state: "detached" });
    assert.equal(await page.locator(".detail.open").count(), 1, "the menu went, not the details");

    // the drawer closes even with one of its fields focused: the device behind it stays
    await page.keyboard.press("t");
    await page.waitForSelector("#activity");
    await focusOn(page, "#activity-device");
    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    assert.equal(await page.isVisible("#activity"), false);
    assert.equal(await page.locator(".detail.open").count(), 1, "the details stay behind the drawer");
    // the drawer's field is gone and the list took the focus (focus.js): let it go, a click on the page does the same
    await page.evaluate(() => document.activeElement?.blur());
    await page.keyboard.press("t");
    await page.waitForSelector("#activity");
    await focusOn(page, "#activity-device");
    await page.keyboard.press("Escape");
    assert.equal(await page.isVisible("#activity"), true, "Esc keeps its meaning in a field");
    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    assert.equal(await page.isVisible("#activity"), false);
    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    await page.waitForSelector(".detail.open", { state: "detached" });
    assert.deepEqual(await back(page), { stepped: true, held: 0 });
    await page.waitForSelector(".row[data-device]");
    assert.deepEqual(await back(page), { stepped: false, held: 0 });
  },
};
