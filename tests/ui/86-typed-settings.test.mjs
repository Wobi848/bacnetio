import { assert, load, open } from "./helpers.mjs";

// What is typed into the search settings stays when the page is loaded again, searched or not.
export default {
  name: "Typed search settings survive a reload",
  async run({ page, base }) {
    await open(page, base);
    await page.click("#search-settings");
    await page.fill("#subnet", "10.9.8.0/24");
    await page.fill("#port", "47811");
    await load(page, `${base}/?again#/workspace`);
    await page.waitForSelector("#search-settings");
    await page.click("#search-settings");
    assert.equal(await page.inputValue("#subnet"), "10.9.8.0/24");
    assert.equal(await page.inputValue("#port"), "47811");
  },
};
