import { assert, open, searchInUi } from "./helpers.mjs";

// The keyboard focus on a list shows: a ring while no row is chosen, and an opened device hands it
// to its points instead of letting it fall to the top of the page.
export default {
  name: "The list shows its focus and keeps it after Enter",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    const focusList = () => page.evaluate(() => {
      const list = document.querySelector(".rows[data-list]");
      list.focus({ focusVisible: true });
      return list.matches(":focus-visible") && getComputedStyle(list).outlineStyle !== "none";
    });
    assert.equal(await page.locator(".row.active").count(), 0);
    assert.ok(await focusList(), "a list with no chosen row shows a focus ring");
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".row[data-device].active");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    await page.waitForFunction(() => document.activeElement?.matches(".rows[data-list]"));
  },
};
