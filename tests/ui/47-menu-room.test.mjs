import { assert, open, openDevice, searchInUi } from "./helpers.mjs";

// A toolbar menu in a low or narrow window: the work area cut off its lower entries, and its left
// side when the button had wrapped to a line of its own. Every entry can be reached and clicked.
async function reachable(page, selector) {
  return page.$eval(selector, (element) => {
    element.scrollIntoView({ block: "nearest" });
    const box = element.getBoundingClientRect();
    const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
    return element.contains(hit) && box.bottom <= innerHeight && box.left >= 0;
  });
}

export default {
  name: "Toolbar menus stay inside a low or narrow window",
  async run({ page, base }) {
    await page.setViewportSize({ width: 1280, height: 600 });
    await open(page, base, { area: "workspace" });
    await searchInUi(page);
    await openDevice(page, "AHU-01");
    // the menus of the title bar and of the list's toolbar, each with its last entry
    const menus = [[".nextbar", "export-menu", "button[data-act=print-open]"], [".nextbar", "compare-menu", "button[data-act=ref-save]"], [".toolbar", "view-menu", "button[data-act=read-winners]"]];
    for (const size of [{ width: 1280, height: 600 }, { width: 900, height: 600 }, { width: 390, height: 800 }]) {
      await page.setViewportSize(size);
      for (const [place, opener, last] of menus) {
        await page.click(`${place} button[data-act=${opener}]`);
        const items = ".menu.exports > a:not(.drawer-only), .menu.exports > button:not(.drawer-only)";
        await page.waitForSelector(items);
        assert.ok(await reachable(page, `${items} >> nth=0`), `${opener}: the first entry at ${size.width}×${size.height}`);
        assert.ok(await reachable(page, `.menu.exports ${last}`), `${opener}: the last entry at ${size.width}×${size.height}`);
        const box = await page.$eval(".menu.exports", (menu) => { const r = menu.getBoundingClientRect(); return { right: r.right, left: r.left, width: innerWidth }; });
        assert.ok(box.left >= 0 && box.right <= box.width, `${opener}: inside the window at ${size.width}`);
        await page.keyboard.press("Escape");
        await page.waitForFunction(() => !document.querySelector(".menu.exports"));
        assert.equal(await page.evaluate(() => document.activeElement?.dataset.act), opener, "the focus returns to the opener");
      }
    }
    // at phone width the device data of the title bar open the details over the list
    await page.click(".nextbar button[data-act=device-details]");
    await page.waitForSelector(".detail.open .facts");
  },
};
