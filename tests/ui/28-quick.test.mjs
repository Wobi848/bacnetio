import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// Watching and recording a chosen point: from its details, the row then says so in its state
// column; there is no button in the row (docs/concept-design-2.md section 2.2).
export default {
  name: "Watch and record: the row says watched and recorded",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    const row = ".row[data-point]:has-text('Supply air temp')";
    assert.equal(await page.locator(`${row} button`).count(), 0, "no button in a row");
    assert.equal(await page.locator(`${row} .mark`).count(), 0);
    await page.click(row);
    await page.click(".detail button[data-act=watch-add]");
    await page.waitForSelector(`${row} .mark:text-is('watched')`);
    await page.click(".detail button[data-act=rec-add]");
    await page.waitForSelector(`${row} .mark:text-is('watched · recorded')`);
    assert.match(await page.textContent(".tabs"), /Watch list\s*1/);
    await page.click(".detail button[data-act=watch-remove-here]");
    await page.waitForSelector(`${row} .mark:text-is('recorded')`);
    await page.click(".detail button[data-act=rec-remove-here]");
    await page.waitForSelector(`${row} .mark`, { state: "detached" });
  },
};
