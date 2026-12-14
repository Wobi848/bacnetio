import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// The details column has a ground of its own: nothing in it runs out at the right, what is filled
// stays visible on that ground in every background, and its border can still be dragged.

const WIDTHS = [1366, 2200, 1100, 390];
const BACKGROUNDS = { light: ["white", "grey", "warm"], dark: ["navy", "graphite", "black"] };
const LONG = "A state with a very long name that does not fit into one line of any column, however wide the window is";

// The page may be drawn again at any time (live values): each reading is one evaluate, so it never
// holds an element that is gone. No state of the simulators is as long as LONG and the column has no
// progress bar of its own, so both are put in for the time of the reading.
const problems = (page) =>
  page.evaluate(([backgrounds, text]) => {
    const column = document.querySelector(".detail");
    column.insertAdjacentHTML("beforeend",
      `<div class="probe"><div class="chips"><span class="chip">${text}</span></div><span class="chip">${text}</span><span class="progress"><span class="track"><div style="width:50%"></div></span></span></div>`);
    const edge = column.getBoundingClientRect().right;
    const out = [];
    // the details that fill a phone's window have no edge to set them apart from
    const border = getComputedStyle(column).borderLeftWidth;
    if (innerWidth < 1000 && border !== "0px") out.push(`a left border of ${border} on the full screen`);
    // what a box of its own clips or scrolls is not outside the column
    const clipped = (element) => {
      for (let up = element.parentElement; up && up !== column; up = up.parentElement) {
        if (getComputedStyle(up).overflowX !== "visible") return true;
      }
      return false;
    };
    const named = (element) => `${element.className || element.tagName} "${element.textContent.trim().slice(0, 30)}"`;
    for (const element of column.querySelectorAll("*")) {
      const box = element.getBoundingClientRect();
      if (box.width > 0 && box.right > edge + 1 && !clipped(element)) out.push(`outside: ${named(element)}`);
      if (element.matches(".chip") && element.scrollWidth > element.clientWidth + 1) out.push(`chip cut off: ${named(element)}`);
    }
    if (column.scrollWidth > column.clientWidth + 1) out.push("the column scrolls sideways");
    const root = document.documentElement;
    const { theme, background } = root.dataset;
    for (const [look, choices] of Object.entries(backgrounds)) {
      for (const choice of choices) {
        Object.assign(root.dataset, { theme: look, background: choice });
        const ground = getComputedStyle(column).backgroundColor;
        // the neutral chips and the track are filled with nothing but their own ground
        for (const element of column.querySelectorAll(".chip:not(.ok, .warn, .err, .accent, .mark), .progress .track")) {
          const fill = getComputedStyle(element).backgroundColor;
          if (fill === ground || fill === "rgba(0, 0, 0, 0)") out.push(`${look}, ${choice}: vanishes into the column: ${named(element)}`);
        }
      }
    }
    Object.assign(root.dataset, { theme, background });
    column.querySelector(".probe").remove();
    return [...new Set(out)];
  }, [BACKGROUNDS, LONG]);

/** The place of the column's border to drag and of the column, read at once. */
const places = (page) =>
  page.evaluate(() => {
    const [handle, column] = [".resize[data-panel=detail]", ".detail"].map((query) => document.querySelector(query).getBoundingClientRect().toJSON());
    return { handle, column };
  });

export default {
  name: "Details column: nothing outside it, fills visible on its ground, border on its edge",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "DDC4000_#21");
    const found = [];
    const check = async (what) => {
      for (const problem of await problems(page)) found.push(`${what}: ${problem}`);
    };
    for (const width of WIDTHS) {
      await page.setViewportSize({ width, height: 800 });

      // a wide window shows the data already: the toggle would close them
      if ((await page.getAttribute("[data-act=device-details]", "aria-pressed")) !== "true") await page.click("[data-act=device-details]");
      await page.waitForSelector(".detail .dhead");
      await page.click(".detail button[data-act=requests]");
      await page.click(".detail button[data-act=toggle-commands]");
      await page.waitForSelector(".detail .requests");
      await check(`device data, ${width} px`);
      await page.click(".detail button[data-act=requests]");
      await page.click(".detail button[data-act=toggle-commands]");
      await page.click(width < 1200 ? ".detail button[data-act=close-detail]" : ".detail button[data-act=close-device-data]");

      // beside the list a click shows the details; where they cover the list a double click opens them
      const row = ".row[data-point]:has-text('Zuluft_Temperatur')";
      if (width < 1200) await page.dblclick(row);
      else await page.click(row);
      await page.waitForSelector(".detail .big");
      await page.click(".detail button[data-act=technical]");
      await page.waitForSelector(".detail .props dt");
      await check(`point details, ${width} px`);
      await page.click(".detail button[data-act=technical]");
      await page.keyboard.press("Escape");
      await page.waitForFunction(() => !document.querySelector(".detail"));
    }
    assert.deepEqual(found, []);

    await page.setViewportSize({ width: 1366, height: 800 });
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    // the pointer still tints a button of the column, which stands on the ground of the column
    const choice = ".detail .act-row .toggles button[aria-pressed=false] >> nth=0";
    // a redraw (live values) replaces the button under a still pointer, which is then no longer
    // :hover, and cuts its transition short: point at it again until the transition has ended
    let tint, fill;
    for (let attempt = 0; attempt < 20 && tint === fill; attempt++) {
      await page.hover(choice);
      await page.waitForTimeout(150);
      [tint, fill] = await page.$eval(choice, (button) => [button, button.closest(".detail")].map((element) => getComputedStyle(element).backgroundColor));
    }
    assert.notEqual(tint, fill, "a choice under the pointer is tinted");
    const { handle, column } = await places(page);
    // the list's scroll bar ends where the border to drag begins: one is never grabbed for the other
    const scroller = await page.$eval(".listwrap .rows", (rows) => rows.getBoundingClientRect().right);
    assert.ok(scroller <= handle.x + 0.5, `the list scrolls up to ${scroller}, the border to drag starts at ${handle.x}`);
    assert.ok(Math.abs(handle.x + handle.width - column.x) <= 1, `the border to drag ends at ${handle.x + handle.width}, the column starts at ${column.x}`);
    await page.mouse.move(handle.x + handle.width / 2, handle.y + 200);
    await page.mouse.down();
    await page.mouse.move(handle.x + handle.width / 2 - 40, handle.y + 200, { steps: 5 });
    await page.mouse.up();
    const { column: wider } = await places(page);
    assert.ok(Math.abs(wider.width - (column.width + 40)) <= 2, `column wider by the drag: from ${column.width} to ${wider.width} px`);
  },
};
