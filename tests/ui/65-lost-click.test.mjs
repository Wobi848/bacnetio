import { assert, open, searchByApi } from "./helpers.mjs";

// The page draws itself anew at any time (web/redraw.js). A redraw between press and release of the
// mouse would take the pressed element away, and the browser would drop the click.

const DEVICE = "DDC4000_#21";

/**
 * Presses the mouse in the middle of the element and marks it, to see whether it was replaced.
 * Right after a redraw, so that the next one does not come in between.
 */
async function press(page, selector) {
  await page.waitForResponse("**/api/scan");
  await page.waitForTimeout(100);
  const { x, y } = await page.evaluate((query) => {
    const node = [...document.querySelectorAll(".node[data-act=tree-device]")].find((row) => row.textContent.includes(query));
    node.dataset.pressed = "yes";
    const box = node.getBoundingClientRect();
    return { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  }, selector);
  await page.mouse.move(x, y);
  await page.mouse.down();
}

const replaced = () => !document.querySelector("[data-pressed]");

export default {
  name: "A click is not lost when the page redraws between press and release",
  async run({ page, base, api }) {
    await searchByApi(api);
    // the search seems to go on: the page asks every 400 ms and draws itself anew each time
    await page.route("**/api/scan", async (route) => {
      const response = await route.fetch();
      await route.fulfill({ response, json: { ...await response.json(), state: "running" } });
    });
    await open(page, base, { area: "workspace" });
    await page.waitForSelector(`.node[data-act=tree-device]:has-text('${DEVICE}')`);

    await press(page, DEVICE);
    await page.waitForResponse("**/api/scan");
    await page.waitForTimeout(100);
    assert.equal(await page.evaluate(replaced), false, "the pressed row stays until the release");
    await page.mouse.up();
    await page.waitForFunction(() => document.querySelector(".pagehead h1")?.textContent.includes("DDC4000_#21"), null, { timeout: 5000 });
    // the redraw that waited is done
    await page.waitForFunction(replaced, null, { timeout: 5000 });

    // a button held on does not freeze the page: after a second it is drawn anew as before
    await press(page, DEVICE);
    await page.waitForFunction(replaced, null, { timeout: 3000 });
    await page.mouse.up();
  },
};
