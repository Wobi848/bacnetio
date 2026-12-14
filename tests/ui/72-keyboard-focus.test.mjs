import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The page draws itself anew at any time (web/redraw.js). The keyboard focus stays on the button it
// was on, also on one without an id (web/focus.js); the mouse leaves none behind. A button that
// writes keeps it only while the page is about the same: never on to the release of another point.

const BUTTONS = {
  "title bar": "#nextbar button[data-act=live-list]",
  toolbar: ".toolbar button[data-act=point-view][data-view=faults]",
  "right column": ".detail button[data-act=priority-grid]",
};

/** Two commandable points of AHU-01, held at the same priority: their buttons look alike. */
const VALVE = "1:1";
const SETPOINT = "2:1";
const RELEASE = ".detail button[data-act=release][data-priority='8']";

const redraw = (page) => page.evaluate(async () => (await import("./store.js")).render());
const onButton = (page, selector) => page.evaluate((wanted) => document.activeElement.matches(wanted), selector);

/** Focuses as the keyboard does, in one step: no redraw gets between the focus and its being visible. */
const keyboardFocus = (page, selector) => page.evaluate((wanted) => {
  const button = document.querySelector(wanted);
  button.focus({ focusVisible: true });
  return button.matches(":focus-visible");
}, selector);

export default {
  name: "Keyboard: the focus survives a redraw on buttons without an id",
  async run({ page, base, api }) {
    await open(page, base);
    await searchInUi(page);
    for (const [point, value] of [[VALVE, "45"], [SETPOINT, "23"]]) {
      await api(`devices/1001/objects/${point.replace(":", "/")}/write`, "POST", { value, priority: 8 });
    }
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(BUTTONS["right column"]);

    for (const [place, selector] of Object.entries(BUTTONS)) {
      assert.equal(await page.getAttribute(selector, "id"), null, place);
      assert.ok(await keyboardFocus(page, selector), `${place}: focused as by the keyboard`);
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

    // Release says only the priority, not whose value it releases; no live redraws from here on
    await page.click(BUTTONS["title bar"]);
    await page.click(".toolbar button[data-act=point-view][data-view=all]");
    await page.click("button[data-act=ask-write]");
    await page.click("[data-act=unlock]");
    const shown = (name) => page.waitForFunction(([title, release]) =>
      document.querySelector(".dhead b")?.textContent === title && document.querySelector(release), [name, RELEASE]);
    const focusRelease = async () => {
      await page.click(`.row[data-point='${VALVE}']`);
      await shown("Heating valve");
      // the click hands the focus to the list a moment later: only then is it the button's to take
      await page.waitForFunction(() => document.activeElement.matches(".rows"));
      assert.ok(await keyboardFocus(page, RELEASE), "Release focused as by the keyboard");
    };
    const releasesNothing = async () => {
      assert.ok(!await onButton(page, RELEASE), "the focus is not on Release of the other point");
      const entries = (await api("log")).length;
      await page.keyboard.press("Enter");
      // the press would be on its way: two more answers of the server come after it
      await api("log");
      assert.equal((await api("log")).length, entries, "Enter releases nothing there");
    };

    await focusRelease();
    await redraw(page);
    assert.ok(await onButton(page, RELEASE), "a redraw of the same point keeps the focus on Release");

    // the arrow keys move the choice while the button has the focus
    const rows = await page.$$eval(".row[data-point]", (all) => all.map((row) => row.dataset.point));
    const [from, to] = [rows.indexOf(VALVE), rows.indexOf(SETPOINT)];
    for (let step = 0; step < Math.abs(to - from); step++) await page.keyboard.press(to > from ? "ArrowDown" : "ArrowUp");
    await shown("Supply air setpoint");
    await releasesNothing();

    // the same in one drawing, with no drawing in between that lacks the button
    await focusRelease();
    await page.evaluate(async (point) => {
      const { render, state } = await import("./store.js");
      const object = await (await fetch(`/api/devices/1001/objects/${point.replace(":", "/")}`)).json();
      Object.assign(state, { selectedPoint: point, selected: [point], cursor: point, anchor: point, object });
      render();
    }, SETPOINT);
    await shown("Supply air setpoint");
    await releasesNothing();
    assert.equal((await api("held")).length, 2);

    // a click of the mouse leaves no focus behind a redraw
    await page.click(BUTTONS.toolbar);
    await redraw(page);
    assert.equal(await page.evaluate(() => document.activeElement.tagName), "BODY");
  },
};
