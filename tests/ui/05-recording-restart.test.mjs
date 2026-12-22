import { assert, load, open, openDevice, searchInUi } from "./helpers.mjs";

// A recording stopped (or crashed) and bacnetio restarted: the page says that values of an earlier
// recording are there, offers them as the CSV the page exports, and discards them only after a
// question. The recording itself does not start again.
export default {
  name: "Recording: the values of an earlier recording after a restart",
  async run({ page, base, api, restart }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Supply air temp')");
    await page.click(".detail button[data-act=rec-add]");
    await page.waitForSelector(".detail .act-row button[data-act=rec-remove-here][aria-pressed=true]");
    await api("recording/start", "POST", { interval_s: 1 });
    await page.waitForFunction(async () => (await (await fetch("/api/recording")).json()).points[0].samples.length >= 2, null, { timeout: 15000 });
    await api("recording/stop", "POST");

    // the open page tells it by itself, without being loaded again
    await page.keyboard.press("4");
    await page.waitForSelector("[data-act=rec-clear]");
    assert.equal(await page.locator(".strip.earlier").count(), 0);
    await restart();
    await page.waitForSelector(".strip.earlier", { timeout: 30000 });
    await load(page, base);
    await page.keyboard.press("4");
    await page.waitForSelector(".strip.earlier");
    // from when to when, how many values of how many points
    assert.match(await page.textContent(".strip.earlier"), /Values of an earlier recording are here/);
    assert.match(await page.textContent(".strip.earlier .mono"), /^.+ to .+ · \d+ values? · 1 point$/);
    assert.match(await page.textContent(".strip.earlier"), /does not go on by itself/);
    // the recording is empty and stopped: nothing is read again unasked
    assert.equal((await api("recording")).running, false);
    assert.equal((await api("recording")).points.length, 0);
    // the file is the page's CSV, with the times at the viewer's offset
    const href = await page.getAttribute(".strip.earlier a[download]", "href");
    assert.match(href, /^\/api\/recording\/earlier\/\d+\/csv\?offset_min=-?\d+$/);
    const csv = await (await page.request.get(base + href)).text();
    assert.match(csv, /^\uFEFFTime;\d+ Analog input 1 Supply air temp \(°C\)\r\n\d{4}-\d\d-\d\d \d\d:\d\d:\d\d;[\d.]+\r\n/);

    // discarding asks first; "Cancel" keeps them
    await page.click("button[data-act=rec-earlier-ask]");
    assert.match(await page.textContent(".ask b"), /Discard these values for good\?/);
    await page.click("button[data-act=rec-earlier-keep]");
    assert.equal((await api("recording/earlier")).length, 1);
    await page.click("button[data-act=rec-earlier-ask]");
    await page.click("button[data-act=rec-earlier-discard]");
    await page.waitForFunction(() => !document.querySelector(".strip.earlier, .ask"));
    assert.deepEqual(await api("recording/earlier"), []);
  },
};
