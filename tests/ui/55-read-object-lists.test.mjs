import { assert, focusOn, open, searchInUi } from "./helpers.mjs";

// The object lists as a second step after the search (concept-search-stages.md section 2.2): the
// command above the device list reads them of the chosen device or of all devices in the
// background, the status bar tells how far it is and stops it, and what was read stays.
export default {
  name: "Read object lists: chosen device, all devices, progress and stop in the status bar",
  async run({ page, base, api }) {
    await open(page, base);
    await searchInUi(page);
    const controller = ".row[data-device]:has-text('DDC4000_#21')";
    const plant = ".row[data-device]:has-text('AHU-01')";
    assert.match(await page.textContent(`${controller} .objects`), /not read/, "the search reads no lists");
    const menu = "button[data-act=lists-menu]";
    assert.equal((await page.textContent(menu)).trim(), "Read object lists …");

    // a long pause keeps the controller's scan between two requests until it is stopped
    // chosen by the keys, the device shows its details without being opened and read
    await focusOn(page, ".rows[data-list=devices]");
    while (!(await page.locator(`${controller}.active`).count())) await page.keyboard.press("ArrowDown");
    await page.click(menu);
    assert.match(await page.textContent(".menu.list-run"), /eight devices at a time over BACnet\/IP and one at a time on each MS\/TP bus/);
    // the pause is in the menu itself, the same value as in the device's details
    await page.fill(".menu.list-run #lists-pause", "4000");
    assert.equal((await page.textContent("[data-act=lists-all]")).trim(), "Of all devices (2)");
    await page.click("[data-act=lists-chosen]:has-text('Of the selected devices (1)')");
    await page.waitForSelector(".status .state:has-text('Object lists 0 of 1')");
    assert.equal(await page.isDisabled(menu), true, "one run at a time");
    assert.equal(await page.inputValue("#list-pause"), "4000", "one pause for the menu and the details");
    assert.match(await page.textContent(`${plant} .objects`), /not read/, "only the chosen device");
    await page.click(".status button[data-act=lists-stop]:has-text('Stop')");
    await page.waitForSelector(".status .state:has-text('Ready')", { timeout: 15000 });
    const stopped = await api("object-lists");
    assert.equal(stopped.state, "stopped");
    assert.equal(stopped.total, 1);
    assert.equal(stopped.devices[0].objects.done, false);
    assert.match(await page.textContent(`${controller} .objects`), /\d+ \/ \d+|not read/, "what was read stays");
    assert.equal(await page.locator(".status button[data-act=lists-stop]").count(), 0);

    // the server cannot be asked how far the run is: the status bar does not claim it goes on
    await page.click(menu);
    await page.click("[data-act=lists-chosen]");
    await page.waitForSelector(".status .state:has-text('Object lists 0 of 1')");
    await page.route("**/api/object-lists", (route) => (route.request().method() === "GET" ? route.abort() : route.continue()));
    await page.waitForSelector(".status .state:has-text('Ready')", { timeout: 5000 });
    await page.waitForSelector("#toast.error");
    assert.equal(await page.locator(".status button[data-act=lists-stop]").count(), 0);
    assert.equal(await page.isDisabled(menu), false, "the run is no longer shown as running");
    await page.unroute("**/api/object-lists");
    await api("object-lists/stop", "POST");
    for (let tries = 0; (await api("object-lists")).state === "running"; tries += 1) {
      assert.ok(tries < 100, "the run stops");
      await new Promise((done) => setTimeout(done, 100));
    }

    // all devices without a pause: the controller goes on where it stopped, both come complete
    await page.click(menu);
    await page.fill(".menu.list-run #lists-pause", "0");
    await page.click("[data-act=lists-all]");
    await page.waitForFunction(() => [...document.querySelectorAll(".row[data-device] .objects")].every((cell) => /: \d+$/.test(cell.textContent.trim())), null, { timeout: 30000 });
    await page.waitForSelector(".status .state:has-text('Ready')", { timeout: 15000 });
    const done = await api("object-lists");
    assert.equal(done.state, "done");
    assert.equal(done.ended, 2);
    assert.ok(done.devices.every((device) => device.objects.done), "every list complete");
    assert.equal(await page.isDisabled(menu), false);
  },
};
