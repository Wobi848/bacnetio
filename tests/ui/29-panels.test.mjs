import { assert, focusOn, open, openDevice, reload, searchInUi } from "./helpers.mjs";

// Panels to resize: the navigation pane and the details stand beside the list from 1200 px; a dragged border is
// remembered after a reload, a double-click hands the width back, the arrow keys move it too.

const width = (page, selector) => page.evaluate((query) => Math.round(document.querySelector(query).getBoundingClientRect().width), selector);

// the page may be drawn again between finding an element and reading its place: read until it has one
async function placed(locator) {
  for (let tries = 0; tries < 20; tries += 1) {
    const box = await locator.boundingBox();
    if (box) return box;
    await locator.page().waitForTimeout(100);
  }
  throw new Error(`no place for ${locator}`);
}

async function drag(page, panel, by) {
  const box = await placed(page.locator(`.resize[data-panel=${panel}]`));
  await page.mouse.move(box.x + box.width / 2, box.y + 200);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + by, box.y + 200, { steps: 5 });
  await page.mouse.up();
}

export default {
  name: "Panels to resize, details beside the list",
  async run({ page, base }) {
    await page.setViewportSize({ width: 1250, height: 800 });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "DDC_#21");
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    // a column, not a drawer over the list: no way back needed
    assert.equal(await page.locator(".detail .back").isVisible(), false);
    const list = await page.locator(".listwrap").boundingBox();
    const detail = await page.locator(".detail").boundingBox();
    assert.ok(detail.x >= list.x + list.width - 1, "details beside the list");

    const navigation = await width(page, ".side");
    await drag(page, "side", 60);
    assert.ok(Math.abs(await width(page, ".side") - (navigation + 60)) <= 2, "navigation pane wider by the drag");
    const details = await width(page, ".detail");
    await drag(page, "detail", -40);
    assert.ok(Math.abs(await width(page, ".detail") - (details + 40)) <= 2, "details wider to the left");
    // the list keeps its room however far the border is dragged
    await drag(page, "detail", -800);
    assert.ok(await width(page, ".listwrap") >= 359, "list keeps its room");
    const dragged = await width(page, ".detail");

    await reload(page);
    await page.waitForSelector(".tree");
    assert.ok(Math.abs(await width(page, ".side") - (navigation + 60)) <= 2, "width remembered");

    // the width stays when the column closes and returns when it opens again
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    assert.ok(Math.abs(await width(page, ".detail") - dragged) <= 2, "the dragged width is remembered after a reload");
    await page.keyboard.press("Escape");
    assert.equal(await page.locator(".detail").count(), 0, "no column with nothing chosen");
    await page.click(".row[data-point]:has-text('Zuluft_Temperatur')");
    await page.waitForSelector(".detail .big");
    assert.ok(Math.abs(await width(page, ".detail") - dragged) <= 2, "the dragged width returns");

    await page.dblclick(".resize[data-panel=side]");
    assert.ok(Math.abs(await width(page, ".side") - navigation) <= 2, "double-click: automatic width");

    await focusOn(page, ".resize[data-panel=side]");
    const side = await width(page, ".side");
    await page.keyboard.press("ArrowRight");
    assert.equal(await width(page, ".side"), side + 16);

    // below 1200 px the details slide over the list again, and their border is gone
    await page.setViewportSize({ width: 1100, height: 800 });
    assert.equal(await page.locator(".resize[data-panel=detail]").isVisible(), false);

    await page.evaluate(() => localStorage.removeItem("bacnetio.panels"));
    await page.setViewportSize({ width: 1500, height: 900 });

    // heads and rows of the point list share their columns, whatever a row holds
    // read anew each time, head and rows at once: the page may be drawn again between two reads
    const tracks = (selector) => page.evaluate((row) => getComputedStyle(document.querySelector(row)).gridTemplateColumns, selector);
    const shared = () => page.evaluate(() => [".row.points.head", ".row.points:not(.head)"].map((row) => getComputedStyle(document.querySelector(row)).gridTemplateColumns));
    await page.waitForSelector(".row.points:not(.head)");
    const [headTracks, rowTracks] = await shared();
    assert.equal(headTracks, rowTracks);
    // a column border dragged: that column wider, in the head and the rows, remembered, and back
    // the value column, wherever it is: a narrow list hides the descriptions
    const value = () => page.$eval(".row.points.head", (head) => [...head.children].filter((cell) => cell.offsetParent).indexOf(head.children[4]));
    const column = async () => Number.parseFloat((await tracks(".row.points:not(.head)")).split(" ")[await value()]);
    // measured once the columns keep their widths for two reads: a new window size draws the list anew
    const settledColumn = async () => {
      let last = await column();
      for (let tries = 0; tries < 30; tries += 1) {
        await page.waitForTimeout(150);
        const now = await column();
        if (now === last) return now;
        last = now;
      }
      throw new Error("the columns did not settle");
    };
    const before = await settledColumn();
    const border = await placed(page.locator(".row.points.head [role=columnheader]:nth-child(5) .col-border"));
    await page.mouse.move(border.x + border.width / 2, border.y + border.height / 2);
    await page.mouse.down();
    await page.mouse.move(border.x + border.width / 2 + 50, border.y + border.height / 2, { steps: 5 });
    await page.mouse.up();
    const after = await settledColumn();
    assert.ok(Math.abs(after - (before + 50)) <= 2, `value column wider by the drag: from ${before} to ${after} px`);
    // the border goes with the pointer, as in a spreadsheet: the column right of it gives the room
    const moved = await placed(page.locator(".row.points.head [role=columnheader]:nth-child(5) .col-border"));
    assert.ok(Math.abs(moved.x - (border.x + 50)) <= 3, `the border followed the pointer: from ${border.x} to ${moved.x}`);
    const [headAgain, rowAgain] = await shared();
    assert.equal(headAgain, rowAgain);
    await reload(page);
    await page.waitForSelector(".row.points:not(.head)");
    // the list settles after the reload, as its points come in, and is drawn anew meanwhile: a
    // reading between two drawings finds no column (NaN), so it counts once the width is seen
    let remembered = false;
    for (let tries = 0; tries < 60 && !remembered; tries += 1) {
      remembered = Math.abs(await column() - (before + 50)) <= 2;
      if (!remembered) await page.waitForTimeout(250);
    }
    assert.ok(remembered, `column width remembered: ${before} + 50, stored ${await page.evaluate(() => localStorage.getItem("bacnetio.columns"))}`);
    await page.dblclick(".row.points.head [role=columnheader]:nth-child(5) .col-border");
    assert.equal(await page.evaluate(() => localStorage.getItem("bacnetio.columns")), "{}", "double-click: automatic widths");
    assert.equal(await page.textContent("#column-widths"), "");
    await page.evaluate(() => localStorage.removeItem("bacnetio.columns"));
  },
};
