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
    // with the device's data beside the list the views are the select field, whose option appears too
    await page.waitForSelector("#view-select option[value=changed]", { state: "attached" });
    await page.selectOption("#view-select", "changed");
    assert.match(await page.textContent(".rows"), /Nothing changed since the reference/);
  },
};
