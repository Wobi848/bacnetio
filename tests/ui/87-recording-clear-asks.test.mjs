import { assert, open, searchByApi } from "./helpers.mjs";

// Clearing deletes the values and their saved copy for good, so the page asks first; and a
// recording that cannot be saved to the data folder says so, in words, and goes on.
export default {
  name: "Recording: Clear asks before it deletes; a failed save is said on the page",
  async run({ page, base, api }) {
    await searchByApi(api);
    await api("recording/points", "POST", { device: 1001, type: 0, instance: 1 });
    await api("recording/start", "POST", { interval_s: 5 });
    for (let tries = 0; tries < 100; tries++) {
      if ((await api("recording")).points[0].samples.length > 0) break;
      await new Promise((done) => setTimeout(done, 100));
    }
    await api("recording/stop", "POST");
    await open(page, base, { area: "recording" });
    await page.waitForSelector("button[data-act=rec-clear]");
    const values = () => page.textContent(".toolbar .rec-state");

    await page.click("button[data-act=rec-clear]");
    await page.waitForSelector(".ask [data-act=rec-clear-yes]");
    assert.match(await page.textContent(".ask"), /^Clear all values\?/);
    assert.doesNotMatch(await values(), /· 0 values$/, "nothing is deleted by the first click");
    await page.click(".ask [data-act=rec-clear-keep]");
    await page.waitForSelector(".strip.info");
    assert.equal(await page.locator(".ask").count(), 0);
    assert.doesNotMatch(await values(), /· 0 values$/);

    await page.click("button[data-act=rec-clear]");
    await page.click(".ask [data-act=rec-clear-yes]");
    await page.waitForFunction(() => /· 0 values$/.test(document.querySelector(".toolbar .rec-state")?.textContent ?? ""));
    assert.equal(await page.locator(".ask").count(), 0);

    // the data folder cannot be written: the answer of the server, as it sends it with the reason
    await page.route(/\/api\/recording(\?|$)/, async (route) => {
      const answer = await (await route.fetch()).json();
      await route.fulfill({ json: { ...answer, save_error: "No space left on device (os error 28)" } });
    });
    await page.click("button[data-act=rec-view][data-view=cards]");
    await page.waitForSelector(".strip[role=alert]", { timeout: 10000 });
    assert.match(await page.textContent(".strip[role=alert]"), /could not be saved to the data folder \(No space left on device \(os error 28\)\)\. The recording goes on in memory/);
  },
};
