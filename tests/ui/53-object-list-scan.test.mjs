import { assert, open, searchInUi, showSite } from "./helpers.mjs";

// The object list of one device, scanned from its details: a pause for slow buses, stopped part
// way, then read again. A list that did not come complete is never called offline (field report
// 2026-11-26: devices on an MS/TP trunk answered the search but were marked offline).
export default {
  name: "Object list scan: pause, stop, state shown, read again",
  async run({ page, base, api }) {
    await open(page, base);
    await searchInUi(page);
    const controller = ".row[data-device]:has-text('DDC4000_#21')";
    const { instance } = (await api("scan")).devices.find((device) => device.name === "DDC4000_#21");
    await page.click(controller);
    await page.waitForSelector(".detail .list-status[data-state=done]");
    // a long pause keeps the scan between two requests until it is stopped
    await page.fill("#list-pause", "4000");
    await page.click("button[data-act=list-scan]:has-text('Read object list again')");
    await page.waitForSelector(".detail .list-status[data-state=running]");
    assert.equal(await page.isDisabled("#list-pause"), true, "the pause stays while the scan runs");
    await page.click("button[data-act=list-stop]:has-text('Stop reading the list')");
    await page.waitForSelector(".detail .list-status[data-state=notRead]");
    const progress = await api(`devices/${instance}/object-list`);
    assert.equal(progress.state, "stopped");
    assert.equal(progress.pause_ms, 4000);
    assert.match(await page.textContent(".detail .list-status"), /List not read\s*The scan of the object list was stopped/);
    // the tree and the device list say so, none says offline
    const treeChip = `.node[data-act=tree-device][data-device="${instance}"] .list-gap`;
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
