import { assert, focusOn, load, open, openDevice, searchInUi, showSite } from "./helpers.mjs";

// The status bar opens the activity drawer (docs/concept-traffic.md): the lines of a reading, a
// device that does not answer marked as a problem, the filters, pause and clear, closing in every
// way, the height kept, and the phone, where it covers the screen. No simulator stays silent to
// requests, so one line of a device that does not answer is added to what the server answers.
const SILENT = {
  id: 999999, at: Date.now(), kind: "request", device: 1001, name: "AHU-01", service: "ReadProperty", what: "Analog value 12 present-value",
  took_ms: 4000, open: false, result: "no answer, asked again (2 of 2)", problem: true, retry: { number: 2, of: 2 }, count: null,
};
const lines = (page) => page.locator("#activity .act-line");
/** Pictures of the drawer for a look by eye: only with BACNETIO_TEST_SHOTS=<folder>. */
async function shoot(page, name) {
  const folder = process.env.BACNETIO_TEST_SHOTS;
  if (!folder) return;
  for (const theme of ["light", "dark"]) {
    await page.evaluate((look) => { document.documentElement.dataset.theme = look; }, theme);
    await page.screenshot({ path: `${folder}/activity-${name}-${theme}.png` });
  }
  await page.evaluate(() => { document.documentElement.dataset.theme = "light"; });
}
const shown = (page) => page.isVisible("#activity");

/** Where an element is; the drawer is drawn anew twice a second, so one that was just replaced is asked again. */
async function placed(locator) {
  for (let attempt = 0; attempt < 20; attempt++) {
    const box = await locator.boundingBox().catch(() => null);
    if (box) return box;
    await new Promise((done) => setTimeout(done, 100));
  }
  throw new Error("the element never had a place");
}

export default {
  name: "Activity drawer of the status bar",
  async run({ page, base, api }) {
    await page.route("**/api/traffic*", async (route) => {
      const response = await route.fetch();
      const traffic = await response.json();
      traffic.entries.push(SILENT);
      await route.fulfill({ response, json: traffic });
    });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    assert.equal(await shown(page), false, "shut until asked");

    // a click on the status bar, and again, opens and shuts it
    await page.click("#status .state");
    await page.waitForSelector("#activity .act-line");
    assert.equal(await page.getAttribute("[data-act=activity]", "aria-expanded"), "true");
    await page.click("#status .state");
    assert.equal(await shown(page), false);

    // the button, Close, the key T and Esc
    await page.click("#status [data-act=activity]");
    assert.equal(await shown(page), true);
    await page.click("#activity [data-act=activity-close]");
    assert.equal(await shown(page), false);
    await page.keyboard.press("t");
    assert.equal(await shown(page), true);
    await page.keyboard.press("Escape");
    assert.equal(await shown(page), false);

    // a capital T (Shift or Caps Lock) opens too; Esc in a field of the drawer leaves it open
    await page.keyboard.press("Shift+T");
    assert.equal(await shown(page), true);
    await focusOn(page, "#activity-device");
    await page.keyboard.press("Escape");
    assert.equal(await shown(page), true, "Esc belongs to the field");
    await page.evaluate(() => document.activeElement.blur());
    await page.keyboard.press("Escape");
    assert.equal(await shown(page), false);

    // a reading brings its lines, in words, and the head counts them
    await openDevice(page, "DDC4000_#21");
    await page.keyboard.press("t");
    assert.equal(await page.inputValue("#activity-device"), "21", "preset to the open device");
    // Esc in a field of the drawer closes nothing under it either, such as the device's data
    await page.waitForSelector(".detail");
    await focusOn(page, "#activity-device");
    await page.keyboard.press("Escape");
    assert.equal(await shown(page), true, "the drawer stays");
    assert.ok(await page.$(".detail"), "the device's data under the drawer stay open");
    await page.evaluate(() => document.activeElement.blur());
    await page.waitForSelector("#activity .act-line:has-text('ReadPropertyMultiple')");
    const first = await lines(page).first().textContent();
    assert.match(first, /\d\d:\d\d:\d\d\.\d{3}/);
    assert.match(await page.textContent("#activity-now"), /Last minute: ok \d+/);
    assert.match(await page.textContent("#activity-lines"), /DDC4000_#21/);
    assert.doesNotMatch(await page.textContent("#activity-lines"), /AHU-01/);

    // all devices: the device that does not answer is a problem; only problems keeps just it
    await page.selectOption("#activity-device", "");
    const problem = page.locator("#activity .act-line.problem:has-text('AHU-01')");
    assert.equal(await problem.count(), 1);
    assert.match(await problem.textContent(), /AHU-01.*ReadProperty Analog value 12 present-value.*no answer, asked again \(2 of 2\)/s);
    assert.notEqual(await problem.locator(".act-result").evaluate((element) => getComputedStyle(element).color), await lines(page).last().locator(".act-time").evaluate((element) => getComputedStyle(element).color));
    await page.click("#activity [data-act=activity-problems]");
    assert.equal(await page.getAttribute("#activity [data-act=activity-problems]", "aria-pressed"), "true");
    assert.equal(await lines(page).count(), await page.locator("#activity .act-line.problem").count());
    assert.equal(await page.locator("#activity .act-line:not(.problem)").count(), 0);
    await page.selectOption("#activity-device", "1001");
    assert.equal(await lines(page).count(), 1, "only the device that does not answer");
    await page.selectOption("#activity-device", "");
    await page.click("#activity [data-act=activity-problems]");

    // pause freezes the lines while the counts go on, resume brings the new ones
    await page.click("#activity [data-act=activity-pause]");
    assert.match(await page.textContent("#activity .act-paused"), /Paused/);
    // counted once paused: a request answered just before the click may still have come in
    const before = await lines(page).count();
    const okBefore = await page.textContent("#activity-now");
    await api("devices/1001/read", "POST");
    await page.waitForFunction((text) => document.getElementById("activity-now").textContent !== text, okBefore, { timeout: 15000 });
    assert.equal(await lines(page).count(), before, "the list stands still");
    await page.click("#activity [data-act=activity-pause]");
    await page.waitForFunction((count) => document.querySelectorAll("#activity .act-line").length > count, before, { timeout: 15000 });

    // a line opens its device, from the context menu too, and copies itself
    await showSite(page);
    await page.click("#activity .act-line:has-text('DDC4000_#21') >> nth=0");
    await page.waitForFunction(() => document.querySelector(".pagehead h1")?.textContent.includes("DDC4000_#21"));
    await showSite(page);
    await page.click("#activity .act-line:has-text('DDC4000_#21') >> nth=0", { button: "right" });
    const menu = await page.textContent(".context-menu");
    assert.match(menu, /Open device/);
    assert.match(menu, /Copy line/);
    await page.keyboard.press("Escape");

    await shoot(page, "desktop");

    // clear empties the list; what happened before does not come back
    await page.click("#activity [data-act=activity-clear]");
    assert.equal(await lines(page).count(), 0);
    await page.waitForTimeout(1200);
    assert.equal(await lines(page).count(), 0);

    // the height is dragged at the top edge and kept in this browser
    const edge = await page.locator("#activity .act-resize").boundingBox();
    const heightBefore = (await page.locator("#activity").boundingBox()).height;
    await page.mouse.move(edge.x + edge.width / 2, edge.y + edge.height / 2);
    await page.mouse.down();
    await page.mouse.move(edge.x + edge.width / 2, edge.y - 80, { steps: 4 });
    await page.mouse.up();
    const heightAfter = (await page.locator("#activity").boundingBox()).height;
    assert.ok(heightAfter > heightBefore + 40, `${heightBefore} → ${heightAfter}`);
    const kept = await page.evaluate(() => JSON.parse(localStorage.getItem("bacnetio.activity")));
    assert.equal(kept.open, true);
    assert.ok(kept.height > 100);
    // open across a new load of the page
    await load(page, `${base}/?again#/workspace`);
    await page.waitForSelector("#activity .act-line, #activity .act-empty");
    assert.equal(await shown(page), true, "remembered open");

    // the phone: the drawer covers the screen, nothing runs out of it, Close is in reach
    await page.setViewportSize({ width: 390, height: 844 });
    // the window's resize draws the page again: wait until the drawer stands in its phone form
    await page.waitForFunction(() => document.getElementById("activity").getBoundingClientRect().width === 390);
    const box = await page.locator("#activity").boundingBox();
    assert.deepEqual([box.x, box.y, box.width, box.height], [0, 0, 390, 844]);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 390), "sideways scrolling");
    const close = await placed(page.locator("#activity [data-act=activity-close]"));
    assert.ok(close.x >= 0 && close.x + close.width <= 390 && close.y + close.height <= 844);
    const controls = page.locator("#activity .act-head > *");
    for (let index = 0; index < await controls.count(); index++) {
      const place = await placed(controls.nth(index));
      assert.ok(place.x >= 0 && place.x + place.width <= 391, "a control runs out of the window");
    }
    await shoot(page, "phone");
    await page.click("#activity [data-act=activity-close]");
    assert.equal(await shown(page), false);
    // the link to the capture in Settings shuts the drawer that covers the screen
    await page.keyboard.press("t");
    await page.click("#activity a[data-area-go=settings]");
    assert.equal(await shown(page), false);
    assert.match(await page.evaluate(() => location.hash), /settings/);
  },
};
