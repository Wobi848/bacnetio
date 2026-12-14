import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A saved reference adds the "Changed" view; nothing changed right after saving.
export default {
  name: "Reference: save, then show changes",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click("button[data-act=compare-menu]");
    await page.click("button[data-act=ref-save]");
    // the view appears as a button, or as an option of the select field where the buttons do not fit
    await page.waitForSelector("#view-select option[value=changed]", { state: "attached" });
    if (await page.isVisible("#view-select")) await page.selectOption("#view-select", "changed");
    else await page.click("button[data-act=point-view][data-view=changed]");
    assert.match(await page.textContent(".rows"), /Nothing changed since the reference/);
  },
};
