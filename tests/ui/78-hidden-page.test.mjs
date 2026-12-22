import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A technician puts the laptop aside with the page in another tab: nothing may keep asking the
// plant while the page is out of view, and everything goes on when it comes back. Every area that
// polls has its own pass, each one leaving the others out so that only it can ask.
const DEVICE_ASKS = /\/api\/devices\/\d+\/(objects\/[^/]+\/[^/]+\/(value|properties)|values)|\/api\/devices\/\d+\/objects\/\d+\/\d+(\?|$)/;
const OBJECT_READ = /\/api\/devices\/\d+\/objects\/\d+\/\d+(\?|$)/;
const VALUE_ASK = /\/api\/devices\/\d+\/objects\/\d+\/\d+\/value/;

/** Pretends the page is in another tab (or in view again) the way the browser tells it. */
const setHidden = (page, hidden) => page.evaluate((isHidden) => {
  Object.defineProperty(document, "hidden", { configurable: true, get: () => isHidden });
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => (isHidden ? "hidden" : "visible") });
  document.dispatchEvent(new Event("visibilitychange"));
}, hidden);

/** Out of view for a while: what was asked meanwhile. */
async function askedWhileHidden(page, asked) {
  await setHidden(page, true);
  // a round that was on its way may still land
  await page.waitForTimeout(2500);
  asked.length = 0;
  await page.waitForTimeout(5000);
  return [...asked];
}

async function startAgain(page, base) {
  await open(page, base, { area: "workspace" });
  await openDevice(page, "AHU-01");
}

export default {
  name: "Nothing asks a device while the page is out of view",
  async run({ page, base }) {
    const asked = [];
    page.on("request", (request) => { if (DEVICE_ASKS.test(request.url())) asked.push(request.url()); });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "AHU-01");

    // the watch list
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await page.waitForSelector(".detail.open");
    await page.click(".detail .act-row button[data-act=watch-add]");
    await page.waitForSelector(".detail .act-row button[data-act=watch-remove-here][aria-pressed=true]");
    await page.keyboard.press("3");
    await page.waitForSelector("[data-keep=watch], .row.problem");
    assert.deepEqual(await askedWhileHidden(page, asked), [], "the watch list asked while hidden");
    await setHidden(page, false);
    await page.waitForTimeout(3000);
    assert.ok(asked.length > 0, "the watch list goes on when the page comes back");

    // the details of a point and its technical details: the value, all properties, the priorities
    // the simulators move their values: a changed value reads the point again by itself, which
    // would hide a missing read on coming back
    await page.route(VALUE_ASK, async (route) => {
      const response = await route.fetch();
      const live = await response.json();
      await route.fulfill({ response, json: { ...live, value: "21.0" } });
    });
    await page.route(OBJECT_READ, async (route) => {
      const response = await route.fetch();
      const object = await response.json();
      await route.fulfill({ response, json: { ...object, value: object.units ? `21.0 ${object.units}` : "21.0" } });
    });
    await startAgain(page, base);
    await page.click(".row[data-point]:has-text('Outdoor air temp')");
    await page.waitForSelector(".detail.open");
    await page.click(".detail button[data-act=technical]");
    await page.waitForTimeout(1500);
    assert.deepEqual(await askedWhileHidden(page, asked), [], "the details asked while hidden");
    asked.length = 0;
    await setHidden(page, false);
    // the priorities are as old as the time away: read at once, not after the next round of 20 s
    await page.waitForTimeout(1500);
    assert.ok(asked.some((url) => OBJECT_READ.test(url)), "the point is read again as soon as the page is back");
    await page.waitForTimeout(11000);
    assert.ok(asked.some((url) => /\/properties/.test(url)), "the technical details go on when the page comes back");
    assert.ok(asked.some((url) => VALUE_ASK.test(url)), "the value goes on when the page comes back");

    // the live values of the list, with no point open
    await startAgain(page, base);
    await page.click(".nextbar button[data-act=live-list]");
    await page.waitForSelector(".nextbar button[data-act=live-list][aria-pressed=true]");
    await page.waitForTimeout(1500);
    assert.deepEqual(await askedWhileHidden(page, asked), [], "the live values asked while hidden");
    asked.length = 0;
    await setHidden(page, false);
    await page.waitForTimeout(3000);
    assert.ok(asked.some((url) => /\/values$/.test(url)), "the live values go on when the page comes back");

    // a long watch list on a slow trunk: the round in progress stops at the next point, it does not
    // ask the rest of the list while the page is out of view
    await page.unroute(VALUE_ASK);
    await page.unroute(OBJECT_READ);
    await page.route(VALUE_ASK, async (route) => {
      await new Promise((done) => setTimeout(done, 700));
      await route.continue();
    });
    await startAgain(page, base);
    const rows = await page.locator(".row[data-point]").count();
    let watched = 0;
    for (let index = 0; index < rows && watched < 4; index += 1) {
      await page.locator(".row[data-point]").nth(index).click();
      await page.waitForSelector(".detail.open .act-row");
      // not every object type can be watched
      const add = page.locator(".detail .act-row button[data-act=watch-add]");
      if (!(await add.count())) continue;
      await add.click();
      watched += 1;
    }
    assert.equal(watched, 4, "four points to watch");
    await page.keyboard.press("3");
    await page.waitForSelector("[data-keep=watch], .row.problem");
    const slowAsks = [];
    page.on("request", (request) => { if (VALUE_ASK.test(request.url())) slowAsks.push(request.url()); });
    await page.waitForRequest(VALUE_ASK);
    await setHidden(page, true);
    slowAsks.length = 0;
    await page.waitForTimeout(4000);
    assert.deepEqual(slowAsks, [], "a round on its way went on asking while hidden");
  },
};
