import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The page on a phone: the foldable head before the first search, the details of a phone in
// landscape, the status bar that breaks into lines, and the keypads of the fields.

export default {
  name: "Phone: foldable head, details in landscape, status bar, keypads",
  async run({ page, base }) {
    // before the first search the head stands open, and a tap folds it
    await page.setViewportSize({ width: 390, height: 844 });
    await open(page, base, { area: "workspace" });
    assert.equal(await page.getAttribute("[data-act=toggle-head]", "aria-expanded"), "true", "open by default");
    assert.equal(await page.isVisible("#head-more"), true);
    await page.click("[data-act=toggle-head]");
    assert.equal(await page.getAttribute("[data-act=toggle-head]", "aria-expanded"), "false");
    assert.equal(await page.isVisible("#head-more"), false, "folded by a tap");
    await page.click("[data-act=toggle-head]");
    assert.equal(await page.isVisible("#head-more"), true);

    // the status bar breaks into lines: every chip can be reached
    for (const width of [360, 390]) {
      await page.setViewportSize({ width, height: 740 });
      await page.evaluate(() => {
        const chips = document.querySelector("#status .chips");
        for (let number = 1; number <= 5; number++) chips.insertAdjacentHTML("beforeend", `<button type="button" class="chip warn">Extra chip ${number}</button>`);
      });
      const cut = await page.$$eval("#status button", (buttons) => buttons
        .filter((button) => button.getBoundingClientRect().right > innerWidth + 1 || button.getBoundingClientRect().left < -1)
        .map((button) => button.textContent));
      assert.deepEqual(cut, [], `status bar at ${width} px`);
    }

    // the keypad of an address has the colon: no field asks for numbers only
    await page.click("button[data-act=locate-menu]");
    assert.equal(await page.getAttribute("#locate-address", "inputmode"), null, "an address has a colon");
    await page.keyboard.press("Escape");
    await page.click("#search-settings");
    await page.click("#fold-narrow");
    assert.equal(await page.getAttribute("#narrow-network", "inputmode"), null, "networks have a comma and a dash");
    await page.keyboard.press("Escape");

    await page.setViewportSize({ width: 1500, height: 900 });
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".detail.open");
    await page.click("button[data-act=ask-write]");
    await page.click("text=Allow changes for this session");
    assert.equal(await page.getAttribute("#new-value", "inputmode"), null, "a new value may be negative");

    // from 441 px to 999 px the details fill the window, as on a phone
    for (const width of [441, 600, 900, 999]) {
      await page.setViewportSize({ width, height: 400 });
      // measured in the page itself: the redraw for the new width may replace the element in between
      await page.waitForFunction(({ wanted }) => {
        const detail = document.querySelector(".detail.open");
        const { left, width } = detail?.getBoundingClientRect() ?? {};
        return left === 0 && width === wanted && getComputedStyle(detail).borderLeftWidth === "0px";
      }, { wanted: width }, { timeout: 5000 });
    }
    // a window of a tablet keeps its slide-in with the edge
    await page.setViewportSize({ width: 1100, height: 800 });
    // the page is drawn again for the new width, a moment after the resize
    await page.waitForFunction(() => document.querySelector(".detail.open")?.getBoundingClientRect().width === 440);
  },
};
