import { assert, open, openFold, reload, SIM_PORT } from "./helpers.mjs";

/** Opens the search settings, enters one address and searches with the settings. */
async function searchAddress(page, address) {
  await page.click("#search-settings");
  await openFold(page, "narrow");
  await page.fill("#narrow-address", address);
  await page.click(".search-settings [data-act=find]");
}

// the name is the first text of the cell: a mark of the last search (new) may follow it
const listed = (page) => page.$$eval(".row[data-device] .name", (cells) => cells.map((cell) => cell.firstChild.textContent).sort());

/** Searches the device IDs of one device only, with the other narrowing fields empty. */
async function searchIds(page, id) {
  await page.click("#search-settings");
  await openFold(page, "narrow");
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

// A large or slow site is searched in parts: one IP, one device ID range or a list of networks at
// a time, without the object lists unless switched on, each search adding to the site's devices; a
// network list that is none is refused. That a search of everything replaces them is in
// tests/narrowed_search.rs, two networks of a router there too.
export default {
  name: "Search narrowed: one IP, ID range or networks without object lists, adding to the site",
  async run({ page, base, api }) {
    await open(page, base);
    // a switch stored on from the time it was on by default does not count
    await page.evaluate(() => {
      const session = JSON.parse(localStorage.getItem("bacnetio.session"));
      session.settings = { ...session.settings, objectLists: true };
      localStorage.setItem("bacnetio.session", JSON.stringify(session));
    });
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    await page.click("#search-settings");
    await openFold(page, "narrow");
    await openFold(page, "slow");
    for (const field of ["#narrow-network", "#narrow-address", "#id-from", "#id-to"]) await page.waitForSelector(`.search-settings ${field}`);
    assert.equal(await page.isChecked("#object-lists"), false, "the search reads no object lists unless switched on");
    await page.click(".search-settings [data-act=close-menu]");

    await searchAddress(page, `127.0.0.2:${SIM_PORT}`);
    await page.waitForFunction(() => document.querySelectorAll(".row[data-device]").length === 1 && !document.querySelector(".progress"), null, { timeout: 30000 });
    assert.deepEqual(await listed(page), ["AHU-01"]);
    // the list is left for when the device is opened, and the cell says so, without a warning
    assert.match(await page.textContent(".row[data-device] .objects"), /not read$/);
    assert.equal(await page.getAttribute(".row[data-device] .objects [title]", "title"), "Not read by the search: the object list is read when the device is opened, or with Read object lists.");
    assert.equal(await page.$$eval(".row[data-device] .objects .chip", (chips) => chips.length), 0);
    await page.click(".tabs a[data-area=problems]");
    await page.waitForSelector("[data-keep=problems]");
    assert.equal(await page.$$eval(".row.problem[data-open-device]", (rows) => rows.length), 0, "a list not read is no problem");
    assert.doesNotMatch(await page.textContent("body"), /Offline/);
    await page.click(".tabs a[data-area=workspace]");

    // switched on, the search reads the list too
    await page.click("#search-settings");
    await openFold(page, "slow");
    await page.check("#object-lists");
    await page.click(".search-settings [data-act=close-menu]");
    await searchAddress(page, `127.0.0.3:${SIM_PORT}`);
    // the list stands on what this search found; All devices shows the site it added to
    await page.waitForSelector(".last-view", { timeout: 30000 });
    await page.waitForFunction(() => !document.querySelector(".progress"));
    assert.deepEqual(await listed(page), ["DDC_#21"]);
    await page.click(".last-view button[data-view=all]");
    assert.deepEqual(await listed(page), ["AHU-01", "DDC_#21"], "the second search added to the first");
    const controller = (await api("scan")).devices.find((device) => device.address === `127.0.0.3:${SIM_PORT}`);
    assert.equal(controller.objects.done, true, "the list was read in the search");

    // turned on, the switch is kept with the search settings, also after a reload
    await reload(page);
    await page.waitForSelector(".side-card", { state: "attached" });
    await page.click("#search-settings");
    assert.equal(await page.isChecked("#object-lists"), true, "a group with something set is open");
    assert.equal(await page.inputValue("#narrow-address"), `127.0.0.3:${SIM_PORT}`);
    await page.uncheck("#object-lists");

    // the explanations are hidden until asked for; then they stay shown
    await page.click("#explanations");
    assert.match(await page.innerText(".search-settings"), /networks, an IP, a router or a device ID range adds to the site/);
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
    // the list stands on the result of this search, which found nobody, and says so
    assert.match(await page.textContent("#devices-list .empty"), /The last search found no device\./);
    await page.click(".last-view button[data-view=all]");
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2);
    // the result says that the list is added to, and why nothing new appeared
    const strips = await page.textContent(".strips");
    assert.match(strips, /Search narrowed to IDs 4194000–4194000: its result is added to the list/);
    assert.match(strips, /No device with an ID from 4194000 to 4194000 answered/);

    await page.click("#search-settings");
    assert.match(await page.innerText(".search-settings"), /Leave all narrowing fields empty to search anew/);
    await openFold(page, "narrow");
    await page.fill("#id-from", "");
    await page.fill("#id-to", "");
    await page.fill("#narrow-address", "");
    await page.fill("#narrow-network", "thirty");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => /“thirty” is no list of networks/.test(document.getElementById("toast").textContent));
    assert.equal(await page.$$eval(".row[data-device]", (rows) => rows.length), 2, "nothing was searched");
    // the server says which number it does not take, and keeps the site
    await page.fill("#narrow-network", "36, 65535");
    await page.click(".search-settings [data-act=find]");
    await page.waitForFunction(() => /65535 is no network number: 1 to 65534/.test(document.body.textContent));
    assert.equal((await api("scan")).devices.length, 2);
    await page.click("#search-settings");
    await openFold(page, "narrow");

    // several networks: each gets its Who-Is; no router reaches them here, so nobody answers, and
    // the devices found before stay
    await page.fill("#narrow-network", "166, 170-175");
    await page.click(".search-settings [data-act=find]");
    assert.deepEqual(await searched(page, api), both);
    const notes = await page.textContent(".strips");
    assert.match(notes, /Search narrowed to network 166, 170–175: its result is added to the list/);
    assert.match(notes, /No device on network 166, 170–175 answered/);
  },
};
