import { assert, load, open, searchInUi } from "./helpers.mjs";

// Two windows of one browser: a language or a look chosen in one is taken over by the other, which
// is left open, without a reload.
export default {
  name: "A second window follows the language and the look",
  async run({ page, base, context }) {
    await open(page, base);
    await searchInUi(page);
    const other = await context.newPage();
    await load(other, `${base}/#/workspace`);
    await other.waitForSelector(".side-card", { state: "attached" });
    await page.evaluate(() => { location.hash = "#/settings"; });
    await page.waitForSelector("button[data-act=language][data-code=de]");
    await page.click("button[data-act=language][data-code=de]");
    await other.waitForFunction(() => document.documentElement.lang === "de");
    assert.equal(await other.textContent(".pagehead h1"), "Geräte", "the other window's page is drawn in German");
    await page.click("button[data-theme=dark]");
    await other.waitForFunction(() => document.documentElement.dataset.theme === "dark");
    await page.click("button[data-act=language][data-code=en]");
    await other.waitForFunction(() => document.documentElement.lang === "en");
    await other.close();
  },
};
