import { assert, open, searchInUi } from "./helpers.mjs";

// A page zoomed to 200 % on a 1366 x 768 screen is 683 x 384 CSS px (a phone on its side is as low):
// the head, the title bar and the status bar must not leave the list no room. The page scrolls as a
// whole there, and a point can be reached and chosen.
export default {
  name: "A short, narrow window still reaches the points",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await page.setViewportSize({ width: 683, height: 384 });
    await page.evaluate(async () => (await import("./navigation.js")).showDevice(1001));
    await page.waitForSelector(".row[data-point]", { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"));
    const room = await page.evaluate(() => {
      const row = document.querySelector(".row[data-point]");
      row.scrollIntoView({ block: "center" });
      const box = row.getBoundingClientRect();
      const top = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
      return { covered: !row.contains(top), height: document.documentElement.scrollHeight, window: innerHeight };
    });
    assert.equal(room.covered, false, "the first point is not under the title bar or the status bar");
    assert.ok(room.height > room.window, "the page scrolls as a whole");
    await page.click(".row[data-point]:has-text('Heating valve')", { timeout: 5000 });
    await page.waitForSelector(".detail.open", { timeout: 5000 });
    await page.waitForFunction(() => /Heating valve/.test(document.querySelector(".detail")?.textContent ?? ""));
  },
};
