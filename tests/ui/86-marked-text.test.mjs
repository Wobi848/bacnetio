import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// Text marked with the mouse to copy it must not vanish under the person's hand when the page draws
// itself anew (a poll, live values): such a redraw waits until the marking is gone.
export default {
  name: "Marked text survives a redraw nobody asked for",
  async run({ page, base }) {
    await open(page, base);
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    await page.click(".row[data-point]:has-text('Heating valve')");
    await page.waitForSelector(".detail dd");
    const box = await page.locator(".detail dd").first().boundingBox();
    await page.mouse.dblclick(box.x + 6, box.y + box.height / 2);
    const marked = await page.evaluate(() => window.getSelection().toString());
    assert.notEqual(marked, "", "a word of the details is marked");
    // a redraw from a timer, as a poll draws it; the element it would replace carries a mark
    const kept = await page.evaluate(async () => {
      const { render } = await import("./store.js");
      document.querySelector(".detail dd").dataset.sentinel = "1";
      setTimeout(render);
      await new Promise((done) => setTimeout(done, 300));
      return { text: window.getSelection().toString(), replaced: !document.querySelector(".detail dd[data-sentinel]") };
    });
    assert.equal(kept.replaced, false, "the redraw waits");
    assert.equal(kept.text, marked, "the marking stays");
    // the person lets go of the marking: what waited is drawn
    await page.evaluate(() => window.getSelection().removeAllRanges());
    await page.waitForFunction(() => !document.querySelector(".detail dd[data-sentinel]"));
  },
};
