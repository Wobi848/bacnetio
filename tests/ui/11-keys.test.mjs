import { assert, open, searchInUi } from "./helpers.mjs";

// Number keys switch areas, / jumps to the search, arrows move the chosen row, Shift+arrow and
// Ctrl+A choose more, Esc clears, Enter opens; the keys are listed in the help.
export default {
  name: "Keyboard: areas, search, arrows, Enter",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await page.keyboard.press("4");
    assert.equal(await page.evaluate(() => location.hash), "#/recording");
    await page.keyboard.press("1");
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    await page.keyboard.press("/");
    assert.equal(await page.evaluate(() => document.activeElement.id), "site-search");
    await page.keyboard.press("Escape");
    await page.click(".pagehead");
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".row[data-device].active");
    // Shift+arrow stretches the choice, Ctrl+A chooses all rows shown, Esc clears it
    await page.keyboard.press("Shift+ArrowDown");
    assert.equal(await page.locator(".row[data-device].active").count(), 2);
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".row[data-device].active").count(), 0);
    await page.keyboard.press("Control+a");
    assert.equal(await page.locator(".row[data-device].active").count(), 2);
    await page.keyboard.press("Escape");
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".row[data-device].active");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    assert.equal(await page.evaluate(() => location.hash), "#/workspace");
    // the keys of a desktop program are listed in the help
    await page.keyboard.press("?");
    await page.click("[data-act=help-guide][data-guide=keys]");
    const keys = await page.$$eval(".facts kbd", (nodes) => nodes.map((node) => node.textContent));
    for (const key of ["Ctrl + A", "Ctrl + C", "F5", "F2", "Shift + F10", "Click · Shift + ↑ ↓"]) assert.ok(keys.includes(key), key);
  },
};
