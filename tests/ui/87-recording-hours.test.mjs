import { assert, open } from "./helpers.mjs";

// A recording of eight hours at 1 s with 20 points, as the server sends it: the page draws it in
// reasonable size and, while it runs, asks only for the samples after the ones it holds.
const POINTS = 20;
const SECONDS = 8 * 3600;
const STEP_MS = 1000;

export default {
  name: "Recording: eight hours of twenty points are drawn small and polled by their newest samples",
  async run({ page, base }) {
    const end = Date.now();
    const points = Array.from({ length: POINTS }, (_, index) => ({
      device: 1001, type: 0, instance: index + 1, name: `Zone ${index + 1} temp`, units: "°C", mode: "poll", cov_refused: false,
      samples: Array.from({ length: SECONDS }, (_, second) => [end - (SECONDS - second) * STEP_MS, 20 + Math.sin(second / 300 + index)]),
    }));
    // what the server answers: every poll brings one new sample per point, as a running recording does
    let newest = end;
    const asked = [];
    await page.route(/\/api\/recording(\?|$)/, (route) => {
      const since = new URL(route.request().url()).searchParams.get("since");
      asked.push(since);
      newest += STEP_MS;
      for (const point of points) point.samples.push([newest, 21]);
      const answer = points.map((point) => ({ ...point, count: point.samples.length, samples: since === null ? point.samples : point.samples.filter(([ms]) => ms > Number(since)) }));
      return route.fulfill({ json: { running: true, interval_s: 1, save_error: null, points: answer } });
    });
    await open(page, base, { area: "recording" });
    await page.click("button[data-act=rec-view][data-view=cards]");
    await page.waitForFunction((count) => document.querySelectorAll(".cards .card .chart").length === count, POINTS, { timeout: 60000 });
    // twenty charts of 28 800 values are drawn from a few hundred each, not every one of them
    const drawnKiB = await page.evaluate(() => Math.round(document.querySelector(".page").innerHTML.length / 1024));
    assert.ok(drawnKiB < 1024, `the page holds ${drawnKiB} KiB of drawing`);
    // the next polls ask only for what is newer, and what they bring joins the values held
    // the page polls every two seconds; the test waits for its third answer, not for a time
    const deadline = Date.now() + 15000;
    while (asked.length < 3 && Date.now() < deadline) await page.waitForTimeout(100);
    const held = await page.evaluate(async () => (await import("/store.js")).state.recording.points[0].samples.length);
    assert.ok(asked.length >= 3, `the page polled: ${asked}`);
    assert.equal(asked[0], null, "the first answer is the whole recording");
    assert.ok(asked.slice(1).every((since) => since !== null), `the later polls ask after the newest sample: ${asked}`);
    assert.ok(held >= SECONDS + 2, `the samples of the polls were added to the held ones: ${held}`);
  },
};
