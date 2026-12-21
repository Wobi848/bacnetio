import { assert, load, open, openDevice, searchInUi } from "./helpers.mjs";

// In the lists of label and value (.facts) words wrap at word ends: a word is broken only when it
// is too long for any column (an address, a long name).

const LANGUAGES = ["en", "de", "fr", "it", "es"];
const WIDTHS = [390, 1000, 1200, 1366, 1500];
/** A longer word may break inside: no column is wide enough for every address and name. */
const LONGEST_WHOLE = 24;

const brokenWords = (page) =>
  page.evaluate((longest) => {
    const found = [];
    const range = document.createRange();
    for (const cell of document.querySelectorAll(".facts dt, .facts dd")) {
      const texts = document.createTreeWalker(cell, NodeFilter.SHOW_TEXT);
      for (let node = texts.nextNode(); node; node = texts.nextNode()) {
        if (node.parentElement.closest("select, option")) continue;
        // a hyphen is a word end too
        for (const word of node.data.matchAll(/[^\s\-–\/]+/g)) {
          if (word[0].length > longest) continue;
          range.setStart(node, word.index);
          range.setEnd(node, word.index + word[0].length);
          const lines = new Set([...range.getClientRects()].filter((box) => box.width > 0).map((box) => Math.round(box.top)));
          if (lines.size > 1) found.push(`${word[0]} (${Math.round(cell.getBoundingClientRect().width)} px)`);
        }
      }
    }
    return found;
  }, LONGEST_WHOLE);

export default {
  name: "Whole words in the lists of facts (languages, widths)",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    // one point of every object type: each has other facts
    const keys = await page.$$eval(".row[data-point]", (rows) =>
      [...new Map(rows.map((row) => [row.dataset.point.split(":")[0], row.dataset.point])).values()]);
    const found = [];
    const check = async (where) => {
      for (const word of await brokenWords(page)) found.push(`${where}: ${word}`);
    };
    // found and clicked in one step: $eval would click a button a redraw has replaced meanwhile
    const press = (selector) => page.evaluate((target) => document.querySelector(target).click(), selector);
    // The page is loaded once per language (the language is read when the page starts) and moves
    // between the areas by its address after that: WebKit sometimes never finishes one of the 50
    // loads that one load per language and width made, whatever the server does.
    const goTo = (area) => page.evaluate((hash) => { location.hash = hash; }, `#/${area}`);
    for (const language of LANGUAGES) {
      await page.evaluate((lang) => localStorage.setItem("bacnetio.language", lang), language);
      await load(page, `${base}/?${language}#/workspace`);
      for (const width of WIDTHS) {
        // the device is opened on a wide window, where its row in the tree is to be had
        await page.setViewportSize({ width: 1500, height: 900 });
        await goTo("workspace");
        await openDevice(page, "AHU-01");
        await page.setViewportSize({ width, height: 800 });
        for (const key of keys) {
          await page.click(`.row[data-point="${key}"]`);
          await page.waitForSelector(".detail .facts");
          await check(`${language}, ${width} px, point ${key}`);
          if (await page.locator(".detail .back").isVisible()) await page.click(".detail .back");
        }
        // the link is folded away on a narrow window
        await press(".tabs a[data-act=tree-site]");
        await page.waitForSelector(".row[data-device]");
        await page.click(".row[data-device]");
        // on a narrow window the device's facts open over the list only on request
        await page.waitForSelector(".detail .facts", { state: "attached" });
        await check(`${language}, ${width} px, device`);
        await press("#search-settings");
        await page.waitForSelector(".search-settings .facts");
        await check(`${language}, ${width} px, search settings`);
        // without a load the dialog would stay over the next width
        await page.click(".search-settings [data-act=close-menu]");
        await page.waitForSelector(".search-settings", { state: "detached" });
        await goTo("help");
        await page.waitForSelector(".side-card", { state: "attached" });
        await check(`${language}, ${width} px, help`);
      }
    }
    assert.deepEqual([...new Set(found)], []);
  },
};
