import { assert, open, openDevice, searchByApi } from "./helpers.mjs";

// The page follows what changes outside it: bacnetio ending or starting again, a second window, the
// alarms devices send, and the daily look for a new version in a page left open. One cheap answer
// (the messages poll, which runs anyway) tells what changed.
const POLL_WAIT = 12000;
const notice = "#outage:not([hidden])";

export default {
  name: "The page follows bacnetio ending, a new start, other windows, alarms and a new version",
  async run({ page, base, api, context, restart }) {
    await searchByApi(api);
    await open(page, base, { area: "workspace" });
    await page.waitForSelector(".row[data-device]");

    // one missing answer is no end; several in a row are, said in the page until it answers again
    let down = 0;
    await page.route("**/api/messages*", (route) => (down-- > 0 ? route.abort() : route.continue()));
    down = 1;
    await page.waitForTimeout(4000);
    assert.equal(await page.locator(notice).count(), 0, "one missed answer is not an end");
    down = 1000;
    await page.waitForSelector(notice, { timeout: POLL_WAIT });
    assert.match(await page.textContent("#outage"), /BACnetIO is not running.*old/s);
    assert.ok(await page.$eval("#toast", (toast) => toast.hidden), "a notice, not a toast");
    down = 0;
    await page.waitForSelector(notice, { state: "hidden", timeout: POLL_WAIT });
    await page.unroute("**/api/messages*");

    // a held value written elsewhere (a second window, the AI after its confirmation) shows
    // here with the count in the status bar, and goes when released there
    const held = "#status [data-area-go=log]";
    assert.equal(await page.locator(held).count(), 0);
    await api("devices/1001/objects/1/1/write", "POST", { value: "41", priority: 9 });
    await page.waitForSelector(held, { timeout: POLL_WAIT });
    await api("devices/1001/objects/1/1/release", "POST", { priority: 9 });
    await page.waitForFunction(() => !document.querySelector("#status [data-area-go=log]"), null, { timeout: POLL_WAIT });

    // the recording and the sites changed elsewhere
    await page.evaluate(() => { location.hash = "#/recording"; });
    await page.waitForSelector(".rows .empty h2");
    await api("recording/points", "POST", { device: 1001, type: 1, instance: 1 });
    await page.waitForFunction(() => !document.querySelector(".rows .empty h2"), null, { timeout: POLL_WAIT });
    await page.evaluate(() => { location.hash = "#/sites"; });
    await page.waitForSelector(".sites .site.open");
    const name = (await api("sites"))[0].name;
    await api("sites/rename", "POST", { name, title: "Changed elsewhere" });
    await page.waitForFunction(() => /Changed elsewhere/.test(document.querySelector(".sites")?.textContent ?? ""), null, { timeout: POLL_WAIT });

    // an alarm a device sent by itself: the line and the count at Problems come without a click
    await page.route("**/api/events", (route) => route.fulfill({ json: [{ time: 1700000000, device: 1001, type: 0, instance: 1, from: "normal", to: "high-limit", text: "Too warm" }] }));
    await page.route("**/api/messages*", async (route) => {
      const answer = await (await route.fetch()).json();
      await route.fulfill({ json: { ...answer, changes: { ...answer.changes, events: 99 } } });
    });
    await page.evaluate(() => { location.hash = "#/problems"; });
    await page.waitForSelector(".rows[data-keep=problems] .row.problem", { timeout: POLL_WAIT });
    assert.match(await page.textContent(".rows[data-keep=problems]"), /Too warm/);
    assert.match(await page.textContent(".tabs a[href='#/problems'] .n"), /1/);
    await page.unroute("**/api/messages*");
    await page.unroute("**/api/events");

    // a new version asked for in a page left open: the kept answer is a day old, the poll asks again
    const version = (await api("info")).version;
    let asked = 0;
    await page.route("**/api/update", (route) => {
      asked += 1;
      return route.fulfill({ json: { current: "0.1.0", latest: null, newer: false } });
    });
    const keepAnswer = (age) => page.evaluate(([version, age]) => {
      localStorage.setItem("bacnetio.update", JSON.stringify({ at: Date.now() - age, current: version, newer: false }));
    }, [version, age]);
    // an answer of this version from an hour ago is not due: no question in several polls
    await keepAnswer(3600 * 1000);
    await page.waitForTimeout(7000);
    assert.equal(asked, 0, "not asked within the day");
    await keepAnswer(25 * 3600 * 1000);
    await page.waitForFunction(() => JSON.parse(localStorage.getItem("bacnetio.update")).at > Date.now() - 60000, null, { timeout: POLL_WAIT });
    assert.equal(asked, 1, "asked once the kept answer was a day old");
    await page.waitForTimeout(7000);
    assert.equal(asked, 1, "not again within the day");
    await page.unroute("**/api/update");

    // bacnetio started again: the page loads the new process anew and stays where it is
    await page.evaluate(() => { location.hash = "#/workspace"; });
    await openDevice(page, "AHU-01");
    await page.fill("#filter", "Zone.07");
    await restart();
    await page.waitForFunction(() => /not connected/.test(document.querySelector(".side .site-group .side-detail")?.textContent ?? ""), null, { timeout: 30000 });
    assert.equal(await page.inputValue("#filter"), "Zone.07", "what was typed stays");
    assert.equal(await page.textContent(".pagehead h1"), "AHU-01", "the open device stays where it is still known");
    await page.waitForSelector(notice, { state: "hidden", timeout: POLL_WAIT });
  },
};
