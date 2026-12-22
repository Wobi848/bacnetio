import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// bacnetio started again: a change of many points that waited for its confirmation is gone and
// cannot be written after unlocking again; a chosen plant view that the new process cannot show
// does not leave the point list empty; a select field in use is not folded by the load.
const POLL_WAIT = 30000;

export default {
  name: "A new bacnetio process closes the change of many points and the select in use stays",
  async run({ page, base, restart }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click("[data-act=view-menu]");
    await page.click("[data-act=select-toggle]");
    await page.fill("#filter", "Room temp 2.0");
    await page.waitForFunction(() => document.querySelectorAll(".row[data-point]").length === 9);
    await page.click("[data-act=pick-shown]");
    await page.click("[data-act=many-open]");
    await page.selectOption("#many-kind", "outOfService");
    await page.selectOption("#many-value", "true");
    if (await page.$(".many-panel [data-act=unlock]")) await page.click(".many-panel [data-act=unlock]");
    await page.click("[data-act=many-ask]");
    await page.waitForSelector("[data-act=many-write]");
    await page.evaluate(async () => {
      window.pageState = (await import("/store.js")).state;
      window.pageState.node = "view:7";
      // a select in use: input just now, again and again, while the new process is loaded
      const select = document.createElement("select");
      select.id = "probe";
      select.innerHTML = "<option>a</option><option>b</option>";
      document.body.append(select);
      select.focus();
      document.querySelector(".pagehead").dataset.mark = "kept";
      window.typing = setInterval(() => select.dispatchEvent(new KeyboardEvent("keydown", { key: "Shift", bubbles: true })), 400);
    });

    await page.waitForTimeout(3500);
    await restart();
    await page.waitForFunction(() => window.pageState.outside.restarts >= 1 && !window.pageState.outside.restarting, null, { timeout: POLL_WAIT });
    assert.equal(await page.getAttribute(".pagehead", "data-mark"), "kept", "no redraw while the select is in use");
    assert.equal(await page.evaluate(() => window.pageState.changeMany), null, "the change of the old process is closed");
    await page.evaluate(() => clearInterval(window.typing));
    await page.waitForFunction(() => !document.querySelector(".pagehead")?.dataset.mark, null, { timeout: POLL_WAIT });
    assert.equal(await page.locator("[data-act=many-write]").count(), 0, "nothing waits to be written");
    assert.equal(await page.locator(".many-panel").count(), 0);
    assert.ok(await page.locator(".row[data-point]").count() > 0, "the point list is not empty");
  },
};
