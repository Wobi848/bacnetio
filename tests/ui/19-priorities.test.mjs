import { assert, open, openDevice, reload, searchByApi, searchInUi } from "./helpers.mjs";

// All 16 priorities show at once. A write that would not act, because a higher priority holds the
// value, asks first; so does releasing a slot that does not win. A typed value survives redraws.
export default {
  name: "Priority array: 16 slots, warning before a write that would not act",
  async run({ page, base, api, another }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector("button[data-act=priority-grid]");
    // folded until asked for, and remembered across a reload
    assert.equal(await page.$(".slots"), null);
    await page.click("button[data-act=priority-grid]");
    assert.equal(await page.$$eval(".slots .slot", (slots) => slots.length), 16);
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    // the live value redraws every 2 s and must leave what is being typed alone
    await page.fill("#new-value", "77");
    await page.waitForTimeout(2500);
    assert.equal(await page.inputValue("#new-value"), "77");
    // priority 5 holds a value
    await api("devices/1001/objects/1/1/write", "POST", { value: "45", priority: 5 });
    await reload(page);
    await page.waitForSelector(".row[data-point]", { timeout: 30000 });
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".slot-row.win");
    assert.match(await page.textContent(".stack-now"), /Priority 5 wins/);
    assert.equal(await page.$$eval(".slot-row", (rows) => rows.length), await page.$$eval(".slots .slot.held", (slots) => slots.length), "only the set slots have a row");
    assert.equal(await page.textContent(".slot-row.win .n"), "5", "the winning slot is marked in its row");
    assert.equal(await page.$$eval(".slots .slot", (slots) => slots.length), 16, "the grid stays open after a reload");
    assert.equal(await page.textContent("button[data-act=priority-grid]"), "Hide all 16 priorities");
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    await page.fill("#new-value", "60");
    await page.click(".slots .slot:nth-child(8)");
    assert.equal(await page.inputValue("#priority"), "8");
    await page.click("button[data-act=write]");
    assert.match(await page.textContent(".ask"), /Priority 5 holds .* higher than 8/);
    await page.click("button[data-act=confirm-no]");
    assert.equal(await page.$(".slots .slot:nth-child(8).held"), null, "cancel writes nothing");
    await page.click("button[data-act=write]");
    await page.click("button[data-act=confirm-yes]");
    await page.waitForSelector(".slots .slot:nth-child(8).mine");
    await page.click("button[data-act=release][data-priority='8']");
    assert.match(await page.textContent(".ask"), /releasing 8 changes nothing/);
    await page.click("button[data-act=confirm-yes]");
    await page.waitForFunction(() => !document.querySelector(".slots .slot:nth-child(8).held"));
    await page.click("button[data-act=priority-grid]");
    assert.equal(await page.$(".slots"), null);
    assert.equal(await page.evaluate(() => localStorage.getItem("bacnetio.priorityGrid")), "hidden", "folded again is remembered");
    await api("devices/1001/objects/1/1/release", "POST", { priority: 5 });

    // another system holds priority 3, bacnetio holds 8; the page is locked again after a reload
    const other = await another();
    await searchByApi(other.api);
    await other.api("devices/1001/objects/1/1/write", "POST", { value: "60", priority: 3 });
    await api("devices/1001/objects/1/1/write", "POST", { value: "20", priority: 8 });
    await reload(page);
    await page.waitForSelector(".row[data-point]", { timeout: 30000 });
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".slot-row:not(.mine)");
    assert.equal(await page.locator(".slot-row:not(.mine) button[data-act=release-other]").count(), 0, "locked: another system's value has no release");
    // our own value is released without the unlock; the question stands where its button is
    await page.click(".slot-row.mine button[data-act=release]");
    assert.match(await page.textContent(".detail .ask"), /releasing 8 changes nothing/);
    assert.equal(await page.locator("button[data-act=unlock]").count(), 0, "no unlock question for our own release");
    await page.click("button[data-act=confirm-no]");
    assert.equal(await page.locator(".ask").count(), 0);
    // unlocked, the other system's value can be released, after a question and with a log entry
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    await page.click(".slot-row:not(.mine) button[data-act=release-other][data-priority='3']");
    assert.match(await page.textContent(".detail .ask"), /Priority 3 holds .* written by another system/);
    await page.click("button[data-act=confirm-yes]");
    await page.waitForFunction(() => ![...document.querySelectorAll(".slot-row .n")].some((n) => n.textContent === "3"));
    const log = await api("log");
    assert.ok(log.some((entry) => entry.device === 1001 && entry.type === 1 && entry.priority === 3 && entry.action === "release"), "the release is in the write log");
    await api("devices/1001/objects/1/1/release", "POST", { priority: 8 });
  },
};
