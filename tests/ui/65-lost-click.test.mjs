import { assert, open, searchByApi } from "./helpers.mjs";

// The page draws itself anew at any time (web/redraw.js). A redraw between press and release of the
// mouse would take the pressed element away, and the browser would drop the click.

const DEVICE = "DDC4000_#21";

/**
 * Presses the mouse on the device's row and, while it is held, lets the page draw itself as a
 * timer or an answer would. All in the page and after the press, so no other redraw comes in between.
 */
async function pressAndRedraw(page) {
  const row = `.node[data-act=tree-device]:has-text('${DEVICE}')`;
  await page.hover(row);
  await page.mouse.down();
  return page.evaluate(async () => {
    const { render } = await import("./store.js");
    const pressed = document.querySelector(".node[data-act=tree-device]:active");
    pressed.dataset.pressed = "yes";
    render();
    return { replaced: !pressed.isConnected };
  });
}

const replaced = () => !document.querySelector("[data-pressed]");

export default {
  name: "A click is not lost when the page redraws between press and release",
  async run({ page, base, api }) {
    await searchByApi(api);
    await open(page, base, { area: "workspace" });

    assert.deepEqual(await pressAndRedraw(page), { replaced: false }, "the pressed row stays until the release");
    await page.mouse.up();
    await page.waitForFunction((device) => document.querySelector(".pagehead h1")?.textContent.includes(device), DEVICE, { timeout: 5000 });
    // the redraw that waited is done
    await page.waitForFunction(replaced, null, { timeout: 5000 });

    // a button held on does not freeze the page: after a second it is drawn anew as before
    await pressAndRedraw(page);
    await page.waitForFunction(replaced, null, { timeout: 5000 });
    await page.mouse.up();
  },
};
