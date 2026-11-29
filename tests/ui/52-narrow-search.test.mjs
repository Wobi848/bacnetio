import { assert, open, SIM_PORT } from "./helpers.mjs";

/** Opens the search settings, enters one address and searches with the settings. */
async function searchAddress(page, address) {
  await page.click("#search-settings");
  await page.fill("#narrow-address", address);
  await page.click(".search-settings [data-act=find]");
}

const listed = (page) => page.$$eval(".row[data-device] .name", (cells) => cells.map((cell) => cell.textContent).sort());

/** Searches the device IDs of one device only, with the other narrowing fields empty. */
async function searchIds(page, id) {
  await page.click("#search-settings");
  await page.fill("#narrow-address", "");
  await page.fill("#id-from", id);
  await page.fill("#id-to", id);
  await page.click(".search-settings [data-act=find]");
}

/** Waits for the search to end, and returns the device IDs of the site then. */
async function searched(page, api) {
  await page.waitForFunction(() => !document.querySelector(".progress"), null, { timeout: 30000 });
  const scan = await api("scan");
  assert.equal(scan.state, "done");
  return scan.devices.map((device) => device.instance);
}

// A large or slow site is searched in parts: one IP or one device ID range at a time, without the
// object lists, each search adding to the site's devices; a network number that is no number is
// refused. That a search of everything replaces them is in tests/narrowed_search.rs.
export default {
  name: "Search narrowed: one IP or ID range without object lists, adding to the site",
  async run({ page, base, api }) {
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

    assert.match(await page.textContent(".search-settings"), /router or device ID range adds to the site/);
    await page.click(".search-settings [data-act=close-menu]");

    // a device ID range adds too: each device is asked alone, and the other stays
    const devices = (await api("scan")).devices;
    assert.equal(devices.length, 2);
    const both = devices.map((device) => device.instance);
    for (const instance of both) {
      await searchIds(page, String(instance));
      assert.deepEqual(await searched(page, api), both, "the device outside the range stays");
    }
    // an ID range with nobody in it adds nothing and takes nothing
    await searchIds(page, "4194000");
    assert.deepEqual(await searched(page, api), both);
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2);
    // the result says that the list is added to, and why nothing new appeared
    const strips = await page.textContent(".strips");
    assert.match(strips, /Search narrowed to IDs 4194000–4194000: its result is added to the list/);
    assert.match(strips, /No device with an ID from 4194000 to 4194000 answered/);

    await page.click("#search-settings");
    assert.match(await page.textContent(".search-settings"), /Leave all narrowing fields empty to search anew/);
    await page.fill("#id-from", "");
    await page.fill("#id-to", "");
    await page.fill("#narrow-address", "");
    await page.fill("#narrow-network", "thirty");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => /“thirty” is not a whole number/.test(document.getElementById("toast").textContent));
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2, "nothing was searched");
  },
};
