import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The page draws itself anew at any time (web/redraw.js). The keyboard focus stays on the button it
// was on, also on one without an id (web/focus.js); the mouse leaves none behind.

const BUTTONS = {
  "title bar": "#nextbar button[data-act=live-list]",
  toolbar: ".toolbar button[data-act=point-view][data-view=faults]",
  "right column": ".detail button[data-act=priority-grid]",
};

const redraw = (page) => page.evaluate(async () => (await import("./store.js")).render());
const onButton = (page, selector) => page.evaluate((wanted) => document.activeElement.matches(wanted), selector);

export default {
  name: "Keyboard: the focus survives a redraw on buttons without an id",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(BUTTONS["right column"]);

    for (const [place, selector] of Object.entries(BUTTONS)) {
      assert.equal(await page.getAttribute(selector, "id"), null, place);
      // reached with the keyboard: one step back and forth
      await page.focus(selector);
      await page.keyboard.press("Shift+Tab");
      await page.keyboard.press("Tab");
      assert.ok(await onButton(page, selector), `${place}: reached with Tab`);
      // twice: what is found again is still the keyboard's focus
      await redraw(page);
      await redraw(page);
      assert.ok(await onButton(page, selector), `${place}: the same button has the focus`);
      const before = await page.getAttribute(selector, "aria-pressed") ?? await page.getAttribute(selector, "aria-expanded");
      await page.keyboard.press("Enter");
      await page.waitForFunction(([wanted, was]) => {
        const button = document.querySelector(wanted);
        return (button.getAttribute("aria-pressed") ?? button.getAttribute("aria-expanded")) !== was;
      }, [selector, before]);
      assert.ok(await onButton(page, selector), `${place}: the focus stays after Enter`);
    }

    // the focus stays, so a held Enter must not press a button that writes over and over
    assert.equal(await page.evaluate(() => {
      const button = Object.assign(document.createElement("button"), { className: "to-plant" });
      document.body.append(button);
      const held = new KeyboardEvent("keydown", { key: "Enter", repeat: true, bubbles: true, cancelable: true });
      button.dispatchEvent(held);
      button.remove();
      return held.defaultPrevented;
    }), true);

    // a click of the mouse leaves no focus behind a redraw
    await page.click(BUTTONS.toolbar);
    await redraw(page);
    assert.equal(await page.evaluate(() => document.activeElement.tagName), "BODY");
  },
};
