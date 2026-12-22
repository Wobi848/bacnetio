import { assert, open, searchByApi } from "./helpers.mjs";

// A release goes to the value it was clicked at, however the list moved meanwhile; and a redraw
// from outside never folds an open select field.
const POLL_WAIT = 12000;
const write = (api, priority) => api("devices/1001/objects/1/1/write", "POST", { value: "41", priority });

export default {
  name: "Release addresses the held value, not its place; outside changes keep an open select",
  async run({ page, base, api }) {
    await searchByApi(api);
    for (const priority of [9, 10, 11]) await write(api, priority);
    await open(page, base, { area: "log" });
    await page.waitForFunction(() => document.querySelectorAll(".row.held").length === 3);
    const rows = await page.$$eval(".row.held .chip.warn", (chips) => chips.map((chip) => chip.textContent));
    assert.equal(rows.length, 3);

    // the pointer is down on the second Release when the answer arrives that the first was released
    // elsewhere: the rows move up behind the held redraw, and the click lands on the old button
    let openGate;
    const gate = new Promise((done) => { openGate = done; });
    await page.route("**/api/messages*", async (route) => {
      await gate;
      await route.continue();
    });
    await api("devices/1001/objects/1/1/release", "POST", { priority: 9 });
    await page.waitForTimeout(3500);
    const second = page.locator(".row.held").nth(1).locator("[data-act=release-held]");
    await second.waitFor();
    const box = await second.boundingBox();
    await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
    await page.mouse.down();
    openGate();
    await page.waitForTimeout(500);
    await page.mouse.up();
    await page.unroute("**/api/messages*");
    await page.waitForFunction(() => document.querySelectorAll(".row.held").length === 1, null, { timeout: POLL_WAIT });
    const held = await api("held");
    assert.deepEqual(held.map((entry) => entry.priority), [11], "the one clicked was released, not its neighbour");

    // an open select field is not folded by a redraw from outside; the change shows after it
    await page.evaluate(() => {
      document.querySelector(".pagehead").dataset.mark = "kept";
      const select = document.createElement("select");
      select.id = "probe";
      select.innerHTML = "<option>a</option><option>b</option>";
      document.body.append(select);
      select.focus();
      // in use: input again and again
      window.typing = setInterval(() => select.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", bubbles: true })), 400);
    });
    await write(api, 12);
    await page.waitForTimeout(7000);
    assert.equal(await page.getAttribute(".pagehead", "data-mark"), "kept", "no redraw while the select is in use");
    // no input for a few seconds: the field is closed though it keeps the focus, the change shows
    await page.evaluate(() => clearInterval(window.typing));
    await page.waitForFunction(() => document.querySelectorAll(".row.held").length === 2, null, { timeout: POLL_WAIT });
  },
};
