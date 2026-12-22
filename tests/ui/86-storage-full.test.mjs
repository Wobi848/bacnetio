import { assert, load } from "./helpers.mjs";

// The browser's storage is full (or blocked, as in some private windows): a choice made in Settings
// still holds until the page is reloaded, the look as well as the language.
export default {
  name: "Language and look hold without browser storage",
  async run({ page, base }) {
    await page.addInitScript(() => {
      if (window !== window.top) return;
      Storage.prototype.setItem = () => { throw new DOMException("full", "QuotaExceededError"); };
    });
    await load(page, `${base}/#/settings`);
    await page.waitForSelector("button[data-theme=dark]");
    await page.click("button[data-theme=dark]");
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    assert.equal(await page.getAttribute("button[data-theme=dark]", "aria-pressed"), "true");
    await page.click("button[data-act=language][data-code=de]");
    assert.equal(await page.evaluate(() => document.documentElement.lang), "de");
    // the page draws itself anew: the choices are still there
    await page.keyboard.press("1");
    await page.waitForSelector(".side-card", { state: "attached" });
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "dark");
    assert.equal(await page.textContent(".pagehead h1"), "Geräte");
    await page.evaluate(() => { location.hash = "#/settings"; });
    await page.click("button[data-act=update-check][data-on=false]");
    assert.equal(await page.getAttribute("button[data-act=update-check][data-on=false]", "aria-pressed"), "true", "the choice not to look for a new version holds");
  },
};
