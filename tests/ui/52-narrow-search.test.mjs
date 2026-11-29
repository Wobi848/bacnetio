import { assert, open, SIM_PORT } from "./helpers.mjs";

/** Opens the search settings, enters one address and searches with the settings. */
async function searchAddress(page, address) {
  await page.click("#search-settings");
  await page.fill("#narrow-address", address);
  await page.click(".search-settings [data-act=find]");
}

const listed = (page) => page.$$eval(".row[data-device] .name", (cells) => cells.map((cell) => cell.textContent).sort());

// A large or slow site is searched in parts: one IP at a time, without the object lists, each
// search adding to the site's devices; a network number that is no number is refused.
export default {
  name: "Search narrowed: one IP without object lists, adding to the site",
  async run({ page, base }) {
    await open(page, base);
    await page.click("#search-settings");
    for (const field of ["#narrow-network", "#narrow-address", "#id-from", "#id-to"]) await page.waitForSelector(`.search-settings ${field}`);
    assert.ok(await page.isChecked("#object-lists"), "the object lists are read unless switched off");
    await page.uncheck("#object-lists");
    await page.click(".search-settings [data-act=close-menu]");

    await searchAddress(page, `127.0.0.2:${SIM_PORT}`);
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 1 && !document.querySelector(".progress"), null, { timeout: 30000 });
    assert.deepEqual(await listed(page), ["AHU-01"]);
    // the list is left for when the device is opened, and the cell says so
    assert.match(await page.textContent(".row[data-device] .objects"), /on opening$/);

    await searchAddress(page, `127.0.0.3:${SIM_PORT}`);
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 2 && !document.querySelector(".progress"), null, { timeout: 30000 });
    assert.deepEqual(await listed(page), ["AHU-01", "DDC4000_#21"], "the second search added to the first");

    // the choice is kept with the search settings, also after a reload
    await page.reload();
    await page.waitForSelector(".side-card", { state: "attached" });
    await page.click("#search-settings");
    assert.equal(await page.isChecked("#object-lists"), false);
    assert.equal(await page.inputValue("#narrow-address"), `127.0.0.3:${SIM_PORT}`);

    await page.fill("#narrow-address", "");
    await page.fill("#narrow-network", "thirty");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => /“thirty” is not a whole number/.test(document.getElementById("toast").textContent));
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2, "nothing was searched");
  },
};
