import { assert, open, openFold, reload } from "./helpers.mjs";

const expanded = (page, name) => page.getAttribute(`#fold-${name}`, "aria-expanded");

// The search settings keep the fields most searches leave empty in two groups, each closed while
// nothing in it is set; the explanations are hidden until *Show explanations*, which is remembered;
// the buttons stay at the bottom of the dialog (docs/concept-search-settings.md).
export default {
  name: "Search settings: two groups, explanations on request, buttons always visible",
  async run({ page, base }) {
    await open(page, base);
    await page.click("#search-settings");

    // nothing is set: both groups are closed and say only their names; their fields are not shown
    assert.equal(await expanded(page, "narrow"), "false");
    assert.equal(await expanded(page, "slow"), "false");
    assert.equal((await page.innerText("#fold-narrow")).trim().replace(/^\S\s*/, ""), "Narrow the search");
    assert.equal((await page.innerText("#fold-slow")).trim().replace(/^\S\s*/, ""), "Slow devices");
    for (const field of ["#narrow-network", "#narrow-address", "#id-from", "#id-to", "#object-lists", "#search-timeout", "#search-retries"]) {
      assert.equal(await page.isVisible(field), false, `${field} is folded away`);
    }

    // what is set keeps its group open, named in the title, after closing and opening the dialog
    await openFold(page, "narrow");
    await page.fill("#narrow-network", "166, 170-175");
    await openFold(page, "slow");
    await page.fill("#search-timeout", "5");
    await page.check("#object-lists");
    await page.click(".search-settings [data-act=close-menu]");
    await page.click("#search-settings");
    assert.equal(await expanded(page, "narrow"), "true");
    assert.equal(await expanded(page, "slow"), "true");
    assert.match(await page.innerText("#fold-narrow"), /Narrow the search · networks 166, 170-175$/);
    assert.match(await page.innerText("#fold-slow"), /Slow devices · timeout 5 s, lists read$/);
    assert.equal(await page.inputValue("#narrow-network"), "166, 170-175");

    // closed by hand with something set: it stays closed through a redraw, the title still says what is set
    await page.click("#fold-narrow");
    await page.click("#explanations");
    await page.click("#explanations");
    assert.equal(await expanded(page, "narrow"), "false");
    assert.match(await page.innerText("#fold-narrow"), /networks 166, 170-175$/);
    assert.equal(await page.isVisible("#narrow-network"), false);

    // empty again, closed again; opened by hand it survives a redraw
    await page.click("#fold-narrow");
    await page.fill("#narrow-network", "");
    await page.fill("#search-timeout", "");
    await page.uncheck("#object-lists");
    await page.click(".search-settings [data-act=close-menu]");
    await page.click("#search-settings");
    assert.equal(await expanded(page, "narrow"), "false");
    assert.equal(await expanded(page, "slow"), "false");
    await openFold(page, "narrow");
    await page.click("#explanations");
    await page.click("#explanations");
    assert.equal(await expanded(page, "narrow"), "true", "opened by hand, kept through a redraw");
    assert.equal(await page.isVisible("#narrow-network"), true);

    // no explanations at first: no hint and no lead line; one button shows them all, with today's words
    assert.equal(await page.locator(".search-settings .hint").count(), 0);
    assert.equal(await page.locator(".search-settings .sub").count(), 0);
    assert.equal(await page.innerText("#explanations"), "Show explanations");
    await page.click("#explanations");
    assert.equal(await page.getAttribute("#explanations", "aria-pressed"), "true");
    assert.equal(await page.innerText("#explanations"), "Hide explanations");
    assert.match(await page.innerText(".search-settings"), /Where BACnetIO looks for devices/);
    assert.match(await page.innerText(".search-settings"), /Numbers and ranges separated by commas, such as 166, 170-175, at most 64 networks\. A Who-Is goes to each of them/);
    // remembered in this browser: after a reload they are still shown
    await reload(page);
    await page.click("#search-settings");
    assert.equal(await page.getAttribute("#explanations", "aria-pressed"), "true");
    assert.ok(await page.locator(".search-settings .hint").count() > 0);

    // at a phone's size the buttons are inside the window without scrolling, with the groups and a long text open
    await page.setViewportSize({ width: 390, height: 844 });
    await openFold(page, "slow");
    const place = await page.evaluate(() => {
      const box = document.querySelector(".modal-box").getBoundingClientRect();
      const search = document.querySelector(".search-settings [data-act=find]").getBoundingClientRect();
      const cancel = document.querySelector(".search-settings [data-act=close-menu]").getBoundingClientRect();
      const body = document.querySelector(".settings-body");
      return { height: innerHeight, width: innerWidth, box: box.bottom, search: search.bottom, cancel: cancel.bottom, right: Math.max(search.right, cancel.right), scrolls: body.scrollHeight > body.clientHeight, wide: document.documentElement.scrollWidth > innerWidth };
    });
    assert.ok(place.search <= place.height && place.cancel <= place.height && place.box <= place.height, `buttons in the window: ${JSON.stringify(place)}`);
    assert.ok(place.right <= place.width, "buttons not cut at the right");
    assert.equal(place.scrolls, true, "the fields scroll, the buttons stay");
    assert.equal(place.wide, false, "no sideways scrolling");
    // hidden again, and so after a reload
    await page.click("#explanations");
    await reload(page);
    await page.click("#search-settings");
    assert.equal(await page.locator(".search-settings .hint").count(), 0);
  },
};
