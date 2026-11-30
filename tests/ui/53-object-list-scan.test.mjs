import { assert, open, readListsInSearch, searchInUi, showSite } from "./helpers.mjs";

// The object list of one device, scanned from its details: a pause for slow buses, stopped part
// way, then read again. A complete list read again stays until the new one is complete, and a list
// that did not come complete is never called offline (field report 2026-11-26: devices on an MS/TP
// trunk answered the search but were marked offline).
export default {
  name: "Object list scan: pause, stop, kept list, remembered list, state shown, read again",
  async run({ page, base, api }) {
    await open(page, base);
    // the complete list comes from the search
    await readListsInSearch(page);
    await searchInUi(page);
    const controller = ".row[data-device]:has-text('DDC4000_#21')";
    const { instance } = (await api("scan")).devices.find((device) => device.name === "DDC4000_#21");
    const treeChip = `.node[data-act=tree-device][data-device="${instance}"] .list-gap`;
    // opened, so that the reload below finds it again
    await page.dblclick(controller);
    await page.click("[data-act=more-menu]");
    await page.click("[data-act=device-details]");
    await page.waitForSelector(".detail .list-status[data-state=done]");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    // a long pause keeps the scan between two requests until it is stopped
    await page.fill("#list-pause", "4000");
    await page.click("button[data-act=list-scan]:has-text('Read object list again')");
    await page.waitForSelector(".detail .list-status[data-state=running]");
    assert.equal(await page.isDisabled("#list-pause"), true, "the pause stays while the scan runs");
    const reading = await page.request.post(`${base}/api/devices/${instance}/read`);
    assert.equal(reading.status(), 409, "no reading of the device while its list is scanned");
    await page.click("button[data-act=list-stop]:has-text('Stop reading the list')");
    await page.waitForSelector(".detail .list-status[data-state=done]");
    const progress = await api(`devices/${instance}/object-list`);
    assert.equal(progress.state, "stopped");
    assert.equal(progress.pause_ms, 4000);
    assert.equal(progress.device.objects.done, true, "the complete list stays");
    assert.match(await page.textContent(".detail .list-status"), /Read completely: \d+ entries Reading it again did not finish; the complete list read before stays\./);
    assert.equal(await page.locator(treeChip).count(), 0);
    assert.equal(await page.locator(`${controller} .list-gap`).count(), 0);

    // the site opened again from what bacnetio remembers knows no entries: a stop leaves the list not read
    const [site] = await api("sites");
    await api("sites/open", "POST", { name: site.name });
    await page.reload();
    // the page opens the device again, its data in the column on request; the site kept the
    // number of entries, not the list, and says so instead of calling the list complete
    await page.waitForSelector(".row[data-point], .row.group", { timeout: 30000 });
    await page.click("[data-act=more-menu]");
    await page.click("[data-act=device-details]");
    await page.waitForSelector(".detail .list-status[data-state=remembered]");
    await page.waitForFunction(() => !document.querySelector(".status .dot.busy"), null, { timeout: 30000 });
    assert.match(await page.textContent(".detail .list-status"), /Remembered with the site: \d+ entries\. bacnetio keeps their number, not the list itself/);
    assert.equal((await api("scan")).devices.find((device) => device.instance === instance).objects.remembered, true);
    await page.fill("#list-pause", "4000");
    assert.equal((await page.textContent("button[data-act=list-scan]")).trim(), "Read object list", "nothing kept to read again");
    await page.click("button[data-act=list-scan]");
    await page.waitForSelector(".detail .list-status[data-state=running]");
    await page.click("button[data-act=list-stop]");
    await page.waitForSelector(".detail .list-status[data-state=notRead]");
    assert.match(await page.textContent(".detail .list-status"), /List not read\s*The scan of the object list was stopped/);
    // the tree and the device list say so, none says offline
    assert.equal((await page.textContent(treeChip)).trim(), "not read");
    assert.match(await page.getAttribute(treeChip, "title"), /^List not read: The scan of the object list was stopped/);
    await showSite(page);
    assert.match(await page.textContent(`${controller} .objects .list-gap`), /not read/);
    assert.doesNotMatch(await page.textContent("body"), /Offline/);
    // chosen by the keys, the device shows its details without being opened and read
    await page.focus(".rows[data-list=devices]");
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".detail .list-status[data-state=notRead]");
    // again without a pause: the list comes complete
    await page.fill("#list-pause", "0");
    await page.click("button[data-act=list-scan]:has-text('Read object list')");
    await page.waitForSelector(".detail .list-status[data-state=done]", { timeout: 15000 });
    assert.match(await page.textContent(".detail .list-status"), /Read completely: \d+ entries/);
    assert.equal(await page.locator(`${controller} .list-gap`).count(), 0);
    const refused = await page.request.post(`${base}/api/devices/${instance}/object-list`, { data: { pause_ms: 10001 } });
    assert.equal(refused.status(), 400);
  },
};
