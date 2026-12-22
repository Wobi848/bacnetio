import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The switches under a point's value (Watch, Record) change their action with their state: the
// keyboard focus stays on the switch that was pressed, so that the next Tab goes on from there.
export default {
  name: "A switch keeps the keyboard focus when pressed",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Supply air temp')");
    for (const [id, pressed] of [["toggle-record", "button[data-act=rec-remove-here]"], ["toggle-watch", "button[data-act=watch-remove-here]"]]) {
      await page.waitForSelector(`#${id}`);
      await page.evaluate((selector) => document.querySelector(selector).focus({ focusVisible: true }), `#${id}`);
      await page.keyboard.press("Enter");
      await page.waitForSelector(`${pressed}#${id}[aria-pressed=true]`);
      assert.equal(await page.evaluate(() => document.activeElement.id), id, `${id} keeps the focus`);
      await page.keyboard.press("Enter");
      await page.waitForSelector(`#${id}[aria-pressed=false]`);
      assert.equal(await page.evaluate(() => document.activeElement.id), id, `${id} keeps the focus when turned off`);
    }
  },
};
